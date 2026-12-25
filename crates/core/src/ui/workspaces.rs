//! Window › Workspace: the palettes' layout registered under a name with the command bar's buttons and
//! the units, loaded again, managed, and kept in files of its own (`.craftworkspace`) that open on
//! another device. What a load brings beside the palettes is chosen in Workspace import settings.
//!
//! A workspace file is JSON: `craftWorkspace` (its version, 1), `name`, `layout` (the layout it is of),
//! `palettes` (as the kept settings hold them), `commandBar` (its groups of buttons; null: as at first),
//! `lengthUnit` and `textUnit` (their places in the preferences' lists). `.spws` files are read too, as
//! far as `super::spws` can.

use serde_json::{Value, json};

use super::adjust::{button, checkbox};
use super::draw::{Align, Out, R};
use super::hits::{Action, FieldId, Hit, ToggleId};
use super::layout::{LayoutKind, Palette, TEXT, Workspace};
use super::layouts::{LayoutChoice, layout_key, layout_named};
use super::theme::Theme;
use super::{Ui, UiRequest, dialog};
use crate::editor::Editor;
use crate::prefs::{LengthUnit, Prefs, TextUnit};

/// A workspace file's extension.
pub const EXTENSION: &str = "craftworkspace";
/// The largest workspace file taken (the apps read no larger).
pub const MAX_FILE: usize = 4 * 1024 * 1024;
const VERSION: u64 = 1;
/// The most workspaces registered, letters in a name, and columns at a side of one brought in.
const MOST: usize = 64;
const NAME: usize = 64;
const COLUMNS: usize = 32;

/// The shipped workspaces the menu lists after the registered ones.
pub const STOCK: [&str; 2] = ["Illustration", "Comic"];

/// One of the menu's workspaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    /// A registered one, by its place in the list.
    Own(u8),
    /// A shipped one ([`STOCK`]).
    Stock(u8),
}

/// A workspace: the palettes' layout and what comes with it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Saved {
    pub name: String,
    pub kind: LayoutKind,
    pub palettes: Value,
    /// The command bar's groups (none: as at first); left alone where a workspace holds none.
    pub bar: Option<Option<Vec<Vec<String>>>>,
    pub units: (LengthUnit, TextUnit),
}

/// Workspace import settings: what a load brings, and whether it asks first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImportChoice {
    pub bar: bool,
    pub units: bool,
    pub ask: bool,
}

impl Default for ImportChoice {
    /// Everything, asked each time (GUESS).
    fn default() -> ImportChoice {
        ImportChoice { bar: true, units: true, ask: true }
    }
}

/// The registered workspaces, the one loaded last (the menu ticks it) and the import settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Workspaces {
    pub list: Vec<Saved>,
    pub current: Option<Which>,
    pub import: ImportChoice,
}

/// What the Workspace menu shows of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MenuNames {
    pub own: Vec<String>,
    pub current: Option<Which>,
}

impl MenuNames {
    /// The name of the workspace loaded last (Reload names it).
    pub fn current_name(&self) -> Option<&str> {
        match self.current? {
            Which::Own(i) => self.own.get(usize::from(i)).map(String::as_str),
            Which::Stock(i) => STOCK.get(usize::from(i)).copied(),
        }
    }
}

/// The dialogs of the Workspace menu.
#[derive(Clone, Debug, PartialEq)]
pub enum WorkspaceDialog {
    /// Register Workspace: the name typed; `asked` once OK was pressed on a name already there (a
    /// second OK registers over it).
    Register { name: String, asked: bool },
    /// Workspace import settings; `load`: the workspace waiting for its OK (none: from the menu).
    Import { choice: ImportChoice, load: Option<Which> },
    /// Manage Workspace: each workspace's name and its place in the list as it opened.
    Manage { rows: Vec<(String, u8)>, chosen: usize },
}

/// The import settings' ticks (`ToggleId::Workspace`).
pub const TICK_BAR: u8 = 0;
pub const TICK_UNITS: u8 = 1;
pub const TICK_ASK: u8 = 2;

const MANAGE_ROW: f32 = 28.0;
const MANAGE_ROWS: usize = 9;

impl WorkspaceDialog {
    pub fn title(&self) -> &'static str {
        match self {
            WorkspaceDialog::Register { .. } => "Register Workspace",
            WorkspaceDialog::Import { .. } => "Workspace import settings",
            WorkspaceDialog::Manage { .. } => "Manage Workspace",
        }
    }

    /// The dialog's size (ours: not measured).
    pub fn size(&self) -> (f32, f32) {
        match self {
            WorkspaceDialog::Register { .. } => (374.0, 116.0),
            WorkspaceDialog::Import { .. } => (374.0, 200.0),
            WorkspaceDialog::Manage { .. } => (374.0, 24.0 + 24.0 + MANAGE_ROW * MANAGE_ROWS as f32),
        }
    }

    pub fn field(&self) -> String {
        match self {
            WorkspaceDialog::Register { name, .. } => name.clone(),
            WorkspaceDialog::Import { .. } => String::new(),
            WorkspaceDialog::Manage { rows, chosen } => rows.get(*chosen).map_or(String::new(), |r| r.0.clone()),
        }
    }

    pub fn set_field(&mut self, text: &str) {
        let typed = tidy(text);
        match self {
            WorkspaceDialog::Register { name, asked } => {
                *asked &= *name == typed;
                *name = typed;
            }
            WorkspaceDialog::Import { .. } => {}
            // (a name another one has, or none, isn't taken)
            WorkspaceDialog::Manage { rows, chosen } => {
                if !typed.is_empty()
                    && !rows.iter().any(|r| r.0 == typed)
                    && let Some(r) = rows.get_mut(*chosen)
                {
                    r.0 = typed;
                }
            }
        }
    }

    pub fn toggle(&mut self, k: u8) {
        if let WorkspaceDialog::Import { choice: c, .. } = self {
            match k {
                TICK_BAR => c.bar = !c.bar,
                TICK_UNITS => c.units = !c.units,
                TICK_ASK => c.ask = !c.ask,
                _ => {}
            }
        }
    }

    /// Row `i` of Manage Workspace chosen.
    pub fn choose(&mut self, i: u8) {
        if let WorkspaceDialog::Manage { rows, chosen } = self
            && usize::from(i) < rows.len()
        {
            *chosen = usize::from(i);
        }
    }

    /// The chosen row taken away.
    pub fn delete(&mut self) {
        if let WorkspaceDialog::Manage { rows, chosen } = self
            && *chosen < rows.len()
        {
            rows.remove(*chosen);
            *chosen = (*chosen).min(rows.len().saturating_sub(1));
        }
    }

    pub(super) fn draw(&self, out: &mut Out, r: R, th: &Theme, field: Option<FieldId>) {
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.header);
        let (title, rest) = r.split_top(24.0);
        out.system_words(title, self.title(), TEXT, th.text_dim, Align::Centre);
        let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
        out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
        out.hit(close, Hit::Act(Action::DialogCancel));
        out.rect(R::new(rest.x + 5.3, rest.y, rest.w - 10.6, rest.h - 5.3), th.bar);
        let right = |k: f32| R::new(r.right() - 96.0, rest.y + 12.0 + k * 30.0, 80.0, 24.0);
        let words = |out: &mut Out, x: f32, y: f32, w: f32, t: &str| {
            out.text(R::new(r.x + x, rest.y + y, w, 20.0), t, TEXT, th.text, Align::Left);
        };
        let typed = |out: &mut Out, f: R, name: &str| {
            out.rect(f, th.button_rim);
            out.rect(f.inset(1.0 / 1.5), th.field);
            if field != Some(FieldId::DialogName) {
                out.text(R::new(f.x + 4.0, f.y, f.w - 8.0, f.h), name.to_owned(), TEXT, th.text, Align::Left);
            }
            out.hit(f, Hit::Field(FieldId::DialogName));
        };
        match self {
            WorkspaceDialog::Register { name, asked } => {
                words(out, 18.0, 14.0, 46.0, "Name:");
                typed(out, R::new(r.x + 66.0, rest.y + 12.0, 200.0, 24.0), name);
                if *asked {
                    words(out, 18.0, 52.0, 250.0, "There is one of this name: OK replaces it.");
                }
                button(out, right(0.0), "OK", (!name.is_empty()).then_some(Action::DialogOk), true, th);
                button(out, right(1.0), "Cancel", Some(Action::DialogCancel), false, th);
            }
            WorkspaceDialog::Import { choice, .. } => {
                words(out, 18.0, 10.0, 240.0, "Import settings");
                let (x, y) = (r.x + 28.0, rest.y + 40.0);
                let mut tick = |k: u8, row: f32, on: bool, label: &str| {
                    checkbox(out, x, y + row * 26.0, on, label, ToggleId::Workspace(k), th);
                };
                tick(TICK_BAR, 0.0, choice.bar, "Command bar layout");
                tick(TICK_UNITS, 1.0, choice.units, "Preferences -> Unit settings");
                tick(TICK_ASK, 3.0, choice.ask, "Always check when loading workspace");
                button(out, right(0.0), "OK", Some(Action::DialogOk), true, th);
                button(out, right(1.0), "Cancel", Some(Action::DialogCancel), false, th);
            }
            WorkspaceDialog::Manage { rows, chosen } => {
                let list = R::new(r.x + 16.0, rest.y + 10.0, 250.0, MANAGE_ROW * MANAGE_ROWS as f32);
                out.rect(list, th.list);
                out.clip(list);
                // a list longer than its room keeps the chosen one in the middle (ours)
                let from = chosen.saturating_sub(MANAGE_ROWS / 2).min(rows.len().saturating_sub(MANAGE_ROWS));
                for (k, (i, (name, _))) in rows.iter().enumerate().skip(from).take(MANAGE_ROWS).enumerate() {
                    let row = R::new(list.x, list.y + k as f32 * MANAGE_ROW, list.w, MANAGE_ROW - 1.0);
                    if i == *chosen {
                        out.rect(row, th.chosen_row);
                    }
                    out.hit(row, Hit::WorkspaceRow(i as u8));
                    if i == *chosen && field == Some(FieldId::DialogName) {
                        typed(out, R::new(row.x + 3.0, row.y + 2.0, row.w - 6.0, row.h - 4.0), name);
                    } else {
                        let at = R::new(row.x + 7.0, row.y, row.w - 14.0, row.h);
                        out.text(at, name.clone(), TEXT, th.text, Align::Left);
                    }
                }
                out.unclip();
                let some = !rows.is_empty();
                button(out, right(0.0), "OK", Some(Action::DialogOk), true, th);
                button(out, right(1.0), "Cancel", Some(Action::DialogCancel), false, th);
                button(out, right(2.5), "Delete", some.then_some(Action::WorkspaceDelete), false, th);
                button(out, right(3.5), "Rename", some.then_some(Action::WorkspaceRename), false, th);
            }
        }
    }
}

/// `name` in one line, no longer than is kept.
fn tidy(name: &str) -> String {
    let kept: String = name.chars().filter(|c| !c.is_control()).collect();
    kept.trim().chars().take(NAME).collect::<String>().trim_end().to_owned()
}

impl Saved {
    fn to_json(&self) -> Value {
        let mut v = json!({
            "craftWorkspace": VERSION,
            "name": self.name,
            "layout": layout_key(self.kind),
            "palettes": self.palettes,
            "lengthUnit": self.units.0.index(),
            "textUnit": self.units.1.index(),
        });
        if let (Some(bar), Some(m)) = (&self.bar, v.as_object_mut()) {
            m.insert("commandBar".into(), json!(bar));
        }
        v
    }

    /// The workspace in `v`; none when it isn't one or its palettes can't be laid out here.
    fn of(v: &Value) -> Option<Saved> {
        if v.get("craftWorkspace").and_then(Value::as_u64) != Some(VERSION) {
            return None;
        }
        let palettes = v.get("palettes")?;
        let tree = palettes.get("tree").and_then(Value::as_u64) == Some(u64::from(super::docking::TREE));
        let side = |k: &str| palettes.get(k).and_then(Value::as_array).is_some_and(|c| c.len() <= COLUMNS);
        if !tree || !side("left") || !side("right") {
            return None;
        }
        let unit = |k: &str| v.get(k).and_then(Value::as_u64).map_or(0, |u| u.min(9) as usize);
        Some(Saved {
            name: tidy(v.get("name").and_then(Value::as_str).unwrap_or_default()),
            kind: v.get("layout").and_then(Value::as_str).and_then(layout_named)?,
            palettes: palettes.clone(),
            // (read as the preferences read theirs: what can't be is as at first)
            bar: v.get("commandBar").map(|b| Prefs::from_json(&json!({ "commandBar": b })).command_bar),
            units: (LengthUnit::from_index(unit("lengthUnit")), TextUnit::from_index(unit("textUnit"))),
        })
    }
}

/// Workspace file `name` read, or why not.
fn read(name: &str, bytes: &[u8]) -> Result<Saved, String> {
    if bytes.len() > MAX_FILE {
        return Err(format!("{name} is larger than a workspace file can be."));
    }
    if crate::clip::sqlite::is_database(bytes) {
        let f = super::spws::read(bytes).ok_or_else(|| format!("{name} is not a workspace file that can be read."))?;
        // (the units' numbers: 0 px, 2 mm, 5 pt and 6 Q, GUESS; another one is as at first)
        let length = if f.units.0 == 2 { LengthUnit::Mm } else { LengthUnit::Px };
        let text = if f.units.1 == 6 { TextUnit::Q } else { TextUnit::Pt };
        let own = tidy(&f.name);
        return Ok(Saved {
            name: if own.is_empty() { tidy(name.rsplit_once('.').map_or(name, |(stem, _)| stem)) } else { own },
            kind: LayoutKind::Desktop,
            palettes: f.palettes,
            bar: None,
            units: (length, text),
        });
    }
    let v: Value =
        serde_json::from_slice(bytes).map_err(|_| format!("{name} is not a workspace file that can be read."))?;
    let mut s = Saved::of(&v).ok_or_else(|| match v.get("craftWorkspace") {
        Some(_) => format!("{name} is broken, or a newer version made it: it can't be read."),
        None => format!("{name} is not a workspace file that can be read."),
    })?;
    if s.name.is_empty() {
        s.name = tidy(name.rsplit_once('.').map_or(name, |(stem, _)| stem));
    }
    Ok(s)
}

/// Whether file `name` is a workspace file, by its name.
pub(crate) fn is_workspace_file(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(&format!(".{EXTENSION}")) || lower.ends_with(".spws")
}

/// Shipped workspace `i` (their columns from left to right with their widths, booths and the
/// booths' heights as read, the desktop's and the tablet's; which side Illustration's columns stand on is
/// a GUESS). The palettes the app lacks are left out, the material palettes behind the strip.
fn stock(i: u8, kind: LayoutKind, desktop: bool) -> Option<Saved> {
    use Palette as P;
    let size = |d: f32, t: f32| if desktop { d } else { t / 2.125 };
    let booth = |tabs: &[P], more: &[P], height: Option<f32>| -> Value {
        let names = |v: &[P]| v.iter().map(|p| p.name()).collect::<Vec<_>>();
        json!({ "tabs": names(tabs), "all": names(&[tabs, more].concat()), "front": 0, "height": height })
    };
    let column = |width: f32, booths: Vec<Value>| json!({ "width": width, "strip": true, "booths": booths });
    let materials: Vec<P> = (0..super::layout::MATERIAL_PALETTES.len() as u8).map(P::Material).collect();
    let strip = json!({ "width": size(40.0, 92.0), "collapsed": true, "strip": true, "booths": [] });
    let colours = [P::ColourWheel, P::ColourSet, P::ColourSlider];
    let mixed = [P::IntermediateColour, P::ApproximateColour, P::ColourHistory];
    let looks = [P::Navigator, P::SubView, P::Information, P::LayerComps];
    let layers = [P::Layer, P::History, P::AutoAction];
    let (left, right, units) = match i {
        0 => (
            vec![
                column(
                    size(188.0, 388.0),
                    vec![
                        booth(&looks, &[], Some(size(189.0, 399.0))),
                        booth(
                            &[P::LayerProperty, P::QuickAccess, P::LayerSearch, P::AlignDistribute],
                            &[],
                            Some(size(134.0, 364.0)),
                        ),
                        booth(&layers, &[], None),
                        booth(&[], &materials, None),
                    ],
                ),
                column(
                    size(188.0, 414.0),
                    vec![
                        booth(&colours, &mixed, Some(size(188.0, 399.0))),
                        booth(&[P::Tool], &[], Some(size(136.0, 364.0))),
                        booth(&[P::ToolGroup, P::ToolSettings, P::BrushSize], &[], None),
                        booth(&[P::ToolSlider], &[], Some(size(129.0, 300.0))),
                    ],
                ),
            ],
            vec![strip],
            (LengthUnit::Px, TextUnit::Pt),
        ),
        1 => (
            vec![
                column(
                    size(71.0, 149.0),
                    vec![booth(&[P::Tool], &[], None), booth(&[P::ToolSlider], &[], Some(size(344.0, 551.0)))],
                ),
                column(
                    size(202.0, 402.0),
                    vec![
                        booth(&[P::ToolGroup, P::QuickAccess], &[], None),
                        booth(&[P::ToolSettings, P::BrushSize], &[], Some(size(387.0, 794.0))),
                    ],
                ),
            ],
            vec![
                strip,
                column(
                    size(188.0, 388.0),
                    vec![
                        booth(&[], &[&colours[..], &mixed[..]].concat(), Some(180.0)),
                        booth(&looks, &[], Some(176.0)),
                        booth(&[P::LayerProperty, P::AlignDistribute], &[], Some(177.0)),
                        booth(&layers, &[], None),
                        booth(&[], &materials, None),
                    ],
                ),
            ],
            // (which numbers stand for mm and Q: GUESS)
            (LengthUnit::Mm, TextUnit::Q),
        ),
        _ => return None,
    };
    Some(Saved {
        name: STOCK.get(usize::from(i))?.to_string(),
        // (the phone's own layout holds no columns: the desktop's then)
        kind: if kind == LayoutKind::Mobile { LayoutKind::Desktop } else { kind },
        palettes: json!({ "tree": super::docking::TREE, "left": left, "right": right }),
        bar: None,
        units,
    })
}

impl Workspaces {
    pub(crate) fn names(&self) -> MenuNames {
        MenuNames { own: self.list.iter().map(|s| s.name.clone()).collect(), current: self.current }
    }

    /// `s` registered: in the place of the one with its name when `over`, else its name made its own.
    /// None when no more fit.
    fn add(&mut self, mut s: Saved, over: bool) -> Option<Which> {
        if over && let Some(i) = self.list.iter().position(|o| o.name == s.name) {
            *self.list.get_mut(i)? = s;
            return Some(Which::Own(i as u8));
        }
        if self.list.len() >= MOST {
            return None;
        }
        let base = s.name.clone();
        s.name = std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base} {n}")))
            .find(|n| !self.list.iter().any(|o| o.name == *n))?;
        self.list.push(s);
        Some(Which::Own((self.list.len() - 1) as u8))
    }
}

impl Ui {
    /// The workspace as it stands, named `name`.
    fn workspace_now(&self, e: &Editor, name: &str) -> Saved {
        let p = e.prefs();
        Saved {
            name: name.to_owned(),
            kind: self.work.kind,
            palettes: crate::settings::workspace_json(&self.work),
            bar: Some(p.command_bar.clone()),
            units: (p.length_unit, p.text_unit),
        }
    }

    /// The Workspace menu's and dialogs' presses.
    pub(super) fn workspace_action(&mut self, e: &mut Editor, a: Action) {
        let show = |ui: &mut Ui, d: WorkspaceDialog| ui.dialog = Some(dialog::Dialog::Workspace(d));
        match a {
            Action::WorkspaceRegister => {
                let taken = &self.workspaces.list;
                let name = (1..).map(|n| format!("Workspace {n}")).find(|n| !taken.iter().any(|s| s.name == *n));
                let name = name.unwrap_or_default();
                show(self, WorkspaceDialog::Register { name: name.clone(), asked: false });
                self.field = Some((FieldId::DialogName, name));
                self.field_selected.clone_from(&self.field);
            }
            Action::WorkspaceManage => {
                let rows = self.workspaces.list.iter().enumerate().map(|(i, s)| (s.name.clone(), i as u8)).collect();
                let chosen = match self.workspaces.current {
                    Some(Which::Own(i)) => usize::from(i),
                    _ => 0,
                };
                show(self, WorkspaceDialog::Manage { rows, chosen });
            }
            Action::WorkspaceImportSettings => {
                show(self, WorkspaceDialog::Import { choice: self.workspaces.import, load: None });
            }
            Action::WorkspaceReload => {
                if let Some(w) = self.workspaces.current {
                    self.ask_or_load(e, w);
                }
            }
            Action::WorkspaceLoad(w) => self.ask_or_load(e, w),
            Action::WorkspaceImport => self.requests.push(UiRequest::ImportWorkspace),
            Action::WorkspaceExport => {
                let names = self.workspaces.names();
                let name = names.current_name().unwrap_or("Workspace");
                self.requests.push(UiRequest::ExportWorkspace { name: format!("{name}.{EXTENSION}") });
            }
            Action::WorkspaceDelete => {
                if let Some(dialog::Dialog::Workspace(d)) = self.dialog.as_mut() {
                    d.delete();
                }
            }
            Action::WorkspaceRename => {
                if let Some(dialog::Dialog::Workspace(d)) = self.dialog.as_ref() {
                    self.field = Some((FieldId::DialogName, d.field()));
                    self.field_selected.clone_from(&self.field);
                }
            }
            _ => {}
        }
    }

    /// `w` loaded, Workspace import settings asked first while they say so.
    fn ask_or_load(&mut self, e: &mut Editor, w: Which) {
        if self.workspaces.import.ask {
            let choice = self.workspaces.import;
            self.dialog = Some(dialog::Dialog::Workspace(WorkspaceDialog::Import { choice, load: Some(w) }));
        } else {
            self.load_workspace(e, w);
        }
    }

    /// A Workspace dialog's OK.
    pub(super) fn workspace_ok(&mut self, e: &mut Editor, d: WorkspaceDialog) {
        match d {
            WorkspaceDialog::Register { name, asked } => {
                let there = self.workspaces.list.iter().any(|s| s.name == name);
                if name.is_empty() || (there && !asked) {
                    let asked = there;
                    self.dialog = Some(dialog::Dialog::Workspace(WorkspaceDialog::Register { name, asked }));
                    return;
                }
                let now = self.workspace_now(e, &name);
                match self.workspaces.add(now, true) {
                    Some(w) => self.workspaces.current = Some(w),
                    None => self.tell(format!("{MOST} workspaces are registered: delete one first.")),
                }
            }
            WorkspaceDialog::Import { choice, load } => {
                self.workspaces.import = choice;
                if let Some(w) = load {
                    self.load_workspace(e, w);
                }
            }
            WorkspaceDialog::Manage { rows, .. } => {
                let old = std::mem::take(&mut self.workspaces.list);
                let was = self.workspaces.current;
                let place = |i: u8| rows.iter().position(|r| r.1 == i).map(|k| Which::Own(k as u8));
                self.workspaces.current = match was {
                    Some(Which::Own(i)) => place(i),
                    w => w,
                };
                self.workspaces.list = rows
                    .iter()
                    .filter_map(|(name, i)| Some(Saved { name: name.clone(), ..old.get(usize::from(*i))?.clone() }))
                    .collect();
            }
        }
        self.bump();
        e.mark_settings_changed();
    }

    /// Workspace `w` shown: its layout with its palettes, and what the import settings bring with it.
    /// Its floating windows are brought into this window (it may come from a larger screen).
    fn load_workspace(&mut self, e: &mut Editor, w: Which) {
        let s = match w {
            Which::Own(i) => self.workspaces.list.get(usize::from(i)).cloned(),
            Which::Stock(i) => stock(i, self.work.kind, self.desktop),
        };
        let Some(s) = s else { return };
        self.choose_layout(LayoutChoice::showing(s.kind, self.layouts.auto()));
        self.switch_layout(e, s.kind, true);
        let mut work = Workspace::for_app(s.kind, self.size, self.desktop);
        crate::settings::apply_workspace(&mut work, &s.palettes);
        for f in &mut work.floats {
            f.x = f.x.min(self.area.w - f.w).max(0.0);
            f.y = f.y.min(self.area.h - f.h).max(0.0);
        }
        self.work = work;
        let import = self.workspaces.import;
        let mut p = e.prefs().clone();
        if import.units {
            (p.length_unit, p.text_unit) = s.units;
        }
        if let Some(bar) = s.bar.filter(|_| import.bar) {
            p.command_bar = bar;
        }
        if p != *e.prefs() {
            e.set_prefs(p);
        }
        self.workspaces.current = Some(w);
        if self.has_window() {
            self.relay_keeping_view(e)
        } else {
            self.bump()
        }
        e.mark_settings_changed();
    }

    /// Workspace file `name` brought in: registered under its name and loaded. False (the user told
    /// why) when it can't be.
    pub(crate) fn import_workspace(&mut self, e: &mut Editor, name: &str, bytes: &[u8]) -> bool {
        match read(name, bytes) {
            Ok(s) => match self.workspaces.add(s, false) {
                Some(w) => {
                    self.ask_or_load(e, w);
                    self.bump();
                    e.mark_settings_changed();
                    true
                }
                None => {
                    self.tell(format!("{MOST} workspaces are registered: delete one first."));
                    false
                }
            },
            Err(why) => {
                self.tell(why);
                false
            }
        }
    }

    /// The workspace as it stands as a file, named as `file` is.
    pub(crate) fn workspace_file(&self, e: &Editor, file: &str) -> Vec<u8> {
        let name = tidy(file.rsplit_once('.').map_or(file, |(stem, _)| stem));
        let s = self.workspace_now(e, if name.is_empty() { "Workspace" } else { &name });
        serde_json::to_vec_pretty(&s.to_json()).unwrap_or_default()
    }
}

/// Writes the registered workspaces and the import settings into the kept settings `m`.
pub(crate) fn keep(ui: &Ui, m: &mut serde_json::Map<String, Value>) {
    let w = &ui.workspaces;
    if *w == Workspaces::default() {
        return;
    }
    let current = w.current.map(|c| match c {
        Which::Own(i) => json!({ "own": i }),
        Which::Stock(i) => json!({ "stock": i }),
    });
    m.insert(
        "workspaces".into(),
        json!({
            "list": w.list.iter().map(Saved::to_json).collect::<Vec<_>>(),
            "current": current,
            "importBar": w.import.bar,
            "importUnits": w.import.units,
            "importAsks": w.import.ask,
        }),
    );
}

/// Puts the kept workspaces back, those that can't be read left out.
pub(crate) fn put_back(ui: &mut Ui, v: &Value) {
    let Some(v) = v.get("workspaces") else { return };
    let mut back = Workspaces::default();
    // each kept one's place, for the ticked one when another is left out
    let mut places = Vec::new();
    for (i, s) in v.get("list").and_then(Value::as_array).into_iter().flatten().enumerate() {
        if let Some(s) = Saved::of(s).filter(|s| !s.name.is_empty())
            && back.add(s, false).is_some()
        {
            places.push(i as u64);
        }
    }
    let at = |k: &str| v.get("current").and_then(|c| c.get(k)).and_then(Value::as_u64);
    back.current = match (at("own"), at("stock")) {
        (Some(i), _) => places.iter().position(|p| *p == i).map(|i| Which::Own(i as u8)),
        (_, Some(i)) if (i as usize) < STOCK.len() => Some(Which::Stock(i as u8)),
        _ => None,
    };
    let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(true);
    back.import = ImportChoice { bar: flag("importBar"), units: flag("importUnits"), ask: flag("importAsks") };
    ui.workspaces = back;
}
