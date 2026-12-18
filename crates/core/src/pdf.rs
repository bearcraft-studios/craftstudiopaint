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
    ("Two-Up", "TwoPageRight"),
    ("Two-Up Continuous", "TwoColumnRight"),
];

/// The compressions the export offers (measured list) and, for JPEG, the quality each writes at
/// (measured from their tables: the standard ones at 100, 75, 50 and 25).
pub const COMPRESSIONS: [(&str, Option<u8>); 5] = [
    ("ZIP", None),
    ("JPEG (Highest)", Some(100)),
    ("JPEG (High)", Some(75)),
    ("JPEG (Medium)", Some(50)),
    ("JPEG (Low)", Some(25)),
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

/// A page's picture made ready for a PDF: its size in pixels and points, whether it is grey, and
/// its samples compressed as asked.
pub struct PdfPage {
    width: u32,
    height: u32,
    dpi: u32,
    grey: bool,
    filter: &'static str,
    image: Vec<u8>,
}

/// `picture` (premultiplied; clear parts over white) at `dpi` as a PDF page, compressed as `info`
/// asks.
pub fn page(picture: &Raster, dpi: u32, info: &PdfInfo) -> Result<PdfPage, String> {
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
    // a picture with no colour is written grey (measured: one channel, DeviceGray, no profile)
    let grey = rgb.as_chunks::<3>().0.iter().all(|[r, g, b]| r == g && g == b);
    let samples: Vec<u8> = if grey { rgb.iter().step_by(3).copied().collect() } else { rgb };
    let quality = COMPRESSIONS.get(usize::from(info.compression)).and_then(|c| c.1);
    let (filter, image) = match quality {
        Some(q) => {
            let (Ok(w16), Ok(h16)) = (u16::try_from(w), u16::try_from(h)) else {
                return Err("too big for a JPEG".to_owned());
            };
            let mut out = Vec::new();
            let kind = if grey { jpeg_encoder::ColorType::Luma } else { jpeg_encoder::ColorType::Rgb };
            jpeg_encoder::Encoder::new(&mut out, q).encode(&samples, w16, h16, kind).map_err(|e| e.to_string())?;
            ("DCTDecode", out)
        }
        None => ("FlateDecode", miniz_oxide::deflate::compress_to_vec_zlib(&samples, 6)),
    };
    Ok(PdfPage { width: w, height: h, dpi, grey, filter, image })
}

/// The PDF of one page showing `picture` (premultiplied; clear parts over white) at `dpi`.
pub fn pdf_bytes(picture: &Raster, dpi: u32, info: &PdfInfo, profile: &[u8], app: &str) -> Result<Vec<u8>, String> {
    let p = page(picture, dpi, info)?;
    Ok(pdf_pages(&[p], info, profile, app, false))
}

/// The PDF of `pages` in order (measured with a work's pages: the information, the profile's two
/// objects when a page has colour, the catalog, the pages' list, then each page, its picture and
/// its contents). The catalog asks readers to turn the pages leftwards (`left_to_right`, a work
/// bound on the left: measured) or rightwards (measured for a single picture).
pub fn pdf_pages(pages: &[PdfPage], info: &PdfInfo, profile: &[u8], app: &str, left_to_right: bool) -> Vec<u8> {
    let colour = pages.iter().any(|p| !p.grey);
    // the objects' numbers: a colour picture has its profile's two first
    let catalog = if colour { 4 } else { 2 };
    let list = catalog + 1;
    let icc = miniz_oxide::deflate::compress_to_vec_zlib(profile, 9);
    let pt = |px: u32, dpi: u32| {
        let v = f64::from(px) * 72.0 / f64::from(dpi.max(1));
        // (measured: 4961 px at 600 dpi as 595.32)
        if (v - v.round()).abs() < 1e-6 {
            format!("{}", v.round() as i64)
        } else {
            format!("{v:.3}").trim_end_matches('0').trim_end_matches('.').to_owned()
        }
    };
    let date = date_now();
    let layout = LAYOUTS.get(usize::from(info.layout)).map_or("SinglePage", |l| l.1);
    let direction = if left_to_right { "L2R" } else { "R2L" };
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
    if colour {
        object(&mut doc, b"[/ICCBased 3 0 R]", None);
        object(&mut doc, format!("<</Filter/FlateDecode/Length {}/N 3>>\r\n", icc.len()).as_bytes(), Some(&icc));
    }
    object(
        &mut doc,
        format!("<</PageLayout/{layout}/Pages {list} 0 R/Type/Catalog/ViewerPreferences<</Direction/{direction}>>>>")
            .as_bytes(),
        None,
    );
    let kids: Vec<String> = (0..pages.len()).map(|k| format!("{} 0 R", list + 1 + 3 * k)).collect();
    object(&mut doc, format!("<</Count {}/Kids[{}]/Type/Pages>>", pages.len(), kids.join(" ")).as_bytes(), None);
    for (k, p) in pages.iter().enumerate() {
        // (the page is object list + 1 + 3k, written next)
        let (im, cont) = (list + 2 + 3 * k, list + 3 + 3 * k);
        let (pw, ph) = (pt(p.width, p.dpi), pt(p.height, p.dpi));
        // (measured: 35 bytes for a 1600 x 1200 page, the stream's last line break not counted)
        let contents = format!("q\r\n{pw} 0 0 {ph} 0 0 cm\r\n/Im{im} Do\r\nQ");
        let procset = if p.grey { "ImageB" } else { "ImageC" };
        object(
            &mut doc,
            format!(
                "<</Contents {cont} 0 R/MediaBox[0 0 {pw} {ph}]/Parent {list} 0 R/Resources<</ProcSet[/{procset}/PDF]/XObject<</Im{im} {im} 0 R>>>>/Type/Page>>"
            )
            .as_bytes(),
            None,
        );
        let space = if p.grey { "/DeviceGray".to_owned() } else { " 2 0 R".to_owned() };
        object(
            &mut doc,
            format!(
                "<</BitsPerComponent 8/ColorSpace{space}/Filter[/{}]/Height {}/Length {}/Subtype/Image/Type/XObject/Width {}>>\r\n",
                p.filter,
                p.height,
                p.image.len(),
                p.width
            )
            .as_bytes(),
            Some(&p.image),
        );
        object(&mut doc, format!("<</Length {}>>\r\n", contents.len()).as_bytes(), Some(contents.as_bytes()));
    }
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
            "trailer\r\n<</ID[<{hash:032X}><{hash:032X}>]/Info 1 0 R/Root {catalog} 0 R/Size {}>>\r\nstartxref\r\n{xref}\r\n%%EOF\r\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    doc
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
    fn a_grey_picture_is_written_grey_and_the_jpegs_and_layouts_as_measured() {
        // measured: a picture with no colour as one grey channel, no profile, the image object 5
        let mut r = Raster::new(64, 48);
        r.set_pixel(3, 3, [40, 40, 40, 255]);
        let info = PdfInfo { compression: 3, layout: 2, ..Default::default() };
        let pdf = pdf_bytes(&r, 72, &info, &crate::icc::srgb_profile(), "App").unwrap();
        assert!(find(&pdf, b"/ColorSpace/DeviceGray/Filter[/DCTDecode]").is_some());
        assert!(
            find(&pdf, b"ICCBased").is_none() && find(&pdf, b"/ProcSet[/ImageB/PDF]/XObject<</Im5 5 0 R>>").is_some()
        );
        assert!(find(&pdf, b"/PageLayout/TwoPageRight").is_some() && find(&pdf, b"/Root 2 0 R").is_some());
        // the JPEG's table is the standard one at 50 (its first entry 16)
        let dqt = find(&pdf, &[0xFF, 0xDB]).unwrap();
        assert_eq!(pdf[dqt + 5], 16);
        assert_eq!(COMPRESSIONS.map(|c| c.1), [None, Some(100), Some(75), Some(50), Some(25)]);
        assert_eq!(LAYOUTS.map(|l| l.1), ["SinglePage", "OneColumn", "TwoPageRight", "TwoColumnRight"]);
    }

    #[test]
    fn a_works_pages_follow_one_another_as_measured() {
        // measured: four grey pages of 4961 x 7016 at 600 dpi: the catalog 2 (left to right), the
        // list 3 with its kids 4, 7, 10, 13, each page its picture and contents after it
        let r = Raster::new(4961, 1);
        let info = PdfInfo::default();
        let pages: Vec<PdfPage> = (0..4).map(|_| page(&r, 600, &info).unwrap()).collect();
        let pdf = pdf_pages(&pages, &info, &crate::icc::srgb_profile(), "App", true);
        assert!(
            find(
                &pdf,
                b"2 0 obj\r\n<</PageLayout/SinglePage/Pages 3 0 R/Type/Catalog/ViewerPreferences<</Direction/L2R>>>>"
            )
            .is_some()
        );
        assert!(find(&pdf, b"<</Count 4/Kids[4 0 R 7 0 R 10 0 R 13 0 R]/Type/Pages>>").is_some());
        assert!(find(&pdf, b"4 0 obj\r\n<</Contents 6 0 R/MediaBox[0 0 595.32 0.12]/Parent 3 0 R").is_some());
        assert!(find(&pdf, b"/XObject<</Im14 14 0 R>>").is_some() && find(&pdf, b"/Size 16>>").is_some());
        assert!(find(&pdf, b"ICCBased").is_none());
        let start = find(&pdf, b"startxref\r\n").unwrap() + 11;
        let xref: usize = std::str::from_utf8(&pdf[start..]).unwrap().split("\r\n").next().unwrap().parse().unwrap();
        let table = std::str::from_utf8(&pdf[xref..]).unwrap();
        for (k, line) in table.split("\r\n").skip(3).take(15).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(pdf[at..].starts_with(format!("{} 0 obj", k + 1).as_bytes()), "object {}", k + 1);
        }
        // a colour page among them brings the profile first, numbers moved on by two
        let mut c = Raster::new(8, 8);
        c.set_pixel(1, 1, [255, 0, 0, 255]);
        let pages = vec![page(&r, 600, &info).unwrap(), page(&c, 72, &info).unwrap()];
        let pdf = pdf_pages(&pages, &info, &crate::icc::srgb_profile(), "App", false);
        assert!(find(&pdf, b"<</Count 2/Kids[6 0 R 9 0 R]/Type/Pages>>").is_some());
        assert!(find(&pdf, b"/Direction/R2L").is_some() && find(&pdf, b"/ColorSpace 2 0 R").is_some());
        assert!(find(&pdf, b"/ColorSpace/DeviceGray").is_some());
        // the single picture's file stays as measured
        let one = pdf_bytes(&c, 72, &info, &crate::icc::srgb_profile(), "App").unwrap();
        assert!(find(&one, b"<</Count 1/Kids[6 0 R]/Type/Pages>>").is_some() && find(&one, b"/Im7 7 0 R").is_some());
    }

    #[test]
    fn todays_date_reads_as_digits_with_a_zero_offset() {
        let d = date_now();
        assert_eq!(d.len(), 21);
        assert!(d.ends_with("-00'00'") && d[..14].chars().all(|c| c.is_ascii_digit()) && d.starts_with("20"));
    }
}
