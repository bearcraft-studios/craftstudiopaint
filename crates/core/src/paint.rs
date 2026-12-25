//! The interface painted with egui: the core lays the whole window out as plain shapes
//! (`Session::ui_frame`) and this paints them. The desktop app's window and the iPad's render thread
//! ([`over`]) share it; Android's app paints the same shapes with Compose, so its library is built
//! without it.

use std::collections::HashMap;
use std::sync::Arc;

use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};

use crate::ui::Align;
use crate::{Icon, Shape, UiFrame, UiImage};

#[cfg(target_vendor = "apple")]
mod core_text;
mod foreign;
pub mod over;

pub use foreign::{in_sight_order, system_faces};

/// An `0xAARRGGBB` colour from the core.
pub fn argb(c: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8)
}

/// The system's interface face (the menus', the tabs', the titles' and the tips' words); every other
/// word is in egui's proportional family, the palettes' and dialogs' face.
pub fn system_family() -> egui::FontFamily {
    egui::FontFamily::Name("system".into())
}

/// The interface's two families: `system`, the system's interface face, and `words`, the palettes'
/// and dialogs', each with the other's face and egui's own after it for the letters it hasn't.
pub fn interface_fonts(system: &'static [u8], words: &'static [u8]) -> egui::FontDefinitions {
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
pub fn on_pixels(r: Rect, ppp: f32) -> Rect {
    let px = |v: f32| (v * ppp + 1e-3).round() / ppp;
    Rect::from_min_max(pos2(px(r.min.x), px(r.min.y)), pos2(px(r.max.x), px(r.max.y)))
}

/// A filled rectangle. One two pixels or less each way with square corners is laid on whole pixels as
/// its own mesh: egui draws a rectangle two pixels or less across as a line whose ends it pulls in a
/// quarter pixel each before rounding them, so a pixel-square one (the value boxes' corners) came out as
/// nothing. Every other one stays egui's, whose rounding the thin lines and boxes were placed by.
pub fn fill(painter: &egui::Painter, r: Rect, radius: f32, colour: Color32, ppp: f32) {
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
pub fn ring(painter: &egui::Painter, centre: Pos2, rad: f32, width: f32, colour: Color32) {
    painter.circle_stroke(centre, (rad - width / 2.0).max(1e-3), Stroke::new(width, colour));
}

/// The pictures the core made, sent to the GPU: the icons by their size, the images once a version, and
/// the lines the system drew.
#[derive(Default)]
pub struct Pictures {
    icons: HashMap<(Icon, u32), TextureHandle>,
    images: HashMap<u64, (u64, TextureHandle)>,
    lines: foreign::Lines,
}

impl Pictures {
    /// The GPU they were sent to is gone: they are sent again.
    pub fn clear(&mut self) {
        self.icons.clear();
        self.images.clear();
        self.lines.clear();
    }

    /// The images `frame` names that weren't sent yet, or not as they are now.
    pub fn missing(&self, frame: &UiFrame) -> Vec<u64> {
        let named = frame.shapes.iter().filter_map(|s| match s {
            Shape::Image { id, version, .. } => Some((*id, *version)),
            _ => None,
        });
        named.filter(|(id, version)| self.images.get(id).is_none_or(|(v, _)| v != version)).map(|(id, _)| id).collect()
    }
}

/// Paints the frame's shapes in order: `border` in place of its selection's border where that marched
/// on since (`Session::ui_border`), the images it names from `image` (`Session::ui_image`).
pub fn paint(
    ui: &Ui,
    pictures: &mut Pictures,
    frame: &UiFrame,
    border: Option<&[Shape]>,
    image: &mut dyn FnMut(u64) -> Option<UiImage>,
) {
    let full = ui.max_rect();
    let mut painter = ui.painter().with_clip_rect(full);
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let o = full.min.to_vec2();
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y) + o, vec2(w, h));
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    let own = frame.border_from as usize..frame.border_to as usize;
    let marched = border.unwrap_or_else(|| frame.shapes.get(own.clone()).unwrap_or(&[]));
    // (the border's lines go under the first of its places: none of them is looked up by it)
    let under = frame.shapes.iter().enumerate().take(own.start);
    let over = frame.shapes.iter().enumerate().skip(own.end);
    for (i, s) in under.chain(marched.iter().map(|s| (own.start, s))).chain(over) {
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
                let painter = painter.with_clip_rect(clip);
                match pictures.lines.line(&ctx, text, look) {
                    Some(line) => system_words(&painter, b, &line, look, *align, *scale_x, text_passes(frame, i)),
                    None => _ = words(&painter, b, text, look, *align, *scale_x, text_passes(frame, i)),
                }
            }
            Shape::TextUp { x, y, w, h, text, size, colour } => {
                let b = r(*x, *y, *w, *h);
                let look = Look { size: *size, colour: argb(*colour), system: in_system_face(frame, i) };
                let clip = painter.clip_rect().intersect(b.expand(1.0));
                if let Some(line) = pictures.lines.line(&ctx, text, look) {
                    let (tall, foot) = system_foot(&painter, look);
                    let at = pos2(b.center().x - tall / 2.0 + foot, b.center().y + line.wide / 2.0);
                    let at = egui::emath::GuiRounding::round_to_pixels(at, ppp);
                    for _ in 0..text_passes(frame, i) {
                        line.lay(&painter.with_clip_rect(clip), at, 1.0, true);
                    }
                    continue;
                }
                let (galley, tw) = set_line(&painter, text, look);
                let (th, down) = system_line(&painter, &galley, look);
                // turned a quarter to the left about its top left corner: it then runs up from there
                let at = pos2(b.center().x - th / 2.0 + down, b.center().y + tw / 2.0);
                let shape =
                    egui::epaint::TextShape::new(at, galley, argb(*colour)).with_angle(-std::f32::consts::FRAC_PI_2);
                for _ in 0..text_passes(frame, i) {
                    painter.with_clip_rect(clip).add(shape.clone());
                }
            }
            Shape::Glyph { x, y, w, h, icon, colour } => {
                let px = (w * ppp).round().clamp(1.0, 512.0) as u32;
                let tex = pictures.icons.entry((*icon, px)).or_insert_with(|| {
                    let mask = crate::ui::icons::mask(*icon, px);
                    let rgba: Vec<u8> = mask.iter().flat_map(|a| [255, 255, 255, *a]).collect();
                    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
                    ctx.load_texture(format!("icon {icon:?} {px}"), img, TextureOptions::LINEAR)
                });
                painter.image(tex.id(), r(*x, *y, *w, *h), whole, argb(*colour));
            }
            Shape::Image { x, y, w, h, id, version } => {
                let current = pictures.images.get(id).is_some_and(|(v, _)| v == version);
                if !current && let Some(img) = image(*id) {
                    let size = [img.width as usize, img.height as usize];
                    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
                    match pictures.images.get_mut(id) {
                        Some((v, tex)) => {
                            tex.set(picture, TextureOptions::LINEAR);
                            *v = img.version;
                        }
                        None => {
                            let tex = ctx.load_texture(format!("image {id}"), picture, TextureOptions::LINEAR);
                            pictures.images.insert(*id, (img.version, tex));
                        }
                    }
                }
                if let Some((_, tex)) = pictures.images.get(id) {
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
    pictures.lines.painted();
}

/// A line the system drew in box `b`, set by `align`, `scale_x` and `passes` as [`words`] sets ours: on
/// the foot the words of the system's interface face have there.
fn system_words(
    painter: &egui::Painter,
    b: Rect,
    line: &foreign::Line,
    look: Look,
    align: Align,
    scale_x: Option<f32>,
    passes: usize,
) {
    let k = scale_x.filter(|k| k.is_finite() && *k > 0.0).unwrap_or(1.0);
    let wide = line.wide * k;
    let (tall, foot) = system_foot(painter, look);
    let left = match align {
        Align::Left => b.left(),
        Align::Centre => b.center().x - wide / 2.0,
        Align::Right => b.right() - wide,
    };
    let at = pos2(left, b.center().y - tall / 2.0 + foot);
    let at = egui::emath::GuiRounding::round_to_pixels(at, painter.ctx().pixels_per_point());
    for _ in 0..passes {
        line.lay(painter, at, k, false);
    }
}

/// How tall the system's interface face sets a line at `look`'s size, and how far under its top the
/// letters stand.
fn system_foot(painter: &egui::Painter, look: Look) -> (f32, f32) {
    let line = painter.layout_no_wrap("x".to_owned(), Look { system: true, ..look }.font(), look.colour);
    (line.size().y, baseline(&line).unwrap_or(line.size().y))
}

/// How often the frame's shape `i`, a text, is laid over itself (see [`passes`]).
fn text_passes(frame: &UiFrame, i: usize) -> usize {
    passes(in_system_face(frame, i), crate::engine::text::words_face_is_built_in())
}

/// How often a text is laid over itself, the letters' pictures keeping their edges as covered (`c`):
/// once in the system's faces, as measured (at 150 %: "Tool Group" 85 lit pixels' worth where twice
/// made 123, the New dialog's title 50 for 65; the palettes' and dialogs' words in their own face
/// twice 1.2 times as lit as measured, once 0.9); the palettes' and dialogs' words twice where they
/// are in the built-in face, which lights an edge `2c - c²` over what is under it, as those words were
/// measured against a thinner face (and as egui's dark theme lit them).
pub fn passes(system_face: bool, words_built_in: bool) -> usize {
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
pub struct Look {
    pub size: f32,
    pub colour: Color32,
    pub system: bool,
}

impl Look {
    pub fn font(self) -> FontId {
        FontId::new(self.size, if self.system { system_family() } else { egui::FontFamily::Proportional })
    }
}

/// One line of words in box `b`, set across by `align` and centred up and down, `scale_x` times as
/// wide where the core squeezes it (about the edge or middle it is set by), laid `passes` times
/// (see `text_passes`); where it went.
pub fn words(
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
        Some(k) if k.is_finite() && k > 0.0 && (k - 1.0).abs() > 1e-6 => (Arc::new(squeezed(&galley, k)), wide * k),
        _ => (galley, wide),
    };
    let (tall, down) = system_line(painter, &galley, look);
    let rect = anchor.anchor_size(at, vec2(wide, tall));
    // the line's top on a whole pixel (as the painter puts a text's), the letters then from there down
    let top = egui::emath::GuiRounding::round_to_pixels(rect.min, painter.ctx().pixels_per_point());
    for _ in 0..passes {
        painter.galley(top + vec2(0.0, down), Arc::clone(&galley), look.colour);
    }
    rect
}

/// `text` laid out on one line, and how wide it is: its letters on whole pixels where the system sets
/// them so (`letter_advances`), else as the face spaces them.
fn set_line(painter: &egui::Painter, text: &str, look: Look) -> (Arc<egui::Galley>, f32) {
    let ppp = painter.ctx().pixels_per_point();
    match crate::letter_advances(look.system, text, look.size * ppp) {
        Some(letters) => {
            let wide = letters.iter().map(|l| l.whole).sum::<f32>() / ppp;
            (painter.layout_job(on_whole_pixels(text, look, None, &letters, ppp)), wide)
        }
        None => {
            let galley = painter.layout_no_wrap(in_sight_order(text).into_owned(), look.font(), look.colour);
            let wide = galley.size().x;
            (galley, wide)
        }
    }
}

/// A line whose letters start a whole number of pixels apart: each its own section (so that egui's
/// kerning has no pairs to move), moved on from the one before by what rounding its advance left.
pub fn on_whole_pixels(
    text: &str,
    look: Look,
    line_height: Option<f32>,
    letters: &[crate::engine::text::LetterAdvance],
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
pub fn baseline(galley: &egui::Galley) -> Option<f32> {
    galley.rows.first().and_then(|r| r.row.glyphs.first().map(|g| r.pos.y + g.pos.y))
}

/// The line the interface's words stand on, whichever face they're in: as tall as the system's face
/// sets it at `look`'s size, and how much lower in it `galley` has to go for its letters to stand
/// where that face's do (every word's place was measured from the letters' foot; the palettes' and
/// dialogs' face has less room over its letters).
pub fn system_line(painter: &egui::Painter, galley: &egui::Galley, look: Look) -> (f32, f32) {
    let tall = galley.size().y;
    if look.system {
        return (tall, 0.0);
    }
    let (line, foot) = system_foot(painter, look);
    baseline(galley).map_or((tall, 0.0), |ours| (line, foot - ours))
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
        placed.row = Arc::new(row);
    }
    g.rect = across(g.rect);
    g.mesh_bounds = across(g.mesh_bounds);
    g
}
