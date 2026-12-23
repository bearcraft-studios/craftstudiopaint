//! The editor's interface in egui: the core lays the whole window out (`Session::ui_frame`) and
//! this paints its shapes, hands it the pointer, the wheel and the keys, shows the text field it
//! asks for, and runs the system's file dialogs when it asks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use craftstudiopaint_core::applog::stall;
use craftstudiopaint_core::{
    FileCheck, FileKind, HeldKeys, Icon, Phase, PointerButtons, PointerEvent, PointerKind, Session, Shape, UiFrame,
    UiRequest, ui::Align,
};
use egui::epaint::FontColorTransferFunction;
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};

/// An `0xAARRGGBB` colour from the core.
pub fn argb(c: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8)
}

/// What the interface itself keeps: the pointers held, the window's last size, the pictures sent
/// to the GPU, the file last written.
#[derive(Default)]
pub struct UiState {
    /// The mouse's button is held.
    mouse_down: bool,
    /// The button held is the right or middle one (the modifier key settings say what it does).
    other_button: bool,
    /// Touches (and pens) held, and what each is.
    touches: Vec<(u64, PointerKind)>,
    /// The touches begun since the last frame, whether each is a pen (where the system says).
    begun: HashMap<u64, bool>,
    /// When the pointers were last read (the session's clock).
    read_at: f64,
    held: HeldKeys,
    /// The window's size and scale the core was last told.
    viewport: Option<(f32, f32, f32)>,
    fonts: bool,
    icons: HashMap<(Icon, u32), TextureHandle>,
    images: HashMap<u64, (u64, TextureHandle)>,
    /// The field shown last frame (to focus a new one).
    field_open: bool,
    /// The characters last reported selected in it.
    field_selection: Option<(u32, u32)>,
    /// The last selection of the canvas text the field took from the core.
    field_select_version: u64,
    /// The app should close.
    pub quit: bool,
    /// What the window's own title bar and edges asked of the window, for the app to do.
    pub window_ops: Vec<craftstudiopaint_core::WindowOp>,
    /// No system dialogs (the headless snapshot).
    pub headless: bool,
}

impl UiState {
    /// The window has a new screen (its GPU's device was lost): the fonts and the pictures sent to the
    /// one before are sent again.
    pub fn screen_made_again(&mut self) {
        self.fonts = false;
        self.icons.clear();
        self.images.clear();
        self.viewport = None;
        self.field_open = false;
    }

    /// The system took the mouse's press over (moving or resizing the window): its release won't
    /// come.
    pub fn release_mouse(&mut self) {
        self.mouse_down = false;
    }

    /// Whether a field is being typed in.
    pub fn typing(&self) -> bool {
        self.field_open
    }

    /// Touch `id` begins: a pen's, a finger's, or not known (then a touch with a pressure is a pen's).
    pub fn touch_begins(&mut self, id: u64, pen: Option<bool>) {
        match pen {
            Some(pen) => self.begun.insert(id, pen),
            None => self.begun.remove(&id),
        };
    }
}

pub fn editor(ui: &mut Ui, session: &Session, state: &mut UiState) {
    if !state.fonts {
        // the interface's faces, the core measuring its text with the same ones
        use craftstudiopaint_core::engine::text as t;
        ui.ctx().set_fonts(interface_fonts(t::interface_face(), t::words_face()));
        // the letters' pictures keep their edges as covered, whatever theme the system is in (egui's
        // dark one lit them more, its light one didn't): `text_passes` says how often each is laid
        ui.ctx().all_styles_mut(|s| s.visuals.text_options.color_transfer_function = FontColorTransferFunction::Off);
        state.fonts = true;
    }
    let screen = ui.max_rect();
    let ppp = ui.ctx().pixels_per_point();
    let size = (screen.width() * ppp, screen.height() * ppp, ppp);
    if state.viewport != Some(size) {
        session.set_viewport(size.0, size.1, ppp, 0.0, 0.0, 0.0, 0.0);
        state.viewport = Some(size);
    }
    if !state.field_open {
        keys(ui, session, state);
    }
    pointers(ui, session, state, ppp);
    let frame = session.ui_frame();
    // the window's edges show which way a press resizes it
    if let Some(edge) = frame.resize_edge {
        use craftstudiopaint_core::WindowEdge as E;
        ui.ctx().set_cursor_icon(match edge {
            E::North | E::South => egui::CursorIcon::ResizeVertical,
            E::East | E::West => egui::CursorIcon::ResizeHorizontal,
            E::NorthWest | E::SouthEast => egui::CursorIcon::ResizeNwSe,
            E::NorthEast | E::SouthWest => egui::CursorIcon::ResizeNeSw,
        });
    }
    paint(ui, session, state, &frame);
    field(ui, session, state, &frame);
    requests(session, state);
    // a stroke spraying while the pen is held still wants frames; a selection's border marches
    if session.tick() {
        ui.ctx().request_repaint();
    }
    let wake = session.ui_wake_after();
    if wake >= 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wake));
    }
}

/// The system's interface face (the menus', the tabs', the titles' and the tips' words); every other
/// word is in egui's proportional family, the palettes' and dialogs' face.
fn system_family() -> egui::FontFamily {
    egui::FontFamily::Name("system".into())
}

/// The interface's two families: `system`, the system's interface face, and `words`, the palettes'
/// and dialogs', each with the other's face and egui's own after it for the letters it hasn't.
fn interface_fonts(system: &'static [u8], words: &'static [u8]) -> egui::FontDefinitions {
    let mut fonts = egui::FontDefinitions::default();
    for (name, face) in [("system", system), ("words", words)] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(face).into());
    }
    let own = fonts.families.get(&egui::FontFamily::Proportional).cloned().unwrap_or_default();
    let led_by = |names: [&str; 2]| names.map(str::to_owned).into_iter().chain(own.iter().cloned()).collect::<Vec<_>>();
    fonts.families.insert(egui::FontFamily::Proportional, led_by(["words", "system"]));
    fonts.families.insert(system_family(), led_by(["system", "words"]));
    fonts
}

/// `r` with its edges on whole pixels, as the painter puts a filled rectangle's: a picture drawn in a
/// rimmed box keeps its place in it (a thumbnail half a pixel off sat a pixel high in its rim); a half
/// goes down and right, as the rectangle's did, whichever way the sums' last bit fell.
fn on_pixels(r: Rect, ppp: f32) -> Rect {
    let px = |v: f32| (v * ppp + 1e-3).round() / ppp;
    Rect::from_min_max(pos2(px(r.min.x), px(r.min.y)), pos2(px(r.max.x), px(r.max.y)))
}

/// A filled rectangle. One two pixels or less each way with square corners is laid on whole pixels as
/// its own mesh: egui draws a rectangle two pixels or less across as a line whose ends it pulls in a
/// quarter pixel each before rounding them, so a pixel-square one (the value boxes' corners) came out as
/// nothing. Every other one stays egui's, whose rounding the thin lines and boxes were placed by.
fn fill(painter: &egui::Painter, r: Rect, radius: f32, colour: Color32, ppp: f32) {
    let px = on_pixels(r, ppp);
    let small = r.width() * ppp <= 2.001 && r.height() * ppp <= 2.001;
    if radius > 0.0 || !small || px.width() <= 0.0 || px.height() <= 0.0 {
        painter.rect_filled(r, radius, colour);
    } else {
        let mut mesh = egui::Mesh::default();
        mesh.add_colored_rect(px, colour);
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// A circle's outline `width` thick centred on radius `rad`, as the core means it: egui strokes a
/// circle outside its path, so the path runs half the width in (the colour wheel's marker came out
/// 0.75 px too big all round).
fn ring(painter: &egui::Painter, centre: Pos2, rad: f32, width: f32, colour: Color32) {
    painter.circle_stroke(centre, (rad - width / 2.0).max(1e-3), Stroke::new(width, colour));
}

/// Paints the frame's shapes in order.
fn paint(ui: &Ui, session: &Session, state: &mut UiState, frame: &UiFrame) {
    let full = ui.max_rect();
    let mut painter = ui.painter().with_clip_rect(full);
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let o = full.min.to_vec2();
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y) + o, vec2(w, h));
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    for (i, s) in frame.shapes.iter().enumerate() {
        // (a palette or a menu of the phone layout coming up)
        let fading = (frame.fade_from as usize..frame.fade_to as usize).contains(&i);
        painter.set_opacity(if fading { frame.fade } else { 1.0 });
        match s {
            Shape::Rect { x, y, w, h, colour, radius } => {
                fill(&painter, r(*x, *y, *w, *h), *radius, argb(*colour), ppp);
            }
            Shape::Outline { x, y, w, h, colour, width, radius } => {
                let stroke = Stroke::new(*width, argb(*colour));
                painter.rect_stroke(r(*x, *y, *w, *h), *radius, stroke, egui::StrokeKind::Inside);
            }
            Shape::Line { x0, y0, x1, y1, colour, width } => {
                painter.line_segment([pos2(*x0, *y0) + o, pos2(*x1, *y1) + o], Stroke::new(*width, argb(*colour)));
            }
            Shape::Disc { x, y, r: rad, colour } => {
                painter.circle_filled(pos2(*x, *y) + o, *rad, argb(*colour));
            }
            Shape::Ring { x, y, r: rad, colour, width } => {
                ring(&painter, pos2(*x, *y) + o, *rad, *width, argb(*colour));
            }
            Shape::Text { x, y, w, h, text, size, colour, align, scale_x } => {
                let b = r(*x, *y, *w, *h);
                let clip = painter.clip_rect().intersect(b.expand(1.0));
                let look = Look { size: *size, colour: argb(*colour), system: in_system_face(frame, i) };
                words(&painter.with_clip_rect(clip), b, text, look, *align, *scale_x, text_passes(frame, i));
            }
            Shape::TextUp { x, y, w, h, text, size, colour } => {
                let b = r(*x, *y, *w, *h);
                let look = Look { size: *size, colour: argb(*colour), system: in_system_face(frame, i) };
                let (galley, tw) = set_line(&painter, text, look);
                let (th, down) = system_line(&painter, &galley, look);
                // turned a quarter to the left about its top left corner: it then runs up from there
                let at = pos2(b.center().x - th / 2.0 + down, b.center().y + tw / 2.0);
                let shape =
                    egui::epaint::TextShape::new(at, galley, argb(*colour)).with_angle(-std::f32::consts::FRAC_PI_2);
                let clip = painter.clip_rect().intersect(b.expand(1.0));
                for _ in 0..text_passes(frame, i) {
                    painter.with_clip_rect(clip).add(shape.clone());
                }
            }
            Shape::Glyph { x, y, w, h, icon, colour } => {
                let px = (w * ppp).round().clamp(1.0, 512.0) as u32;
                let tex = state.icons.entry((*icon, px)).or_insert_with(|| {
                    let mask = craftstudiopaint_core::ui::icons::mask(*icon, px);
                    let rgba: Vec<u8> = mask.iter().flat_map(|a| [255, 255, 255, *a]).collect();
                    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
                    ctx.load_texture(format!("icon {icon:?} {px}"), img, TextureOptions::LINEAR)
                });
                painter.image(tex.id(), r(*x, *y, *w, *h), whole, argb(*colour));
            }
            Shape::Image { x, y, w, h, id, version } => {
                let current = state.images.get(id).is_some_and(|(v, _)| v == version);
                if !current && let Some(img) = session.ui_image(*id) {
                    let size = [img.width as usize, img.height as usize];
                    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
                    match state.images.get_mut(id) {
                        Some((v, tex)) => {
                            tex.set(picture, TextureOptions::LINEAR);
                            *v = img.version;
                        }
                        None => {
                            let tex = ctx.load_texture(format!("image {id}"), picture, TextureOptions::LINEAR);
                            state.images.insert(*id, (img.version, tex));
                        }
                    }
                }
                if let Some((_, tex)) = state.images.get(id) {
                    painter.image(tex.id(), on_pixels(r(*x, *y, *w, *h), ppp), whole, Color32::WHITE);
                }
            }
            Shape::Checker { x, y, w, h, cell, a, b } => {
                let area = r(*x, *y, *w, *h);
                painter.rect_filled(area, 0.0, argb(*a));
                let cell = cell.max(1.0);
                let (cols, rows) = ((w / cell).ceil() as i32, (h / cell).ceil() as i32);
                let checker = painter.with_clip_rect(painter.clip_rect().intersect(area));
                for j in 0..rows.min(400) {
                    for i in 0..cols.min(400) {
                        if (i + j) % 2 == 1 {
                            let p = area.min + vec2(i as f32 * cell, j as f32 * cell);
                            checker.rect_filled(Rect::from_min_size(p, vec2(cell, cell)), 0.0, argb(*b));
                        }
                    }
                }
            }
            Shape::Clip { x, y, w, h } => painter = ui.painter().with_clip_rect(r(*x, *y, *w, *h).intersect(full)),
            Shape::Unclip => painter = ui.painter().with_clip_rect(full),
        }
    }
}

/// How often the frame's shape `i`, a text, is laid over itself (see [`passes`]).
fn text_passes(frame: &UiFrame, i: usize) -> usize {
    passes(in_system_face(frame, i), craftstudiopaint_core::engine::text::words_face_is_built_in())
}

/// How often a text is laid over itself, the letters' pictures keeping their edges as covered (`c`):
/// once in the system's faces, as measured (at 150 %: "Tool Group" 85 lit pixels' worth where twice
/// made 123, the New dialog's title 50 for 65; the palettes' and dialogs' words in their own face
/// twice 1.2 times as lit as measured, once 0.9); the palettes' and dialogs' words twice where they
/// are in the built-in face, which lights an edge `2c - c²` over what is under it, as those words were
/// measured against a thinner face (and as egui's dark theme lit them).
fn passes(system_face: bool, words_built_in: bool) -> usize {
    if system_face {
        1
    } else if words_built_in {
        2
    } else {
        1
    }
}

/// Whether the frame's shape `i`, a text, is in the system's interface face: a menu's word, or a
/// tab's, a title's or a tip's (see `UiFrame::system_face`).
fn in_system_face(frame: &UiFrame, i: usize) -> bool {
    u32::try_from(i)
        .is_ok_and(|i| frame.system_text.binary_search(&i).is_ok() || frame.system_face.binary_search(&i).is_ok())
}

/// How a line of words looks: its size, its colour and whether it is in the system's interface face
/// (else in the palettes' and dialogs').
#[derive(Clone, Copy)]
struct Look {
    size: f32,
    colour: Color32,
    system: bool,
}

impl Look {
    fn font(self) -> FontId {
        FontId::new(self.size, if self.system { system_family() } else { egui::FontFamily::Proportional })
    }
}

/// One line of words in box `b`, set across by `align` and centred up and down, `scale_x` times as
/// wide where the core squeezes it (about the edge or middle it is set by), laid `passes` times
/// (see `text_passes`); where it went.
fn words(
    painter: &egui::Painter,
    b: Rect,
    text: &str,
    look: Look,
    align: Align,
    scale_x: Option<f32>,
    passes: usize,
) -> Rect {
    let (at, anchor) = match align {
        Align::Left => (pos2(b.left(), b.center().y), Align2::LEFT_CENTER),
        Align::Centre => (b.center(), Align2::CENTER_CENTER),
        Align::Right => (pos2(b.right(), b.center().y), Align2::RIGHT_CENTER),
    };
    let (galley, wide) = set_line(painter, text, look);
    let (galley, wide) = match scale_x {
        Some(k) if k.is_finite() && k > 0.0 && (k - 1.0).abs() > 1e-6 => {
            (std::sync::Arc::new(squeezed(&galley, k)), wide * k)
        }
        _ => (galley, wide),
    };
    let (tall, down) = system_line(painter, &galley, look);
    let rect = anchor.anchor_size(at, vec2(wide, tall));
    // the line's top on a whole pixel (as the painter puts a text's), the letters then from there down
    let top = egui::emath::GuiRounding::round_to_pixels(rect.min, painter.ctx().pixels_per_point());
    for _ in 0..passes {
        painter.galley(top + vec2(0.0, down), std::sync::Arc::clone(&galley), look.colour);
    }
    rect
}

/// `text` laid out on one line, and how wide it is: its letters on whole pixels where the system sets
/// them so (`letter_advances`), else as the face spaces them.
fn set_line(painter: &egui::Painter, text: &str, look: Look) -> (std::sync::Arc<egui::Galley>, f32) {
    let ppp = painter.ctx().pixels_per_point();
    match craftstudiopaint_core::letter_advances(look.system, text, look.size * ppp) {
        Some(letters) => {
            let wide = letters.iter().map(|l| l.whole).sum::<f32>() / ppp;
            (painter.layout_job(on_whole_pixels(text, look, None, &letters, ppp)), wide)
        }
        None => {
            let galley = painter.layout_no_wrap(text.to_owned(), look.font(), look.colour);
            let wide = galley.size().x;
            (galley, wide)
        }
    }
}

/// A line whose letters start a whole number of pixels apart: each its own section (so that egui's
/// kerning has no pairs to move), moved on from the one before by what rounding its advance left.
fn on_whole_pixels(
    text: &str,
    look: Look,
    line_height: Option<f32>,
    letters: &[craftstudiopaint_core::engine::text::LetterAdvance],
    ppp: f32,
) -> egui::text::LayoutJob {
    use egui::text::{ByteIndex, LayoutJob, LayoutSection, TextFormat};
    let format = TextFormat { line_height, ..TextFormat::simple(look.font(), look.colour) };
    let mut job = LayoutJob { text: text.to_owned(), ..LayoutJob::default() };
    let mut left = 0.0;
    for ((at, c), letter) in text.char_indices().zip(letters) {
        job.sections.push(LayoutSection {
            leading_space: left / ppp,
            byte_range: ByteIndex(at)..ByteIndex(at + c.len_utf8()),
            format: format.clone(),
        });
        left = letter.whole - letter.natural;
    }
    job
}

/// How far under its top a line's letters stand (none without letters).
fn baseline(galley: &egui::Galley) -> Option<f32> {
    galley.rows.first().and_then(|r| r.row.glyphs.first().map(|g| r.pos.y + g.pos.y))
}

/// The line the interface's words stand on, whichever face they're in: as tall as the system's face
/// sets it at `look`'s size, and how much lower in it `galley` has to go for its letters to stand
/// where that face's do (every word's place was measured from the letters' foot; the palettes' and
/// dialogs' face has less room over its letters).
fn system_line(painter: &egui::Painter, galley: &egui::Galley, look: Look) -> (f32, f32) {
    let tall = galley.size().y;
    if look.system {
        return (tall, 0.0);
    }
    let line = painter.layout_no_wrap("x".to_owned(), Look { system: true, ..look }.font(), look.colour);
    match (baseline(&line), baseline(galley)) {
        (Some(theirs), Some(ours)) => (line.size().y, theirs - ours),
        _ => (tall, 0.0),
    }
}

/// A one-line field's text laid out as the dialogs' words are, see-through, in a line as tall as the
/// system's face sets it (its caret and its selection's box).
fn field_line(painter: &egui::Painter, text: &str, look: Look) -> std::sync::Arc<egui::Galley> {
    let ppp = painter.ctx().pixels_per_point();
    let look = Look { colour: Color32::TRANSPARENT, ..look };
    let tall = painter.layout_no_wrap("x".to_owned(), Look { system: true, ..look }.font(), look.colour).size().y;
    let letters = craftstudiopaint_core::letter_advances(look.system, text, look.size * ppp);
    let mut job = match letters {
        Some(letters) if !text.is_empty() => on_whole_pixels(text, look, Some(tall), &letters, ppp),
        _ => {
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), look.font(), look.colour, f32::INFINITY);
            job.sections.iter_mut().for_each(|s| s.format.line_height = Some(tall));
            job
        }
    };
    job.break_on_newline = false;
    painter.layout_job(job)
}

/// `galley` with only its letters' triangles (a text field's selection box left out).
fn letters_only(galley: &egui::Galley) -> egui::Galley {
    let mut g = galley.clone();
    for placed in &mut g.rows {
        let mut row = (*placed.row).clone();
        let letters = row.visuals.glyph_vertex_range.clone();
        let mesh = &mut row.visuals.mesh;
        let kept =
            mesh.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|&v| letters.contains(&(v as usize))));
        mesh.indices = kept.flatten().copied().collect();
        placed.row = std::sync::Arc::new(row);
    }
    g
}

/// `galley` `k` times as wide across from its left: its rows' places and their letters' pictures
/// (the font's own pictures, kept in their atlas, drawn narrower).
fn squeezed(galley: &egui::Galley, k: f32) -> egui::Galley {
    let across = |r: Rect| Rect::from_x_y_ranges(r.min.x * k..=r.max.x * k, r.y_range());
    let mut g = galley.clone();
    for placed in &mut g.rows {
        placed.pos.x *= k;
        let mut row = (*placed.row).clone();
        for v in &mut row.visuals.mesh.vertices {
            v.pos.x *= k;
        }
        row.visuals.mesh_bounds = across(row.visuals.mesh_bounds);
        row.size.x *= k;
        for glyph in &mut row.glyphs {
            glyph.pos.x *= k;
            glyph.advance_width *= k;
        }
        placed.row = std::sync::Arc::new(row);
    }
    g.rect = across(g.rect);
    g.mesh_bounds = across(g.mesh_bounds);
    g
}

/// The text field the core asks for, over its box: typing goes to it, Enter or a press elsewhere
/// takes it, Escape drops it.
fn field(ui: &mut Ui, session: &Session, state: &mut UiState, frame: &UiFrame) {
    let Some(f) = &frame.field else {
        state.field_open = false;
        state.field_selection = None;
        return;
    };
    let origin = ui.max_rect().min;
    let rect = Rect::from_min_size(origin + vec2(f.x, f.y), vec2(f.w, f.h));
    let mut text = f.text.clone();
    let mut done = None;
    egui::Area::new(egui::Id::unique("core field")).fixed_pos(rect.min).order(egui::Order::Foreground).show(
        ui.ctx(),
        |ui| {
            ui.visuals_mut().text_cursor.stroke.color = argb(f.caret);
            if f.multiline {
                // a text typed on the canvas: the core draws its selected characters
                ui.visuals_mut().selection.bg_fill = egui::Color32::TRANSPARENT;
            }
            // a text typed on the canvas: Enter makes a new line
            let edit = if f.multiline {
                egui::TextEdit::multiline(&mut text).desired_rows(1)
            } else {
                egui::TextEdit::singleline(&mut text)
            };
            let look = Look { size: f.size, colour: argb(f.colour), system: false };
            // a one-line field's letters are laid here, twice as the dialogs' words are (`text_passes`),
            // on the line those stand on; the field's own, see-through, keep their places in it
            let mut lay = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| field_line(ui.painter(), text.as_str(), look);
            let edit = if f.multiline {
                edit.text_color(argb(f.colour))
            } else {
                edit.text_color(Color32::TRANSPARENT).layouter(&mut lay)
            };
            let edit = edit
                .desired_width(rect.width() - 8.0)
                .font(look.font())
                .background_color(argb(f.background))
                .margin(egui::Margin::symmetric(4, 2))
                .min_size(rect.size());
            let output = ui.allocate_ui(rect.size(), |ui| edit.show(ui)).inner;
            if !f.multiline {
                let painter = ui.painter_at(output.text_clip_rect.expand(1.0));
                let (_, down) = system_line(&painter, &output.galley, look);
                let letters = std::sync::Arc::new(letters_only(&output.galley));
                let at = output.galley_pos + vec2(-output.galley.rect.left(), down);
                for _ in 0..passes(false, craftstudiopaint_core::engine::text::words_face_is_built_in()) {
                    painter.galley_with_override_text_color(at, std::sync::Arc::clone(&letters), look.colour);
                }
            }
            // characters selected on the canvas (a drag over the text), or those a one-line field
            // opens with: the field selects them
            if f.select_version != state.field_select_version || (!state.field_open && !f.multiline) {
                state.field_select_version = f.select_version;
                let mut s = output.state.clone();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(f.select_from as usize),
                    egui::text::CCursor::new(f.select_to as usize),
                )));
                s.store(ui.ctx(), output.response.response.id);
                state.field_selection = Some((f.select_from, f.select_to));
            }
            let response = output.response.response;
            if !state.field_open {
                response.request_focus();
                state.field_open = true;
            }
            if response.changed() {
                session.set_field_text(text.clone());
            }
            // the characters selected (a text typed on the canvas styles them)
            if let Some(range) = output.cursor_range {
                let (a, b) = (range.primary.index.0, range.secondary.index.0);
                let sel = (a.min(b) as u32, a.max(b) as u32);
                if state.field_selection != Some(sel) {
                    state.field_selection = Some(sel);
                    session.set_field_selection(sel.0, sel.1);
                }
            }
            if response.lost_focus() {
                let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if f.multiline && !escape {
                    // a text typed on the canvas stays while the palettes are used: the core ends
                    // it (a press on the canvas, its keep or drop buttons)
                    response.request_focus();
                } else {
                    done = Some(!escape);
                }
            }
        },
    );
    if let Some(commit) = done {
        session.field_done(commit);
        state.field_open = false;
        state.field_selection = None;
    }
}

/// A key's name as the core knows it.
fn key_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::Minus => "Minus",
        Key::Plus | Key::Equals => "Plus",
        Key::Semicolon => "Semicolon",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Escape => "Escape",
        Key::Enter => "Enter",
        Key::Delete => "Delete",
        Key::Backspace => "Backspace",
        Key::Tab => "Tab",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        other => {
            let name = other.name();
            if name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic()) {
                name
            } else {
                return None;
            }
        }
    })
}

/// Hands the keys to the core: the ones held (they change what the pen does), each press and each
/// let-go.
fn keys(ui: &mut Ui, session: &Session, state: &mut UiState) {
    let (held, events) = ui.input(|i| {
        let held = HeldKeys {
            space: i.key_down(egui::Key::Space),
            shift: i.modifiers.shift,
            ctrl: i.modifiers.ctrl || i.modifiers.command,
            alt: i.modifiers.alt,
        };
        (held, i.events.clone())
    });
    if held != state.held {
        state.held = held;
        session.set_held_keys(held);
    }
    for event in events {
        if let egui::Event::Key { key, pressed, modifiers, .. } = event
            && let Some(name) = key_name(key)
        {
            if pressed {
                session.key(name.to_owned(), modifiers.ctrl || modifiers.command, modifiers.shift, modifiers.alt);
            } else {
                session.key_up(name.to_owned());
            }
        }
    }
}

/// The longest two samples of a frame are taken to be apart, seconds: a pen or mouse that tells 125 a
/// second.
const SAMPLE_APART: f64 = 0.008;

/// How far apart (seconds) the `count` samples of a frame `since` the last one are taken to be.
fn samples_apart(since: f64, count: usize) -> f64 {
    (since / count.max(1) as f64).clamp(0.0, SAMPLE_APART)
}

/// Whether an event is a pointer's sample.
fn is_sample(event: &egui::Event) -> bool {
    matches!(event, egui::Event::Touch { .. } | egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. })
}

/// Hands the pointers to the core, in screen pixels: it decides what is the interface's and what
/// the canvas's.
fn pointers(ui: &mut Ui, session: &Session, state: &mut UiState, ppp: f32) {
    let events = ui.input(|i| i.events.clone());
    let origin = ui.max_rect().min;
    // the samples of a frame come together: each is given its time, evenly up to now and none before the
    // last frame's (a stroke's speed is told by them)
    let now = session.now();
    let mut left = events.iter().filter(|e| is_sample(e)).count();
    let apart = samples_apart(now - state.read_at, left);
    state.read_at = now;
    let px = |p: Pos2| ((p.x - origin.x) * ppp, (p.y - origin.y) * ppp);
    for event in events {
        if is_sample(&event) {
            left -= 1;
        }
        let time = now - left as f64 * apart;
        let send = |id: u64, phase: Phase, kind: PointerKind, at: Pos2, pressure: f32| {
            let (x, y) = px(at);
            session.pointer(PointerEvent::new(id, phase, kind, x, y, pressure, 0.0, time));
        };
        match event {
            egui::Event::Touch { id, phase, pos, force, .. } => {
                let key = id.0;
                if phase == egui::TouchPhase::Start {
                    // what it is as it begins, to its lift (a pen lifting tells no pressure)
                    let pen = state.begun.remove(&key).unwrap_or(force.is_some());
                    state.touches.retain(|t| t.0 != key);
                    state.touches.push((key, if pen { PointerKind::Pen } else { PointerKind::Touch }));
                }
                let Some(&(_, kind)) = state.touches.iter().find(|t| t.0 == key) else { continue };
                let phase = match phase {
                    egui::TouchPhase::Start => Phase::Down,
                    egui::TouchPhase::Move => Phase::Move,
                    egui::TouchPhase::End => Phase::Up,
                    egui::TouchPhase::Cancel => Phase::Cancel,
                };
                if matches!(phase, Phase::Up | Phase::Cancel) {
                    state.touches.retain(|t| t.0 != key);
                }
                // a pen without a pressure at a sample presses with none
                let pressure = if kind == PointerKind::Pen { force.unwrap_or(0.0) } else { 1.0 };
                send(key, phase, kind, pos, pressure);
            }
            // the mouse (touches also come as a simulated mouse: those are left out)
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. }
                if state.touches.is_empty() =>
            {
                if pressed && !state.mouse_down {
                    state.mouse_down = true;
                    send(0, Phase::Down, PointerKind::Mouse, pos, 1.0);
                } else if !pressed && state.mouse_down && !state.other_button {
                    state.mouse_down = false;
                    send(0, Phase::Up, PointerKind::Mouse, pos, 1.0);
                }
            }
            // the right and middle buttons: a press the modifier key settings say what to do with
            egui::Event::PointerButton {
                pos,
                button: button @ (egui::PointerButton::Secondary | egui::PointerButton::Middle),
                pressed,
                ..
            } if state.touches.is_empty() => {
                if pressed && !state.mouse_down {
                    let right = button == egui::PointerButton::Secondary;
                    session.set_pointer_buttons(PointerButtons { right, middle: !right, ..PointerButtons::default() });
                    state.mouse_down = true;
                    state.other_button = true;
                    send(0, Phase::Down, PointerKind::Mouse, pos, 1.0);
                } else if !pressed && state.mouse_down && state.other_button {
                    state.mouse_down = false;
                    state.other_button = false;
                    send(0, Phase::Up, PointerKind::Mouse, pos, 1.0);
                    session.set_pointer_buttons(PointerButtons::default());
                }
            }
            egui::Event::PointerMoved(pos) if state.touches.is_empty() => {
                if state.mouse_down {
                    send(0, Phase::Move, PointerKind::Mouse, pos, 1.0);
                } else {
                    let (x, y) = px(pos);
                    session.hover(x, y);
                }
            }
            // past the window's edge with the button held: its moves and its release still come
            egui::Event::PointerGone if state.mouse_down => {}
            // another window took the focus: the release may never come
            egui::Event::WindowFocused(false) if state.mouse_down => {
                state.mouse_down = false;
                session.pointer_lost(0);
                if std::mem::take(&mut state.other_button) {
                    session.set_pointer_buttons(PointerButtons::default());
                }
            }
            // the pointer left the window: nothing lit, no tooltip
            egui::Event::PointerGone => session.hover_gone(),
            egui::Event::MouseWheel { delta, unit, modifiers, .. } => {
                // with Shift some systems turn the wheel sideways
                let d = if delta.y == 0.0 && modifiers.shift { delta.x } else { delta.y };
                let notches = match unit {
                    egui::MouseWheelUnit::Point => d / 120.0,
                    // (a notch is one line)
                    egui::MouseWheelUnit::Line => d,
                    egui::MouseWheelUnit::Page => d,
                };
                let at = ui.input(|i| i.pointer.hover_pos()).unwrap_or(origin);
                let (x, y) = px(at);
                session.wheel(x, y, notches, modifiers.shift);
            }
            _ => {}
        }
    }
}

/// Writes `bytes` whole (the core's way: a file beside the target, synced, then over it).
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    craftstudiopaint_core::saving::write_whole(path, bytes)
}

fn file_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned()
}

/// When the file was last changed, in milliseconds, as the core compares it.
fn changed_at(m: &std::fs::Metadata) -> Option<i64> {
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    i64::try_from(t.as_millis()).ok()
}

/// Reads the file at `path`, the core told when it was last changed (asked before it is read: a change
/// made meanwhile is noticed later).
fn read_file(session: &Session, path: &Path) -> std::io::Result<Vec<u8>> {
    let time = std::fs::metadata(path).ok().as_ref().and_then(changed_at);
    let bytes = std::fs::read(path)?;
    session.file_time(time);
    Ok(bytes)
}

/// Writes one of the user's documents whole, the core told when that was.
fn write_document(session: &Session, path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_whole(path, bytes)?;
    session.file_time(std::fs::metadata(path).ok().as_ref().and_then(changed_at));
    Ok(())
}

/// Whether another program changed the file at `path` (the document's own, or a work's `name`) since it
/// was read or written here: the core asks what to do then, and it isn't written over.
fn changed_outside(session: &Session, path: &Path, name: &str) -> bool {
    // (one that is gone is written anew)
    let Ok(m) = std::fs::metadata(path) else { return false };
    match session.changed_outside(name.to_owned(), Some(m.len()), changed_at(&m)) {
        FileCheck::Same => false,
        FileCheck::Changed => true,
        FileCheck::Read => std::fs::read(path).is_ok_and(|bytes| session.looked_at(name.to_owned(), bytes)),
    }
}

/// Reads the file at `path` and opens it (beside the documents open).
pub fn open_path(session: &Session, path: &Path) {
    match read_file(session, path) {
        Ok(bytes) => {
            session.open_file_at(file_name(path), path.to_string_lossy().into_owned(), bytes);
        }
        Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(path))),
    }
}

/// Reads a file dropped on the window and hands it to the core (a sub tool file is brought in,
/// anything else opens beside the documents).
pub fn drop_path(session: &Session, path: &Path) {
    match read_file(session, path) {
        Ok(bytes) => {
            session.drop_file(file_name(path), path.to_string_lossy().into_owned(), bytes);
        }
        Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(path))),
    }
}

/// Reads the files at `paths` and hands them together to the core's sub tool import (one notice tells
/// what came in); one that can't be read, or is larger than the core takes, is named in it.
pub fn import_sub_tool_paths(session: &Session, paths: &[PathBuf]) {
    let (mut names, mut files, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for path in paths {
        let name = file_name(path);
        let large = std::fs::metadata(path).is_ok_and(|m| m.len() > craftstudiopaint_core::SUB_TOOL_FILE_LIMIT);
        if large {
            unread.push(format!("{name}: it is larger than the app takes."));
            continue;
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                names.push(name);
                files.push(bytes);
            }
            Err(e) => unread.push(format!("{name}: it couldn't be read: {e}")),
        }
    }
    session.import_sub_tool_files(names, files, unread);
}

/// Runs what the core asked for: the system's open and save dialogs, leaving.
fn requests(session: &Session, state: &mut UiState) {
    for r in session.take_requests() {
        // (a system dialog may stand open: the interface isn't stuck meanwhile)
        if !matches!(r, UiRequest::Quit | UiRequest::Window { .. }) {
            stall::at(stall::Doing::Asked);
        }
        match r {
            UiRequest::Quit => state.quit = true,
            UiRequest::ShareLog => {
                let name = craftstudiopaint_core::applog::shared_log_name();
                let picked = rfd::FileDialog::new().add_filter("Text", &["txt"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                if !craftstudiopaint_core::applog::write_log_to_share(path.to_string_lossy().into_owned()) {
                    session.tell(craftstudiopaint_core::applog::share_log_failed());
                }
            }
            _ if state.headless => {}
            UiRequest::Window { op } => state.window_ops.push(op),
            UiRequest::Open => {
                // our project files, .clip documents, and pictures made elsewhere
                let ext = FileKind::Project.extension();
                let old = craftstudiopaint_core::old_project_extension();
                let clip = FileKind::Clip.extension();
                let picked = rfd::FileDialog::new()
                    .add_filter(
                        "All supported files",
                        &[ext, old.as_str(), clip, "cmc", "png", "psd", "psb", "jpg", "jpeg"],
                    )
                    .add_filter(craftstudiopaint_core::APP_NAME, &[ext, old.as_str()])
                    .add_filter(".clip", &[clip])
                    .add_filter("Management file", &["cmc"])
                    .add_filter("PNG", &["png"])
                    .add_filter("JPEG", &["jpg", "jpeg"])
                    .add_filter("Photoshop Document", &["psd"])
                    .add_filter("Photoshop Big Document", &["psb"])
                    .pick_file();
                let Some(path) = picked else { continue };
                open_path(session, &path);
            }
            UiRequest::OpenLocation { location } => open_path(session, Path::new(&location)),
            UiRequest::ImportSubTool => {
                // the measured filters: all, sub tools, tool groups, Photoshop brushes; several files
                // at once, and a .zip of them, are taken too
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported formats", &["sut", "sutg", "abr", "zip"])
                    .add_filter("Tool file", &["sut"])
                    .add_filter("Tool group file", &["sutg"])
                    .add_filter("Photoshop brush file", &["abr"])
                    .add_filter("Archive of tool files", &["zip"])
                    .pick_files();
                let Some(paths) = picked else { continue };
                import_sub_tool_paths(session, &paths);
            }
            UiRequest::ImportColourSet => {
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported formats", &["cls", "aco"])
                    .add_filter("Color set file", &["cls"])
                    .add_filter("Swatch file", &["aco"])
                    .pick_file();
                let Some(path) = picked else { continue };
                if std::fs::metadata(&path).is_ok_and(|m| m.len() > craftstudiopaint_core::COLOUR_FILE_LIMIT) {
                    session.tell(craftstudiopaint_core::cls::too_large(&file_name(&path)));
                    continue;
                }
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        session.import_colour_set(file_name(&path), bytes);
                    }
                    Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(&path))),
                }
            }
            UiRequest::ExportColourSet { name } => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Color set file", &["cls"])
                    .add_filter("Swatch file", &["aco"])
                    .set_file_name(&name)
                    .save_file();
                let Some(path) = picked else { continue };
                match session.colour_set_file(file_name(&path)) {
                    Ok(bytes) => {
                        if let Err(e) = write_whole(&path, &bytes) {
                            session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                        }
                    }
                    Err(e) => session.tell(e.to_string()),
                }
            }
            UiRequest::ImportWorkspace => {
                let picked =
                    rfd::FileDialog::new().add_filter("Workspace file", &["craftworkspace", "spws"]).pick_file();
                let Some(path) = picked else { continue };
                let name = file_name(&path);
                if std::fs::metadata(&path).is_ok_and(|m| m.len() > craftstudiopaint_core::WORKSPACE_FILE_LIMIT) {
                    session.tell(format!("{name} is larger than a workspace file can be."));
                    continue;
                }
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        session.import_workspace(name, bytes);
                    }
                    Err(e) => session.tell(format!("{name} couldn't be read: {e}")),
                }
            }
            UiRequest::ExportWorkspace { name } => {
                let picked = rfd::FileDialog::new()
                    .add_filter("Workspace file", &["craftworkspace"])
                    .set_file_name(&name)
                    .save_file();
                let Some(path) = picked else { continue };
                if let Err(e) = write_whole(&path, &session.workspace_file(file_name(&path))) {
                    session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                }
            }
            UiRequest::ExportSubTool { name } => {
                let picked = rfd::FileDialog::new().add_filter("Tool file", &["sut"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                match session.sub_tool_file() {
                    Ok(bytes) => {
                        if let Err(e) = write_whole(&path, &bytes) {
                            session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                        }
                    }
                    Err(e) => session.tell(e.to_string()),
                }
            }
            UiRequest::ChooseExport { name, kind } => {
                let filter = match kind {
                    FileKind::Png => "PNG",
                    FileKind::Jpeg => "JPEG",
                    FileKind::Bmp => "BMP",
                    FileKind::Tiff => "TIFF",
                    FileKind::Tga => "Targa",
                    FileKind::Webp => "WebP",
                    FileKind::Psb => "Photoshop Big Document",
                    FileKind::Pdf => "PDF",
                    FileKind::Gif => "GIF",
                    FileKind::Apng => "APNG",
                    FileKind::Avi => "AVI",
                    FileKind::WebpAnim => "WebP",
                    _ => "Photoshop Document",
                };
                let picked =
                    rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                session.export_chosen(file_name(&path), path.to_string_lossy().into_owned(), kind);
            }
            UiRequest::ExportToolGroup { name } => {
                let picked =
                    rfd::FileDialog::new().add_filter("Tool group file", &["sutg"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                match session.tool_group_file() {
                    Ok(bytes) => {
                        if let Err(e) = write_whole(&path, &bytes) {
                            session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                        }
                    }
                    Err(e) => session.tell(e.to_string()),
                }
            }
            UiRequest::ChooseFolder => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else {
                    // what waited on it stays undone
                    session.save_cancelled();
                    continue;
                };
                let shown = folder.to_string_lossy().into_owned();
                session.folder_chosen(shown.clone(), shown);
            }
            UiRequest::SaveInFolder { folder, name, kind } => {
                let path = std::path::Path::new(&folder).join(&name);
                let ok = match session.file_bytes(kind) {
                    Ok(bytes) => match write_whole(&path, &bytes) {
                        Ok(()) => true,
                        Err(e) => {
                            session.tell(format!("{name} couldn't be saved: {e}"));
                            false
                        }
                    },
                    Err(e) => {
                        session.tell(e.to_string());
                        false
                    }
                };
                session.saved_in_folder(ok);
            }
            UiRequest::WriteInFolder { folder, name } => {
                // (a name may lead with a folder of its own inside the one given: made when missing)
                let path = Path::new(&folder).join(&name);
                if changed_outside(session, &path, &name) {
                    continue;
                }
                let ok = match session.folder_bytes(name.clone()) {
                    Ok(bytes) => {
                        let made = path.parent().map_or(Ok(()), std::fs::create_dir_all);
                        match made.and_then(|()| write_document(session, &path, &bytes)) {
                            Ok(()) => true,
                            Err(e) => {
                                session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                                false
                            }
                        }
                    }
                    Err(e) => {
                        session.tell(e.to_string());
                        false
                    }
                };
                session.written_in_folder(name, ok);
            }
            UiRequest::ImportPages => {
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported files", &["clip", "png", "psd", "jpg", "jpeg"])
                    .pick_files();
                for path in picked.unwrap_or_default() {
                    match std::fs::read(&path) {
                        Ok(bytes) => {
                            session.import_page(file_name(&path), bytes);
                        }
                        Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(&path))),
                    }
                }
            }
            UiRequest::RemoveInFolder { folder, name } => {
                let path = Path::new(&folder).join(&name);
                if let Err(e) = std::fs::remove_file(&path)
                    && e.kind() != std::io::ErrorKind::NotFound
                {
                    session.tell(format!("{} couldn't be removed: {e}", file_name(&path)));
                }
            }
            UiRequest::ReadInFolder { folder, name } => {
                let bytes = read_file(session, &Path::new(&folder).join(&name)).ok();
                session.read_in_folder(name, bytes);
            }
            UiRequest::ExportSubTools => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else { continue };
                for i in 0..session.group_sub_tool_count() {
                    let path = folder.join(session.group_sub_tool_name(i));
                    match session.group_sub_tool_bytes(i) {
                        Ok(bytes) => {
                            if let Err(e) = write_whole(&path, &bytes) {
                                session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                                break;
                            }
                        }
                        Err(e) => {
                            session.tell(e.to_string());
                            break;
                        }
                    }
                }
            }
            UiRequest::PasteClipboard { new_document, shown } => {
                // a picture copied in another app; else our own copy
                let image = arboard::Clipboard::new().and_then(|mut c| c.get_image());
                match image {
                    Ok(img) => {
                        let (w, h) = (img.width as u32, img.height as u32);
                        if !session.paste_pixels(w, h, img.bytes.into_owned(), new_document) && !new_document {
                            session.paste_own(shown);
                        }
                    }
                    Err(_) if !new_document => {
                        session.paste_own(shown);
                    }
                    Err(_) => {}
                }
            }
            UiRequest::ClaimClipboard => {
                // our own copy is what pastes now: the system's clipboard lets go of a picture
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.clear();
                }
            }
            UiRequest::CopyPicture => {
                // the copy's picture on the system's clipboard for other apps (Paste here still
                // takes our own copy: the session knows its picture)
                if let Some((w, h, rgba)) = session.copied_pixels()
                    && let Ok(mut c) = arboard::Clipboard::new()
                {
                    let _ =
                        c.set_image(arboard::ImageData { width: w as usize, height: h as usize, bytes: rgba.into() });
                }
            }
            UiRequest::OpenPicture | UiRequest::OpenMatchPicture => {
                // the export watermark's picture, or a Color Match source's or the Sub View's (those
                // also a .clip, PSD or PSB document)
                let mut kinds = vec!["png", "jpg", "jpeg", "bmp", "tga", "tif", "tiff", "webp"];
                if matches!(r, UiRequest::OpenMatchPicture) {
                    kinds.extend(["clip", "psd", "psb"]);
                }
                let picked = rfd::FileDialog::new().add_filter("Pictures", &kinds).pick_file();
                let Some(path) = picked else { continue };
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        session.add_picture(file_name(&path), bytes);
                    }
                    Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(&path))),
                }
            }
            UiRequest::Save { name, kind, ask, location } => {
                let known = if ask { None } else { location.map(PathBuf::from) };
                if let Some(p) = known.as_deref().filter(|_| kind.is_document())
                    && changed_outside(session, p, "")
                {
                    continue;
                }
                let (doc, place) = (session.asked_document(), |p: &Path| p.to_string_lossy().into_owned());
                let path = match known {
                    Some(p) => p,
                    None => {
                        let filter = match kind {
                            FileKind::Project => craftstudiopaint_core::APP_NAME,
                            FileKind::Png => "PNG",
                            FileKind::Psd => "Photoshop Document",
                            FileKind::Jpeg => "JPEG",
                            FileKind::Bmp => "BMP",
                            FileKind::Tiff => "TIFF",
                            FileKind::Tga => "Targa",
                            FileKind::Webp => "WebP",
                            FileKind::Psb => "Photoshop Big Document",
                            FileKind::Pdf => "PDF",
                            FileKind::Clip => ".clip",
                            FileKind::Gif => "GIF",
                            FileKind::Apng => "APNG",
                            FileKind::Avi => "AVI",
                            FileKind::WebpAnim => "WebP",
                        };
                        let mut dialog =
                            rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name);
                        // the document's own formats: either may be chosen
                        if kind == FileKind::Project {
                            dialog = dialog.add_filter(".clip", &[FileKind::Clip.extension()]);
                        } else if kind == FileKind::Clip {
                            dialog =
                                dialog.add_filter(craftstudiopaint_core::APP_NAME, &[FileKind::Project.extension()]);
                        }
                        let Some(p) = dialog.save_file() else {
                            // what waited on this save (a prompt's) stays undone
                            session.save_cancelled();
                            continue;
                        };
                        p
                    }
                };
                // the document saved as either of its formats: the name chosen says which
                let kind = if kind.is_document() { FileKind::document_of(&file_name(&path)) } else { kind };
                // a name typed as a .clip's, which would lose something: asked first
                if ask && kind.is_document() && !session.place_chosen(file_name(&path), place(&path), kind) {
                    continue;
                }
                let bytes = match session.file_bytes(kind) {
                    Ok(b) => b,
                    Err(e) => {
                        session.save_failed(doc, file_name(&path), place(&path), e.to_string(), false);
                        continue;
                    }
                };
                match write_document(session, &path, &bytes) {
                    Ok(()) => {
                        session.saved_at(file_name(&path), path.to_string_lossy().into_owned(), kind);
                    }
                    Err(e) => {
                        // (its folder gone: the next save asks where)
                        let gone = e.kind() == std::io::ErrorKind::NotFound;
                        session.save_failed(doc, file_name(&path), place(&path), e.to_string(), gone);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The interface over a session, fed the window system's events a frame at a time.
    struct Played {
        ctx: egui::Context,
        session: std::sync::Arc<Session>,
        state: UiState,
    }

    /// On the canvas, in the middle of the window.
    const MIDDLE: Pos2 = pos2(720.0, 450.0);

    impl Played {
        fn new() -> Played {
            let session = Session::for_app(craftstudiopaint_core::LayoutKind::Desktop, true);
            let state = UiState { headless: true, ..UiState::default() };
            let mut p = Played { ctx: egui::Context::default(), session, state };
            p.frame(vec![]);
            p.frame(vec![]);
            p
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0)));
            let raw = egui::RawInput { screen_rect, events, ..Default::default() };
            let (session, state) = (&self.session, &mut self.state);
            // (nothing is painted: the pictures are let go)
            self.ctx.run_ui(raw, |ui| editor(ui, session, state)).textures_delta.clear();
        }

        fn drawn(&self) -> bool {
            self.session.tool_state().can_undo
        }
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        let button = egui::PointerButton::Primary;
        egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::default() }
    }

    fn touch(id: u64, phase: egui::TouchPhase, pos: Pos2, force: Option<f32>) -> egui::Event {
        egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(id), phase, pos, force }
    }

    #[test]
    fn a_mouse_stroke_off_the_window_and_back_is_one_stroke_and_one_cut_by_the_focus_is_kept() {
        let mut p = Played::new();
        p.frame(vec![egui::Event::PointerMoved(MIDDLE), button(MIDDLE, true)]);
        p.frame(vec![egui::Event::PointerMoved(MIDDLE + vec2(60.0, 0.0))]);
        // over the edge: the system says the pointer is gone, then tells its moves all the same
        p.frame(vec![egui::Event::PointerGone, egui::Event::PointerMoved(pos2(-40.0, 450.0))]);
        assert!(p.state.mouse_down, "the button is still held");
        p.frame(vec![egui::Event::PointerMoved(pos2(-60.0, 480.0)), button(pos2(-60.0, 480.0), false)]);
        assert!(p.drawn() && !p.state.mouse_down);
        assert!(p.session.command(craftstudiopaint_core::Command::Undo));
        assert!(!p.drawn(), "one step");
        // another window takes the focus: what was drawn stays, and the next press draws again
        p.frame(vec![button(MIDDLE, true), egui::Event::PointerMoved(MIDDLE + vec2(60.0, 0.0))]);
        p.frame(vec![egui::Event::WindowFocused(false)]);
        assert!(p.drawn() && !p.state.mouse_down);
    }

    #[test]
    fn a_notch_of_the_wheel_zooms_a_step() {
        let mut p = Played::new();
        let was = p.session.view_map()[0];
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 1.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        };
        p.frame(vec![egui::Event::PointerMoved(MIDDLE), wheel]);
        assert!(p.session.view_map()[0] > was);
    }

    #[test]
    fn a_screens_fingers_pinch_though_they_tell_a_pressure_and_a_pen_stays_one_to_its_lift() {
        use egui::TouchPhase as T;
        let mut p = Played::new();
        let was = p.session.view_map()[0];
        let at = |dx: f32| MIDDLE + vec2(dx, 0.0);
        p.state.touch_begins(11, Some(false));
        p.state.touch_begins(12, Some(false));
        let half = Some(0.5);
        p.frame(vec![touch(11, T::Start, at(-50.0), half), touch(12, T::Start, at(50.0), half)]);
        for k in 1..=5 {
            let d = 50.0 + 20.0 * k as f32;
            p.frame(vec![touch(11, T::Move, at(-d), half), touch(12, T::Move, at(d), half)]);
        }
        p.frame(vec![touch(11, T::End, at(-150.0), None), touch(12, T::End, at(150.0), None)]);
        assert!(p.session.view_map()[0] > was * 1.5, "{was} {}", p.session.view_map()[0]);
        assert!(!p.drawn());
        // a pen, with fingers not drawing: its lift tells no pressure
        p.session.set_gesture_settings(craftstudiopaint_core::GestureSettings {
            finger_drawing: false,
            ..p.session.gesture_settings()
        });
        p.state.touch_begins(13, Some(true));
        p.frame(vec![touch(13, T::Start, at(0.0), None), touch(13, T::Move, at(40.0), half)]);
        p.frame(vec![touch(13, T::End, at(40.0), None)]);
        assert!(p.drawn() && p.state.touches.is_empty());
    }

    #[test]
    fn a_frames_samples_are_spread_over_it() {
        assert!((samples_apart(0.010, 5) - 0.002).abs() < 1e-9);
        // after a pause they are no further apart than a device tells them
        assert_eq!(samples_apart(3.0, 4), SAMPLE_APART);
        assert_eq!(samples_apart(-1.0, 0), 0.0);
    }

    const BUILT_IN: &[u8] = craftstudiopaint_core::engine::fonts::BUILT_IN;

    /// Another face than the built-in one: one of egui's own, by name.
    fn another_face(name: &str) -> &'static [u8] {
        let fonts = egui::FontDefinitions::default();
        let face = fonts.font_data.get(name).expect("egui brings it");
        Box::leak((*face.font).as_ref().to_vec().into_boxed_slice())
    }

    /// Runs `f` with the painter of one frame whose two faces are `system` and `words`, and gives the
    /// texts laid.
    fn laid(
        system: &'static [u8],
        words: &'static [u8],
        mut f: impl FnMut(&egui::Painter),
    ) -> Vec<egui::epaint::TextShape> {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().set_fonts(interface_fonts(system, words));
            f(&ui.ctx().layer_painter(egui::LayerId::background()));
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        shapes
            .into_iter()
            .filter_map(|c| match c.shape {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_two_faces_words_stand_on_one_line() {
        // the palettes' face has less room over its letters than the system's, which every word's place
        // was measured with: centred in the same box, both stand where the system's does
        let sizes = (9..=30).flat_map(|size| ["Ubuntu-Light", "Hack"].map(|other| (size as f32, other)));
        for (size, other) in sizes {
            let b = Rect::from_min_size(pos2(20.0, 40.0 + size / 7.0), vec2(200.0, 17.0));
            let got = laid(BUILT_IN, another_face(other), |painter| {
                for system in [true, false] {
                    let look = Look { size, colour: Color32::WHITE, system };
                    words(painter, b, "Layer 1", look, Align::Left, None, 1);
                }
            });
            let at: Vec<f32> = got.iter().map(|t| t.pos.y + baseline(&t.galley).expect("letters")).collect();
            let tall: Vec<f32> = got.iter().map(|t| t.galley.size().y).collect();
            assert_eq!(at.len(), 2);
            assert!((at[0] - at[1]).abs() < 1e-3, "{other} at {size}: {at:?}, lines {tall:?} tall");
            let face = |t: &egui::epaint::TextShape| t.galley.job.sections[0].format.font_id.family.clone();
            assert_eq!([face(&got[0]), face(&got[1])], [system_family(), egui::FontFamily::Proportional]);
        }
    }

    #[test]
    fn letters_set_on_whole_pixels_start_where_the_advances_before_them_end() {
        // "AVAVA" is the pair egui draws together most, "To" and "Ty" next; each letter's start is the
        // whole advances before it
        let text = "AVAVA To Type 1";
        let letters = craftstudiopaint_core::engine::text::pixel_advances(BUILT_IN, text, 18).expect("letters");
        let look = Look { size: 18.0, colour: Color32::WHITE, system: false };
        let got = laid(BUILT_IN, BUILT_IN, |painter| {
            let galley = painter.layout_job(on_whole_pixels(text, look, None, &letters, 1.0));
            painter.galley(pos2(10.0, 10.0), galley, Color32::WHITE);
            painter.galley(
                pos2(10.0, 50.0),
                painter.layout_no_wrap(text.into(), look.font(), look.colour),
                Color32::WHITE,
            );
        });
        let starts = |t: &egui::epaint::TextShape| t.galley.rows[0].glyphs.iter().map(|g| g.pos.x).collect::<Vec<_>>();
        let want: Vec<f32> = letters
            .iter()
            .scan(0.0, |from, l| {
                let at = *from;
                *from += l.whole;
                Some(at)
            })
            .collect();
        assert_eq!(got[0].galley.text(), text);
        assert_eq!(starts(&got[0]), want);
        assert_ne!(starts(&got[1]), want, "as the face spaces them they'd start elsewhere");
    }

    #[test]
    fn a_fields_words_are_laid_in_a_line_as_tall_as_the_systems_face_sets() {
        let look = Look { size: 12.0, colour: Color32::WHITE, system: false };
        let got = laid(BUILT_IN, another_face("Ubuntu-Light"), |painter| {
            for text in ["Layer 1", ""] {
                let galley = field_line(painter, text, look);
                let system = painter.layout_no_wrap("x".into(), Look { system: true, ..look }.font(), look.colour);
                assert_eq!(galley.size().y, system.size().y, "{text:?}");
            }
            painter.galley(Pos2::ZERO, field_line(painter, "Layer 1", look), Color32::WHITE);
        });
        // the field's own letters see-through: the app lays them on the dialogs' words' line
        assert_eq!(got[0].galley.job.sections[0].format.color, Color32::TRANSPARENT);
    }

    /// Where each line of words went and its ink's bounds, as the painter sets them in one frame.
    fn drawn(lines: &[(Align, Option<f32>)]) -> Vec<(Rect, Rect)> {
        let ctx = egui::Context::default();
        let b = Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, 20.0));
        let mut placed = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            placed.clear();
            ui.ctx().set_fonts(interface_fonts(BUILT_IN, BUILT_IN));
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            for (align, k) in lines {
                let look = Look { size: 12.0, colour: Color32::WHITE, system: false };
                placed.push(words(&painter, b, "System: 50%", look, *align, *k, 1));
            }
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        // the letters' pictures' corners, where they land
        let inks: Vec<Rect> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(Rect::from_points(
                    &t.galley
                        .rows
                        .iter()
                        .flat_map(|r| {
                            r.row.visuals.mesh.vertices.iter().map(move |v| t.pos + r.pos.to_vec2() + v.pos.to_vec2())
                        })
                        .collect::<Vec<_>>(),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(inks.len(), lines.len());
        placed.into_iter().zip(inks).collect()
    }

    #[test]
    fn squeezed_words_are_drawn_narrower_about_the_edge_they_are_set_by() {
        let near = |a: f32, b: f32, d: f32| (a - b).abs() <= d;
        let lines = [
            (Align::Left, None),
            (Align::Left, Some(0.5)),
            (Align::Centre, Some(0.5)),
            (Align::Right, Some(0.5)),
            (Align::Left, Some(1.0)),
        ];
        let d = drawn(&lines);
        let (full, full_ink) = d[0];
        assert!(full.width() > 40.0, "{full:?}");
        for (i, &(at, ink)) in d.iter().enumerate().skip(1) {
            let k = lines[i].1.unwrap_or(1.0);
            // the box it takes and its ink both k times as wide, their height kept
            assert!(near(at.width(), full.width() * k, 0.01), "{i}: {at:?} {full:?}");
            assert!(near(ink.width(), full_ink.width() * k, 1.0), "{i}: {ink:?} {full_ink:?}");
            assert!(near(ink.height(), full_ink.height(), 0.01), "{i}: {ink:?} {full_ink:?}");
        }
        // set by their left, middle and right as the box asks
        let (left, centre, right) = (d[1].0, d[2].0, d[3].0);
        assert!(near(left.left(), 100.0, 0.01) && near(centre.center().x, 250.0, 0.01), "{left:?} {centre:?}");
        assert!(near(right.right(), 400.0, 0.01), "{right:?}");
        // the ink inside the place it went
        for (at, ink) in &d[1..4] {
            assert!(ink.left() >= at.left() - 1.0 && ink.right() <= at.right() + 1.0, "{at:?} {ink:?}");
        }
    }

    /// The colour the meshes leave at `p` (points): the last triangle over it, its corners' colours
    /// mixed (premultiplied); none where no triangle with an area covers it.
    fn sample(prims: &[egui::ClippedPrimitive], p: Pos2) -> Option<Color32> {
        let mut got = None;
        for prim in prims {
            let egui::epaint::Primitive::Mesh(m) = &prim.primitive else { continue };
            for t in m.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize]);
                let cross = |u: egui::Vec2, v: egui::Vec2| u.x * v.y - u.y * v.x;
                let d = cross(b.pos - a.pos, c.pos - a.pos);
                let w1 = cross(p - a.pos, c.pos - a.pos) / d;
                let w2 = cross(b.pos - a.pos, p - a.pos) / d;
                let w0 = 1.0 - w1 - w2;
                // NaN weights (a triangle with no area) count as outside
                let inside = w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0;
                if d.abs() < 1e-9 || !inside {
                    continue;
                }
                let mix = |f: fn(&Color32) -> u8| {
                    (w0 * f(&a.color) as f32 + w1 * f(&b.color) as f32 + w2 * f(&c.color) as f32).round() as u8
                };
                got = Some(Color32::from_rgba_premultiplied(
                    mix(Color32::r),
                    mix(Color32::g),
                    mix(Color32::b),
                    mix(Color32::a),
                ));
            }
        }
        got
    }

    #[test]
    fn a_ring_is_painted_centred_on_its_radius() {
        // the core's ring is centred on its radius (the Android app's is): egui stroked it outside, so
        // the colour wheel's marker, 4.5 units out and a unit wide, came out from 4.5 to 5.5 units
        let ppp = 1.5;
        let (c, rad, width) = (pos2(100.0, 100.0), 4.5, 1.0);
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            ring(&painter, c, rad, width, Color32::RED);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let prims = ctx.tessellate(shapes, ppp);
        // its strength across it, in points from the middle (the edges feathered a pixel)
        let alpha = |d: f32| sample(&prims, c + vec2(d, 0.0)).map_or(0, |c| c.a());
        assert_eq!(alpha(rad), 255, "its middle line");
        assert_eq!(alpha(rad - 0.1), 255);
        assert_eq!(alpha(rad + 0.1), 255);
        for d in [rad - width / 2.0 - 0.4, rad + width / 2.0 + 0.4] {
            assert_eq!(alpha(d), 0, "nothing at {d}");
        }
        // its edges half strength where the core puts them
        for d in [rad - width / 2.0, rad + width / 2.0] {
            assert!((100..=155).contains(&alpha(d)), "{d}: {}", alpha(d));
        }
    }

    #[test]
    fn the_letters_keep_their_edges_as_covered_in_either_system_theme() {
        // egui's dark theme lit a letter's edges in its pictures (2c - c²) and its light one didn't:
        // the interface's words were lighter on a system in its light theme
        let session = Session::new();
        let mut state = UiState { headless: true, ..UiState::default() };
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| editor(ui, &session, &mut state)).drop_without_applying_deltas();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let got = ctx.style_of(theme).visuals.text_options.color_transfer_function;
            assert_eq!(got, FontColorTransferFunction::Off, "{theme:?}");
        }
    }

    #[test]
    fn the_systems_faces_words_are_laid_once_and_every_other_text_twice() {
        let session = Session::new();
        let mut state = UiState { headless: true, ..UiState::default() };
        let text = |t: &str, y: f32| Shape::Text {
            x: 10.0,
            y,
            w: 200.0,
            h: 20.0,
            text: t.into(),
            size: 12.0,
            colour: 0xFFDA_DADA,
            align: Align::Left,
            scale_x: None,
        };
        let up = Shape::TextUp {
            x: 300.0,
            y: 10.0,
            w: 20.0,
            h: 200.0,
            text: "Ruler".into(),
            size: 12.0,
            colour: 0xFFDA_DADA,
        };
        let frame = UiFrame {
            shapes: vec![
                text("Layer 1", 10.0),
                text("Animation", 40.0),
                up,
                text("Window", 70.0),
                text("Navigator", 100.0),
            ],
            canvas_x: 0.0,
            canvas_y: 0.0,
            canvas_w: 0.0,
            canvas_h: 0.0,
            field: None,
            background: 0xFF2B_2B2B,
            revision: 0,
            resize_edge: None,
            system_text: vec![1, 3],
            system_face: vec![4],
            fade_from: 0,
            fade_to: 0,
            fade: 1.0,
            navigation_bar: false,
        };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().set_fonts(interface_fonts(BUILT_IN, BUILT_IN));
            paint(ui, &session, &mut state, &frame);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let laid = |words: &str| {
            shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == words)).count()
        };
        assert_eq!([laid("Layer 1"), laid("Animation"), laid("Ruler"), laid("Window")], [2, 1, 2, 1]);
        assert_eq!(laid("Navigator"), 1);
        // the palettes' words once where they are in the system's face for them
        assert_eq!([passes(false, true), passes(false, false), passes(true, true), passes(true, false)], [2, 1, 1, 1]);
        // the menus' words, the tabs' and the titles' in the system's face, the palettes' in their own
        let family = |words: &str| {
            shapes.iter().find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == words => {
                    t.galley.job.sections.first().map(|s| s.format.font_id.family.clone())
                }
                _ => None,
            })
        };
        for (words, system) in
            [("Layer 1", false), ("Animation", true), ("Ruler", false), ("Window", true), ("Navigator", true)]
        {
            let want = if system { system_family() } else { egui::FontFamily::Proportional };
            assert_eq!(family(words), Some(want), "{words}");
        }
    }

    #[test]
    fn two_passes_of_the_covered_edges_light_them_as_the_lit_pictures_did_within_a_level() {
        // a letter's edge over what is under it: the GPU blends the colour, then keeps whole levels,
        // pass by pass; over the measured grounds of the dark palettes and dialogs and the light ones
        let pass = |under: f32, over: f32, a: f32| (over * a + under * (1.0 - a)).round();
        let level =
            |f: FontColorTransferFunction, c: u8| f.to_atlas_color(Color32::from_white_alpha(c)).a() as f32 / 255.0;
        for (ink, ground) in [(218.0, 63.0), (218.0, 78.0), (51.0, 230.0), (51.0, 255.0)] {
            for c in 0..=255u8 {
                let lit = pass(ground, ink, level(FontColorTransferFunction::TwoCoverageMinusCoverageSq, c));
                let a = level(FontColorTransferFunction::Off, c);
                let twice = pass(pass(ground, ink, a), ink, a);
                assert!((twice - lit).abs() <= 1.0, "{c} over {ground}: {twice} for {lit}");
            }
        }
    }

    #[test]
    fn a_fields_letters_are_laid_again_without_its_selections_box() {
        let ctx = egui::Context::default();
        let mut kept = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut galley =
                ui.painter().layout_no_wrap("Illustration 2".into(), FontId::proportional(12.0), Color32::WHITE);
            let plain = galley.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            let range =
                egui::text_selection::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(5));
            egui::text_selection::visuals::paint_text_selection(&mut galley, ui.visuals(), &range, None);
            let selected = galley.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            let letters = letters_only(&galley);
            let again = letters.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            kept = Some((plain, selected, again));
        })
        .drop_without_applying_deltas();
        // the box is two triangles; the letters' all kept
        let (plain, selected, again) = kept.expect("laid out");
        assert!(plain >= 6 * 13, "{plain}");
        assert_eq!((selected, again), (plain + 6, plain));
    }

    #[test]
    fn a_pixel_square_rectangle_is_painted_whole() {
        // the value boxes' corner pixels at 150 %: a rectangle a pixel square came out as nothing (egui
        // drew it as a line it shortened to no length); a pixel-tall rim below it and a wide box stay
        // egui's own rectangles, whose rounding placed every thin line and box
        let ppp = 1.5;
        let colour = argb(0x718A_8A8A);
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x / ppp, y / ppp), vec2(w / ppp, h / ppp));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            fill(&painter, at(451.0, 1467.0, 1.0, 1.0), 0.0, colour, ppp);
            fill(&painter, at(452.0, 1480.0, 150.0, 1.0), 0.0, Color32::RED, ppp);
            fill(&painter, at(451.0, 1500.0, 20.0, 10.0), 0.0, Color32::BLUE, ppp);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let meshes: Vec<bool> = shapes.iter().map(|s| matches!(s.shape, egui::Shape::Mesh(_))).collect();
        assert_eq!(meshes, [true, false, false], "only the pixel square is laid as a mesh");
        let prims = ctx.tessellate(shapes, ppp);
        let centre = |x: f32, y: f32| sample(&prims, pos2((x + 0.5) / ppp, (y + 0.5) / ppp));
        assert_eq!(centre(451.0, 1467.0), Some(colour), "the corner pixel");
        for (x, y) in [(450.0, 1467.0), (451.0, 1466.0), (451.0, 1468.0)] {
            assert_eq!(centre(x, y), None, "next to it: {x}, {y}");
        }
        // (egui's own rectangle: its feathered edge leaves see-through colour beside it)
        let seen = |c: Option<Color32>| c.filter(|c| c.a() > 0);
        assert_eq!(
            [seen(centre(451.0, 1500.0)), seen(centre(470.0, 1509.0)), seen(centre(471.0, 1509.0))],
            [Some(Color32::BLUE), Some(Color32::BLUE), None]
        );
    }

    #[test]
    fn the_value_boxes_rims_and_corners_blend_to_the_measured_greys() {
        // the GPU blends the colour premultiplied to whole levels over what is under it: the light rim
        // at the dark theme's strength came out #A2A2A2 over the bar where #A3A3A3 was measured
        use craftstudiopaint_core::ui::theme::{DARK, LIGHT};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, rim_bar, rim_shape, corner) in
            [(&DARK, 0x848484, 0x7D7D7D, 0x6E6E6E), (&LIGHT, 0xA3A3A3, 0x959595, 0xC3C3C3)]
        {
            let got = [over(th.value_rim, th.bar), over(th.value_rim, th.track), over(th.value_corner, th.bar)];
            assert_eq!(got, [rim_bar, rim_shape, corner], "{:06X}", th.bar);
        }
    }

    #[test]
    fn the_tick_boxes_and_name_boxes_corners_blend_to_the_measured_colours() {
        // measured at 150 %: the tick box's corner pixels #BBBBBB, #A1A1A1, #D7D7D7 over the light
        // rows and #333333, #2B2B2B, #3A3A3A over the dark; the chosen sub tool's name box's corner
        // and the two beside it #596173 and #505661 over the dark chosen row, #BCD0E1 and #CAD7E2
        // over the light (within a level each)
        use craftstudiopaint_core::ui::theme::{DARK, LIGHT, NAME_ROUNDING, TICK_ROUNDING};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, want) in [(&LIGHT, [0xBBBBBB, 0xA1A1A1, 0xD7D7D7]), (&DARK, [0x333333, 0x2B2B2B, 0x3A3A3A])] {
            let got = TICK_ROUNDING.map(|a| over((a << 24) | th.tick_box, th.list));
            assert_eq!(got, want, "over {:06X}", th.list);
        }
        let near = |a: u32, b: u32| [0, 8, 16].iter().all(|s| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF) <= 1);
        for (th, want) in [(&DARK, [0x596173, 0x505661]), (&LIGHT, [0xBCD0E1, 0xCAD7E2])] {
            let got = NAME_ROUNDING.map(|a| over((a << 24) | th.selected_row, th.chosen_row));
            assert!(near(got[0], want[0]) && near(got[1], want[1]), "{got:06X?} for {want:06X?}");
        }
    }

    #[test]
    fn the_preferences_check_boxes_corners_blend_to_the_measured_colours() {
        // measured at 150 % on the Preferences' Interface page: the check box's corner pixel, the two
        // beside it and the one inside them #DDDDDD, #B1B1B1, #D0D0D0 over the light page and #505050,
        // #727272, #666666 over the dark (each the box's fill, then its rim, at their strengths)
        use craftstudiopaint_core::ui::theme::{CHECK_ROUNDING, DARK, LIGHT};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, want) in [(&LIGHT, [0xDDDDDD, 0xB1B1B1, 0xD0D0D0]), (&DARK, [0x505050, 0x727272, 0x666666])] {
            let got =
                CHECK_ROUNDING.map(|[f, r]| over((r << 24) | th.pref_box_rim, over((f << 24) | th.pref_box, th.list)));
            assert_eq!(got, want, "over {:06X}", th.list);
        }
    }

    #[test]
    fn pictures_sit_on_whole_pixels_as_filled_rectangles_do() {
        // a thumbnail's rim from 578.5 px fills from 579 (rounded), so its picture 2 px in from 580.5 px
        // must start at 581 as well, not cover row 580 (seen at 150 %: the picture a pixel high)
        for ppp in [2.0, 1.5] {
            let rim = Rect::from_min_size(pos2(10.0, 578.5 / ppp), vec2(26.0 / ppp, 26.0 / ppp));
            let pic = on_pixels(rim.shrink(2.0 / ppp), ppp);
            assert_eq!(((pic.min.y * ppp).round(), (pic.max.y * ppp).round()), (581.0, 603.0), "at {ppp}");
            assert!(((pic.min.y * ppp) - 581.0).abs() < 1e-3, "at {ppp}: {pic:?}");
        }
        // a picture already on whole pixels stays where it is
        let ppp = 1.5;
        let whole = Rect::from_min_size(pos2(4.0 / ppp, 8.0 / ppp), vec2(22.0 / ppp, 22.0 / ppp));
        let kept = on_pixels(whole, ppp);
        assert!((kept.min - whole.min).length() < 1e-4 && (kept.max - whole.max).length() < 1e-4);
    }
}
