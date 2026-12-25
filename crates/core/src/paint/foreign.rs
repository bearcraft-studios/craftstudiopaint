//! Words in letters none of our faces has (Japanese, Chinese, Korean, Thai, Arabic, Hebrew, emoji): no
//! font is carried for them, the system's own are used. On Windows and Linux egui is told where to look
//! for them ([`system_faces`]). On Apple's systems, whose Chinese face is of a kind only the system can
//! draw, it draws the whole line ([`super::core_text`]), kept here as a picture while it shows.

use std::borrow::Cow;
use std::collections::HashMap;

use egui::{Color32, Pos2, TextureHandle, TextureOptions, pos2, vec2};

use super::Look;
use crate::engine::text;

/// `ctx` looks in the system's fonts for the letters ours haven't (each found when it is first shown;
/// the list of them is made once, on a thread of its own, from the first call). The iPad's needs none:
/// the system draws those lines.
pub fn system_faces(ctx: &egui::Context) {
    #[cfg(not(target_os = "ios"))]
    {
        use std::sync::Arc;
        static SYSTEM: std::sync::OnceLock<Arc<egui_system_font_provider::SystemFontProvider>> =
            std::sync::OnceLock::new();
        let system = SYSTEM.get_or_init(|| Arc::new(egui_system_font_provider::SystemFontProvider::new()));
        ctx.set_font_providers(vec![Arc::clone(system) as _]);
    }
    #[cfg(target_os = "ios")]
    let _ = ctx;
}

/// Whether one of `text`'s letters is in none of our faces.
pub(super) fn foreign(text: &str) -> bool {
    !text.is_ascii() && text.chars().any(|c| !c.is_control() && !text::interface_has(c))
}

/// A line of words as the system drew it.
pub(super) struct Drawn {
    /// The picture's size, pixels.
    pub size: [usize; 2],
    /// Its pixels, multiplied by how much each covers.
    pub rgba: Vec<u8>,
    /// Where the line starts and what it stands on, from the picture's left and top, pixels.
    pub start: [f32; 2],
    /// How far the line runs, pixels.
    pub wide: f32,
}

/// Draws a line at so many pixels to a unit; None where the system can't.
type Draw = fn(&str, Look, f32) -> Option<Drawn>;

/// A line kept as a picture, sizes in units.
#[derive(Clone)]
pub(super) struct Line {
    picture: TextureHandle,
    size: egui::Vec2,
    start: egui::Vec2,
    pub wide: f32,
}

impl Line {
    /// Lays it with its words' start on their foot at `at`, `k` times as wide, running up instead of
    /// across when `up`.
    pub fn lay(&self, painter: &egui::Painter, at: Pos2, k: f32, up: bool) {
        let across = |x: f32, y: f32| if up { pos2(at.x + y, at.y - x) } else { pos2(at.x + x, at.y + y) };
        let (left, top) = (-self.start.x * k, -self.start.y);
        let (right, foot) = (left + self.size.x * k, top + self.size.y);
        let mut mesh = egui::Mesh::with_texture(self.picture.id());
        let corners = [(left, top, 0.0, 0.0), (right, top, 1.0, 0.0), (right, foot, 1.0, 1.0), (left, foot, 0.0, 1.0)];
        for (x, y, u, v) in corners {
            mesh.vertices.push(egui::epaint::Vertex { pos: across(x, y), uv: pos2(u, v), color: Color32::WHITE });
        }
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));
    }
}

/// The lines the system drew, kept while they show.
pub(super) struct Lines {
    draw: Draw,
    kept: HashMap<Named, Kept>,
    /// Counts the frames painted.
    frame: u64,
}

/// What a kept line is found by: its words, whether in the system's face, their size in pixels (its
/// bits) and colour.
type Named = (String, bool, u32, Color32);

struct Kept {
    /// None: the system couldn't draw it.
    line: Option<Line>,
    /// The last frame it was in.
    seen: u64,
}

/// How many lines not in the frame just painted are kept for the next ones.
const SPARE: usize = 256;

impl Default for Lines {
    fn default() -> Lines {
        #[cfg(target_vendor = "apple")]
        let draw: Draw = super::core_text::draw;
        #[cfg(not(target_vendor = "apple"))]
        let draw: Draw = |_, _, _| None;
        Lines::drawn_by(draw)
    }
}

impl Lines {
    fn drawn_by(draw: Draw) -> Lines {
        Lines { draw, kept: HashMap::new(), frame: 0 }
    }

    /// `text` drawn by the system, when it has letters ours haven't.
    pub fn line(&mut self, ctx: &egui::Context, text: &str, look: Look) -> Option<Line> {
        if !foreign(text) {
            return None;
        }
        let ppp = ctx.pixels_per_point();
        let named = (text.to_owned(), look.system, (look.size * ppp).to_bits(), look.colour);
        let (draw, frame) = (self.draw, self.frame);
        let kept = self.kept.entry(named).or_insert_with(|| {
            let line = draw(text, look, ppp).map(|d| {
                let picture = egui::ColorImage::from_rgba_premultiplied(d.size, &d.rgba);
                Line {
                    picture: ctx.load_texture("words", picture, TextureOptions::LINEAR),
                    size: vec2(d.size[0] as f32, d.size[1] as f32) / ppp,
                    start: egui::Vec2::from(d.start) / ppp,
                    wide: d.wide / ppp,
                }
            });
            Kept { line, seen: frame }
        });
        kept.seen = frame;
        kept.line.clone()
    }

    /// The frame is painted: when many lines aren't in it, those go.
    pub fn painted(&mut self) {
        let frame = self.frame;
        if self.kept.values().filter(|k| k.seen != frame).count() > SPARE {
            self.kept.retain(|_, k| k.seen == frame);
        }
        self.frame += 1;
    }

    /// The GPU the pictures were sent to is gone.
    pub fn clear(&mut self) {
        self.kept.clear();
    }
}

/// Whether `c` is a letter of a script written from right to left.
fn right_to_left(c: char) -> bool {
    let near_east = matches!(u32::from(c), 0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE);
    let older = matches!(u32::from(c), 0x1_0800..=0x1_0FFF | 0x1_E800..=0x1_EFFF);
    (near_east || older) && !c.is_numeric()
}

/// What a word of a line is, for the order it is seen in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Letters written from the right.
    Right,
    /// Letters written from the left.
    Left,
    Number,
    /// A sign or a space, alone.
    Gap,
}

/// The words of a line, a mark or a joiner with the letter it is on.
fn line_words(text: &str) -> Vec<(Kind, String)> {
    let mut words: Vec<(Kind, String)> = Vec::new();
    let mut letters = text.chars().peekable();
    while let Some(c) = letters.next() {
        let kind = match c {
            _ if right_to_left(c) => Kind::Right,
            _ if c.is_numeric() => Kind::Number,
            _ if c.is_alphabetic() => Kind::Left,
            _ => Kind::Gap,
        };
        let digit_next = letters.peek().is_some_and(|n| n.is_numeric());
        match words.last_mut() {
            Some((_, w)) if text::stand_in_advance(c) == 0.0 || w.ends_with('\u{200D}') => w.push(c),
            Some((k, w)) if *k == kind && kind != Kind::Gap => w.push(c),
            // (12.5, 1/3, 50%)
            Some((Kind::Number, w)) if matches!(c, '%' | '°') || (".,:/".contains(c) && digit_next) => w.push(c),
            _ => words.push((kind, c.to_string())),
        }
    }
    words
}

/// A stretch of words the other way along, its brackets then opening the other way.
fn turn(words: &mut [(Kind, String)]) {
    const PAIRS: [(&str, &str); 7] =
        [("(", ")"), ("[", "]"), ("{", "}"), ("<", ">"), ("«", "»"), ("‹", "›"), ("（", "）")];
    words.reverse();
    for (_, w) in words.iter_mut().filter(|w| w.0 == Kind::Gap) {
        let other = PAIRS.iter().find_map(|(a, b)| match w.as_str() {
            s if s == *a => Some(*b),
            s if s == *b => Some(*a),
            _ => None,
        });
        if let Some(other) = other {
            *w = other.to_owned();
        }
    }
}

/// Turns each stretch from a word of `with` to the last one before a word of `without`.
fn turn_each(words: &mut [(Kind, String)], with: Kind, without: Kind) {
    for part in words.split_mut(|w| w.0 == without) {
        let (first, last) = (part.iter().position(|w| w.0 == with), part.iter().rposition(|w| w.0 == with));
        if let (Some(first), Some(last)) = (first, last)
            && let Some(stretch) = part.get_mut(first..=last)
        {
            turn(stretch);
        }
    }
}

/// `text`, a line egui is to lay, with its words in the order they are seen in from the left: egui sets
/// each word of a script written from right to left the right way round, but one word after the other
/// from the left. A line whose first letter is such a script's runs from the right as a whole (the
/// bidirectional algorithm's order of words, numbers and signs, without embedding).
pub fn in_sight_order(text: &str) -> Cow<'_, str> {
    if !text.chars().any(right_to_left) {
        return Cow::Borrowed(text);
    }
    let mut words = line_words(text);
    let first = words.iter().map(|w| w.0).find(|k| matches!(k, Kind::Right | Kind::Left));
    if first == Some(Kind::Right) {
        turn(&mut words);
        // the words written from the left read on among themselves
        turn_each(&mut words, Kind::Left, Kind::Right);
    } else {
        turn_each(&mut words, Kind::Right, Kind::Left);
    }
    Cow::Owned(words.into_iter().map(|w| w.1).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOOK: Look = Look { size: 12.0, colour: Color32::from_rgb(240, 240, 240), system: false };

    /// Runs `f` as one frame of `ctx` at two pixels to a unit, and gives the shapes painted.
    fn frame(ctx: &egui::Context, f: impl FnMut(&mut egui::Ui)) -> Vec<egui::Shape> {
        let mut raw = egui::RawInput::default();
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(2.0);
        let mut out = ctx.run_ui(raw, f);
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        shapes.into_iter().map(|s| s.shape).collect()
    }

    #[test]
    fn a_line_with_letters_from_the_right_is_laid_in_the_order_it_is_seen_in() {
        // (nothing of a line without them is touched)
        assert!(matches!(in_sight_order("Layer 1 (ブラシ)"), Cow::Borrowed(_)));
        // two words change places, each kept as it is written (egui turns a word's own letters)
        assert_eq!(in_sight_order("שלום עולם"), "עולם שלום");
        assert_eq!(in_sight_order("طبقة 12"), "12 طبقة");
        assert_eq!(in_sight_order("שכבה 12.5%"), "12.5% שכבה");
        // in a line that starts from the left they change places among themselves
        assert_eq!(in_sight_order("Layer שלום עולם, copy"), "Layer עולם שלום, copy");
        // words from the left in a line from the right read on, brackets close on their own side
        assert_eq!(in_sight_order("שכבה (My Layer)"), "(My Layer) שכבה");
    }

    static DRAWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    /// The lines painted from pictures the system drew: a test's stand-in for it, 20 pixels a letter,
    /// each line's start 2 pixels in and its foot 18 down.
    fn lines() -> Lines {
        Lines::drawn_by(|text, look, ppp| {
            DRAWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            assert!((look.size * ppp - 24.0).abs() < 1e-3);
            let wide = text.chars().count() * 20;
            let size = [wide + 4, 26];
            Some(Drawn { size, rgba: vec![255; size[0] * size[1] * 4], start: [2.0, 18.0], wide: wide as f32 })
        })
    }

    #[test]
    fn a_line_of_letters_ours_havent_is_the_systems_picture_and_drawn_once_while_it_shows() {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::interface_fonts(text::interface_face(), text::words_face()));
        let mut pictures = super::super::Pictures { lines: lines(), ..Default::default() };
        let texts = ["Pen", "水彩", "Étude 2"];
        let shape = |i: usize, text: &str| crate::Shape::Text {
            x: 10.0,
            y: 20.0 * i as f32,
            w: 100.0,
            h: 20.0,
            text: text.to_owned(),
            size: 12.0,
            colour: 0xFFFF_FFFF,
            align: crate::ui::Align::Left,
            scale_x: None,
        };
        let shapes = texts.iter().enumerate().map(|(i, t)| shape(i, t)).collect();
        let ui = crate::UiFrame {
            shapes,
            canvas_x: 0.0,
            canvas_y: 0.0,
            canvas_w: 0.0,
            canvas_h: 0.0,
            field: None,
            background: 0,
            revision: 1,
            resize_edge: None,
            system_text: Vec::new(),
            system_face: Vec::new(),
            fade_from: 0,
            fade_to: 0,
            fade: 1.0,
            border_from: 0,
            border_to: 0,
            navigation_bar: false,
        };
        for _ in 0..3 {
            let painted = frame(&ctx, |u| super::super::paint(u, &mut pictures, &ui, None, &mut |_| None));
            let words: Vec<&str> = painted
                .iter()
                .filter_map(|s| if let egui::Shape::Text(t) = s { Some(t.galley.text()) } else { None })
                .collect();
            assert!(words.contains(&"Pen") && words.contains(&"Étude 2") && !words.contains(&"水彩"), "{words:?}");
            let meshes: Vec<_> =
                painted.iter().filter_map(|s| if let egui::Shape::Mesh(m) = s { Some(m) } else { None }).collect();
            let at = meshes.first().expect("the picture").calc_bounds();
            assert!((at.left() - 9.0).abs() < 1e-3 && (at.width() - 22.0).abs() < 1e-3, "{at:?}");
            assert!(at.top() > 18.0 && at.bottom() < 42.0, "{at:?}");
        }
        assert_eq!(DRAWS.load(std::sync::atomic::Ordering::Relaxed), 1);
    }

    #[test]
    fn lines_that_show_no_more_go_once_there_are_many() {
        let ctx = egui::Context::default();
        let mut kept =
            Lines::drawn_by(|_, _, _| Some(Drawn { size: [1, 1], rgba: vec![0; 4], start: [0.0, 0.0], wide: 1.0 }));
        frame(&ctx, |u| {
            for i in 0..SPARE + 1 {
                assert!(kept.line(u.ctx(), &format!("層{i}"), LOOK).is_some());
            }
            assert!(kept.line(u.ctx(), "Layer", LOOK).is_none());
            kept.painted();
            kept.line(u.ctx(), "層0", LOOK);
            kept.painted();
            assert_eq!(kept.kept.len(), SPARE + 1, "few enough to keep");
            kept.line(u.ctx(), "層", LOOK);
            kept.painted();
            assert_eq!(kept.kept.len(), 1);
        });
    }

    /// Windows has fonts for all of these: found in them, and how long the finding takes.
    #[cfg(windows)]
    #[test]
    fn the_systems_fonts_have_the_letters_ours_havent() {
        let ctx = egui::Context::default();
        ctx.set_fonts(super::super::interface_fonts(text::interface_face(), text::words_face()));
        let all = "ブラシ 笔刷设置 圖層 브러시 แปรง فرشاة מברשת ब्रश 🎨";
        let missing = |ctx: &egui::Context| {
            let mut out = Vec::new();
            frame(ctx, |u| {
                let fonts = [LOOK.font(), Look { system: true, ..LOOK }.font()];
                let lacks = |c: &char| fonts.iter().any(|f| !u.ctx().fonts_mut(|v| v.has_glyph(f, *c)));
                out = all.chars().filter(lacks).collect();
            });
            out
        };
        // without them each is a box
        assert!(missing(&ctx).contains(&'ブ'));
        let from = std::time::Instant::now();
        system_faces(&ctx);
        let set = from.elapsed();
        assert_eq!(missing(&ctx), Vec::<char>::new());
        println!("the system's fonts: asked for in {set:?}, all letters found after {:?}", from.elapsed());
        let from = std::time::Instant::now();
        assert_eq!(missing(&ctx), Vec::<char>::new());
        println!("again: {:?}", from.elapsed());
        assert!(set < std::time::Duration::from_millis(50), "the app's start waited {set:?} for them");
    }
}
