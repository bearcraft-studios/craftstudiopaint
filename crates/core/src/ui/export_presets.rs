//! The export settings' presets: the Preset list, Add to presets and Edit preset. A preset is a
//! named set of the settings' groups (which ones chosen as it's added), made for one format,
//! kept between launches.

use serde_json::{Value, json};

use super::FileKind;
use super::draw::{Align, Out, R};
use super::hits::{FieldId, Hit, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::files::{ExportOptions, ExpressionColour, MAX_SIDE, OUTPUT_DPI, OutputSize};

/// The groups a preset can hold, in the order Add to presets lists them: what goes out, the
/// colours, the size, scaling, the watermark (with its noise pattern), the format's own block.
pub const GROUPS: usize = 6;
pub const G_OUTPUT: usize = 0;
pub const G_COLOUR: usize = 1;
pub const G_SIZE: usize = 2;
pub const G_SCALING: usize = 3;
pub const G_WATERMARK: usize = 4;
pub const G_FORMAT: usize = 5;

/// The settings dialog's buttons for presets and their pages' (`ToggleId::Export`).
pub const ADD: u8 = 30;
pub const EDIT: u8 = 31;
pub const PAGE_OK: u8 = 32;
pub const PAGE_CANCEL: u8 = 33;
pub const RENAME: u8 = 34;
pub const SAVE: u8 = 35;
pub const DELETE: u8 = 36;
/// A group's tick on Add to presets: this plus the group.
pub const TICK: u8 = 40;
/// A preset's row on Edit preset: this plus its place in the format's list.
pub const ROW: u8 = 50;
/// The rows Edit preset shows.
pub const ROWS: usize = 8;
/// The Preset list's choice id.
pub const PRESET_LIST: u8 = 102;

/// One preset.
#[derive(Clone, Debug, PartialEq)]
pub struct ExportPreset {
    pub name: String,
    /// The format it was made for (its list shows it).
    pub kind: FileKind,
    /// The groups it holds (`G_*`).
    pub groups: [bool; GROUPS],
    /// The settings as they were (only the held groups count).
    pub options: ExportOptions,
}

/// The name of `kind`'s own block, if it has one (the settings dialog's header).
pub fn format_block(kind: FileKind) -> Option<&'static str> {
    match kind {
        FileKind::Jpeg => Some("JPEG settings"),
        FileKind::Psd | FileKind::Psb => Some("Photoshop file settings"),
        FileKind::Webp => Some("WebP Settings"),
        _ => None,
    }
}

/// The items Add to presets lists for `kind`: (group, its name, whether it can be held).
pub fn items(kind: FileKind) -> Vec<(usize, &'static str, bool)> {
    let mut v = vec![
        (G_OUTPUT, "Output image", true),
        (G_COLOUR, "Color", true),
        (G_SIZE, "Output size", true),
        (G_SCALING, "Process when scaling", true),
        (G_WATERMARK, "Watermark", true),
    ];
    if let Some(name) = format_block(kind) {
        v.push((G_FORMAT, name, true));
    }
    v
}

impl ExportPreset {
    /// `o` with this preset's groups put in, the rest kept; a size in pixels not in the canvas's
    /// shape (`doc` across and down) is refitted to it, its width kept (ours: which side stays).
    pub fn apply(&self, o: &ExportOptions, doc: (u32, u32)) -> ExportOptions {
        let p = &self.options;
        let mut out = o.clone();
        let held = |g: usize| self.groups.get(g).copied().unwrap_or(false);
        if held(G_OUTPUT) {
            (out.draft, out.text, out.story, out.folio) = (p.draft, p.text, p.story, p.folio);
        }
        if held(G_COLOUR) {
            (out.colour, out.icc, out.transparency) = (p.colour, p.icc, p.transparency);
            (out.layer_tone, out.tone_by_scale) = (p.layer_tone, p.tone_by_scale);
        }
        if held(G_SIZE) {
            out.size = match p.size {
                OutputSize::Pixels(w, h)
                    if doc.0 > 0 && doc.1 > 0 && u64::from(w) * u64::from(doc.1) != u64::from(h) * u64::from(doc.0) =>
                {
                    let fitted = (w as f32 * doc.1 as f32 / doc.0 as f32).round().clamp(1.0, MAX_SIDE as f32) as u32;
                    OutputSize::Pixels(w, fitted)
                }
                s => s,
            };
            out.unit = p.unit;
        }
        if held(G_SCALING) {
            out.comic = p.comic;
        }
        if held(G_WATERMARK) {
            (out.watermark, out.noise) = (p.watermark.clone(), p.noise);
        }
        if held(G_FORMAT) {
            match self.kind {
                FileKind::Jpeg => out.quality = p.quality,
                FileKind::Psd | FileKind::Psb => out.background = p.background,
                FileKind::Webp => (out.small_webp, out.webp_quality) = (p.small_webp, p.webp_quality),
                _ => {}
            }
        }
        out
    }

    /// Whether `o` agrees with this preset in every group it holds (the list then shows it).
    pub fn matches(&self, o: &ExportOptions, doc: (u32, u32)) -> bool {
        self.apply(o, doc) == *o
    }
}

/// The presets of `kind`, with their places in the whole list.
pub fn of_kind(presets: &[ExportPreset], kind: FileKind) -> Vec<(usize, &ExportPreset)> {
    presets.iter().enumerate().filter(|(_, p)| p.kind == kind).collect()
}

/// A new preset's name: "Preset N", the lowest N not taken by `kind`'s (ours).
pub fn new_name(presets: &[ExportPreset], kind: FileKind) -> String {
    let taken = of_kind(presets, kind);
    (1..).map(|n| format!("Preset {n}")).find(|n| !taken.iter().any(|(_, p)| p.name == *n)).unwrap_or_default()
}

/// The page open over the settings.
#[derive(Clone, Debug, PartialEq)]
pub enum PresetPage {
    /// Add to presets: the name typed and the groups ticked; `asked` once a name taken was
    /// pressed OK on (a second OK puts the new one in its place).
    Add { name: String, groups: [bool; GROUPS], asked: bool },
    /// Edit preset: the row chosen (its place in the format's list) and the name typed for it.
    Edit { chosen: Option<usize>, name: String },
}

/// What a press on a page did, for the settings to follow.
pub enum PageDone {
    /// Still open.
    Open,
    Closed,
}

/// The page's pressed button `k`: the presets and the settings changed as it says.
pub fn press(
    page: &mut PresetPage,
    k: u8,
    presets: &mut Vec<ExportPreset>,
    kind: FileKind,
    options: &ExportOptions,
) -> PageDone {
    match page {
        PresetPage::Add { name, groups, asked } => {
            if (TICK..TICK + GROUPS as u8).contains(&k) {
                let g = usize::from(k - TICK);
                if items(kind).iter().any(|(i, _, live)| *i == g && *live)
                    && let Some(t) = groups.get_mut(g)
                {
                    *t = !*t;
                }
                return PageDone::Open;
            }
            match k {
                PAGE_CANCEL => PageDone::Closed,
                PAGE_OK => {
                    let name = name.trim().to_owned();
                    if name.is_empty() {
                        return PageDone::Open;
                    }
                    let same = presets.iter().position(|p| p.kind == kind && p.name == name);
                    if same.is_some() && !*asked {
                        // a name taken: asked again before it's put in its place
                        *asked = true;
                        return PageDone::Open;
                    }
                    let p = ExportPreset { name, kind, groups: *groups, options: options.clone() };
                    match same.and_then(|i| presets.get_mut(i)) {
                        Some(old) => *old = p,
                        None => presets.push(p),
                    }
                    PageDone::Closed
                }
                _ => PageDone::Open,
            }
        }
        PresetPage::Edit { chosen, name } => {
            let list: Vec<usize> = of_kind(presets, kind).into_iter().map(|(i, _)| i).collect();
            let at = chosen.and_then(|c| list.get(c).copied());
            match k {
                PAGE_OK | PAGE_CANCEL => return PageDone::Closed,
                RENAME => {
                    let typed = name.trim().to_owned();
                    let taken = list.iter().any(|i| Some(*i) != at && presets.get(*i).is_some_and(|p| p.name == typed));
                    if let Some(p) = at.and_then(|i| presets.get_mut(i))
                        && !typed.is_empty()
                        && !taken
                    {
                        p.name = typed;
                    }
                }
                SAVE => {
                    if let Some(p) = at.and_then(|i| presets.get_mut(i)) {
                        p.options = options.clone();
                    }
                }
                DELETE => {
                    if let Some(i) = at {
                        presets.remove(i);
                        let left = list.len().saturating_sub(1);
                        *chosen = chosen.filter(|_| left > 0).map(|c| c.min(left - 1));
                        *name = chosen
                            .and_then(|c| of_kind(presets, kind).get(c).map(|(_, p)| p.name.clone()))
                            .unwrap_or_default();
                    }
                }
                _ if k >= ROW => {
                    let c = usize::from(k - ROW);
                    if let Some(p) = list.get(c).and_then(|i| presets.get(*i)) {
                        *chosen = Some(c);
                        name.clone_from(&p.name);
                    }
                }
                _ => {}
            }
            PageDone::Open
        }
    }
}

/// The page's box over the settings dialog at `r` (ours: Add as tall as its items).
pub fn page_rect(r: R, page: &PresetPage, kind: FileKind) -> R {
    let (w, h) = match page {
        PresetPage::Add { .. } => (400.0, 112.0 + 22.0 * items(kind).len() as f32),
        PresetPage::Edit { .. } => (400.0, 92.0 + 22.0 * ROWS as f32),
    };
    R::new(r.x + (r.w - w) / 2.0, r.y + 60.0, w, h)
}

/// The page drawn over the settings (laid out as ours: the names measured, the places not).
pub fn draw_page(
    out: &mut Out,
    r: R,
    page: &PresetPage,
    presets: &[ExportPreset],
    kind: FileKind,
    th: &Theme,
    typing: Option<FieldId>,
) {
    let b = page_rect(r, page, kind);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    let (bar, _) = b.split_top(21.0);
    out.rect(bar, th.header);
    let title = if matches!(page, PresetPage::Add { .. }) { "Add to presets" } else { "Edit preset" };
    out.system_words(bar, title, TEXT, th.text_dim, Align::Centre);
    out.hit(b, Hit::Block);
    let button = |out: &mut Out, x: f32, y: f32, w: f32, label: &str, k: u8, chosen: bool| {
        let br = R::new(b.x + x, b.y + y, w, 21.0);
        out.round(br, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(br, label, TEXT, th.text, Align::Centre);
        out.hit(br, Hit::Toggle(ToggleId::Export(k)));
    };
    let field = |out: &mut Out, y: f32, text: &str| {
        let f = R::new(b.x + 100.0, b.y + y, 200.0, 20.0);
        out.rect(f, th.list);
        out.outline(f, th.splitter, 1.0, 0.0);
        if typing != Some(FieldId::DialogName) {
            out.clip(f);
            out.text(R::new(f.x + 4.0, f.y, f.w - 6.0, f.h), text, TEXT, th.text, Align::Left);
            out.unclip();
        }
        out.hit(f, Hit::Field(FieldId::DialogName));
    };
    button(out, 316.0, 30.0, 72.0, "OK", PAGE_OK, true);
    button(out, 316.0, 55.0, 72.0, "Cancel", PAGE_CANCEL, false);
    match page {
        PresetPage::Add { name, groups, asked } => {
            out.text(R::new(b.x + 12.0, b.y + 30.0, 86.0, 20.0), "Preset name:", TEXT, th.text, Align::Left);
            field(out, 30.0, name);
            if *asked {
                out.text(
                    R::new(b.x + 12.0, b.y + 54.0, 300.0, 18.0),
                    "That name is taken: OK again to replace it.",
                    TEXT,
                    th.text_dim,
                    Align::Left,
                );
            }
            out.text(
                R::new(b.x + 12.0, b.y + 80.0, 300.0, 18.0),
                "Items to be included in preset",
                TEXT,
                th.text,
                Align::Left,
            );
            for (n, (g, label, live)) in items(kind).into_iter().enumerate() {
                let y = b.y + 104.0 + 22.0 * n as f32;
                let tick = R::new(b.x + 20.0, y, 14.0, 14.0);
                out.rect(tick, th.list);
                out.outline(tick, th.separator, 1.0, 0.0);
                let on = live && groups.get(g).copied().unwrap_or(false);
                if on {
                    out.icon(tick, Icon::Check, 12.0, th.text);
                }
                out.text(
                    R::new(tick.right() + 6.0, y - 2.0, 260.0, 18.0),
                    label,
                    TEXT,
                    if live { th.text } else { th.text_disabled },
                    Align::Left,
                );
                if live {
                    out.hit(R::new(tick.x, y - 2.0, 280.0, 18.0), Hit::Toggle(ToggleId::Export(TICK + g as u8)));
                }
            }
        }
        PresetPage::Edit { chosen, name } => {
            let list = of_kind(presets, kind);
            let rows = R::new(b.x + 12.0, b.y + 30.0, 292.0, 22.0 * ROWS as f32);
            out.rect(rows, th.list);
            out.outline(rows, th.splitter, 1.0, 0.0);
            for (n, (_, p)) in list.iter().take(ROWS).enumerate() {
                let row = R::new(rows.x, rows.y + 22.0 * n as f32, rows.w, 22.0);
                if *chosen == Some(n) {
                    out.rect(row, th.chosen);
                }
                out.text(R::new(row.x + 6.0, row.y, row.w - 8.0, row.h), &p.name, TEXT, th.text, Align::Left);
                out.hit(row, Hit::Toggle(ToggleId::Export(ROW + n as u8)));
            }
            let y = 38.0 + 22.0 * ROWS as f32;
            out.text(R::new(b.x + 12.0, b.y + y, 86.0, 20.0), "Preset name:", TEXT, th.text, Align::Left);
            field(out, y, name);
            button(out, 316.0, 90.0, 72.0, "Change name", RENAME, false);
            button(out, 316.0, 115.0, 72.0, "Save", SAVE, false);
            button(out, 316.0, 140.0, 72.0, "Delete", DELETE, false);
        }
    }
}

/// A preset as kept with the settings.
pub fn preset_json(p: &ExportPreset) -> Value {
    let o = &p.options;
    let size = match o.size {
        OutputSize::Scale(s) => json!({ "scale": s }),
        OutputSize::Pixels(w, h) => json!({ "width": w, "height": h }),
        OutputSize::Dpi(d) => json!({ "dpi": d }),
    };
    json!({
        "name": p.name,
        "extension": p.kind.extension(),
        "groups": p.groups.to_vec(),
        "draft": o.draft, "text": o.text, "story": o.story, "folio": o.folio,
        "colour": ExpressionColour::ALL.iter().position(|c| *c == o.colour).unwrap_or(0),
        "icc": o.icc, "transparency": o.transparency,
        "layerTone": o.layer_tone, "toneByScale": o.tone_by_scale,
        "size": size,
        "unit": o.unit,
        "comic": o.comic,
        "quality": o.quality, "background": o.background,
        "smallWebp": o.small_webp, "webpQuality": o.webp_quality,
        "export": p.groups[G_WATERMARK].then(|| crate::settings::export_json(o)),
    })
}

/// A kept preset read back (none when it's not one), its watermark without its picture.
pub fn preset_of(v: &Value) -> Option<ExportPreset> {
    preset_of_with(v, &|_, _| None)
}

/// A kept preset read back (none when it's not one), its watermark's picture from `picture` (by
/// its kept file's key and name).
pub fn preset_of_with(
    v: &Value,
    picture: &dyn Fn(&str, &str) -> Option<crate::watermark::WatermarkPicture>,
) -> Option<ExportPreset> {
    let name = v.get("name")?.as_str()?.to_owned();
    let ext = v.get("extension")?.as_str()?;
    let kind = super::batch::BATCH_FORMATS.iter().map(|(k, _)| *k).find(|k| k.extension() == ext)?;
    let mut groups = [false; GROUPS];
    for (g, b) in groups.iter_mut().zip(v.get("groups")?.as_array()?) {
        *g = b.as_bool().unwrap_or(false);
    }
    let d = ExportOptions::default();
    let flag = |k: &str, or: bool| v.get(k).and_then(Value::as_bool).unwrap_or(or);
    let byte = |k: &str, or: u8| v.get(k).and_then(Value::as_u64).map_or(or, |q| q.clamp(1, 100) as u8);
    let size = v.get("size").and_then(|s| {
        let n = |k: &str| s.get(k).and_then(Value::as_f64);
        if let (Some(w), Some(h)) = (n("width"), n("height")) {
            Some(OutputSize::Pixels((w as u32).clamp(1, MAX_SIDE), (h as u32).clamp(1, MAX_SIDE)))
        } else if let Some(dpi) = n("dpi") {
            Some(OutputSize::Dpi((dpi as u32).clamp(OUTPUT_DPI.0, OUTPUT_DPI.1)))
        } else {
            n("scale").map(|p| OutputSize::Scale((p as f32).clamp(1.0, 1000.0)))
        }
    });
    let colour = v.get("colour").and_then(Value::as_u64).and_then(|i| ExpressionColour::ALL.get(i as usize).copied());
    let mut options = ExportOptions {
        draft: flag("draft", d.draft),
        text: flag("text", d.text),
        story: flag("story", d.story),
        folio: flag("folio", d.folio),
        colour: colour.unwrap_or(d.colour),
        icc: flag("icc", d.icc),
        transparency: flag("transparency", d.transparency),
        layer_tone: flag("layerTone", d.layer_tone),
        tone_by_scale: flag("toneByScale", d.tone_by_scale),
        size: size.unwrap_or(d.size),
        unit: v
            .get("unit")
            .and_then(Value::as_u64)
            .map_or(d.unit, |u| (u as usize).min(super::dialog::NEW_UNITS.len() - 1)),
        comic: flag("comic", d.comic),
        quality: byte("quality", d.quality),
        background: flag("background", d.background),
        small_webp: flag("smallWebp", d.small_webp),
        webp_quality: byte("webpQuality", d.webp_quality),
        ..d
    };
    if let Some(x) = v.get("export").filter(|_| groups[G_WATERMARK]) {
        crate::settings::export_of(x, &mut options, picture);
    }
    Some(ExportPreset { name, kind, groups, options })
}
