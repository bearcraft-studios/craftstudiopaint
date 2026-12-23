//! Colour set files: `.cls` read and written, and either kind of colour file (`.cls` or a swatch
//! file, `.aco`) told apart by what it holds.
//!
//! The layout, all numbers little-endian: `SLCC`, a 16-bit 256, the name block's 32-bit length and
//! the block (the name in one byte a letter, a 32-bit 0, the name in UTF-8, each after its 16-bit
//! length), then three 32-bit numbers (4: a colour's bytes, how many tiles, the tiles' length) and the
//! tiles: each its 32-bit length, red, green, blue and alpha, a 32-bit 1 when it is named, and then the
//! name's 16-bit length in bytes and the name in UTF-16. A clear tile is all zeros; any alpha but 0 is
//! a full colour; the number after a colour may be missing (a tile 4 long).

use crate::colours::{CLEAR, ColourSet, MAX_SET, read_aco};

/// A colour set file's extension.
pub const EXTENSION: &str = "cls";
/// The largest colour file taken (the apps read no larger).
pub const MAX_FILE: usize = 8 * 1024 * 1024;
const MARK: &[u8; 4] = b"SLCC";
const VERSION: u16 = 256;
/// The most letters of a set's or a tile's name (what the kept settings hold).
const NAME: usize = 64;

/// Whether `bytes` start as a colour set file (`.cls`).
pub fn is_cls(bytes: &[u8]) -> bool {
    bytes.starts_with(MARK)
}

/// Whether file `name` is a colour file, by what it holds or its name.
pub fn is_colour_file(name: &str, bytes: &[u8]) -> bool {
    let lower = name.to_ascii_lowercase();
    is_cls(bytes) || lower.ends_with(".cls") || lower.ends_with(".aco")
}

/// The colour set in file `name`, a colour set file or a swatch file, whatever its name says (a file
/// picker may leave the extension out). Its names are kept as the settings can keep them.
pub fn read(name: &str, bytes: &[u8]) -> Result<ColourSet, String> {
    if bytes.len() > MAX_FILE {
        return Err(too_large(name));
    }
    let mut set = if is_cls(bytes) { read_cls(name, bytes)? } else { read_aco(name, bytes)? };
    let own = tidy(&set.name);
    let stem = tidy(name.rsplit_once('.').map_or(name, |(stem, _)| stem));
    set.name = [own, stem].into_iter().find(|n| !n.is_empty()).unwrap_or_else(|| "Color set".to_owned());
    for n in &mut set.names {
        *n = tidy(n);
    }
    while set.names.last().is_some_and(String::is_empty) {
        set.names.pop();
    }
    Ok(set)
}

/// The words for a colour file larger than [`MAX_FILE`].
pub fn too_large(name: &str) -> String {
    format!("{name} is larger than a color set file can be.")
}

/// `name` in one line, no longer than is kept.
fn tidy(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control()).collect();
    kept.trim().chars().take(NAME).collect::<String>().trim_end().to_owned()
}

/// The bytes not read yet, taken from the front.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.take(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?))
    }

    /// A length in 32 bits, then that many bytes.
    fn block(&mut self) -> Option<Bytes<'a>> {
        let n = usize::try_from(self.u32()?).ok()?;
        self.take(n).map(Bytes)
    }

    /// A length in 16 bits, then that many bytes.
    fn text(&mut self) -> Option<&'a [u8]> {
        let n = usize::from(self.u16()?);
        self.take(n)
    }
}

fn read_cls(name: &str, bytes: &[u8]) -> Result<ColourSet, String> {
    let short = || format!("{name} is cut short: not all of its colors are there.");
    let other = || format!("{name} is a kind of color set file that can't be read.");
    let mut r = Bytes(bytes);
    r.take(MARK.len()).ok_or_else(short)?;
    if r.u16().ok_or_else(short)? != VERSION {
        return Err(other());
    }
    let set_name = name_of(r.block().ok_or_else(short)?);
    // (a colour has 4 bytes; written smaller, it is read as 4 all the same)
    if r.u32().ok_or_else(short)? > 4 {
        return Err(other());
    }
    let count = usize::try_from(r.u32().ok_or_else(short)?).unwrap_or(usize::MAX);
    r.u32().ok_or_else(short)?;
    // a tile is 8 bytes at least: a count the file can't hold is a broken file's
    if count > r.0.len() / 8 {
        return Err(short());
    }
    if count > MAX_SET {
        return Err(format!("{name} holds {count} colors: a color set takes {MAX_SET} at most."));
    }
    let mut set = ColourSet { name: set_name, colours: Vec::with_capacity(count), names: Vec::new() };
    for _ in 0..count {
        let mut tile = r.block().ok_or_else(short)?;
        let Some([red, green, blue, alpha]) = tile.take(4) else { return Err(other()) };
        let colour = u32::from_be_bytes([0, *red, *green, *blue]);
        set.colours.push(if *alpha == 0 { CLEAR } else { colour });
        // (a name that can't be read leaves its tile unnamed)
        let named = tile.u32().is_some_and(|f| f != 0);
        set.names.push(if named { tile.text().map(utf16).unwrap_or_default() } else { String::new() });
    }
    Ok(set)
}

/// The name in a file's name block: the UTF-8 one, else the plain one's ASCII letters.
fn name_of(mut block: Bytes) -> String {
    let plain = block.text().unwrap_or_default();
    block.u32();
    match block.text().and_then(|t| std::str::from_utf8(t).ok()) {
        Some(n) if !n.trim().is_empty() => n.to_owned(),
        _ if plain.is_ascii() => String::from_utf8_lossy(plain).into_owned(),
        _ => String::new(),
    }
}

fn utf16(bytes: &[u8]) -> String {
    let units = bytes.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0);
    let units: Vec<u16> = units.collect();
    String::from_utf16_lossy(&units)
}

/// `bytes`' length in 16 bits, then `bytes`.
fn put_text(out: &mut Vec<u8>, bytes: &[u8]) {
    let bytes = bytes.get(..usize::from(u16::MAX)).unwrap_or(bytes);
    out.extend((bytes.len() as u16).to_le_bytes());
    out.extend(bytes);
}

/// `bytes`' length in 32 bits, then `bytes`.
fn put_block(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
}

/// Set `set` as a colour set file (`.cls`), its clear tiles clear and every tile's name with it.
pub fn write(set: &ColourSet) -> Vec<u8> {
    let mut head = Vec::new();
    // the plain name: a question mark for each letter ASCII doesn't have
    let plain: Vec<u8> = set.name.chars().map(|c| if c.is_ascii() { c as u8 } else { b'?' }).collect();
    put_text(&mut head, &plain);
    head.extend(0u32.to_le_bytes());
    put_text(&mut head, set.name.as_bytes());
    let mut tiles = Vec::new();
    for (i, c) in set.colours.iter().enumerate() {
        let [_, r, g, b] = c.to_be_bytes();
        let mut tile = if *c == CLEAR { vec![0; 4] } else { vec![r, g, b, 255] };
        let name = set.tile_name(i);
        tile.extend(u32::from(name.is_some()).to_le_bytes());
        if let Some(n) = name {
            put_text(&mut tile, &n.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>());
        }
        put_block(&mut tiles, &tile);
    }
    let mut out = MARK.to_vec();
    out.extend(VERSION.to_le_bytes());
    put_block(&mut out, &head);
    out.extend(4u32.to_le_bytes());
    out.extend((set.colours.len() as u32).to_le_bytes());
    put_block(&mut out, &tiles);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use crate::colours::write_aco;

    /// A file as another app writes it, byte for byte by the layout above: "Ink é" of red, a clear
    /// tile, white named "Paper" and a short tile without the number after its colour.
    fn file() -> Vec<u8> {
        let mut b = b"SLCC\x00\x01".to_vec();
        b.extend([19, 0, 0, 0, 5, 0]);
        b.extend(b"Ink ?\0\0\0\0\x06\0Ink \xC3\xA9");
        b.extend([4, 0, 0, 0, 4, 0, 0, 0, 56, 0, 0, 0]);
        b.extend([8, 0, 0, 0, 255, 16, 1, 255, 0, 0, 0, 0]);
        b.extend([8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        b.extend([20, 0, 0, 0, 255, 255, 255, 255, 1, 0, 0, 0, 10, 0]);
        b.extend(b"P\0a\0p\0e\0r\0");
        b.extend([4, 0, 0, 0, 1, 2, 3, 128]);
        b
    }

    #[test]
    fn colour_set_files_open_with_their_name_clear_tiles_and_tile_names() {
        let set = read("whatever.CLS", &file()).expect("read");
        assert_eq!(set.name, "Ink é");
        assert_eq!(set.colours, [0xFF1001, CLEAR, 0xFFFFFF, 0x010203]);
        assert_eq!((0..4).map(|i| set.tile_name(i)).collect::<Vec<_>>(), [None, None, Some("Paper"), None]);
        // told by what it holds: a picker's name without an extension opens too
        assert_eq!(read("document 41", &file()), Ok(set));
        // a file without a name of its own takes the file's
        let nameless = write(&ColourSet::new("", vec![1]));
        assert_eq!(read("Skin tones.cls", &nameless).map(|s| s.name), Ok("Skin tones".to_owned()));
    }

    #[test]
    fn colour_set_files_are_written_as_they_are_read() {
        // the standard sets: the bytes' count is the known files' (664 and 4522)
        for (set, len) in [(ColourSet::basic(), 664), (ColourSet::additional(), 4522)] {
            let bytes = write(&set);
            assert_eq!(bytes.len(), len, "{}", set.name);
            assert_eq!(read("x.cls", &bytes), Ok(set));
        }
        let first = write(&ColourSet::basic());
        assert_eq!(first.get(..12), Some(&b"SLCC\x00\x01\x2A\0\0\0\x11\0"[..]));
        // names in any script, a clear tile, an empty set
        let mut mine = ColourSet::new("色 Été 🎨", vec![CLEAR, 0x00FF7F]);
        mine.names = vec!["透明".to_owned(), "🎨".to_owned()];
        assert_eq!(read("x.cls", &write(&mine)), Ok(mine));
        let empty = ColourSet::new("Empty", Vec::new());
        assert_eq!(read("x.cls", &write(&empty)), Ok(empty));
    }

    #[test]
    fn broken_cut_off_and_huge_colour_files_are_refused_with_words() {
        let whole = file();
        for n in 0..whole.len() {
            let told = read("Mine.cls", whole.get(..n).expect("cut")).expect_err("cut short");
            assert!(told.starts_with("Mine.cls "), "{n}: {told}");
        }
        // any one byte wrong: read or refused, never a panic
        for i in 0..whole.len() {
            for v in [0, 1, 0x7F, 0xFF] {
                let mut b = whole.clone();
                b[i] = v;
                if let Ok(set) = read("Mine.cls", &b) {
                    assert!(set.colours.len() <= 4 && !set.name.is_empty());
                }
            }
        }
        let many = |n: usize| write(&ColourSet::new("Many", vec![0x123456; n]));
        assert_eq!(read("Many.cls", &many(MAX_SET)).map(|s| s.colours.len()), Ok(MAX_SET));
        assert_eq!(
            read("Many.cls", &many(MAX_SET + 1)),
            Err("Many.cls holds 4097 colors: a color set takes 4096 at most.".to_owned())
        );
        let mut huge = whole;
        huge.resize(MAX_FILE + 1, 0);
        assert_eq!(read("Huge.cls", &huge), Err("Huge.cls is larger than a color set file can be.".to_owned()));
        assert!(read("x.cls", b"plain words").is_err());
    }

    #[test]
    fn the_app_brings_colour_files_in_picked_or_dropped_and_writes_either_kind() {
        let s = Session::new();
        fn shown(s: &Session) -> ColourSet {
            s.with(|st| st.editor.colours().set().cloned()).expect("a set")
        }
        assert!(s.import_colour_set("Ink.cls".into(), file()));
        let set = shown(&s);
        assert_eq!((set.name.as_str(), set.colours.len()), ("Ink é", 4));
        // written by the name picked: a swatch file only when it says so
        assert_eq!(s.colour_set_file("Ink.cls".into()).map(|b| read("x", &b)).expect("file"), Ok(set.clone()));
        assert!(s.colour_set_file("Ink".into()).is_ok_and(|b| is_cls(&b)));
        assert_eq!(s.colour_set_file("Ink.ACO".into()).expect("file"), write_aco(&set));
        // dropped on the window it is a colour set, not a picture
        assert!(s.drop_file("Drop.cls".into(), String::new(), write(&ColourSet::new("Dropped", vec![7]))));
        assert_eq!(shown(&s).name, "Dropped");
        // a broken one changes nothing
        let before = s.with(|st| st.editor.colours().clone());
        assert!(!s.import_colour_set("Bad.cls".into(), b"SLCC\x00\x01\xFF\xFF\xFF\xFF".to_vec()));
        assert_eq!(s.with(|st| st.editor.colours().clone()), before);
    }
}
