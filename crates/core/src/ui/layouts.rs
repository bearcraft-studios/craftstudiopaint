//! Which layout the window takes: the one chosen in Preferences, or (Automatic) the one the
//! device's class calls for, found by the size of its screen when the app first starts. The app
//! only says what the device is ([`DeviceFacts`]); the rule and the choice are here. Each layout's
//! palettes are kept as they were left while another one shows.

use serde_json::{Map, Value, json};

use super::Ui;
use super::draw::R;
use super::layout::{self, InterfaceSize, LayoutKind, Palette, Scaling, Workspace};
use crate::editor::Editor;

/// What an app tells of the device it runs on, for the rule.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct DeviceFacts {
    /// The system is ChromeOS.
    pub chrome_os: bool,
    /// The whole screen in pixels (not the app's window).
    pub width: u32,
    pub height: u32,
    /// The screen's own dots an inch, across and down (its real ones, not the display's density
    /// setting).
    pub dpi_x: f32,
    pub dpi_y: f32,
    /// The maker's name and the model's, as the system names them.
    pub brand: String,
    pub model: String,
}

/// What kind of device the app runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceClass {
    Phone,
    Tablet,
    Desktop,
}

/// How much of a narrow window's width the tablet app's desktop layout leaves the canvas when it is
/// first laid out (ours).
pub const CANVAS_SHARE: f32 = 0.38;
/// The shortest side of a tablet's screen, in 160ths of an inch (read: 599 is still a phone).
pub const TABLET_SIDE: f32 = 600.0;

impl DeviceClass {
    /// The rule (read): ChromeOS takes a tablet's interface and a phone that folds open a phone's;
    /// any other device goes by its screen's shorter side, measured by its real dots an inch.
    /// Without a usable size: a tablet (ours).
    pub fn of(d: &DeviceFacts) -> DeviceClass {
        if d.chrome_os {
            return DeviceClass::Tablet;
        }
        if folds(&d.brand, &d.model) {
            return DeviceClass::Phone;
        }
        match short_side(d) {
            Some(side) if side < TABLET_SIDE => DeviceClass::Phone,
            _ => DeviceClass::Tablet,
        }
    }

    fn key(self) -> &'static str {
        match self {
            DeviceClass::Phone => "phone",
            DeviceClass::Tablet => "tablet",
            DeviceClass::Desktop => "desktop",
        }
    }

    fn named(key: &str) -> Option<DeviceClass> {
        [DeviceClass::Phone, DeviceClass::Tablet, DeviceClass::Desktop].into_iter().find(|c| c.key() == key)
    }

    /// The layout such a device gets.
    pub fn layout(self) -> LayoutKind {
        match self {
            DeviceClass::Phone => LayoutKind::Mobile,
            DeviceClass::Tablet => LayoutKind::Tablet,
            DeviceClass::Desktop => LayoutKind::Desktop,
        }
    }
}

/// The screen's shorter side in 160ths of an inch, rounded (none: its size or dots an inch aren't
/// known). One way's dots an inch stand in for the other's when only they are known.
fn short_side(d: &DeviceFacts) -> Option<f32> {
    let known = |v: f32| (v.is_finite() && v > 0.0).then_some(v);
    let (x, y) = (known(d.dpi_x), known(d.dpi_y));
    let (x, y) = (x.or(y)?, y.or(x)?);
    if d.width == 0 || d.height == 0 {
        return None;
    }
    let units = |px: u32, dpi: f32| (px as f32 * 160.0 / dpi).round();
    Some(units(d.width, x).min(units(d.height, y)))
}

/// Phones that fold open, which take a phone's interface whatever their inner screen measures
/// (read: a table of models; here by how their makers number and name them).
fn folds(brand: &str, model: &str) -> bool {
    let (brand, model) = (brand.to_ascii_lowercase(), model.to_ascii_lowercase());
    match brand.as_str() {
        // SM-F7xx close like a clamshell, SM-F9xx open like a book
        "samsung" => model.starts_with("sm-f7") || model.starts_with("sm-f9"),
        "google" => model.contains("fold"),
        "motorola" => model.contains("razr") && model.contains("fold"),
        _ => false,
    }
}

/// The layout as chosen in Preferences.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutChoice {
    /// The one the device's class calls for.
    #[default]
    Automatic,
    Mobile,
    Tablet,
    Desktop,
}

impl LayoutChoice {
    /// The choices in the order the list shows them.
    pub const ALL: [LayoutChoice; 4] =
        [LayoutChoice::Automatic, LayoutChoice::Mobile, LayoutChoice::Tablet, LayoutChoice::Desktop];

    /// Its line in the list.
    pub fn label(self) -> &'static str {
        match self {
            LayoutChoice::Automatic => "Automatic",
            LayoutChoice::Mobile => "Mobile",
            LayoutChoice::Tablet => "Tablet",
            LayoutChoice::Desktop => "Desktop",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            LayoutChoice::Automatic => "automatic",
            LayoutChoice::Mobile => "mobile",
            LayoutChoice::Tablet => "tablet",
            LayoutChoice::Desktop => "desktop",
        }
    }

    /// A kept choice: Automatic for one this version can't read (a newer version's).
    pub(crate) fn kept(v: &Value) -> LayoutChoice {
        let key = v.as_str().unwrap_or_default();
        LayoutChoice::ALL.into_iter().find(|c| c.key() == key).unwrap_or_default()
    }

    /// The layout it shows where Automatic gives `auto`.
    pub fn layout(self, auto: LayoutKind) -> LayoutKind {
        match self {
            LayoutChoice::Automatic => auto,
            LayoutChoice::Mobile => LayoutKind::Mobile,
            LayoutChoice::Tablet => LayoutKind::Tablet,
            LayoutChoice::Desktop => LayoutKind::Desktop,
        }
    }

    /// The choice showing `kind` stands for where Automatic gives `auto`.
    pub fn showing(kind: LayoutKind, auto: LayoutKind) -> LayoutChoice {
        match kind {
            k if k == auto => LayoutChoice::Automatic,
            LayoutKind::Mobile => LayoutChoice::Mobile,
            LayoutKind::Tablet => LayoutChoice::Tablet,
            LayoutKind::Desktop => LayoutChoice::Desktop,
        }
    }
}

/// The layout as the Preferences dialog changes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LayoutPick {
    pub choice: LayoutChoice,
    /// What Automatic gives on this device.
    pub auto: LayoutKind,
    /// The list picked it last (each layout's palettes come back as they were left), not the
    /// desktop's tablet layout check (they go back to how they were at first, as measured).
    pub listed: bool,
    /// The tablet app's dialog: only its desktop layout has mouse sizes to choose.
    pub app: bool,
}

/// The interface's layouts: the one chosen, the device's class and the palettes of the layouts not
/// shown, as they were left.
#[derive(Debug, Default)]
pub(crate) struct Layouts {
    pub(crate) choice: LayoutChoice,
    /// The device's class as found at the first start (none: the app hasn't said what it runs on,
    /// the layout it started the interface in stands in for it).
    class: Option<DeviceClass>,
    start: LayoutKind,
    pub(crate) device: Option<DeviceFacts>,
    aside: Vec<Workspace>,
}

impl Layouts {
    /// As an app starts it in layout `kind`: the desktop app is a desktop whatever its screen.
    pub(crate) fn starting(kind: LayoutKind, desktop: bool) -> Layouts {
        let class = desktop.then_some(DeviceClass::Desktop);
        let auto = class.map_or(kind, DeviceClass::layout);
        Layouts { choice: LayoutChoice::showing(kind, auto), class, start: kind, ..Layouts::default() }
    }

    /// The layout Automatic gives on this device.
    pub(crate) fn auto(&self) -> LayoutKind {
        self.class.map_or(self.start, DeviceClass::layout)
    }

    pub(crate) fn forget_palettes(&mut self) {
        self.aside.clear();
    }
}

impl LayoutPick {
    /// Whether the touch sizes are in use with the touch option at `size` and layout `kind` (the
    /// tablet app's tablet layout has no other, the phone layout none anywhere).
    pub fn touch_sized(&self, kind: LayoutKind, size: InterfaceSize) -> bool {
        size == InterfaceSize::Touch || (self.app && kind == LayoutKind::Tablet) || kind == LayoutKind::Mobile
    }
}

impl Ui {
    /// What the device is: at the first start its class is found by the rule and kept, and an
    /// Automatic layout follows it.
    pub fn set_device(&mut self, e: &mut Editor, d: DeviceFacts) {
        self.layouts.device = Some(d);
        if self.layouts.class.is_none() {
            self.find_class();
            // a phone starts in the light interface (measured on a phone; the tablet's dark); the
            // kept settings, read after, put back one chosen since
            if self.layouts.class == Some(DeviceClass::Phone) {
                self.theme = super::theme::ThemeKind::Light;
            }
            self.follow_choice(e);
        }
    }

    fn find_class(&mut self) {
        if self.desktop {
            return;
        }
        if let Some(d) = &self.layouts.device {
            let class = DeviceClass::of(d);
            log::info!(
                "the device is a {} by the layout's rule (its screen's shorter side {})",
                class.key(),
                short_side(d).map_or("unknown".to_owned(), |s| format!("{s} of 160 an inch"))
            );
            self.layouts.class = Some(class);
        }
    }

    /// Layout `kind` as it is laid out at first. On the tablet app the desktop's folds its dock, then
    /// its tool group, where the window is too narrow to leave the canvas room beside them (ours).
    pub(crate) fn first_workspace(&self, kind: LayoutKind) -> Workspace {
        let mut w = Workspace::for_app(kind, self.size, self.desktop);
        if !w.app || kind != LayoutKind::Desktop || !self.has_window() {
            return w;
        }
        let zoom = if w.size == InterfaceSize::Touch { self.scaling.factor() } else { 1.0 };
        let across = (self.window.0 - self.insets[0] - self.insets[2]) / (self.app_density * zoom);
        let area = R::new(0.0, 0.0, across.max(1.0), 1000.0);
        for p in [Palette::Layer, Palette::ToolGroup] {
            if layout::frame(&w, area, false, false).canvas.w >= CANVAS_SHARE * area.w {
                break;
            }
            if let Some((side, c, ..)) = w.find(p)
                && let Some(col) = w.column_mut(side, c)
            {
                col.collapsed = true;
            }
        }
        w
    }

    /// Shows the layout the choice gives.
    fn follow_choice(&mut self, e: &mut Editor) {
        let kind = self.layouts.choice.layout(self.layouts.auto());
        self.switch_layout(e, kind, true);
    }

    /// Chooses layout `choice` (Automatic looks at the device afresh).
    pub(crate) fn choose_layout(&mut self, choice: LayoutChoice) {
        if choice == LayoutChoice::Automatic && self.layouts.choice != choice {
            self.find_class();
        }
        self.layouts.choice = choice;
    }

    /// The layout as the Preferences dialog opens with it.
    pub(crate) fn layout_pick(&self) -> LayoutPick {
        LayoutPick { choice: self.layouts.choice, auto: self.layouts.auto(), listed: true, app: !self.desktop }
    }

    /// The layout, the interface's sizes and its scaling as Preferences' OK leaves them. On the
    /// desktop a new size or scaling lays the palettes out afresh (measured: their layout resets). On
    /// the tablet app (ours) the scaling moves nothing, and the mouse sizes, the desktop layout's
    /// alone, lay only that one's palettes out afresh.
    pub(crate) fn choose_interface(&mut self, e: &mut Editor, pick: LayoutPick, size: InterfaceSize, scaling: Scaling) {
        self.choose_layout(pick.choice);
        let kind = pick.choice.layout(self.layouts.auto());
        let (resized, rescaled) = (size != self.size, scaling != self.scaling);
        (self.size, self.scaling) = (size, scaling);
        if self.desktop && (resized || rescaled) {
            self.layouts.forget_palettes();
            self.work = Workspace::for_app(kind, size, true);
            self.lay_out_again(e);
            return;
        }
        if resized {
            self.layouts.aside.retain(|w| w.kind != LayoutKind::Desktop);
            if self.work.kind == LayoutKind::Desktop {
                self.work = self.first_workspace(LayoutKind::Desktop);
            }
        }
        self.switch_layout(e, kind, pick.listed);
        if resized || rescaled {
            self.relay_keeping_view(e);
        }
    }

    /// Another layout shown: its palettes as they were last left (`as_left`; laid out as at first when
    /// it hasn't been shown yet, or without `as_left`), the one shown before put aside with its own,
    /// the canvas keeping its zoom and its middle (measured: switching to the tablet interface doesn't
    /// fit the canvas again).
    pub(crate) fn switch_layout(&mut self, e: &mut Editor, kind: LayoutKind, as_left: bool) {
        if kind == self.work.kind {
            return;
        }
        let aside = &mut self.layouts.aside;
        let left = aside.iter().position(|w| w.kind == kind).map(|i| aside.remove(i)).filter(|_| as_left);
        let next = left.unwrap_or_else(|| self.first_workspace(kind));
        let before = std::mem::replace(&mut self.work, next);
        log::info!("the {} layout shown, {:?} before", layout_key(kind), before.kind);
        self.layouts.aside.push(before);
        // before the app has a window there is no view to keep
        if self.has_window() { self.relay_keeping_view(e) } else { self.bump() }
    }
}

/// A layout's name in the kept settings.
pub(crate) fn layout_key(kind: LayoutKind) -> &'static str {
    match kind {
        LayoutKind::Mobile => "mobile",
        LayoutKind::Tablet => "tablet",
        LayoutKind::Desktop => "desktop",
    }
}

/// Every layout, in the order the kept settings are read.
const KINDS: [LayoutKind; 3] = [LayoutKind::Desktop, LayoutKind::Tablet, LayoutKind::Mobile];

pub(crate) fn layout_named(key: &str) -> Option<LayoutKind> {
    KINDS.into_iter().find(|k| layout_key(*k) == key)
}

/// Writes the layout chosen, the device's class and every layout's palettes into the kept settings `m`
/// ("layout" and "workspace" the shown one's, as versions before there was a choice read them).
pub(crate) fn keep(ui: &Ui, m: &mut Map<String, Value>) {
    m.insert("layout".into(), json!(layout_key(ui.work.kind)));
    m.insert("layoutChoice".into(), json!(ui.layouts.choice.key()));
    if let Some(c) = ui.layouts.class {
        m.insert("deviceClass".into(), json!(c.key()));
    }
    m.insert("workspace".into(), crate::settings::workspace_json(&ui.work));
    if !ui.layouts.aside.is_empty() {
        let aside: Map<String, Value> = ui
            .layouts
            .aside
            .iter()
            .map(|w| (layout_key(w.kind).to_owned(), crate::settings::workspace_json(w)))
            .collect();
        m.insert("otherWorkspaces".into(), Value::Object(aside));
    }
}

/// Puts the kept layout back, its interface sizes already in `ui`: the choice (kept before there was
/// one: what its layout stands for), the device's class as first found and every layout's palettes.
pub(crate) fn put_back(ui: &mut Ui, v: &Value) {
    if !ui.desktop
        && let Some(c) = v.get("deviceClass").and_then(Value::as_str).and_then(DeviceClass::named)
    {
        ui.layouts.class = Some(c);
    }
    let auto = ui.layouts.auto();
    let shown = v.get("layout").and_then(Value::as_str).and_then(layout_named);
    ui.layouts.choice = match (v.get("layoutChoice"), shown) {
        (Some(c), _) => LayoutChoice::kept(c),
        (None, Some(kind)) => LayoutChoice::showing(kind, auto),
        (None, None) => ui.layouts.choice,
    };
    let kind = ui.layouts.choice.layout(auto);
    let palettes = |w: LayoutKind| {
        let aside = v.get("otherWorkspaces").and_then(|o| o.get(layout_key(w)));
        // (kept without saying whose they are: the shown layout's)
        if shown.unwrap_or(kind) == w { v.get("workspace").or(aside) } else { aside }
    };
    ui.layouts.aside.clear();
    for w in KINDS {
        let kept = palettes(w);
        if w != kind && kept.is_none() {
            continue;
        }
        let mut work = Workspace::for_app(w, ui.size, ui.desktop);
        if let Some(p) = kept {
            crate::settings::apply_workspace(&mut work, p);
        }
        if w == kind { ui.work = work } else { ui.layouts.aside.push(work) }
    }
}
