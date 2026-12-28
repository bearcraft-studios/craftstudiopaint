//! File › Export animation: the timeline's frames as pictures (the output frame, scaled), written
//! as an image sequence, an animated GIF, an animated PNG, an animated WebP or an uncompressed AVI movie, each
//! by the measured settings (the output size, the range of frames, the frame rate, the loops). The pictures are
//! made a few at a time and written as they are made: a long animation takes no more memory than a short one.

use craftstudiopaint_engine::animation::Animation;
use craftstudiopaint_engine::document::Document;
use craftstudiopaint_engine::geom::IRect;
use craftstudiopaint_engine::raster::Raster;
use std::io::{BufWriter, Seek, SeekFrom, Write};

#[cfg(test)]
mod at_once;

/// What goes out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimFormat {
    /// One picture a frame, in the format the sequence's list chose.
    Sequence,
    Gif,
    Apng,
    /// An animated WebP (ours lossless).
    Webp,
    Avi,
}

/// The export's settings (measured firsts: GIF and WebP 560 x 420 from a 720 x 540 frame at 8 fps,
/// APNG 320 x 240 at 20 fps, the sequence and the movie the frame's own size at the timeline's rate;
/// GIF loops for ever, APNG once).
#[derive(Clone, Debug, PartialEq)]
pub struct AnimExport {
    pub format: AnimFormat,
    pub width: u32,
    pub height: u32,
    /// The frames from and to, counted from 1 (both kept).
    pub from: u32,
    pub to: u32,
    /// Frames a second written.
    pub fps: u32,
    /// How many times it plays (none: for ever).
    pub loops: Option<u32>,
    pub dither: bool,
    pub transparency: bool,
    /// The APNG's Delete blank spaces: only as much of the pictures as is drawn on goes out, and its
    /// Color reduction: 256 colours, a clear one among them (the official help; both measured on).
    pub trim: bool,
    pub reduce: bool,
    /// The sequence's names: prefix, separator, start number, suffix.
    pub prefix: String,
    pub separator: String,
    pub start: u32,
    pub suffix: String,
}

impl AnimExport {
    /// The firsts for `format` on `doc` (its output frame and timeline).
    pub fn first(format: AnimFormat, doc: &Document) -> AnimExport {
        let a = doc.animation.as_ref();
        let t = a.and_then(Animation::timeline);
        let (fw, fh) = frame_rect(doc).map_or((doc.width, doc.height), |r| (r.width(), r.height()));
        let fps = t.map_or(30, |t| t.fps);
        // measured: GIF 560 wide from 720, APNG 320; scaled to keep the frame's shape
        let (w, out_fps, loops) = match format {
            AnimFormat::Gif => (560.min(fw), 8, None),
            AnimFormat::Apng => (320.min(fw), 20, Some(1)),
            // measured: 560 x 420 at 8 fps, played once, transparency kept
            AnimFormat::Webp => (560.min(fw), 8, Some(1)),
            AnimFormat::Sequence | AnimFormat::Avi => (fw, fps, None),
        };
        let h = ((u64::from(w) * u64::from(fh) + u64::from(fw) / 2) / u64::from(fw.max(1))).max(1) as u32;
        AnimExport {
            format,
            width: w.max(1),
            height: h,
            from: t.map_or(1, |t| t.start + 1),
            to: t.map_or(1, |t| t.end.max(t.start + 1)),
            fps: out_fps,
            loops,
            dither: false,
            transparency: matches!(format, AnimFormat::Apng | AnimFormat::Webp),
            trim: format == AnimFormat::Apng,
            reduce: format == AnimFormat::Apng,
            prefix: t.map_or_else(|| "Frame".to_owned(), |t| t.name.clone()),
            separator: "_".into(),
            start: 0,
            suffix: String::new(),
        }
    }

    /// The timeline frames (from 0) each picture shows: the range sampled at the export's rate
    /// (measured: a 30 fps range at 8 fps shows frames 0, 3, 7, 11 ...: the frame its time has
    /// reached).
    pub fn frames(&self, timeline_fps: u32) -> Vec<u32> {
        let (from, to) = (self.from.max(1) - 1, self.to.max(self.from.max(1)) - 1);
        let len = u64::from(to - from + 1);
        if self.format == AnimFormat::Sequence {
            return (from..=to).collect();
        }
        let (tl, out) = (u64::from(timeline_fps.max(1)), u64::from(self.fps.max(1)));
        // the pictures in the playback time: its frames over the timeline's rate, at the export's
        let n = (len * out).div_ceil(tl).max(1);
        (0..n).map(|k| from + (k * tl / out) as u32).filter(|f| *f <= to).collect()
    }

    /// The playback time in seconds and how many pictures (the dialogs' line).
    pub fn playback(&self, timeline_fps: u32) -> (f64, usize) {
        let len = f64::from(self.to.max(self.from) - self.from + 1);
        (len / f64::from(timeline_fps.max(1)), self.frames(timeline_fps).len())
    }

    /// The sequence's file name for its `k`-th picture (measured: "Timeline 1_0000").
    pub fn file_name(&self, k: u32, extension: &str) -> String {
        format!("{}{}{:04}{}.{}", self.prefix, self.separator, self.start + k, self.suffix, extension)
    }
}

/// The output frame (the whole canvas when none is kept).
pub fn frame_rect(doc: &Document) -> Option<IRect> {
    doc.animation.as_ref().and_then(|a| a.frame).filter(|r| r.width() > 0 && r.height() > 0)
}

/// Frame `frame` (from 0) of the shown timeline as it goes out: the output frame cut from the
/// canvas as exported (no onion skins), scaled to `width` x `height`; premultiplied RGBA.
pub fn frame_picture(doc: &Document, frame: u32, width: u32, height: u32) -> Raster {
    let mut d = doc.clone();
    if let Some(t) = d.animation.as_mut().and_then(Animation::timeline_mut) {
        t.current = frame;
    }
    d.show_frame();
    d.clear_skins();
    // keys move pixels in from the blank space round the output frame, and each layer is read once at
    // its own size: such a frame is worked out whole, then cut and scaled as one picture
    if d.all().iter().any(|l| l.moved.is_some()) {
        d = as_one_picture(&d);
    }
    if let Some(r) = frame_rect(&d).filter(|r| (r.width(), r.height()) != (d.width, d.height) || r.x0 != 0 || r.y0 != 0)
    {
        d = d.cropped(r);
    }
    if (width, height) != (d.width, d.height) && width > 0 && height > 0 {
        d = craftstudiopaint_engine::canvas::resampled(&d, width, height, d.dpi, Default::default());
    }
    crate::files::flattened(&d)
}

/// The document as exports show it made one layer without paper, its output frame kept.
fn as_one_picture(d: &Document) -> Document {
    let picture = crate::files::flattened(d);
    let mut one = Document::new(d.width, d.height, d.dpi);
    one.paper = craftstudiopaint_engine::document::Paper::NONE;
    if let Some(l) = one.layers.first_mut() {
        l.pixels = picture;
    }
    one.animation = d.animation.clone().map(|mut a| {
        // (its tracks name layers no longer there)
        a.timelines.clear();
        a
    });
    one
}

/// Straight RGBA of a picture, or on white when transparency isn't kept.
fn pixels(r: &Raster, transparency: bool) -> Vec<u8> {
    let mut px = crate::files::straight(r);
    if !transparency {
        for p in px.as_chunks_mut::<4>().0 {
            let a = u32::from(p[3]);
            for c in &mut p[..3] {
                *c = ((u32::from(*c) * a + 255 * (255 - a) + 127) / 255) as u8;
            }
            p[3] = 255;
        }
    }
    px
}

// ---- the pictures, a few at a time ----

/// Where an export is written: a file, or bytes in memory.
pub trait Out: Write + Seek {}

impl<T: Write + Seek + ?Sized> Out for T {}

/// The pictures made at once hold at most this many bytes (one is always made), and are at most this many:
/// what an export holds doesn't grow with its length.
const HELD: usize = 96 << 20;
const AT_ONCE: usize = 8;

/// What an export's pictures are made of: each is made when it is its turn, and let go once it is written.
struct Pictures<'a> {
    doc: &'a Document,
    frames: Vec<(usize, u32)>,
    w: u32,
    h: u32,
    transparency: bool,
}

impl Pictures<'_> {
    /// `make` of each picture (which one, its straight RGBA), several on as many threads, handed to `take` in
    /// their order.
    fn each<R: Send>(
        &self,
        make: impl Fn(usize, Vec<u8>) -> R + Sync,
        mut take: impl FnMut(R) -> Result<(), String>,
    ) -> Result<(), String> {
        let one = self.w as usize * self.h as usize * 4;
        for some in self.frames.chunks((HELD / one.max(1)).clamp(1, AT_ONCE)) {
            let made = crate::par::map(some, |(k, f)| {
                make(*k, pixels(&frame_picture(self.doc, *f, self.w, self.h), self.transparency))
            });
            made.into_iter().try_for_each(&mut take)?;
        }
        Ok(())
    }
}

fn told(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// A size as the 32 bits RIFF files keep it in; beyond them there is no such file.
fn riff_size(n: u64) -> Result<u32, String> {
    let large = "The file would be larger than 4 GB, the most its format holds. Make it smaller or shorter.";
    u32::try_from(n).map_err(|_| large.to_owned())
}

// ---- GIF ----

/// Every how many pixels of `total` one is looked at for a palette.
fn sample_step(total: usize) -> usize {
    (total / 200_000).max(1)
}

/// Every `step`-th pixel of picture `k` (all of one size, counted through all of them).
fn sampled(px: &[u8], k: usize, step: usize) -> impl Iterator<Item = &[u8; 4]> {
    let px = px.as_chunks::<4>().0;
    let before = k * px.len();
    px.iter().skip(before.next_multiple_of(step) - before).step_by(step)
}

/// A palette of up to `most` colours for the pictures (clear pixels left out), by median cut over a
/// sample.
fn palette(pictures: &Pictures, most: usize) -> Result<Vec<[u8; 3]>, String> {
    let step = sample_step(pictures.frames.len() * pictures.w as usize * pictures.h as usize);
    let mut sample: Vec<[u8; 3]> = Vec::new();
    let some = |k: usize, px: Vec<u8>| -> Vec<[u8; 3]> {
        sampled(&px, k, step).filter(|p| p[3] >= 128).map(|p| [p[0], p[1], p[2]]).collect()
    };
    pictures.each(some, |s| {
        sample.extend(s);
        Ok(())
    })?;
    Ok(median_cut(sample, most))
}

/// `sample` as at most `most` colours (its boxes' means), by median cut; one of zeros without any.
fn median_cut<const N: usize>(sample: Vec<[u8; N]>, most: usize) -> Vec<[u8; N]> {
    if sample.is_empty() {
        return vec![[0; N]];
    }
    let mut boxes: Vec<Vec<[u8; N]>> = vec![sample];
    while boxes.len() < most {
        // the box with the widest channel spread splits at its median
        let mut best: Option<(usize, usize, u8)> = None;
        for (i, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            for c in 0..N {
                let (lo, hi) =
                    b.iter().fold((255u8, 0u8), |(lo, hi), p| (lo.min(channel(p, c)), hi.max(channel(p, c))));
                let spread = hi - lo;
                if spread > 0 && best.is_none_or(|(_, _, s)| spread > s) {
                    best = Some((i, c, spread));
                }
            }
        }
        let Some((i, c, _)) = best else { break };
        let mut b = boxes.swap_remove(i);
        b.sort_unstable_by_key(|p| channel(p, c));
        let half = b.split_off(b.len() / 2);
        boxes.push(b);
        boxes.push(half);
    }
    boxes
        .iter()
        .filter(|b| !b.is_empty())
        .map(|b| {
            let n = b.len() as u64;
            std::array::from_fn(|c| (b.iter().map(|p| u64::from(channel(p, c))).sum::<u64>() / n) as u8)
        })
        .collect()
}

/// A colour's channel `c` (none past its last: 0).
fn channel<const N: usize>(p: &[u8; N], c: usize) -> u8 {
    p.get(c).copied().unwrap_or(0)
}

fn nearest(pal: &[[u8; 3]], c: [i32; 3]) -> usize {
    let mut best = (0usize, i32::MAX);
    for (i, p) in pal.iter().enumerate() {
        let d = (0..3).map(|k| {
            let v = c.get(k).copied().unwrap_or(0) - i32::from(p.get(k).copied().unwrap_or(0));
            v * v
        });
        let d: i32 = d.sum();
        if d < best.1 {
            best = (i, d);
        }
    }
    best.0
}

/// A picture's palette indices (`clear` for clear pixels when there is one), dithered (Floyd and
/// Steinberg) when asked.
fn indices(px: &[u8], w: usize, h: usize, pal: &[[u8; 3]], clear: Option<u8>, dither: bool) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    let mut err = vec![[0i32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let Some(p) = px.get(i * 4..i * 4 + 4) else { continue };
            if let Some(c) = clear
                && p.get(3).copied().unwrap_or(0) < 128
            {
                if let Some(o) = out.get_mut(i) {
                    *o = c;
                }
                continue;
            }
            let e = err.get(i).copied().unwrap_or([0; 3]);
            let want = [0, 1, 2]
                .map(|k| (i32::from(p.get(k).copied().unwrap_or(0)) + e.get(k).copied().unwrap_or(0)).clamp(0, 255));
            let n = nearest(pal, want);
            if let Some(o) = out.get_mut(i) {
                *o = n as u8;
            }
            if dither {
                let got = pal.get(n).copied().unwrap_or([0; 3]);
                let d =
                    [0, 1, 2].map(|k| want.get(k).copied().unwrap_or(0) - i32::from(got.get(k).copied().unwrap_or(0)));
                let mut spread = |dx: isize, dy: usize, k16: i32| {
                    let (nx, ny) = (x as isize + dx, y + dy);
                    if nx < 0 || nx as usize >= w || ny >= h {
                        return;
                    }
                    if let Some(t) = err.get_mut(ny * w + nx as usize) {
                        for (t, d) in t.iter_mut().zip(d) {
                            *t += d * k16 / 16;
                        }
                    }
                };
                spread(1, 0, 7);
                spread(-1, 1, 3);
                spread(0, 1, 5);
                spread(1, 1, 1);
            }
        }
    }
    out
}

/// GIF's packing of indices (`min` bits a code to start, codes growing to 12 bits, cleared when the
/// table fills).
fn lzw(data: &[u8], min: u8) -> Vec<u8> {
    let clear = 1u32 << min;
    let end = clear + 1;
    let mut out = Vec::new();
    let (mut acc, mut nbits) = (0u32, 0u32);
    let mut width = u32::from(min) + 1;
    let mut put = |code: u32, width: u32, out: &mut Vec<u8>| {
        acc |= code << nbits;
        nbits += width;
        while nbits >= 8 {
            out.push((acc & 0xFF) as u8);
            acc >>= 8;
            nbits -= 8;
        }
    };
    let mut table: std::collections::HashMap<(u32, u8), u32> = std::collections::HashMap::new();
    let mut next = end + 1;
    put(clear, width, &mut out);
    let mut prefix: Option<u32> = None;
    for &b in data {
        match prefix {
            None => prefix = Some(u32::from(b)),
            Some(p) => {
                if let Some(&c) = table.get(&(p, b)) {
                    prefix = Some(c);
                } else {
                    put(p, width, &mut out);
                    if next < 4096 {
                        table.insert((p, b), next);
                        next += 1;
                        if next > (1 << width) && width < 12 {
                            width += 1;
                        }
                    } else {
                        put(clear, width, &mut out);
                        table.clear();
                        next = end + 1;
                        width = u32::from(min) + 1;
                    }
                    prefix = Some(u32::from(b));
                }
            }
        }
    }
    if let Some(p) = prefix {
        put(p, width, &mut out);
        if next < 4096 && next >= (1 << width) && width < 12 {
            width += 1;
        }
    }
    put(end, width, &mut out);
    if nbits > 0 {
        out.push((acc & 0xFF) as u8);
    }
    out
}

/// The pictures' delays in hundredths of a second at `fps` (measured at 8 fps: 12, 13, 12, 13 ...:
/// each picture's time rounded down, the differences kept).
pub fn gif_delays(n: usize, fps: u32) -> Vec<u16> {
    let at = |k: usize| (k as u64 * 100) / u64::from(fps.max(1));
    (0..n).map(|k| (at(k + 1) - at(k)).min(u64::from(u16::MAX)) as u16).collect()
}

/// An animated GIF of the pictures.
fn gif(out: &mut dyn Out, pictures: &Pictures, x: &AnimExport) -> Result<(), String> {
    let clear = x.transparency.then_some(255u8);
    let pal = palette(pictures, if x.transparency { 255 } else { 256 })?;
    let mut table = [[0u8; 3]; 256];
    for (slot, c) in table.iter_mut().zip(&pal) {
        *slot = *c;
    }
    let (w, h) = (pictures.w, pictures.h);
    let size = [(w.min(65535) as u16).to_le_bytes(), (h.min(65535) as u16).to_le_bytes()].concat();
    let mut head = b"GIF89a".to_vec();
    head.extend_from_slice(&size);
    head.extend_from_slice(&[0xF7, 0, 0]);
    head.extend(table.iter().flatten());
    // loops: NETSCAPE2.0 (0: for ever; GIF counts repeats after the first)
    let repeats = x.loops.map_or(0, |n| n.saturating_sub(1).max(1)).min(65535) as u16;
    if x.loops != Some(1) {
        head.extend_from_slice(&[0x21, 0xFF, 0x0B]);
        head.extend_from_slice(b"NETSCAPE2.0");
        head.extend_from_slice(&[0x03, 0x01]);
        head.extend_from_slice(&repeats.to_le_bytes());
        head.push(0);
    }
    out.write_all(&head).map_err(told)?;
    let delays = gif_delays(pictures.frames.len(), x.fps);
    let one = |k: usize, px: Vec<u8>| {
        let packed = if clear.is_some() { 0x09 } else { 0x04 };
        let mut out = vec![0x21, 0xF9, 0x04, packed];
        out.extend_from_slice(&delays.get(k).copied().unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&[clear.unwrap_or(0), 0]);
        out.push(0x2C);
        out.extend_from_slice(&[0, 0, 0, 0]);
        out.extend_from_slice(&size);
        out.push(0);
        let idx = indices(&px, w as usize, h as usize, &pal, clear, x.dither);
        out.push(8);
        for block in lzw(&idx, 8).chunks(255) {
            out.push(block.len() as u8);
            out.extend_from_slice(block);
        }
        out.push(0);
        out
    };
    pictures.each(one, |b| out.write_all(&b).map_err(told))?;
    out.write_all(&[0x3B]).map_err(told)
}

// ---- APNG ----

/// A colour as the APNG's 256 count it: what is wholly clear has none.
fn counted(px: &[u8; 4]) -> [u8; 4] {
    if px[3] == 0 { [0; 4] } else { *px }
}

/// A part of a picture: its left, its top, its width and its height.
type Part = [usize; 4];

/// What the APNG's checks need to know of all the pictures before the first is written.
#[derive(Default)]
struct Looked {
    /// The part drawn on in any of them (its left, its top, its last column and row); none when nothing is.
    drawn: Option<[usize; 4]>,
    /// Their colours while they are 256 or fewer (one more: there are more).
    few: std::collections::BTreeSet<[u8; 4]>,
}

impl Looked {
    /// One picture `across` pixels wide.
    fn at(px: &[u8], across: usize, colours: bool) -> Looked {
        let mut l = Looked { drawn: None, few: std::collections::BTreeSet::from([[0; 4]]) };
        for (y, row) in px.chunks(across.max(1) * 4).enumerate() {
            let row = row.as_chunks::<4>().0;
            let Some(first) = row.iter().position(|p| p[3] > 0) else { continue };
            let last = row.iter().rposition(|p| p[3] > 0).unwrap_or(first);
            l.reach([first, y, last, y]);
            let mut before = [0; 4];
            for p in row {
                let c = counted(p);
                if colours && c != before && l.few.len() <= 256 {
                    l.few.insert(c);
                }
                before = c;
            }
        }
        l
    }

    fn reach(&mut self, [a, b, c, d]: [usize; 4]) {
        let [x0, y0, x1, y1] = self.drawn.unwrap_or([a, b, c, d]);
        self.drawn = Some([x0.min(a), y0.min(b), x1.max(c), y1.max(d)]);
    }

    fn add(&mut self, other: Looked) {
        if let Some(d) = other.drawn {
            self.reach(d);
        }
        for c in other.few {
            if self.few.len() > 256 {
                break;
            }
            self.few.insert(c);
        }
    }
}

/// The `part` of a picture `across` pixels wide.
fn cut_to(px: Vec<u8>, across: usize, [x, y, w, h]: Part) -> Vec<u8> {
    if x == 0 && w == across && y == 0 && px.len() == w * h * 4 {
        return px;
    }
    let rows = px.chunks(across.max(1) * 4).skip(y).take(h);
    rows.filter_map(|row| row.get(x * 4..(x + w) * 4)).flatten().copied().collect()
}

/// At most 256 colours for the pictures' `part` (`few`: theirs, kept as they are while there are no more),
/// how clear a pixel is counted with its colour (GUESS: so soft edges stay soft); clear is the first.
fn colours_of(
    pictures: &Pictures,
    few: std::collections::BTreeSet<[u8; 4]>,
    part: Part,
) -> Result<Vec<[u8; 4]>, String> {
    if few.len() <= 256 {
        return Ok(few.into_iter().collect());
    }
    let step = sample_step(pictures.frames.len() * part[2] * part[3]);
    let mut sample: Vec<[u8; 4]> = Vec::new();
    let some = |k: usize, px: Vec<u8>| -> Vec<[u8; 4]> {
        let px = cut_to(px, pictures.w as usize, part);
        sampled(&px, k, step).filter(|p| p[3] > 0).copied().collect()
    };
    pictures.each(some, |s| {
        sample.extend(s);
        Ok(())
    })?;
    Ok(std::iter::once([0; 4]).chain(median_cut(sample, 255)).collect())
}

/// Each pixel's place among `colours`.
fn places(px: &[u8], colours: &[[u8; 4]]) -> Vec<u8> {
    let mut known: std::collections::HashMap<[u8; 4], u8> = std::collections::HashMap::new();
    let mut place = |c: [u8; 4]| {
        *known.entry(c).or_insert_with(|| {
            let far = |p: &[u8; 4]| p.iter().zip(c).map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum::<u32>();
            // (a clear pixel stays clear, and nothing drawn becomes so)
            let near = colours.iter().enumerate().filter(|(i, _)| (*i == 0) == (c[3] == 0)).min_by_key(|(_, p)| far(p));
            near.map_or(0, |(i, _)| i as u8)
        })
    };
    px.as_chunks::<4>().0.iter().map(|p| place(counted(p))).collect()
}

/// An animated PNG of the pictures, each shown 1 / fps s; cut to what is drawn on in any of them, and in 256
/// colours, as its checks say.
fn apng(out: &mut dyn Out, pictures: &Pictures, x: &AnimExport) -> Result<(), String> {
    let across = pictures.w as usize;
    let mut looked = Looked::default();
    if x.trim || x.reduce {
        pictures.each(
            |_, px| Looked::at(&px, across, x.reduce),
            |l| {
                looked.add(l);
                Ok(())
            },
        )?;
    }
    let part = match looked.drawn {
        Some([x0, y0, x1, y1]) if x.trim => [x0, y0, x1 - x0 + 1, y1 - y0 + 1],
        _ => [0, 0, across, pictures.h as usize],
    };
    let colours = if x.reduce { Some(colours_of(pictures, looked.few, part)?) } else { None };
    let mut e = png::Encoder::new(out, (part[2] as u32).max(1), (part[3] as u32).max(1));
    match &colours {
        Some(colours) => {
            e.set_color(png::ColorType::Indexed);
            e.set_palette(colours.iter().flat_map(|c| [c[0], c[1], c[2]]).collect::<Vec<u8>>());
            e.set_trns(colours.iter().map(|c| c[3]).collect::<Vec<u8>>());
        }
        None => e.set_color(png::ColorType::Rgba),
    }
    e.set_depth(png::BitDepth::Eight);
    e.set_animated(pictures.frames.len().max(1) as u32, x.loops.unwrap_or(0)).map_err(told)?;
    e.set_frame_delay(1, x.fps.clamp(1, 65535) as u16).map_err(told)?;
    let mut wr = e.write_header().map_err(told)?;
    let one = |_: usize, px: Vec<u8>| {
        let px = cut_to(px, across, part);
        match &colours {
            Some(c) => places(&px, c),
            None => px,
        }
    };
    pictures.each(one, |px| wr.write_image_data(&px).map_err(told))?;
    wr.finish().map_err(told)
}

// ---- WebP ----

/// How long each of `n` pictures shows at `fps`, in ms: the time each picture's turn comes, rounded
/// down (as the GIF's, in its finer steps).
pub fn webp_durations(n: usize, fps: u32) -> Vec<u32> {
    let at = |k: usize| (k as u64 * 1000) / u64::from(fps.max(1));
    (0..n).map(|k| (at(k + 1) - at(k)).min(0xFF_FFFF) as u32).collect()
}

/// An animated WebP of the pictures, each shown for its turn: each picture encoded lossless on its own, its
/// bitstream chunks wrapped as a frame of the animation (the format's extended container: VP8X, ANIM, one
/// ANMF a picture). The file's size, in its head, is written last.
fn webp(out: &mut dyn Out, pictures: &Pictures, x: &AnimExport) -> Result<(), String> {
    let (w, h) = (pictures.w.clamp(1, 1 << 24), pictures.h.clamp(1, 1 << 24));
    let le24 = |v: u32| v.to_le_bytes()[..3].to_vec();
    let mut vp8x = vec![0x10 | 0x02, 0, 0, 0];
    vp8x.extend(le24(w - 1));
    vp8x.extend(le24(h - 1));
    let mut anim = vec![0u8; 4];
    anim.extend_from_slice(&(x.loops.unwrap_or(0).min(65535) as u16).to_le_bytes());
    let mut head = b"RIFF\0\0\0\0WEBP".to_vec();
    head.extend(chunk(b"VP8X", &vp8x));
    head.extend(chunk(b"ANIM", &anim));
    out.write_all(&head).map_err(told)?;
    let mut size = head.len() as u64 - 8;
    let turns = webp_durations(pictures.frames.len(), x.fps);
    let frame = |k: usize, px: Vec<u8>| -> Result<Vec<u8>, String> {
        let mut one = Vec::new();
        image_webp::WebPEncoder::new(&mut one).encode(&px, w, h, image_webp::ColorType::Rgba8).map_err(told)?;
        let mut frame = Vec::new();
        frame.extend(le24(0));
        frame.extend(le24(0));
        frame.extend(le24(w - 1));
        frame.extend(le24(h - 1));
        frame.extend(le24(turns.get(k).copied().unwrap_or(0)));
        // drawn over nothing (no blending), the canvas left as it is after
        frame.push(0x02);
        // the picture's bitstream chunks (its alpha's, its lossy or lossless data), as written
        let mut at = 12usize;
        while let Some(head) = one.get(at..at + 8) {
            let id = head.get(..4).unwrap_or(&[]);
            let len = head.get(4..8).and_then(|b| b.try_into().ok()).map_or(0, u32::from_le_bytes) as usize;
            let end = (at + 8 + len + (len & 1)).min(one.len());
            if matches!(id, b"ALPH" | b"VP8 " | b"VP8L") {
                frame.extend_from_slice(one.get(at..end).unwrap_or(&[]));
            }
            at = end;
        }
        Ok(chunk(b"ANMF", &frame))
    };
    pictures.each(frame, |f| {
        let f = f?;
        size += f.len() as u64;
        riff_size(size)?;
        out.write_all(&f).map_err(told)
    })?;
    out.seek(SeekFrom::Start(4)).map_err(told)?;
    out.write_all(&riff_size(size)?.to_le_bytes()).map_err(told)
}

// ---- AVI ----

fn chunk(id: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut c = id.to_vec();
    c.extend_from_slice(&(body.len() as u32).to_le_bytes());
    c.extend_from_slice(body);
    if body.len() % 2 == 1 {
        c.push(0);
    }
    c
}

fn list(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut b = kind.to_vec();
    b.extend_from_slice(body);
    chunk(b"LIST", &b)
}

/// An uncompressed AVI (version 1.0) of the pictures (measured: RIFF AVI, a video stream of full frames,
/// "DIB " 24-bit rows bottom up, its frames "00db" with an index; the stream's rate over a scale of 10000, the
/// frames' data from 2048 bytes in).
fn avi(out: &mut dyn Out, pictures: &Pictures, x: &AnimExport) -> Result<(), String> {
    let (w, h) = (pictures.w, pictures.h);
    let row = (w as usize * 3).next_multiple_of(4);
    let size = row * h as usize;
    let n = pictures.frames.len() as u32;
    // each frame with its head (its size is even: nothing pads it), all of them behind "movi", and the index
    let one = size as u64 + 8;
    let (movi, index) = (4 + u64::from(n) * one, u64::from(n) * 16);
    let whole = riff_size(2044 - 8 + movi + 8 + index)?;
    let size32 = riff_size(size as u64)?;
    let fps = x.fps.max(1);
    let le = |v: u32| v.to_le_bytes();
    let mut avih = Vec::new();
    for v in [1_000_000 / fps, size32.saturating_mul(fps), 0, 0x10 | 0x800, n, 0, 1, size32, w, h, 0, 0, 0, 0] {
        avih.extend_from_slice(&le(v));
    }
    let mut strh = b"vidsDIB ".to_vec();
    for v in [0, 0, 0, 10_000, fps.saturating_mul(10_000), 0, n, size32, u32::MAX, 0] {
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
    let head = [b"RIFF", &le(whole)[..], b"AVI ", &hdrl, &junk, b"LIST", &le(riff_size(movi)?), b"movi"].concat();
    debug_assert_eq!(head.len(), 2048);
    out.write_all(&head).map_err(told)?;
    let frame = |_: usize, px: Vec<u8>| {
        let mut body = b"00db".to_vec();
        body.extend_from_slice(&le(size32));
        body.resize(8 + size, 0);
        let rows = px.chunks_exact(w.max(1) as usize * 4).rev();
        for (to, from) in body.get_mut(8..).unwrap_or(&mut []).chunks_exact_mut(row.max(1)).zip(rows) {
            for (d, p) in to.as_chunks_mut::<3>().0.iter_mut().zip(from.as_chunks::<4>().0) {
                *d = [p[2], p[1], p[0]];
            }
        }
        body
    };
    pictures.each(frame, |b| out.write_all(&b).map_err(told))?;
    let mut idx = b"idx1".to_vec();
    idx.extend_from_slice(&le(riff_size(index)?));
    for k in 0..u64::from(n) {
        idx.extend_from_slice(b"00db");
        idx.extend_from_slice(&le(0x10));
        idx.extend_from_slice(&le(riff_size(4 + k * one)?));
        idx.extend_from_slice(&le(size32));
    }
    out.write_all(&idx).map_err(told)
}

/// The export written to `out` (from its start): the pictures (frames from the shown timeline) as its format
/// says, a few held at a time however many there are; the sequence's one picture at a time: [`frame_file`].
pub fn write_file(doc: &Document, s: &AnimExport, out: &mut dyn Out) -> Result<(), String> {
    let fps = doc.animation.as_ref().and_then(Animation::timeline).map_or(30, |t| t.fps);
    let pictures = Pictures {
        doc,
        frames: s.frames(fps).into_iter().enumerate().collect(),
        w: s.width.max(1),
        h: s.height.max(1),
        transparency: s.transparency && s.format != AnimFormat::Avi,
    };
    let mut out = BufWriter::new(out);
    match s.format {
        AnimFormat::Gif => gif(&mut out, &pictures, s)?,
        AnimFormat::Apng => apng(&mut out, &pictures, s)?,
        AnimFormat::Webp => webp(&mut out, &pictures, s)?,
        AnimFormat::Avi => avi(&mut out, &pictures, s)?,
        AnimFormat::Sequence => return Err("one picture at a time".into()),
    }
    out.flush().map_err(told)
}

/// [`write_file`]'s bytes.
#[cfg(test)]
pub fn file(doc: &Document, s: &AnimExport) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    write_file(doc, s, &mut out)?;
    Ok(out.into_inner())
}

/// The image sequence's picture for frame `frame` as a picture file of `kind`.
pub fn frame_file(doc: &Document, s: &AnimExport, frame: u32, kind: crate::ui::FileKind) -> Result<Vec<u8>, String> {
    let picture = frame_picture(doc, frame, s.width, s.height);
    let d = Document::from_parts(
        picture.width(),
        picture.height(),
        doc.dpi,
        craftstudiopaint_engine::document::Paper::NONE,
        {
            let mut l = Document::new(picture.width(), picture.height(), doc.dpi).layers;
            if let Some(first) = l.first_mut() {
                first.pixels = picture;
            }
            l
        },
    );
    crate::files::export_bytes(&d, kind, &crate::files::ExportOptions::default())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::Editor;
    use crate::editor::animating::AnimationWork;

    fn work() -> Editor {
        let mut doc = AnimationWork::default().document();
        // cel 1 black on the frame's top left, cel 2 at frame 2 (index 1), cel 3 at frame 5 (index 4)
        let one = doc.all().iter().find(|l| l.name == "1").unwrap().id;
        doc.layer_mut(one).unwrap().pixels.set_pixel(80, 60, [0, 0, 0, 255]);
        let mut e = Editor::new(doc);
        e.new_animation_cel();
        e.go_to_frame(4);
        e.new_animation_cel();
        e
    }

    #[test]
    fn the_firsts_and_the_frames_sampled_are_as_measured() {
        let e = work();
        let gif = AnimExport::first(AnimFormat::Gif, e.document());
        assert_eq!((gif.width, gif.height, gif.from, gif.to, gif.fps, gif.loops), (560, 420, 1, 120, 8, None));
        let png = AnimExport::first(AnimFormat::Apng, e.document());
        assert_eq!((png.width, png.height, png.fps, png.loops), (320, 240, 20, Some(1)));
        let seq = AnimExport::first(AnimFormat::Sequence, e.document());
        assert_eq!((seq.width, seq.height, seq.fps), (720, 540, 30));
        assert_eq!(seq.file_name(0, "png"), "Timeline 1_0000.png", "measured: Timeline 1_0000");
        // 120 frames at 30 fps written at 8 fps: 32 pictures, 4.0 s (measured)
        assert_eq!(gif.playback(30), (4.0, 32));
        assert_eq!(png.playback(30).1, 80);
        assert_eq!(&gif.frames(30)[..4], [0, 3, 7, 11], "the frame each picture's time has reached (measured)");
        assert_eq!(gif_delays(4, 8), [12, 13, 12, 13], "measured 120 and 130 ms in turn");
    }

    #[test]
    fn an_apng_keeps_what_is_drawn_on_alone_and_256_colours_as_its_checks_say() {
        let mut e = work();
        // no paper, one dot at (80, 60) of the canvas on cel 1, one at (300, 200) on cel 3
        e.document_for_test().paper.visible = false;
        let three = e.document().all().iter().find(|l| l.name == "3").unwrap().id;
        e.document_for_test().layer_mut(three).unwrap().pixels.set_pixel(300, 200, [128, 0, 0, 128]);
        let mut s = AnimExport::first(AnimFormat::Apng, e.document());
        assert!(s.trim && s.reduce, "both measured on");
        (s.width, s.height, s.to, s.fps) = (720, 540, 8, 30);
        let read = |s: &AnimExport| {
            let bytes = file(e.document(), s).unwrap();
            let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
            let i = r.info();
            let (size, colour) = ((i.width, i.height), i.color_type);
            let clear = i.trns.as_ref().map(|t| t.to_vec());
            let mut first = vec![0; r.output_buffer_size().unwrap()];
            r.next_frame(&mut first).unwrap();
            (size, colour, clear, first)
        };
        let (size, colour, clear, first) = read(&s);
        // from (8, 6) to (228, 146) of the frame, both cels' parts in one size
        assert_eq!(size, (221, 141), "as much as any picture is drawn on");
        assert_eq!(colour, png::ColorType::Indexed);
        let clear = clear.expect("how clear each colour is");
        assert_eq!(clear, [0, 255, 128], "clear, black, half of red: as they were");
        assert_eq!((first[0], first[1]), (1, 0), "cel 1's dot in the corner, nothing beside it");
        s.trim = false;
        s.reduce = false;
        let (size, colour, _, first) = read(&s);
        assert_eq!((size, colour), ((720, 540), png::ColorType::Rgba));
        assert_eq!(&first[(6 * 720 + 8) * 4..][..8], [0, 0, 0, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn many_colours_become_256_with_clear_pixels_clear_and_soft_edges_soft() {
        let picture: Vec<u8> = (0..64u32 * 64)
            .flat_map(|i| [(i % 64 * 4) as u8, (i / 64 * 4) as u8, 90, if i % 64 < 8 { 0 } else { (i / 64 * 4) as u8 }])
            .collect();
        let mut looked = Looked::at(&picture, 64, true);
        assert!(looked.few.len() > 256);
        let sample = picture.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).copied().collect();
        let colours: Vec<[u8; 4]> = std::iter::once([0; 4]).chain(median_cut(sample, 255)).collect();
        let placed = places(&picture, &colours);
        assert!(colours.len() <= 256, "{}", colours.len());
        for (px, place) in picture.as_chunks::<4>().0.iter().zip(&placed) {
            let c = colours[usize::from(*place)];
            assert_eq!(px[3] == 0, c[3] == 0, "{px:?} became {c:?}");
            assert!(px[3] == 0 || px[3].abs_diff(c[3]) < 40, "{px:?} became {c:?}");
        }
        looked.add(Looked::at(&[0; 16], 2, true));
        assert_eq!((looked.drawn, Looked::at(&[0; 16], 2, true).drawn), (Some([8, 1, 63, 63]), None));
    }

    /// `work` with a hundred steps of colour, soft and hard, on cel 3 and the paper hidden.
    fn colourful() -> Editor {
        let mut e = work();
        e.document_for_test().paper.visible = false;
        let three = e.document().all().iter().find(|l| l.name == "3").unwrap().id;
        let doc = e.document_for_test();
        for (x, y) in (0..90u32).flat_map(|x| (0..70u32).map(move |y| (x, y))) {
            let a = if x < 45 { 255 } else { 255 - (x * 2) as u8 };
            let c = |v: u32| (v * u32::from(a) / 255) as u8;
            doc.layer_mut(three).unwrap().pixels.set_pixel(200 + x, 150 + y, [c(x * 2), c(y * 3), c(x + y), a]);
        }
        e
    }

    #[test]
    fn the_files_written_picture_by_picture_are_those_of_all_at_once() {
        let e = colourful();
        for format in [AnimFormat::Gif, AnimFormat::Apng, AnimFormat::Webp, AnimFormat::Avi] {
            let mut x = AnimExport::first(format, e.document());
            // more pictures than are held at once, an odd width
            (x.width, x.height, x.to, x.fps) = (181, 137, 21, 30);
            assert!(x.frames(30).len() > AT_ONCE * 2);
            for k in 0..8 {
                (x.transparency, x.dither, x.loops) = (k & 1 > 0, k & 2 > 0, [None, Some(1), Some(3)][k % 3]);
                (x.trim, x.reduce) = (k & 2 > 0, k & 4 > 0);
                let (now, all) = (file(e.document(), &x).unwrap(), at_once::file(e.document(), &x).unwrap());
                assert!(now == all, "{x:?}: {} bytes for {}", now.len(), all.len());
            }
        }
    }

    #[test]
    fn a_movie_past_what_its_format_holds_is_refused_before_anything_is_written() {
        let e = work();
        let mut x = AnimExport::first(AnimFormat::Avi, e.document());
        (x.width, x.height) = (20_000, 20_000);
        let mut out = std::io::Cursor::new(Vec::new());
        assert!(write_file(e.document(), &x, &mut out).is_err_and(|e| e.contains("4 GB")));
        assert!(out.into_inner().is_empty());
    }

    #[test]
    fn a_frame_goes_out_as_the_output_frame_with_the_cel_it_shows() {
        let e = work();
        let p = frame_picture(e.document(), 0, 720, 540);
        assert_eq!((p.width(), p.height()), (720, 540));
        // canvas (80, 60) is (8, 6) in the frame (72 and 54 of blank space)
        assert_eq!(p.pixel(8, 6), [0, 0, 0, 255]);
        let later = frame_picture(e.document(), 4, 720, 540);
        assert_eq!(later.pixel(8, 6), [255, 255, 255, 255], "cel 3 shows there: cel 1's dot is gone");
    }

    #[test]
    fn the_gif_reads_back_with_its_pictures_delays_and_loops() {
        let e = work();
        let mut s = AnimExport::first(AnimFormat::Gif, e.document());
        s.to = 12;
        let bytes = file(e.document(), &s).unwrap();
        assert_eq!(&bytes[..6], b"GIF89a");
        assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 560);
        assert_eq!(bytes.windows(11).filter(|w| *w == b"NETSCAPE2.0").count(), 1, "loops for ever");
        // one picture for each 1/8 s of 12 frames at 30 fps: 4 (0, 3, 7, 11)
        assert_eq!(bytes.windows(2).filter(|w| *w == [0x21, 0xF9]).count(), 4);
        assert_eq!(*bytes.last().unwrap(), 0x3B);
        // our own packing unpacked again
        let data = [0u8, 0, 0, 1, 1, 2, 2, 2, 2, 2, 7, 255, 0, 0, 0];
        assert_eq!(unlzw(&lzw(&data, 8), 8), data);
        let long: Vec<u8> = (0..20_000u32).map(|i| ((i * 7919) % 251) as u8).collect();
        assert_eq!(unlzw(&lzw(&long, 8), 8), long, "past the table's 4096 codes");
    }

    /// GIF's packing undone (for the test).
    fn unlzw(packed: &[u8], min: u8) -> Vec<u8> {
        let clear = 1u32 << min;
        let mut table: Vec<Vec<u8>> = (0..clear).map(|i| vec![i as u8]).collect();
        table.push(Vec::new());
        table.push(Vec::new());
        let mut width = u32::from(min) + 1;
        let (mut acc, mut nbits, mut pos) = (0u32, 0u32, 0usize);
        let mut out = Vec::new();
        let mut prev: Option<Vec<u8>> = None;
        loop {
            while nbits < width {
                acc |= u32::from(packed[pos]) << nbits;
                pos += 1;
                nbits += 8;
            }
            let code = acc & ((1 << width) - 1);
            acc >>= width;
            nbits -= width;
            if code == clear {
                table.truncate(clear as usize + 2);
                width = u32::from(min) + 1;
                prev = None;
                continue;
            }
            if code == clear + 1 {
                return out;
            }
            let entry = if (code as usize) < table.len() {
                table[code as usize].clone()
            } else {
                let mut p = prev.clone().unwrap();
                p.push(p[0]);
                p
            };
            out.extend_from_slice(&entry);
            if let Some(mut p) = prev {
                p.push(entry[0]);
                table.push(p);
                if table.len() == (1 << width) as usize && width < 12 {
                    width += 1;
                }
            }
            prev = Some(entry);
        }
    }

    #[test]
    fn the_apng_and_the_avi_are_laid_out_as_their_formats_say() {
        let e = work();
        let mut s = AnimExport::first(AnimFormat::Apng, e.document());
        s.to = 6;
        let bytes = file(e.document(), &s).unwrap();
        let d = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
        let anim = d.info().animation_control.unwrap();
        // 6 frames at 30 fps written at 20 fps: 4 pictures, played once
        assert_eq!((anim.num_frames, anim.num_plays), (4, 1));
        let mut a = AnimExport::first(AnimFormat::Avi, e.document());
        a.to = 3;
        a.width = 72;
        a.height = 54;
        let avi = file(e.document(), &a).unwrap();
        assert_eq!(&avi[..4], b"RIFF");
        assert_eq!(&avi[8..12], b"AVI ");
        assert_eq!(u32::from_le_bytes(avi[4..8].try_into().unwrap()) as usize, avi.len() - 8);
        let movi = avi.windows(4).position(|w| w == b"movi").unwrap();
        assert_eq!(movi, 2044, "the frames' list from 2048 bytes in (measured)");
        assert_eq!(avi.windows(4).filter(|w| *w == b"00db").count(), 3 * 2, "three frames, each indexed");
        let strf = avi.windows(4).position(|w| w == b"strf").unwrap();
        assert_eq!(u16::from_le_bytes(avi[strf + 22..strf + 24].try_into().unwrap()), 24, "24-bit rows");
    }

    #[test]
    fn an_animated_webp_reads_back_with_its_pictures_turns_and_loops() {
        let e = work();
        let mut s = AnimExport::first(AnimFormat::Webp, e.document());
        assert_eq!((s.width, s.height, s.fps, s.loops, s.transparency), (560, 420, 8, Some(1), true), "measured");
        s.to = 12;
        s.width = 80;
        s.height = 60;
        let bytes = file(e.document(), &s).unwrap();
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8);
        let mut d = image_webp::WebPDecoder::new(std::io::Cursor::new(&bytes)).unwrap();
        assert!(d.is_animated());
        // 12 frames at 30 fps written at 8 fps: 4 pictures (frames 0, 3, 7, 11), 125 ms each
        assert_eq!(d.num_frames(), 4);
        assert_eq!(d.dimensions(), (80, 60));
        assert!(matches!(d.loop_count(), image_webp::LoopCount::Times(n) if n.get() == 1));
        let mut buf = vec![0u8; d.output_buffer_size().unwrap()];
        let mut turns = Vec::new();
        for _ in 0..4 {
            turns.push(d.read_frame(&mut buf).unwrap());
        }
        assert_eq!(turns, [125, 125, 125, 125]);
        // the last picture is the frame its turn shows, exactly (lossless)
        let want = pixels(&frame_picture(e.document(), 11, 80, 60), true);
        assert_eq!(buf, want);
        assert_eq!(webp_durations(3, 30), [33, 33, 34]);
    }
}
