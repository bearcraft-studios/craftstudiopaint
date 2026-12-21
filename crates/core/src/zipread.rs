//! Reading a .zip a person made elsewhere (a folder of brush files): our own reader, bounded, over
//! the central directory. Nothing is written anywhere from here: a file inside is taken by its
//! bytes and its last name part only, never by the path it carries. Whatever is wrong with a
//! file in it (too large, damaged, locked, an unsupported kind of packing) is named and the rest
//! are taken; an archive that is no archive at all is one error.

/// The largest archive taken (the platforms read a file no larger).
pub const MAX_ARCHIVE: usize = 256 << 20;
/// The most records of the central directory looked at.
pub const MAX_RECORDS: usize = 20_000;
/// The most files taken out of one archive.
pub const MAX_TAKEN: usize = 500;
/// The largest single file unpacked.
pub const MAX_FILE: usize = 64 << 20;
/// The most bytes unpacked from one archive, all files together.
pub const MAX_TOTAL: usize = 256 << 20;

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;

/// The files taken out of an archive: each as its name (the last part of its path, cleaned) and
/// bytes; and what was wrong with the ones left.
#[derive(Debug, Default)]
pub struct Opened {
    pub files: Vec<(String, Vec<u8>)>,
    pub problems: Vec<String>,
    /// How many files in the archive `keep` passed over.
    pub skipped: usize,
}

/// Whether `bytes` start as an archive does.
pub fn looks_like_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(b"PK\x03\x04") || bytes.starts_with(b"PK\x05\x06")
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

/// The last part of a path inside an archive, with control characters and over-long names cut:
/// the only thing taken from where a file says it lives.
pub fn bare_name(raw: &[u8]) -> String {
    let text = String::from_utf8_lossy(raw);
    let last = text.rsplit(['/', '\\']).next().unwrap_or("").trim();
    let clean: String = last.chars().map(|c| if c.is_control() { '_' } else { c }).take(120).collect();
    if clean == "." || clean == ".." { String::new() } else { clean }
}

/// The archive's files that `keep` takes by name, unpacked. `Err` when it is no readable archive.
pub fn open(bytes: &[u8], keep: impl Fn(&str) -> bool) -> Result<Opened, String> {
    if bytes.len() > MAX_ARCHIVE {
        return Err(format!("The archive is larger than {} MB.", MAX_ARCHIVE >> 20));
    }
    // the end record: in the last 64 KB (its comment is at most that long)
    let from = bytes.len().saturating_sub(22 + 0xffff);
    let end = (from..=bytes.len().saturating_sub(22)).rev().find(|&i| {
        u32_at(bytes, i) == Some(END) && u16_at(bytes, i + 20).is_some_and(|c| i + 22 + usize::from(c) <= bytes.len())
    });
    let Some(end) = end else { return Err("It isn't a readable archive.".to_owned()) };
    let (Some(size), Some(start)) = (u32_at(bytes, end + 12), u32_at(bytes, end + 16)) else {
        return Err("It isn't a readable archive.".to_owned());
    };
    let (size, start) = (size as usize, start as usize);
    // a directory that doesn't fit the file (or comes in 64-bit form) can't be read
    let Some(dir) = start.checked_add(size).and_then(|e| bytes.get(start..e)) else {
        return Err("The archive is damaged (or of a kind that is not supported).".to_owned());
    };
    let mut out = Opened::default();
    let (mut at, mut records, mut total) = (0usize, 0usize, 0usize);
    while at < dir.len() {
        if u32_at(dir, at) != Some(CENTRAL) {
            break;
        }
        records += 1;
        if records > MAX_RECORDS {
            out.problems.push(format!("More than {MAX_RECORDS} files in the archive: the rest are not looked at."));
            break;
        }
        let (Some(flags), Some(method), Some(packed), Some(unpacked), Some(n), Some(x), Some(c), Some(local)) = (
            u16_at(dir, at + 8),
            u16_at(dir, at + 10),
            u32_at(dir, at + 20),
            u32_at(dir, at + 24),
            u16_at(dir, at + 28),
            u16_at(dir, at + 30),
            u16_at(dir, at + 32),
            u32_at(dir, at + 42),
        ) else {
            break;
        };
        let (n, x, c) = (usize::from(n), usize::from(x), usize::from(c));
        let Some(raw_name) = dir.get(at + 46..at + 46 + n) else { break };
        at += 46 + n + x + c;
        let is_folder = raw_name.last().is_some_and(|&b| b == b'/' || b == b'\\');
        let name = bare_name(raw_name);
        // folders, hidden bookkeeping files of other systems, and what isn't asked for
        if is_folder || name.is_empty() || name.starts_with("._") || raw_name.starts_with(b"__MACOSX") || !keep(&name) {
            out.skipped += 1;
            continue;
        }
        if out.files.len() >= MAX_TAKEN {
            out.problems.push(format!("{name}: not taken, the most files from one archive is {MAX_TAKEN}."));
            continue;
        }
        match unpack(bytes, flags, method, packed, unpacked, local, total) {
            Ok(data) => {
                total += data.len();
                out.files.push((name, data));
            }
            Err(why) => out.problems.push(format!("{name}: {why}")),
        }
    }
    Ok(out)
}

fn unpack(
    bytes: &[u8],
    flags: u16,
    method: u16,
    packed: u32,
    unpacked: u32,
    local: u32,
    total: usize,
) -> Result<Vec<u8>, String> {
    if flags & 1 != 0 {
        return Err("it is locked with a password.".to_owned());
    }
    let (packed, unpacked, local) = (packed as usize, unpacked as usize, local as usize);
    // 0xffffffff stands for a size in the 64-bit form, which is not read
    if packed == 0xffff_ffff || unpacked == 0xffff_ffff || local == 0xffff_ffff {
        return Err("it is stored in a form that is not supported.".to_owned());
    }
    if unpacked > MAX_FILE {
        return Err(format!("it is larger than {} MB.", MAX_FILE >> 20));
    }
    if total.saturating_add(unpacked) > MAX_TOTAL {
        return Err(format!("not taken, the archive holds more than {} MB in all.", MAX_TOTAL >> 20));
    }
    let damaged = || "it is damaged.".to_owned();
    if u32_at(bytes, local) != Some(LOCAL) {
        return Err(damaged());
    }
    let n = usize::from(u16_at(bytes, local + 26).ok_or_else(damaged)?);
    let x = usize::from(u16_at(bytes, local + 28).ok_or_else(damaged)?);
    let from = local.checked_add(30 + n + x).ok_or_else(damaged)?;
    let data = from.checked_add(packed).and_then(|e| bytes.get(from..e)).ok_or_else(damaged)?;
    let out = match method {
        0 => data.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, unpacked).map_err(|_| damaged())?,
        _ => return Err("it is packed in a way that is not supported.".to_owned()),
    };
    if out.len() != unpacked {
        return Err(damaged());
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An archive of `files` (name, bytes, deflated): what other programs make, written for the tests.
    pub fn make(files: &[(&str, &[u8], bool)]) -> Vec<u8> {
        let (mut body, mut dir) = (Vec::new(), Vec::new());
        for (name, data, deflate) in files {
            let packed = if *deflate { miniz_oxide::deflate::compress_to_vec(data, 6) } else { data.to_vec() };
            let method: u16 = if *deflate { 8 } else { 0 };
            let at = body.len() as u32;
            body.extend(LOCAL.to_le_bytes());
            body.extend([20, 0, 0, 0]);
            body.extend(method.to_le_bytes());
            body.extend([0u8; 8]); // time, date, crc (unchecked)
            body.extend((packed.len() as u32).to_le_bytes());
            body.extend((data.len() as u32).to_le_bytes());
            body.extend((name.len() as u16).to_le_bytes());
            body.extend([0, 0]);
            body.extend(name.as_bytes());
            body.extend(&packed);
            dir.extend(CENTRAL.to_le_bytes());
            dir.extend([20, 0, 20, 0, 0, 0]);
            dir.extend(method.to_le_bytes());
            dir.extend([0u8; 8]);
            dir.extend((packed.len() as u32).to_le_bytes());
            dir.extend((data.len() as u32).to_le_bytes());
            dir.extend((name.len() as u16).to_le_bytes());
            dir.extend([0u8; 12]);
            dir.extend(at.to_le_bytes());
            dir.extend(name.as_bytes());
        }
        let start = body.len() as u32;
        let mut out = body;
        out.extend(&dir);
        out.extend(END.to_le_bytes());
        out.extend([0u8; 4]);
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((files.len() as u16).to_le_bytes());
        out.extend((dir.len() as u32).to_le_bytes());
        out.extend(start.to_le_bytes());
        out.extend([0, 0]);
        out
    }

    fn any(_: &str) -> bool {
        true
    }

    #[test]
    fn stored_and_deflated_files_come_out_whole_by_their_last_name_part_only() {
        let big = vec![7u8; 5000];
        let z = make(&[
            ("brushes/Inky.sut", b"abc", false),
            ("../../etc/Wide.sut", &big, true),
            ("C:\\x\\Back.sut", b"z", false),
            ("folder/", b"", false),
            ("__MACOSX/._Inky.sut", b"junk", false),
            ("readme.txt", b"hi", false),
        ]);
        let o = open(&z, |n| n.ends_with(".sut")).unwrap();
        let names: Vec<_> = o.files.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(names, ["Inky.sut", "Wide.sut", "Back.sut"]);
        assert_eq!(o.files[0].1, b"abc");
        assert_eq!(o.files[1].1, big);
        assert!(o.problems.is_empty());
        assert_eq!(o.skipped, 3, "the folder, the bookkeeping file and the text");
        assert!(o.files.iter().all(|f| !f.0.contains(['/', '\\']) && f.0 != ".."));
    }

    #[test]
    fn what_is_no_archive_is_one_error_and_never_a_panic() {
        assert!(open(b"", any).is_err());
        assert!(open(b"PK\x03\x04 nothing else", any).is_err());
        assert!(open(&[0u8; 100], any).is_err());
        // every cut of a good archive, and every byte flipped in it: an answer, no panic
        let z = make(&[("a.sut", b"hello world hello world", true), ("b.sut", b"xyz", false)]);
        for cut in 0..z.len() {
            let _ = open(&z[..cut], any);
        }
        for i in 0..z.len() {
            let mut bad = z.clone();
            bad[i] ^= 0xff;
            let _ = open(&bad, any);
        }
    }

    #[test]
    fn a_damaged_file_is_named_and_the_rest_are_taken() {
        let mut z = make(&[("good.sut", b"fine", false), ("bad.sut", &[5u8; 400], true), ("also.sut", b"ok", false)]);
        // spoil the deflated body of the second file
        let at = z.windows(5).position(|w| w == b"bad.s").unwrap() + 7;
        for b in &mut z[at..at + 12] {
            *b = 0xff;
        }
        let o = open(&z, any).unwrap();
        assert_eq!(o.files.len(), 2);
        assert_eq!(o.problems.len(), 1);
        assert!(o.problems[0].starts_with("bad.sut:"), "{:?}", o.problems);
    }

    #[test]
    fn a_file_that_says_it_is_small_and_unpacks_large_is_stopped_at_what_it_said() {
        // 20 MB of zeros packs to about 20 KB: the central directory is made to say 1000 bytes
        let big = vec![0u8; 20 << 20];
        let mut z = make(&[("bomb.sut", &big, true)]);
        let said = (big.len() as u32).to_le_bytes();
        let liar = 1000u32.to_le_bytes();
        let mut n = 0;
        let mut i = 0;
        while i + 4 <= z.len() {
            if z[i..i + 4] == said {
                z[i..i + 4].copy_from_slice(&liar);
                n += 1;
            }
            i += 1;
        }
        assert_eq!(n, 2, "local and central header");
        let o = open(&z, any).unwrap();
        assert!(o.files.is_empty());
        assert_eq!(o.problems.len(), 1);
    }

    #[test]
    fn size_and_count_limits_hold() {
        let big = vec![0u8; MAX_FILE + 1];
        let z = make(&[("huge.sut", &big, true), ("small.sut", b"s", false)]);
        let o = open(&z, any).unwrap();
        assert_eq!(o.files.len(), 1);
        assert!(o.problems[0].contains("larger than"), "{:?}", o.problems);
        // more files than the count allows: the rest named once each
        let many: Vec<(String, Vec<u8>)> = (0..MAX_TAKEN + 3).map(|i| (format!("f{i}.sut"), vec![1u8])).collect();
        let refs: Vec<(&str, &[u8], bool)> = many.iter().map(|(n, d)| (n.as_str(), d.as_slice(), false)).collect();
        let o = open(&make(&refs), any).unwrap();
        assert_eq!(o.files.len(), MAX_TAKEN);
        assert_eq!(o.problems.len(), 3);
    }
}
