//! PDF exports (File › Export multiple pages › .pdf), written as measured: a PDF 1.5 file with
//! lines ending CR LF, its document information (title, subject, author, keywords as typed, the
//! dates, our name as creator and producer), an sRGB profile as the pages' colour space, the
//! page layout asked for, each page the picture as an 8-bit RGB image the page's size at the
//! document's resolution (a point a pixel at 72 dpi), compressed as asked.

use craftstudiopaint_engine::raster::Raster;

/// The page layouts the export offers (measured list), as PDF names them.
pub const LAYOUTS: [(&str, &str); 4] = [
    ("Single Page", "SinglePage"),
    ("Single Page Continuous", "OneColumn"),
    ("Two-Up", "TwoPageLeft"),
    ("Two-Up Continuous", "TwoColumnLeft"),
];

/// The compressions the export offers (measured list) and, for JPEG, the quality each writes at
/// (ours: not measured).
pub const COMPRESSIONS: [(&str, Option<u8>); 5] = [
    ("ZIP", None),
    ("JPEG (Highest)", Some(100)),
    ("JPEG (High)", Some(85)),
    ("JPEG (Medium)", Some(65)),
    ("JPEG (Low)", Some(40)),
];

/// What the Export PDF format dialog asks (measured rows and defaults: empty, Single Page, ZIP).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PdfInfo {
    pub title: String,
    pub subject: String,
    pub author: String,
    pub keywords: String,
    /// Into [`LAYOUTS`].
    pub layout: u8,
    /// Into [`COMPRESSIONS`].
    pub compression: u8,
}

/// A PDF string's text: ASCII as it is (brackets and backslashes escaped), anything else as
/// UTF-16 with its byte order mark.
fn text(s: &str) -> Vec<u8> {
    let mut out = vec![b'('];
    if s.is_ascii() {
        for b in s.bytes() {
            if matches!(b, b'(' | b')' | b'\\') {
                out.push(b'\\');
            }
            out.push(b);
        }
    } else {
        let mut raw = vec![0xFE, 0xFF];
        for u in s.encode_utf16() {
            raw.extend_from_slice(&u.to_be_bytes());
        }
        for b in raw {
            if matches!(b, b'(' | b')' | b'\\') {
                out.push(b'\\');
            }
            out.push(b);
        }
    }
    out.push(b')');
    out
}

/// The date now as the export writes it (measured: digits to the second and a zero offset).
fn date_now() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // days to a civil date (proleptic Gregorian)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}{:02}{:02}{:02}-00'00'", rest / 3600, rest / 60 % 60, rest % 60)
}

/// The PDF of one page showing `picture` (premultiplied; clear parts over white) at `dpi`.
pub fn pdf_bytes(picture: &Raster, dpi: u32, info: &PdfInfo, profile: &[u8], app: &str) -> Result<Vec<u8>, String> {
    let (w, h) = (picture.width(), picture.height());
    let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
    for y in 0..h {
        for x in 0..w {
            let [r, g, b, a] = picture.pixel(x, y);
            let k = 255 - u16::from(a);
            for v in [r, g, b] {
                rgb.push((u16::from(v) + k).min(255) as u8);
            }
        }
    }
    let quality = COMPRESSIONS.get(usize::from(info.compression)).and_then(|c| c.1);
    let (filter, image) = match quality {
        Some(q) => {
            let (Ok(w16), Ok(h16)) = (u16::try_from(w), u16::try_from(h)) else {
                return Err("too big for a JPEG".to_owned());
            };
            let mut out = Vec::new();
            jpeg_encoder::Encoder::new(&mut out, q)
                .encode(&rgb, w16, h16, jpeg_encoder::ColorType::Rgb)
                .map_err(|e| e.to_string())?;
            ("DCTDecode", out)
        }
        None => ("FlateDecode", miniz_oxide::deflate::compress_to_vec_zlib(&rgb, 6)),
    };
    let icc = miniz_oxide::deflate::compress_to_vec_zlib(profile, 9);
    let pt = |px: u32| {
        let v = f64::from(px) * 72.0 / f64::from(dpi.max(1));
        if (v - v.round()).abs() < 1e-6 { format!("{}", v.round() as i64) } else { format!("{v:.3}") }
    };
    let (pw, ph) = (pt(w), pt(h));
    // (measured: 35 bytes for a 1600 x 1200 page, the stream's last line break not counted)
    let contents = format!("q\r\n{pw} 0 0 {ph} 0 0 cm\r\n/Im7 Do\r\nQ");
    let date = date_now();
    let layout = LAYOUTS.get(usize::from(info.layout)).map_or("SinglePage", |l| l.1);
    let mut doc: Vec<u8> = b"%PDF-1.5\r\n%\xE2\xE3\xCF\xD3\r\n".to_vec();
    let mut offsets = Vec::new();
    let mut object = |doc: &mut Vec<u8>, body: &[u8], stream: Option<&[u8]>| {
        offsets.push(doc.len());
        doc.extend_from_slice(format!("{} 0 obj\r\n", offsets.len()).as_bytes());
        doc.extend_from_slice(body);
        if let Some(s) = stream {
            doc.extend_from_slice(b"stream\r\n");
            doc.extend_from_slice(s);
            doc.extend_from_slice(b"\r\nendstream");
        }
        doc.extend_from_slice(b"\r\nendobj\r\n");
    };
    let mut info_dict = b"<<".to_vec();
    for (key, value) in [
        ("Author", text(&info.author)),
        ("CreationDate", text(&date)),
        ("Creator", text(app)),
        ("Keywords", text(&info.keywords)),
        ("ModDate", text(&date)),
        ("Producer", text(app)),
        ("Subject", text(&info.subject)),
        ("Title", text(&info.title)),
    ] {
        info_dict.extend_from_slice(format!("/{key}").as_bytes());
        info_dict.extend_from_slice(&value);
    }
    info_dict.extend_from_slice(b">>");
    object(&mut doc, &info_dict, None);
    object(&mut doc, b"[/ICCBased 3 0 R]", None);
    object(&mut doc, format!("<</Filter/FlateDecode/Length {}/N 3>>\r\n", icc.len()).as_bytes(), Some(&icc));
    object(
        &mut doc,
        format!("<</PageLayout/{layout}/Pages 5 0 R/Type/Catalog/ViewerPreferences<</Direction/R2L>>>>").as_bytes(),
        None,
    );
    object(&mut doc, b"<</Count 1/Kids[6 0 R]/Type/Pages>>", None);
    object(
        &mut doc,
        format!(
            "<</Contents 8 0 R/MediaBox[0 0 {pw} {ph}]/Parent 5 0 R/Resources<</ProcSet[/ImageC/PDF]/XObject<</Im7 7 0 R>>>>/Type/Page>>"
        )
        .as_bytes(),
        None,
    );
    object(
        &mut doc,
        format!(
            "<</BitsPerComponent 8/ColorSpace 2 0 R/Filter[/{filter}]/Height {h}/Length {}/Subtype/Image/Type/XObject/Width {w}>>\r\n",
            image.len()
        )
        .as_bytes(),
        Some(&image),
    );
    object(&mut doc, format!("<</Length {}>>\r\n", contents.len()).as_bytes(), Some(contents.as_bytes()));
    let xref = doc.len();
    doc.extend_from_slice(format!("xref\r\n0 {}\r\n0000000000 65535 f\r\n", offsets.len() + 1).as_bytes());
    for o in &offsets {
        doc.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    // the file's identifier: a hash of what came before it
    let mut hash: u128 = 0x6C62_272E_07BB_0142_62B8_2175_6295_C58D;
    for b in &doc {
        hash ^= u128::from(*b);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013B);
    }
    doc.extend_from_slice(
        format!(
            "trailer\r\n<</ID[<{hash:032X}><{hash:032X}>]/Info 1 0 R/Root 4 0 R/Size {}>>\r\nstartxref\r\n{xref}\r\n%%EOF\r\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
        hay.windows(needle.len()).position(|w| w == needle)
    }

    #[test]
    fn a_page_the_pictures_size_as_measured_with_its_xref_in_place() {
        let mut r = Raster::new(160, 120);
        r.set_pixel(10, 10, [255, 0, 0, 255]);
        let info = PdfInfo { title: "Tt".into(), ..Default::default() };
        let pdf = pdf_bytes(&r, 72, &info, &crate::icc::srgb_profile(), "App").unwrap();
        assert!(pdf.starts_with(b"%PDF-1.5\r\n"));
        assert!(find(&pdf, b"/MediaBox[0 0 160 120]").is_some());
        assert!(find(&pdf, b"/Title(Tt)").is_some() && find(&pdf, b"/PageLayout/SinglePage").is_some());
        assert!(
            find(&pdf, b"<</Length 33>>\r\nstream\r\nq\r\n160 0 0 120 0 0 cm\r\n/Im7 Do\r\nQ\r\nendstream").is_some()
        );
        // every object where the table says
        let start = find(&pdf, b"startxref\r\n").unwrap() + 11;
        let xref: usize = std::str::from_utf8(&pdf[start..]).unwrap().split("\r\n").next().unwrap().parse().unwrap();
        assert!(pdf[xref..].starts_with(b"xref"));
        let table = std::str::from_utf8(&pdf[xref..]).unwrap();
        for (k, line) in table.split("\r\n").skip(3).take(8).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(pdf[at..].starts_with(format!("{} 0 obj", k + 1).as_bytes()), "object {}", k + 1);
        }
        // the picture comes back: the red pixel, the rest white (the clear parts over white)
        let s = find(&pdf, b"/Subtype/Image").unwrap();
        let data = find(&pdf[s..], b"stream\r\n").unwrap() + s + 8;
        let end = find(&pdf[data..], b"\r\nendstream").unwrap() + data;
        let raw = miniz_oxide::inflate::decompress_to_vec_zlib(&pdf[data..end]).unwrap();
        assert_eq!(raw.len(), 160 * 120 * 3);
        assert_eq!(&raw[(10 * 160 + 10) * 3..][..3], &[255, 0, 0]);
        assert_eq!(&raw[..3], &[255, 255, 255]);
        // a page at 350 dpi is smaller in points
        let pdf = pdf_bytes(&r, 144, &PdfInfo { compression: 2, ..Default::default() }, &[], "App").unwrap();
        assert!(find(&pdf, b"/MediaBox[0 0 80 60]").is_some() && find(&pdf, b"DCTDecode").is_some());
    }

    #[test]
    fn todays_date_reads_as_digits_with_a_zero_offset() {
        let d = date_now();
        assert_eq!(d.len(), 21);
        assert!(d.ends_with("-00'00'") && d[..14].chars().all(|c| c.is_ascii_digit()) && d.starts_with("20"));
    }
}
