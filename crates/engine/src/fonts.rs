//! The fonts text can be set in: the built-in Inter (SIL Open Font License, `assets/fonts`) and the
//! system's fonts, one entry per face (family and style), as the font list shows them. A system
//! file's names are read from its table directory and name table alone; the rest of it only when
//! the face is first drawn.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{OnceLock, PoisonError, RwLock};

use ttf_parser::{PlatformId, name_id};

/// The built-in face's file.
pub static BUILT_IN: &[u8] = include_bytes!("../../../assets/fonts/Inter-Regular.ttf");

/// The built-in face's PostScript name (what a text names it by).
pub const BUILT_IN_NAME: &str = "Inter-Regular";

/// The endings of font files: TrueType and OpenType files and collections of them.
pub const FONT_ENDINGS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// The most faces read from one collection, files from one folder's tree, bytes of one table
/// while listing, and bytes of a file read whole.
const MOST_FACES: u32 = 256;
const MOST_FILES: usize = 20_000;
const MOST_TABLE: u32 = 1 << 20;
const MOST_FILE: u64 = 256 << 20;

/// What a face says it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FaceInfo {
    /// Its place in a collection file (0 in a file of one face).
    pub index: u32,
    pub postscript: String,
    pub family: String,
    pub style: String,
}

impl FaceInfo {
    /// Its name in the font list: family and style ("Tahoma Regular").
    pub fn display(&self) -> String {
        format!("{} {}", self.family, self.style)
    }
}

/// A face we can draw with.
pub struct Face {
    pub info: FaceInfo,
    /// Its file (none: built in).
    path: Option<PathBuf>,
    loaded: OnceLock<Option<Box<[u8]>>>,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Face").field("info", &self.info).field("path", &self.path).finish()
    }
}

impl Face {
    /// Its file's bytes (read once, when first asked for) and its place in the file.
    pub fn data(&'static self) -> Option<(&'static [u8], u32)> {
        let bytes: &'static [u8] = match &self.path {
            None => BUILT_IN,
            Some(p) => self.loaded.get_or_init(|| read_whole(p)).as_deref()?,
        };
        Some((bytes, self.info.index))
    }

    /// Whether it has character `c`, read from its character map alone.
    fn has(&self, c: char) -> bool {
        let map = match &self.path {
            None => character_map(&mut { BUILT_IN }, self.info.index),
            Some(p) => std::fs::File::open(p).ok().and_then(|mut f| character_map(&mut f, self.info.index)),
        };
        map.is_some_and(|map| maps(&map, c))
    }
}

/// The character map (`cmap`) of face `index` of a font file.
fn character_map(src: &mut impl Parts, index: u32) -> Option<Vec<u8>> {
    let start = *face_starts(src)?.get(usize::try_from(index).ok()?)?;
    let (at, len) = table(&directory(src, start)?, b"cmap")?;
    src.part(at, len)
}

/// Whether character map `map` has a letter for `c`.
fn maps(map: &[u8], c: char) -> bool {
    let Some(table) = ttf_parser::cmap::Table::parse(map) else { return false };
    let mut maps = table.subtables.into_iter().filter(|s| s.is_unicode());
    maps.any(|s| s.glyph_index(u32::from(c)).is_some_and(|g| g.0 != 0))
}

fn read_whole(path: &Path) -> Option<Box<[u8]>> {
    let len = std::fs::metadata(path).ok()?.len();
    if len > MOST_FILE {
        return None;
    }
    std::fs::read(path).ok().map(Vec::into_boxed_slice)
}

/// Reads parts of a font file.
trait Parts {
    fn part(&mut self, offset: u32, len: u32) -> Option<Vec<u8>>;
}

impl Parts for &[u8] {
    fn part(&mut self, offset: u32, len: u32) -> Option<Vec<u8>> {
        let start = usize::try_from(offset).ok()?;
        self.get(start..start.checked_add(usize::try_from(len).ok()?)?).map(<[u8]>::to_vec)
    }
}

impl Parts for std::fs::File {
    fn part(&mut self, offset: u32, len: u32) -> Option<Vec<u8>> {
        self.seek(SeekFrom::Start(u64::from(offset))).ok()?;
        let mut buf = Vec::new();
        Read::by_ref(self).take(u64::from(len)).read_to_end(&mut buf).ok()?;
        (buf.len() == usize::try_from(len).ok()?).then_some(buf)
    }
}

fn be16(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The faces a font file holds that we can draw: those with a character map and outlines, not
/// hidden (a name starting with a dot).
fn scan(src: &mut impl Parts) -> Vec<FaceInfo> {
    let starts = face_starts(src).unwrap_or_default();
    starts.into_iter().zip(0u32..).filter_map(|(at, index)| scan_face(src, at, index)).collect()
}

/// Where the faces of a font file start in it (a collection's each).
fn face_starts(src: &mut impl Parts) -> Option<Vec<u32>> {
    let head = src.part(0, 12)?;
    if head.get(..4) != Some(b"ttcf".as_slice()) {
        return Some(vec![0]);
    }
    let n = be32(&head, 8).unwrap_or(0).min(MOST_FACES);
    let list = src.part(12, n * 4)?;
    Some((0..n as usize).filter_map(|i| be32(&list, i * 4)).collect())
}

/// The list of tables of the face that starts at `at`: 16 bytes each, its name, checksum, place and
/// length.
fn directory(src: &mut impl Parts, at: u32) -> Option<Vec<u8>> {
    let dir = src.part(at, 12)?;
    let kind = dir.get(..4)?;
    if kind != [0, 1, 0, 0] && kind != b"true" && kind != b"OTTO" {
        return None;
    }
    src.part(at.checked_add(12)?, u32::from(be16(&dir, 4)?) * 16)
}

/// The place and the length of table `tag` in a face's list of them (no more of it than we read).
fn table(records: &[u8], tag: &[u8; 4]) -> Option<(u32, u32)> {
    let r = records.as_chunks::<16>().0.iter().find(|r| r.starts_with(tag))?;
    Some((be32(r, 8)?, be32(r, 12)?.min(MOST_TABLE)))
}

fn scan_face(src: &mut impl Parts, at: u32, index: u32) -> Option<FaceInfo> {
    let records = directory(src, at)?;
    let find = |tag: &[u8; 4]| table(&records, tag);
    find(b"cmap")?;
    // outlines we can draw (TrueType's; CFF too)
    if find(b"glyf").is_none() && find(b"CFF ").is_none() {
        return None;
    }
    let (offset, len) = find(b"name")?;
    let held = src.part(offset, len)?;
    let names = ttf_parser::name::Table::parse(&held)?.names;
    let family = pick_name(names, &[name_id::TYPOGRAPHIC_FAMILY, name_id::FAMILY])?;
    let style =
        pick_name(names, &[name_id::TYPOGRAPHIC_SUBFAMILY, name_id::SUBFAMILY]).unwrap_or_else(|| "Regular".to_owned());
    let postscript = pick_name(names, &[name_id::POST_SCRIPT_NAME])
        .unwrap_or_else(|| format!("{family}-{style}").chars().filter(|c| !c.is_whitespace()).collect());
    if postscript.starts_with('.') || family.starts_with('.') {
        return None;
    }
    Some(FaceInfo { index, postscript, family, style })
}

/// The first of names `ids` a face has: in English where it has one, else in any we can read.
fn pick_name(names: ttf_parser::name::Names, ids: &[u16]) -> Option<String> {
    let english = |n: &ttf_parser::name::Name| match n.platform_id {
        PlatformId::Windows => n.language_id == 0x0409,
        PlatformId::Macintosh => n.language_id == 0,
        _ => true,
    };
    let readable = |n: ttf_parser::name::Name| {
        n.to_string().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty() && !s.contains('\0'))
    };
    ids.iter().find_map(|&id| {
        let of = || names.into_iter().filter(move |n| n.name_id == id);
        of().filter(english).find_map(readable).or_else(|| of().find_map(readable))
    })
}

/// The faces font file `bytes` holds.
pub fn faces_in(bytes: &[u8]) -> Vec<FaceInfo> {
    let mut src = bytes;
    scan(&mut src)
}

/// The faces the font file at `path` holds, read from its header alone.
pub fn faces_in_file(path: &Path) -> Vec<FaceInfo> {
    std::fs::File::open(path).map(|mut f| scan(&mut f)).unwrap_or_default()
}

/// Every face: the built-in one first, then the system's in the font list's order.
fn registry() -> &'static RwLock<Vec<&'static Face>> {
    static FACES: OnceLock<RwLock<Vec<&'static Face>>> = OnceLock::new();
    FACES.get_or_init(|| {
        let built: Vec<&'static Face> = faces_in(BUILT_IN)
            .into_iter()
            .take(1)
            .map(|info| &*Box::leak(Box::new(Face { info, path: None, loaded: OnceLock::new() })))
            .collect();
        RwLock::new(built)
    })
}

/// Every face we can draw with: the built-in one first, then the others sorted by their names
/// as listed.
pub fn faces() -> Vec<&'static Face> {
    registry().read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The face called `postscript` (the built-in one when none is, or for an empty name).
pub fn find(postscript: &str) -> &'static Face {
    let list = registry().read().unwrap_or_else(PoisonError::into_inner);
    let exact = list.iter().find(|f| f.info.postscript == postscript);
    let found = exact.or_else(|| list.iter().find(|f| f.info.postscript.eq_ignore_ascii_case(postscript)));
    match found.or_else(|| list.first()).copied() {
        Some(f) => f,
        // the built-in face is always listed; this only keeps the type whole
        None => built_in(),
    }
}

/// The place of the face called `postscript` in [`faces`].
pub fn position(postscript: &str) -> Option<usize> {
    registry().read().unwrap_or_else(PoisonError::into_inner).iter().position(|f| f.info.postscript == postscript)
}

/// The families a text starts in where the system has them, first found first: the system's text
/// font (Tahoma on Windows, measured as the text tool's first font there).
const SYSTEM_TEXT_FAMILIES: [&str; 1] = ["Tahoma"];

/// The face a text tool with no font chosen sets text in: the system's text font's regular face
/// when listed, else the built-in one.
pub fn default_face() -> &'static Face {
    let list = registry().read().unwrap_or_else(PoisonError::into_inner);
    SYSTEM_TEXT_FAMILIES
        .iter()
        .find_map(|fam| list.iter().find(|f| f.info.family == *fam && f.info.style == "Regular"))
        .copied()
        .unwrap_or_else(built_in)
}

/// The face a text tool's font names (empty: [`default_face`]).
pub fn chosen(postscript: &str) -> &'static Face {
    if postscript.is_empty() { default_face() } else { find(postscript) }
}

/// The face of `face`'s family that is bold and / or italic as asked (none when the family has no
/// such face).
pub fn styled(face: &Face, bold: bool, italic: bool) -> Option<&'static Face> {
    let list = registry().read().unwrap_or_else(PoisonError::into_inner);
    let slanted = |s: &str| s.contains("Italic") || s.contains("Oblique");
    let wanted: &[&str] = match (bold, italic) {
        (true, true) => &["Bold Italic", "BoldItalic", "Bold Oblique"],
        (true, false) => &["Bold"],
        (false, true) => &["Italic", "Oblique"],
        (false, false) => &["Regular"],
    };
    let family = list.iter().filter(|f| f.info.family == face.info.family);
    family
        .clone()
        .find(|f| wanted.contains(&f.info.style.as_str()))
        .or_else(|| family.clone().find(|f| f.info.style.contains("Bold") == bold && slanted(&f.info.style) == italic))
        .copied()
}

/// The families the systems set letters in that a text's own face hasn't, first asked first: Japanese,
/// Chinese and Korean, then the scripts of South East Asia, the Near East and India, then signs
/// (Windows', Apple's and Android's / Linux's of each).
const STAND_IN_FAMILIES: [&str; 40] = [
    "Yu Gothic",
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Meiryo",
    "Microsoft YaHei",
    "PingFang SC",
    "Hiragino Sans GB",
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Microsoft JhengHei",
    "PingFang TC",
    "Noto Sans CJK TC",
    "Malgun Gothic",
    "Apple SD Gothic Neo",
    "Noto Sans CJK KR",
    "Noto Sans KR",
    "Leelawadee UI",
    "Thonburi",
    "Noto Sans Thai",
    "Segoe UI",
    "Geeza Pro",
    "Noto Naskh Arabic",
    "Noto Sans Arabic",
    "Arial Hebrew",
    "Noto Sans Hebrew",
    "Nirmala UI",
    "Kohinoor Devanagari",
    "Noto Sans Devanagari",
    "Noto Sans Bengali",
    "Noto Sans Tamil",
    "Ebrima",
    "Gadugi",
    "Segoe UI Symbol",
    "Segoe UI Emoji",
    "Apple Symbols",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "DejaVu Sans",
];

/// The regular face standing in for a face that hasn't character `c`: of the families the systems keep
/// for it ([`STAND_IN_FAMILIES`]), else the first face listed that has it (a regular one before the
/// others); none when none has. Each character is looked for once, until more faces are listed; only
/// the faces' character maps are read for it.
pub fn standing_in(c: char) -> Option<&'static Face> {
    /// The face found and how many were listed then.
    type Found = HashMap<char, (Option<&'static Face>, usize)>;
    static FOUND: OnceLock<RwLock<Found>> = OnceLock::new();
    let found = FOUND.get_or_init(RwLock::default);
    let list = faces();
    if let Some((face, of)) = found.read().unwrap_or_else(PoisonError::into_inner).get(&c)
        && (face.is_some() || *of == list.len())
    {
        return *face;
    }
    let regular = |f: &Face| f.info.style.eq_ignore_ascii_case("Regular") || f.info.style == "W3";
    let place = |f: &Face| {
        let family = STAND_IN_FAMILIES.iter().position(|n| *n == f.info.family).unwrap_or(STAND_IN_FAMILIES.len());
        (family, !regular(f))
    };
    let mut asked = list.clone();
    asked.sort_by_key(|f| place(f));
    let face = asked.into_iter().find(|f| f.has(c));
    found.write().unwrap_or_else(PoisonError::into_inner).insert(c, (face, list.len()));
    face
}

/// The built-in face.
pub fn built_in() -> &'static Face {
    static FACE: OnceLock<&'static Face> = OnceLock::new();
    FACE.get_or_init(|| {
        let info = faces_in(BUILT_IN).into_iter().next().unwrap_or(FaceInfo {
            index: 0,
            postscript: BUILT_IN_NAME.to_owned(),
            family: "Inter".to_owned(),
            style: "Regular".to_owned(),
        });
        Box::leak(Box::new(Face { info, path: None, loaded: OnceLock::new() }))
    })
}

/// Whether a face called `postscript` is listed.
pub fn has(postscript: &str) -> bool {
    registry().read().unwrap_or_else(PoisonError::into_inner).iter().any(|f| f.info.postscript == postscript)
}

/// Whether `path` names a font file by its ending.
pub fn is_font_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| FONT_ENDINGS.iter().any(|f| e.eq_ignore_ascii_case(f)))
}

/// Lists the faces of the font files in folders `dirs` (and the folders in them, `depth` deep);
/// a face named as one listed already is left out. Returns how many were new.
pub fn register_folders(dirs: &[PathBuf], depth: usize) -> usize {
    let mut files = Vec::new();
    let mut folders: Vec<(PathBuf, usize)> = dirs.iter().map(|d| (d.clone(), 1)).collect();
    while let Some((folder, level)) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() && level < depth {
                folders.push((path, level + 1));
            } else if !kind.is_dir() && is_font_file(&path) && files.len() < MOST_FILES {
                files.push(path);
            }
        }
    }
    files.sort();
    let found: Vec<(PathBuf, FaceInfo)> =
        files.into_iter().flat_map(|p| faces_in_file(&p).into_iter().map(move |i| (p.clone(), i))).collect();
    let mut list = registry().write().unwrap_or_else(PoisonError::into_inner);
    let before = list.len();
    for (path, info) in found {
        if list.iter().any(|f| f.info.postscript == info.postscript) {
            continue;
        }
        list.push(Box::leak(Box::new(Face { info, path: Some(path), loaded: OnceLock::new() })));
    }
    // the built-in face first, the rest by their listed names
    if let Some((first, rest)) = list.split_first_mut() {
        let _ = first;
        rest.sort_by_key(|f| f.info.display().to_lowercase());
    }
    list.len() - before
}

/// The built-in face's file with character `c` alone, drawn as its A, under the family name `family`
/// (as long as "Inter").
#[cfg(test)]
pub(crate) fn face_with(c: char, family: &str) -> Vec<u8> {
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    let (from, to) = (wide("Inter"), wide(family));
    let mut file = BUILT_IN.to_vec();
    for at in 0..file.len() - from.len() {
        if file[at..].starts_with(&from) {
            file[at..at + to.len()].copy_from_slice(&to);
        }
    }
    let a = ttf_parser::Face::parse(BUILT_IN, 0).expect("the face").glyph_index('A').expect("its A");
    // a map of one group (format 12) in place of its own, at the file's end
    let mut map: Vec<u8> = Vec::new();
    for v in [0u16, 1, 3, 10] {
        map.extend(v.to_be_bytes());
    }
    map.extend(12u32.to_be_bytes());
    map.extend([0, 12, 0, 0]);
    for v in [28, 0, 1, u32::from(c), u32::from(c), u32::from(a.0)] {
        map.extend(v.to_be_bytes());
    }
    let tables = usize::from(be16(&file, 4).expect("a count"));
    let record = (0..tables).map(|i| 12 + 16 * i).find(|&at| &file[at..at + 4] == b"cmap").expect("its map");
    let at = u32::try_from(file.len()).expect("a file");
    file[record + 8..record + 12].copy_from_slice(&at.to_be_bytes());
    file[record + 12..record + 16].copy_from_slice(&u32::try_from(map.len()).expect("a map").to_be_bytes());
    file.extend(map);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_face_is_listed_and_found_by_any_name() {
        let b = faces_in(BUILT_IN);
        assert_eq!(b.len(), 1);
        assert_eq!((b[0].family.as_str(), b[0].style.as_str()), ("Inter", "Regular"));
        assert_eq!(b[0].display(), "Inter Regular");
        assert_eq!(find("").info.family, "Inter");
        assert_eq!(find("No-Such-Face").info.family, "Inter");
        assert!(has(&b[0].postscript));
        assert!(built_in().data().is_some_and(|(d, i)| d.len() == BUILT_IN.len() && i == 0));
        assert!(faces_in(b"not a font").is_empty());
        assert!(is_font_file(Path::new("a/B.TTC")) && !is_font_file(Path::new("a.txt")));
    }

    #[test]
    fn a_letter_the_face_hasnt_is_looked_for_in_the_others_and_found_once_they_are_listed() {
        // (a sign no face of the systems has either, and one no other test sets text in)
        let c = '\u{F0F61}';
        assert!(!built_in().has(c) && built_in().has('A'));
        assert!(standing_in(c).is_none());
        let dir = std::env::temp_dir().join(format!("craftpaint-stand-in-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        std::fs::write(dir.join("one.ttf"), face_with(c, "Enter")).expect("a file");
        assert_eq!(register_folders(std::slice::from_ref(&dir), 1), 1);
        let face = standing_in(c).expect("the face just listed");
        assert_eq!(face.info.postscript, "Enter-Regular");
        assert!(face.has(c) && !face.has('A'));
        assert_eq!(standing_in('A').map(|f| f.info.family.as_str()), Some("Inter"));
    }

    #[test]
    fn a_folder_s_fonts_are_listed_once_each() {
        let dir = std::env::temp_dir().join(format!("craftpaint-fonts-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("inner"));
        // the built-in face again: named as it, so left out
        let _ = std::fs::write(dir.join("inner").join("same.ttf"), BUILT_IN);
        let _ = std::fs::write(dir.join("junk.ttf"), b"nothing");
        let n = register_folders(std::slice::from_ref(&dir), 2);
        assert_eq!(n, 0);
        assert_eq!(faces().first().map(|f| f.info.family.as_str()), Some("Inter"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
