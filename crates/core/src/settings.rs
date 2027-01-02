//! What the app keeps between launches (as measured, in a folder of its own):
//! the preferences (interface colour, touch or mouse sizes, Interface Scaling, the tablet layout,
//! finger drawing, the rotate step, the scale list and the undo levels), the palettes' layout, the main and sub colours, the New dialog's last values,
//! the tool in hand and every sub tool's settings as last used. Kept as JSON in a settings folder
//! the app names, written whole (beside the file, then over it) whenever they change, read
//! leniently: anything missing or unreadable keeps its default.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::optools::OpSettings;
use craftstudiopaint_engine::subtool::ToolKind;
use craftstudiopaint_engine::tools::{SubTool, Tool, ToolSet};
use serde_json::{Map, Value, json};

use crate::State;
use crate::editor::Editor;
use crate::panels::{self, Control};
use crate::sut::{SubToolFile, ToolGroupFile};
use crate::ui::{InterfaceSize, NewCanvas, Palette, Scaling, ThemeKind, Ui, Workspace};

/// The settings file's name in its folder.
pub const FILE: &str = "settings.json";

/// The version written.
const VERSION: u64 = 1;

/// The numbering of the kept rows' items: 2 since the texture's 120 and 50120 are its scale ratios
/// (before, our texture modes; the scale ratios were 8072 and 8132).
const ITEM_NUMBERS: u64 = 2;

/// Item `id` as an entry kept with the first numbering names it now.
fn renumbered(id: u32) -> u32 {
    use craftstudiopaint_engine::subtool::item;
    match id {
        120 => crate::detail::item::TEXTURE_MODE,
        50120 => crate::detail::item::DUAL_TEXTURE_MODE,
        8072 => item::TEXTURE_SCALE,
        8132 => item::DUAL_TEXTURE_SCALE,
        other => other,
    }
}

/// A settings file that couldn't be read, kept beside under this name.
pub const DAMAGED_FILE: &str = "settings.damaged.json";

pub(crate) use crate::saving::write_whole;

/// The settings kept in folder `dir` (none: no file, or one that can't be read).
pub fn load(dir: &Path) -> Option<Value> {
    written();
    let path = dir.join(FILE);
    let bytes = std::fs::read(&path).ok()?;
    let read = serde_json::from_slice::<Value>(&bytes).ok().filter(Value::is_object);
    if read.is_none() {
        // kept beside: the next save would write over what could still be mended by hand
        log::warn!("the settings in {} can't be read: kept as {DAMAGED_FILE}, starting on the defaults", dir.display());
        let _ = crate::saving::rename_soon(&path, &dir.join(DAMAGED_FILE));
    }
    read
}

/// The settings on their way to the storage, by folder: the newest of each alone.
#[derive(Default)]
struct Writing {
    waiting: Vec<(std::path::PathBuf, Arc<Value>)>,
    on: bool,
}

static WRITING: (parking_lot::Mutex<Writing>, parking_lot::Condvar) =
    (parking_lot::const_mutex(Writing { waiting: Vec::new(), on: false }), parking_lot::Condvar::new());

/// [`save`] on a thread of its own: the storage takes its time to say a file is there (tens of
/// milliseconds on a tablet), and the canvas and the interface would wait for it.
pub(crate) fn save_soon(dir: &Path, v: Arc<Value>) {
    let mut w = WRITING.0.lock();
    w.waiting.retain(|(d, _)| d != dir);
    w.waiting.push((dir.to_owned(), v));
    if w.on {
        return;
    }
    w.on = true;
    drop(w);
    if let Err(e) = std::thread::Builder::new().name("settings".into()).spawn(write_waiting) {
        log::warn!("no thread to keep the settings: {e}");
        write_waiting();
    }
}

fn write_waiting() {
    loop {
        let mut w = WRITING.0.lock();
        let Some((dir, v)) = w.waiting.pop() else {
            w.on = false;
            WRITING.1.notify_all();
            return;
        };
        drop(w);
        if let Err(e) = save(&dir, &v) {
            log::warn!("keeping the settings in {}: {e}", dir.display());
        }
    }
}

/// Waits until the settings on their way are written (the app going to the background or closing, and
/// before they are read again).
pub(crate) fn written() {
    let mut w = WRITING.0.lock();
    while w.on {
        if WRITING.1.wait_for(&mut w, std::time::Duration::from_secs(10)).timed_out() {
            return;
        }
    }
}

/// The folder (inside the settings folder) the sub tool files brought in are kept in.
const SUB_TOOL_FOLDER: &str = "sub tools";

/// Keeps sub tool file `bytes` under `key` in folder `dir`'s sub tool folder (once).
pub(crate) fn keep_sub_tool_file(dir: &Path, key: &str, bytes: &[u8]) -> std::io::Result<()> {
    let folder = dir.join(SUB_TOOL_FOLDER);
    std::fs::create_dir_all(&folder)?;
    let path = folder.join(format!("{key}.{}", crate::sut::EXTENSION));
    if path.exists() {
        return Ok(());
    }
    write_whole(&path, bytes)
}

/// The sub tool files kept in folder `dir`, by their keys, several read at once: every one of them (a sub
/// tool whose file isn't read is taken for gone, and the next keeping of the settings leaves it out for good).
pub(crate) fn load_sub_tool_files(dir: &Path) -> HashMap<String, Arc<Vec<u8>>> {
    let Ok(entries) = std::fs::read_dir(dir.join(SUB_TOOL_FOLDER)) else { return HashMap::new() };
    let mut paths: Vec<(String, std::path::PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let (Some(stem), Some(ext)) = (path.file_stem().and_then(|s| s.to_str()), path.extension()) else { continue };
        if ext.eq_ignore_ascii_case(crate::sut::EXTENSION) {
            paths.push((stem.to_owned(), path));
        }
    }
    let read = crate::par::map(&paths, |(_, path)| std::fs::read(path).ok());
    paths.into_iter().zip(read).filter_map(|((key, _), bytes)| Some((key, Arc::new(bytes?)))).collect()
}

/// The sub tools the kept settings name out of the files brought in, read ahead without the session: with
/// some hundreds of files that takes seconds on a tablet.
#[derive(Default)]
pub(crate) struct Ahead {
    /// By the file's key.
    subs: HashMap<String, Option<SubToolFile>>,
    /// The same, and what the brushes of a file that doesn't say are.
    groups: HashMap<(String, i32), Option<ToolGroupFile>>,
}

impl Ahead {
    /// Reads all that `v` (the settings kept) names, in its order: the pictures in them are numbered as they
    /// come, and the settings kept name some by their number.
    pub(crate) fn read(v: &Value, files: &HashMap<String, Arc<Vec<u8>>>) -> Ahead {
        fn list<'a>(v: Option<&'a Value>, k: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
            v.and_then(|v| v.get(k)).and_then(Value::as_array).into_iter().flatten()
        }
        let tools = v.get("tools");
        let mut out = Ahead::default();
        for entry in list(tools, "groups").chain(list(tools, "added")) {
            let kind = tool_kind(entry);
            if let Some(key) = entry.get("file").and_then(Value::as_str) {
                out.group(key, kind, files);
            }
            for s in list(Some(entry), "subs") {
                if let Some(kept) = s.get("file").and_then(Value::as_str) {
                    out.sub(kept, kind_of(s).unwrap_or(kind), files);
                }
            }
        }
        out
    }

    /// The sub tool kept under `kept`: read once, whoever asks.
    fn sub(&mut self, kept: &str, kind: ToolKind, files: &HashMap<String, Arc<Vec<u8>>>) -> Option<SubToolFile> {
        let (key, item) = crate::sut::split_key(kept);
        match item {
            Some(item) => self.group(key, kind, files)?.sub_tools.iter().find(|s| s.item == item).cloned(),
            None => {
                self.subs.entry(key.to_owned()).or_insert_with(|| files.get(key).and_then(|b| read_sub("", b))).clone()
            }
        }
    }

    /// The group of file `key`, the same way.
    fn group(&mut self, key: &str, kind: ToolKind, files: &HashMap<String, Arc<Vec<u8>>>) -> Option<&ToolGroupFile> {
        self.groups
            .entry((key.to_owned(), kind.code()))
            .or_insert_with(|| files.get(key).and_then(|b| read_group("", b, kind)))
            .as_ref()
    }
}

/// What the sub tools of the tool a kept group is in are.
fn tool_kind(entry: &Value) -> ToolKind {
    let tool = entry.get("tool").and_then(Value::as_str).map(renamed);
    default_set().tools.iter().find(|t| Some(t.name.as_str()) == tool).map_or(ToolKind::Brush, kind_in)
}

/// The kind of drawing tool a kept sub tool says it is.
fn kind_of(sub: &Value) -> Option<ToolKind> {
    let code = ["kind", "custom"].iter().find_map(|k| sub.get(k).and_then(Value::as_i64))?;
    [ToolKind::Pen, ToolKind::Brush, ToolKind::Eraser].into_iter().find(|k| i64::from(k.code()) == code)
}

/// What the first sub tool of tool `t` is: what brushes brought in to it are.
fn kind_in(t: &craftstudiopaint_engine::tools::Tool) -> ToolKind {
    t.groups.first().and_then(|g| g.sub_tools.first()).map_or(ToolKind::Brush, |s| s.settings.kind)
}

fn read_sub(name: &str, bytes: &[u8]) -> Option<SubToolFile> {
    crate::subimport::guarded(|| crate::sut::read(name, bytes)).ok()
}

fn read_group(name: &str, bytes: &[u8], kind: ToolKind) -> Option<ToolGroupFile> {
    crate::subimport::guarded(|| {
        if crate::sut::is_brush_file(bytes) {
            crate::sut::read_brushes(name, bytes, kind)
        } else {
            crate::sut::read_group(name, bytes)
        }
    })
    .ok()
}

/// The folder (inside the settings folder) the Sub View's pictures are kept in.
const SUB_VIEW_FOLDER: &str = "sub view";

/// Keeps the Sub View's pictures' files in folder `dir` (each once, by its key).
pub(crate) fn keep_sub_view_files(dir: &Path, pictures: &[crate::subview::Picture]) -> std::io::Result<()> {
    if pictures.is_empty() {
        return Ok(());
    }
    let folder = dir.join(SUB_VIEW_FOLDER);
    std::fs::create_dir_all(&folder)?;
    for p in pictures {
        let path = folder.join(format!("{}.picture", p.key));
        if !path.exists() {
            write_whole(&path, &p.bytes)?;
        }
    }
    Ok(())
}

/// The Sub View as kept: its pictures (read again from their files, in their order; a file gone
/// or unreadable is left out), the one shown, Fit to Navigator and the eyedropper switch.
pub(crate) fn apply_sub_view(ui: &mut Ui, v: &Value, dir: &Path) {
    let Some(sv) = v.get("subView").filter(|s| s.is_object()) else { return };
    let mut pictures = Vec::new();
    for p in sv.get("pictures").and_then(Value::as_array).into_iter().flatten().take(crate::subview::MAX_PICTURES) {
        let (Some(key), Some(name)) = (p.get("key").and_then(Value::as_str), p.get("name").and_then(Value::as_str))
        else {
            continue;
        };
        if !key.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let Ok(bytes) = std::fs::read(dir.join(SUB_VIEW_FOLDER).join(format!("{key}.picture"))) else { continue };
        if let Ok(pic) = crate::subview::Picture::read(&format!("{name}.png"), bytes) {
            pictures.push(pic);
        }
    }
    let current = sv.get("current").and_then(Value::as_u64).map_or(0, |c| c as usize);
    let fit = sv.get("fit").and_then(Value::as_bool).unwrap_or(false);
    let eyedropper = sv.get("eyedropper").and_then(Value::as_bool).unwrap_or(false);
    ui.sub_view.restore(pictures, current, fit, eyedropper);
}

/// The folder the watermarks' picture files are kept in.
const WATERMARK_FOLDER: &str = "watermark";

/// The export's watermark, noise pattern and the advanced colour settings' tone rows as kept.
pub(crate) fn export_json(o: &crate::files::ExportOptions) -> Value {
    json!({
        "watermark": o.watermark.json(),
        "aidisturbance": { "useaidisturbance": o.noise.on, "intensity": o.noise.intensity() },
        "uselayereffecttone": o.layer_tone,
        "linetonebyscale": o.tone_by_scale,
    })
}

/// `o` with the watermark, noise pattern and tone rows kept in `v` (`picture`: a kept picture by
/// its key and name).
pub(crate) fn export_of(
    v: &Value,
    o: &mut crate::files::ExportOptions,
    picture: &dyn Fn(&str, &str) -> Option<crate::watermark::WatermarkPicture>,
) {
    if let Some(w) = v.get("watermark").filter(|w| w.is_object()) {
        o.watermark = crate::watermark::Watermark::from_json(w, picture);
    }
    if let Some(n) = v.get("aidisturbance") {
        o.noise.on = n.get("useaidisturbance").and_then(Value::as_bool).unwrap_or(false);
        o.noise.strength = n.get("intensity").and_then(Value::as_f64).map_or(0, crate::watermark::Noise::strength_of);
    }
    o.layer_tone = v.get("uselayereffecttone").and_then(Value::as_bool).unwrap_or(o.layer_tone);
    o.tone_by_scale = v.get("linetonebyscale").and_then(Value::as_bool).unwrap_or(o.tone_by_scale);
}

/// Keeps the watermarks' pictures (the export's and the presets') in folder `dir`, each once by
/// its key.
pub(crate) fn keep_watermark_files(dir: &Path, ui: &Ui) -> std::io::Result<()> {
    let pictures: Vec<&crate::watermark::WatermarkPicture> = std::iter::once(&ui.export_options)
        .chain(ui.export_presets.iter().map(|p| &p.options))
        .filter_map(|o| o.watermark.picture.as_ref())
        .collect();
    if pictures.is_empty() {
        return Ok(());
    }
    let folder = dir.join(WATERMARK_FOLDER);
    std::fs::create_dir_all(&folder)?;
    for p in pictures {
        let path = folder.join(format!("{}.picture", p.key));
        if !path.exists() && !p.bytes.is_empty() {
            write_whole(&path, &p.bytes)?;
        }
    }
    Ok(())
}

/// The export's watermark (with its picture read again from its kept file; gone, none) and the
/// presets' watermarks put back.
pub(crate) fn apply_watermark(ui: &mut Ui, v: &Value, dir: &Path) {
    let folder = dir.join(WATERMARK_FOLDER);
    let load = |key: &str, name: &str| {
        let bytes = std::fs::read(folder.join(format!("{key}.picture"))).ok()?;
        crate::watermark::WatermarkPicture::read(name, bytes).ok()
    };
    if let Some(x) = v.get("export") {
        export_of(x, &mut ui.export_options, &load);
    }
    if let Some(a) = v.get("exportPresets").and_then(Value::as_array) {
        ui.export_presets = a.iter().filter_map(|p| crate::ui::export_presets::preset_of_with(p, &load)).collect();
    }
}

/// Keeps `v` in folder `dir` (made if missing), written whole.
pub fn save(dir: &Path, v: &Value) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let bytes = serde_json::to_vec_pretty(v).map_err(std::io::Error::other)?;
    write_whole(&dir.join(FILE), &bytes)
}

fn hex(c: Rgba) -> String {
    format!("{:06X}", c.rgb_hex())
}

/// A tool's or group's name as it is now, for settings kept under an earlier name (the plain names
/// measured since).
fn renamed(name: &str) -> &str {
    match name {
        "Pencil" => "Sketch",
        "Watercolour" => "Watercolor",
        "Hatching" => "Hatching and sand pattern",
        "Line patterns" => "Ruled line",
        other => other,
    }
}

fn colour_of(v: Option<&Value>) -> Option<Rgba> {
    let s = v?.as_str()?;
    u32::from_str_radix(s.trim_start_matches('#'), 16).ok().filter(|c| *c <= 0xFF_FFFF).map(Rgba::from_rgb_hex)
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

/// The palettes' layout: each column's width and whether it is collapsed, each booth's front tab
/// and height.
pub(crate) fn workspace_json(w: &Workspace) -> Value {
    // with every palette hidden (Window › Hide All Palettes) each column keeps how it was
    let kept: Vec<(bool, bool)> = match &w.hidden {
        Some(k) => k.clone(),
        None => w.left.iter().chain(&w.right).map(|c| (c.collapsed, c.strip)).collect(),
    };
    let side = |cols: &[crate::ui::layout::Column], from: usize| -> Value {
        cols.iter()
            .enumerate()
            .map(|(i, c)| {
                json!({
                    "width": c.width,
                    "strip": kept.get(from + i).map_or(c.strip, |k| k.1),
                    "pinned": c.pinned_strip,
                    "page": c.page,
                    "collapsed": kept.get(from + i).map_or(c.collapsed, |k| k.0),
                    "booths": c.booths.iter().map(|b| json!({
                        "tabs": b.tabs.iter().map(|p| p.name()).collect::<Vec<_>>(),
                        "all": b.all.iter().map(|p| p.name()).collect::<Vec<_>>(),
                        "front": b.front,
                        "height": b.height,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect()
    };
    json!({
        "left": side(&w.left, 0),
        "right": side(&w.right, w.left.len()),
        "command_bar": w.command_bar,
        "scroll_bar": w.scroll_bar,
        "always_tabs": w.always_tabs,
        // (kept as before for a version that doesn't know the palette moves: shown at the foot)
        "timeline": w.find_foot(crate::ui::layout::Palette::Timeline).is_some(),
        "foot": crate::ui::docking::foot_json(w),
        "bars_hidden": w.bars_hidden,
        // the whole tree is kept since palettes can be moved: read back as it is (`docking`)
        "tree": crate::ui::docking::TREE,
        "floats": crate::ui::docking::floats_json(w),
        "locked": w.locked,
        "fixedWidth": w.fixed_width,
        "fixedHeight": w.fixed_height,
        "stripMaterials": w.strip_materials,
        "popUp": w.as_pop_up.iter().map(|p| p.name()).collect::<Vec<_>>(),
    })
}

/// The kept layout over workspace `w` (laid out afresh in its kind and sizes): only where its
/// columns and booths are the same ones, so a layout of another version never misplaces anything.
pub(crate) fn apply_workspace(w: &mut Workspace, v: &Value) {
    if let Some(b) = v.get("command_bar").and_then(Value::as_bool) {
        w.command_bar = b;
    }
    if let Some(b) = v.get("scroll_bar").and_then(Value::as_bool) {
        w.scroll_bar = b;
    }
    if let Some(b) = v.get("always_tabs").and_then(Value::as_bool) {
        w.always_tabs = b;
    }
    if let Some(b) = v.get("timeline").and_then(Value::as_bool) {
        crate::ui::docking::set_foot_shown(w, b);
    }
    if let Some(n) = v.get("bars_hidden").and_then(Value::as_u64) {
        w.bars_hidden = n.min(2) as u8;
    }
    // the right strip's material buttons left on it
    if let Some(list) = v.get("stripMaterials").and_then(Value::as_array) {
        for k in crate::ui::layout::STRIP_MATERIALS {
            w.keep_strip_material(k, list.iter().any(|n| n.as_u64() == Some(u64::from(k))));
        }
    }
    // the palettes whose icons open them alone
    if let Some(list) = v.get("popUp").and_then(Value::as_array) {
        let names = list.iter().filter_map(Value::as_str);
        w.as_pop_up = names.filter_map(crate::ui::layout::Palette::named).collect();
    }
    // kept as a whole tree (palettes moved, floating): read back as it is
    if crate::ui::docking::apply_tree(w, v) {
        return;
    }
    // (a palette renamed since: under its name of now)
    let name_now = |name: &str| Palette::named(name).map_or(name, |p| p.name()).to_owned();
    let apply_side = |cols: &mut [crate::ui::layout::Column], list: Option<&Vec<Value>>| {
        let Some(list) = list else { return };
        if list.len() != cols.len() {
            return;
        }
        for (c, cv) in cols.iter_mut().zip(list) {
            let booths = cv.get("booths").and_then(Value::as_array);
            // kept before the dock had its page booth (the material palettes', Quick Access's): that one
            // left as it is
            let paged = |b: &crate::ui::layout::Booth| !b.all.is_empty() && b.all.iter().all(|p| p.paged());
            let mine = match booths {
                Some(b) if b.len() + 1 == c.booths.len() && c.booths.last().is_some_and(paged) => b.len(),
                _ => c.booths.len(),
            };
            let Some(c_booths) = c.booths.get_mut(..mine) else { continue };
            let names = |bv: &Value, key: &str| -> Option<Vec<String>> {
                bv.get(key)
                    .and_then(Value::as_array)
                    .map(|t| t.iter().filter_map(Value::as_str).map(name_now).collect())
            };
            // the same booths: each holding the same palettes (kept before palettes could be hidden,
            // the ones it shows at first; a palette hidden at first that came after the kept list
            // doesn't count)
            let same = booths.is_some_and(|b| {
                b.len() == c_booths.len()
                    && b.iter().zip(c_booths.iter()).all(|(bv, booth)| match names(bv, "all") {
                        Some(all) => {
                            all == booth
                                .all
                                .iter()
                                .filter(|p| booth.tabs.contains(*p) || all.iter().any(|a| a == p.name()))
                                .map(|p: &Palette| p.name())
                                .collect::<Vec<_>>()
                        }
                        None => {
                            names(bv, "tabs").unwrap_or_default()
                                == booth.tabs.iter().map(|p: &Palette| p.name()).collect::<Vec<_>>()
                        }
                    })
            });
            if !same {
                continue;
            }
            for (booth, bv) in c_booths.iter_mut().zip(booths.into_iter().flatten()) {
                // the palettes it shows (the others hidden from the Window menu)
                if bv.get("all").is_some()
                    && let Some(tabs) = names(bv, "tabs")
                {
                    booth.tabs = booth.all.iter().copied().filter(|p| tabs.iter().any(|t| t == p.name())).collect();
                }
                if let Some(f) = bv.get("front").and_then(Value::as_u64) {
                    booth.front = (f as usize).min(booth.tabs.len().saturating_sub(1));
                }
                if booth.height.is_some()
                    && let Some(h) = num(bv.get("height"))
                {
                    booth.height = Some((h as f32).clamp(20.0, 2000.0));
                }
            }
            if let Some(wd) = num(cv.get("width")) {
                c.width = (wd as f32).clamp(crate::ui::layout::MIN_COLUMN, 800.0);
            }
            if let Some(col) = cv.get("collapsed").and_then(Value::as_bool) {
                c.collapsed = col;
            }
        }
    };
    apply_side(&mut w.left, v.get("left").and_then(Value::as_array));
    apply_side(&mut w.right, v.get("right").and_then(Value::as_array));
}

/// A row's value as `panels::set_property` takes it back (none: a control it can't set).
fn row_value(c: &Control) -> Option<f32> {
    Some(match c {
        Control::Slider { value, .. } | Control::Levels { value, .. } => *value,
        Control::Toggle { on } => f32::from(u8::from(*on)),
        Control::Choice { selected, .. } | Control::Buttons { selected, .. } | Control::Swatches { selected, .. } => {
            *selected as f32
        }
        Control::Flags { .. }
        | Control::Gradient { .. }
        | Control::Radio { .. }
        | Control::Label
        | Control::Entry { .. }
        | Control::Ball { .. } => return None,
    })
}

/// Our default tools, made once: the lists the groups start with, and what kept copies are made
/// from.
fn default_set() -> &'static ToolSet {
    static SET: OnceLock<ToolSet> = OnceLock::new();
    SET.get_or_init(ToolSet::defaults)
}

/// Each group whose sub tools aren't the default ones in their default order (copies, deleted
/// ones, a new order, new names, icon colours, locks) or that was renamed: its tool and the default
/// group it started as by name, its name now, and each sub tool's name, the default it was made
/// from, its icon colour and whether it is locked.
fn groups_json(e: &Editor) -> Value {
    let defaults = default_set();
    let mut out = Vec::new();
    for t in &e.tools().tools {
        // a group brought in from a file is kept apart (`added_json`)
        for g in t.groups.iter().filter(|g| g.file.is_none()) {
            let first = defaults
                .tools
                .iter()
                .find(|d| d.name == t.name)
                .and_then(|d| d.groups.iter().find(|dg| dg.name == g.origin))
                .map(|dg| dg.sub_tools.iter().map(|s| s.name.as_str()).collect::<Vec<_>>());
            let now: Vec<&str> = g.sub_tools.iter().map(|s| s.name.as_str()).collect();
            let plain = g.name == g.origin
                && g.sub_tools
                    .iter()
                    .all(|s| s.origin == s.name && s.icon_colour.is_none() && s.kept.is_none() && !s.is_locked());
            if plain && first.as_deref() == Some(&now[..]) {
                continue;
            }
            let subs: Vec<Value> = g.sub_tools.iter().map(sub_json).collect();
            out.push(json!({ "tool": t.name, "group": g.origin, "name": g.name, "subs": subs }));
        }
    }
    Value::Array(out)
}

/// A sub tool of a changed group, or of one brought in, as it is kept: where it comes from.
fn sub_json(s: &SubTool) -> Value {
    json!({
        "name": s.name,
        "from": s.origin,
        "icon": s.icon_colour.map(|c| format!("#{c:06X}")),
        // brought in from a sub tool file: the key it is kept under, and what it is (a brush file
        // doesn't say)
        "file": s.kept,
        "kind": s.kept.as_ref().map(|_| s.settings.kind.code()),
        "locked": s.is_locked(),
        // one of one's own (Create custom tool): its kind
        "custom": s.is_custom().then(|| s.settings.kind.code()),
    })
}

/// The default groups deleted: their tools and names (as they started).
fn gone_groups_json(e: &Editor) -> Value {
    let mut out = Vec::new();
    for d in &default_set().tools {
        let Some(t) = e.tools().tools.iter().find(|t| t.name == d.name) else { continue };
        for dg in &d.groups {
            if !t.groups.iter().any(|g| g.file.is_none() && g.origin == dg.name) {
                out.push(json!({ "tool": t.name, "group": dg.name }));
            }
        }
    }
    Value::Array(out)
}

/// Takes the default groups kept as deleted out of their tools (never a tool's last group).
fn apply_gone_groups(e: &mut Editor, v: &Value) {
    for entry in v.as_array().into_iter().flatten() {
        let (Some(tool), Some(group)) = (
            entry.get("tool").and_then(Value::as_str).map(renamed),
            entry.get("group").and_then(Value::as_str).map(renamed),
        ) else {
            continue;
        };
        e.with_tools_quiet(|set| {
            let Some(t) = set.tools.iter_mut().find(|t| t.name == tool) else { return };
            if t.groups.len() > 1
                && let Some(i) = t.groups.iter().position(|g| g.file.is_none() && g.origin == group)
            {
                t.groups.remove(i);
                t.selected = t.selected.min(t.groups.len() - 1);
            }
        });
    }
}

/// Every locked sub tool's settings and its locked ones swapped (twice: back as they were): the
/// settings are kept as the lock has them, since chosen again they go back to those.
fn swap_locked(e: &mut Editor) {
    e.with_tools_quiet(|set| {
        for s in set.tools.iter_mut().flat_map(|t| t.groups.iter_mut()).flat_map(|g| g.sub_tools.iter_mut()) {
            if let Some(l) = s.locked.as_mut() {
                std::mem::swap(&mut s.settings, &mut l.settings);
                std::mem::swap(&mut s.op, &mut l.op);
            }
        }
    });
}

/// The groups brought in from tool group or brush files: their tool, name, file and their sub
/// tools, each by where it comes from (most of the group's file; copied, moved and added ones too).
fn added_json(e: &Editor) -> Value {
    let mut out = Vec::new();
    for t in &e.tools().tools {
        for g in &t.groups {
            let Some(key) = &g.file else { continue };
            let subs: Vec<Value> = g.sub_tools.iter().map(sub_json).collect();
            out.push(json!({ "tool": t.name, "group": g.name, "file": key, "subs": subs }));
        }
    }
    Value::Array(out)
}

/// Puts the groups brought in from files back at the end of their tools, read again from the files
/// kept (a file that has gone: its group goes too), their sub tools named as kept. However many there
/// are: one left out here is left out of the settings kept next.
fn apply_added(e: &mut Editor, v: &Value, files: &HashMap<String, Arc<Vec<u8>>>, ahead: &mut Ahead) {
    for entry in v.as_array().into_iter().flatten() {
        let (Some(tool), Some(group), Some(key)) = (
            entry.get("tool").and_then(Value::as_str).map(renamed),
            entry.get("group").and_then(Value::as_str).map(renamed),
            entry.get("file").and_then(Value::as_str),
        ) else {
            continue;
        };
        let Some(ti) = e.tools().tools.iter().position(|t| t.name == tool) else { continue };
        let kind = e.tools().tools.get(ti).map_or(ToolKind::Brush, kind_in);
        let kept: &[Value] = entry.get("subs").and_then(Value::as_array).map_or(&[], Vec::as_slice);
        let mut subs: Vec<SubTool> = Vec::new();
        if kept.iter().any(|s| s.get("from").is_some()) {
            for sv in kept {
                subs.extend(
                    sub_back(sv, tool, None, kind, files, ahead).filter(|s| !subs.iter().any(|t| t.name == s.name)),
                );
            }
        } else if let Some(read) = ahead.group(key, kind, files) {
            // (kept before each sub tool said where it comes from: the file's, one after the other)
            for (k, f) in read.sub_tools.iter().enumerate() {
                let mut sub = crate::sut::group_sub_tool(f.clone(), key);
                if let Some(sv) = kept.get(k) {
                    look_back(sv, &mut sub);
                }
                subs.push(sub);
            }
        }
        if subs.is_empty() {
            continue;
        }
        e.with_tools_quiet(|set| {
            if let Some(t) = set.tools.get_mut(ti) {
                t.groups.push(craftstudiopaint_engine::tools::ToolGroup {
                    name: group.chars().take(64).collect(),
                    origin: String::new(),
                    sub_tools: subs,
                    selected: 0,
                    file: Some(key.to_owned()),
                });
            }
        });
    }
}

/// Kept sub tool `sv` of tool `tool` as it was: from the file it was brought in from (gone: the sub tool
/// goes too), from the default it was made from (of its group `group`, else of another of its tool's:
/// Add from default, or moved), or one of one's own.
fn sub_back(
    sv: &Value,
    tool: &str,
    group: Option<&craftstudiopaint_engine::tools::ToolGroup>,
    kind: ToolKind,
    files: &HashMap<String, Arc<Vec<u8>>>,
    ahead: &mut Ahead,
) -> Option<SubTool> {
    let (name, from) = (sv.get("name").and_then(Value::as_str)?, sv.get("from").and_then(Value::as_str)?);
    if name.trim().is_empty() {
        return None;
    }
    let mut sub = if let Some(kept) = sv.get("file").and_then(Value::as_str) {
        crate::sut::sub_tool_of(ahead.sub(kept, kind_of(sv).unwrap_or(kind), files)?, kept.to_owned())
    } else {
        let others = || default_set().tools.iter().find(|d| d.name == tool).map(|d| d.groups.as_slice());
        let base = group
            .and_then(|g| g.sub_tools.iter().find(|s| s.name == from))
            .or_else(|| others().unwrap_or_default().iter().flat_map(|g| g.sub_tools.iter()).find(|s| s.name == from));
        match base {
            Some(base) => base.clone(),
            None => SubTool::custom(name, sv.get("custom").and_then(|_| kind_of(sv))?),
        }
    };
    look_back(sv, &mut sub);
    Some(sub)
}

/// A kept sub tool's name, icon colour and lock put on it (locked at its settings once they are all
/// back: `apply_tools`).
fn look_back(sv: &Value, sub: &mut SubTool) {
    if let Some(n) = sv.get("name").and_then(Value::as_str) {
        sub.name = n.chars().filter(|c| !c.is_control()).take(64).collect();
    }
    sub.icon_colour = sv
        .get("icon")
        .and_then(Value::as_str)
        .and_then(|h| u32::from_str_radix(h.trim_start_matches('#'), 16).ok())
        .map(|c| c & 0xFF_FFFF);
    sub.set_locked(sv.get("locked").and_then(Value::as_bool) == Some(true));
}

/// Puts the kept groups' sub tools back: each made from the default it came from (by name in its
/// group) or from the sub tool file it was brought in from, renamed and coloured as kept; a group
/// with none left keeps its defaults.
fn apply_groups(e: &mut Editor, v: &Value, files: &HashMap<String, Arc<Vec<u8>>>, ahead: &mut Ahead) {
    let defaults = default_set();
    for entry in v.as_array().into_iter().flatten() {
        let (Some(tool), Some(group)) = (
            entry.get("tool").and_then(Value::as_str).map(renamed),
            entry.get("group").and_then(Value::as_str).map(renamed),
        ) else {
            continue;
        };
        let Some(origin_group) =
            defaults.tools.iter().find(|d| d.name == tool).and_then(|d| d.groups.iter().find(|g| g.name == group))
        else {
            continue;
        };
        let mut subs: Vec<SubTool> = Vec::new();
        for sv in entry.get("subs").and_then(Value::as_array).into_iter().flatten() {
            if let Some(sub) = sub_back(sv, tool, Some(origin_group), tool_kind(entry), files, ahead)
                && !subs.iter().any(|s| s.name == sub.name)
            {
                subs.push(sub);
            }
        }
        // its name now (a renamed group; none kept: as it started)
        let name: Option<String> = entry
            .get("name")
            .and_then(Value::as_str)
            .map(|n| n.trim().chars().filter(|c| !c.is_control()).take(64).collect::<String>())
            .filter(|n| !n.is_empty());
        e.with_tools_quiet(|set| {
            if let Some(g) = set
                .tools
                .iter_mut()
                .find(|t| t.name == tool)
                .and_then(|t| t.groups.iter_mut().find(|g| g.origin == group))
            {
                if !subs.is_empty() {
                    g.selected = g.selected.min(subs.len() - 1);
                    g.sub_tools = subs;
                }
                if let Some(n) = name {
                    g.name = n;
                }
            }
        });
    }
}

/// What was last kept of each sub tool whose settings differ from its defaults, by the names of its tool,
/// its group and itself: working one out reads a hundred rows of settings, and the settings are looked at
/// after every change of the interface.
#[derive(Default)]
pub(crate) struct Entries(HashMap<[String; 3], KnownEntry>, #[cfg(test)] pub(crate) usize);

struct KnownEntry {
    settings: craftstudiopaint_engine::subtool::BrushSettings,
    op: Option<OpSettings>,
    /// The unit a text's sizes are in.
    unit: crate::prefs::TextUnit,
    json: Value,
}

/// Every sub tool whose settings differ from its defaults: where it is, by names, and its rows'
/// values (the panel's own, so they go back through it), its checkboxes, its size and opacity.
/// The tools' choices are put back as they were.
fn tools_json(e: &mut Editor, known: &mut Entries) -> Value {
    swap_locked(e);
    let set = e.tools();
    let current = set.current();
    let chosen: Vec<(usize, Vec<usize>)> =
        set.tools.iter().map(|t| (t.selected, t.groups.iter().map(|g| g.selected).collect())).collect();
    let mut changed = Vec::new();
    let mut places = Vec::new();
    for (ti, t) in set.tools.iter().enumerate() {
        for (gi, g) in t.groups.iter().enumerate() {
            for (si, s) in g.sub_tools.iter().enumerate() {
                if s.settings != s.initial || s.op != s.op_initial {
                    places.push((ti, gi, si, t.name.clone(), g.name.clone(), s.name.clone()));
                }
            }
        }
    }
    let selected = json!({
        "tool": set.tool().map(|t| t.name.clone()),
        "tools": set.tools.iter().map(|t| json!({
            "name": t.name,
            "group": t.selected,
            "subs": t.groups.iter().map(|g| g.selected).collect::<Vec<_>>(),
            // (and by their names: a brush whose file has gone moves the places of those after it)
            "names": t.groups.iter().map(|g| json!([g.name, g.sub_tool().map(|s| &s.name)])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    });
    let unit = e.prefs().text_unit;
    let mut before = std::mem::take(&mut known.0);
    for (ti, gi, si, tool, group, sub) in places {
        // (one whose settings are as they were when its rows were last read has the same)
        let place = [tool.clone(), group.clone(), sub.clone()];
        let now = e.tools().tools.get(ti).and_then(|t| t.groups.get(gi)?.sub_tools.get(si));
        if let (Some(k), Some(s)) = (before.remove(&place), now)
            && k.unit == unit
            && k.settings == s.settings
            && k.op == s.op
        {
            changed.push(k.json.clone());
            known.0.insert(place, k);
            continue;
        }
        e.with_tools_quiet(|set| {
            set.select_tool(ti);
            if let Some(t) = set.tools.get_mut(ti) {
                t.selected = gi;
                if let Some(g) = t.groups.get_mut(gi) {
                    g.selected = si;
                }
            }
        });
        // the palette's rows, then every advanced setting (a drawing or selection sub tool's)
        let mut rows = panels::property_rows(e);
        for id in crate::detail::all_items().chain(crate::detail::select_items()) {
            if !rows.iter().any(|r| r.item == id)
                && let Some(r) = crate::detail::find(e, id)
            {
                rows.push(r);
            }
        }
        let values: Vec<Value> =
            rows.iter().filter_map(|r| row_value(&r.control).map(|v| json!([r.item, v]))).collect();
        let checks: Vec<Value> = rows.iter().filter_map(|r| r.check.map(|on| json!([r.item, on]))).collect();
        let s = e.settings();
        let mut entry = json!({
            "tool": tool, "group": group, "sub": sub,
            "rows": values, "checks": checks, "ids": ITEM_NUMBERS,
            "size": s.size_px(), "opacity": s.ink.opacity,
            "shown": s.shown,
            // the starting and ending targets, and every setting's dynamics
            "targets": s.start_end.targets.iter().map(|(t, on, min)| json!([t, on, min])).collect::<Vec<_>>(),
            "dynamics": crate::detail::all_items()
                .filter_map(|id| crate::detail::effector(s, id).map(|f| {
                    let [p, t, v] = crate::detail::curves_kept(f);
                    json!([
                        id, f.on, f.pressure_min, f.tilt_min, f.velocity_min, f.random_min, f.tilt_max, p, t, v,
                    ])
                }))
                .collect::<Vec<_>>(),
        });
        if let (Some(OpSettings::Text(t)), Some(m)) = (e.tools().op(), entry.as_object_mut()) {
            m.insert("font".into(), json!(t.font));
        }
        // the freeform gradient's output curve (no row holds it)
        if let (Some(OpSettings::Fill(f)), Some(m)) = (e.tools().op(), entry.as_object_mut()) {
            m.insert("graph".into(), json!(f.graph.points().iter().map(|p| [p.0, p.1]).collect::<Vec<_>>()));
        }
        // (a transform under way shows its own rows)
        if !e.transforming() {
            let s = e.tools().sub_tool();
            let (settings, op) = (s.settings.clone(), s.op.clone());
            known.0.insert(place, KnownEntry { settings, op, unit, json: entry.clone() });
        }
        #[cfg(test)]
        {
            known.1 += 1;
        }
        changed.push(entry);
    }
    // the tools' choices back as they were
    e.with_tools_quiet(|set| {
        for (t, (g, subs)) in set.tools.iter_mut().zip(&chosen) {
            t.selected = *g;
            for (group, s) in t.groups.iter_mut().zip(subs) {
                group.selected = *s;
            }
        }
        set.select_tool(current);
    });
    swap_locked(e);
    json!({
        "selected": selected,
        "changed": changed,
        "groups": groups_json(e),
        "added": added_json(e),
        "goneGroups": gone_groups_json(e),
    })
}

/// Puts the kept sub tools' settings and the tools' choices back.
fn apply_tools(e: &mut Editor, v: &Value, files: &HashMap<String, Arc<Vec<u8>>>, ahead: &mut Ahead) {
    if let Some(g) = v.get("groups") {
        apply_groups(e, g, files, ahead);
    }
    if let Some(g) = v.get("goneGroups") {
        apply_gone_groups(e, g);
    }
    if let Some(a) = v.get("added") {
        apply_added(e, a, files, ahead);
    }
    let find = |e: &Editor, tool: &str| e.tools().tools.iter().position(|t| t.name == tool);
    for entry in v.get("changed").and_then(Value::as_array).into_iter().flatten() {
        let (Some(tool), Some(group), Some(sub)) = (
            entry.get("tool").and_then(Value::as_str).map(renamed),
            entry.get("group").and_then(Value::as_str).map(renamed),
            entry.get("sub").and_then(Value::as_str),
        ) else {
            continue;
        };
        let Some(ti) = find(e, tool) else { continue };
        let place = e.tools().tools.get(ti).and_then(|t| t.place_of(group, sub));
        let Some((gi, si)) = place else { continue };
        e.with_tools_quiet(|set| {
            set.select_tool(ti);
            if let Some(t) = set.tools.get_mut(ti) {
                t.selected = gi;
                if let Some(g) = t.groups.get_mut(gi) {
                    g.selected = si;
                }
            }
        });
        // an entry kept before the texture's scale ratios had their own numbers names them as then
        let old = entry.get("ids").and_then(Value::as_u64).unwrap_or(1) < ITEM_NUMBERS;
        let id = |n: u32| if old { renumbered(n) } else { n };
        let pairs = |key: &str| -> Vec<(u32, Value)> {
            entry
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|p| Some((id(u32::try_from(p.get(0)?.as_u64()?).ok()?), p.get(1)?.clone())))
                .collect()
        };
        let checks = pairs("checks");
        // checks on first (a row greyed by its checkbox takes no value), then the values, then the
        // checks as kept
        for (item, _) in &checks {
            panels::set_check(e, *item, true);
        }
        if let Some(px) = num(entry.get("size")) {
            e.set_brush_size(px as f32);
        }
        if let Some(o) = num(entry.get("opacity")) {
            let o = (o as f32 / 100.0).clamp(0.0, 1.0);
            e.set_opacity(o);
        }
        // the shown list (the advanced settings' eyes), then the rows in their order
        for t in entry.get("targets").and_then(Value::as_array).into_iter().flatten() {
            if let (Some(id), Some(on), Some(min)) = (
                t.get(0).and_then(Value::as_u64).and_then(|x| u32::try_from(x).ok()),
                t.get(1).and_then(Value::as_bool),
                t.get(2).and_then(Value::as_f64),
            ) {
                crate::detail::set_target(e, id, Some(on), Some(min as f32));
            }
        }
        for d in entry.get("dynamics").and_then(Value::as_array).into_iter().flatten() {
            let n = |i: usize| d.get(i).and_then(Value::as_f64).filter(|x| x.is_finite());
            let (Some(id), Some(on)) = (n(0).map(|x| x as u32), n(1).map(|x| x as u32)) else { continue };
            crate::detail::set_dynamics_kept(e, id, on, [n(2), n(3), n(4), n(5), n(6)].map(|x| x.map(|v| v as f32)));
            crate::detail::set_curves_kept(e, id, [d.get(7), d.get(8), d.get(9)]);
        }
        if let Some(shown) = entry.get("shown").and_then(Value::as_array) {
            // (a shown list's 120 was always the reference's: only our old scale numbers move)
            let moved = |n: u32| if old && matches!(n, 8072 | 8132) { renumbered(n) } else { n };
            // (a row an earlier version kept under a number of ours goes by the lists' own now)
            let list: Vec<u32> = shown
                .iter()
                .filter_map(|x| u32::try_from(x.as_u64()?).ok())
                .map(|n| crate::detail::shown_item(moved(n)))
                .take(200)
                .collect();
            if e.tools().op().is_none() {
                e.tools_mut().settings_mut().shown = list;
            }
        }
        for (item, value) in pairs("rows") {
            if let Some(x) = value.as_f64().filter(|x| x.is_finite()) {
                panels::set_kept(e, item, x as f32);
            }
        }
        for (item, on) in checks {
            panels::set_check(e, item, on.as_bool().unwrap_or(false));
        }
        if let Some(font) = entry.get("font").and_then(Value::as_str) {
            panels::set_text_font(e, font);
        }
        if let (Some(pts), Some(OpSettings::Fill(f))) =
            (entry.get("graph").and_then(Value::as_array), e.tools_mut().op_mut())
        {
            let pts: Vec<(f32, f32)> = pts
                .iter()
                .take(32)
                .filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32)))
                .collect();
            f.graph = craftstudiopaint_engine::curve::Curve::new(&pts);
        }
    }
    // the tools' choices
    let sel = v.get("selected");
    for tv in sel.and_then(|s| s.get("tools")).and_then(Value::as_array).into_iter().flatten() {
        let Some(name) = tv.get("name").and_then(Value::as_str).map(renamed) else { continue };
        let Some(ti) = find(e, name) else { continue };
        let g = tv.get("group").and_then(Value::as_u64).map(|g| g as usize);
        let subs: Vec<Option<usize>> = tv
            .get("subs")
            .and_then(Value::as_array)
            .map_or(Vec::new(), |s| s.iter().map(|x| x.as_u64().map(|x| x as usize)).collect());
        let names = tv.get("names").and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        e.with_tools_quiet(|set| {
            let Some(t) = set.tools.get_mut(ti) else { return };
            // where kept group `i` stands now: at its place, or where its name is (kept without names: its place)
            let at = |t: &Tool, i: usize| match names.get(i).and_then(|n| n.get(0)?.as_str()).map(renamed) {
                Some(name) if t.groups.get(i).is_none_or(|g| g.name != name) => {
                    t.groups.iter().position(|g| g.name == name)
                }
                _ => (i < t.groups.len()).then_some(i),
            };
            if let Some(g) = g.and_then(|g| at(t, g)) {
                t.selected = g;
            }
            for (i, s) in subs.iter().enumerate() {
                let Some(group) = at(t, i).and_then(|g| t.groups.get_mut(g)) else { continue };
                let name = names.get(i).and_then(|n| n.get(1)?.as_str());
                let here = s.filter(|s| *s < group.sub_tools.len());
                let is = |s: usize| group.sub_tools.get(s).is_some_and(|x| Some(x.name.as_str()) == name);
                let by_name = || group.sub_tools.iter().position(|x| Some(x.name.as_str()) == name);
                if let Some(s) = here.filter(|s| is(*s)).or_else(by_name).or(here) {
                    group.selected = s;
                }
            }
        });
    }
    if let Some(tool) = sel.and_then(|s| s.get("tool")).and_then(Value::as_str).map(renamed)
        && let Some(ti) = find(e, tool)
    {
        e.with_tools_quiet(|set| {
            set.select_tool(ti);
        });
    }
    // the locked sub tools locked at their settings as kept
    e.with_tools_quiet(|set| {
        for s in set.tools.iter_mut().flat_map(|t| t.groups.iter_mut()).flat_map(|g| g.sub_tools.iter_mut()) {
            if s.is_locked() {
                s.set_locked(true);
            }
        }
    });
    e.mark_changed();
}

/// Everything kept, as it stands now.
pub(crate) fn snapshot(st: &mut State) -> Value {
    let ui = &st.ui;
    let mut m = Map::new();
    m.insert("version".into(), json!(VERSION));
    m.insert("theme".into(), json!(if ui.theme == ThemeKind::Light { "light" } else { "dark" }));
    m.insert("simple".into(), json!(ui.simple));
    m.insert("simpleSwitchAsks".into(), json!(ui.simple_switch_asks));
    m.insert("simpleRgb".into(), json!(ui.simple_rgb));
    crate::ui::layouts::keep(ui, &mut m);
    crate::ui::workspaces::keep(ui, &mut m);
    crate::ui::materials::keep(ui, &mut m);
    crate::ui::quick_access::keep(ui, &mut m);
    crate::ui::auto_action::keep(ui, &mut m);
    crate::ui::layer_search::keep(ui, &mut m);
    // (whether layers made later show in the comps)
    m.insert("compsShowAdded".into(), json!(st.editor.comps_show_added()));
    m.insert("touch".into(), json!(ui.size == InterfaceSize::Touch));
    m.insert("scaling".into(), json!(ui.scaling.key()));
    m.insert("fingerDrawing".into(), json!(st.touches.settings.finger_drawing));
    m.insert("prefs".into(), st.editor.prefs().to_json());
    m.insert("liquify".into(), st.editor.liquify_json());
    let sv = &ui.sub_view;
    m.insert(
        "subView".into(),
        json!({
            "pictures": sv.pictures.iter().map(|p| json!({ "key": p.key, "name": p.name })).collect::<Vec<_>>(),
            "current": sv.current,
            "fit": sv.fit,
            "eyedropper": sv.eyedropper,
        }),
    );
    m.insert("sliderPage".into(), json!(ui.slider_page.name()));
    m.insert("sliderOrder".into(), json!(ui.slider_order.iter().map(|p| p.name()).collect::<Vec<_>>()));
    m.insert("wheelHls".into(), json!(ui.wheel_hls));
    m.insert("layerThumbnails".into(), json!(ui.thumbs.name()));
    m.insert("layerView".into(), ui.layer_view.to_json());
    // the layer list in two panes (kept, read): its lower pane's height with the bar
    m.insert("layerTwoPanes".into(), json!(ui.layer_split));
    // a phone's popped up palettes' height and width, and its Select tool's column of tools
    m.insert("phonePalettes".into(), json!(ui.mobile.popup));
    m.insert("phoneTools".into(), json!(ui.mobile.tools));
    m.insert("selectionLauncher".into(), json!(ui.selection_launcher));
    m.insert("selectionBorder".into(), json!(ui.selection_border));
    m.insert("textLauncher".into(), json!(ui.text_launcher));
    m.insert("objectLauncher".into(), json!(ui.object_launcher));
    // how the object tool works on 3D layers (its mode ends with the app)
    let t = st.editor.scene_tools();
    m.insert(
        "scene3d".into(),
        json!({
            "snap": t.snap,
            "open": t.open,
            "hidden": t.hidden,
            "fixedRatio": t.fixed_ratio,
            "linkPerspective": t.link_perspective,
            "adaptView": t.adapt_view,
            "touchCamera": t.touch_camera,
            "pivot": t.pivot.name(),
        }),
    );
    m.insert("rulerBar".into(), json!(ui.ruler_bar));
    m.insert("subColourActive".into(), json!(ui.sub_active));
    m.insert("colour".into(), json!(hex(st.editor.colour())));
    m.insert("subColour".into(), json!(hex(st.editor.sub_colour())));
    if let Some(n) = &ui.last_new {
        // (the unit by its name, and the lengths shown in it when not px: the reference keeps the
        // unit with the dialog's last values)
        let unit = crate::ui::dialog::NEW_UNITS.get(n.unit).map_or("px", |u| u.0);
        let mut new = json!({
            "width": n.width, "height": n.height, "dpi": n.dpi, "paper": n.paper,
            "paperColour": n.paper_colour, "timelapse": n.timelapse, "size": n.size,
            "expression": n.expression, "unit": unit
        });
        if let (Some(l), Some(o)) = (n.lengths, new.as_object_mut()) {
            o.insert("lengths".into(), json!(l));
        }
        m.insert("newCanvas".into(), new);
    }
    if !ui.recent.is_empty() {
        m.insert("recent".into(), json!(ui.recent.iter().map(|r| json!([r.name, r.location])).collect::<Vec<_>>()));
    }
    m.insert(
        "lineTonePresets".into(),
        json!(ui.line_tone_presets.iter().map(crate::ui::linetone::preset_json).collect::<Vec<_>>()),
    );
    if !ui.export_presets.is_empty() {
        let list: Vec<Value> = ui.export_presets.iter().map(crate::ui::export_presets::preset_json).collect();
        m.insert("exportPresets".into(), Value::Array(list));
    }
    if let Some(p) = crate::ui::new_presets::presets_json(&ui.new_presets) {
        m.insert("newPresets".into(), p);
    }
    m.insert("export".into(), export_json(&ui.export_options));
    if !ui.tool_materials.is_empty() {
        let list: Vec<Value> = ui.tool_materials.iter().map(|t| json!({ "name": t.name, "key": t.key })).collect();
        m.insert("toolMaterials".into(), Value::Array(list));
    }
    m.insert("tools".into(), tools_json(&mut st.editor, &mut st.tool_entries));
    m.insert("colourSets".into(), colours_json(st.editor.colours()));
    Value::Object(m)
}

/// The colour sets (each's name and tiles), the one shown and the colour history.
fn colours_json(c: &crate::colours::Colours) -> Value {
    let tiles = |v: &[u32]| {
        v.iter()
            .map(|x| if *x == crate::colours::CLEAR { json!("clear") } else { json!(format!("{x:06X}")) })
            .collect::<Vec<_>>()
    };
    json!({
        "sets": c
            .sets
            .iter()
            .map(|s| json!({ "name": s.name, "colours": tiles(&s.colours), "names": s.names }))
            .collect::<Vec<_>>(),
        "current": c.current,
        "history": tiles(&c.history),
        "intermediate": {
            "corners": c.blend.corners.iter().map(|x| format!("{x:06X}")).collect::<Vec<_>>(),
            "grid": c.blend.grid.key(),
            "lines": c.blend.lines,
        },
        "approximate": {
            "grid": c.approx.grid.key(),
            "lines": c.approx.lines,
            "v": c.approx.v_range,
            "s": c.approx.s_range,
        },
    })
}

/// The Approximate Color palette as kept (each part that is there and readable, else as at first; the
/// colour it was made from follows the colour in use and isn't kept).
fn approx_of(v: Option<&Value>) -> crate::colours::Approx {
    let mut a = crate::colours::Approx::default();
    let Some(v) = v else { return a };
    if let Some(g) = v.get("grid").and_then(Value::as_str).and_then(crate::colours::BlendGrid::from_key) {
        a.grid = g;
    }
    if let Some(l) = v.get("lines").and_then(Value::as_bool) {
        a.lines = l;
    }
    let range = |k: &str| v.get(k).and_then(Value::as_f64).filter(|x| x.is_finite()).map(|x| x.clamp(0.0, 1.0));
    a.v_range = range("v").unwrap_or(a.v_range);
    a.s_range = range("s").unwrap_or(a.s_range);
    a
}

/// The Intermediate Color palette as kept (each part that is there and readable, else as at first).
fn blend_of(v: Option<&Value>) -> crate::colours::Blend {
    let mut b = crate::colours::Blend::default();
    let Some(v) = v else { return b };
    if let Some(list) = v.get("corners").and_then(Value::as_array)
        && list.len() == 4
    {
        for (corner, x) in b.corners.iter_mut().zip(list) {
            if let Some(c) = colour_of(Some(x)) {
                *corner = c.rgb_hex();
            }
        }
    }
    if let Some(g) = v.get("grid").and_then(Value::as_str).and_then(crate::colours::BlendGrid::from_key) {
        b.grid = g;
    }
    if let Some(l) = v.get("lines").and_then(Value::as_bool) {
        b.lines = l;
    }
    b
}

/// The colour sets as kept (unreadable parts left out; at least one set).
fn colours_of(v: &Value) -> Option<crate::colours::Colours> {
    let tiles = |v: Option<&Value>, max: usize| -> Vec<u32> {
        v.and_then(Value::as_array).map_or(Vec::new(), |a| {
            a.iter()
                .filter_map(|x| match x.as_str() {
                    Some("clear") => Some(crate::colours::CLEAR),
                    _ => colour_of(Some(x)).map(Rgba::rgb_hex),
                })
                .take(max)
                .collect()
        })
    };
    let sets: Vec<crate::colours::ColourSet> = v
        .get("sets")?
        .as_array()?
        .iter()
        .filter_map(|s| {
            let name = s.get("name")?.as_str()?.chars().filter(|c| !c.is_control()).take(64).collect::<String>();
            let colours = tiles(s.get("colours"), crate::colours::MAX_SET);
            // each tile's name (its unreadable ones unnamed); kept before tiles had names, the
            // standard set's when it is that set
            let names = match s.get("names") {
                None => crate::colours::ColourSet::names_before_naming(&name, &colours),
                Some(n) => n.as_array().map_or(Vec::new(), |a| {
                    a.iter()
                        .take(colours.len())
                        .map(|n| n.as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(64).collect())
                        .collect()
                }),
            };
            (!name.trim().is_empty()).then_some(crate::colours::ColourSet { name, colours, names })
        })
        .collect();
    if sets.is_empty() {
        return None;
    }
    let current = v.get("current").and_then(Value::as_u64).map_or(0, |c| c as usize).min(sets.len() - 1);
    let history = tiles(v.get("history"), crate::colours::MAX_HISTORY);
    Some(crate::colours::Colours {
        sets,
        current,
        chosen: None,
        history,
        blend: blend_of(v.get("intermediate")),
        approx: approx_of(v.get("approximate")),
    })
}

/// Puts kept settings `v` back (each that is there and readable).
pub(crate) fn apply_all_but_tools(st: &mut State, v: &Value) {
    let ui: &mut Ui = &mut st.ui;
    let e = &mut st.editor;
    match v.get("theme").and_then(Value::as_str) {
        Some("light") => ui.theme = ThemeKind::Light,
        Some("dark") => ui.theme = ThemeKind::Dark,
        _ => {}
    }
    if let Some(s) = v.get("simple").and_then(Value::as_bool) {
        ui.simple = s;
    }
    if let Some(s) = v.get("simpleSwitchAsks").and_then(Value::as_bool) {
        ui.simple_switch_asks = s;
    }
    if let Some(s) = v.get("simpleRgb").and_then(Value::as_bool) {
        ui.simple_rgb = s;
    }
    if let Some(t) = v.get("touch").and_then(Value::as_bool) {
        ui.size = if t { InterfaceSize::Touch } else { InterfaceSize::Mouse };
    }
    if let Some(s) = v.get("scaling").and_then(Value::as_str).and_then(Scaling::named) {
        ui.scaling = s;
    }
    crate::ui::layouts::put_back(ui, v);
    crate::ui::workspaces::put_back(ui, v);
    crate::ui::quick_access::put_back(ui, v);
    crate::ui::auto_action::put_back(ui, v);
    crate::ui::layer_search::put_back(ui, v);
    if let Some(on) = v.get("compsShowAdded").and_then(Value::as_bool) {
        e.set_comps_show_added(on);
    }
    if let Some(a) = v.get("lineTonePresets").and_then(Value::as_array) {
        ui.line_tone_presets = a.iter().filter_map(crate::ui::linetone::preset_of).collect();
    }
    if let Some(a) = v.get("exportPresets").and_then(Value::as_array) {
        ui.export_presets = a.iter().filter_map(crate::ui::export_presets::preset_of).collect();
    }
    if let Some(p) = v.get("newPresets") {
        ui.new_presets = crate::ui::new_presets::presets_of(p);
    }
    if let Some(b) = v.get("selectionLauncher").and_then(Value::as_bool) {
        ui.selection_launcher = b;
    }
    if let Some(b) = v.get("selectionBorder").and_then(Value::as_bool) {
        ui.selection_border = b;
    }
    if let Some(b) = v.get("textLauncher").and_then(Value::as_bool) {
        ui.text_launcher = b;
    }
    if let Some(b) = v.get("objectLauncher").and_then(Value::as_bool) {
        ui.object_launcher = b;
    }
    if let Some(o) = v.get("scene3d") {
        use crate::editor::model3d::Pivot;
        let t = e.scene_tools_mut();
        let set = |name: &str, to: &mut bool| {
            if let Some(b) = o.get(name).and_then(Value::as_bool) {
                *to = b;
            }
        };
        set("snap", &mut t.snap);
        set("fixedRatio", &mut t.fixed_ratio);
        set("linkPerspective", &mut t.link_perspective);
        set("adaptView", &mut t.adapt_view);
        set("touchCamera", &mut t.touch_camera);
        if let Some(n) = o.get("open").and_then(Value::as_u64) {
            t.open = (n & 0xFF) as u8;
        }
        if let Some(list) = o.get("hidden").and_then(Value::as_array) {
            let ids = list.iter().filter_map(Value::as_u64).filter_map(|n| u32::try_from(n).ok());
            t.hidden = ids.filter(|id| crate::panels::is_scene_row(*id)).collect();
        }
        if let Some(n) = o.get("pivot").and_then(Value::as_str) {
            t.pivot = Pivot::ALL.into_iter().find(|p| p.name() == n).unwrap_or_default();
        }
    }
    if let Some(b) = v.get("rulerBar").and_then(Value::as_bool) {
        ui.ruler_bar = b;
    }
    if let Some(f) = v.get("fingerDrawing").and_then(Value::as_bool) {
        st.touches.settings.finger_drawing = f;
    }
    if let Some(p) = v.get("prefs") {
        e.set_prefs(crate::prefs::Prefs::from_json(p));
    }
    if let Some(l) = v.get("liquify") {
        e.set_liquify_json(l);
    }
    // the colour slider's page and its pages' order (an older settings file kept HSV as a switch)
    if v.get("sliderHsv").and_then(Value::as_bool) == Some(true) {
        ui.slider_page = crate::ui::SliderPage::Hsv;
    }
    if let Some(order) = v.get("sliderOrder").and_then(Value::as_array) {
        let pages: Vec<crate::ui::SliderPage> =
            order.iter().filter_map(Value::as_str).filter_map(crate::ui::SliderPage::named).collect();
        let mut seen = pages.clone();
        seen.sort_by_key(|p| p.name());
        seen.dedup();
        if let ([a, b, c, d], 4) = (pages.as_slice(), seen.len()) {
            ui.slider_order = [*a, *b, *c, *d];
        }
    }
    if let Some(p) = v.get("sliderPage").and_then(Value::as_str).and_then(crate::ui::SliderPage::named)
        && ui.slider_order.iter().take(2).any(|q| *q == p)
    {
        ui.slider_page = p;
    }
    if let Some(h) = v.get("wheelHls").and_then(Value::as_bool) {
        ui.wheel_hls = h;
    }
    if let Some(t) = v.get("layerThumbnails").and_then(Value::as_str).and_then(crate::ui::layout::ThumbSize::named) {
        ui.thumbs = t;
    }
    if let Some(l) = v.get("layerView") {
        ui.layer_view.read(l);
    }
    if let Some(h) = v.get("layerTwoPanes").and_then(Value::as_f64) {
        ui.two_panes_as_kept(h as f32);
    }
    // (each held to its room where it is used)
    let size = |v: &Value| v.as_f64().map(|v| v as f32).filter(|v| v.is_finite() && *v > 0.0);
    if let Some([high, wide]) = v.get("phonePalettes").and_then(Value::as_array).map(Vec::as_slice)
        && let (Some(high), Some(wide)) = (size(high), size(wide))
    {
        ui.mobile.popup = [high, wide];
    }
    if let Some(w) = v.get("phoneTools").and_then(size) {
        ui.mobile.tools = w;
    }
    if let Some(c) = colour_of(v.get("colour")) {
        e.set_colour(c);
    }
    if let Some(c) = colour_of(v.get("subColour")) {
        e.set_sub_colour(c);
    }
    if let Some(c) = v.get("colourSets").and_then(colours_of) {
        e.edit_colours(|now, _| {
            *now = c;
            true
        });
    }
    if let Some(s) = v.get("subColourActive").and_then(Value::as_bool) {
        ui.sub_active = s;
    }
    if let Some(list) = v.get("recent").and_then(Value::as_array) {
        ui.recent = list
            .iter()
            .filter_map(|e| {
                let pair = e.as_array()?;
                let text = |i: usize| pair.get(i).and_then(Value::as_str).map(str::to_owned);
                Some(crate::ui::Recent { name: text(0)?, location: text(1)? })
            })
            .filter(|r| !r.location.is_empty())
            .take(crate::ui::RECENT_FILES)
            .collect();
    }
    if let Some(n) = v.get("newCanvas").filter(|n| n.is_object()) {
        let side = |k: &str, d: u32| {
            n.get(k).and_then(Value::as_u64).map_or(d, |x| {
                (x.min(u64::from(u32::MAX)) as u32)
                    .clamp(craftstudiopaint_engine::document::MIN_SIDE, craftstudiopaint_engine::document::MAX_SIDE)
            })
        };
        let (w, h, dpi) = crate::ui::dialog::DEFAULT_CANVAS;
        let units = crate::ui::dialog::NEW_UNITS;
        let unit = n
            .get("unit")
            .and_then(Value::as_str)
            .and_then(|u| units.iter().position(|(name, _)| *name == u))
            .unwrap_or(crate::ui::dialog::NEW_UNIT_PX);
        // the lengths only with a unit that has them, each a positive number
        let lengths = n.get("lengths").and_then(Value::as_array).and_then(|a| {
            let l: Vec<f64> = a.iter().filter_map(Value::as_f64).filter(|v| v.is_finite() && *v > 0.0).collect();
            match l.as_slice() {
                [w, h] if units.get(unit).is_some_and(|u| u.1.is_some()) => Some([*w, *h]),
                _ => None,
            }
        });
        let mut last = NewCanvas {
            name: String::new(),
            width: side("width", w),
            height: side("height", h),
            dpi: n.get("dpi").and_then(Value::as_u64).map_or(dpi, |d| d.clamp(1, 9_999) as u32),
            paper: n.get("paper").and_then(Value::as_bool).unwrap_or(true),
            paper_colour: crate::ui::dialog::kept_colour(n.get("paperColour")),
            timelapse: n
                .get("timelapse")
                .and_then(Value::as_u64)
                .map_or(0, |t| (t as usize).min(crate::ui::dialog::NEW_TIMELAPSE.len() - 1)),
            size: n
                .get("size")
                .and_then(Value::as_u64)
                .map_or(crate::ui::dialog::SIZES.len() - 1, |s| (s as usize).min(crate::ui::dialog::SIZES.len() - 1)),
            expression: n.get("expression").and_then(Value::as_u64).map_or(0, |x| x.min(2) as usize),
            unit: crate::ui::dialog::NEW_UNIT_PX,
            lengths: None,
            screen: [0, 0],
            properties: false,
            user: Default::default(),
            animation: None,
            illustrated: Default::default(),
            phone: false,
            scroll: 0.0,
        };
        // (a unit kept without its lengths shows the pixels in it)
        last.set_unit(unit);
        if lengths.is_some() {
            last.lengths = lengths;
        }
        ui.last_new = Some(last);
    }
    ui.relaid(e);
}

/// Puts the tools back as kept in `v`, what they need of the files brought in read already (`ahead`).
pub(crate) fn apply_kept_tools(st: &mut State, v: &Value, ahead: &mut Ahead) {
    let ui: &mut Ui = &mut st.ui;
    let e = &mut st.editor;
    if let Some(t) = v.get("tools") {
        apply_tools(e, t, &st.sub_tool_files, ahead);
    }
    // the tool materials whose files are still there
    ui.tool_materials = v
        .get("toolMaterials")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let name: String = t.get("name")?.as_str()?.chars().filter(|c| !c.is_control()).take(64).collect();
            let key = t.get("key")?.as_str()?;
            st.sub_tool_files
                .contains_key(key)
                .then(|| crate::ui::tool_materials::ToolMaterial { name, key: key.to_owned() })
        })
        .take(crate::ui::tool_materials::MOST)
        .collect();
    ui.follow_tool(e, &mut st.touches);
    // the tool put back is the one the app starts with (the next frame notes it)
    if !ui.tool_chosen {
        ui.start_tool = None;
    }
    ui.relaid(e);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Session;
    use crate::ui::LayoutKind;

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("craftpaint-settings-{name}-{}", std::process::id()))
    }

    /// The group in hand's index in its tool.
    fn g_index(e: &Editor) -> usize {
        e.tools().tool().map_or(0, |t| t.selected)
    }

    #[test]
    fn kept_pencils_from_before_the_scale_ratios_had_their_numbers_come_back_right() {
        // kept before: 50120 our second brush's texture mode, 8132 its scale ratio, 8072 the main
        // texture's; kept now (marked "ids": 2): 50120 the scale ratio, 8137 the texture mode
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(64, 64, 72));
        let (tool, group, sub) = {
            let t = e.tools();
            (t.tool().map(|t| t.name.clone()), t.group().map(|g| g.name.clone()), t.sub_tool().name.clone())
        };
        let entry = |rows: Value, ids: Option<u64>| {
            let mut v = json!({ "tool": tool, "group": group, "sub": sub, "rows": rows, "shown": [1000, 8132] });
            if let Some(n) = ids {
                v["ids"] = json!(n);
            }
            json!({ "changed": [v] })
        };
        apply_tools(
            &mut e,
            &entry(json!([[50120, 2], [8132, 45], [8072, 60]]), None),
            &HashMap::new(),
            &mut Ahead::default(),
        );
        let s = e.settings();
        assert_eq!((s.dual.texture.mode.code(), s.dual.texture.scale, s.texture.scale), (2, 45.0, 60.0));
        assert_eq!(s.shown, [1000, 50120], "the old scale's eye kept under its number now");
        apply_tools(&mut e, &entry(json!([[50120, 70], [8137, 3]]), Some(2)), &HashMap::new(), &mut Ahead::default());
        assert_eq!((e.settings().dual.texture.mode.code(), e.settings().dual.texture.scale), (3, 70.0));
        assert_eq!(e.settings().shown, [1000, 8132], "a new entry's numbers as they are");
        // a row an earlier version's eye put in under a number of ours: by the lists' own number now
        let mut eyed = entry(json!([]), Some(2));
        eyed["changed"][0]["shown"] = json!([1000, 40, 8165, 8170, 8030]);
        apply_tools(&mut e, &eyed, &HashMap::new(), &mut Ahead::default());
        assert_eq!(e.settings().shown, [1000, 40, 1230, 1162, 8030]);
        let kept = tools_json(&mut e, &mut Entries::default());
        assert!(kept["changed"].as_array().is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["ids"] == json!(2))));
    }

    #[test]
    fn colour_sets_kept_before_tiles_had_names_get_the_standard_names_back() {
        let tiles = |v: &[u32]| v.iter().map(|x| json!(format!("{x:06X}"))).collect::<Vec<_>>();
        let basic = crate::colours::BASIC;
        let v = json!({ "sets": [
            { "name": crate::colours::BASIC_NAME, "colours": tiles(&basic) },
            { "name": "Mine", "colours": tiles(&basic) },
            { "name": crate::colours::BASIC_NAME, "colours": tiles(&basic), "names": [] },
        ] });
        let c = colours_of(&v).expect("sets");
        let first_two = |i: usize| (c.sets[i].tile_name(0), c.sets[i].tile_name(1));
        // no names kept at all: the standard set named, another set not
        assert_eq!(first_two(0), (Some("Black"), Some("White")));
        assert_eq!(first_two(1), (None, None));
        // names kept (none): left as kept
        assert_eq!(first_two(2), (None, None));
        // and written back with them
        let back = colours_of(&colours_json(&c)).expect("sets");
        assert_eq!(back, c);
    }

    #[test]
    fn settings_are_kept_whole_and_come_back_in_a_new_session() {
        let dir = temp("round");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_touch_screen(false);
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        // nothing kept yet: the defaults stand
        s.with_ui(|ui, _, _| assert_eq!(ui.interface_size(), InterfaceSize::Mouse));
        s.with_ui(|ui, e, t| {
            ui.act(e, t, crate::ui::Action::Theme(ThemeKind::Light));
            ui.set_scaling(e, Scaling::Large);
            e.set_colour(Rgba::from_rgb_hex(0x123456));
            // a new colour set with the colour in it, and the history
            e.edit_colours(|c, main| c.new_set("Mine") && c.add(main) && c.record(main));
            // the pen's size, and the fill's tolerance and close gap's checkbox
            e.select_tool_named("Pen");
            e.set_brush_size(33.0);
            // the advanced settings: a row with no shown form, its eye, a dynamics, a target
            use crate::detail::{self, item as d};
            detail::set(e, d::AT_LEAST_ONE_PIXEL, 1.0);
            detail::set(e, d::DUAL, 1.0);
            detail::set(e, d::DUAL_MODE, 3.0);
            detail::toggle_shown(e, d::RIBBON);
            detail::set_dynamics_input(e, craftstudiopaint_engine::subtool::item::OPACITY, 0x10, true);
            detail::set_dynamics_number(
                e,
                craftstudiopaint_engine::subtool::item::OPACITY,
                detail::DynNumber::Min(0x10),
                35.0,
            );
            let opacity = craftstudiopaint_engine::subtool::item::OPACITY;
            detail::set_dynamics_curve(e, opacity, 0x10, &[(0.0, 0.1), (0.4, 0.7), (1.0, 0.9)]);
            detail::set_dynamics_curve(e, opacity, 0x20, &[(0.0, 0.5), (1.0, 0.0)]);
            detail::set_target(e, craftstudiopaint_engine::subtool::target::SIZE, Some(true), Some(20.0));
            // a copy with an icon colour, moved to the top; the group's last default deleted
            e.tools_mut().duplicate_sub_tool("My pen", Some(0x3366CC));
            let n = e.tools().group().map_or(0, |g| g.sub_tools.len());
            e.tools_mut().move_sub_tool(n - 1, 0);
            e.tools_mut().select_sub_tool(n - 1);
            e.tools_mut().delete_sub_tool();
            e.tools_mut().select_sub_tool(0);
            e.select_tool_named("Fill");
            crate::panels::set_property(e, craftstudiopaint_engine::optools::item::TOLERANCE, 42.0);
            crate::panels::set_check(e, craftstudiopaint_engine::optools::item::CLOSE_GAP, false);
            ui.last_new = Some(NewCanvas {
                name: String::new(),
                width: 640,
                height: 480,
                dpi: 300,
                paper: false,
                paper_colour: 0xF4E8D0,
                timelapse: 2,
                size: 9,
                expression: 1,
                unit: 0,
                lengths: Some([5.42, 4.06]),
                screen: [0, 0],
                properties: false,
                user: Default::default(),
                animation: None,
                illustrated: Default::default(),
                phone: false,
                scroll: 0.0,
            });
            if let Some(c) = ui.work.column_mut(crate::ui::Side::Left, 1) {
                c.width = 250.0;
            }
        });
        s.with_ui(|ui, e, _| {
            let mut p = e.prefs().clone();
            p.rotation_step = 30.0;
            p.zoom_steps = vec![0.25, 1.0, 5.0];
            p.undo_levels = 12;
            e.set_prefs(p);
            ui.selection_launcher = false;
            ui.selection_border = false;
            ui.object_launcher = false;
            let t = e.scene_tools_mut();
            (t.touch_camera, t.open, t.hidden) = (true, 0b1001, vec![crate::panels::scene_item::ROLL]);
            t.pivot = crate::editor::model3d::Pivot::Midpoint;
            // Simple Mode told not to ask before Studio Mode, its colour sliders red, green and blue
            ui.simple_switch_asks = false;
            ui.simple_rgb = true;
            // a phone's palettes and tools as they were dragged
            (ui.mobile.popup, ui.mobile.tools) = ([410.0, 330.0], 96.5);
            // layers made later left out of the layer comps
            e.set_comps_show_added(!e.comps_show_added());
        });
        s.keep_settings();
        let file = dir.join(FILE);
        assert!(file.exists() && !dir.join("settings.json.saving").exists());
        // a new session (a new launch) on another machine of the same kind
        let back = Session::new();
        back.set_touch_screen(true);
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, e, _| {
            assert_eq!(ui.theme(), ThemeKind::Light);
            assert_eq!((e.prefs().rotation_step, e.prefs().zoom_steps.clone()), (30.0, vec![0.25, 1.0, 5.0]));
            assert_eq!(e.prefs().undo_levels, 12);
            assert_eq!((ui.mobile.popup, ui.mobile.tools), ([410.0, 330.0], 96.5));
            // View › Selection Launcher's tick kept, Text launcher's untouched
            assert!(!ui.selection_launcher && ui.text_launcher);
            // Object Launcher(3)'s, and how the object tool works on 3D layers
            let t = e.scene_tools();
            assert!(!ui.object_launcher && t.touch_camera && !t.snap && t.fixed_ratio);
            assert_eq!((t.open, t.hidden.as_slice()), (0b1001, [crate::panels::scene_item::ROLL].as_slice()));
            assert_eq!(t.pivot, crate::editor::model3d::Pivot::Midpoint);
            // View › Selection Border's tick kept
            assert!(!ui.selection_border);
            assert!(!ui.simple_switch_asks && ui.simple_rgb);
            assert_ne!(
                e.comps_show_added(),
                Editor::new(craftstudiopaint_engine::document::Document::new(8, 8, 72)).comps_show_added()
            );
            // the kept choice beats the touch screen's rule
            assert_eq!(ui.interface_size(), InterfaceSize::Mouse);
            assert_eq!(ui.scaling, Scaling::Large);
            assert_eq!(e.colour().rgb_hex(), 0x123456);
            let c = e.colours();
            assert_eq!((c.sets.len(), c.current, c.history.clone()), (3, 1, vec![0x123456]));
            // the tiles' names kept
            assert_eq!(
                (c.sets[0].tile_name(0), c.sets[0].tile_name(1), c.sets[0].tile_name(2)),
                (Some("Black"), Some("White"), None)
            );
            assert_eq!(c.set().map(|s| (s.name.as_str(), s.colours.clone())), Some(("Mine", vec![0x123456])));
            assert_eq!(e.tools().tool().map(|t| t.name.as_str()), Some("Fill"));
            let rows = crate::panels::property_rows(e);
            let tol = rows.iter().find(|r| r.item == craftstudiopaint_engine::optools::item::TOLERANCE).unwrap();
            assert!(matches!(tol.control, Control::Slider { value, .. } if (value - 42.0).abs() < 1e-3));
            let gap = rows.iter().find(|r| r.item == craftstudiopaint_engine::optools::item::CLOSE_GAP).unwrap();
            assert_eq!(gap.check, Some(false));
            assert_eq!(
                ui.last_new.as_ref().map(|n| (n.width, n.height, n.dpi, n.paper, n.expression)),
                Some((640, 480, 300, false, 1))
            );
            // the unit kept by its name, the lengths shown in it as they were
            assert_eq!(ui.last_new.as_ref().map(|n| (n.unit, n.lengths)), Some((0, Some([5.42, 4.06]))));
            assert_eq!(ui.workspace().column(crate::ui::Side::Left, 1).map(|c| c.width), Some(250.0));
            e.select_tool_named("Pen");
            let g = e.tools().group().unwrap();
            assert_eq!(g.sub_tools[0].name, "My pen");
            assert_eq!(g.sub_tools[0].icon_colour, Some(0x3366CC));
            let defaults = crate::settings::default_set();
            let first = &defaults.tools.iter().find(|t| t.name == "Pen").unwrap().groups[g_index(e)];
            assert_eq!(g.sub_tools.len(), first.sub_tools.len());
            assert!(!g.sub_tools.iter().any(|x| Some(&x.name) == first.sub_tools.last().map(|l| &l.name)));
            // the copy took the pen's changed settings with it, the pen keeps them too
            for i in [0, 1] {
                e.tools_mut().select_sub_tool(i);
                let st = e.settings();
                assert_eq!(st.size_px(), 33.0);
                assert!(st.at_least_one_pixel && st.dual.on);
                assert_eq!(st.dual.mode, craftstudiopaint_engine::subtool::DualMode::Subtract);
                assert!(st.shown.contains(&crate::detail::item::RIBBON));
                assert!(st.ink.opacity_effector.uses(0x10));
                assert!((st.ink.opacity_effector.pressure_min - 0.35).abs() < 1e-4);
                let points = |input| st.ink.opacity_effector.curve(input).points();
                assert_eq!(points(0x10), [(0.0, 0.1), (0.4, 0.7), (1.0, 0.9)]);
                assert_eq!(points(0x20), [(0.0, 0.5), (1.0, 0.0)]);
                assert_eq!(points(0x40), [(0.0, 1.0), (1.0, 0.0)]);
                assert_eq!(st.start_end.target(craftstudiopaint_engine::subtool::target::SIZE), Some(0.2));
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_freeform_gradients_choices_and_output_curve_are_kept_between_launches() {
        use craftstudiopaint_engine::optools::{OpSettings, item};
        let dir = temp("freeform");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        let take = |e: &mut crate::editor::Editor| {
            e.select_tool_named("Gradient");
            e.tools_mut().select_group(1);
            e.tools_mut().select_sub_tool(0);
        };
        let curve = [(0.0, 0.0), (0.25, 0.75), (1.0, 1.0)];
        s.with_ui(|_, e, _| {
            take(e);
            crate::panels::set_property(e, item::BLACK, 1.0);
            if let Some(OpSettings::Fill(f)) = e.tools_mut().op_mut() {
                f.graph = craftstudiopaint_engine::curve::Curve::new(&curve);
            }
        });
        s.keep_settings();
        let back = Session::new();
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|_, e, _| {
            take(e);
            let Some(OpSettings::Fill(f)) = e.tools().op() else { panic!("the freeform gradient") };
            assert_eq!((f.black, f.transparent), (1, 0));
            assert_eq!(f.graph.points(), &curve[..]);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_layer_palettes_display_options_and_two_panes_are_kept_between_launches() {
        // read: the display options and the two panes are kept with the workspace
        use crate::ui::layout::{LayerView, LayerViewLine as L};
        let dir = temp("layer-view");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_touch_screen(false);
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s.with_ui(|ui, e, t| {
            assert_eq!(ui.layer_view, LayerView::default());
            for l in [L::LayerArea, L::Transparent, L::PropertyBar, L::CommandBelow] {
                ui.act(e, t, crate::ui::Action::LayerView(l));
            }
            ui.two_panes_as_kept(120.0);
        });
        s.keep_settings();
        let back = Session::new();
        back.set_touch_screen(false);
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, _, _| {
            let want = LayerView {
                area_only: true,
                transparent: false,
                property_bar: false,
                command_bar: true,
                command_below: true,
            };
            assert_eq!((ui.layer_view, ui.layer_split), (want, Some(120.0)));
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_thumbnails_the_intermediate_colours_and_hidden_palettes_are_kept_between_launches() {
        let dir = temp("hidden");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_touch_screen(false);
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s.with_ui(|ui, e, t| {
            use crate::ui::{Action, Palette};
            ui.act(e, t, Action::ThumbSize(crate::ui::layout::ThumbSize::Largest));
            ui.act(e, t, Action::BlendGrid(crate::colours::BlendGrid::Tiles(15)));
            ui.act(e, t, Action::BlendLines);
            e.set_colour(Rgba::from_rgb_hex(0x336699));
            e.edit_colours(|c, main| {
                c.blend.corners[3] = main.rgb_hex();
                true
            });
            ui.act(e, t, Action::TogglePalette(Palette::IntermediateColour));
            ui.act(e, t, Action::HidePalette(Palette::ColourHistory));
            ui.act(e, t, Action::ApproxGrid(crate::colours::BlendGrid::Divided(20)));
            ui.act(e, t, Action::ApproxLines);
            e.edit_colours(|c, _| {
                c.approx.v_range = 0.62;
                true
            });
        });
        s.keep_settings();
        let back = Session::new();
        back.set_touch_screen(false);
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, e, _| {
            use crate::ui::Palette;
            assert_eq!(ui.thumbs, crate::ui::layout::ThumbSize::Largest);
            let b = &e.colours().blend;
            assert_eq!(
                (b.grid, b.lines, b.corners),
                (crate::colours::BlendGrid::Tiles(15), false, [0xFFFFFF, 0xFF0000, 0xFFFFFF, 0x336699])
            );
            let booth = ui.workspace().column(crate::ui::Side::Left, 1).and_then(|c| c.booths.get(2)).cloned().unwrap();
            assert_eq!(booth.tabs, vec![Palette::ColourSet, Palette::IntermediateColour]);
            assert_eq!(booth.palette(), Some(Palette::IntermediateColour));
            let a = &e.colours().approx;
            assert_eq!(
                (a.grid, a.lines, a.v_range, a.s_range),
                (crate::colours::BlendGrid::Divided(20), false, 0.62, 0.39967)
            );
        });
        // kept before the Approximate Color palette came in as the colour set booth's: the booth still
        // takes its kept palettes back
        fn drop_name(v: &mut Value, name: &str) {
            match v {
                Value::Array(a) => {
                    a.retain(|x| x.as_str() != Some(name));
                    a.iter_mut().for_each(|x| drop_name(x, name));
                }
                Value::Object(o) => o.values_mut().for_each(|x| drop_name(x, name)),
                _ => {}
            }
        }
        let file = dir.join(FILE);
        let mut v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        drop_name(&mut v, "Approximate Color");
        std::fs::write(&file, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
        assert!(!String::from_utf8_lossy(&std::fs::read(&file).unwrap()).contains("Approximate Color"));
        let old = Session::new();
        old.set_touch_screen(false);
        old.set_settings_folder(dir.to_string_lossy().into_owned());
        old.with_ui(|ui, _, _| {
            use crate::ui::Palette;
            let booth = ui.workspace().column(crate::ui::Side::Left, 1).and_then(|c| c.booths.get(2)).cloned().unwrap();
            assert_eq!(booth.tabs, vec![Palette::ColourSet, Palette::IntermediateColour]);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_sub_tool_brought_in_from_a_file_is_chosen_exported_and_kept_between_launches() {
        use craftstudiopaint_engine::subtool::ToolKind;
        let dir = temp("sut");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        // a file of a 33 px pen at 77 % made elsewhere
        let mut pen = craftstudiopaint_engine::subtool::BrushSettings::round(33.0);
        pen.ink.opacity = 77.0;
        let file = crate::sut::write("Elsewhere", ToolKind::Pen, 101, &pen, None);
        // the tool group palette's menu asks the app for a file
        s.with_ui(|ui, e, t| {
            e.select_tool_named("Pen");
            ui.act(e, t, crate::ui::Action::ImportSubTool);
        });
        assert!(s.take_requests().contains(&crate::ui::UiRequest::ImportSubTool));
        assert!(s.import_sub_tool("C:/brushes/Inky.sut".into(), file.clone()));
        s.with_editor(|e| {
            let g = e.tools().group().unwrap();
            // named after the file, at the end of the group, chosen (measured)
            assert_eq!(g.sub_tools.last().unwrap().name, "Inky");
            assert_eq!(g.selected, g.sub_tools.len() - 1);
            assert_eq!((e.settings().size_px(), e.settings().ink.opacity), (33.0, 77.0));
            // its settings are its defaults too (measured)
            assert_eq!(e.tools().sub_tool().initial, e.tools().sub_tool().settings);
        });
        // brought in again (dropped on the window): a free name
        assert!(s.drop_file("Inky.sut".into(), String::new(), file.clone()));
        s.with_editor(|e| assert_eq!(e.tools().sub_tool().name, "Inky 2"));
        // exported: the sub tool in hand's file, named after it
        s.with_ui(|ui, e, t| ui.act(e, t, crate::ui::Action::ExportSubTool));
        assert!(s.take_requests().contains(&crate::ui::UiRequest::ExportSubTool { name: "Inky 2.sut".into() }));
        let out = s.sub_tool_file().unwrap();
        let back = crate::sut::read("Inky 2.sut", &out).unwrap();
        assert_eq!((back.settings.size_px(), back.settings.ink.opacity), (33.0, 77.0));
        // not a sub tool file: refused, the user told
        assert!(!s.import_sub_tool("bad.sut".into(), b"nothing".to_vec()));
        // changed after it came in, then kept
        s.with_editor(|e| e.set_brush_size(40.0));
        s.keep_settings();
        assert!(dir.join("sub tools").read_dir().unwrap().count() == 1, "one file kept for both");
        let again = Session::new();
        again.set_settings_folder(dir.to_string_lossy().into_owned());
        again.with_editor(|e| {
            e.select_tool_named("Pen");
            let g = e.tools().group().unwrap();
            let names: Vec<&str> = g.sub_tools.iter().map(|x| x.name.as_str()).collect();
            assert!(names.ends_with(&["Inky", "Inky 2"]), "{names:?}");
            let inky2 = g.sub_tools.iter().find(|x| x.name == "Inky 2").unwrap();
            assert_eq!(inky2.settings.size_px(), 40.0);
            assert_eq!(inky2.initial.size_px(), 33.0);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_liquify_tools_settings_are_kept_between_launches() {
        use craftstudiopaint_engine::liquify::{Liquify, LiquifyMode};
        let dir = temp("liquify");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        let l = Liquify {
            size: 240.0,
            mode: LiquifyMode::TwirlClockwise,
            strength: 35.0,
            hardness: 80.0,
            anti_alias: false,
            refer_dragged: true,
        };
        s.with_ui(|_, e, _| e.set_liquify(l));
        s.keep_settings();
        let back = Session::new();
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|_, e, _| assert_eq!(e.liquify(), l));
        // a kept size past the range comes back within it
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(10, 10, 72));
        e.set_liquify_json(&json!({ "size": 9000.0, "mode": 99 }));
        assert_eq!((e.liquify().size, e.liquify().mode), (2000.0, LiquifyMode::Push));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn export_presets_are_kept_between_launches() {
        use crate::ui::export_presets::ExportPreset;
        let dir = temp("export-presets");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        let preset = ExportPreset {
            name: "Print".into(),
            kind: crate::ui::FileKind::Psd,
            groups: [true, false, true, false, false, true],
            options: crate::files::ExportOptions {
                background: true,
                size: crate::files::OutputSize::Dpi(350),
                ..crate::files::ExportOptions::default()
            },
        };
        s.with_ui(|ui, _, _| ui.export_presets = vec![preset.clone()]);
        s.keep_settings();
        let back = Session::new();
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, _, _| assert_eq!(ui.export_presets, vec![preset.clone()]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_presets_are_kept_between_launches() {
        use crate::editor::animating::{AnimatedIllustration, AnimationWork};
        use crate::ui::new_presets::{CanvasPreset, NewPresets, WorkPreset};
        let dir = temp("new-presets");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        let mut n = NewCanvas::sized(String::new(), 1000, 500, 300);
        n.illustrated = AnimatedIllustration { on: true, cels: 12, fps: 24 };
        let w = AnimationWork { width: 640, height: 360, blank: [10, 20, 30, 40], fps: 12, ..Default::default() };
        let kept = NewPresets {
            list: vec![CanvasPreset::of("Mine".into(), [true, true, false, false, false, true], &n)],
            ticks: [true, true, false, false, false, false],
            works: vec![WorkPreset::of("Shots".into(), [true, false, true, false, false, false], &w)],
            work_ticks: [true, false, true, false, false, false],
        };
        s.with_ui(|ui, _, _| ui.new_presets = kept.clone());
        s.keep_settings();
        let back = Session::new();
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, _, _| assert_eq!(ui.new_presets, kept.clone()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_export_watermark_its_picture_and_noise_are_kept_between_launches_and_in_presets() {
        use crate::ui::export_presets::{ExportPreset, G_WATERMARK};
        let dir = temp("export-watermark");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        let mut d = craftstudiopaint_engine::document::Document::new(2, 2, 72);
        let id = d.add_layer();
        if let Some(l) = d.layer_mut(id) {
            l.pixels.set_pixel(0, 0, [255, 0, 0, 255]);
        }
        let picture =
            crate::watermark::WatermarkPicture::read("mark.png", crate::files::png_bytes(&d).unwrap()).unwrap();
        let o = crate::files::ExportOptions {
            watermark: crate::watermark::Watermark {
                on: true,
                picture: Some(picture),
                opacity: 40,
                rotation: 12.5,
                scale: (80.0, 90.0),
                position: (0.25, 0.5),
                tiling: true,
                ..Default::default()
            },
            noise: crate::watermark::Noise { on: true, strength: 30 },
            tone_by_scale: true,
            ..crate::files::ExportOptions::default()
        };
        let mut groups = [false; 6];
        groups[G_WATERMARK] = true;
        let preset = ExportPreset { name: "Marked".into(), kind: crate::ui::FileKind::Png, groups, options: o.clone() };
        s.with_ui(|ui, _, _| {
            ui.export_options = o.clone();
            ui.export_presets = vec![preset.clone()];
        });
        s.keep_settings();
        let back = Session::new();
        back.set_settings_folder(dir.to_string_lossy().into_owned());
        back.with_ui(|ui, _, _| {
            assert_eq!(ui.export_options.watermark, o.watermark);
            assert_eq!((ui.export_options.noise, ui.export_options.tone_by_scale), (o.noise, true));
            assert_eq!(ui.export_presets.len(), 1);
            let p = &ui.export_presets[0];
            assert_eq!((&p.options.watermark, p.options.noise), (&o.watermark, o.noise));
            // a preset holding the watermark puts it in
            let applied = p.apply(&crate::files::ExportOptions::default(), (2, 2));
            assert_eq!(applied.watermark, o.watermark);
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn renamed_and_deleted_groups_locks_and_tool_materials_are_kept_between_launches() {
        use crate::ui::Action;
        let dir = temp("groups");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        // the decoration tool: its second group renamed, its third deleted
        let (second, third) = s.with_editor(|e| {
            assert!(e.select_tool_named("Decoration"));
            let names: Vec<String> = e.tools().tool().unwrap().groups.iter().map(|g| g.name.clone()).collect();
            assert!(e.tools_mut().select_group(1) && e.tools_mut().rename_group("Leafy"));
            assert!(e.tools_mut().select_group(2) && e.tools_mut().delete_group());
            (names[1].clone(), names[2].clone())
        });
        // the pencil's first sub tool locked, then changed while in hand
        let size = s.with_editor(|e| {
            assert!(e.select_tool_named("Sketch"));
            assert!(e.tools_mut().select_sub_tool(1) || e.tools().group().unwrap().selected == 1);
            assert!(e.tools_mut().select_sub_tool(0));
            let size = e.settings().size_px();
            assert!(e.tools_mut().lock_sub_tools(&[0], true));
            e.set_brush_size(size * 2.0);
            size
        });
        // registered as a material, then added back
        s.with_ui(|ui, e, t| ui.act(e, t, Action::RegisterToolMaterial));
        s.with_ui(|ui, e, _| {
            assert_eq!(ui.dialog.as_ref().map(|d| d.title()), Some("Material property"));
            ui.set_field_text(e, "My pencil".to_owned());
            ui.field_done(e, true);
        });
        s.with_ui(|ui, e, t| ui.act(e, t, Action::DialogOk));
        s.with_ui(|ui, _, _| {
            assert!(ui.dialog.is_none());
            assert_eq!(ui.tool_materials.len(), 1);
            assert_eq!(ui.tool_materials[0].name, "My pencil");
        });
        // Add tool: the list, nothing chosen (Add greyed: OK keeps it open), the material chosen
        s.with_ui(|ui, e, t| {
            ui.act(e, t, Action::AddTool);
            ui.act(e, t, Action::DialogOk);
            assert!(matches!(&ui.dialog, Some(crate::ui::dialog::Dialog::AddTool(a)) if a.names == ["My pencil"]));
            ui.act(e, t, Action::ToolMaterial(0));
            ui.act(e, t, Action::DialogOk);
        });
        let n = s.with_editor(|e| {
            let g = e.tools().group().unwrap();
            // at the end of the group in hand, chosen, as it was registered (locked settings: the
            // changes made after the lock went in with it)
            assert_eq!(e.tools().sub_tool().name, "My pencil");
            assert_eq!(g.selected, g.sub_tools.len() - 1);
            assert!((e.settings().size_px() / (size * 2.0) - 1.0).abs() < 0.01);
            g.sub_tools.len()
        });
        s.keep_settings();
        let again = Session::new();
        again.set_settings_folder(dir.to_string_lossy().into_owned());
        again.with_editor(|e| {
            assert!(e.select_tool_named("Decoration") || e.tools().tool().unwrap().name == "Decoration");
            let t = e.tools().tool().unwrap();
            let names: Vec<&str> = t.groups.iter().map(|g| g.name.as_str()).collect();
            assert!(names.contains(&"Leafy") && !names.contains(&second.as_str()), "{names:?}");
            assert!(!t.groups.iter().any(|g| g.origin == third), "{names:?}");
            assert_eq!(t.groups.iter().find(|g| g.name == "Leafy").unwrap().origin, second);
            assert!(e.select_tool_named("Sketch"));
            let g = e.tools().group().unwrap();
            assert_eq!(g.sub_tools.len(), n);
            // locked, at its locked settings (chosen again, the changes went)
            let first = &g.sub_tools[0];
            assert!(first.is_locked());
            assert!((first.settings.size_px() / size - 1.0).abs() < 0.01);
            assert_eq!(g.sub_tools.last().unwrap().name, "My pencil");
        });
        again.with_ui(|ui, _, _| assert_eq!(ui.tool_materials.len(), 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sub_tools_added_from_the_defaults_or_made_and_the_modifier_keys_are_kept_between_launches() {
        use craftstudiopaint_engine::subtool::ToolKind;
        let dir = temp("added");
        let _ = std::fs::remove_dir_all(&dir);
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        // the brush's first group: a default of its second group added, and one of one's own
        let (from, n) = s.with_editor(|e| {
            assert!(e.select_tool_named("Brush"));
            let _ = e.tools_mut().select_group(0);
            assert_eq!(e.tools().tool().unwrap().selected, 0);
            let groups = e.tools().default_sub_tools();
            assert!(groups.len() > 1);
            let from = groups[1].1[0].clone();
            assert!(e.tools_mut().add_default_sub_tool(1, 0));
            assert!(e.tools_mut().create_sub_tool("Mine", ToolKind::Eraser, Some(0x123456)));
            e.set_brush_size(77.0);
            let mut p = e.prefs().clone();
            p.modifier_keys.set(None, crate::modkeys::SPACE, crate::modkeys::Process::None);
            e.set_prefs(p);
            (from, e.tools().group().unwrap().sub_tools.len())
        });
        s.keep_settings();
        let again = Session::new();
        again.set_settings_folder(dir.to_string_lossy().into_owned());
        again.with_editor(|e| {
            assert!(e.select_tool_named("Brush") || e.tools().tool().unwrap().name == "Brush");
            assert!(e.tools_mut().select_group(0) || e.tools().tool().unwrap().selected == 0);
            let g = e.tools().group().unwrap();
            assert_eq!(g.sub_tools.len(), n);
            let added = &g.sub_tools[n - 2];
            assert_eq!((added.name.as_str(), added.origin.as_str()), (from.as_str(), from.as_str()));
            let mine = &g.sub_tools[n - 1];
            assert!(mine.is_custom());
            assert_eq!(
                (mine.name.as_str(), mine.settings.kind, mine.icon_colour),
                ("Mine", ToolKind::Eraser, Some(0x123456))
            );
            assert!((mine.settings.size_px() - 77.0).abs() < 0.01, "its changed size kept");
            assert_eq!(e.prefs().modifier_keys.general(crate::modkeys::SPACE), Some(crate::modkeys::Process::None));
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_damaged_or_odd_file_keeps_the_defaults() {
        let dir = temp("odd");
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join(FILE), b"{not json");
        assert!(load(&dir).is_none());
        // what couldn't be read is kept beside, out of the next save's way
        assert_eq!(std::fs::read(dir.join(DAMAGED_FILE)).unwrap(), b"{not json");
        assert!(!dir.join(FILE).exists());
        let _ = std::fs::write(
            dir.join(FILE),
            br#"{"theme": 7, "colour": "zzz", "touch": "yes", "workspace": {"left": [1, 2]}, "tools": {"changed": [{"tool": "Nope"}]}}"#,
        );
        let s = Session::new();
        s.set_settings_folder(dir.to_string_lossy().into_owned());
        s.with_ui(|ui, e, _| {
            assert_eq!(ui.theme(), ThemeKind::Dark);
            assert_eq!(e.colour().rgb_hex(), 0);
            assert_eq!(*ui.workspace(), Workspace::new(LayoutKind::Desktop));
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn tools8_a_selection_sub_tools_interlock_and_start_from_center_are_kept() {
        use craftstudiopaint_engine::optools::{OpSettings, item as op};
        // (the kept choices may have it in hand already)
        let rect = |e: &mut Editor| {
            let here = e.tools().tool().is_some_and(|t| t.name == "Selection area");
            assert!(here || e.select_tool_named("Selection area"));
            e.tools_mut().select_sub_tool(1);
        };
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(64, 64, 72));
        rect(&mut e);
        // the advanced settings' own rows, set as a press sets them
        assert!(panels::set_property(&mut e, op::INTERLOCK, 1.0));
        assert!(panels::set_property(&mut e, op::START_CENTRE, 1.0));
        let kept = tools_json(&mut e, &mut Entries::default());
        let mut f = Editor::new(craftstudiopaint_engine::document::Document::new(64, 64, 72));
        apply_tools(&mut f, &kept, &HashMap::new(), &mut Ahead::default());
        rect(&mut f);
        assert!(matches!(f.tools().op(), Some(OpSettings::Select(s)) if s.interlock && s.start_centre));
    }

    /// Someone who brings in all their brushes has more than a thousand files and hundreds of groups:
    /// each is there again at the next start (one not read would be left out of the settings kept next).
    #[test]
    fn every_sub_tool_file_and_group_brought_in_comes_back_however_many() {
        let dir = temp("many-brought-in");
        let _ = std::fs::remove_dir_all(&dir);
        let folder = dir.join(SUB_TOOL_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        for i in 0..1_050u32 {
            std::fs::write(folder.join(format!("{i:016x}.{}", crate::sut::EXTENSION)), b"kept").unwrap();
        }
        assert_eq!(load_sub_tool_files(&dir).len(), 1_050);
        let _ = std::fs::remove_dir_all(&dir);
        // three hundred groups, each from a tool group file
        let pen = craftstudiopaint_engine::subtool::BrushSettings::round(9.0);
        let one_pen = crate::sut::GroupItem {
            name: "One",
            kind: ToolKind::Pen,
            icon: 101,
            settings: &pen,
            original: None,
            look: Default::default(),
        };
        let files = HashMap::from([("k".to_owned(), Arc::new(crate::sut::write_group(&[one_pen])))]);
        let added: Vec<Value> = (0..300)
            .map(|i| json!({ "tool": "Pen", "group": format!("Brought in {i}"), "file": "k", "subs": [] }))
            .collect();
        let mut e = Editor::new(craftstudiopaint_engine::document::Document::new(64, 64, 72));
        apply_added(&mut e, &Value::Array(added), &files, &mut Ahead::default());
        let back = e.tools().tools.iter().flat_map(|t| &t.groups).filter(|g| g.file.is_some()).count();
        assert_eq!(back, 300);
    }
}
