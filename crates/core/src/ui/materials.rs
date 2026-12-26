//! The material palettes (Window › Material ›): the materials' tree, their list in large or small
//! thumbnails or with their details, search, tag filter and the buttons that paste them, as measured
//! (`measurements/palettes.md` §5 in the workspace, pixels at 150 %). The materials themselves are
//! `crate::matlib`'s.

use std::sync::Arc;

use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::raster::Raster;
use serde_json::{Map, Value, json};

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId};
use super::icons::Icon;
use super::layout::Palette;
use super::menus::Item;
use super::theme::Theme;
use crate::editor::Editor;
use crate::matlib::{self, FolderList, Kind, Library};
use crate::touch::Touches;

/// The rows over the list (measured from the palette's top): the search field at 0, the tag field at 42,
/// the command row at 85 px, the list at 121; each field and button 36 px tall at its row's top.
pub const SEARCH_ROW: f32 = 42.0 / 1.5;
pub const TAG_ROW: f32 = 43.0 / 1.5;
pub const COMMAND_ROW: f32 = 36.0 / 1.5;
const FIELD: f32 = 36.0 / 1.5;
/// The search row's two list buttons (measured): 54 px wide, 6 px between and before them.
const LIST_BUTTON: f32 = 54.0 / 1.5;
const LIST_BUTTON_GAP: f32 = 6.0 / 1.5;
/// The command row's pill (measured): 181 px, narrower in a narrow palette, as it ends 236 px before
/// the palette's right at the latest.
const PILL: f32 = 181.0 / 1.5;
const PILL_CLEAR: f32 = 236.0 / 1.5;
/// The command row's buttons (measured): their middles this far before the palette's right, and the two
/// lines between them.
const COMMANDS: [f32; 5] = [213.0 / 1.5, 170.5 / 1.5, 117.5 / 1.5, 75.5 / 1.5, 22.0 / 1.5];
const COMMAND_LINES: [f32; 2] = [144.0 / 1.5, 48.0 / 1.5];
/// The tree's first row starts this far down, its openers, pictures and words this far in (measured: an
/// opener's middle 19.5 px, a picture's 40 px, the words from 54 px).
const TREE_TOP: f32 = 3.0 / 1.5;
/// The tree (measured): 190 px wide at first, its rows 39 px apart, 16 px further in a level down; a
/// splitter with a dotted grip 8 px across beside it; the foot's buttons in a row 36 px tall (GUESS).
pub const TREE_WIDTH: f32 = 190.0 / 1.5;
pub const TREE_ROW: f32 = 39.0 / 1.5;
pub const TREE_INDENT: f32 = 16.0 / 1.5;
pub const SPLIT: f32 = 8.0 / 1.5;
pub const TREE_FOOT: f32 = 36.0 / 1.5;
/// The list's cells by view (measured): Large Thumbnail 220 x 189 px, Small Thumbnail 97 x 108 px,
/// Details 440 x 189 px; their thumbnails 144, 72 and 144 px; the thumbnail's place in the cell (6 px
/// down and centred; 1 px down; 6 in and 23 down); the check box (24 px) 13, 5 and 5 px in, 5 px down;
/// the name's gap under the thumbnail (12 px, 8 px).
pub const CELLS: [(f32, f32); 3] = [(220.0 / 1.5, 189.0 / 1.5), (97.0 / 1.5, 108.0 / 1.5), (440.0 / 1.5, 189.0 / 1.5)];
pub const THUMBS: [f32; 3] = [144.0 / 1.5, 72.0 / 1.5, 144.0 / 1.5];
const THUMB_DOWN: [f32; 3] = [6.0 / 1.5, 1.0 / 1.5, 23.0 / 1.5];
const CHECK: f32 = 24.0 / 1.5;
const CHECK_IN: [f32; 3] = [13.0 / 1.5, 5.0 / 1.5, 5.0 / 1.5];
const CHECK_DOWN: f32 = 5.0 / 1.5;
const NAME_GAP: [f32; 3] = [12.0 / 1.5, 8.0 / 1.5, 0.0];
/// The Details view's words: after the thumbnail by 8 px, the name 19 px under the cell's top, the
/// four lines 33 then 29 px apart (measured).
const DETAILS_GAP: f32 = 8.0 / 1.5;
const DETAILS_NAME: f32 = 19.0 / 1.5;
const DETAILS_LINES: (f32, f32) = (33.0 / 1.5, 29.0 / 1.5);
/// A chosen material's cell: from 3 px in, 4 px shorter than the cell (measured, `#606A80`).
const CHOSEN_IN: f32 = 3.0 / 1.5;
/// The fields' rim (measured: the tag field's; the light theme's the same).
const FIELD_RIM: u32 = 0x8A8A8A;
/// The list's scroll track (measured: 12 px).
const TRACK: f32 = 12.0 / 1.5;
/// A material's thumbnail: this plus its view's number times 2^24 plus its place in the library.
pub const THUMB_IMAGE: u64 = 1 << 34;
/// A material dragged this far starts its drag (ours, as a list's).
const DRAG_SLOP: f32 = 8.0;
/// How soon a second press on a material pastes it (ours).
const DOUBLE: f64 = 0.5;

/// How the list shows the materials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum View {
    #[default]
    Large,
    Small,
    Details,
}

/// `v`'s entry of a table of the three views' values.
fn pick<T: Copy>(table: [T; 3], v: View) -> T {
    let [large, small, details] = table;
    match v {
        View::Large => large,
        View::Small => small,
        View::Details => details,
    }
}

impl View {
    fn at(self) -> usize {
        match self {
            View::Large => 0,
            View::Small => 1,
            View::Details => 2,
        }
    }

    fn key(self) -> &'static str {
        match self {
            View::Large => "large",
            View::Small => "small",
            View::Details => "details",
        }
    }
}

/// The list's order (measured: Title, Date added (as shipped), Frequency, Material Folder).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sort {
    Title,
    #[default]
    Added,
    Frequency,
    Folder,
}

impl Sort {
    const ALL: [Sort; 4] = [Sort::Title, Sort::Added, Sort::Frequency, Sort::Folder];

    fn key(self) -> &'static str {
        match self {
            Sort::Title => "title",
            Sort::Added => "added",
            Sort::Frequency => "frequency",
            Sort::Folder => "folder",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Sort::Title => "Title",
            Sort::Added => "Date added",
            Sort::Frequency => "Frequency",
            Sort::Folder => "Material Folder",
        }
    }
}

/// What a material palette's buttons and menu lines do.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MatAction {
    /// The chosen material pasted onto the canvas (its middle).
    Paste,
    /// Swap material (greyed: nothing to swap yet).
    Swap,
    /// The chosen material added to Favorites, or taken off.
    Favourite,
    /// Material properties (its picture's register dialog; greyed for ours).
    Properties,
    /// The chosen (or ticked) users' materials deleted.
    Delete,
    /// The online store (not available).
    Store,
    /// The tree's foot: a new folder in the chosen one, the chosen users' folder deleted.
    NewFolder,
    DeleteFolder,
    /// Register Image as Material...: the chosen layer's picture.
    Register,
    View(View),
    Sort(Sort),
    /// Sort ascending (true) or descending.
    Order(bool),
    /// Display within folders: with the subfolders' contents (true), or the folder's own.
    Deep(bool),
    /// Select with Check Box.
    Checks,
}

/// One material palette's own state (each of the ten keeps its own: measured, each opening on its own
/// folder).
#[derive(Clone, Debug, PartialEq)]
pub struct MatView {
    pub folder: usize,
    /// The tree's folders opened.
    pub open: Vec<usize>,
    pub view: View,
    pub sort: Sort,
    pub ascending: bool,
    pub deep: bool,
    pub checks: bool,
    pub chosen: Option<u64>,
    pub ticked: Vec<u64>,
    pub search: String,
    pub tag: Option<String>,
    pub tree_w: f32,
}

/// The material palettes' materials, each palette's state, a material being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Materials {
    pub lib: Library,
    pub views: Vec<MatView>,
    /// A material dragged from palette `.0`: its id and where the pointer is (units), once past the slop.
    pub drag: Option<(u8, u64, (f32, f32))>,
    /// The last material pressed and when (a second press soon after pastes it).
    last_press: Option<(u64, f64)>,
    /// The tool materials' names as last listed.
    tools: Vec<String>,
}

/// The folder each palette opens on (measured: its Window menu line's name; GUESS for Background,
/// which the tree holds twice: Color pattern's).
const FIRST_FOLDERS: [&str; 10] = [
    "All materials/Color pattern",
    "All materials/Color pattern/Background",
    "All materials/Monochromatic pattern",
    "All materials/Manga material",
    "All materials/Image material",
    "All materials/Image material/Illustration",
    "All materials/3D",
    "All materials/3D/Body type",
    "All materials/3D/Head",
    "All materials/3D/Pose",
];

impl Default for Materials {
    fn default() -> Materials {
        let lib = Library::stock();
        let views = FIRST_FOLDERS
            .iter()
            .map(|p| {
                let folder = lib.folder(p).unwrap_or(0);
                // the tree opened down to it (measured: All materials and Color pattern open)
                let mut open = Vec::new();
                let mut at = Some(folder);
                while let Some(k) = at {
                    open.push(k);
                    at = lib.folders.get(k).and_then(|f| f.parent);
                }
                MatView {
                    folder,
                    open,
                    view: View::Large,
                    sort: Sort::Added,
                    ascending: false,
                    deep: true,
                    checks: true,
                    chosen: None,
                    ticked: Vec::new(),
                    search: String::new(),
                    tag: None,
                    tree_w: TREE_WIDTH,
                }
            })
            .collect();
        Materials { lib, views, drag: None, last_press: None, tools: Vec::new() }
    }
}

impl Materials {
    pub fn view(&self, k: u8) -> Option<&MatView> {
        self.views.get(usize::from(k))
    }

    fn view_mut(&mut self, k: u8) -> Option<&mut MatView> {
        self.views.get_mut(usize::from(k))
    }

    /// Palette `k`'s search typed.
    pub fn set_search(&mut self, k: u8, text: &str) {
        if let Some(v) = self.view_mut(k) {
            v.search = text.chars().filter(|c| !c.is_control()).take(256).collect();
        }
    }

    /// Palette `k`'s materials as its list shows them, in its order.
    pub fn shown(&self, k: u8) -> Vec<&matlib::Material> {
        let Some(v) = self.view(k) else { return Vec::new() };
        let mut list = self.lib.listed(v.folder, v.deep, &v.search, v.tag.as_deref());
        match v.sort {
            Sort::Title => list.sort_by_key(|a| a.name.to_lowercase()),
            Sort::Added => list.sort_by_key(|m| m.added),
            // how often used: by how recently, ours (GUESS)
            Sort::Frequency => list.sort_by_key(|m| {
                self.lib.recent.iter().position(|r| *r == m.id).map_or(usize::MAX, |p| usize::MAX - p)
            }),
            Sort::Folder => list.sort_by_key(|m| (self.lib.path(m.folder), m.added)),
        }
        // measured: Sort descending as shipped (the newest first)
        if !v.ascending {
            list.reverse();
        }
        list
    }

    /// The materials palette `k`'s buttons work on: the ticked ones, else the chosen one.
    fn picked(&self, k: u8) -> Vec<u64> {
        let Some(v) = self.view(k) else { return Vec::new() };
        if v.checks && !v.ticked.is_empty() { v.ticked.clone() } else { v.chosen.into_iter().collect() }
    }
}

/// The words on a palette's tab and title: a material palette names the folder it shows (measured:
/// "Material: Pattern", "Material: All materials"), the others their own names.
pub(crate) fn palette_title(ui: &Ui, p: Palette) -> String {
    match p {
        Palette::Material(k) => ui
            .materials
            .view(k)
            .and_then(|v| ui.materials.lib.folders.get(v.folder))
            .map_or_else(|| p.name().to_owned(), |f| format!("Material: {}", f.name)),
        _ => p.name().to_owned(),
    }
}

/// A material palette's picture on its tab and buttons (ours, by the folder it opens on).
pub(crate) fn icon(k: u8) -> Icon {
    match k {
        0 | 2 => Icon::MaterialPattern,
        1 => Icon::GroupBackground,
        3 => Icon::FramePanels,
        4 => Icon::ImageMaterial,
        5 => Icon::MaterialIllustration,
        6 => Icon::MaterialCube,
        7 => Icon::MaterialBody,
        8 => Icon::MaterialHead,
        _ => Icon::MaterialPose,
    }
}

/// The rows a material palette lays out in `r`: the search row, the tag row, the command row, the tree
/// with its foot, the splitter and the list.
pub(crate) struct Rows {
    pub search: R,
    pub tag: R,
    pub command: R,
    pub tree: R,
    pub foot: R,
    pub split: R,
    pub list: R,
}

pub(crate) fn rows(r: R, tree_w: f32) -> Rows {
    let (search, rest) = r.split_top(SEARCH_ROW);
    let (tag, rest) = rest.split_top(TAG_ROW);
    let (command, body) = rest.split_top(COMMAND_ROW);
    let tree_w = tree_w.clamp(40.0, (body.w - SPLIT - 40.0).max(40.0));
    let (left, rest) = body.split_left(tree_w);
    let (split, list) = rest.split_left(SPLIT);
    let (foot, tree) = left.split_bottom(TREE_FOOT);
    Rows { search, tag, command, tree, foot, split, list }
}

/// The folders the tree shows, depth first, with their depths (a folder's own shown while its parent is
/// open).
fn tree_lines(lib: &Library, open: &[usize]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    fn walk(lib: &Library, open: &[usize], at: Option<usize>, depth: usize, out: &mut Vec<(usize, usize)>) {
        for k in lib.children(at) {
            out.push((k, depth));
            if open.contains(&k) && depth < 16 {
                walk(lib, open, Some(k), depth + 1, out);
            }
        }
    }
    walk(lib, open, None, 0, &mut out);
    out
}

/// A folder's picture in the tree (ours).
fn folder_icon(lib: &Library, i: usize) -> Icon {
    match lib.folders.get(i).map(|f| f.list) {
        Some(FolderList::Favourites) => Icon::Heart,
        Some(FolderList::Recent) => Icon::TabHistory,
        _ if i == 0 => Icon::ImageList,
        _ => match lib.folders.get(i).filter(|f| f.stock).map(|f| f.name.as_str()) {
            Some("Monochromatic pattern") => Icon::Tone,
            Some("Manga material") => Icon::FramePanels,
            Some("Image material") => Icon::ImageMaterial,
            Some("Download") => Icon::DownloadTray,
            _ => Icon::Folder,
        },
    }
}

/// Draws material palette `k` in `r`.
pub(crate) fn draw(out: &mut Out, ui: &mut Ui, e: &Editor, k: u8, r: R, th: &Theme) {
    // the tool materials listed in their folder as the tool group palette registered them
    let names: Vec<String> = ui.tool_materials.iter().map(|m| m.name.clone()).collect();
    if names != ui.materials.tools {
        ui.materials.lib.set_tools(&names);
        ui.materials.tools = names;
    }
    let Some(v) = ui.materials.view(k).cloned() else { return };
    out.rect(r, th.bar);
    let rows = rows(r, v.tree_w);
    search_row(out, ui, k, &v, rows.search, th);
    tag_row(out, k, &v, rows.tag, th);
    command_row(out, ui, k, &v, rows.command, th);
    tree(out, ui, k, &v, rows.tree, th);
    tree_foot(out, ui, k, &v, rows.foot, th);
    // the splitter: a dotted grip at its middle (measured)
    out.rect(rows.split, th.bar);
    for d in -2..=2 {
        let y = rows.split.y + rows.split.h / 2.0 + d as f32 * 4.0 / 1.5;
        out.rect(R::new(rows.split.x + rows.split.w / 2.0 - 0.5 / 1.5, y, 1.0 / 1.5, 2.0 / 1.5), th.icon_dim);
    }
    out.hit(rows.split, Hit::MatSplit(k));
    list(out, ui, e, k, &v, rows.list, th);
}

/// The `w` square (units) round the middle `x`, `y`.
fn round_middle(x: f32, y: f32, w: f32) -> R {
    R::new(x - w / 2.0, y - w / 2.0, w, w)
}

/// The search row (measured): the field with its magnifier and, at its right end, what the search looks
/// through; then two list buttons (ours: both open the palette's menu, the field's own greyed).
fn search_row(out: &mut Out, ui: &Ui, k: u8, v: &MatView, r: R, th: &Theme) {
    let (row, _) = r.split_top(FIELD);
    let middle = row.y + row.h / 2.0;
    for (n, icon) in [Icon::SortList, Icon::FolderPane].into_iter().enumerate() {
        let x = row.right() - LIST_BUTTON - n as f32 * (LIST_BUTTON + LIST_BUTTON_GAP);
        let at = R::new(x, row.y, LIST_BUTTON, row.h);
        out.rimmed(at, FIELD_RIM, th.field, 1.0 / 1.5, 2.0 / 1.5, 1.0 / 1.5);
        out.icon(round_middle(x + 15.5 / 1.5, middle, 16.0), icon, 14.0, th.icon);
        out.icon(round_middle(x + 43.5 / 1.5, middle, 12.0), Icon::FieldChevronDown, 8.7, th.icon);
        out.hit(at, Hit::MenuTitle(super::MATERIAL_MENU + k));
    }
    let field = R::new(row.x, row.y, (row.w - 2.0 * (LIST_BUTTON + LIST_BUTTON_GAP)).max(0.0), row.h);
    out.rimmed(field, th.splitter, th.bar, 1.0 / 1.5, 0.0, 0.0);
    out.icon(round_middle(field.x + 19.5 / 1.5, middle, 18.0), Icon::Magnifier, 16.0, th.icon);
    out.icon(round_middle(field.right() - 18.0 / 1.5, middle, 18.0), Icon::SearchOptions, 15.0, th.icon_disabled);
    let words = R::new(field.x + 37.0 / 1.5, field.y, (field.w - 73.0 / 1.5).max(0.0), field.h);
    let typing = ui.field.as_ref().filter(|f| f.0 == FieldId::MaterialSearch(k)).map(|f| f.1.clone());
    match typing.or_else(|| (!v.search.is_empty()).then(|| v.search.clone())) {
        Some(t) => out.text(words, t, super::layout::TEXT, th.text, Align::Left),
        None => {
            let folder = ui.materials.lib.folders.get(v.folder).map_or("", |f| f.name.as_str());
            out.text(words, format!("Search in \"{folder}\""), super::layout::TEXT, th.text_dim, Align::Left);
        }
    }
    out.hit(field, Hit::Field(FieldId::MaterialSearch(k)));
}

/// The tag row (measured): a list button the palette's width.
fn tag_row(out: &mut Out, k: u8, v: &MatView, r: R, th: &Theme) {
    let (field, _) = r.split_top(FIELD);
    let middle = field.y + field.h / 2.0;
    out.rimmed(field, FIELD_RIM, th.field, 1.0 / 1.5, 2.0 / 1.5, 1.0 / 1.5);
    out.icon(round_middle(field.x + 17.5 / 1.5, middle, 18.0), Icon::TagFilter, 16.5, th.icon);
    out.text(
        R::new(field.x + 36.0 / 1.5, field.y, (field.w - 58.0 / 1.5).max(0.0), field.h),
        v.tag.clone().unwrap_or_else(|| "Filter by tag".to_owned()),
        super::layout::TEXT,
        th.text,
        Align::Left,
    );
    out.icon(round_middle(field.right() - 10.5 / 1.5, middle, 12.0), Icon::FieldChevronDown, 8.7, th.icon);
    out.hit(field, Hit::Choice(ChoiceId::MaterialTag(k)));
}

/// The command row: Search materials at the left; at the right Paste, Swap | Favorites, properties |
/// Delete, each greyed until a material is chosen (measured).
fn command_row(out: &mut Out, ui: &Ui, k: u8, v: &MatView, r: R, th: &Theme) {
    let middle = r.y + r.h / 2.0;
    let pill = R::new(r.x, r.y, (r.w - PILL_CLEAR).clamp(FIELD, PILL), FIELD);
    out.round(pill, th.field, pill.h / 2.0);
    out.icon(round_middle(pill.x + 18.5 / 1.5, middle, 16.0), Icon::OpenOut, 13.5, th.text_disabled);
    out.text(
        R::new(pill.x + 38.0 / 1.5, pill.y, (pill.w - 46.0 / 1.5).max(0.0), pill.h),
        "Search materials",
        super::layout::TEXT,
        th.text_disabled,
        Align::Left,
    );
    out.hit(pill, Hit::Act(Action::Material(k, MatAction::Store)));
    let chosen = ui.materials.picked(k);
    let ours = chosen.iter().all(|id| ui.materials.lib.item(*id).is_none_or(|m| m.ours));
    let any = !chosen.is_empty();
    let fav = v.chosen.is_some_and(|id| ui.materials.lib.favourites.contains(&id));
    let buttons: [(Icon, MatAction, bool); 5] = [
        (Icon::Paste, MatAction::Paste, any),
        (Icon::SwitchArrows, MatAction::Swap, false),
        (Icon::Heart, MatAction::Favourite, v.chosen.is_some()),
        (Icon::Preferences, MatAction::Properties, false),
        (Icon::Delete, MatAction::Delete, any && !ours),
    ];
    for x in COMMAND_LINES {
        out.rect(R::new(r.right() - x, r.y + 1.0 / 1.5, 1.0 / 1.5, r.h - 2.0 / 1.5), th.separator);
    }
    for ((icon, action, live), x) in buttons.into_iter().zip(COMMANDS) {
        let at = R::new(r.right() - x - 14.0, r.y, 28.0, r.h);
        if action == MatAction::Favourite && fav {
            out.rect(at, th.chosen);
        }
        out.icon(at, icon, 14.0, if live { th.icon } else { th.icon_disabled });
        if live {
            out.hit(at, Hit::Act(Action::Material(k, action)));
        }
    }
}

fn tree(out: &mut Out, ui: &mut Ui, k: u8, v: &MatView, r: R, th: &Theme) {
    out.rect(r, th.list);
    let lines = tree_lines(&ui.materials.lib, &v.open);
    out.clip(r);
    let tall = TREE_TOP + lines.len() as f32 * TREE_ROW;
    let top = super::palettes::scroll_list(out, ui, ScrollId::MaterialTree(k), r, tall, th);
    for (n, (i, depth)) in lines.iter().enumerate() {
        let y = r.y + TREE_TOP + n as f32 * TREE_ROW - top;
        if y + TREE_ROW < r.y || y > r.bottom() {
            continue;
        }
        let row = R::new(r.x + 3.0 / 1.5, y, (r.w - 3.0 / 1.5 - TRACK).max(0.0), TREE_ROW);
        // (the chosen folder's row is lit from the tree's left whatever its depth: measured)
        if *i == v.folder {
            out.rect(R::new(row.x, y + 1.0 / 1.5, row.w, 36.0 / 1.5), th.chosen_row);
        }
        let x = r.x + 10.5 / 1.5 + *depth as f32 * TREE_INDENT;
        out.hit(row, Hit::MatFolder(k, *i as u16));
        let has = !ui.materials.lib.children(Some(*i)).is_empty();
        if has {
            let open = v.open.contains(i);
            let opener = R::new(x, y, 12.0, TREE_ROW);
            out.icon(opener, if open { Icon::ChevronDown } else { Icon::ChevronRight }, 15.0, th.icon);
            out.hit(opener, Hit::MatOpen(k, *i as u16));
        }
        let icon_at = R::new(x + 12.0, y + (TREE_ROW - 16.0) / 2.0, 16.0, 16.0);
        out.icon(icon_at, folder_icon(&ui.materials.lib, *i), 14.0, th.icon);
        let name = ui.materials.lib.folders.get(*i).map_or("", |f| f.name.as_str());
        out.text(
            R::new(icon_at.right() + 2.0, y, (row.right() - icon_at.right() - 2.0).max(0.0), TREE_ROW),
            name,
            super::layout::TEXT,
            th.text,
            Align::Left,
        );
    }
    out.unclip();
}

/// The tree's foot: New folder, Delete folder, Rename (measured: the last two greyed for a stock
/// folder; ours: Rename always, not built).
fn tree_foot(out: &mut Out, ui: &Ui, k: u8, v: &MatView, r: R, th: &Theme) {
    out.rect(r, th.bar);
    out.rect(R::new(r.x, r.y, r.w, 1.0 / 1.5), th.splitter);
    let plain = ui.materials.lib.folders.get(v.folder).is_some_and(|f| f.list == FolderList::Plain);
    let users = ui.materials.lib.folders.get(v.folder).is_some_and(|f| !f.stock);
    for (n, (icon, action, live)) in [
        (Icon::NewFolder, MatAction::NewFolder, plain),
        (Icon::Delete, MatAction::DeleteFolder, users),
        (Icon::PenEdit, MatAction::Store, false),
    ]
    .into_iter()
    .enumerate()
    {
        let at = R::new(r.x + 4.0 + n as f32 * 28.0, r.y + (r.h - 24.0) / 2.0, 24.0, 24.0);
        out.icon(at, icon, 16.0, if live { th.icon } else { th.icon_disabled });
        if live {
            out.hit(at, Hit::Act(Action::Material(k, action)));
        }
    }
}

/// Where cell `n` of a list `r` wide stands under its top in `view` (measured: a fixed pitch, as many
/// across as fit, at least one).
pub(crate) fn cell(view: View, r: R, n: usize, top: f32) -> R {
    let (w, h) = pick(CELLS, view);
    let across = ((r.w - TRACK) / w).floor().max(1.0) as usize;
    // (ours: a list narrower than a cell has cells its own width)
    let w = w.min((r.w - TRACK).max(CHECK));
    let (col, row) = (n % across, n / across);
    R::new(r.x + col as f32 * w, r.y + row as f32 * h - top, w, h)
}

fn list(out: &mut Out, ui: &mut Ui, e: &Editor, k: u8, v: &MatView, r: R, th: &Theme) {
    let _ = e;
    out.rect(r, th.list);
    let ids: Vec<(usize, u64)> = {
        let shown = ui.materials.shown(k);
        shown.iter().map(|m| (ui.materials.lib.items.iter().position(|x| x.id == m.id).unwrap_or(0), m.id)).collect()
    };
    let view = v.view;
    let (w, h) = pick(CELLS, view);
    let across = ((r.w - TRACK) / w).floor().max(1.0) as usize;
    let content = ids.len().div_ceil(across) as f32 * h;
    out.clip(r);
    let top = super::palettes::scroll_list(out, ui, ScrollId::MaterialList(k), r, content, th);
    if ids.is_empty() {
        // an empty folder (measured: a line, then the online store's button; ours: the line alone)
        out.text(
            R::new(r.x, r.y + 20.0, r.w, 20.0),
            "Clear search filters",
            super::layout::TEXT,
            th.text,
            Align::Centre,
        );
        out.hit(R::new(r.x, r.y + 20.0, r.w, 20.0), Hit::Act(Action::Material(k, MatAction::Deep(true))));
    }
    let side = pick(THUMBS, view);
    for (n, (index, id)) in ids.iter().enumerate() {
        let c = cell(view, r, n, top);
        if c.bottom() < r.y || c.y > r.bottom() {
            continue;
        }
        let Some(m) = ui.materials.lib.items.get(*index).cloned() else { continue };
        if v.chosen == Some(*id) {
            out.rect(R::new(c.x + CHOSEN_IN, c.y, c.w - CHOSEN_IN, c.h - 4.0 / 1.5), th.chosen_row);
        }
        out.hit(c, Hit::MatItem(k, *id));
        let side = side.min((c.w - 4.0 / 1.5).max(CHECK));
        let thumb = match view {
            View::Details => R::new(c.x + CHECK_IN[2] + 1.0 / 1.5, c.y + THUMB_DOWN[2], side, side),
            _ => R::new(c.x + (c.w - side) / 2.0, c.y + pick(THUMB_DOWN, view), side, side),
        };
        let image = THUMB_IMAGE + ((view.at() as u64) << 24) + *index as u64;
        let ver = ui.images.want(image, thumb.w, thumb.h, ui.density, *id ^ 0x5A5A, 0.0);
        if !ui.images.has(image, ver)
            && let Some((pw, _)) = ui.images.wanted_size(image)
        {
            ui.images.provide(image, ver, matlib::thumbnail(&m, pw));
        }
        out.image(thumb, image, ver);
        match view {
            // (no room for words in a list as narrow as the thumbnail)
            View::Details if c.right() - thumb.right() < 24.0 => {}
            View::Details => {
                let x = thumb.right() + DETAILS_GAP;
                let tw = (c.right() - x - 4.0).max(0.0);
                out.text(
                    R::new(x, c.y + DETAILS_NAME - 8.0, tw, 16.0),
                    &m.name,
                    super::layout::TEXT,
                    th.text,
                    Align::Left,
                );
                let tags = if m.tags.is_empty() { String::new() } else { m.tags.join(", ") };
                let lines = [
                    format!("Type : {}", m.type_name()),
                    format!("User tag : {tags}"),
                    format!("Default tag : {}", m.default_tag()),
                    "Toning : Do not clip".to_owned(),
                ];
                for (i, line) in lines.iter().enumerate() {
                    let y = c.y + DETAILS_NAME + DETAILS_LINES.0 + i as f32 * DETAILS_LINES.1 - 8.0;
                    out.text(R::new(x, y, tw, 16.0), line, super::layout::TEXT, th.text_dim, Align::Left);
                }
            }
            _ => {
                let y = thumb.bottom() + pick(NAME_GAP, view);
                out.text(R::new(c.x + 2.0, y, c.w - 4.0, 12.0), &m.name, super::layout::TEXT, th.text, Align::Centre);
            }
        }
        if v.checks {
            let b = R::new(c.x + pick(CHECK_IN, view), c.y + CHECK_DOWN, CHECK, CHECK);
            out.rimmed(b, th.list_tick[0], th.list_tick[1], 1.0 / 1.5, 0.0, 0.0);
            if v.ticked.contains(id) || v.chosen == Some(*id) {
                out.icon(b, Icon::Check, 12.0, th.text);
            }
            out.hit(b, Hit::MatCheck(k, *id));
        }
    }
    out.unclip();
}

/// The palette's menu (measured lines; ours greyed where not built).
pub(crate) fn menu(ui: &Ui, k: u8) -> Vec<Item> {
    let Some(v) = ui.materials.view(k) else { return Vec::new() };
    let line = |label: &str, a: Option<MatAction>, on: bool, ticked: bool| Item {
        label: label.to_owned(),
        keys: "",
        action: a.map(|a| Action::Material(k, a)),
        enabled: on && a.is_some(),
        checked: ticked,
        sub: Vec::new(),
        separator: false,
    };
    let sep = || Item {
        label: String::new(),
        keys: "",
        action: None,
        enabled: false,
        checked: false,
        sub: Vec::new(),
        separator: true,
    };
    let sub = |label: &str, sub: Vec<Item>| Item {
        label: label.to_owned(),
        keys: "",
        action: None,
        enabled: true,
        checked: false,
        sub,
        separator: false,
    };
    let picked = ui.materials.picked(k);
    let any = !picked.is_empty();
    let users = any && picked.iter().all(|id| ui.materials.lib.item(*id).is_some_and(|m| !m.ours));
    let fav = v.chosen.is_some_and(|id| ui.materials.lib.favourites.contains(&id));
    vec![
        line("Register Image as Material...", Some(MatAction::Register), true, false),
        sep(),
        line("Edit user tags(K)...", None, false, false),
        sep(),
        line("Select with Check Box(M)", Some(MatAction::Checks), true, v.checks),
        line("Paste Material to Canvas", Some(MatAction::Paste), any, false),
        line("Swap material", None, false, false),
        line("Material properties...", None, false, false),
        line(
            if fav { "Remove from Favorites" } else { "Add to Favorites" },
            Some(MatAction::Favourite),
            v.chosen.is_some(),
            false,
        ),
        line("Delete Material", Some(MatAction::Delete), users, false),
        sep(),
        sub(
            "View(T)",
            [(View::Large, "Large Thumbnail"), (View::Small, "Small Thumbnail"), (View::Details, "Details")]
                .into_iter()
                .map(|(view, label)| line(label, Some(MatAction::View(view)), true, v.view == view))
                .collect(),
        ),
        sub("Sorting", {
            let mut s: Vec<Item> =
                Sort::ALL.iter().map(|o| line(o.label(), Some(MatAction::Sort(*o)), true, v.sort == *o)).collect();
            s.push(sep());
            s.push(line("Sort ascending", Some(MatAction::Order(true)), true, v.ascending));
            s.push(line("Sort descending", Some(MatAction::Order(false)), true, !v.ascending));
            s
        }),
        sub(
            "Display within folders",
            vec![
                line("Materials (including subfolder contents)", Some(MatAction::Deep(true)), true, v.deep),
                line("Subfolders and materials", Some(MatAction::Deep(false)), true, !v.deep),
            ],
        ),
        sep(),
        Item {
            label: format!("Hide {} palette", palette_title(ui, Palette::Material(k))),
            keys: "",
            action: Some(Action::HidePalette(Palette::Material(k))),
            enabled: true,
            checked: false,
            sub: Vec::new(),
            separator: false,
        },
    ]
}

/// The tag list's lines (ours: no filter first, then the three parts' tags in order).
pub(crate) fn tag_choices(ui: &Ui, k: u8) -> (Vec<String>, Option<usize>) {
    let [kinds, defaults, users] = ui.materials.lib.tags();
    let mut items = vec!["Filter by tag".to_owned()];
    items.extend(kinds);
    items.extend(defaults);
    items.extend(users);
    let tag = ui.materials.view(k).and_then(|v| v.tag.clone());
    let selected = Some(tag.and_then(|t| items.iter().position(|i| *i == t)).unwrap_or(0));
    (items, selected)
}

impl Ui {
    /// The tag list's line `i` chosen in palette `k` (the first: no filter).
    pub(crate) fn material_tag(&mut self, k: u8, i: usize) {
        let (items, _) = tag_choices(self, k);
        let tag = items.get(i).filter(|_| i > 0).cloned();
        if let Some(v) = self.materials.view_mut(k) {
            v.tag = tag;
        }
        self.scroll.insert(ScrollId::MaterialList(k), 0.0);
    }

    /// A press on a material palette's tree or list let go.
    pub(crate) fn material_press(&mut self, e: &mut Editor, t: &mut Touches, hit: Hit) {
        let now = self.now;
        match hit {
            Hit::MatFolder(k, f) => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.folder = usize::from(f);
                    v.chosen = None;
                    v.ticked.clear();
                }
                self.scroll.insert(ScrollId::MaterialList(k), 0.0);
            }
            Hit::MatOpen(k, f) => {
                if let Some(v) = self.materials.view_mut(k) {
                    let f = usize::from(f);
                    if v.open.contains(&f) {
                        v.open.retain(|o| *o != f);
                    } else {
                        v.open.push(f);
                    }
                }
            }
            Hit::MatItem(k, id) => {
                let again = self.materials.last_press.is_some_and(|(was, at)| was == id && now - at < DOUBLE);
                self.materials.last_press = Some((id, now));
                if let Some(v) = self.materials.view_mut(k) {
                    v.chosen = Some(id);
                    // a press leaves the pressed one alone ticked (ours, as the sub tools')
                    v.ticked.clear();
                }
                if again {
                    self.materials.last_press = None;
                    let at = self.canvas_middle(e);
                    self.paste_material(e, t, id, at);
                }
            }
            Hit::MatCheck(k, id) => {
                if let Some(v) = self.materials.view_mut(k) {
                    if v.ticked.contains(&id) {
                        v.ticked.retain(|x| *x != id);
                    } else {
                        v.ticked.push(id);
                    }
                    if v.chosen.is_none() {
                        v.chosen = Some(id);
                    }
                }
            }
            _ => {}
        }
    }

    /// The canvas point at the canvas window's middle.
    fn canvas_middle(&self, e: &Editor) -> Option<Vec2> {
        let c = self.canvas_rect();
        e.screen_to_canvas(Vec2::new((c.x + c.w / 2.0) * self.density, (c.y + c.h / 2.0) * self.density))
    }

    /// A material palette's button or menu line.
    pub(crate) fn material_action(&mut self, e: &mut Editor, t: &mut Touches, k: u8, a: MatAction) {
        match a {
            MatAction::Paste => {
                let at = self.canvas_middle(e);
                for id in self.materials.picked(k) {
                    self.paste_material(e, t, id, at);
                }
            }
            MatAction::Swap | MatAction::Properties => {}
            MatAction::Favourite => {
                if let Some(id) = self.materials.view(k).and_then(|v| v.chosen) {
                    self.materials.lib.toggle_favourite(id);
                }
            }
            MatAction::Delete => {
                for id in self.materials.picked(k) {
                    self.materials.lib.delete(id);
                }
                if let Some(v) = self.materials.view_mut(k) {
                    v.chosen = None;
                    v.ticked.clear();
                }
            }
            MatAction::Store => self.tell(super::NOT_YET.to_owned()),
            MatAction::NewFolder => {
                let Some(parent) = self.materials.view(k).map(|v| v.folder) else { return };
                if let Some(f) = self.materials.lib.new_folder(parent, "New folder")
                    && let Some(v) = self.materials.view_mut(k)
                {
                    v.open.push(parent);
                    v.folder = f;
                }
            }
            MatAction::DeleteFolder => {
                let Some(f) = self.materials.view(k).map(|v| v.folder) else { return };
                let parent = self.materials.lib.folders.get(f).and_then(|x| x.parent);
                if self.materials.lib.delete_folder(f) {
                    // every palette's places after it move up one
                    for v in &mut self.materials.views {
                        let shift = |x: usize| if x > f { x - 1 } else { x };
                        v.folder = if v.folder == f { parent.unwrap_or(0) } else { shift(v.folder) };
                        v.open = v.open.iter().filter(|o| **o != f).map(|o| shift(*o)).collect();
                    }
                }
            }
            MatAction::Register => self.register_material(e, k),
            MatAction::View(view) => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.view = view;
                }
            }
            MatAction::Sort(s) => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.sort = s;
                }
            }
            MatAction::Order(up) => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.ascending = up;
                }
            }
            MatAction::Deep(deep) => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.deep = deep;
                    v.search.clear();
                    v.tag = None;
                }
            }
            MatAction::Checks => {
                if let Some(v) = self.materials.view_mut(k) {
                    v.checks = !v.checks;
                    v.ticked.clear();
                }
            }
        }
    }

    /// Register Image as Material...: its dialog, the chosen layer's name to start with, to go in the
    /// palette's folder.
    fn register_material(&mut self, e: &mut Editor, k: u8) {
        let name = e.document().layer(e.layer()).map_or_else(String::new, |l| l.name.clone());
        let folder = self.materials.view(k).map_or(0, |v| v.folder);
        let folder = if self.materials.lib.folders.get(folder).is_some_and(|f| f.list == FolderList::Plain) {
            folder
        } else {
            0
        };
        self.dialog = Some(super::Dialog::RegisterMaterial(super::tool_materials::RegisterMaterial {
            name,
            picture: Some(self.materials.lib.path(folder)),
        }));
        self.field = Some((FieldId::DialogName, self.field_text(e, FieldId::DialogName)));
        self.field_selected.clone_from(&self.field);
    }

    /// Register Image as Material's OK: the chosen layer's drawn pixels kept as a picture material named
    /// `name` in folder `path`. The user is told when there is nothing to register.
    pub(crate) fn registered_material(&mut self, e: &Editor, name: &str, path: &str) {
        let d = e.document();
        let picture = d.layer(e.layer()).filter(|l| !l.is_folder()).and_then(|l| {
            let area = l.pixels.painted_bounds();
            crate::editor::clipboard::picture_of(l, area, (d.width, d.height), d.dpi)
        });
        let Some((w, h, rgba)) = picture else {
            self.tell("The layer has nothing drawn to register.".to_owned());
            return;
        };
        let mut r = Raster::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = (y as usize * w as usize + x as usize) * 4;
                let Some(&[cr, cg, cb, a]) = rgba.get(i..i + 4) else { continue };
                if a > 0 {
                    let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                    r.set_pixel(x, y, [pre(cr), pre(cg), pre(cb), a]);
                }
            }
        }
        let folder = self.materials.lib.folder(path).unwrap_or(0);
        let name = if name.trim().is_empty() { "Material" } else { name };
        if self
            .materials
            .lib
            .add(name, folder, Kind::Picture { picture: Arc::new(r), tiling: false }, Vec::new())
            .is_none()
        {
            self.tell("The material couldn't be registered there.".to_owned());
        }
    }

    /// Material `id` put on the canvas at canvas point `at` (none: the canvas's middle): a picture as an
    /// image material layer, the operation tool's Object then in hand (measured); a tone as a tone
    /// layer; a tool material added to the group in hand.
    pub(crate) fn paste_material(&mut self, e: &mut Editor, t: &mut Touches, id: u64, at: Option<Vec2>) {
        let Some(m) = self.materials.lib.item(id).cloned() else { return };
        let (w, h) = e.canvas_size();
        let at = at.unwrap_or(Vec2::new(w as f32 / 2.0, h as f32 / 2.0));
        let done = match &m.kind {
            Kind::Picture { picture, tiling } => {
                let placed = e.place_picture(&m.name, (**picture).clone(), at, *tiling);
                if placed {
                    self.object_in_hand(e, t);
                }
                placed
            }
            Kind::Tone { tone, density } => e.place_tone(&m.name, *tone, *density),
            Kind::Tool { index } => {
                self.material_jobs.push(super::tool_materials::MaterialJob::Add { index: *index });
                true
            }
        };
        if done {
            self.materials.lib.used(id);
        }
    }

    /// The operation tool's Object sub tool chosen, its handles on the picture just put on the canvas
    /// (measured).
    pub(crate) fn object_in_hand(&mut self, e: &mut Editor, t: &mut Touches) {
        self.press_tool(e, t, super::operation_slot() as u8);
        self.mode_sub = 0;
        t.mode = self.sub_mode(0);
    }

    /// The press on the interface moved to (`x`, `y`): a material of a list pressed, dragged past the
    /// slop, follows the pointer. True when it does.
    pub(crate) fn material_follow(&mut self, hit: Hit, start: (f32, f32), x: f32, y: f32) -> bool {
        if let Some(d) = self.materials.drag.as_mut() {
            d.2 = (x, y);
            return true;
        }
        let Hit::MatItem(k, id) = hit else { return false };
        if (x - start.0).hypot(y - start.1) <= DRAG_SLOP {
            return false;
        }
        self.materials.drag = Some((k, id, (x, y)));
        true
    }

    /// The material dragged let go at (`x`, `y`): over the canvas (nothing of the interface under it) it
    /// is put there (measured: centred on that point).
    pub(crate) fn material_drop(&mut self, e: &mut Editor, t: &mut Touches, id: u64, x: f32, y: f32) {
        let over = super::draw::Out::hit_at(&self.hits, x, y).map(|h| h.1);
        if over.is_some_and(|h| h != Hit::Field(FieldId::CanvasText)) {
            return;
        }
        let at = e.screen_to_canvas(Vec2::new(x * self.density, y * self.density));
        if at.is_some() {
            self.paste_material(e, t, id, at);
        }
    }

    /// The splitter beside palette `k`'s tree dragged by `dx`.
    pub(crate) fn material_split(&mut self, k: u8, dx: f32) {
        if let Some(v) = self.materials.view_mut(k) {
            v.tree_w = (v.tree_w + dx).clamp(40.0, 600.0);
        }
    }
}

/// Draws a material being dragged: its thumbnail, half see-through, over the pointer, centred across,
/// its foot 6 px under the pointer (measured: 150 px).
pub(super) fn draw_drag(out: &mut Out, ui: &mut Ui) {
    let Some((_, id, (x, y))) = ui.materials.drag else { return };
    let Some(index) = ui.materials.lib.items.iter().position(|m| m.id == id) else { return };
    let side = 150.0 / 1.5;
    let r = R::new(x - side / 2.0, y + 6.0 / 1.5 - side, side, side);
    let image = THUMB_IMAGE + (3u64 << 24) + index as u64;
    let ver = ui.images.want(image, side, side, ui.density, id ^ 0xA5A5, 0.0);
    if !ui.images.has(image, ver)
        && let Some((pw, _)) = ui.images.wanted_size(image)
        && let Some(m) = ui.materials.lib.items.get(index)
    {
        ui.images.provide(image, ver, matlib::thumbnail(m, pw));
    }
    out.image(r, image, ver);
    out.rect_a(r, 0x6080_8080, 0.0);
}

/// Each palette's view as kept, and the materials (users' pictures by id: [`keep_files`] writes them).
pub(crate) fn keep(ui: &Ui, m: &mut Map<String, Value>) {
    let views: Vec<Value> = ui
        .materials
        .views
        .iter()
        .map(|v| {
            json!({
                "folder": ui.materials.lib.path(v.folder),
                "open": v.open.iter().map(|o| ui.materials.lib.path(*o)).collect::<Vec<_>>(),
                "view": v.view.key(), "sort": v.sort.key(), "ascending": v.ascending, "deep": v.deep,
                "checks": v.checks, "treeWidth": v.tree_w,
            })
        })
        .collect();
    m.insert("materialPalettes".into(), Value::Array(views));
    m.insert("materials".into(), ui.materials.lib.to_json());
}

/// The folder users' material pictures are kept in, beside the settings.
const FOLDER: &str = "materials";

/// Writes each users' material picture not yet kept (a PNG named by its id), whole.
pub(crate) fn keep_files(dir: &std::path::Path, ui: &Ui) -> std::io::Result<()> {
    let folder = dir.join(FOLDER);
    for (id, picture) in ui.materials.lib.user_pictures() {
        let path = folder.join(format!("{id}.png"));
        if path.exists() {
            continue;
        }
        std::fs::create_dir_all(&folder)?;
        let rgba = crate::files::straight(&picture);
        let mut bytes = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut bytes, picture.width(), picture.height());
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().map_err(std::io::Error::other)?;
            w.write_image_data(&rgba).map_err(std::io::Error::other)?;
        }
        let bytes = crate::whole(bytes).map_err(std::io::Error::other)?;
        crate::settings::write_whole(&path, &bytes)?;
    }
    Ok(())
}

/// Puts the kept materials and each palette's view back (folders by path; what can't be found as it
/// was at first).
pub(crate) fn put_back(ui: &mut Ui, v: &Value, dir: &std::path::Path) {
    if let Some(lib) = v.get("materials") {
        let folder = dir.join(FOLDER);
        let read = |id: u64| -> Option<Raster> {
            let bytes = std::fs::read(folder.join(format!("{id}.png"))).ok()?;
            let (doc, _) = crate::imports::read_png("material", &bytes).ok()?;
            doc.layers.first().map(|l| l.pixels.clone())
        };
        ui.materials.lib.apply_json(lib, &read);
    }
    let Some(views) = v.get("materialPalettes").and_then(Value::as_array) else { return };
    for (view, kv) in ui.materials.views.iter_mut().zip(views) {
        let lib = &ui.materials.lib;
        if let Some(f) = kv.get("folder").and_then(Value::as_str).and_then(|p| lib.folder(p)) {
            view.folder = f;
        }
        if let Some(open) = kv.get("open").and_then(Value::as_array) {
            view.open = open.iter().filter_map(Value::as_str).filter_map(|p| lib.folder(p)).collect();
        }
        view.view = match kv.get("view").and_then(Value::as_str) {
            Some("small") => View::Small,
            Some("details") => View::Details,
            _ => View::Large,
        };
        if let Some(s) =
            kv.get("sort").and_then(Value::as_str).and_then(|s| Sort::ALL.into_iter().find(|o| o.key() == s))
        {
            view.sort = s;
        }
        let flag = |k: &str, or: bool| kv.get(k).and_then(Value::as_bool).unwrap_or(or);
        (view.ascending, view.deep, view.checks) = (flag("ascending", false), flag("deep", true), flag("checks", true));
        if let Some(w) = kv.get("treeWidth").and_then(Value::as_f64).filter(|w| w.is_finite()) {
            view.tree_w = (w as f32).clamp(40.0, 600.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cells_stand_as_measured() {
        // the list 882 px wide: Large Thumbnail four across 220 px apart, Small nine 97 px apart
        // (882 px of cells and the 12 px scroll track)
        let list = R::new(0.0, 0.0, 894.0 / 1.5, 600.0);
        let px = |v: f32| (v * 1.5).round();
        assert_eq!(px(cell(View::Large, list, 3, 0.0).x), 660.0);
        assert_eq!(px(cell(View::Large, list, 4, 0.0).y), 189.0);
        assert_eq!(px(cell(View::Small, list, 8, 0.0).x), 776.0);
        assert_eq!(px(cell(View::Small, list, 9, 0.0).y), 108.0);
        assert_eq!(px(cell(View::Details, list, 1, 0.0).x), 440.0);
        // a list narrower than a cell (the dock as shipped): its cells its own width, not cut off
        let narrow = R::new(0.0, 0.0, 162.0 / 1.5, 600.0);
        assert_eq!((px(cell(View::Large, narrow, 1, 0.0).w), px(cell(View::Large, narrow, 1, 0.0).x)), (150.0, 0.0));
        // the rows over the list, from the palette's top: search, tags, commands, the list
        let r = rows(R::new(0.0, 0.0, 700.0, 600.0), TREE_WIDTH);
        assert_eq!((px(r.search.y), px(r.tag.y), px(r.command.y), px(r.list.y)), (0.0, 42.0, 85.0, 121.0));
        assert_eq!(px(r.list.x - r.tree.right()), 8.0);
    }

    #[test]
    fn each_palette_opens_on_its_own_folder_and_titles_it() {
        let ui = Ui::new(super::super::LayoutKind::Desktop, true);
        assert_eq!(palette_title(&ui, Palette::Material(0)), "Material: Color pattern");
        assert_eq!(palette_title(&ui, Palette::Material(9)), "Material: Pose");
        assert_eq!(palette_title(&ui, Palette::Layer), "Layer");
    }

    #[test]
    fn the_list_sorts_and_filters() {
        let mut m = Materials::default();
        let root = m.lib.folder("All materials/Color pattern/Pattern/Other").unwrap();
        m.views[0].folder = root;
        let names = |m: &Materials| m.shown(0).iter().map(|x| x.name.clone()).collect::<Vec<_>>();
        // as shipped: the newest first
        assert_eq!(names(&m).first().map(String::as_str), Some("Diamonds"));
        m.views[0].sort = Sort::Title;
        m.views[0].ascending = true;
        assert_eq!(names(&m).first().map(String::as_str), Some("Checks"));
        m.set_search(0, "dots");
        assert_eq!(names(&m), vec!["Polka dots"]);
    }
}
