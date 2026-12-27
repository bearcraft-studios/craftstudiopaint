//! The user's files as the interface knows them: File › Recent's list, a file that couldn't be opened
//! told in plain words, a place picked for a file that is never written, and the notices waiting to be
//! read.

use super::{Dialog, FileKind, RECENT_FILES, Ui, UiRequest};

/// The most notices kept waiting behind the one that shows.
const NOTICES: usize = 8;
/// As much of a file's name as a notice shows.
const NAME_SHOWN: usize = 60;

/// A file of File › Recent.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    /// Its whole name (without its ending when it was listed by an earlier version).
    pub name: String,
    /// A path, or the system's address for it.
    pub location: String,
}

impl Recent {
    /// Its name without the ending.
    pub fn stem(&self) -> &str {
        stem(&self.name)
    }

    /// Where it is, as it reads: its path; of the system's address the folder and the name where it
    /// says them, else the file's whole name.
    pub fn place(&self) -> String {
        let Some((scheme, rest)) = self.location.split_once("://") else { return self.location.clone() };
        // (Android's: the document's own name in its provider comes last, its slashes written as codes)
        let last = if scheme == "file" { rest } else { rest.rsplit('/').next().unwrap_or(rest) };
        let said = percent_decoded(last);
        let steps: Vec<&str> = said.rsplit(':').next().unwrap_or(&said).split('/').filter(|s| !s.is_empty()).collect();
        match steps.as_slice() {
            [.., folder, file] => format!("{folder}/{file}"),
            _ => self.name.clone(),
        }
    }
}

/// `text` with its `%20`s read.
fn percent_decoded(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&b, after)) = rest.split_first() {
        let code = (b == b'%').then(|| after.get(..2)).flatten();
        let read = code.and_then(|c| std::str::from_utf8(c).ok()).and_then(|c| u8::from_str_radix(c, 16).ok());
        (rest, _) = match read {
            Some(v) => (after.get(2..).unwrap_or_default(), out.push(v)),
            None => (after, out.push(b)),
        };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A file's name without its ending: what follows the last point where that is one (`v1.2` has none).
pub(crate) fn stem(name: &str) -> &str {
    let name = std::path::Path::new(name).file_name().and_then(|n| n.to_str()).unwrap_or(name);
    let Some((stem, ending)) = name.rsplit_once('.').filter(|(s, _)| !s.is_empty()) else { return name };
    let lower = ending.to_ascii_lowercase();
    let ours = lower == FileKind::Project.extension() || lower == crate::files::OLD_EXTENSION;
    let one = (1..=4).contains(&ending.len())
        && ending.bytes().all(|b| b.is_ascii_alphanumeric())
        && ending.bytes().any(|b| b.is_ascii_alphabetic());
    if ours || one { stem } else { name }
}

/// Whether file `name` has an ending (`v1.2` has none).
pub fn has_ending(name: &str) -> bool {
    stem(name).len() < name.len()
}

/// `name` as a notice says it.
fn shown_name(name: &str) -> String {
    name.chars().take(NAME_SHOWN).collect()
}

/// What is said of a file that couldn't be opened: `gone`, it isn't there (or may not be read) any more,
/// else `reason`.
pub(crate) fn unopened(name: &str, reason: &str, gone: bool) -> String {
    let name = if name.is_empty() { "The file".to_owned() } else { format!("\u{201C}{}\u{201D}", shown_name(name)) };
    if gone {
        return format!(
            "{name} couldn't be opened: it was moved, renamed or deleted, or this app may no longer read it. Use Open to choose it where it is now."
        );
    }
    let reason = reason.trim().trim_end_matches('.');
    if reason.is_empty() {
        format!("{name} couldn't be opened.")
    } else {
        format!("{name} couldn't be opened: {reason}.")
    }
}

/// What is said of an empty file.
pub(crate) fn empty(name: &str) -> String {
    format!(
        "\u{201C}{}\u{201D} is empty (0 bytes): no drawing was ever written into it, so there is nothing to open.",
        shown_name(name)
    )
}

impl Ui {
    /// A file at `location` was opened or saved: first in File › Recent (not one that is only lent: it
    /// can't be opened again later).
    pub fn remember_file(&mut self, name: &str, location: &str) {
        if location.is_empty() || self.lent.contains(location) {
            return;
        }
        self.recent.retain(|r| r.location != location);
        self.recent.insert(0, Recent { name: name.to_owned(), location: location.to_owned() });
        self.recent.truncate(RECENT_FILES);
        self.bump();
    }

    /// Whether the system lent the file at `location` only for now.
    pub fn set_lent(&mut self, location: String, lent: bool) {
        if lent {
            self.lent.insert(location);
        } else {
            self.lent.remove(&location);
        }
    }

    /// The file at `location` couldn't be read to be opened (see [`unopened`]); File › Recent knows its
    /// name where the system doesn't say it any more.
    pub fn open_failed(&mut self, name: &str, location: &str, reason: &str, gone: bool) {
        let listed = self.listed_name(location);
        let said = unopened(listed.as_deref().unwrap_or(name), reason, gone);
        self.tell(said);
    }

    /// The name File › Recent has for the file at `location`.
    pub fn listed_name(&self, location: &str) -> Option<String> {
        self.recent.iter().find(|r| r.location == location).map(|r| r.name.clone())
    }

    // ---- notices ----

    /// Something the user should know: it shows at once, and a notice not read yet shows again after it.
    pub fn tell(&mut self, message: String) {
        self.pending = None;
        // (it is read first: a save that failed leaves the app open)
        self.quit_waits = false;
        self.reverting = None;
        self.told_over = None;
        self.notices.retain(|n| *n != message);
        if let Some(Dialog::Message(unread)) = self.dialog.take().filter(|_| self.notices.len() < NOTICES)
            && unread != message
        {
            self.notices.push(unread);
        }
        self.dialog = Some(Dialog::Message(message));
        self.bump();
    }

    /// The notice another one was shown over, once that is read.
    pub(super) fn next_notice(&mut self) {
        if self.dialog.is_none()
            && let Some(message) = self.notices.pop()
        {
            self.dialog = Some(Dialog::Message(message));
            self.bump();
        }
    }

    /// `message` needn't be read any more.
    fn take_back(&mut self, message: &str) {
        self.notices.retain(|n| n != message);
        if self.told_over.is_none() && matches!(&self.dialog, Some(Dialog::Message(m)) if m == message) {
            self.dialog = None;
            self.next_notice();
            self.bump();
        }
    }

    // ---- places picked ----

    /// `location` was picked for a file, and something is asked before it is written: the system made an
    /// empty one there meanwhile, which goes when the person thinks better of it.
    pub(super) fn place_waits(&mut self, location: &str) {
        if let Some(old) = self.place_waiting.replace(location.to_owned()).filter(|l| l != location) {
            self.requests.push(UiRequest::PlaceUnused { location: old });
        }
    }

    /// Whether nothing is asked any more of the place picked.
    pub(super) fn place_let_go(&self) -> bool {
        self.place_waiting.is_some() && self.dialog.is_none()
    }

    /// The requests made since the last call.
    pub fn take_requests(&mut self) -> Vec<UiRequest> {
        let mut asked = std::mem::take(&mut self.requests);
        if let Some(place) = &self.place_waiting {
            let writes = |r: &UiRequest| matches!(r, UiRequest::Save { location: Some(l), .. } if l == place);
            if asked.iter().any(writes) {
                self.place_waiting = None;
            } else if self.place_let_go() {
                asked.extend(self.place_waiting.take().map(|location| UiRequest::PlaceUnused { location }));
            }
        }
        asked
    }

    // ---- a save the system cut short ----

    /// The document whose place is being picked now.
    pub(crate) fn place_asked_for(&self) -> Option<u64> {
        self.asking.then(|| self.asked_document())
    }

    /// The document just opened again is the one whose place was being picked as the app stopped.
    pub(super) fn save_resumes(&mut self) {
        self.asked_doc = Some(self.doc_id);
        self.resumed = Some(self.doc_id);
    }

    /// That document, once.
    pub(crate) fn take_resumed(&mut self) -> Option<u64> {
        self.resumed.take()
    }

    /// What was told of the one document that came back, taken back once that is saved.
    pub(super) fn recovered_saved(&mut self) {
        if let Some(message) = self.recovered_told.take() {
            self.take_back(&message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FileKind, Recent, stem};

    #[test]
    fn a_name_loses_its_ending_and_nothing_else() {
        for (name, is) in [
            ("Page.craft", "Page"),
            ("Page.CLIP", "Page"),
            ("old.craftpaint", "old"),
            ("a photo.jpeg", "a photo"),
            ("v1.2", "v1.2"),
            ("v1.2 final.craft", "v1.2 final"),
            ("Mr. Fox and friends", "Mr. Fox and friends"),
            ("我的画.craft", "我的画"),
            ("no ending", "no ending"),
            (".craft", ".craft"),
            ("", ""),
        ] {
            assert_eq!(stem(name), is, "{name}");
        }
    }

    #[test]
    fn a_recent_file_says_where_it_is_not_the_systems_address() {
        let place = |name: &str, location: &str| Recent { name: name.into(), location: location.into() }.place();
        assert_eq!(place("a.clip", "C:/x/a.clip"), "C:/x/a.clip");
        assert_eq!(place("a.clip", "/home/me/a.clip"), "/home/me/a.clip");
        let docs = "content://com.android.externalstorage.documents/document/primary%3ADocuments%2Frich%20page.craft";
        assert_eq!(place("rich page.craft", docs), "Documents/rich page.craft");
        let raw = "content://downloads/document/raw%3A%2Fstorage%2Femulated%2F0%2FDownload%2F%C3%89t%C3%A9.craft";
        assert_eq!(place("Été.craft", raw), "Download/Été.craft");
        // an address that says nothing: the whole name
        assert_eq!(place("my page.clip", "content://downloads/document/msf%3A98"), "my page.clip");
        assert_eq!(place("my page.clip", "content://downloads/document/22"), "my page.clip");
        assert_eq!(place("p.craft", "file:///private/var/mobile/Documents/p.craft"), "Documents/p.craft");
        assert_eq!(place("p.craft", "content://x/100%"), "p.craft");
    }

    #[test]
    fn every_package_says_the_app_opens_its_own_files() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |f: &str| std::fs::read_to_string(root.join(f)).unwrap_or_else(|e| panic!("{f}: {e}"));
        for kind in [FileKind::Project.extension(), crate::files::OLD_EXTENSION] {
            for (file, line) in [
                ("packaging/windows/craftstudiopaint.wxs", format!("Software\\Classes\\.{kind}\"")),
                ("packaging/macos/Info.plist", format!("<string>{kind}</string>")),
                ("packaging/linux/craftstudiopaint-mime.xml", format!("*.{kind}\"")),
                ("ios/project.yml", kind.to_owned()),
            ] {
                assert!(read(file).contains(&line), "{file} doesn't name .{kind}");
            }
        }
        assert!(read("packaging/linux/craftstudiopaint.desktop").contains("Exec=craftstudiopaint %F"));
        // Android: a file is matched by its name both with a type given and with none
        let manifest = read("android/app/src/main/AndroidManifest.xml");
        let filters: Vec<&str> = manifest.split("<intent-filter").skip(1).collect();
        for kind in ["craft", "craftpaint", "clip", "psd", "psb", "cmc"] {
            let name = format!(".*\\\\.{kind}\"");
            let by_name: Vec<_> = filters.iter().filter(|f| f.contains(&name)).collect();
            assert_eq!(by_name.len(), 2, ".{kind}");
            assert_eq!(by_name.iter().filter(|f| f.contains("mimeType")).count(), 1, ".{kind}");
        }
    }
}
