//! Bringing sub tool files in: one file, several at once, or a .zip of them. What came in and where,
//! and what did not and why, is told in one notice. Files come from other people: how many and how
//! large is bounded (`zipread`), a path inside an archive is never used, and a file that can't be
//! read is named while the others are taken. Nothing here decrypts anything.

use crate::{Session, State, settings, sut, zipread};

/// Where a file's tools went: the tool and group, and the names they took.
pub(crate) struct Placed {
    pub place: String,
    pub names: Vec<String>,
}

fn place_in_hand(st: &State) -> String {
    let tools = st.editor.tools();
    match (tools.tool(), tools.group()) {
        (Some(t), Some(g)) => format!("{} > {}", t.name, g.name),
        (Some(t), None) => t.name.clone(),
        _ => String::new(),
    }
}

/// A read that never takes the app down with it: a file that makes it panic is a file it can't read.
fn guarded<T>(read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or_else(|_| Err("It can't be read.".to_owned()))
}

fn keep(st: &mut State, key: &str, bytes: Vec<u8>, what: &str) {
    if let Some(dir) = &st.settings_dir
        && let Err(e) = settings::keep_sub_tool_file(dir, key, &bytes)
    {
        log::warn!("keeping {what} file {key}: {e}");
    }
    st.sub_tool_files.insert(key.to_owned(), std::sync::Arc::new(bytes));
}

/// One sub tool file (a tool group or Photoshop brush file goes on to `bring_in_group`).
pub(crate) fn bring_in(st: &mut State, name: &str, bytes: Vec<u8>) -> Result<Placed, String> {
    // a tool group file or a Photoshop brush file: a group of its own (measured)
    if sut::is_group(&bytes) || sut::is_brush_file(&bytes) {
        return bring_in_group(st, name, bytes);
    }
    let file = guarded(|| sut::read(name, &bytes))?;
    let key = sut::key_of(&bytes);
    let made = sut::sub_tool_of(file, key.clone());
    if !st.editor.tools_mut().add_sub_tool(made) {
        return Err("There is no tool to take this sub tool.".to_owned());
    }
    keep(st, &key, bytes, "sub tool");
    let names =
        st.editor.tools().group().and_then(|g| g.sub_tools.last()).map(|s| s.name.clone()).into_iter().collect();
    Ok(Placed { place: place_in_hand(st), names })
}

/// A tool group file or Photoshop brush file (measured: a new group named after the file at the end
/// of the tool in hand's groups, chosen).
pub(crate) fn bring_in_group(st: &mut State, name: &str, bytes: Vec<u8>) -> Result<Placed, String> {
    let kind = st
        .editor
        .tools()
        .group()
        .and_then(|g| g.sub_tools.first())
        .filter(|s| s.op.is_none())
        .map_or(craftstudiopaint_engine::subtool::ToolKind::Brush, |s| s.settings.kind);
    let group = guarded(|| {
        if sut::is_brush_file(&bytes) { sut::read_brushes(name, &bytes, kind) } else { sut::read_group(name, &bytes) }
    })?;
    let key = sut::key_of(&bytes);
    let subs = group.sub_tools.into_iter().map(sut::group_sub_tool).collect();
    if !st.editor.tools_mut().add_group(&group.name, subs, Some(key.clone())) {
        return Err("There is no tool to take these sub tools.".to_owned());
    }
    keep(st, &key, bytes, "tool group");
    let names =
        st.editor.tools().group().map(|g| g.sub_tools.iter().map(|s| s.name.clone()).collect()).unwrap_or_default();
    Ok(Placed { place: place_in_hand(st), names })
}

/// Whether a file is one a batch takes by its name out of an archive.
pub(crate) fn is_tool_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [sut::EXTENSION, sut::GROUP_EXTENSION, "abr"].iter().any(|e| lower.ends_with(&format!(".{e}")))
}

/// Whether a file brought in is an archive of them.
pub(crate) fn is_archive(name: &str, bytes: &[u8]) -> bool {
    name.to_ascii_lowercase().ends_with(".zip") || (zipread::looks_like_zip(bytes) && !is_tool_name(name))
}

/// The one notice for a batch, a single line (the message box sets no more): how many came in and
/// where, and which files did not (each one's reason is in the log).
pub(crate) fn report(placed: &[Placed], problems: &[String]) -> String {
    let count: usize = placed.iter().map(|p| p.names.len()).sum();
    let place = match placed
        .iter()
        .map(|p| p.place.as_str())
        .filter(|p| !p.is_empty())
        .collect::<std::collections::BTreeSet<_>>()
    {
        set if set.len() > 1 => format!("{} and elsewhere", placed.first().map_or("", |p| p.place.as_str())),
        set => set.into_iter().next().unwrap_or_default().to_owned(),
    };
    let head = match count {
        0 => "Nothing came in".to_owned(),
        1 => format!(
            "{} came in to {place}",
            placed.iter().flat_map(|p| &p.names).next().map_or("1 sub tool", String::as_str)
        ),
        n => format!("{n} sub tools came in to {place}"),
    };
    let named: Vec<&str> = problems.iter().map(|p| p.split(": ").next().unwrap_or(p)).collect();
    match (count, problems) {
        (_, []) => format!("{head}."),
        (0, [only]) => format!("{head}: {only}"),
        _ => {
            let shown = named.iter().take(3).copied().collect::<Vec<_>>().join(", ");
            let more = if named.len() > 3 { format!(" and {} more", named.len() - 3) } else { String::new() };
            format!("{head}; {} not taken: {shown}{more}.", named.len())
        }
    }
}

/// Several files at once, or a .zip of them: each one is brought in, a bad one is named and the
/// rest are taken. Whether any came in.
pub(crate) fn batch(st: &mut State, items: Vec<(String, Vec<u8>)>, unread: Vec<String>) -> bool {
    let mut problems: Vec<String> = unread.into_iter().take(zipread::MAX_TAKEN).collect();
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (name, bytes) in items {
        if is_archive(&name, &bytes) {
            match zipread::open(&bytes, is_tool_name) {
                Ok(opened) => {
                    if opened.files.is_empty() && opened.problems.is_empty() {
                        problems.push(format!("{name}: no .sut, .sutg or .abr file in it."));
                    }
                    problems.extend(opened.problems.into_iter().map(|p| format!("{name} > {p}")));
                    files.extend(opened.files);
                }
                Err(e) => problems.push(format!("{name}: {e}")),
            }
        } else {
            files.push((name, bytes));
        }
    }
    if files.len() > zipread::MAX_TAKEN {
        problems.push(format!(
            "{} files over the {} that are taken at once were left.",
            files.len() - zipread::MAX_TAKEN,
            zipread::MAX_TAKEN
        ));
        files.truncate(zipread::MAX_TAKEN);
    }
    let mut placed = Vec::new();
    for (name, bytes) in files {
        match bring_in(st, &name, bytes) {
            Ok(p) => placed.push(p),
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    if !placed.is_empty() {
        st.ui.bump_revision();
    }
    // (why alone: a problem begins with the file's name)
    for p in &problems {
        let why = p.rsplit_once(": ").map_or("a file was left", |(_, why)| why);
        crate::applog::tell("sub tool import", why);
    }
    st.ui.tell(report(&placed, &problems));
    !placed.is_empty()
}

#[uniffi::export]
impl Session {
    /// Sub tool files brought in together (the picker's several files, or what another app shared
    /// or opened with the app): `names[i]` is `files[i]`'s name. A .zip is opened and the sub tool,
    /// tool group and brush files in it are taken, whatever folders it keeps them in. `unread`
    /// are lines for files the app could not read at all (a name and why). One notice tells what
    /// came in and where, and what did not and why. Whether any came in.
    pub fn import_sub_tool_files(&self, names: Vec<String>, files: Vec<Vec<u8>>, unread: Vec<String>) -> bool {
        let items: Vec<(String, Vec<u8>)> = names.into_iter().zip(files).collect();
        self.with(|st| batch(st, items, unread))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Dialog;
    use crate::zipread::tests::make;
    use craftstudiopaint_engine::subtool::{BrushSettings, ToolKind};

    fn pen_file(name: &str, size: f32) -> Vec<u8> {
        sut::write(name, ToolKind::Pen, 101, &BrushSettings::round(size), None)
    }

    fn told(s: &Session) -> Option<String> {
        s.with_ui(|ui, _, _| match &ui.dialog {
            Some(Dialog::Message(m)) => Some(m.clone()),
            _ => None,
        })
    }

    fn pen_session(tag: &str) -> (std::sync::Arc<Session>, std::path::PathBuf, std::path::PathBuf) {
        let parent = std::env::temp_dir().join(format!("craftpaint-subimport-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&parent);
        let dir = parent.join("settings");
        std::fs::create_dir_all(&dir).unwrap();
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s.with_ui(|_, e, _| e.select_tool_named("Pen"));
        (s, parent, dir)
    }

    fn group_names(s: &Session) -> Vec<String> {
        s.with_editor(|e| e.tools().group().unwrap().sub_tools.iter().map(|t| t.name.clone()).collect())
    }

    #[test]
    fn a_zip_of_sut_files_comes_in_by_names_only_and_a_bad_one_is_named() {
        let (s, parent, dir) = pen_session("zip");
        let before = group_names(&s).len();
        let zip = make(&[
            ("Brushes/Inky.sut", &pen_file("Inky", 11.0), true),
            ("../../outside/Wash.sut", &pen_file("Wash", 22.0), false),
            ("C:\\sets\\Chalk.sut", &pen_file("Chalk", 33.0), true),
            ("Brushes/broken.sut", b"not a database at all", false),
            ("Brushes/notes.txt", b"hello", false),
        ]);
        assert!(s.import_sub_tool_files(vec!["Brushes.zip".into()], vec![zip], vec![]));
        let names = group_names(&s);
        assert_eq!(names.len(), before + 3, "{names:?}");
        assert_eq!(names[before..], ["Inky", "Wash", "Chalk"]);
        let said = told(&s).expect("a notice");
        assert!(said.starts_with("3 sub tools came in to Pen > "), "{said}");
        assert!(said.contains("1 not taken: broken.sut"), "{said}");
        assert!(!said.contains('\n'), "one line only: {said}");
        // the three are kept with the settings, and nothing was written anywhere else
        assert_eq!(dir.join("sub tools").read_dir().unwrap().count(), 3);
        assert_eq!(parent.read_dir().unwrap().count(), 1, "nothing beside the settings folder");
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn several_files_come_in_together_and_a_zip_dropped_on_the_window_too() {
        let (s, parent, _) = pen_session("several");
        let before = group_names(&s).len();
        let (a, b) = (pen_file("A", 5.0), pen_file("B", 6.0));
        assert!(s.import_sub_tool_files(vec!["A.sut".into(), "B.sut".into()], vec![a.clone(), b], vec![]));
        assert_eq!(group_names(&s)[before..], ["A", "B"]);
        assert!(told(&s).unwrap().starts_with("2 sub tools came in to Pen > "));
        // dropped: a zip by its name
        let zip = make(&[("x/C.sut", &pen_file("C", 7.0), true), ("x/A.sut", &a, true)]);
        assert!(s.drop_file("Set.zip".into(), String::new(), zip));
        assert_eq!(group_names(&s)[before + 2..], ["C", "A 2"]);
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn one_file_is_told_and_what_cannot_be_read_is_told_never_a_crash() {
        let (s, parent, _) = pen_session("single");
        let before = group_names(&s).len();
        assert!(s.import_sub_tool_files(vec!["One.sut".into()], vec![pen_file("One", 9.0)], vec![]));
        assert_eq!(group_names(&s).len(), before + 1);
        assert!(told(&s).unwrap().starts_with("One came in to Pen > "), "one file is told too");
        // an archive that is none, a broken one, an empty one, one with no tool in it
        for (name, bytes) in [
            ("Bad.zip", b"PK\x03\x04junk junk junk junk junk".to_vec()),
            ("Empty.zip", Vec::new()),
            ("Text.zip", make(&[("a.txt", b"hi", false)])),
        ] {
            assert!(!s.import_sub_tool_files(vec![name.into()], vec![bytes], vec![]), "{name}");
            let said = told(&s).unwrap();
            assert!(said.starts_with("Nothing came in: ") && said.contains(name), "{said}");
        }
        assert_eq!(group_names(&s).len(), before + 1);
        // a file the app could not read comes in as a line of its own
        assert!(!s.import_sub_tool_files(vec![], vec![], vec!["Big.zip: it is larger than the app takes.".into()]));
        assert!(told(&s).unwrap().contains("Big.zip"));
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn the_notice_is_one_line_with_the_count_the_place_and_the_names_left() {
        let p =
            |place: &str, n: usize| Placed { place: place.into(), names: (0..n).map(|i| format!("t{i}")).collect() };
        assert_eq!(report(&[p("Pen > Ink", 3)], &[]), "3 sub tools came in to Pen > Ink.");
        assert_eq!(report(&[p("Pen > Ink", 1)], &[]), "t0 came in to Pen > Ink.");
        assert_eq!(report(&[], &["a.sut: it is damaged.".into()]), "Nothing came in: a.sut: it is damaged.");
        let bad: Vec<String> = ["a", "b", "c", "d", "e"].iter().map(|n| format!("{n}.sut: no.")).collect();
        assert_eq!(
            report(&[p("Pen > Ink", 2)], &bad),
            "2 sub tools came in to Pen > Ink; 5 not taken: a.sut, b.sut, c.sut and 2 more."
        );
        assert!(report(&[p("Pen > Ink", 1), p("Brush > Wet", 1)], &[]).contains("and elsewhere"));
    }
}
