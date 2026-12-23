//! Bringing sub tool files in: one file, several at once, or a .zip of them. What came in and where,
//! and what did not and why, is told in one notice. Files come from other people: how many and how
//! large is bounded (`zipread`), a path inside an archive is never used, and a file that can't be
//! read is named while the others are taken. Nothing here decrypts anything.

use craftstudiopaint_engine::subtool::ToolKind;
use craftstudiopaint_engine::tools::{SubTool, ToolSet};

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
pub(crate) fn guarded<T>(read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read)).unwrap_or_else(|_| Err("It can't be read.".to_owned()))
}

/// A file read: its key, its bytes and the sub tool or group in it, ready to be placed.
struct Made {
    key: String,
    bytes: Vec<u8>,
    tools: Tools,
}

enum Tools {
    One(Box<SubTool>),
    Group { name: String, subs: Vec<SubTool> },
}

/// The kind a Photoshop brush file's brushes are made: the group in hand's.
fn kind_in_hand(tools: &ToolSet) -> ToolKind {
    let first = tools.group().and_then(|g| g.sub_tools.first());
    first.filter(|s| s.op.is_none()).map_or(ToolKind::Brush, |s| s.settings.kind)
}

/// File `name` read, whatever of the tool files it is. Nothing of the session is needed for it.
fn read(name: &str, bytes: Vec<u8>, kind: ToolKind) -> Result<Made, String> {
    // a tool group file or a Photoshop brush file: a group of its own (measured)
    if sut::is_group(&bytes) || sut::is_brush_file(&bytes) {
        return read_group(name, bytes, kind);
    }
    let file = guarded(|| sut::read(name, &bytes))?;
    let key = sut::key_of(&bytes);
    Ok(Made { tools: Tools::One(Box::new(sut::sub_tool_of(file, key.clone()))), key, bytes })
}

fn read_group(name: &str, bytes: Vec<u8>, kind: ToolKind) -> Result<Made, String> {
    let group = guarded(|| {
        if sut::is_brush_file(&bytes) { sut::read_brushes(name, &bytes, kind) } else { sut::read_group(name, &bytes) }
    })?;
    let subs = group.sub_tools.into_iter().map(sut::group_sub_tool).collect();
    Ok(Made { key: sut::key_of(&bytes), bytes, tools: Tools::Group { name: group.name, subs } })
}

/// Keeps the file with the settings in folder `dir`, so that its tools are there at the next start.
fn keep(dir: Option<&std::path::Path>, made: &Made) {
    if let Some(dir) = dir
        && let Err(e) = settings::keep_sub_tool_file(dir, &made.key, &made.bytes)
    {
        log::warn!("keeping sub tool file {}: {e}", made.key);
    }
}

/// Puts what a file read holds where a file brought in goes: a sub tool at the end of the group in
/// hand, a group at the end of the tool in hand's groups, chosen (measured). A stroke under way goes on:
/// it is for the caller to end it or to put back what was in hand.
fn place(st: &mut State, made: Made) -> Result<Placed, String> {
    let tools = st.editor.tools_beside_a_stroke();
    let group = matches!(made.tools, Tools::Group { .. });
    let added = match made.tools {
        Tools::One(sub) => tools.add_sub_tool(*sub),
        Tools::Group { name, subs } => tools.add_group(&name, subs, Some(made.key.clone())),
    };
    if !added {
        return Err(format!("There is no tool to take {}.", if group { "these sub tools" } else { "this sub tool" }));
    }
    st.sub_tool_files.insert(made.key, std::sync::Arc::new(made.bytes));
    let subs = st.editor.tools().group().map_or(&[][..], |g| g.sub_tools.as_slice());
    let from = if group { 0 } else { subs.len().saturating_sub(1) };
    let names = subs.iter().skip(from).map(|s| s.name.clone()).collect();
    Ok(Placed { place: place_in_hand(st), names })
}

/// One sub tool file (a tool group or Photoshop brush file goes on to `bring_in_group`).
pub(crate) fn bring_in(st: &mut State, name: &str, bytes: Vec<u8>) -> Result<Placed, String> {
    let made = read(name, bytes, kind_in_hand(st.editor.tools()))?;
    keep(st.settings_dir.as_deref(), &made);
    st.editor.end_stroke();
    place(st, made)
}

/// A tool group file or Photoshop brush file (measured: a new group named after the file at the end
/// of the tool in hand's groups, chosen).
pub(crate) fn bring_in_group(st: &mut State, name: &str, bytes: Vec<u8>) -> Result<Placed, String> {
    let made = read_group(name, bytes, kind_in_hand(st.editor.tools()))?;
    keep(st.settings_dir.as_deref(), &made);
    st.editor.end_stroke();
    place(st, made)
}

/// Which tool, group and sub tool are in hand (each by its place in its list), and the group's name.
#[derive(Clone, PartialEq)]
struct Hand {
    tool: usize,
    group: usize,
    sub: usize,
    named: String,
}

impl Hand {
    fn of(tools: &ToolSet) -> Hand {
        let group = tools.group();
        Hand {
            tool: tools.current(),
            group: tools.tool().map_or(0, |t| t.selected),
            sub: group.map_or(0, |g| g.selected),
            named: group.map_or_else(String::new, |g| g.name.clone()),
        }
    }

    /// Takes the group in hand again; the sub tool it has chosen is left as it is.
    fn take_group(&self, tools: &mut ToolSet) {
        tools.select_tool(self.tool);
        tools.select_group(self.group);
    }

    /// Whether the group is still where it was.
    fn stands(&self, tools: &ToolSet) -> bool {
        let group = tools.tools.get(self.tool).and_then(|t| t.groups.get(self.group));
        group.is_some_and(|g| g.name == self.named)
    }
}

/// Places the files of a batch begun with `then` in hand, all of them in one go. They go where the
/// person was as they picked them. The last one is chosen, unless the person took up another tool
/// since or draws just now: that one stays in hand.
fn place_all(st: &mut State, then: &Hand, made: Vec<(String, Made)>, problems: &mut Vec<String>) -> Vec<Placed> {
    let now = Hand::of(st.editor.tools());
    let busy = now != *then || st.editor.drawing();
    // (going to the group and back chooses nothing: a locked sub tool keeps its changes)
    st.editor.tools_beside_a_stroke().set_quiet(true);
    if busy && then.stands(st.editor.tools()) {
        then.take_group(st.editor.tools_beside_a_stroke());
    }
    let mut placed = Vec::new();
    for (name, made) in made {
        match place(st, made) {
            Ok(p) => placed.push(p),
            Err(e) => problems.push(format!("{name}: {e}")),
        }
    }
    let tools = st.editor.tools_beside_a_stroke();
    if busy {
        now.take_group(tools);
        tools.select_sub_tool(now.sub);
    }
    tools.set_quiet(false);
    placed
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

/// Several files at once, or a .zip of them: the files to bring in (an archive's taken out of it), and
/// a line for each that can't be, after `unread`'s. Nothing of the session is needed for it.
fn gathered(items: Vec<(String, Vec<u8>)>, unread: Vec<String>) -> (Vec<(String, Vec<u8>)>, Vec<String>) {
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
    (files, problems)
}

/// A batch is in: the one notice of what came in (`placed`) and what did not (`problems`). Whether any
/// came in.
fn tell_batch(st: &mut State, placed: &[Placed], problems: &[String]) -> bool {
    if !placed.is_empty() {
        st.ui.bump_revision();
    }
    // (why alone: a problem begins with the file's name)
    for p in problems {
        let why = p.rsplit_once(": ").map_or("a file was left", |(_, why)| why);
        crate::applog::tell("sub tool import", why);
    }
    st.ui.tell(report(placed, problems));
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
        self.await_tools();
        let items: Vec<(String, Vec<u8>)> = names.into_iter().zip(files).collect();
        // read and kept without the session: the canvas and the interface go on while a large batch is
        // (held for all of it, the app stood still for seconds, and the system offers to close an app that
        // does). Placed in one go when all are read, whatever the person did meanwhile
        let (then, kind, dir) = self.look(|st| {
            let tools = st.editor.tools();
            (Hand::of(tools), kind_in_hand(tools), st.settings_dir.clone())
        });
        let (files, mut problems) = gathered(items, unread);
        let mut made = Vec::new();
        for (name, bytes) in files {
            match read(&name, bytes, kind) {
                Ok(m) => {
                    keep(dir.as_deref(), &m);
                    made.push((name, m));
                }
                Err(e) => problems.push(format!("{name}: {e}")),
            }
        }
        self.with(|st| {
            let placed = place_all(st, &then, made, &mut problems);
            // (kept at once: the person may leave the app just then)
            if !placed.is_empty() {
                st.keep_if_changed(true);
            }
            tell_batch(st, &placed, &problems)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::touch::{Phase, PointerEvent, PointerKind};
    use crate::ui::Dialog;
    use crate::zipread::tests::make;
    use craftstudiopaint_engine::subtool::BrushSettings;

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

    /// `n` pen files, P0 on.
    fn pens(n: u8) -> (Vec<String>, Vec<Vec<u8>>) {
        (0..n).map(|i| (format!("P{i}.sut"), pen_file(&format!("P{i}"), 3.0 + f32::from(i)))).unzip()
    }

    /// The pen put down on the canvas and moved: a stroke under way.
    fn begin_stroke(st: &mut State) {
        for (phase, x) in [(Phase::Down, 560.0), (Phase::Move, 600.0)] {
            let ev = PointerEvent::new(1, phase, PointerKind::Pen, x, 400.0, 0.5, 0.0, 0.0);
            st.touches.handle(&mut st.editor, ev);
        }
        assert!(st.editor.stroking());
    }

    #[test]
    fn a_batch_is_read_without_the_session_and_placed_in_one_go() {
        let (s, parent, dir) = pen_session("held");
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let there = group_names(&s).len();
        let (names, files) = pens(5);
        let before = s.shared.state.lock().counts;
        assert!(s.import_sub_tool_files(names, files, vec![]));
        let after = s.shared.state.lock().counts;
        // the session held to see where they go and to place them, not while they are read and kept
        assert_eq!((after.locks - before.locks, after.looked_after - before.looked_after), (2, 1));
        assert!(told(&s).unwrap().starts_with("5 sub tools came in to Pen > "));
        // in the middle of a stroke too they are kept there and then (the app may be left next)
        s.with(begin_stroke);
        let (names, files) = pens(2);
        assert!(s.import_sub_tool_files(names, files, vec![]));
        let again = Session::new();
        again.set_settings_folder(dir.to_string_lossy().into_owned());
        again.with_ui(|_, e, _| e.select_tool_named("Pen"));
        assert_eq!(group_names(&again).len(), there + 7);
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn a_batch_goes_where_it_was_picked_for_and_leaves_what_the_person_took_up_since() {
        let (s, parent, _) = pen_session("since");
        let then = s.look(|st| Hand::of(st.editor.tools()));
        let before = group_names(&s);
        let read_pens = || {
            let (names, files) = pens(3);
            names.into_iter().zip(files).map(|(n, f)| (n.clone(), read(&n, f, ToolKind::Pen).ok().unwrap())).collect()
        };
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        // another tool taken up while the files are read: it stays in hand, the pens with the pens
        s.with_editor(|e| e.select_tool_named("Sketch"));
        let (pencil, pencils) = (s.look(|st| Hand::of(st.editor.tools())), group_names(&s));
        assert!(pencil != then);
        let mut problems = Vec::new();
        let placed = s.with(|st| place_all(st, &then, read_pens(), &mut problems));
        assert_eq!((placed.len(), problems.len()), (3, 0));
        assert!(s.look(|st| Hand::of(st.editor.tools())) == pencil && group_names(&s) == pencils);
        s.with_editor(|e| e.select_tool_named("Pen"));
        assert_eq!(group_names(&s), [before.clone(), vec!["P0".into(), "P1".into(), "P2".into()]].concat());
        // a stroke under way with the pen in hand: it goes on with that pen, and once more they come in
        s.with_editor(|e| {
            e.tools_mut().select_sub_tool(0);
        });
        let then = s.look(|st| Hand::of(st.editor.tools()));
        s.with(|st| {
            begin_stroke(st);
            let placed = place_all(st, &then, read_pens(), &mut Vec::new());
            assert_eq!(placed[0].names, ["P0 2"]);
            assert!(st.editor.stroking() && Hand::of(st.editor.tools()) == then);
        });
        assert_eq!(group_names(&s).len(), before.len() + 6);
        // the stroke is whole once the pen lifts: one step to undo
        s.with(|st| {
            let ev = PointerEvent::new(1, Phase::Up, PointerKind::Pen, 640.0, 400.0, 0.5, 0.0, 0.1);
            st.touches.handle(&mut st.editor, ev);
            assert!(!st.editor.stroking() && st.editor.undo() && !st.editor.undo());
        });
        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn two_batches_at_once_beside_drawing_all_come_in_and_are_there_at_the_next_start() {
        let (s, parent, dir) = pen_session("twice");
        s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
        let before = group_names(&s).len();
        std::thread::scope(|t| {
            for tag in ["A", "B"] {
                let s = &s;
                t.spawn(move || {
                    let names = (0..20).map(|i| format!("{tag}{i}.sut")).collect();
                    let files = (0..20u8).map(|i| pen_file(&format!("{tag}{i}"), 3.0 + f32::from(i))).collect();
                    assert!(s.import_sub_tool_files(names, files, vec![]));
                });
            }
            // drawn on meanwhile, the app left as well
            for i in 0..40u8 {
                let x = 400.0 + f32::from(i);
                for phase in [Phase::Down, Phase::Move, Phase::Up] {
                    s.with(|st| {
                        let ev = PointerEvent::new(1, phase, PointerKind::Pen, x, 400.0, 0.5, 0.0, 0.0);
                        st.touches.handle(&mut st.editor, ev);
                    });
                }
                if i % 10 == 0 {
                    s.keep_settings();
                }
            }
        });
        let names = group_names(&s);
        assert_eq!(names.len(), before + 40);
        // each batch together
        let first = names[before..].iter().position(|n| n == "A0").unwrap();
        assert!(first == 0 || first == 20, "{names:?}");
        drop(s);
        let again = Session::new();
        again.set_settings_folder(dir.to_string_lossy().into_owned());
        again.with_ui(|_, e, _| e.select_tool_named("Pen"));
        assert_eq!(group_names(&again), names);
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
