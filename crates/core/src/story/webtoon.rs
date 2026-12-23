//! A work's pages as one long strip: which pages an export takes, how big they come out, and how
//! they are divided into files.
//!
//! Facts: the export's rows and what is refused (two-page spreads, pages of different widths, an end
//! page before the start page, a division taller than the whole). The first values, the formats and
//! the limits are GUESSES, each marked.

use std::sync::Arc;

use craftstudiopaint_engine::document::MAX_SIDE;
use craftstudiopaint_engine::raster::Raster;

use crate::files::{ExportOptions, OutputSize};
use crate::ui::FileKind;

/// The formats a strip goes out as (GUESS).
pub const FORMATS: [FileKind; 3] = [FileKind::Jpeg, FileKind::Png, FileKind::Webp];

/// The most files a division makes (GUESS: their names carry three places).
pub const MOST_FILES: usize = 999;

/// The longest side a file of `kind` may have, pixels (WebP's own limit, else this app's).
pub fn longest(kind: FileKind) -> u32 {
    if kind == FileKind::Webp { 16_383 } else { MAX_SIDE }
}

/// An export of a work's pages as a strip.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub kind: FileKind,
    /// JPEG's and WebP's quality, 1 to 100.
    pub quality: u8,
    pub icc: bool,
    /// Specify width: this many pixels, else `scale` percent of the pages' own.
    pub by_width: bool,
    pub scale: f64,
    pub width: u32,
    /// Specify pages: from one to another, else all.
    pub some: bool,
    pub start: u32,
    pub end: u32,
    /// Export as one continuous page (else the pages separately).
    pub strip: bool,
    /// Divide vertically, each file this many pixels tall at the most.
    pub divide: bool,
    pub height: u32,
}

impl Settings {
    /// As the export opens for a work of `pages` pages `width` pixels wide (GUESS: all of it).
    pub fn new(pages: u32, width: u32) -> Settings {
        Settings {
            kind: FileKind::Jpeg,
            quality: 100,
            icc: true,
            by_width: false,
            scale: 100.0,
            width: width.clamp(1, MAX_SIDE),
            some: false,
            start: 1,
            end: pages.max(1),
            strip: true,
            divide: false,
            height: 10_000,
        }
    }

    /// The export's settings a page's picture `size` is made with.
    pub fn options(&self, size: (u32, u32)) -> ExportOptions {
        ExportOptions {
            size: OutputSize::Pixels(size.0, size.1),
            icc: self.icc,
            quality: self.quality,
            small_webp: true,
            webp_quality: self.quality,
            // (a strip has no clear parts: JPEG keeps none, and the pages join without a seam)
            transparency: false,
            preview: false,
            ..ExportOptions::default()
        }
    }
}

/// A part of a page in a file: rows `from` to `to` of page file `page`'s picture (`size` its size).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub page: usize,
    pub size: (u32, u32),
    pub from: u32,
    pub to: u32,
}

/// The files an export makes, each its parts from the top down, and how tall all of it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub files: Vec<Vec<Part>>,
    pub height: u64,
}

/// Why an export can't be made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cant {
    Spreads,
    Widths,
    Range,
    /// The division is as tall as all of it, or taller.
    Division,
    /// A file would be taller than this: divided it wouldn't.
    TooTall(u32),
    TooMany,
    /// A page would come out wider than this.
    TooWide(u32),
}

impl Cant {
    /// In our words.
    pub fn words(self) -> String {
        match self {
            Cant::Spreads => "A strip can't be made while the work has two-page spreads. Split them first.".to_owned(),
            Cant::Widths => "The pages are not all as wide as each other, so they can't be joined.".to_owned(),
            Cant::Range => "The end page can't come before the start page.".to_owned(),
            Cant::Division => "Divide at less than the total height.".to_owned(),
            Cant::TooTall(px) => format!("A file can't be taller than {px} px. Turn on Divide vertically."),
            Cant::TooWide(px) => format!("A file can't be wider than {px} px. Choose a smaller size."),
            Cant::TooMany => format!("That makes more than {MOST_FILES} files. Divide into taller ones."),
        }
    }
}

/// How tall all the pages `s` takes come out together, however they are divided.
pub fn total(s: &Settings, pages: &[Option<(u32, u32)>]) -> Result<u64, Cant> {
    Ok(sizes(s, pages)?.iter().map(|(_, (_, h))| u64::from(*h)).sum())
}

/// A page by its place in the work and its size in pixels.
type Page = (usize, (u32, u32));

/// The pages `s` takes and the size each comes out at.
fn sizes(s: &Settings, pages: &[Option<(u32, u32)>]) -> Result<Vec<Page>, Cant> {
    let (from, to) = if s.some { (s.start.max(1), s.end) } else { (1, pages.len() as u32) };
    if to < from || from as usize > pages.len() {
        return Err(Cant::Range);
    }
    let picked = pages.iter().enumerate().take(to as usize).skip(from as usize - 1);
    let mut sized = Vec::new();
    for (i, p) in picked {
        sized.push((i, p.ok_or(Cant::Spreads)?));
    }
    let own = sized.first().map_or(1, |(_, (w, _))| *w).max(1);
    if sized.iter().any(|(_, (w, _))| *w != own) {
        return Err(Cant::Widths);
    }
    let scaled = f64::from(own) * s.scale.clamp(1.0, 1000.0) / 100.0;
    let width = if s.by_width { f64::from(s.width) } else { scaled }.round().max(1.0);
    let most = longest(s.kind);
    if width > f64::from(most) {
        return Err(Cant::TooWide(most));
    }
    let k = width / f64::from(own);
    let tall = |h: u32| (f64::from(h) * k).round().clamp(1.0, 4e9) as u32;
    Ok(sized.iter().map(|(i, (_, h))| (*i, (width as u32, tall(*h)))).collect())
}

/// The files `s` makes of pages of these sizes (in the pages' order; a spread none).
pub fn plan(s: &Settings, pages: &[Option<(u32, u32)>]) -> Result<Plan, Cant> {
    let out = sizes(s, pages)?;
    let most = longest(s.kind);
    let height: u64 = out.iter().map(|(_, (_, h))| u64::from(*h)).sum();
    if s.divide && u64::from(s.height) >= height {
        return Err(Cant::Division);
    }
    let step = if s.divide { s.height.max(1) } else { u32::MAX };
    if step.min(out.iter().map(|(_, (_, h))| *h).max().unwrap_or(1)) > most
        || (s.strip && !s.divide && height > u64::from(most))
    {
        return Err(Cant::TooTall(most));
    }
    let count: u64 = if s.strip {
        height.div_ceil(u64::from(step))
    } else {
        out.iter().map(|(_, (_, h))| u64::from(h.div_ceil(step))).sum()
    };
    if count > MOST_FILES as u64 {
        return Err(Cant::TooMany);
    }
    let mut files: Vec<Vec<Part>> = Vec::new();
    // how much of the file being filled is left
    let mut room = 0u32;
    for (page, size) in out {
        if !s.strip {
            room = 0;
        }
        let mut at = 0;
        while at < size.1 {
            if room == 0 {
                files.push(Vec::new());
                room = step;
            }
            let end = at.saturating_add(room).min(size.1);
            if let Some(f) = files.last_mut() {
                f.push(Part { page, size, from: at, to: end });
            }
            room -= end - at;
            at = end;
        }
    }
    Ok(Plan { files, height })
}

/// A file's name: the name alone when it is the only one, else in a folder of their own, numbered
/// to three places from one (the folder's use a GUESS).
pub fn file_name(name: &str, k: usize, count: usize, kind: FileKind) -> String {
    let ext = kind.extension();
    if count <= 1 { format!("{name}.{ext}") } else { format!("{name}_Output/{name}_{:03}.{ext}", k + 1) }
}

/// One file's picture put together: `page` gives a page's whole picture at its size.
pub fn picture(parts: &[Part], mut page: impl FnMut(&Part) -> Result<Arc<Raster>, String>) -> Result<Raster, String> {
    let width = parts.first().map_or(1, |p| p.size.0);
    let height: u32 = parts.iter().map(|p| p.to - p.from).sum();
    let mut out = Raster::new(width, height.max(1));
    let mut top = 0;
    for p in parts {
        let from = page(p)?;
        for y in p.from..p.to {
            for x in 0..width {
                out.set_pixel(x, top + y - p.from, from.pixel(x, y));
            }
        }
        top += p.to - p.from;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pages(heights: &[u32]) -> Vec<Option<(u32, u32)>> {
        heights.iter().map(|h| Some((100, *h))).collect()
    }

    fn heights(p: &Plan) -> Vec<u32> {
        p.files.iter().map(|f| f.iter().map(|p| p.to - p.from).sum()).collect()
    }

    #[test]
    fn the_pages_join_into_one_strip_or_go_out_one_by_one_each_divided_when_asked() {
        let all = pages(&[250, 100, 300]);
        let mut s = Settings::new(3, 100);
        let p = plan(&s, &all).unwrap();
        assert_eq!((heights(&p), p.height), (vec![650], 650));
        assert_eq!(p.files[0].iter().map(|x| x.page).collect::<Vec<_>>(), [0, 1, 2]);
        // divided: every file full but the last, a page running on into the next
        (s.divide, s.height) = (true, 200);
        let p = plan(&s, &all).unwrap();
        assert_eq!(heights(&p), [200, 200, 200, 50]);
        assert_eq!(
            p.files[1],
            [
                Part { page: 0, size: (100, 250), from: 200, to: 250 },
                Part { page: 1, size: (100, 100), from: 0, to: 100 },
                Part { page: 2, size: (100, 300), from: 0, to: 50 },
            ]
        );
        // apart: a file a page, each divided on its own
        s.strip = false;
        assert_eq!(heights(&plan(&s, &all).unwrap()), [200, 50, 100, 200, 100]);
        s.divide = false;
        assert_eq!(heights(&plan(&s, &all).unwrap()), [250, 100, 300]);
        // only some of them, at half the size, at a width
        (s.strip, s.some, s.start, s.end, s.scale) = (true, true, 2, 3, 50.0);
        assert_eq!(heights(&plan(&s, &all).unwrap()), [200]);
        (s.by_width, s.width) = (true, 300);
        let p = plan(&s, &all).unwrap();
        assert_eq!((p.height, p.files[0][0].size), (1200, (300, 300)));
    }

    #[test]
    fn what_cant_be_a_strip_says_why() {
        let mut s = Settings::new(3, 100);
        assert_eq!(plan(&s, &[Some((100, 50)), None]), Err(Cant::Spreads));
        assert_eq!(plan(&s, &[Some((100, 50)), Some((101, 50))]), Err(Cant::Widths));
        let all = pages(&[20_000, 20_000, 200]);
        assert_eq!(plan(&s, &all), Err(Cant::TooTall(MAX_SIDE)));
        // (its height all the same, to choose a division by)
        assert_eq!(total(&s, &all), Ok(40_200));
        // (a spread out of the range is no hindrance)
        (s.some, s.start, s.end) = (true, 3, 3);
        assert!(plan(&s, &[None, None, Some((100, 50))]).is_ok());
        (s.start, s.end) = (3, 2);
        assert_eq!(plan(&s, &all), Err(Cant::Range));
        s.some = false;
        (s.divide, s.height) = (true, 40_200);
        assert_eq!(plan(&s, &all), Err(Cant::Division));
        s.height = 20_000;
        assert_eq!(heights(&plan(&s, &all).unwrap()), [20_000, 20_000, 200]);
        s.kind = FileKind::Webp;
        assert_eq!(plan(&s, &all), Err(Cant::TooTall(16_383)));
        s.height = 10;
        assert_eq!(plan(&s, &all), Err(Cant::TooMany));
        (s.by_width, s.width) = (true, 20_000);
        assert_eq!(plan(&s, &all), Err(Cant::TooWide(16_383)));
        assert!(!Cant::Spreads.words().is_empty());
    }

    #[test]
    fn a_files_picture_is_its_parts_one_under_the_other() {
        let parts = [Part { page: 0, size: (4, 3), from: 1, to: 3 }, Part { page: 1, size: (4, 5), from: 0, to: 2 }];
        let r = picture(&parts, |p| {
            let mut r = Raster::new(p.size.0, p.size.1);
            for y in 0..p.size.1 {
                for x in 0..p.size.0 {
                    r.set_pixel(x, y, [p.page as u8 * 100, y as u8, x as u8, 255]);
                }
            }
            Ok(Arc::new(r))
        })
        .unwrap();
        assert_eq!((r.width(), r.height()), (4, 4));
        let left: Vec<[u8; 4]> = (0..4).map(|y| r.pixel(2, y)).collect();
        assert_eq!(left, [[0, 1, 2, 255], [0, 2, 2, 255], [100, 0, 2, 255], [100, 1, 2, 255]]);
        assert_eq!(file_name("Tale", 0, 1, FileKind::Jpeg), "Tale.jpg");
        assert_eq!(file_name("Tale", 11, 12, FileKind::Png), "Tale_Output/Tale_012.png");
    }
}
