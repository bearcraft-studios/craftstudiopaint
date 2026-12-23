//! The export settings as a phone page (measured on WebP's): the preset with its buttons, then each
//! group under its heading, one setting a row, the output size's three choices with their numbers. Its
//! pages over it (GUESS: not seen on a phone) the same way: Add to presets, Edit preset, Watermark
//! settings with its preview at the top, Advanced color settings, the question before an export
//! without a watermark.

use super::super::dialog::{
    self, Dialog, EXPORT_BACKGROUND, EXPORT_DPI, EXPORT_DRAFT, EXPORT_FOLIO, EXPORT_ICC, EXPORT_PIXELS, EXPORT_PREVIEW,
    EXPORT_RANGE_LIST, EXPORT_RANGES, EXPORT_SCALE, EXPORT_STORY, EXPORT_TEXT, EXPORT_TRANSPARENCY,
    EXPORT_WEBP_QUALITY, EXPORT_WEBP_SIZE, ExportSettings,
};
use super::super::draw::{Align, Out, R};
use super::super::export_presets::{self as ep, PresetPage};
use super::super::hits::{Action, ChoiceId, FieldId, Hit, ScrollId, ToggleId};
use super::super::icons::Icon;
use super::super::theme::Theme;
use super::super::{FileKind, Ui, export_colour as ec, export_size, export_watermark as wm};
use super::form::{self, Button, CANCEL_OK, Form, GAP, HEAD, RIM, ROW, STACKED, TIGHT};
use super::{new_page, page, px};
use crate::files::OutputSize;
use crate::watermark::{TILE_DIRECTIONS, TILE_MODES};

/// A list (measured 745 px wide) and a half of it (437 px: Advanced color settings' button).
const LIST: f32 = px(745.0);
const HALF: f32 = px(437.0);
const BUTTON: f32 = px(64.0);
/// How far in a radio button's own setting stands (measured: under its words).
const UNDER: f32 = px(50.0);

fn toggle(k: u8) -> Option<Hit> {
    Some(Hit::Toggle(ToggleId::Export(k)))
}

fn list(k: u8) -> Option<ChoiceId> {
    Some(ChoiceId::AdjustList(k))
}

/// A page's Cancel and OK by their export buttons' numbers.
fn foot(cancel: u8, ok: u8) -> [Button<'static>; 2] {
    [("Cancel", Hit::Toggle(ToggleId::Export(cancel))), ("OK", Hit::Toggle(ToggleId::Export(ok)))]
}

/// Draws the settings' page, or the one open over it.
pub(super) fn draw(out: &mut Out, ui: &mut Ui, d: &Dialog, x: &ExportSettings, th: &Theme) {
    let id = ScrollId::Page;
    if x.no_picture_ask {
        let buttons = foot(wm::ASK_NO, wm::ASK_YES);
        let [(_, no), (_, yes)] = buttons;
        let text = "No watermark picture is chosen.\nExport without the watermark?";
        form::question(out, ui, crate::APP_NAME, text, &[("No", no), ("Yes", yes)], th);
    } else if x.colour_before.is_some() {
        let rows = |f: &mut Form<'_>| colours(f, x);
        form::page(out, ui, d, "Advanced color settings", id(page::SUB), &foot(ec::CANCEL, ec::OK), th, &rows);
    } else if x.watermark_before.is_some() {
        let h = preview_side(ui.area);
        let rows = |f: &mut Form<'_>| watermark(f, x, h);
        form::page(out, ui, d, "Watermark settings", id(page::SUB), &foot(wm::CANCEL, wm::OK), th, &rows);
    } else if let Some(open) = &x.preset_page {
        let buttons = foot(ep::PAGE_CANCEL, ep::PAGE_OK);
        match open {
            PresetPage::Add { name, groups, asked } => {
                let items = ep::items(x.kind);
                let rows = |f: &mut Form<'_>| new_page::add_export_preset(f, name, groups, *asked, &items);
                form::page(out, ui, d, "Add to presets", id(page::SUB), &buttons, th, &rows);
            }
            PresetPage::Edit { chosen, name } => {
                let rows = |f: &mut Form<'_>| edit_presets(f, x, *chosen, name);
                form::page(out, ui, d, "Edit preset", id(page::SUB), &buttons, th, &rows);
            }
        }
    } else {
        let rows = |f: &mut Form<'_>| settings(f, x);
        form::page(out, ui, d, x.title(), id(page::MAIN), &CANCEL_OK, th, &rows);
    }
}

/// A radio button with its number's box in one row (measured).
fn choice(f: &mut Form<'_>, on: bool, text: &str, k: u8, field: FieldId, shown: &str) {
    let r = f.place(ROW);
    f.radio_at(r.y + r.h / 2.0, r.right() - px(283.0) - TIGHT, on, text, toggle(k));
    f.y = r.bottom();
    f.number_at(r, "", shown, on.then_some(field), true);
}

fn settings(f: &mut Form<'_>, x: &ExportSettings) {
    let o = &x.options;
    let shown = |id: FieldId| dialog::export_field(x, id);
    f.caption("Preset:");
    let r = f.place(ROW);
    let step = BUTTON + TIGHT;
    let preset = x.preset_shown().and_then(|i| x.presets.get(i)).map_or("Custom", |p| p.name.as_str());
    f.list_at(R::new(r.x, r.y, (r.w - 2.0 * step).max(1.0), r.h), preset, list(ep::PRESET_LIST));
    for (k, icon, hit) in [(1.0, Icon::Save, ep::ADD), (0.0, Icon::Wrench, ep::EDIT)] {
        let b = R::new(r.right() - BUTTON - k * step, r.y, BUTTON, r.h);
        // (their ink 39 and 36 px tall)
        f.picture_button(b, icon, if hit == ep::ADD { px(40.0) } else { px(35.0) }, toggle(hit));
    }
    if x.kind != FileKind::Pdf {
        f.plain_heading("Preview");
        f.check_row(0.0, o.preview, "Preview rendering result on output", toggle(EXPORT_PREVIEW));
    }
    let quality = shown(FieldId::Adjust(0));
    match x.kind {
        FileKind::Jpeg => {
            f.plain_heading("JPEG settings");
            f.number_row("Quality:", &quality, Some(FieldId::Adjust(0)), true);
        }
        FileKind::Psd | FileKind::Psb => {
            f.plain_heading("Photoshop file settings");
            f.check_row(0.0, o.background, "Output as background", toggle(EXPORT_BACKGROUND));
        }
        FileKind::Webp => {
            f.plain_heading("WebP Settings");
            f.radio_row(!o.small_webp, "Prioritize quality", toggle(EXPORT_WEBP_QUALITY));
            f.radio_row(o.small_webp, "Prioritize file size", toggle(EXPORT_WEBP_SIZE));
            // (measured: its label under the radio buttons' words)
            f.x0 += UNDER;
            f.number_row("Quality:", &quality, o.small_webp.then_some(FieldId::Adjust(0)), true);
            f.x0 -= UNDER;
        }
        _ => {}
    }
    f.plain_heading("Output image");
    let pages = x.range.is_some();
    for (on, words, k) in [
        (o.draft, "Draft", Some(EXPORT_DRAFT)),
        (false, "Crop marks", None),
        (false, "Inner border", None),
        (o.text, "Text", Some(EXPORT_TEXT)),
        (pages && o.story, "Story Information", pages.then_some(EXPORT_STORY)),
        (pages && o.folio, "Folio", pages.then_some(EXPORT_FOLIO)),
        (false, "Camera path", None),
        (false, "Safety margin", None),
    ] {
        f.check_row(0.0, on, words, k.and_then(toggle));
    }
    // (measured: only a work's page has the row)
    if let Some(range) = x.range.and_then(|k| EXPORT_RANGES.get(usize::from(k)).copied()) {
        f.list_row("Export range:", LIST, range, list(EXPORT_RANGE_LIST), true);
    }
    f.plain_heading("Color");
    if x.has_transparency() {
        f.check_row(0.0, o.transparency, "Export transparency", toggle(EXPORT_TRANSPARENCY));
    }
    let top = f.y + f.lead;
    f.check_row(0.0, o.icc, "Embed ICC profile", toggle(EXPORT_ICC));
    let ink = f.th.text;
    let value = R::new(f.x0, top, f.x1 - f.x0, form::TICK);
    f.words(value, "sRGB IEC61966-2.1", ink, Align::Right);
    f.list_row("Expression color:", LIST, o.colour.name(), list(dialog::EXPORT_COLOUR_LIST), true);
    f.lead = STACKED;
    f.button_row(HALF, "Advanced color settings", toggle(ec::OPEN));
    size(f, x);
    f.plain_heading("Process when scaling");
    let process = if o.comic { "For comic" } else { "For illustration" };
    f.list_row("Process:", LIST, process, list(dialog::EXPORT_PROCESS_LIST), true);
    f.note(&["Scaled as one picture, or each layer's own."]);
    f.list_row("Rasterize:", LIST, "Prefer quality", None, true);
    f.plain_heading("Watermark");
    f.check_row(0.0, o.watermark.on, "Watermark", toggle(wm::ON));
    f.check_row(0.0, o.noise.on, "Noise pattern", toggle(wm::NOISE));
    f.lead = STACKED;
    // (measured: greyed until one of the two is on)
    let open = (o.watermark.on || o.noise.on).then_some(Hit::Toggle(ToggleId::Export(wm::OPEN)));
    f.button_row(f32::MAX, "Watermark settings", open);
}

/// The output size (measured): the scale with its number, the width and height with their unit's list
/// across under them, the resolution with its number; the ones not chosen greyed.
fn size(f: &mut Form<'_>, x: &ExportSettings) {
    let shown = |id: FieldId| dialog::export_field(x, id);
    let mode = match x.options.size {
        OutputSize::Scale(_) => 0,
        OutputSize::Pixels(..) => 1,
        OutputSize::Dpi(_) => 2,
    };
    f.plain_heading("Output size");
    let scale = FieldId::DialogAmount;
    choice(f, mode == 0, "Scale ratio from original data(%)", EXPORT_SCALE, scale, &shown(scale));
    f.radio_row(mode == 1, "Specify output size", toggle(EXPORT_PIXELS));
    for (words, id) in [("Width:", FieldId::DialogWidth), ("Height:", FieldId::DialogHeight)] {
        f.number_row(words, &shown(id), (mode == 1).then_some(id), true);
    }
    f.lead = STACKED;
    let r = f.place(ROW);
    let unit = dialog::NEW_UNITS.get(export_size::shown_unit(x)).map_or("px", |u| u.0);
    f.list_at(r, unit, if mode == 1 { list(export_size::UNIT_LIST) } else { None });
    let dpi = FieldId::DialogDpi;
    choice(f, mode == 2, "Specify resolution(dpi)", EXPORT_DPI, dpi, &shown(dpi));
}

/// Edit preset: this format's presets, the chosen one's name, its buttons.
fn edit_presets(f: &mut Form<'_>, x: &ExportSettings, chosen: Option<usize>, name: &str) {
    let row = px(50.0);
    let kept = ep::of_kind(&x.presets, x.kind);
    let r = f.place(row * ep::ROWS as f32 + 2.0 * RIM);
    f.out.rect(r, f.th.list);
    for (n, (_, p)) in kept.iter().take(ep::ROWS).enumerate() {
        let b = R::new(r.x, r.y + RIM + n as f32 * row, r.w, row);
        if chosen == Some(n) {
            f.out.rect(R::new(b.x + 2.0 * RIM, b.y + RIM, b.w - 4.0 * RIM, b.h - 2.0 * RIM), f.th.chosen_row);
        }
        let ink = f.th.text;
        f.words(R::new(b.x + TIGHT, b.y, (b.w - 2.0 * TIGHT).max(1.0), b.h), &p.name, ink, Align::Left);
        f.out.hit(b, Hit::Toggle(ToggleId::Export(ep::ROW + n as u8)));
    }
    f.caption("Preset name:");
    let r = f.place(ROW);
    f.field_at(r, name, Some(FieldId::DialogName));
    for (words, k) in [("Change name", ep::RENAME), ("Save", ep::SAVE), ("Delete", ep::DELETE)] {
        f.lead = TIGHT;
        f.button_row(px(257.0), words, toggle(k));
    }
}

/// The watermark's preview's side: the rows' width, at most half the body.
fn preview_side(a: R) -> f32 {
    (a.w - 2.0 * form::SIDE).min(form::body(a).h / 2.0).max(1.0)
}

impl Ui {
    /// Where the watermark page's preview stands, over the settings dialog at `dialog` or on the phone's
    /// page.
    pub(crate) fn watermark_view(&self, dialog: R) -> R {
        if !self.on_phone() {
            return wm::preview_rect(wm::page_rect(dialog));
        }
        let a = self.area;
        let scroll = self.scroll.get(&ScrollId::Page(page::SUB)).copied().unwrap_or(0.0);
        R::new(a.x + form::SIDE, form::body(a).y + HEAD - scroll, a.w - 2.0 * form::SIDE, preview_side(a))
    }
}

fn watermark(f: &mut Form<'_>, x: &ExportSettings, side: f32) {
    let w = &x.options.watermark;
    let shown = |id: u8| wm::field(x, id).unwrap_or_default();
    let view = f.place(side);
    wm::draw_preview(f.out, view, x, f.th);
    let name = w.picture.as_ref().map_or("None", |p| p.name.as_str());
    f.value_row("Image:", name);
    f.lead = STACKED;
    f.button_row(HALF, "Files", Some(Hit::Act(Action::WatermarkPicture)));
    f.list_row("Blending mode:", HALF, w.blend.name(), list(wm::BLEND_LIST), true);
    f.number_row("Opacity(%):", &shown(wm::OPACITY), Some(FieldId::Adjust(wm::OPACITY)), true);
    f.check_row(0.0, w.tiling, "Tiling", toggle(wm::TILING));
    let mode = TILE_MODES.iter().find(|m| m.0 == w.mode).map_or("", |m| m.1);
    let modes = if w.tiling { list(wm::MODE_LIST) } else { None };
    f.list_row("Tiling mode:", HALF, mode, modes, false);
    let direction = TILE_DIRECTIONS.iter().find(|m| m.0 == w.direction).map_or("", |m| m.1);
    let directions = if w.tiling { list(wm::DIRECTION_LIST) } else { None };
    f.list_row("Tiling direction:", HALF, direction, directions, false);
    f.check_row(0.0, x.options.noise.on, "Noise pattern", toggle(wm::NOISE));
    let strength = x.options.noise.on.then_some(FieldId::Adjust(wm::STRENGTH));
    f.number_row("Strength:", &shown(wm::STRENGTH), strength, true);
    f.lead = GAP;
    f.button_row(f32::MAX, "Reset transformation", toggle(wm::RESET));
}

/// Advanced color settings: the draft information's and the camera path's colours greyed (the app draws
/// neither), the layers' tone effect and its frequency.
fn colours(f: &mut Form<'_>, x: &ExportSettings) {
    let o = &x.options;
    f.plain_heading("Export settings for draft information");
    f.list_row("Crop marks/inner border/safety margins:", HALF, "Export in displayed colors", None, false);
    f.plain_heading("Export settings for tone");
    f.check_row(0.0, o.layer_tone, "Enable tone effect for layer", toggle(ec::LAYER_TONE));
    let [follow, by_scale] = ec::FREQUENCIES;
    let shown = if o.tone_by_scale { by_scale } else { follow };
    let frequencies = if o.layer_tone { list(ec::FREQUENCY_LIST) } else { None };
    f.list_row("Frequency:", LIST, shown, frequencies, false);
    f.plain_heading("Export settings for camera path");
    f.list_row("Camera path:", LIST, "Export in displayed colors", None, false);
}
