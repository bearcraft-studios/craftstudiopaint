//! What the log leaves out: the user's home folder, the system's addresses of files, files' names,
//! and names the user gave (a sub tool brought in from a file carries the file's). Every line goes
//! through [`scrub`] before it is written.

use std::borrow::Cow;
use std::collections::HashSet;
use std::sync::OnceLock;

use craftstudiopaint_engine::tools::{SubTool, ToolSet};

/// The user's home folder, when it is one that tells who they are (deeper than `/data` or `/root`).
fn home() -> Option<&'static str> {
    static HOME: OnceLock<Option<String>> = OnceLock::new();
    HOME.get_or_init(|| {
        let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).ok()?;
        let deep = home.split(['/', '\\']).filter(|p| !p.is_empty()).count() >= 2;
        deep.then_some(home)
    })
    .as_deref()
}

/// What begins a file's address or its place in the shared storage.
const PLACES: [&str; 4] = ["content://", "file://", "/storage/", "/sdcard/"];

/// `text` with the user's home folder as `~`, and what follows a file's address or a place in the
/// shared storage left out (up to a quote, `: ` or the line's end).
pub(crate) fn scrub(text: &str) -> Cow<'_, str> {
    let mut text = Cow::Borrowed(text);
    if let Some(home) = home() {
        // (as it is, with the other slashes, and as a quoted text writes it)
        for form in [home.to_owned(), home.replace('\\', "/"), home.replace('\\', "\\\\")] {
            if text.contains(&form) {
                text = Cow::Owned(text.replace(&form, "~"));
            }
        }
    }
    for place in PLACES {
        if !text.contains(place) {
            continue;
        }
        let mut out = String::with_capacity(text.len());
        let mut rest: &str = &text;
        while let Some((before, after)) = rest.split_once(place) {
            out.push_str(before);
            out.push_str(place);
            out.push_str("...");
            let quote = after.find(['"', '\'', '\n', '\u{201d}']);
            let end = [quote, after.find(": ")].into_iter().flatten().min().unwrap_or(after.len());
            rest = after.get(end..).unwrap_or("");
        }
        out.push_str(rest);
        text = Cow::Owned(out);
    }
    text
}

/// The tools' and sub tools' names the app comes with.
static OURS: OnceLock<HashSet<String>> = OnceLock::new();

/// The names the app comes with are `tools`' (a new session's, before any setting kept).
pub(crate) fn know_names(tools: &ToolSet) {
    OURS.get_or_init(|| {
        let mut names = HashSet::new();
        for t in &tools.tools {
            names.insert(t.name.clone());
            names.extend(t.groups.iter().flat_map(|g| &g.sub_tools).map(|s| s.name.clone()));
        }
        names
    });
}

fn ours(name: &str) -> bool {
    OURS.get().is_some_and(|n| n.contains(name))
}

/// A sub tool as the log names it: by its own name when it is one the app comes with (a copy or a
/// renamed one by the one it was made from).
pub(crate) fn sub_tool(s: &SubTool) -> &str {
    if s.kept.is_some() {
        "an imported sub tool"
    } else if ours(&s.origin) {
        &s.origin
    } else if s.is_custom() {
        "a sub tool of their own"
    } else {
        "another sub tool"
    }
}

/// The tool in hand and its sub tool, as the log names them.
pub(crate) fn in_hand(tools: &ToolSet) -> (String, String) {
    let tool = tools.tool().map_or("no tool", |t| if ours(&t.name) { t.name.as_str() } else { "another tool" });
    (tool.to_owned(), sub_tool(tools.sub_tool()).to_owned())
}

/// The kinds of file the log names by their extension; any other could be part of a name.
const KINDS: [&str; 18] = [
    crate::files::EXTENSION,
    crate::files::OLD_EXTENSION,
    crate::clip::EXTENSION,
    "cmc",
    "png",
    "psd",
    "psb",
    "jpg",
    "jpeg",
    "bmp",
    "tif",
    "tiff",
    "tga",
    "webp",
    "sut",
    "sutg",
    "abr",
    "zip",
];

/// File `name`'s kind in words: `a .clip file`, or `a file of another kind`.
pub(crate) fn kind_of(name: &str) -> String {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase());
    match ext.as_deref().and_then(|e| KINDS.iter().find(|k| **k == e)) {
        Some(k) => format!("a .{k} file"),
        None => "a file of another kind".to_owned(),
    }
}

/// `text` (why a file couldn't be read or written) without the file's `name`.
pub(crate) fn without_name(text: &str, name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let mut out = without_paths(text);
    if !name.is_empty() {
        out = out.replace(name, "(the file)");
    }
    let stem = name.rsplit_once('.').map_or(name, |(s, _)| s);
    // (a name of a letter or two would take the words apart: only where it is quoted)
    if stem.chars().count() >= 4 {
        out = out.replace(stem, "(the file)");
    } else if !stem.is_empty() {
        out =
            out.replace(&format!("\u{201c}{stem}\u{201d}"), "(the file)").replace(&format!("\"{stem}\""), "(the file)");
    }
    out
}

/// `text` with every path in it left out, whatever it is to (up to a quote, `: ` or the line's end):
/// for the system's words on a file, which may name its folders.
fn without_paths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = path_at(rest) {
        let (before, path) = rest.split_at(at);
        out.push_str(before);
        out.push_str("(a path)");
        // (a drive's own colon isn't the end)
        let end = path.find(['"', '\'', '\n', '\u{201d}']).into_iter().chain(path.find(": ")).min();
        rest = path.get(end.unwrap_or(path.len())..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

/// Where the first path in `text` begins: `C:\\`, `~/`, or a `/` that begins a word.
fn path_at(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let is = |i: usize, want: &[u8]| b.get(i).is_some_and(|c| want.contains(c));
    (0..b.len()).filter(|i| text.is_char_boundary(*i)).find(|&i| {
        let begins = i == 0 || is(i - 1, b" \"'(\n");
        let drive = b.get(i).is_some_and(u8::is_ascii_alphabetic) && is(i + 1, b":") && is(i + 2, b"\\/");
        begins && (drive || (is(i, b"~") && is(i + 1, b"\\/")) || is(i, b"/") || (is(i, b"\\") && is(i + 1, b"\\")))
    })
}

/// What a notice the app shows says of a file, from past the file's name on (`couldn't be saved:
/// no space left`); none for a notice that isn't of that form.
pub(crate) fn notice(text: &str) -> Option<String> {
    let at = [" couldn't be ", " wasn't saved"].iter().filter_map(|m| text.rfind(m)).max()?;
    let name = text.get(..at)?;
    text.get(at + 1..).map(|said| without_name(said, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_loses_the_home_folder_and_files_addresses() {
        let home = home().expect("the test's user has a home folder");
        let said = scrub(&format!("in {home}/art and {:?}", home.replace('/', "\\"))).into_owned();
        assert!(!said.contains(home), "{said}");
        assert_eq!(
            scrub("open \"content://docs/tree/My%20Secret\": denied; /storage/emulated/0/My Secret.clip: ENOENT"),
            "open \"content://...\": denied; /storage/...: ENOENT"
        );
        assert!(matches!(scrub("stroke: pen, 12 px"), Cow::Borrowed(_)));
    }

    #[test]
    fn files_and_notices_are_told_without_names() {
        assert_eq!(kind_of("My Secret.CLIP"), "a .clip file");
        assert_eq!(kind_of("letter.to mum"), "a file of another kind");
        assert_eq!(kind_of("secret"), "a file of another kind");
        assert_eq!(without_name("\u{201c}Mum\u{201d} isn't a picture", "Mum.png"), "(the file) isn't a picture");
        assert_eq!(
            without_name("My Secret.png: My Secret is cut short", "My Secret.png"),
            "(the file): (the file) is cut short"
        );
        let said = |text| notice(text).unwrap_or_default();
        assert_eq!(said("It couldn't be true.clip couldn't be saved: full"), "couldn't be saved: full");
        assert_eq!(
            said("Mum.clip couldn't be read: D:\\My Art\\Mum.clip: denied"),
            "couldn't be read: (a path): denied"
        );
        assert_eq!(said("Mum.clip couldn't be read: /mnt/My Art/x: denied"), "couldn't be read: (a path): denied");
        assert_eq!(said("Mum.clip couldn't be read: 1/2 of Mum.clip"), "couldn't be read: 1/2 of (the file)");
        assert_eq!(notice("My Secret isn't one"), None);
    }

    #[test]
    fn a_sub_tool_the_user_named_is_told_by_what_it_was_made_from() {
        let mut tools = ToolSet::defaults();
        know_names(&tools);
        let first = tools.sub_tool().name.clone();
        assert_eq!(in_hand(&tools).1, first);
        assert!(tools.duplicate_sub_tool("My Secret", None));
        assert_eq!(in_hand(&tools).1, first);
        let mut own = SubTool::custom("My Secret", tools.settings().kind);
        assert_eq!(sub_tool(&own), "a sub tool of their own");
        own.kept = Some("key".to_owned());
        assert_eq!(sub_tool(&own), "an imported sub tool");
    }
}
