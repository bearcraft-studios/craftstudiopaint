//! The exports as they were made with every picture held at once: what the ones written picture by picture
//! are held to, byte for byte.

use super::*;

/// A palette of up to `most` colours for `pictures` (straight RGBA, clear pixels left out), by
/// median cut over a sample.
fn palette(pictures: &[Vec<u8>], most: usize) -> Vec<[u8; 3]> {
    let mut sample: Vec<[u8; 3]> = Vec::new();
    let total: usize = pictures.iter().map(|p| p.len() / 4).sum();
    let step = (total / 200_000).max(1);
    let mut k = 0usize;
    for p in pictures {
        for px in p.as_chunks::<4>().0 {
            if k.is_multiple_of(step) && px[3] >= 128 {
                sample.push([px[0], px[1], px[2]]);
            }
            k += 1;
        }
    }
    median_cut(sample, most)
}

/// An animated GIF of `pictures` (straight RGBA, `w` x `h` each).
pub(super) fn gif(
    pictures: &[Vec<u8>],
    w: u32,
    h: u32,
    fps: u32,
    loops: Option<u32>,
    transparency: bool,
    dither: bool,
) -> Vec<u8> {
    let clear = transparency.then_some(255u8);
    let pal = palette(pictures, if transparency { 255 } else { 256 });
    let mut table = [[0u8; 3]; 256];
    for (slot, c) in table.iter_mut().zip(&pal) {
        *slot = *c;
    }
    let mut out = b"GIF89a".to_vec();
    out.extend_from_slice(&(w.min(65535) as u16).to_le_bytes());
    out.extend_from_slice(&(h.min(65535) as u16).to_le_bytes());
    out.extend_from_slice(&[0xF7, 0, 0]);
    for c in &table {
        out.extend_from_slice(c);
    }
    // loops: NETSCAPE2.0 (0: for ever; GIF counts repeats after the first)
    let repeats = loops.map_or(0, |n| n.saturating_sub(1).max(1)).min(65535) as u16;
    if loops != Some(1) {
        out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
        out.extend_from_slice(b"NETSCAPE2.0");
        out.extend_from_slice(&[0x03, 0x01]);
        out.extend_from_slice(&repeats.to_le_bytes());
        out.push(0);
    }
    let delays = gif_delays(pictures.len(), fps);
    for (px, delay) in pictures.iter().zip(delays) {
        let packed = if clear.is_some() { 0x09 } else { 0x04 };
        out.extend_from_slice(&[0x21, 0xF9, 0x04, packed]);
        out.extend_from_slice(&delay.to_le_bytes());
        out.extend_from_slice(&[clear.unwrap_or(0), 0]);
        out.push(0x2C);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&(w.min(65535) as u16).to_le_bytes());
        out.extend_from_slice(&(h.min(65535) as u16).to_le_bytes());
        out.push(0);
        let idx = indices(px, w as usize, h as usize, &pal, clear, dither);
        out.push(8);
        for block in lzw(&idx, 8).chunks(255) {
            out.push(block.len() as u8);
            out.extend_from_slice(block);
        }
        out.push(0);
    }
    out.push(0x3B);
    out
}

/// The part drawn on in any of `pictures` (straight RGBA, `w` pixels across): its left, its top, its
/// width and its height; none when nothing is.
fn drawn_part(pictures: &[Vec<u8>], w: u32) -> Option<[usize; 4]> {
    let across = w.max(1) as usize;
    let mut part: Option<[usize; 4]> = None;
    for p in pictures {
        for (y, row) in p.chunks(across * 4).enumerate() {
            let mut drawn = row.as_chunks::<4>().0.iter().enumerate().filter(|(_, px)| px[3] > 0).map(|(x, _)| x);
            let Some(first) = drawn.next() else { continue };
            let last = drawn.next_back().unwrap_or(first);
            let [x0, y0, x1, y1] = part.unwrap_or([first, y, last, y]);
            part = Some([x0.min(first), y0.min(y), x1.max(last), y1.max(y)]);
        }
    }
    part.map(|[x0, y0, x1, y1]| [x0, y0, x1 - x0 + 1, y1 - y0 + 1])
}

/// `pictures` (`w` x `h`) cut to the part drawn on in any of them, one size for all; as they are when
/// nothing is.
pub(super) fn trimmed(pictures: Vec<Vec<u8>>, w: u32, h: u32) -> (Vec<Vec<u8>>, u32, u32) {
    let Some([x, y, tw, th]) = drawn_part(&pictures, w) else { return (pictures, w, h) };
    if (tw, th) == (w as usize, h as usize) {
        return (pictures, w, h);
    }
    let cut = |p: &Vec<u8>| -> Vec<u8> {
        let rows = p.chunks(w.max(1) as usize * 4).skip(y).take(th);
        rows.filter_map(|row| row.get(x * 4..(x + tw) * 4)).flatten().copied().collect()
    };
    (pictures.iter().map(cut).collect(), tw as u32, th as u32)
}

/// `pictures` (straight RGBA) in 256 colours, how clear a pixel is counted with its colour (GUESS: so
/// soft edges stay soft): the colours, and each picture's places among them. Fewer colours than that
/// are kept as they are.
pub(super) fn reduced(pictures: &[Vec<u8>]) -> (Vec<[u8; 4]>, Vec<Vec<u8>>) {
    // (what is wholly clear has no colour)
    let colour = |px: &[u8; 4]| if px[3] == 0 { [0; 4] } else { *px };
    let all = || pictures.iter().flat_map(|p| p.as_chunks::<4>().0).map(colour);
    let mut few: std::collections::BTreeSet<[u8; 4]> = std::collections::BTreeSet::from([[0; 4]]);
    for c in all() {
        few.insert(c);
        if few.len() > 256 {
            break;
        }
    }
    let colours: Vec<[u8; 4]> = if few.len() <= 256 {
        few.into_iter().collect()
    } else {
        let step = (all().count() / 200_000).max(1);
        let sample = all().step_by(step).filter(|c| c[3] > 0).collect();
        std::iter::once([0; 4]).chain(median_cut(sample, 255)).collect()
    };
    let mut known: std::collections::HashMap<[u8; 4], u8> = std::collections::HashMap::new();
    let mut place = |c: [u8; 4]| {
        *known.entry(c).or_insert_with(|| {
            let far = |p: &[u8; 4]| p.iter().zip(c).map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum::<u32>();
            // (a clear pixel stays clear, and nothing drawn becomes so)
            let near = colours.iter().enumerate().filter(|(i, _)| (*i == 0) == (c[3] == 0)).min_by_key(|(_, p)| far(p));
            near.map_or(0, |(i, _)| i as u8)
        })
    };
    let places = pictures.iter().map(|p| p.as_chunks::<4>().0.iter().map(|px| place(colour(px))).collect()).collect();
    (colours, places)
}

/// An animated PNG of `pictures` (straight RGBA), each shown 1 / `fps` s, played `loops` times
/// (none: for ever); `reduce`: in 256 colours.
pub(super) fn apng(
    pictures: &[Vec<u8>],
    w: u32,
    h: u32,
    fps: u32,
    loops: Option<u32>,
    reduce: bool,
) -> Result<Vec<u8>, String> {
    let few = reduce.then(|| reduced(pictures));
    let pictures = few.as_ref().map_or(pictures, |(_, p)| p.as_slice());
    let mut out = Vec::new();
    {
        let mut e = png::Encoder::new(&mut out, w.max(1), h.max(1));
        match &few {
            Some((colours, _)) => {
                e.set_color(png::ColorType::Indexed);
                e.set_palette(colours.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>());
                e.set_trns(colours.iter().map(|c| c[3]).collect::<Vec<u8>>());
            }
            None => e.set_color(png::ColorType::Rgba),
        }
        e.set_depth(png::BitDepth::Eight);
        e.set_animated(pictures.len().max(1) as u32, loops.unwrap_or(0)).map_err(|e| e.to_string())?;
        e.set_frame_delay(1, fps.clamp(1, 65535) as u16).map_err(|e| e.to_string())?;
        let mut wr = e.write_header().map_err(|e| e.to_string())?;
        for px in pictures {
            wr.write_image_data(px).map_err(|e| e.to_string())?;
        }
        wr.finish().map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// An animated WebP of `pictures` (straight RGBA), each shown for its turn at `fps`, played `loops`
/// times (none: for ever): each picture encoded lossless on its own, its bitstream chunks wrapped as
/// a frame of the animation (the format's extended container: VP8X, ANIM, one ANMF a picture).
pub(super) fn webp(pictures: &[Vec<u8>], w: u32, h: u32, fps: u32, loops: Option<u32>) -> Result<Vec<u8>, String> {
    let (w, h) = (w.clamp(1, 1 << 24), h.clamp(1, 1 << 24));
    let le24 = |v: u32| v.to_le_bytes()[..3].to_vec();
    let mut vp8x = vec![0x10 | 0x02, 0, 0, 0];
    vp8x.extend(le24(w - 1));
    vp8x.extend(le24(h - 1));
    let mut anim = vec![0u8; 4];
    anim.extend_from_slice(&(loops.unwrap_or(0).min(65535) as u16).to_le_bytes());
    let mut body = b"WEBP".to_vec();
    body.extend(chunk(b"VP8X", &vp8x));
    body.extend(chunk(b"ANIM", &anim));
    for (px, ms) in pictures.iter().zip(webp_durations(pictures.len(), fps)) {
        let mut one = Vec::new();
        image_webp::WebPEncoder::new(&mut one)
            .encode(px, w, h, image_webp::ColorType::Rgba8)
            .map_err(|e| e.to_string())?;
        // the picture's bitstream chunks (its alpha's, its lossy or lossless data), as written
        let mut data = Vec::new();
        let mut at = 12usize;
        while let Some(head) = one.get(at..at + 8) {
            let id = head.get(..4).unwrap_or(&[]);
            let len = head.get(4..8).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) as usize;
            let end = (at + 8 + len + (len & 1)).min(one.len());
            if matches!(id, b"ALPH" | b"VP8 " | b"VP8L") {
                data.extend_from_slice(one.get(at..end).unwrap_or(&[]));
            }
            at = end;
        }
        let mut frame = Vec::new();
        frame.extend(le24(0));
        frame.extend(le24(0));
        frame.extend(le24(w - 1));
        frame.extend(le24(h - 1));
        frame.extend(le24(ms));
        // drawn over nothing (no blending), the canvas left as it is after
        frame.push(0x02);
        frame.extend(data);
        body.extend(chunk(b"ANMF", &frame));
    }
    Ok(chunk(b"RIFF", &body))
}

/// An uncompressed AVI (version 1.0) of `pictures` (straight RGBA) at `fps` (measured: RIFF AVI, a
/// video stream of full frames, "DIB " 24-bit rows bottom up, its frames "00db" with an index; the
/// stream's rate over a scale of 10000, the frames' data from 2048 bytes in).
pub(super) fn avi(pictures: &[Vec<u8>], w: u32, h: u32, fps: u32) -> Vec<u8> {
    let row = ((w * 3).div_ceil(4) * 4) as usize;
    let size = row * h as usize;
    let n = pictures.len() as u32;
    let fps = fps.max(1);
    let le = |v: u32| v.to_le_bytes();
    let mut avih = Vec::new();
    for v in [1_000_000 / fps, size as u32 * fps, 0, 0x10 | 0x800, n, 0, 1, size as u32, w, h, 0, 0, 0, 0] {
        avih.extend_from_slice(&le(v));
    }
    let mut strh = b"vidsDIB ".to_vec();
    for v in [0, 0, 0, 10_000, fps * 10_000, 0, n, size as u32, u32::MAX, 0] {
        strh.extend_from_slice(&le(v));
    }
    strh.extend_from_slice(&[0u8; 8]);
    let mut strf = Vec::new();
    strf.extend_from_slice(&le(40));
    strf.extend_from_slice(&(w as i32).to_le_bytes());
    strf.extend_from_slice(&(h as i32).to_le_bytes());
    strf.extend_from_slice(&1u16.to_le_bytes());
    strf.extend_from_slice(&24u16.to_le_bytes());
    for v in [0, 0, 0, 0, 0, 0] {
        strf.extend_from_slice(&le(v));
    }
    let strl = list(b"strl", &[chunk(b"strh", &strh), chunk(b"strf", &strf)].concat());
    let hdrl = list(b"hdrl", &[chunk(b"avih", &avih), strl].concat());
    // padded so the frames' list starts 2048 bytes in, its "movi" at 2044 (measured)
    let junk = chunk(b"JUNK", &vec![0u8; 2016usize.saturating_sub(hdrl.len())]);
    let mut movi = b"movi".to_vec();
    let mut index = Vec::new();
    for px in pictures {
        let mut body = vec![0u8; size];
        for y in 0..h as usize {
            let src_row = (h as usize - 1 - y) * w as usize * 4;
            for x in 0..w as usize {
                let (Some(&[r, g, b]), Some(d)) =
                    (px.get(src_row + x * 4..src_row + x * 4 + 3), body.get_mut(y * row + x * 3..y * row + x * 3 + 3))
                else {
                    continue;
                };
                d.copy_from_slice(&[b, g, r]);
            }
        }
        let offset = movi.len() as u32;
        index.extend_from_slice(b"00db");
        index.extend_from_slice(&le(0x10));
        index.extend_from_slice(&le(offset));
        index.extend_from_slice(&le(size as u32));
        movi.extend(chunk(b"00db", &body));
    }
    let movi = chunk(b"LIST", &movi);
    let body = [b"AVI ".to_vec(), hdrl, junk, movi, chunk(b"idx1", &index)].concat();
    chunk(b"RIFF", &body)
}

/// The export's file: the pictures (frames from the shown timeline) written as its format says
/// (the sequence's one picture at a time: [`frame_file`]).
pub(super) fn file(doc: &Document, s: &AnimExport) -> Result<Vec<u8>, String> {
    let fps = doc.animation.as_ref().and_then(Animation::timeline).map_or(30, |t| t.fps);
    let frames = s.frames(fps);
    let keep = s.transparency && s.format != AnimFormat::Avi;
    let pictures: Vec<Vec<u8>> = crate::par::map(&frames, |f| pixels(&frame_picture(doc, *f, s.width, s.height), keep));
    match s.format {
        AnimFormat::Gif => Ok(gif(&pictures, s.width, s.height, s.fps, s.loops, s.transparency, s.dither)),
        AnimFormat::Apng => {
            let (pictures, w, h) =
                if s.trim { trimmed(pictures, s.width, s.height) } else { (pictures, s.width, s.height) };
            apng(&pictures, w, h, s.fps, s.loops, s.reduce)
        }
        AnimFormat::Webp => webp(&pictures, s.width, s.height, s.fps, s.loops),
        AnimFormat::Avi => Ok(avi(&pictures, s.width, s.height, s.fps)),
        AnimFormat::Sequence => Err("one picture at a time".into()),
    }
}
