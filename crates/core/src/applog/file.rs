//! A run's log on the disk, bounded: its beginning (the device, the settings, how the last runs ended)
//! in [`LOG_FILE`], and past that its newest lines in two files written in turn, the older one started
//! afresh when the newer is full. Lines are only ever added, so a crash at any moment leaves every line
//! written before it. Read back, the pieces are one text, with a line where the middle went.

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use super::{LOG_FILE, PREVIOUS_LOG_FILE};

/// The newest lines' two files.
const TAILS: [&str; 2] = ["craftstudiopaint.newest-1.log", "craftstudiopaint.newest-2.log"];

/// A run's log file: written line by line, its beginning and its newest lines kept.
pub(crate) struct LogFile {
    dir: PathBuf,
    file: File,
    /// The bytes written to `file`, and the most it takes.
    written: u64,
    most: u64,
    /// The most each of the newest lines' files takes.
    tail: u64,
    /// The newest lines' files begun so far, and what the one before `file` holds.
    parts: u64,
    before: u64,
    left_out: u64,
    /// A crash in native code is written into this log.
    watched: bool,
}

impl LogFile {
    /// This run's file in `dir`, started afresh (the run before's kept beside it as one file), at most
    /// `most` bytes in all.
    pub(crate) fn open(dir: &Path, most: u64) -> std::io::Result<LogFile> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(LOG_FILE);
        if path.exists() {
            let previous = dir.join(PREVIOUS_LOG_FILE);
            if TAILS.iter().any(|t| dir.join(t).exists()) {
                std::fs::write(&previous, read(dir).unwrap_or_default())?;
            } else {
                let _ = std::fs::rename(&path, previous);
            }
        }
        for t in TAILS {
            let _ = std::fs::remove_file(dir.join(t));
        }
        let head = most / 8;
        let (file, tail) = (File::create(&path)?, (most - head) / 2);
        Ok(LogFile {
            dir: dir.to_owned(),
            file,
            written: 0,
            most: head,
            tail,
            parts: 0,
            before: 0,
            left_out: 0,
            watched: false,
        })
    }

    /// Has a crash in native code written into this log from here on.
    pub(crate) fn watch(&mut self) {
        self.watched = true;
        super::native::watch(&self.file);
    }

    /// Writes `line` and an end of line, in one write.
    pub(crate) fn line(&mut self, line: &str) {
        let bytes = line.len() as u64 + 1;
        if self.written + bytes > self.most && self.next().is_err() {
            // (the disk refuses another file: this one stops at its bound)
            return;
        }
        // (a line longer than a whole file: its beginning)
        let line = match usize::try_from(self.most - self.written) {
            Ok(room) if bytes > self.most - self.written => {
                let mut end = room.saturating_sub(1);
                while !line.is_char_boundary(end) {
                    end -= 1;
                }
                line.get(..end).unwrap_or("")
            }
            _ => line,
        };
        if self.file.write_all(format!("{line}\n").as_bytes()).is_ok() {
            self.written += line.len() as u64 + 1;
        }
    }

    pub(crate) fn flush(&mut self) {
        let _ = self.file.flush();
    }

    /// Goes on in the older of the newest lines' files, started afresh.
    fn next(&mut self) -> std::io::Result<()> {
        let part = self.parts + 1;
        let name = if part % 2 == 1 { TAILS[0] } else { TAILS[1] };
        let mut file = File::create(self.dir.join(name))?;
        // (from the third on, the file started afresh held the part before the last)
        let left_out = self.left_out + if part > 2 { self.before } else { 0 };
        let head = format!("part {part}, {left_out} left out\n");
        file.write_all(head.as_bytes())?;
        self.before = if part > 1 { self.written } else { 0 };
        (self.file, self.parts, self.left_out) = (file, part, left_out);
        (self.written, self.most) = (0, self.tail);
        if self.watched {
            super::native::watch(&self.file);
        }
        Ok(())
    }
}

/// The run's log in `dir`, its pieces as one text; none when there is no log.
pub(crate) fn read(dir: &Path) -> Option<String> {
    let text = |name: &str| std::fs::read(dir.join(name)).ok().map(|b| String::from_utf8_lossy(&b).into_owned());
    let mut all = text(LOG_FILE)?;
    let mut parts: Vec<(u64, u64, String)> = TAILS
        .iter()
        .filter_map(|t| {
            let whole = text(t)?;
            let (head, lines) = whole.split_once('\n')?;
            let (part, left_out) = head.strip_prefix("part ")?.strip_suffix(" left out")?.split_once(", ")?;
            Some((part.parse().ok()?, left_out.parse().ok()?, lines.to_owned()))
        })
        .collect();
    parts.sort_by_key(|p| p.0);
    if let Some((_, left_out, _)) = parts.last()
        && *left_out > 0
    {
        all.push_str(&left_out_line(*left_out));
    }
    for (_, _, lines) in &parts {
        all.push_str(lines);
    }
    Some(all)
}

const LEFT_OUT: (&str, &str) = ("(", " KB of the log left out here)\n");

fn left_out_line(bytes: u64) -> String {
    format!("{}{}{}", LEFT_OUT.0, bytes.div_ceil(1024), LEFT_OUT.1)
}

/// `text`, a run's log, in at most about `most` bytes: its beginning and its newest lines, whole, with
/// one line saying how much went between them (what the log itself left out counted in).
pub(crate) fn shortened(text: &str, most: usize) -> String {
    if text.len() <= most {
        return text.to_owned();
    }
    let mut end = most / 8;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let first = text.get(..end).and_then(|t| t.rfind('\n').and_then(|i| t.get(..=i))).unwrap_or("");
    let last = super::last_lines(text, most - end);
    let gone = text.get(first.len()..text.len() - last.len()).unwrap_or("");
    let already = gone
        .lines()
        .find_map(|l| l.strip_prefix(LEFT_OUT.0)?.strip_suffix(LEFT_OUT.1.trim_end())?.parse::<u64>().ok())
        .unwrap_or(0);
    format!("{first}{}{last}", left_out_line(gone.len() as u64 + already * 1024))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("csp-log-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn on_disk(dir: &Path) -> u64 {
        std::fs::read_dir(dir).unwrap().map(|f| f.unwrap().metadata().unwrap().len()).sum()
    }

    /// After any line (the app may crash there) the disk holds the beginning and the newest lines, whole
    /// and in order, within the bound.
    #[test]
    fn a_full_log_keeps_its_beginning_and_its_newest_lines_at_every_moment() {
        let dir = temp("full");
        let most = 8000;
        let mut f = LogFile::open(&dir, most).unwrap();
        for i in 0..2000u64 {
            f.line(&format!("line {i:04} é"));
            if i % 7 != 0 && i < 1900 {
                continue;
            }
            assert!(on_disk(&dir) <= most + 100, "{} bytes after line {i}", on_disk(&dir));
            let text = read(&dir).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            assert_eq!((lines[0], *lines.last().unwrap()), ("line 0000 é", format!("line {i:04} é").as_str()));
            let numbers: Vec<Option<u64>> =
                lines.iter().map(|l| l.strip_prefix("line ")?.strip_suffix(" é")?.parse().ok()).collect();
            let gaps: Vec<&&str> = lines.iter().zip(&numbers).filter(|(_, n)| n.is_none()).map(|(l, _)| l).collect();
            let kept: Vec<u64> = numbers.iter().flatten().copied().collect();
            let missing = i + 1 - kept.len() as u64;
            if missing == 0 {
                assert_eq!(gaps, Vec::<&&str>::new());
            } else {
                assert_eq!(gaps, [&&*format!("({} KB of the log left out here)", (missing * 13).div_ceil(1024))]);
                // the beginning an eighth, the newest at least a file of its two
                assert!(kept.iter().take_while(|n| **n < 100).count() >= 70, "{kept:?}");
                assert!((i - 250..=i).all(|n| kept.contains(&n)), "after line {i}: {kept:?}");
            }
            assert!(kept.windows(2).all(|w| w[0] < w[1]), "{kept:?}");
        }
        drop(f);
        // the next run finds it whole, as one file, and starts afresh
        let whole = read(&dir).unwrap();
        let mut next = LogFile::open(&dir, most).unwrap();
        next.line("the next run");
        assert_eq!(std::fs::read_to_string(dir.join(PREVIOUS_LOG_FILE)).unwrap(), whole);
        assert_eq!(read(&dir).unwrap(), "the next run\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_line_longer_than_a_file_is_cut() {
        let dir = temp("long");
        let mut f = LogFile::open(&dir, 800).unwrap();
        f.line("first");
        f.line(&"é".repeat(1000));
        f.line("last");
        let text = read(&dir).unwrap();
        assert!(text.starts_with("first\né") && text.ends_with("é\nlast\n") && on_disk(&dir) <= 850, "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_shared_log_too_long_loses_its_middle_and_says_so_once() {
        let mut text: String = (0..100).map(|i| format!("early {i:04}\n")).collect();
        assert_eq!(shortened(&text, 5000), text);
        text.push_str(&left_out_line(5 << 10));
        text.extend((0..1000).map(|i| format!("late {i:05}\n")));
        let short = shortened(&text, 4000);
        assert!(short.len() < 4100 && short.starts_with("early 0000\n") && short.ends_with("late 00999\n"), "{short}");
        let said: Vec<&str> = short.lines().filter(|l| l.contains("left out")).collect();
        // (8143 bytes gone here, and the 5 KB gone before)
        assert_eq!(said, ["(13 KB of the log left out here)"], "{short}");
    }
}
