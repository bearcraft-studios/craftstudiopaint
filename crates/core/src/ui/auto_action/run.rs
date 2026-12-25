//! Recording what is done into an auto action, and playing it again.
//!
//! What is recorded: the commands of [`RECORDED`] whichever way they are run (a menu, a palette's button,
//! a bar, a key), with what their settings box was closed with; and what is seen to have changed since: a
//! layer chosen, its name, opacity and blending, the tool in hand, a layer moved by hand (read: of the
//! tools' own work the moving of layers alone is recorded). Which other commands the reference takes isn't
//! known: GUESS, every one of ours that works on the picture at once.
//!
//! Playing runs the commands that are ticked in order, from the chosen one or from the first; one whose
//! settings are to be shown opens its box and waits. All of it is one undo step. GUESS (the manual doesn't
//! say): a command that can't be done, or a box called off, stops it there, what was done before staying.

use serde_json::{Map, Value, json};

use super::{AutoDo, BLEND, BORDER, CHOOSE, LAYER_COLOUR, MOVE, OPACITY, Step};
use crate::commands::Command;
use crate::editor::Editor;
use crate::layers::LayerAction;
use crate::prefs::LengthUnit;
use crate::touch::Touches;
use crate::ui::adjust::{self, AdjustDialog, AdjustKind};
use crate::ui::dialog::Dialog;
use crate::ui::hits::Action;
use crate::ui::{Ui, bar_tools, build, menus};
use craftstudiopaint_engine::document::{Layer, LayerBlend, LayerId};
use craftstudiopaint_engine::selection::BorderPlace;

/// The commands a recording takes, by their buttons' keys.
pub(super) const RECORDED: &[&str] = &[
    // Edit
    "clear",
    "clearOutside",
    "fill",
    "cut",
    "copy",
    "paste",
    "pasteShown",
    "flipLayerHorizontal",
    "flipLayerVertical",
    "toDrawingColour",
    "brightnessToOpacity",
    "outlineSelection",
    "linesTones",
    "canvasClockwise",
    "canvasHalf",
    "canvasAnticlockwise",
    "canvasFlipHorizontal",
    "canvasFlipVertical",
    "canvasSize",
    "imageResolution",
    "crop",
    "alignTop",
    "alignBottom",
    "alignLeft",
    "alignRight",
    "alignVerticalCentres",
    "alignHorizontalCentres",
    "distributeTop",
    "distributeBottom",
    "distributeLeft",
    "distributeRight",
    "distributeVerticalCentres",
    "distributeHorizontalCentres",
    "spaceDown",
    "spaceAcross",
    "alignToObjects",
    "alignToCanvas",
    "alignToSelection",
    "alignToGuide",
    "alignToAuto",
    // its corrections, and Filter
    "toneCurve",
    "brightnessContrast",
    "hueSaturation",
    "levelCorrection",
    "posterize",
    "reverseGradient",
    "colourBalance",
    "binarize",
    "gradientMap",
    "colourMatch",
    "gaussianBlur",
    "blur",
    "blurStrong",
    "motionBlur",
    "radialBlur",
    "lineWidth",
    "panorama",
    "curvedSurface",
    "fishEye",
    "geometricDistortion",
    "pinch",
    "polarCoordinates",
    "ripple",
    "twirl",
    "wave",
    "zigZag",
    "mosaic",
    "perlinNoise",
    "sharpen",
    "sharpenMore",
    "unsharpMask",
    // Layer
    "newBrightnessContrast",
    "newHueSaturation",
    "newPosterize",
    "newReverseGradient",
    "newLevelCorrection",
    "newToneCurve",
    "newColourBalance",
    "newBinarize",
    "newGradientMap",
    "newRasterLayer",
    "newVectorLayer",
    "newLayerFolder",
    "newGradientLayer",
    "newFillLayer",
    "newToneLayer",
    "duplicateLayer",
    "deleteLayer",
    "mergeDown",
    "mergeVisible",
    "mergeVisibleNew",
    "mergeSelected",
    "flatten",
    "transferDown",
    "rasterize",
    "convertLayer",
    "groupLayer",
    "ungroupLayer",
    "deleteEmptyLayers",
    "deleteHiddenLayers",
    "hideDrafts",
    "layerMask",
    "applyMask",
    "maskOutside",
    "maskSelection",
    "editMask",
    "maskOnOff",
    "showMaskArea",
    "maskLink",
    "referenceLayer",
    "draftLayer",
    "clipBelow",
    "lockLayer",
    "lockAlpha",
    "showLayerSwitch",
    "paletteInFolder",
    "paletteOnCanvas",
    "layerName",
    "layerAbove",
    "layerBelow",
    "layerTop",
    "layerUp",
    "layerDown",
    "layerBottom",
    LAYER_COLOUR,
    BORDER,
    // Select
    "selectAll",
    "deselect",
    "reselect",
    "invertSelection",
    "expandSelection",
    "shrinkSelection",
    "blurBorder",
    "selectVectorsOverlapping",
    "selectVectorsWithin",
    "selectionFromLayer",
    "selectionAddLayer",
    "selectionRemoveLayer",
    "selectionIntersectLayer",
    "toSelectionLayer",
    "selectionLayerToSelection",
];

/// Which dialog one is.
type Kind = std::mem::Discriminant<Dialog>;

fn kind(d: &Option<Dialog>) -> Option<Kind> {
    d.as_ref().map(std::mem::discriminant)
}

/// A recording under way.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Recording {
    /// The auto action recorded into, and where among its commands the next goes.
    pub action: usize,
    pub at: usize,
    /// How many commands it took.
    taken: usize,
    seen: Seen,
    /// The command whose settings box is open.
    opened: Option<(&'static str, Kind)>,
}

/// An auto action being played, a command's settings box open (or none yet).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playing {
    name: String,
    steps: Vec<Step>,
    next: usize,
    /// The settings box it waits for, and whether that was closed with OK.
    waits: Option<Kind>,
    answered: bool,
}

/// What a recording compares: the chosen layer, the tool in hand, and the undo steps' and the moves' counts.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    layer: LayerId,
    name: String,
    opacity: f32,
    blend: Option<LayerBlend>,
    tool: Option<&'static str>,
    done: usize,
    /// The newest layer.
    newest: LayerId,
    moves: u32,
}

impl Seen {
    fn of(ui: &Ui, e: &Editor) -> Seen {
        let l = e.document().layer(e.layer());
        Seen {
            layer: e.layer(),
            name: l.map(|l| l.name.clone()).unwrap_or_default(),
            opacity: l.map_or(0.0, |l| l.opacity),
            blend: l.map(|l| l.blend),
            tool: bar_tools::hand_key(ui, e),
            done: e.history_done(),
            newest: e.document().all().iter().map(|l| l.id).max().unwrap_or(0),
            moves: e.moves().0,
        }
    }
}

/// What a played command came to.
enum Did {
    Done,
    /// Its settings box is open.
    Waits,
    /// It can't be done here (told by itself already, when true).
    Cannot(bool),
}

/// What the command kept as `key` runs (none: another kind of command, or an unknown one).
pub(super) fn action_of(key: &str) -> Option<Action> {
    match key {
        LAYER_COLOUR => Some(Action::Layer(LayerAction::LayerColour)),
        BORDER => Some(Action::Layer(LayerAction::Border)),
        _ => {
            let key = RECORDED.iter().find(|k| **k == key)?;
            build::button_named(key).map(|b| b.1)
        }
    }
}

/// The key `a` is recorded under (none: it isn't).
fn key_of(a: Action) -> Option<&'static str> {
    match a {
        Action::Layer(LayerAction::LayerColour) => Some(LAYER_COLOUR),
        Action::Layer(LayerAction::Border) => Some(BORDER),
        // (looked for among the menus' lines' buttons, which takes a while: none of these has one)
        Action::Nothing | Action::DialogOk | Action::DialogCancel | Action::Auto(_) => None,
        _ => build::button_key(a).and_then(|k| RECORDED.iter().find(|r| **r == k)).copied(),
    }
}

/// A command that switches something of the chosen layer on or off: how that is now. Such a one is kept
/// with what it set, and played again sets that.
fn switch(l: &Layer, key: &str) -> Option<bool> {
    Some(match key {
        "draftLayer" => l.draft,
        "clipBelow" => l.clip,
        "referenceLayer" => l.reference,
        "lockLayer" => l.locked,
        "lockAlpha" => l.lock_alpha,
        "showLayerSwitch" => l.visible,
        "layerMask" => l.mask.is_some(),
        LAYER_COLOUR => l.colour.on,
        BORDER => l.border.on,
        _ => return None,
    })
}

fn switched(e: &Editor, key: &str) -> Option<bool> {
    e.document().layer(e.layer()).and_then(|l| switch(l, key))
}

/// Whether `a` can be run now: its menu line isn't greyed, else its button.
fn can(ui: &Ui, e: &Editor, a: Action) -> bool {
    fn line(items: &[menus::Item], a: Action) -> Option<bool> {
        items.iter().find_map(|i| if i.action == Some(a) { Some(i.enabled) } else { line(&i.sub, a) })
    }
    let titles = menus::TITLES.len() as u8;
    let of_menu = (0..titles).find_map(|m| line(&build::menu_items(ui, e, m), a));
    of_menu.unwrap_or(true) && build::command_enabled(ui, e, a)
}

fn unit_name(u: LengthUnit) -> &'static str {
    match u {
        LengthUnit::Px => "px",
        LengthUnit::Mm => "mm",
    }
}

fn unit_named(v: &Value) -> LengthUnit {
    if v.get("unit").and_then(Value::as_str) == Some("mm") { LengthUnit::Mm } else { LengthUnit::Px }
}

fn number(v: &Value, k: &str) -> Option<f32> {
    v.get(k).and_then(Value::as_f64).map(|n| n as f32).filter(|n| n.is_finite())
}

fn truth(v: &Value, k: &str, into: &mut bool) {
    if let Some(b) = v.get(k).and_then(Value::as_bool) {
        *into = b;
    }
}

/// What settings box `d` is set to, as a command keeps it (null: a question, or one we keep nothing of).
fn settings_of(d: &Dialog) -> Value {
    match d {
        Dialog::Selection(c) => {
            json!({ "width": c.width, "unit": unit_name(c.unit), "round": c.round, "edge": c.at_edge })
        }
        Dialog::BlurBorder(w, unit, _) => json!({ "width": w, "unit": unit_name(*unit) }),
        Dialog::Outline(o) => {
            let place = BorderPlace::ALL.iter().position(|p| *p == o.place).unwrap_or(1);
            json!({ "width": o.width, "place": place, "round": o.round, "smooth": o.smooth, "edge": o.at_edge })
        }
        Dialog::LayerName(n) => json!({ "name": n }),
        Dialog::CanvasSize(c) => json!({ "width": c.width, "height": c.height, "anchor": c.anchor }),
        // (kept as the share of the picture's size, for another picture)
        Dialog::Resolution(r) => json!({
            "scale": f64::from(r.width) / f64::from(r.from.0.max(1)),
            "dpi": r.dpi, "keepPixels": r.keep_pixels, "interp": interp_place(r.interp),
        }),
        Dialog::Adjust(a) if a.tool.is_none() => {
            let mut m = Map::new();
            m.insert("values".into(), json!(a.values));
            m.insert("check".into(), json!(a.check));
            m.insert("lists".into(), json!(a.options));
            if a.seed != 0 {
                m.insert("seed".into(), json!(a.seed));
            }
            if let Some((x, y)) = a.centre {
                m.insert("centre".into(), json!([x, y]));
            }
            if let crate::editor::Change::Correction(c) = a.change()
                && detailed(a.kind)
            {
                m.insert("correction".into(), crate::files::correction_json(&c));
            }
            Value::Object(m)
        }
        _ => Value::Null,
    }
}

/// The corrections whose settings are more than numbers: kept as a correction layer's are.
fn detailed(kind: AdjustKind) -> bool {
    matches!(kind, AdjustKind::Levels | AdjustKind::ToneCurve | AdjustKind::ColourBalance | AdjustKind::GradientMap)
}

const INTERPS: [craftstudiopaint_engine::transform::Interp; 4] = {
    use craftstudiopaint_engine::transform::Interp;
    [Interp::Bilinear, Interp::Nearest, Interp::Bicubic, Interp::Average]
};

fn interp_place(i: craftstudiopaint_engine::transform::Interp) -> usize {
    INTERPS.iter().position(|x| *x == i).unwrap_or(0)
}

/// Sets box `d` to the settings `v` kept with a command, as far as they can be read.
fn set_settings(d: &mut Dialog, v: &Value) {
    match d {
        Dialog::Selection(c) => {
            if let Some(w) = number(v, "width") {
                (c.width, c.unit) = (w.max(0.0), unit_named(v));
            }
            truth(v, "round", &mut c.round);
            truth(v, "edge", &mut c.at_edge);
        }
        Dialog::BlurBorder(w, unit, _) => {
            if let Some(n) = number(v, "width") {
                (*w, *unit) = (n.max(0.0), unit_named(v));
            }
        }
        Dialog::Outline(o) => {
            if let Some(w) = number(v, "width") {
                o.width = w.max(1.0);
            }
            if let Some(p) = number(v, "place").and_then(|n| BorderPlace::ALL.get(n as usize)) {
                o.place = *p;
            }
            truth(v, "round", &mut o.round);
            truth(v, "smooth", &mut o.smooth);
            truth(v, "edge", &mut o.at_edge);
        }
        Dialog::LayerName(n) => {
            if let Some(s) = v.get("name").and_then(Value::as_str) {
                s.clone_into(n);
            }
        }
        Dialog::CanvasSize(c) => {
            let size = |k: &str, was: u32| number(v, k).filter(|n| *n >= 1.0).map_or(was, |n| n as u32);
            (c.width, c.height) = (size("width", c.width), size("height", c.height));
            if let Some(a) = number(v, "anchor").filter(|a| (0.0..9.0).contains(a)) {
                c.anchor = a as u8;
            }
        }
        Dialog::Resolution(r) => {
            truth(v, "keepPixels", &mut r.keep_pixels);
            if let Some(dpi) = number(v, "dpi").filter(|n| *n >= 1.0) {
                r.dpi = dpi as u32;
            }
            if let Some(k) = v.get("scale").and_then(Value::as_f64).filter(|k| k.is_finite() && *k > 0.0) {
                let part = |n: u32| (f64::from(n) * k).round().clamp(1.0, f64::from(u32::MAX)) as u32;
                (r.width, r.height) = (part(r.from.0), part(r.from.1));
            }
            if let Some(i) = number(v, "interp").and_then(|n| INTERPS.get(n as usize)) {
                r.interp = *i;
            }
        }
        Dialog::Adjust(a) if a.tool.is_none() => set_adjust(a, v),
        _ => {}
    }
}

fn set_adjust(a: &mut AdjustDialog, v: &Value) {
    let list = |k: &str| v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    for ((slot, n), x) in a.values.iter_mut().zip(adjust::numbers(a.kind)).zip(list("values")) {
        if let Some(x) = x.as_f64().filter(|x| x.is_finite()) {
            *slot = (x as f32).clamp(n.min, n.max);
        }
    }
    truth(v, "check", &mut a.check);
    let lists = adjust::options(a.kind);
    for (i, (slot, x)) in a.options.iter_mut().zip(list("lists")).enumerate() {
        // (Color Match's is its picture's place among those the box shows)
        let most = match a.kind {
            AdjustKind::ColorMatch if i == 0 => a.sources.as_ref().map_or(0, |s| s.pictures.len()),
            _ => lists.get(i).map_or(0, |l| l.1.len()),
        };
        if let Some(n) = x.as_u64().and_then(|n| usize::try_from(n).ok()).filter(|n| *n < most) {
            *slot = n;
        }
    }
    if let Some(n) = v.get("seed").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()) {
        a.seed = n;
    }
    if let [x, y] = list("centre")
        && let (Some(x), Some(y)) = (x.as_f64(), y.as_f64())
    {
        a.centre = Some((x as f32, y as f32));
    }
    let kept = v.get("correction").filter(|_| detailed(a.kind)).and_then(crate::files::correction_from);
    if let Some(c) = kept {
        let of = AdjustDialog::from_correction(&c, a.at);
        if of.kind == a.kind {
            (a.levels, a.curves, a.balance) = (of.levels, of.curves, of.balance);
            (a.map, a.node, a.node_kinds, a.check) = (of.map, of.node, of.node_kinds, of.check);
        }
    }
}

/// The correction or filter the command kept as `key` is.
fn adjust_kind(key: &str) -> Option<AdjustKind> {
    match action_of(key)? {
        Action::Adjust(k) | Action::NewCorrection(k) => Some(k),
        _ => None,
    }
}

/// Whether the command has a settings box (or a question) of its own, so that it can be asked to show it.
pub(super) fn has_box(s: &Step) -> bool {
    s.dialog
        || matches!(
            s.key.as_str(),
            "expandSelection"
                | "shrinkSelection"
                | "blurBorder"
                | "outlineSelection"
                | "layerName"
                | "canvasSize"
                | "imageResolution"
                | "linesTones"
                | "convertLayer"
        )
        || adjust_kind(&s.key).is_some_and(AdjustKind::has_dialog)
}

fn plain(label: &str) -> String {
    crate::ui::tips::plain(label.trim().trim_end_matches(':'))
}

fn shown_number(n: f64) -> String {
    let s = format!("{n:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".to_owned() } else { s.to_owned() }
}

/// The settings kept with a command, each a name and its value, as the palette lists them.
pub(super) fn words(s: &Step) -> Vec<(String, String)> {
    let v = &s.with;
    let mut out: Vec<(String, String)> = Vec::new();
    let mut say = |name: &str, value: String| out.push((name.to_owned(), value));
    let on = |b: bool| if b { "On" } else { "Off" }.to_owned();
    let num = |k: &str| v.get(k).and_then(Value::as_f64);
    let flag = |k: &str| v.get(k).and_then(Value::as_bool);
    let unit = || v.get("unit").and_then(Value::as_str).unwrap_or("px");
    let name = || v.get("name").and_then(Value::as_str);
    if let Some(kind) = adjust_kind(&s.key) {
        let list = |k: &str| v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        // (the gradient map's one number is where the node worked on stands)
        if !detailed(kind) {
            for (n, x) in adjust::numbers(kind).iter().zip(list("values")) {
                say(&plain(n.label), shown_number(x.as_f64().unwrap_or(0.0)));
            }
            for (l, x) in adjust::options(kind).iter().zip(list("lists")) {
                if let Some(o) = x.as_u64().and_then(|n| l.1.get(n as usize)) {
                    say(&plain(l.0), plain(o));
                }
            }
        }
        if let (Some((label, _)), Some(b)) = (adjust::check(kind), flag("check")) {
            say(&plain(label), on(b));
        }
        return out;
    }
    match s.key.as_str() {
        OPACITY => say("Opacity", format!("{} %", shown_number(num("opacity").unwrap_or(100.0)))),
        BLEND => {
            let b = LayerBlend::from_code(v.get("blend").and_then(Value::as_i64).unwrap_or(0) as i32);
            say("Blending mode", b.name().to_owned());
        }
        MOVE => {
            for (label, k) in [("Horizontal", "x"), ("Vertical", "y")] {
                say(label, format!("{} {}", shown_number(num(k).unwrap_or(0.0)), unit()));
            }
        }
        CHOOSE | "layerName" => {
            if let Some(n) = name() {
                say("Layer name", n.to_owned());
            }
        }
        "canvasSize" => {
            for (label, k) in [("Width", "width"), ("Height", "height")] {
                if let Some(n) = num(k) {
                    say(label, format!("{} px", shown_number(n)));
                }
            }
        }
        "imageResolution" => {
            if let Some(n) = num("scale") {
                say("Scale", shown_number(n));
            }
            if let Some(n) = num("dpi") {
                say("Resolution", format!("{} dpi", shown_number(n)));
            }
        }
        _ => {
            if let Some(n) = num("width") {
                say("Width", format!("{} {}", shown_number(n), unit()));
            }
            if let Some(b) = flag("round") {
                say("Rounded corners", on(b));
            }
            if let Some(b) = flag("on") {
                say("Setting", on(b));
            }
        }
    }
    out
}

impl Ui {
    // ---- recording ----

    /// Record pressed: recording into the chosen auto action starts, or ends.
    pub(super) fn auto_record(&mut self, e: &mut Editor) {
        if self.auto.recording.is_some() {
            self.auto_watch(e);
            self.auto.recording = None;
            e.mark_settings_changed();
            return;
        }
        // (a text being typed, a transform under way: kept first, they aren't of the recording)
        e.settle();
        let Some((action, at)) = self.auto.recording_place() else { return };
        if let Some(a) = self.auto.set_mut().actions.get_mut(action) {
            a.open = true;
        }
        let seen = Seen::of(self, e);
        self.auto.recording = Some(Recording { action, at, taken: 0, seen, opened: None });
    }

    /// Before `a` is run: the key it will be recorded under, when it is recorded and can be run.
    pub(crate) fn auto_before(&mut self, e: &Editor, a: Action) -> Option<&'static str> {
        self.auto.recording.as_ref()?;
        self.auto_watch(e);
        if self.dialog.is_some() {
            return None;
        }
        key_of(a).filter(|_| can(self, e, a))
    }

    /// `key` was run: recorded, or once the settings box it opened is closed with OK.
    pub(crate) fn auto_after(&mut self, e: &Editor, a: Action, key: Option<&'static str>) {
        if self.auto.recording.is_none() {
            return;
        }
        if let Some(key) = key {
            if let Some(Dialog::Working(w)) = &mut self.dialog {
                w.step = Some(Step::new(key, Value::Null));
                return;
            }
            match &self.dialog {
                None => {
                    let with = switched(e, key).map_or(Value::Null, |on| json!({ "on": on }));
                    self.auto_push(Step::new(key, with), false);
                    self.auto_see(e);
                }
                // (it told why it did nothing)
                Some(Dialog::Message(_)) => {}
                Some(d) => {
                    let opened = Some((key, std::mem::discriminant(d)));
                    if let Some(r) = self.auto.recording.as_mut() {
                        r.opened = opened;
                    }
                }
            }
        } else if matches!(a, Action::Cmd(Command::Undo | Command::Redo)) {
            self.auto_see(e);
        }
    }

    /// The command being recorded as its box stands, taken as OK is pressed.
    fn auto_boxed(&mut self) -> Option<Step> {
        let (key, _) = self.auto.recording.as_ref()?.opened.filter(|o| kind(&self.dialog) == Some(o.1))?;
        let with = settings_of(self.dialog.as_ref()?);
        Some(Step { dialog: true, ..Step::new(key, with) })
    }

    /// A dialog's OK, for what is recorded or played too.
    pub(crate) fn dialog_ok(&mut self, e: &mut Editor) {
        let (was, step) = (kind(&self.dialog), self.auto_boxed());
        self.dialog_ok_now(e);
        let now = kind(&self.dialog);
        if now == was {
            return;
        }
        // worked out first: recorded, or played on from, once it is kept
        if let Some(Dialog::Working(w)) = &mut self.dialog {
            w.step = step;
            if let Some(p) = self.auto.playing.as_mut().filter(|p| p.waits == was) {
                p.waits = now;
            }
            return;
        }
        if let (Some(step), Some(r)) = (step, self.auto.recording.as_mut()) {
            r.opened = None;
            // (told instead: it wasn't done)
            if !matches!(self.dialog, Some(Dialog::Message(_))) {
                self.auto_push(step, false);
                self.auto_see(e);
            }
        }
        if let Some(p) = self.auto.playing.as_mut().filter(|p| p.waits == was) {
            p.answered = true;
        }
    }

    /// A change that was worked out after its OK is kept: `step` is what is recorded of it.
    pub(crate) fn auto_worked(&mut self, e: &Editor, step: Option<Step>) {
        if let (Some(step), Some(r)) = (step, self.auto.recording.as_mut()) {
            r.opened = None;
            self.auto_push(step, false);
            self.auto_see(e);
        }
        if let Some(p) = self.auto.playing.as_mut().filter(|p| p.waits.is_some()) {
            p.answered = true;
        }
    }

    /// A dialog called off, for what is recorded or played too: playing ends there.
    pub(crate) fn close_dialog(&mut self, e: &mut Editor) {
        self.close_dialog_now(e);
        if self.dialog.is_none() {
            if let Some(r) = self.auto.recording.as_mut() {
                r.opened = None;
            }
            if self.auto.playing.as_ref().is_some_and(|p| p.waits.is_some()) {
                self.auto_finish(e);
            }
        }
    }

    /// What changed since it was last looked at is recorded: the layer chosen, its name, opacity and
    /// blending, the tool, a layer moved.
    pub(crate) fn auto_watch(&mut self, e: &Editor) {
        let Some(r) = self.auto.recording.as_ref() else { return };
        // (a box showing its change on the canvas isn't done yet)
        if self.dialog.is_some() || e.previewing() || e.transforming() {
            return;
        }
        let was = r.seen.clone();
        let now = Seen::of(self, e);
        if now == was {
            return;
        }
        let undone = now.done < was.done;
        if !undone {
            if now.tool != was.tool
                && let Some(key) = now.tool
            {
                self.auto_push(Step::new(key, Value::Null), true);
            }
            // (a layer just made is chosen by its making; the paper has no name of its own)
            if now.layer != was.layer && now.layer <= was.newest && now.blend.is_some() {
                self.auto_push(Step::new(CHOOSE, json!({ "name": now.name })), true);
            }
            if now.moves != was.moves {
                let (_, x, y) = e.moves();
                self.auto_push(Step::new(MOVE, json!({ "x": x, "y": y, "unit": "px" })), false);
            }
            if now.layer == was.layer {
                if now.name != was.name {
                    let step = Step { dialog: true, ..Step::new("layerName", json!({ "name": now.name })) };
                    self.auto_push(step, false);
                }
                if now.opacity != was.opacity {
                    let percent = (f64::from(now.opacity) * 1000.0).round() / 10.0;
                    self.auto_push(Step::new(OPACITY, json!({ "opacity": percent })), true);
                }
                if now.blend != was.blend
                    && let Some(b) = now.blend
                {
                    self.auto_push(Step::new(BLEND, json!({ "blend": b.code() })), true);
                }
            }
        }
        if let Some(r) = self.auto.recording.as_mut() {
            r.seen = now;
        }
    }

    fn auto_see(&mut self, e: &Editor) {
        let now = Seen::of(self, e);
        if let Some(r) = self.auto.recording.as_mut() {
            r.seen = now;
        }
    }

    /// `step` recorded; with `instead`, in place of one of its kind just recorded (a slider dragged, a tool
    /// or a layer chosen after another).
    fn auto_push(&mut self, step: Step, instead: bool) {
        let Some(mut r) = self.auto.recording.take() else { return };
        if let Some(a) = self.auto.set_mut().actions.get_mut(r.action) {
            r.at = r.at.min(a.steps.len());
            let tool = |s: &Step| crate::ui::bar_tools::button(&s.key).is_some();
            let last = r.at.checked_sub(1).filter(|_| r.taken > 0).and_then(|i| a.steps.get_mut(i));
            match last {
                Some(l) if instead && (l.key == step.key || (tool(l) && tool(&step))) => *l = step,
                _ => {
                    a.steps.insert(r.at, step);
                    r.at += 1;
                    r.taken += 1;
                }
            }
            self.auto.recording = Some(r);
        }
        self.bump();
    }

    // ---- playing ----

    /// Plays auto action `action` of set `set`, from its command `from` on.
    pub(crate) fn auto_play(&mut self, e: &mut Editor, t: &mut Touches, set: usize, action: usize, from: usize) {
        if self.auto.recording.is_some() || self.auto.playing.is_some() || self.dialog.is_some() {
            return;
        }
        let Some(a) = self.auto.sets.get(set).and_then(|s| s.actions.get(action)) else { return };
        let steps: Vec<Step> = a.steps.iter().skip(from).filter(|s| s.on).cloned().collect();
        if steps.is_empty() {
            return;
        }
        let name = a.name.clone();
        e.settle();
        e.run_begin();
        self.auto.playing = Some(Playing { name, steps, next: 0, waits: None, answered: false });
        self.auto_go(e, t);
    }

    /// Runs the commands left until one waits, one can't be done or none is left.
    fn auto_go(&mut self, e: &mut Editor, t: &mut Touches) {
        while let Some(p) = self.auto.playing.as_mut() {
            let Some(step) = p.steps.get(p.next).cloned() else { break };
            p.next += 1;
            match self.auto_step(e, t, &step) {
                Did::Done => {}
                Did::Waits => {
                    let open = kind(&self.dialog);
                    if let Some(p) = self.auto.playing.as_mut() {
                        (p.waits, p.answered) = (open, false);
                    }
                    return;
                }
                Did::Cannot(told) => {
                    let name = super::title(self, e, &step.key);
                    let of = self.auto.playing.as_ref().map(|p| p.name.clone()).unwrap_or_default();
                    self.auto_finish(e);
                    if !told {
                        self.tell(format!("“{name}” can't be done here. “{of}” stopped at it."));
                    }
                    return;
                }
            }
        }
        self.auto_finish(e);
    }

    /// Playing ends: what it did is one undo step.
    fn auto_finish(&mut self, e: &mut Editor) {
        if let Some(p) = self.auto.playing.take() {
            e.run_end(&p.name);
            self.bump();
        }
    }

    /// The settings box waited for was closed: playing goes on (or ends, when something else came up).
    pub(crate) fn auto_resume(&mut self, e: &mut Editor, t: &mut Touches) {
        let Some(p) = self.auto.playing.as_mut().filter(|p| p.waits.is_some()) else { return };
        let answered = p.answered;
        if self.dialog.is_none() && answered {
            p.waits = None;
            self.auto_go(e, t);
        } else if self.dialog.is_none() || answered {
            self.auto_finish(e);
        }
    }

    fn auto_step(&mut self, e: &mut Editor, t: &mut Touches, s: &Step) -> Did {
        let done = |ok: bool| if ok { Did::Done } else { Did::Cannot(false) };
        let v = &s.with;
        match s.key.as_str() {
            OPACITY => {
                let ok = e.document().layer(e.layer()).is_some();
                e.set_layer_opacity(number(v, "opacity").unwrap_or(100.0) / 100.0);
                return done(ok);
            }
            BLEND => {
                let b = LayerBlend::from_code(v.get("blend").and_then(Value::as_i64).unwrap_or(0) as i32);
                // (through is a folder's alone)
                let ok = |l: &Layer| !l.selection && (b != LayerBlend::Through || l.is_folder());
                let ok = e.document().layer(e.layer()).is_some_and(ok);
                if ok {
                    e.set_layer_blend(b);
                }
                return done(ok);
            }
            CHOOSE => {
                // GUESS: of several with the name, the topmost
                let name = v.get("name").and_then(Value::as_str).unwrap_or("");
                let id = e.document().all().iter().rev().find(|l| l.name == name).map(|l| l.id);
                return done(id.is_some_and(|id| id == e.layer() || e.select_layer(id)));
            }
            MOVE => {
                let dpi = e.document().dpi as f32;
                let px = |k: &str| unit_named(v).to_px(number(v, k).unwrap_or(0.0), dpi).round() as i32;
                let (x, y) = (px("x"), px("y"));
                return done(e.move_layer_by(x, y));
            }
            key if bar_tools::button(key).is_some() => {
                let there = bar_tools::there(e, key);
                if there {
                    self.take_bar_tool(e, t, key);
                }
                return done(there);
            }
            _ => {}
        }
        let Some(a) = action_of(&s.key) else { return Did::Cannot(false) };
        // a switch that stands as it was recorded stays
        let want = v.get("on").and_then(Value::as_bool);
        if want.is_some() && switched(e, &s.key) == want {
            return Did::Done;
        }
        // GUESS: a layer already at the top (or the bottom) is where the command puts it, not a failure
        if let Action::Layer(to @ (LayerAction::OrderTop | LayerAction::OrderBottom)) = a
            && e.document().place(e.layer()).is_some()
            && !e.can_order(to == LayerAction::OrderTop)
        {
            return Did::Done;
        }
        if !can(self, e, a) {
            return Did::Cannot(false);
        }
        // the app's own copy: the system's clipboard answers later than the next command runs
        if matches!(a, Action::Paste | Action::PasteShown) {
            return done(e.paste(a == Action::PasteShown));
        }
        self.act_now(e, t, a);
        let Some(d) = self.dialog.as_mut() else { return Did::Done };
        match d {
            Dialog::Message(_) => return Did::Cannot(true),
            Dialog::Working(_) => return Did::Waits,
            _ => {}
        }
        set_settings(d, v);
        self.line_tone_sync(e);
        self.adjust_preview(e);
        if s.ask {
            if let Some((id, _)) = self.field.clone() {
                let text = self.field_text(e, id);
                self.field = Some((id, text));
                self.field_selected.clone_from(&self.field);
            }
            return Did::Waits;
        }
        self.field = None;
        self.dialog_ok_now(e);
        match &self.dialog {
            None => {
                self.line_tone_sync(e);
                Did::Done
            }
            Some(Dialog::Message(_)) => Did::Cannot(true),
            Some(Dialog::Working(_)) => Did::Waits,
            Some(_) => {
                self.close_dialog_now(e);
                self.line_tone_sync(e);
                Did::Cannot(false)
            }
        }
    }

    /// Whether `a` works while a recording goes on: its own stop, and what changes nothing it stands on.
    pub(super) fn auto_free(&self, a: AutoDo) -> bool {
        self.auto.recording.is_none()
            || matches!(a, AutoDo::Record | AutoDo::Buttons | AutoDo::SettingBar | AutoDo::CommandBar | AutoDo::Export)
    }
}
