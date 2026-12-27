//! The menu bar's menus: what each holds (only what the app can do), its keys and its state.

use super::FileKind;
use super::adjust::AdjustKind;
use super::animation::AnimAction;
use super::hits::Action;
use super::importing::ImportFrom;
use super::layout::LayoutKind;
use crate::commands::Command;
use crate::editor::Editor;
use crate::editor::acting::Act;
use crate::layers::LayerAction;

/// The menu bar's titles, left to right.
pub const TITLES: [&str; 10] =
    ["File", "Edit", "Story(P)", "Animation", "Layer", "Select", "View", "Filter", "Window", "Help"];

/// One line of a menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub label: String,
    pub keys: &'static str,
    pub action: Option<Action>,
    pub enabled: bool,
    /// Shows a tick.
    pub checked: bool,
    /// A submenu's lines.
    pub sub: Vec<Item>,
    /// A separator line (nothing else of it shows).
    pub separator: bool,
}

fn item(label: &str, keys: &'static str, action: Action, enabled: bool) -> Item {
    Item {
        label: label.to_owned(),
        keys,
        action: Some(action),
        enabled,
        checked: false,
        sub: Vec::new(),
        separator: false,
    }
}

fn checked(label: &str, keys: &'static str, action: Action, enabled: bool, on: bool) -> Item {
    Item { checked: on, ..item(label, keys, action, enabled) }
}

fn sub(label: &str, items: Vec<Item>) -> Item {
    let enabled = items.iter().any(|i| i.enabled);
    Item { label: label.to_owned(), keys: "", action: None, enabled, checked: false, sub: items, separator: false }
}

fn sep() -> Item {
    Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    }
}

/// A menu with nothing the app can do yet.
fn nothing_yet() -> Vec<Item> {
    vec![item("(Nothing here yet)", "", Action::Nothing, false)]
}

/// A line the app doesn't do yet: shown greyed where the measured menu has it.
fn off(label: &str, keys: &'static str) -> Item {
    item(label, keys, Action::Nothing, false)
}

/// A greyed line with its submenu's arrow (the submenu not built).
fn off_sub(label: &str) -> Item {
    sub(label, vec![off("(Not available)", "")])
}

/// A greyed line with a tick (measured on, not built here).
fn off_on(label: &str, keys: &'static str) -> Item {
    Item { checked: true, ..off(label, keys) }
}

/// The Animation menu (measured: its lines, their submenus and which are lit on an animation work
/// at its first frame; on an illustration only New animation layer, Timeline's New timeline and the
/// views live). The lines not built are greyed: the 2D camera, audio, keyframes, labels, the graph
/// editor, the exposure sheets, the light table's registering.
fn animation_menu(e: &Editor) -> Vec<Item> {
    let a = |x: AnimAction| Action::Anim(x);
    let anim = e.timeline().is_some();
    let folder = e.chosen_anim_folder().is_some() && anim;
    let moves = e.frame_moves();
    let timelines = e.animation().map_or(0, |x| x.timelines.len());
    let current = e.animation().map_or(0, |x| x.current);
    let enabled = e.animation().is_some_and(|x| x.enabled);
    let ticks = super::animation::play_ticks(e.play_settings());
    let view = e.animation().map(|x| (x.edited_only, x.onion.on)).unwrap_or((false, false));
    let keyed = e.keyframes_on();
    let light = e.animation().map_or((false, false, false), |x| {
        let target = x.light.locked;
        let any = match target {
            Some(c) => x.light.cels.iter().any(|(k, l)| *k == c && !l.is_empty()),
            None => !x.light.canvas.is_empty(),
        };
        (x.light.on, target.is_some(), any)
    });
    let key = e.key_here_on_layer();
    vec![
        sub(
            "New animation layer",
            vec![
                item("Animation folder", "", a(AnimAction::NewFolder), anim),
                off("2D camera folder", ""),
                off("Audio", ""),
            ],
        ),
        item("New animation cel", "", a(AnimAction::NewCel), e.can_new_cel()),
        sub(
            "Edit track",
            vec![
                // the keyframe here when there is one (the official help), else the cel set here
                if key.is_some() {
                    item("Delete", "", a(AnimAction::DeleteKeyframe), true)
                } else {
                    item("Delete", "", a(AnimAction::RemoveCel), e.key_here().is_some())
                },
                off("Cut", ""),
                off("Copy", ""),
                off("Paste", ""),
                sep(),
                checked("Enable keyframes on this layer", "", a(AnimAction::ToggleKeyframes), anim, keyed),
                item("Add keyframe", "", a(AnimAction::AddKeyframe), e.can_add_keyframe()),
                item("Switch keyframe to hold interpolation(Q)", "", a(AnimAction::KeyInterp(0)), key.is_some()),
                item("Switch keyframe to linear interpolation", "", a(AnimAction::KeyInterp(1)), key.is_some()),
                item("Switch keyframe to smooth interpolation", "", a(AnimAction::KeyInterp(2)), key.is_some()),
                checked("Edit layers with active keyframes", "", a(AnimAction::EditKeyed), keyed, e.key_editing()),
                item("Delete all keyframes", "", a(AnimAction::DeleteKeyframes), keyed),
                sep(),
                item("Assign cel to frame...", "", a(AnimAction::AssignCelDialog), folder),
                off("Assign multiple cels(B)...", ""),
                off("Create all supported cels(N)", ""),
                item("Rename in timeline order(X)", "", a(AnimAction::RenameTimelineOrder), folder),
                item("Rename in layer order", "", a(AnimAction::RenameLayerOrder), folder),
                item("Select previous cel", "", a(AnimAction::SelectPreviousCel), folder),
                item("Select next cel", "", a(AnimAction::SelectNextCel), folder),
                sep(),
                off("Combine clips", ""),
                off("Divide clip", ""),
                item("Set as first displayed frame", "", a(AnimAction::FirstDisplayed), anim),
                item("Set as last displayed frame", "", a(AnimAction::LastDisplayed), anim),
            ],
        ),
        sub(
            "Animation curve(F)",
            vec![
                off("Graph Editor(F)", ""),
                off_on("Snap to X axis", ""),
                off("Snap to Y axis", ""),
                off("Unpair handles(B)", ""),
            ],
        ),
        sep(),
        item("Play/Stop", "", a(AnimAction::PlayStop), anim),
        sub(
            "Playback settings",
            vec![
                checked("Play in real time", "", a(AnimAction::PlaySetting(0)), anim, ticks[0]),
                checked("Play all frames", "", a(AnimAction::PlaySetting(1)), anim, ticks[1]),
                sep(),
                checked("Loop play", "", a(AnimAction::PlaySetting(2)), anim, ticks[2]),
                checked("Render 2D camera", "", a(AnimAction::PlaySetting(3)), anim, ticks[3]),
                checked("Render before starting playback", "", a(AnimAction::PlaySetting(4)), anim, ticks[4]),
                sep(),
                checked("Prefer speed", "", a(AnimAction::PlaySetting(5)), anim, ticks[5]),
                checked("Prefer quality", "", a(AnimAction::PlaySetting(6)), anim, ticks[6]),
            ],
        ),
        sub(
            "Move frame",
            vec![
                item("Go to start", "", a(AnimAction::GoStart), moves[0]),
                item("Go to end", "", a(AnimAction::GoEnd), moves[1]),
                item("Go to previous frame", "", a(AnimAction::GoPrevious), moves[2]),
                item("Go to next frame", "", a(AnimAction::GoNext), moves[3]),
                item("Previous keyframe", "", a(AnimAction::PreviousKey), keyed),
                item("Next keyframe", "", a(AnimAction::NextKey), keyed),
                item("Go to specified frame...", "", a(AnimAction::GoToDialog), anim),
                off("Go to timeline label...", ""),
            ],
        ),
        sep(),
        sub(
            "Label",
            vec![
                off("Create timeline label...", ""),
                off("Delete timeline label(R)", ""),
                off("Create track label(D)...", ""),
                off("Delete track label", ""),
                off("Create inbetween track label \u{201C}\u{25CB}\u{201D}", ""),
                off("Create inbetween track label \u{201C}\u{25CF}\u{201D}(J)", ""),
            ],
        ),
        sub(
            "Timeline",
            vec![
                checked("Enable timeline", "", a(AnimAction::EnableTimeline), anim, enabled && anim),
                sep(),
                item("New timeline...", "", a(AnimAction::NewTimelineDialog), true),
                item("Go to previous timeline", "", a(AnimAction::PreviousTimeline), current > 0),
                item("Go to next timeline", "", a(AnimAction::NextTimeline), current + 1 < timelines),
                item("Change settings...", "", a(AnimAction::SettingsDialog), anim),
                item("Change frame rate...", "", a(AnimAction::FrameRateDialog), anim),
                off("Manage timeline(O)...", ""),
                sep(),
                item("Insert frame...", "", a(AnimAction::InsertFramesDialog), anim),
                item("Delete frame...", "", a(AnimAction::DeleteFramesDialog), anim),
                sep(),
                off("Apply current exposure sheet to digital exposure sheet...", ""),
                off("Load changes to digital exposure sheet...", ""),
                off("Digital exposure sheet settings...", ""),
            ],
        ),
        sep(),
        sub(
            "Show animation cels",
            vec![
                checked("Show edited cel only", "", a(AnimAction::EditedCelOnly), anim, view.0),
                checked("Enable onion skin", "", a(AnimAction::Onion), anim, view.1),
                item("Onion skin settings...", "", a(AnimAction::OnionDialog), anim),
                sep(),
                off("Check cel motion by key input", ""),
                off("Check surrounding cels by key input(A)", ""),
            ],
        ),
        sub(
            "Light table",
            vec![
                checked("Enable light table(V)", "", a(AnimAction::LightTable(0)), anim, light.0),
                checked(
                    "Lock current animation cel as editing target(F)",
                    "",
                    a(AnimAction::LightTable(1)),
                    folder,
                    light.1,
                ),
                sep(),
                item("Register selected layer", "", a(AnimAction::LightTable(2)), anim),
                off("Select and register file", ""),
                off("Register layer copied from another canvas", ""),
                off("Register onion skin images", ""),
                sep(),
                off("Deregister selected image from light table", ""),
                item("Deregister all images from light table", "", a(AnimAction::LightTable(3)), light.2),
                sep(),
                off("Move canvas to center...", ""),
            ],
        ),
        off_on("Show 2D camera frames", ""),
        off_on("Show camera path", ""),
        off("Show all field guides", ""),
        sep(),
        off_on("Audio scrubbing", ""),
    ]
}

/// File › Export animation (measured: lit on an animation work; the animated WebP, the cels, the
/// scene and exposure sheet files and the audio not built here).
fn export_animation(files: &FileInfo) -> Vec<Item> {
    let a = |x: AnimAction| Action::Anim(x);
    let on = files.animated;
    vec![
        item("Image sequence...", "", a(AnimAction::ExportSequence), on),
        item("Animated GIF...", "", a(AnimAction::ExportFile(FileKind::Gif)), on),
        item("Animated sticker (APNG)...", "", a(AnimAction::ExportFile(FileKind::Apng)), on),
        item("Animated WebP...", "", a(AnimAction::ExportFile(FileKind::WebpAnim)), on),
        item("Movie...", "", a(AnimAction::ExportFile(FileKind::Avi)), on),
        sep(),
        off("Export animation cels...", ""),
        off("OpenToonz Scene File...", ""),
        off("Exposure sheet(C)...", ""),
        off("Audio...", ""),
    ]
}

/// File › Timelapse: recording on or off, and the video of what was recorded.
fn timelapse(files: &FileInfo) -> Item {
    sub(
        "Timelapse",
        vec![
            checked("Record timelapse", "", Action::LapseRecord, true, files.recording),
            item("Export timelapse", "", Action::LapseExport, files.recorded),
        ],
    )
}

/// What the File menu shows of the open documents and the files used lately.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FileInfo {
    /// How many documents are open (Close needs another one).
    pub docs: usize,
    /// Files opened or saved lately, newest first: name and location.
    pub recent: Vec<crate::ui::Recent>,
    /// The palettes shown (the Window menu ticks them).
    pub shown: Vec<crate::ui::layout::Palette>,
    /// The command bar shows; the advanced tool settings window is open (the Window menu ticks them).
    pub command_bar: bool,
    pub advanced: bool,
    /// The canvas window's scroll bars show (the View menu ticks it).
    pub scroll_bar: bool,
    /// The documents' tab bar kept with one document open (the Window menu ticks it).
    pub always_tabs: bool,
    /// The bars under a selection and under the text being typed show (the View menu ticks them).
    pub selection_launcher: bool,
    /// The selection's border shows (the View menu ticks it while there is a selection).
    pub selection_border: bool,
    pub text_launcher: bool,
    pub object_launcher: bool,
    /// View › Ruler Bar is shown.
    pub ruler_bar: bool,
    /// The document shown has a file of its own to go back to (File › Revert).
    pub revert: bool,
    /// The system's photo library, camera and other apps to hand a picture to.
    pub pictures: super::importing::SystemPictures,
    /// The Timeline palette shows (the Window menu ticks it).
    pub timeline: bool,
    /// The document shown is an animation work (File › Export animation lit).
    pub animated: bool,
    /// The canvas shown records its timelapse, and has recorded something.
    pub recording: bool,
    pub recorded: bool,
    /// What the Story menu's lines need: a work shown, a page chosen or open.
    pub story: crate::ui::story::MenuState,
    /// Window › Palette dock's ticks: Fix the width of palette dock, Lock palette height, Lock palette
    /// position.
    pub dock: [bool; 3],
    /// The registered workspaces and the one loaded last (Window › Workspace).
    pub workspaces: crate::ui::workspaces::MenuNames,
    /// Its lines under them, one a booth: the palette that stands for it, the names it is told by and
    /// whether its icons open a pop-up.
    pub booths: Vec<(crate::ui::layout::Palette, String, bool)>,
}

/// File › Recent's lines (measured: numbered, the name, then the file's place in brackets;
/// "None" greyed when there are none).
fn recent_items(recent: &[crate::ui::Recent]) -> Vec<Item> {
    if recent.is_empty() {
        return vec![item("None", "", Action::Nothing, false)];
    }
    recent
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let line = format!("{} {}  [{}]", i + 1, r.stem(), r.place());
            item(&line, "", Action::OpenRecent(i as u8), true)
        })
        .collect()
}

/// The Story menu's lines (measured, with a work's page manager shown: nothing chosen, the page
/// lines greyed; a page chosen, all but Split Pages live for a single page).
pub fn story_items(st: &crate::ui::story::MenuState) -> Vec<Item> {
    use crate::ui::story::{ManagerLayout, StoryAction as S};
    let a = |s: S| Action::Story(s);
    let (work, page) = (st.work, st.work && st.page);
    let one = st.single;
    let layouts: Vec<Item> = ManagerLayout::NAMES
        .iter()
        .enumerate()
        .map(|(k, name)| checked(name, "", a(S::Layout(k as u8)), work, usize::from(st.layout) == k))
        .chain([sep(), checked("Auto-scroll", "", a(S::AutoScroll), work, st.auto_scroll)])
        .collect();
    vec![
        item("Open page(J)", "", a(S::OpenPage), page || one),
        item("Open page with new tab(K)", "", a(S::OpenPageTab), page || one),
        item("First Page", "", a(S::First), page && !st.first),
        item("Previous Page", "", a(S::Previous), page && !st.first),
        item("Next Page", "", a(S::Next), (page && !st.last) || one),
        item("Last Page", "", a(S::Last), page && !st.last),
        item("Specific Page...", "", a(S::Specific), page),
        sep(),
        item("Add Page(N)", "", a(S::Add), page || one),
        item("Add Page (Advanced)...", "", a(S::AddAdvanced), page || one),
        item("Import Page(s)...", "", a(S::Import), page || one),
        off("Replace page(H)...", ""),
        item("Duplicate Page", "", a(S::Duplicate), page || one),
        item("Delete Page", "", a(S::Delete), page),
        sep(),
        item("Combine Pages...", "", a(S::Combine), page && st.combine),
        item("Split Pages...", "", a(S::Split), page && st.split),
        sep(),
        item("Change page settings(B)...", "", a(S::PageSettings), one),
        item("Change project settings...", "", a(S::ProjectSettings), work || one),
        item("Sort page file names", "", a(S::SortNames), work),
        sep(),
        item("Page Manager(W)", "", a(S::PageManager), work),
        sub("Page Manager Layout(Q)", layouts),
        sub(
            "Page Reordering(Y)",
            vec![
                checked("Drag", "", a(S::Reorder(false)), work, !st.reorder_ctrl),
                checked("Ctrl + Drag", "", a(S::Reorder(true)), work, st.reorder_ctrl),
            ],
        ),
        sep(),
        sub(
            "View",
            vec![
                checked("Page-by-page", "", a(S::View(false)), work, !st.webtoon),
                checked("Webtoon", "", a(S::View(true)), work, st.webtoon),
            ],
        ),
        // (GUESS: live in the webtoon view only)
        sub(
            "Webtoon reading direction(X)",
            vec![
                checked("Right-to-left", "", a(S::WebtoonWay(true)), st.webtoon, st.webtoon && st.wrap_left),
                checked("Left-to-right", "", a(S::WebtoonWay(false)), st.webtoon, st.webtoon && !st.wrap_left),
            ],
        ),
        sep(),
        item("Apply layer comps(Q)...", "", a(S::ApplyComps), st.comps),
        off_sub("Binding process(U)"),
        off_sub("Edit text(Z)"),
        off_sub("Group work(T)"),
    ]
}

/// The lines of menu `index` for the editor as it stands; `desktop` adds Quit, and the tablet app's
/// are [`tablet_lines`], its Help without About and Version information (measured: they are in its
/// logo menu).
pub fn items(index: usize, e: &Editor, kind: LayoutKind, desktop: bool, files: &FileInfo) -> Vec<Item> {
    let v = webtoon_lines(lines(index, e, kind, desktop, files), files.story.webtoon);
    if desktop {
        return v;
    }
    let in_logo = |it: &Item| it.action == Some(Action::About) || it.label == "Version information...";
    tablet_lines(if index == HELP { v.into_iter().filter(|it| !in_logo(it)).collect() } else { v })
}

/// The phone's App Settings (measured): the logo menu's lines with the app's own two last.
pub fn phone_app_items() -> Vec<Item> {
    let mut v = logo_items();
    let own: Vec<Item> = v.drain(..2).collect();
    // (the line that parted them from the rest parts them at the foot)
    v.rotate_left(1);
    v.extend(own);
    v
}

/// File › Export webtoon, after Timelapse (read), in the webtoon view alone (GUESS: the menu read
/// over other documents hasn't it).
const EXPORT_WEBTOON: &str = "Export webtoon...";
const WEBTOON: Action = Action::Story(crate::ui::story::StoryAction::ExportWebtoon);

/// `v` without the lines that only show in the webtoon view, out of it.
fn webtoon_lines(mut v: Vec<Item>, shown: bool) -> Vec<Item> {
    v.retain(|it| shown || it.label != EXPORT_WEBTOON);
    v
}

/// The single-layer export's formats (File › Export (Single Layer)).
fn single_layer_formats() -> Vec<Item> {
    vec![
        item(".bmp (BMP)...", "", Action::Export(FileKind::Bmp), true),
        item(".jpg (JPEG)...", "", Action::Export(FileKind::Jpeg), true),
        item(".png (PNG)...", "", Action::ExportPng, true),
        item(".tif (TIFF)...", "", Action::Export(FileKind::Tiff), true),
        item(".tga (Targa)...", "", Action::Export(FileKind::Tga), true),
        item(".webp (WebP)...", "", Action::Export(FileKind::Webp), true),
        item(".psb(Photoshop Big Document)...", "", Action::Export(FileKind::Psb), true),
        item(".psd (Photoshop Document)...", "", Action::ExportPsd, true),
    ]
}

/// File › Import's lines (measured; read: the words of those after Batch import, the desktop's and the
/// tablet's). A picture's come in, from a file and where the system has them from the photo library and
/// the camera; the rest isn't built.
fn import_items(files: &FileInfo, desktop: bool) -> Vec<Item> {
    let has = files.pictures;
    let from = |label: &str, f: ImportFrom, on: bool| item(label, "", Action::Import(f), on);
    let mut v = vec![
        from("Image...", ImportFrom::Image, true),
        from("Pattern from Image...", ImportFrom::Pattern, true),
        off("Create file object...", ""),
        off("Movie...", ""),
        off("3D Data(M)...", ""),
        off("Vector...", ""),
        off("Audio...", ""),
        off("Batch import(U)...", ""),
        sep(),
        off("Pose Scanner (image) (Technology preview)...", ""),
    ];
    if has.photos {
        v.extend([off("Pose Scanner (camera)...", ""), off("Pose Scanner (photo library)...", "")]);
    }
    v.push(sep());
    if desktop {
        v.extend([off("Scan...", ""), off("Select Scan Device...", "")]);
    } else {
        v.push(from("Camera...", ImportFrom::Camera, has.camera));
    }
    if has.photos {
        v.push(from("From photo library...", ImportFrom::Photo, true));
    }
    v.extend([sep(), off("Exposure sheet...", "")]);
    v
}

/// The Android tablet's lines the iPad's File menu doesn't have (read: it names the photo library).
const STORAGE_ONLY: [&str; 2] = ["Flatten and save to device storage", "File operation/Share..."];

/// The tablet app's File menu (measured): new canvases from the clipboard and from the device's
/// storage (a picture opened as a new canvas; on the iPad from the photo library), saving and exporting
/// to the device's storage, the photo library and sharing (lit where the system has them). The settings' rows the desktop keeps in File are
/// in the tablet's logo menu ([`logo_items`]). The clipboard's line in the current version's words
/// (read: where the measured version had "from app clipboard", its interface strings now hold the
/// desktop's line, the system's clipboard taking copies).
fn tablet_file(files: &FileInfo) -> Vec<Item> {
    let has = files.pictures;
    let mut v = vec![
        item("New...", "Ctrl+N", Action::New, true),
        item("Create New from Clipboard", "", Action::NewFromClipboard, true),
        if has.photos {
            item("Create new from photo library...", "", Action::Import(ImportFrom::NewFromPhoto), true)
        } else {
            item("Create new from device storage...", "", Action::Open, true)
        },
        item("Open...", "Ctrl+O", Action::Open, true),
        sub("Recent", recent_items(&files.recent)),
        sep(),
        item("Close", "Ctrl+W", Action::Close, files.docs > 1),
        item("Save", "Ctrl+S", Action::Save, true),
        item("Save as...", "Shift+Alt+S", Action::SaveAs, true),
        sub(
            "Save Duplicate",
            vec![
                item(".craft...", "", Action::Export(FileKind::Project), true),
                item(".clip...", "", Action::Export(FileKind::Clip), true),
            ],
        ),
        item("Revert...", "", Action::Revert, files.revert),
        sep(),
        item("Export to photo library", "", Action::ExportPhoto, has.photos),
        sub("Export (Single Layer)", single_layer_formats()),
        sub("Flatten and save to device storage", single_layer_formats()),
        sub(
            "Export multiple pages",
            vec![
                item(".pdf(PDF format)...", "", Action::ExportPdf, true),
                item("Batch export...", "", Action::BatchExport, true),
                sep(),
                off("3D Preview for Binding...", ""),
                off("Export fanzine printing data...", ""),
                off("Open exporting destination of fanzine printing data...", ""),
                sep(),
                off("Export EPUB data...", ""),
                off("Open exporting destination of EPUB data...", ""),
                off("Export settings for EPUB data...", ""),
            ],
        ),
        sub("Export animation", export_animation(files)),
        off_sub("Special Export"),
        sep(),
        timelapse(files),
        item(EXPORT_WEBTOON, "", WEBTOON, files.story.webtoon),
        sep(),
        sub("Import", import_items(files, false)),
        off("Batch process...", ""),
        sep(),
        off("File operation/Share...", ""),
        item("Quick Share...", "", Action::ShareCanvas, has.share),
    ];
    v.retain(|it| !(has.photos && STORAGE_ONLY.contains(&it.label.as_str())));
    v
}

/// The tablet app's logo menu, at the menu bar's left (measured: its rows in their order and
/// groups): About and Version information, the settings, fonts, the pen's devices, Simple Mode. The
/// measured rows for the maker's own companion app, purchases and licence aren't ours; the paired
/// remote's row keeps its place greyed, in our words.
pub fn logo_items() -> Vec<Item> {
    vec![
        item(&format!("About {}...", crate::APP_NAME), "", Action::About, true),
        off("Version information...", ""),
        sep(),
        item("Preferences...", "", Action::Preferences, true),
        off("Privacy Settings...", ""),
        item("Command Bar Settings...", "", Action::BarSettings, true),
        item("Shortcut Settings...", "", SHORTCUTS, true),
        off("Air Action Settings...", ""),
        item("Modifier Key Settings...", "", Action::ModifierKeys(false), true),
        sep(),
        off("Manage fonts...", ""),
        sep(),
        off("Connect to smartphone...", ""),
        off_sub("Remote controller"),
        item("Pen Pressure Settings...", "", PEN_PRESSURE, true),
        sep(),
        item("Switch to Simple Mode", "", Action::SimpleMode(true), true),
    ]
}

pub(crate) const SHORTCUTS: Action = Action::Shortcuts(super::shortcut_settings::ShortcutAction::Open);
pub(crate) const PEN_PRESSURE: Action = Action::PenPressure(super::pen_pressure::PressureAction::Open);

/// The Help menu's place on the menu bar.
const HELP: usize = 9;

/// The desktop's lines the tablet app names its own way (measured: its Window menu).
const TABLET_RENAMED: [(&str, &str); 1] = [("Hide Title Bar(J)", "Hide Menu Bar")];

/// The desktop's lines the tablet app's menus don't have (measured: its Edit menu).
const DESKTOP_ONLY: [&str; 3] =
    ["Copy vectors as SVG(K)", "Pick screen color(X)...", "Hide windows and pick screen color(Y)..."];

/// A menu's or title's words as the tablet app shows them: without the desktop's key letter or
/// figure at their end or before "..." ("Convert to drawing color(H)" is "Convert to drawing
/// color", "Tool Sliders(3)" "Tool Sliders") or "(Technology preview)", and in the tablet's own
/// words where they differ ([`TABLET_RENAMED`]).
pub fn tablet_words(label: &str) -> String {
    let label = label.replace(" (Technology preview)", "");
    let label = TABLET_RENAMED.iter().find(|(d, _)| *d == label).map_or(label, |(_, t)| (*t).to_owned());
    let (words, dots) = match label.strip_suffix("...") {
        Some(w) => (w, "..."),
        None => (label.as_str(), ""),
    };
    let b = words.as_bytes();
    let key = b.len() >= 3
        && b.get(b.len() - 3) == Some(&b'(')
        && b.get(b.len() - 2).is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && b.last() == Some(&b')');
    match words.get(..words.len().saturating_sub(3)) {
        Some(w) if key => format!("{w}{dots}"),
        _ => label.clone(),
    }
}

/// The tablet app's menus (measured): the desktop's lines less [`DESKTOP_ONLY`], each in
/// [`tablet_words`], with no separator left at either end or doubled.
pub fn tablet_lines(v: Vec<Item>) -> Vec<Item> {
    let kept: Vec<Item> = v
        .into_iter()
        .filter(|it| !DESKTOP_ONLY.contains(&it.label.as_str()))
        .map(|it| Item { label: tablet_words(&it.label), sub: tablet_lines(it.sub), ..it })
        .collect();
    let mut out: Vec<Item> = Vec::with_capacity(kept.len());
    for it in kept {
        if it.separator && out.last().is_none_or(|l| l.separator) {
            continue;
        }
        out.push(it);
    }
    if out.last().is_some_and(|l| l.separator) {
        out.pop();
    }
    out
}

fn lines(index: usize, e: &Editor, kind: LayoutKind, desktop: bool, files: &FileInfo) -> Vec<Item> {
    let doc = e.document();
    let layer = doc.layer(e.layer());
    let raster = layer.is_some_and(|l| !l.is_folder());
    let folder = layer.is_some_and(|l| l.is_folder());
    let paintable = layer.is_some_and(|l| l.paintable());
    let has_mask = layer.is_some_and(|l| l.mask.is_some());
    let adjustable = e.can_adjust();
    // (these go to all the layers chosen: greyed only when none of them can take them)
    let correctable = e.can_act(Act::Correct);
    let placeable = e.can_act(Act::Transform) && !e.transforming();
    let flag = |f: fn(&craftstudiopaint_engine::document::Layer) -> bool| layer.is_some_and(f);
    let selected = e.selection().is_some();
    let editable = layer.is_some_and(|l| !l.locked);
    let raster_kind = layer.is_some_and(|l| l.kind == craftstudiopaint_engine::document::LayerKind::Raster);
    let vector_kind = layer.is_some_and(|l| l.kind == craftstudiopaint_engine::document::LayerKind::Vector);
    match index {
        0 if !desktop => tablet_file(files),
        0 => {
            let mut v = vec![
                item("New...", "Ctrl+N", Action::New, true),
                item("Create New from Clipboard", "", Action::NewFromClipboard, true),
                off("Create new from movie", ""),
                item("Open...", "Ctrl+O", Action::Open, true),
                sub("Recent(F)", recent_items(&files.recent)),
                sep(),
                item("Close", "Ctrl+W", Action::Close, files.docs > 1),
                item("Save", "Ctrl+S", Action::Save, true),
                item("Save as...", "Shift+Alt+S", Action::SaveAs, true),
                sub(
                    "Save Duplicate(R)",
                    vec![
                        item(".craft...", "", Action::Export(FileKind::Project), true),
                        item(".clip...", "", Action::Export(FileKind::Clip), true),
                    ],
                ),
                item("Revert(G)...", "", Action::Revert, files.revert),
                sep(),
                sub(
                    "Export (Single Layer)",
                    vec![
                        item(".bmp (BMP)...", "", Action::Export(FileKind::Bmp), true),
                        item(".jpg (JPEG)...", "", Action::Export(FileKind::Jpeg), true),
                        item(".png (PNG)...", "", Action::ExportPng, true),
                        item(".tif (TIFF)...", "", Action::Export(FileKind::Tiff), true),
                        item(".tga (Targa)...", "", Action::Export(FileKind::Tga), true),
                        item(".webp (WebP)...", "", Action::Export(FileKind::Webp), true),
                        item(".psb(Photoshop Big Document)...", "", Action::Export(FileKind::Psb), true),
                        item(".psd (Photoshop Document)...", "", Action::ExportPsd, true),
                    ],
                ),
                sub(
                    "Export multiple pages(Y)",
                    vec![
                        item(".pdf(PDF format)...", "", Action::ExportPdf, true),
                        item("Batch export...", "", Action::BatchExport, true),
                        sep(),
                        off("3D Preview for Binding...", ""),
                        off("Export fanzine printing data...", ""),
                        off("Open exporting destination of fanzine printing data...", ""),
                        sep(),
                        off("Export EPUB data...", ""),
                        off("Open exporting destination of EPUB data...", ""),
                        off("Export settings for EPUB data...", ""),
                    ],
                ),
                sub("Export animation(Y)", export_animation(files)),
                off_sub("Special Export(W)"),
                sep(),
                timelapse(files),
                item(EXPORT_WEBTOON, "", WEBTOON, files.story.webtoon),
                sep(),
                sub("Import", import_items(files, true)),
                off("Batch process...", ""),
                sep(),
                off("Print Settings(D)...", ""),
                off("Print...", "Ctrl+P"),
                sep(),
                item("Preferences...", "Ctrl+K", Action::Preferences, true),
                off("Privacy Settings...", ""),
                item("Command Bar Settings...", "", Action::BarSettings, true),
                item("Shortcut Settings...", "Ctrl+Shift+Alt+K", SHORTCUTS, true),
                item("Modifier Key Settings...", "Ctrl+Shift+Alt+Y", Action::ModifierKeys(false), true),
                sep(),
                off("Manage fonts...", ""),
                sep(),
                off("Connect to smartphone...", ""),
                item("Pen Pressure Settings(J)...", "", PEN_PRESSURE, true),
            ];
            if desktop {
                v.push(sep());
                v.push(item("Quit(X)", "Ctrl+Q", Action::Quit, true));
            }
            v
        }
        1 => vec![
            item("Undo", "Ctrl+Z", Action::Cmd(Command::Undo), e.can_undo()),
            item("Redo", "Ctrl+Y", Action::Cmd(Command::Redo), e.can_redo()),
            sep(),
            item("Cut", "Ctrl+X", Action::Cut, e.selection().is_some() && paintable && raster_kind),
            item("Copy", "Ctrl+C", Action::Copy, e.can_copy()),
            off("Copy vectors as SVG(K)", ""),
            item("Paste", "Ctrl+V", Action::Paste, e.can_paste()),
            item("Paste to shown position", "Ctrl+Shift+V", Action::PasteShown, e.can_paste()),
            sep(),
            item("Delete", "Del", Action::Clear, e.can_act(Act::Clear) || e.deletes_3d()),
            item("Delete Outside Selection", "Shift+Del", Action::ClearOutside, selected && e.can_act(Act::Clear)),
            off("Smart Smoothing...", ""),
            off_sub("Remove tones (Technology preview)"),
            item("Fill", "Alt+Del", Action::Fill, e.can_act(Act::Fill)),
            off("Advanced Fill...", ""),
            off_sub("Colorize (Technology preview)"),
            off("Shading Assist(F)...", ""),
            item("Convert to drawing color(H)", "", Action::ToDrawingColour, paintable && (raster_kind || vector_kind)),
            item(
                "Outline Selection(G)...",
                "",
                Action::OutlineSelection,
                e.selection().is_some() && paintable && raster_kind,
            ),
            item("Convert brightness to opacity", "", Action::BrightnessToOpacity, paintable && raster_kind),
            sep(),
            off_sub("Register Material(J)"),
            sub(
                "Tonal Correction(D)",
                vec![
                    item("Brightness/Contrast...", "", Action::Adjust(AdjustKind::BrightnessContrast), correctable),
                    item(
                        "Hue/Saturation/Luminosity...",
                        "Ctrl+U",
                        Action::Adjust(AdjustKind::HueSaturation),
                        correctable,
                    ),
                    item("Posterization...", "", Action::Adjust(AdjustKind::Posterize), correctable),
                    item("Reverse Gradient", "Ctrl+I", Action::Adjust(AdjustKind::Reverse), correctable),
                    item("Level Correction...", "", Action::Adjust(AdjustKind::Levels), correctable),
                    item("Tone Curve...", "", Action::Adjust(AdjustKind::ToneCurve), correctable),
                    item("Color balance...", "", Action::Adjust(AdjustKind::ColourBalance), correctable),
                    item("Binarization...", "", Action::Adjust(AdjustKind::Binarize), correctable),
                    item("Gradient map...", "", Action::Adjust(AdjustKind::GradientMap), correctable),
                    sep(),
                    item("Color Match...", "", Action::Adjust(AdjustKind::ColorMatch), correctable),
                ],
            ),
            sub(
                "Transform",
                vec![
                    item("Scale/Rotate...", "Ctrl+T", Action::Transform(0), placeable),
                    item("Scale...", "", Action::Transform(8), placeable),
                    item("Rotate...", "", Action::Transform(9), placeable),
                    sep(),
                    item("Free Transform(D)...", "Ctrl+Shift+T", Action::Transform(3), placeable),
                    item("Distort...", "", Action::Transform(4), placeable),
                    item("Skew(P)...", "", Action::Transform(5), placeable),
                    item("Perspective...", "", Action::Transform(6), placeable),
                    sep(),
                    item("Flip Horizontal...", "", Action::Transform(1), placeable),
                    item("Flip Vertical...", "", Action::Transform(2), placeable),
                    sep(),
                    item("Mesh Transformation...", "", Action::Transform(7), placeable),
                    sep(),
                    item("Puppet warp...", "", Action::Transform(10), e.can_act(Act::Bend) && !e.transforming()),
                    sep(),
                    item("OK(F)...", "", Action::TransformOk, e.transforming()),
                    item("Cancel...", "", Action::TransformCancel, e.transforming()),
                ],
            ),
            sub("Align/Distribute(Q)", crate::ui::align::items(e)),
            off_sub("Smart Shape"),
            sep(),
            item("Change Image Resolution...", "", Action::ImageResolution, !e.transforming()),
            item("Change Canvas Size...", "", Action::CanvasSize, !e.transforming()),
            off_sub("Change canvas height(Q)"),
            item("Crop(Z)", "", Action::CropToSelection, selected && !e.transforming()),
            sub(
                "Rotate/Flip canvas",
                craftstudiopaint_engine::canvas::Turn::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, t)| item(t.label(), "", Action::TurnCanvas(i as u8), !e.transforming()))
                    .collect(),
            ),
            item("Canvas Properties...", "", Action::CanvasProperties, !e.transforming()),
            sep(),
            off_sub("Clear work history(M)"),
            sep(),
            item("Pick screen color(X)...", "", Action::PickScreenColour, true),
            off("Hide windows and pick screen color(Y)...", ""),
        ],
        // the Story menu (measured; with a work shown its page lines live while a page is chosen)
        2 => story_items(&files.story),
        // the Animation menu (measured on an animation work and on an illustration)
        3 => animation_menu(e),
        // (measured: the lines' key letters, the layer palette's menu showing them too)
        4 => vec![
            item("New Raster Layer", "Ctrl+Shift+N", Action::Layer(LayerAction::NewLayer), true),
            sub(
                "New Layer",
                vec![
                    item("Raster Layer", "", Action::Layer(LayerAction::NewLayer), true),
                    item("Vector Layer", "", Action::Layer(LayerAction::NewVector), true),
                    item("Gradient", "", Action::Layer(LayerAction::NewGradient), true),
                    item("Fill", "", Action::Layer(LayerAction::NewFill), true),
                    item("Tone", "", Action::Layer(LayerAction::NewTone), true),
                    item("Text", "", Action::Layer(LayerAction::NewText), true),
                    item("Frame Border folder...", "", Action::NewFrameFolder, true),
                    item("3D layer", "", Action::New3dLayer, true),
                    sub(
                        "3D primitive",
                        craftstudiopaint_engine::scene3d::Primitive::ALL
                            .iter()
                            .map(|&p| item(p.name(), "", Action::AddPrimitive(p), true))
                            .collect(),
                    ),
                    sep(),
                    // (the reference's own name for it is a brand's)
                    sub("Share", vec![item("Foil layer...", "", Action::FoilLayer, true)]),
                ],
            ),
            sub(
                "New Correction Layer(J)",
                vec![
                    item("Brightness/Contrast...", "", Action::NewCorrection(AdjustKind::BrightnessContrast), true),
                    item("Hue/Saturation/Luminosity...", "", Action::NewCorrection(AdjustKind::HueSaturation), true),
                    item("Posterization...", "", Action::NewCorrection(AdjustKind::Posterize), true),
                    item("Reverse Gradient", "", Action::NewCorrection(AdjustKind::Reverse), true),
                    item("Level Correction...", "", Action::NewCorrection(AdjustKind::Levels), true),
                    item("Tone Curve...", "", Action::NewCorrection(AdjustKind::ToneCurve), true),
                    item("Color balance...", "", Action::NewCorrection(AdjustKind::ColourBalance), true),
                    item("Binarization...", "", Action::NewCorrection(AdjustKind::Binarize), true),
                    item("Gradient map...", "", Action::NewCorrection(AdjustKind::GradientMap), true),
                ],
            ),
            item("New Layer Folder", "", Action::Layer(LayerAction::NewFolder), true),
            item("Create folder and insert layer", "Ctrl+G", Action::Layer(LayerAction::Group), true),
            item("Ungroup Layer Folder(S)", "Ctrl+Shift+G", Action::Layer(LayerAction::Ungroup), e.can_ungroup()),
            item("Duplicate Layer", "", Action::Layer(LayerAction::Duplicate), layer.is_some()),
            item("Delete Layer", "", Action::Layer(LayerAction::Delete), e.can_delete_layer()),
            sub(
                "Delete layers(B)",
                vec![
                    item("Empty layers", "", Action::Layer(LayerAction::DeleteEmpty), true),
                    item("Hidden layers", "", Action::Layer(LayerAction::DeleteHidden), true),
                ],
            ),
            sep(),
            // measured: greyed with no draft layer in the document
            item("Hide all visible draft layers", "", Action::Layer(LayerAction::HideDrafts), e.can_hide_drafts()),
            sep(),
            sub(
                "Layer Mask",
                vec![
                    item("Mask Outside Selection", "", Action::Layer(LayerAction::MaskOutside), selected && editable),
                    item("Mask Selection", "", Action::Layer(LayerAction::MaskSelection), selected && editable),
                    sep(),
                    item("Create Layer Mask", "", Action::Layer(LayerAction::Mask), !has_mask && editable),
                    item("Delete Mask", "", Action::Layer(LayerAction::Mask), has_mask),
                    item("Apply Mask to Layer", "", Action::Layer(LayerAction::ApplyMask), e.can_apply_mask()),
                    sep(),
                    checked(
                        "Enable Mask",
                        "",
                        Action::Layer(LayerAction::MaskOnOff),
                        has_mask,
                        flag(|l| l.mask.as_ref().is_some_and(|m| m.enabled)),
                    ),
                    checked(
                        "Show Mask Area",
                        "",
                        Action::Layer(LayerAction::ShowMaskArea),
                        has_mask,
                        e.show_mask_area(),
                    ),
                    checked(
                        "Link Mask to Layer",
                        "",
                        Action::Layer(LayerAction::MaskLink),
                        has_mask,
                        flag(|l| l.mask.as_ref().is_some_and(|m| m.linked)),
                    ),
                    checked("Edit Mask", "", Action::Layer(LayerAction::EditMask), has_mask && paintable, e.on_mask()),
                ],
            ),
            sub(
                "Ruler/Frame",
                vec![
                    item("Create Perspective Ruler...", "", Action::NewPerspectiveRuler, true),
                    sep(),
                    item(
                        "Divide frame border equally...",
                        "",
                        Action::DivideEqually,
                        doc.frame_folder_of(e.layer()).is_some(),
                    ),
                ],
            ),
            // measured: its lines (none of them ours yet)
            sub(
                "File object(X)",
                vec![
                    off("Convert layer to file object...", ""),
                    off("Paste as file object", ""),
                    off("Change file of file object...", ""),
                    off("Open file of file object...", ""),
                    off("Open folder of file object...", ""),
                    off("Update file object", ""),
                    off("Update all file objects", ""),
                ],
            ),
            sub(
                "Layer Settings(P)",
                vec![
                    checked(
                        "Set as Reference Layer",
                        "",
                        Action::Layer(LayerAction::Reference),
                        true,
                        flag(|l| l.reference),
                    ),
                    checked("Set as Draft Layer", "", Action::Layer(LayerAction::Draft), raster, flag(|l| l.draft)),
                    checked(
                        "Clip to Layer Below",
                        "Ctrl+Alt+G",
                        Action::Layer(LayerAction::Clip),
                        true,
                        flag(|l| l.clip),
                    ),
                    checked("Lock Layer", "", Action::Layer(LayerAction::Lock), true, flag(|l| l.locked)),
                    checked(
                        "Lock transparent pixels",
                        "",
                        Action::Layer(LayerAction::LockAlpha),
                        raster,
                        flag(|l| l.lock_alpha),
                    ),
                    sep(),
                    checked(
                        "Show Layer",
                        "",
                        Action::Layer(LayerAction::ShowLayer),
                        layer.is_some(),
                        flag(|l| l.visible),
                    ),
                    // (the paper has no name to change; GUESS: its line's words and place)
                    if e.paper_chosen() {
                        item("Change paper color...", "", Action::PaperColour, !e.document().paper.locked)
                    } else {
                        item("Change Layer Name...", "", Action::LayerName, layer.is_some())
                    },
                    sep(),
                    // measured: greyed while the layer has no palette colour
                    checked(
                        "Display palette color in parent folder",
                        "",
                        Action::Layer(LayerAction::PaletteInFolder),
                        flag(|l| l.palette.is_some()),
                        flag(|l| l.palette_in_folder),
                    ),
                    checked(
                        "Display palette color on canvas",
                        "",
                        Action::Layer(LayerAction::PaletteOnCanvas),
                        flag(|l| l.palette.is_some()),
                        flag(|l| l.palette_on_canvas),
                    ),
                    sep(),
                    off("Advanced Settings...", ""),
                ],
            ),
            sub(
                "Selection from Layer",
                vec![
                    item("Create Selection", "", Action::Layer(LayerAction::SelectionNew), !folder),
                    item("Add Selection", "", Action::Layer(LayerAction::SelectionAdd), selected && !folder),
                    item("Delete Selection", "", Action::Layer(LayerAction::SelectionRemove), selected && !folder),
                    item(
                        "Select Overlapping Area",
                        "",
                        Action::Layer(LayerAction::SelectionIntersect),
                        selected && !folder,
                    ),
                ],
            ),
            item("Rasterize", "", Action::Layer(LayerAction::Rasterize), e.can_rasterize()),
            item("Convert Layer(H)...", "", Action::ConvertLayer, layer.is_some() && !folder),
            item("Convert to lines and tones...", "", Action::LinesTones, layer.is_some() && !folder),
            sep(),
            item("Transfer To Lower Layer(C)", "", Action::Layer(LayerAction::TransferDown), e.can_transfer_down()),
            item("Merge with layer below", "Ctrl+E", Action::Layer(LayerAction::MergeDown), e.can_merge_down()),
            item(
                "Merge selected layers",
                "Shift+Alt+E",
                Action::Layer(LayerAction::MergeSelected),
                e.can_merge_selected(),
            ),
            item(
                "Merge visible layers",
                "Ctrl+Shift+E",
                Action::Layer(LayerAction::MergeVisible),
                e.can_merge_visible(),
            ),
            item("Merge visible to new layer(X)", "", Action::Layer(LayerAction::MergeVisibleNew), true),
            item("Flatten image", "", Action::Layer(LayerAction::Flatten), true),
            sep(),
            sub(
                "Layer Order",
                vec![
                    item("Top", "", Action::Layer(LayerAction::OrderTop), e.can_order(true)),
                    item("Up", "", Action::Layer(LayerAction::MoveUp), e.can_order(true)),
                    item("Down", "", Action::Layer(LayerAction::MoveDown), e.can_order(false)),
                    item("Bottom", "", Action::Layer(LayerAction::OrderBottom), e.can_order(false)),
                ],
            ),
            sub(
                "Change Selected Layer(I)",
                vec![
                    item("Layer Above", "Alt+]", Action::Layer(LayerAction::ChooseAbove), true),
                    item("Layer Below", "Alt+[", Action::Layer(LayerAction::ChooseBelow), true),
                ],
            ),
        ],
        5 => {
            let selected = e.selection().is_some();
            vec![
                item("Select All", "Ctrl+A", Action::SelectAll, true),
                item("Deselect", "Ctrl+D", Action::Deselect, selected),
                item("Reselect", "Ctrl+Shift+D", Action::Reselect, e.can_reselect()),
                item("Invert selected area", "Ctrl+Shift+I", Action::InvertSelection, true),
                sep(),
                item("Expand selected area...", "", Action::ExpandSelection, selected),
                item("Shrink selected area(U)...", "", Action::ShrinkSelection, selected),
                item("Blur border...", "", Action::BlurBorder, selected),
                sep(),
                item("Select Color Gamut...", "", Action::ColourGamut, true),
                sep(),
                item("Select Overlapping Vectors", "", Action::SelectVectors(false), e.can_select_vectors()),
                item("Select Vectors Within Area", "", Action::SelectVectors(true), e.can_select_vectors()),
                sep(),
                checked("Quick Mask", "", Action::QuickMask, true, e.quick_mask_on()),
                item("Convert to Selection Layer", "", Action::ToSelectionLayer, selected),
                item(
                    "Convert Selection Layer to Selection(F)",
                    "",
                    Action::SelectionFromLayer,
                    e.can_selection_layer_to_selection(),
                ),
            ]
        }
        6 => vec![
            sub(
                "Rotate/Flip(V)",
                vec![
                    item("Rotate Left", "-", Action::Cmd(Command::RotateLeft), true),
                    item("Rotate Right", "^", Action::Cmd(Command::RotateRight), true),
                    item("Reset rotation", "", Action::Cmd(Command::ResetRotation), true),
                    item("Rotate 90", "", Action::RotateTo(90), true),
                    item("Rotate 180", "", Action::RotateTo(180), true),
                    item("Rotate 270", "", Action::RotateTo(270), true),
                    sep(),
                    checked("Flip Horizontal", "", Action::Cmd(Command::FlipHorizontal), true, e.flipped()),
                    item("Flip Vertical", "", Action::FlipVertical, true),
                ],
            ),
            // the keys as the menu shows them on this keyboard (measured)
            item("Zoom In", "Ctrl+Num+", Action::Cmd(Command::ZoomIn), true),
            item("Zoom Out", "Ctrl+Num-", Action::Cmd(Command::ZoomOut), true),
            item("100%", "Ctrl+Alt+0", Action::Cmd(Command::ActualSize), true),
            item("200%", "", Action::Zoom200, true),
            item("Fit To Screen(W)", "Ctrl+0", Action::Cmd(Command::Fit), true),
            item("Reset Display", "Ctrl+`", Action::Cmd(Command::ResetDisplay), true),
            item("Fit to Navigator", "", Action::FitNavigator, true),
            item("Print size", "", Action::PrintSize, true),
            sep(),
            checked("Scroll Bar", "", Action::ScrollBar, true, files.scroll_bar),
            // measured: greyed and unticked without a selection; with one, ticked while the
            // border shows (ours, not measured)
            checked(
                "Selection Border",
                "",
                Action::SelectionBorder,
                e.selection().is_some(),
                e.selection().is_some() && files.selection_border,
            ),
            checked("Selection Launcher", "", Action::SelectionLauncher, true, files.selection_launcher),
            item("Selection Launcher Settings...", "", Action::LauncherSettings, true),
            off_on("Transform launcher", ""),
            checked("Text launcher(K)", "", Action::TextLauncher, true, files.text_launcher),
            checked("Object Launcher(3)", "", Action::ObjectLauncher, true, files.object_launcher),
            sep(),
            checked("Grid", "", Action::Grid, true, e.grid().shown),
            checked("Ruler Bar", "Ctrl+R", Action::RulerBar, true, files.ruler_bar),
            item("Grid/Ruler Bar Settings...", "", Action::GridSettings, true),
            // live over a work's page (ours: greyed elsewhere, GUESS)
            checked(
                "Crop marks/Inner border",
                "",
                Action::Story(crate::ui::story::StoryAction::CropMarks),
                files.story.page_open,
                files.story.page_open && files.story.marks,
            ),
            off("Crop marks/Inner border settings...", ""),
            off("Safety margin(4)", ""),
            off("On-screen area (webtoon)(5)", ""),
            off("On-screen area settings (webtoon)(6)...", ""),
            // live over a page of a work that numbers its pages there (GUESS; its other parts not built)
            checked(
                "Story Information(X)",
                "",
                Action::Story(crate::ui::story::StoryAction::Information),
                files.story.information.is_some(),
                files.story.information == Some(true),
            ),
            off_on("Paper(Y)", ""),
            off("Show Tone Area(J)", ""),
            off("Show vector paths(4)", ""),
            sep(),
            off("Show playback fps", ""),
            sep(),
            sub(
                "Snap",
                vec![
                    checked("Show guides when snapping", "", Action::SnapGuides, true, e.snap_switches().guides),
                    sep(),
                    checked("Snap to rulers", "Ctrl+1", Action::SnapRulers, true, e.snap_rulers()),
                    checked("Snap to special rulers", "Ctrl+2", Action::SnapSpecial, true, e.snap_special()),
                    checked("Snap to grid", "Ctrl+3", Action::SnapGrid, true, e.snap_grid()),
                    off("Toggle special ruler snapping", "Ctrl+4"),
                    sep(),
                    checked("Snap to canvas edge/inner border", "", Action::SnapCanvas, true, e.snap_switches().canvas),
                ],
            ),
            sep(),
            off_sub("Color profile(Q)"),
        ],
        7 => vec![
            off_sub("Quick Filters"),
            off_sub("Quick Effects"),
            sep(),
            sub(
                "Blur",
                vec![
                    item("Blur", "", Action::Adjust(AdjustKind::Blur), adjustable),
                    item("Blur (strong)", "", Action::Adjust(AdjustKind::BlurStrong), adjustable),
                    item("Gaussian blur...", "", Action::Adjust(AdjustKind::Gaussian), adjustable),
                    item("Motion blur...", "", Action::Adjust(AdjustKind::Motion), adjustable),
                    item("Radial blur...", "", Action::Adjust(AdjustKind::Radial), adjustable),
                ],
            ),
            sub(
                "Correction(L)",
                vec![item("Adjust line width...", "", Action::Adjust(AdjustKind::LineWidth), adjustable)],
            ),
            // measured: the Distort group's names in this order
            sub(
                "Distort",
                vec![
                    item("Convert to Panorama...", "", Action::Adjust(AdjustKind::Panorama), adjustable),
                    item("Curved surface...", "", Action::Adjust(AdjustKind::Curved), adjustable),
                    item("Fish-eye lens(D)...", "", Action::Adjust(AdjustKind::FishEye), adjustable),
                    item("Geometric distortion...", "", Action::Adjust(AdjustKind::Geometric), adjustable),
                    item("Pinch...", "", Action::Adjust(AdjustKind::Pinch), adjustable),
                    item("Polar coordinates...", "", Action::Adjust(AdjustKind::Polar), adjustable),
                    item("Ripple(Z)...", "", Action::Adjust(AdjustKind::Ripple), adjustable),
                    item("Twirl(S)...", "", Action::Adjust(AdjustKind::Twirl), adjustable),
                    item("Wave(F)...", "", Action::Adjust(AdjustKind::Wave), adjustable),
                    item("ZigZag(W)...", "", Action::Adjust(AdjustKind::ZigZag), adjustable),
                ],
            ),
            // measured: Mosaic... in the Effect group (its other filters not built, left out)
            sub("Effect", vec![item("Mosaic...", "", Action::Adjust(AdjustKind::Mosaic), adjustable)]),
            // measured: the Render group's one filter
            sub("Render", vec![item("Perlin noise...", "", Action::Adjust(AdjustKind::PerlinNoise), adjustable)]),
            sub(
                "Sharpen",
                vec![
                    item("Sharpen", "", Action::Adjust(AdjustKind::Sharpen), adjustable),
                    item("Sharpen more", "", Action::Adjust(AdjustKind::SharpenMore), adjustable),
                    item("Unsharp mask...", "", Action::Adjust(AdjustKind::UnsharpMask), adjustable),
                ],
            ),
        ],
        8 => {
            use crate::ui::layout::Palette;
            // measured: a palette that shows ticked, its line hiding it; any other's showing it
            let show =
                |label: &str, p: Palette| checked(label, "", Action::TogglePalette(p), true, files.shown.contains(&p));
            vec![
                off_sub("Canvas"),
                sep(),
                sub("Workspace", {
                    use crate::ui::workspaces::{STOCK, Which};
                    let w = &files.workspaces;
                    let one =
                        |name: &str, k: Which| checked(name, "", Action::WorkspaceLoad(k), true, w.current == Some(k));
                    let reload = w.current_name().map(|n| format!("Reload \"{n}\""));
                    // measured: these lines in this order (the two of materials not built), the
                    // registered ones, then the shipped; the file lines are ours
                    let mut v = vec![
                        item("Reset to Default", "", Action::ResetLayout, true),
                        sep(),
                        item("Register Workspace...", "", Action::WorkspaceRegister, true),
                        off("Register workspace as material...", ""),
                        off("Search for workspace material(s)", ""),
                        item("Manage Workspace...", "", Action::WorkspaceManage, !w.own.is_empty()),
                        item("Workspace import settings...", "", Action::WorkspaceImportSettings, true),
                        item(
                            reload.as_deref().unwrap_or("Reload workspace"),
                            "",
                            Action::WorkspaceReload,
                            reload.is_some(),
                        ),
                        sep(),
                        item("Import workspace file...", "", Action::WorkspaceImport, true),
                        item("Export workspace file...", "", Action::WorkspaceExport, true),
                        sep(),
                    ];
                    v.extend(w.own.iter().enumerate().map(|(i, n)| one(n, Which::Own(i as u8))));
                    if !w.own.is_empty() {
                        v.push(sep());
                    }
                    v.extend(STOCK.iter().enumerate().map(|(i, n)| one(n, Which::Stock(i as u8))));
                    v.extend([
                        off("By category", ""),
                        sep(),
                        checked(
                            "Desktop layout",
                            "",
                            Action::Layout(LayoutKind::Desktop),
                            true,
                            kind == LayoutKind::Desktop,
                        ),
                        checked(
                            "Tablet layout",
                            "",
                            Action::Layout(LayoutKind::Tablet),
                            true,
                            kind == LayoutKind::Tablet,
                        ),
                    ]);
                    // the tablet app's switch is in its logo menu and floats at the canvas's corner
                    if desktop {
                        v.extend([sep(), item("Switch to Simple Mode", "", Action::SimpleMode(true), true)]);
                    }
                    v
                }),
                sep(),
                checked("Command Bar", "", Action::CommandBar, true, files.command_bar),
                show("Quick Access", Palette::QuickAccess),
                sep(),
                show("Tool", Palette::Tool),
                show("Tool Group(S)", Palette::ToolGroup),
                show("Tool Settings(P)", Palette::ToolSettings),
                show("Tool Sliders(3)", Palette::ToolSlider),
                show("Brush Size", Palette::BrushSize),
                checked("Advanced Tool Settings", "", Action::Advanced, true, files.advanced),
                sep(),
                show("Color Wheel", Palette::ColourWheel),
                show("Color Slider", Palette::ColourSlider),
                show("Color Set", Palette::ColourSet),
                show("Intermediate Color(Z)", Palette::IntermediateColour),
                show("Approximate Color(F)", Palette::ApproximateColour),
                show("Color History(Q)", Palette::ColourHistory),
                off("Color Mixing", ""),
                sep(),
                show("Layer", Palette::Layer),
                show("Search Layer(F)", Palette::LayerSearch),
                show("Layer Properties", Palette::LayerProperty),
                show("Layer Comps(2)", Palette::LayerComps),
                sep(),
                off("Animation cels", ""),
                checked("Timeline(X)", "", Action::Anim(AnimAction::TimelinePalette), true, files.timeline),
                off("All sides view(M)", ""),
                sep(),
                show("Navigator", Palette::Navigator),
                show("Sub View", Palette::SubView),
                sep(),
                show("History", Palette::History),
                show("Auto Action", Palette::AutoAction),
                show("Information(Y)", Palette::Information),
                off("Item bank", ""),
                show("Align/Distribute(1)", Palette::AlignDistribute),
                sep(),
                // measured: one line a material palette
                sub(
                    "Material",
                    (0..crate::ui::layout::MATERIAL_PALETTES.len() as u8)
                        .map(|k| show(Palette::Material(k).name(), Palette::Material(k)))
                        .collect(),
                ),
                sep(),
                item("Hide All Palettes", "Tab", Action::HidePalettes, true),
                item("Hide Title Bar(J)", "Shift+Tab", Action::HideTitleBar, true),
                checked("Always Show Tab in Canvas(K)", "", Action::AlwaysTabs, true, files.always_tabs),
                // measured: three ticks, then a line a booth to show it as a pop-up (read: as a tab again
                // once it is one)
                sub("Palette dock", {
                    let mut v = vec![
                        checked("Fix the width of palette dock", "", Action::PaletteDock(0), true, files.dock[0]),
                        checked("Lock palette height", "", Action::PaletteDock(1), true, files.dock[1]),
                        checked("Lock palette position(D)", "", Action::PaletteDock(2), true, files.dock[2]),
                        sep(),
                    ];
                    v.extend(files.booths.iter().map(|(p, names, pops)| {
                        let way = if *pops { "tab" } else { "pop-up" };
                        item(&format!("Display {names} as {way}"), "", Action::PopUp(*p, !*pops), true)
                    }));
                    v
                }),
            ]
        }
        9 => vec![
            off("Training and Tutorials(H)", "F1"),
            off("Getting Started...", ""),
            off("New Features/Release Notes...", ""),
            off("Instruction Manual", ""),
            off("Support", ""),
            sep(),
            off("File Associations...", ""),
            sep(),
            item("About...", "", Action::About, true),
            off("Version information...", ""),
            sep(),
            item("Share Log...", "", Action::ShareLog, true),
        ],
        _ => nothing_yet(),
    }
}

/// The menu action a key gives (Ctrl stands for Command on a Mac), checked before the tools'
/// keys and the view's.
pub fn shortcut(key: &str, ctrl: bool, shift: bool, alt: bool) -> Option<Action> {
    let k = key.to_ascii_uppercase();
    Some(match (ctrl, shift, alt, k.as_str()) {
        (true, false, false, "N") => Action::New,
        (false, false, false, "TAB") => Action::HidePalettes,
        (false, true, false, "TAB") => Action::HideTitleBar,
        (true, false, false, "O") => Action::Open,
        (true, false, false, "W") => Action::Close,
        (true, false, false, "S") => Action::Save,
        (false, true, true, "S") | (true, true, false, "S") | (true, false, true, "S") => Action::SaveAs,
        (true, false, false, "K") => Action::Preferences,
        (true, true, true, "Y") => Action::ModifierKeys(false),
        (true, true, true, "K") => SHORTCUTS,
        (true, false, false, "Q") => Action::Quit,
        (true, true, false, "N") => Action::Layer(LayerAction::NewLayer),
        (true, false, true, "G") => Action::Layer(LayerAction::Clip),
        (true, false, false, "G") => Action::Layer(LayerAction::Group),
        (true, true, false, "G") => Action::Layer(LayerAction::Ungroup),
        (false, false, true, "BRACKETRIGHT") => Action::Layer(LayerAction::ChooseAbove),
        (false, false, true, "BRACKETLEFT") => Action::Layer(LayerAction::ChooseBelow),
        (true, false, false, "B") => Action::Layer(LayerAction::LayerColour),
        (true, false, false, "E") => Action::Layer(LayerAction::MergeDown),
        (false, true, true, "E") => Action::Layer(LayerAction::MergeSelected),
        (true, true, false, "E") => Action::Layer(LayerAction::MergeVisible),
        (false, false, false, "DELETE" | "BACKSPACE") | (true, false, false, "DELETE" | "BACKSPACE") => Action::Clear,
        (false, false, true, "DELETE" | "BACKSPACE") => Action::Fill,
        (false, true, false, "DELETE" | "BACKSPACE") => Action::ClearOutside,
        (true, false, false, "X") | (false, false, false, "F2") => Action::Cut,
        (true, false, false, "C") | (false, false, false, "F3") => Action::Copy,
        (true, false, false, "V") | (false, false, false, "F4") => Action::Paste,
        (true, true, false, "V") => Action::PasteShown,
        (false, false, false, "X") => Action::SwapColours,
        (false, false, false, "C") => Action::ClearColour,
        (true, false, false, "A") => Action::SelectAll,
        (true, false, false, "D") => Action::Deselect,
        (true, true, false, "D") => Action::Reselect,
        (true, true, false, "I") | (false, true, false, "F7") => Action::InvertSelection,
        (true, false, false, "U") => Action::Adjust(AdjustKind::HueSaturation),
        (true, false, false, "T") => Action::Transform(0),
        (true, false, false, "1") => Action::SnapRulers,
        (true, false, false, "2") => Action::SnapSpecial,
        (true, false, false, "3") => Action::SnapGrid,
        (true, false, false, "R") => Action::RulerBar,
        (true, true, false, "T") => Action::Transform(3),
        (true, false, false, "I") => Action::Adjust(AdjustKind::Reverse),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use craftstudiopaint_engine::document::Document;

    #[test]
    fn menus_hold_what_can_be_done_with_its_state() {
        let e = Editor::new(Document::new(100, 100, 72));
        let file = items(0, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert_eq!(file.first().map(|i| i.label.as_str()), Some("New..."));
        assert!(file.iter().any(|i| i.action == Some(Action::Quit)));
        assert!(
            !items(0, &e, LayoutKind::Tablet, false, &FileInfo::default())
                .iter()
                .any(|i| i.action == Some(Action::Quit))
        );
        // nothing to undo yet
        let edit = items(1, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert!(!edit[0].enabled && !edit[1].enabled);
        // the one layer over the paper can be deleted (measured: the paper counts)
        let layer = items(4, &e, LayoutKind::Desktop, true, &FileInfo::default());
        assert!(layer.iter().any(|i| i.label == "Delete Layer" && i.enabled));
        // a menu the app has nothing for yet says so, greyed
        assert!(items(2, &e, LayoutKind::Desktop, true, &FileInfo::default()).iter().all(|i| !i.enabled));
        // the corrections and filters as measured, usable on the raster layer
        let tonal = edit.iter().find(|i| i.label == "Tonal Correction(D)").expect("tonal");
        let labels: Vec<&str> = tonal.sub.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(
            labels[..4],
            ["Brightness/Contrast...", "Hue/Saturation/Luminosity...", "Posterization...", "Reverse Gradient"]
        );
        assert!(tonal.enabled);
        let filter = items(7, &e, LayoutKind::Desktop, true, &FileInfo::default());
        // measured: the quick filters and effects, then the groups (those not built greyed)
        let labels: Vec<&str> = filter.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
        assert_eq!(
            labels,
            ["Quick Filters", "Quick Effects", "Blur", "Correction(L)", "Distort", "Effect", "Render", "Sharpen"]
        );
        assert!(filter.iter().filter(|i| i.label == "Blur" || i.label == "Sharpen").all(|i| i.enabled));
        let effect = filter.iter().find(|i| i.label == "Effect").expect("effect");
        assert!(effect.enabled && effect.sub.iter().all(|i| i.enabled));
        assert_eq!(effect.sub.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["Mosaic..."]);
        let distort = filter.iter().find(|i| i.label == "Distort").expect("distort");
        assert!(distort.enabled && distort.sub.iter().all(|i| i.enabled));
        assert_eq!(
            distort.sub.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(),
            [
                "Convert to Panorama...",
                "Curved surface...",
                "Fish-eye lens(D)...",
                "Geometric distortion...",
                "Pinch...",
                "Polar coordinates...",
                "Ripple(Z)...",
                "Twirl(S)...",
                "Wave(F)...",
                "ZigZag(W)..."
            ]
        );
        let render = filter.iter().find(|i| i.label == "Render").expect("render");
        assert!(render.enabled && render.sub.iter().all(|i| i.enabled));
        assert_eq!(render.sub.iter().map(|i| i.label.as_str()).collect::<Vec<_>>(), ["Perlin noise..."]);
        // the Select menu: nothing selected yet, so nothing to let go or grow
        let select = items(5, &e, LayoutKind::Desktop, true, &FileInfo::default());
        let labels: Vec<&str> = select.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
        assert_eq!(labels[..4], ["Select All", "Deselect", "Reselect", "Invert selected area"]);
        assert!(select[0].enabled && !select[1].enabled && !select[2].enabled);
        assert_eq!(TITLES.len(), 10);
    }

    #[test]
    fn the_layer_and_story_menus_show_their_measured_key_letters_and_ctrl_comes_first_in_keys() {
        // measured (`menu_layer` at 11-29, 11-30 and 12-01, the layer palette's menu at 12-01): the
        // Layer menu's lines with their letters, New Raster Layer on Ctrl+Shift+N; the Story menu's
        // Page Manager Layout(Q) and Binding process(U)
        let e = Editor::new(Document::new(100, 100, 72));
        let layer = items(4, &e, LayoutKind::Desktop, true, &FileInfo::default());
        let labels: Vec<&str> = layer.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "New Raster Layer",
                "New Layer",
                "New Correction Layer(J)",
                "New Layer Folder",
                "Create folder and insert layer",
                "Ungroup Layer Folder(S)",
                "Duplicate Layer",
                "Delete Layer",
                "Delete layers(B)",
                "Hide all visible draft layers",
                "Layer Mask",
                "Ruler/Frame",
                "File object(X)",
                "Layer Settings(P)",
                "Selection from Layer",
                "Rasterize",
                "Convert Layer(H)...",
                "Convert to lines and tones...",
                "Transfer To Lower Layer(C)",
                "Merge with layer below",
                "Merge selected layers",
                "Merge visible layers",
                "Merge visible to new layer(X)",
                "Flatten image",
                "Layer Order",
                "Change Selected Layer(I)",
            ]
        );
        assert_eq!(layer.first().map(|i| i.keys), Some("Ctrl+Shift+N"));
        let story = items(2, &e, LayoutKind::Desktop, true, &FileInfo::default());
        for line in ["Page Manager Layout(Q)", "Binding process(U)", "Edit text(Z)", "Page Reordering(Y)"] {
            assert!(story.iter().any(|i| i.label == line), "{line}");
        }
        // every key written Ctrl first, then Shift, then Alt (measured: Ctrl+Shift+Alt+K)
        fn keys(v: &[Item], out: &mut Vec<&'static str>) {
            for i in v {
                out.push(i.keys);
                keys(&i.sub, out);
            }
        }
        let mut all = Vec::new();
        for m in 0..TITLES.len() {
            keys(&items(m, &e, LayoutKind::Desktop, true, &FileInfo::default()), &mut all);
        }
        for k in all {
            let at = |part: &str| k.split('+').position(|p| p == part);
            let order = [at("Ctrl"), at("Shift"), at("Alt")];
            let given: Vec<usize> = order.iter().flatten().copied().collect();
            assert!(given.windows(2).all(|w| w[0] < w[1]), "{k}");
        }
        // the tablet's lines without the letters
        let tablet = items(4, &e, LayoutKind::Tablet, false, &FileInfo::default());
        for line in ["New Correction Layer", "Layer Settings", "Convert Layer...", "Change Selected Layer"] {
            assert!(tablet.iter().any(|i| i.label == line), "{line}");
        }
    }

    #[test]
    fn menu_keys_give_their_actions() {
        assert_eq!(shortcut("n", true, false, false), Some(Action::New));
        assert_eq!(shortcut("S", false, true, true), Some(Action::SaveAs));
        assert_eq!(shortcut("Delete", false, false, false), Some(Action::Clear));
        assert_eq!(shortcut("Delete", false, false, true), Some(Action::Fill));
        assert_eq!(shortcut("N", true, true, false), Some(Action::Layer(LayerAction::NewLayer)));
        assert_eq!(shortcut("Z", true, false, false), None);
        assert_eq!(shortcut("a", true, false, false), Some(Action::SelectAll));
        assert_eq!(shortcut("D", true, false, false), Some(Action::Deselect));
        assert_eq!(shortcut("D", true, true, false), Some(Action::Reselect));
        assert_eq!(shortcut("I", true, true, false), Some(Action::InvertSelection));
        assert_eq!(shortcut("U", true, false, false), Some(Action::Adjust(AdjustKind::HueSaturation)));
        assert_eq!(shortcut("I", true, false, false), Some(Action::Adjust(AdjustKind::Reverse)));
    }
}
