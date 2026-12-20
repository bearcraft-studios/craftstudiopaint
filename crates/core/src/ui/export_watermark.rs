//! The export settings' Watermark group and its Watermark settings page: a preview of the output
//! with the watermark on it, moved, scaled and turned by its frame's handles as an image being
//! transformed is; the picture, its blend mode, its opacity's slider, tiling, the noise pattern and
//! its strength with a popup slider, Reset transformation (the rows, the controls' kinds and ranges
//! read; their places and the preview's size ours).

use craftstudiopaint_engine::document::LAYER_MODES;

use super::dialog::ExportSettings;
use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, SliderId, ToggleId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;
use crate::watermark::{TILE_DIRECTIONS, TILE_MODES, Watermark};

/// The first of the watermark's buttons (`ToggleId::Export`): the group's check, the button
/// opening the page, the page's OK and Cancel, its Tiling check and Reset transformation; the
/// noise pattern's checks (the group's and the page's); the no-picture question's Yes and No.
pub const FIRST: u8 = 60;
pub const ON: u8 = 60;
pub const OPEN: u8 = 61;
pub const OK: u8 = 62;
pub const CANCEL: u8 = 63;
pub const TILING: u8 = 65;
pub const RESET: u8 = 66;
pub const NOISE: u8 = 67;
/// The strength's popup slider's button.
pub const STRENGTH_POP: u8 = 64;
pub const ASK_YES: u8 = 68;
pub const ASK_NO: u8 = 69;
/// The page's lists (`ChoiceId::AdjustList`).
pub const BLEND_LIST: u8 = 103;
pub const MODE_LIST: u8 = 104;
pub const DIRECTION_LIST: u8 = 105;
/// The page's number fields (`FieldId::Adjust`): opacity and the noise's strength.
pub const OPACITY: u8 = 10;
pub const STRENGTH: u8 = 15;

/// The preview's handles (`SliderId::Watermark`), an image transform's: a press inside the frame
/// or on its sides moves it, its corners and sides scale it from the opposite corner or side, its
/// knob and a band just outside it turn it (which one a press takes: [`hit`]).
pub const MOVE: u8 = 0;
/// Corners 1..=4 (top left, top right, bottom right, bottom left), sides 5..=8 (top, right,
/// bottom, left).
pub const CORNER: u8 = 1;
pub const SIDE: u8 = 5;
pub const TURN: u8 = 9;
/// The opacity's slider (a bar with its number) and the strength's popup slider (`SliderId::Watermark`).
pub const OPACITY_BAR: u8 = 10;
pub const STRENGTH_BAR: u8 = 11;

/// Each handle's place on the frame, across and down from its middle (corners 1..=4, sides 5..=8).
const HANDLES: [(f32, f32); 8] =
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)];
/// How far out from the frame's top its turning knob stands (units: the canvas transform's).
pub const KNOB: f32 = crate::editor::transforming::TURN_HANDLE;
/// The strength's range (read: the field 1 to 100, kept as a hundredth of it).
pub const STRENGTH_RANGE: (u8, u8) = (1, 100);

/// A watermark button pressed (`k`) with the settings `x`.
pub fn press(x: &mut ExportSettings, k: u8) {
    let out = x.out_size();
    match k {
        ON => x.options.watermark.on = !x.options.watermark.on,
        NOISE => x.options.noise.on = !x.options.noise.on,
        OPEN if x.watermark_before.is_none() => {
            x.watermark_before = Some((x.options.watermark.clone(), x.options.noise))
        }
        OK => x.watermark_before = None,
        CANCEL => {
            if let Some((before, noise)) = x.watermark_before.take() {
                (x.options.watermark, x.options.noise) = (before, noise);
            }
        }
        TILING => x.options.watermark.tiling = !x.options.watermark.tiling,
        RESET => x.options.watermark.reset_transform(out),
        STRENGTH_POP => x.strength_popup = !x.strength_popup && x.options.noise.on,
        _ => {}
    }
}

/// A field's text as the page shows it.
pub fn field(x: &ExportSettings, id: u8) -> Option<String> {
    Some(match id {
        OPACITY => x.options.watermark.opacity.to_string(),
        STRENGTH => shown_strength(x.options.noise.strength).to_string(),
        _ => return None,
    })
}

/// A field typed (whole numbers: opacity 0 to 100, its slider's range; strength 1 to 100, read);
/// whether it was one of the page's.
pub fn set_field(x: &mut ExportSettings, id: u8, text: &str) -> bool {
    if id != OPACITY && id != STRENGTH {
        return false;
    }
    let t = text.trim().trim_end_matches('%').trim().replace(',', ".");
    let Some(v) = t.parse::<f32>().ok().filter(|v| v.is_finite()) else { return true };
    if id == OPACITY {
        x.options.watermark.opacity = v.round().clamp(0.0, 100.0) as u8;
    } else {
        let (lo, hi) = STRENGTH_RANGE;
        x.options.noise.strength = v.round().clamp(f32::from(lo), f32::from(hi)) as u8;
    }
    true
}

/// The strength as its field shows it: the kept hundredths as a whole percent, never under 1
/// (read: a first strength of nothing shows as 1).
pub fn shown_strength(strength: u8) -> u8 {
    strength.clamp(STRENGTH_RANGE.0, STRENGTH_RANGE.1)
}

/// One of the page's sliders set at `tx` (0..1 along it): the opacity's bar 0 to 100, the
/// strength's popup 1 to 100.
pub fn slide(x: &mut ExportSettings, k: u8, tx: f32) {
    let t = tx.clamp(0.0, 1.0);
    match k {
        OPACITY_BAR => x.options.watermark.opacity = (t * 100.0).round() as u8,
        STRENGTH_BAR => {
            let (lo, hi) = STRENGTH_RANGE;
            x.options.noise.strength = (f32::from(lo) + t * f32::from(hi - lo)).round() as u8;
        }
        _ => {}
    }
}

/// The opacity's slider's arrows: a percent up or down.
pub fn spin(x: &mut ExportSettings, k: u8, up: bool) {
    if k == OPACITY_BAR {
        let o = &mut x.options.watermark.opacity;
        *o = if up { o.saturating_add(1).min(100) } else { o.saturating_sub(1) };
    }
}

/// Whether `list` is one of the page's.
pub fn is_list(list: u8) -> bool {
    matches!(list, BLEND_LIST | MODE_LIST | DIRECTION_LIST)
}

/// The page's lists' items and the one shown.
pub fn choices(w: &Watermark, list: u8) -> Option<(Vec<String>, Option<usize>)> {
    Some(match list {
        BLEND_LIST => {
            (LAYER_MODES.iter().map(|m| m.name().to_owned()).collect(), LAYER_MODES.iter().position(|m| *m == w.blend))
        }
        MODE_LIST => {
            (TILE_MODES.iter().map(|m| m.1.to_owned()).collect(), TILE_MODES.iter().position(|m| m.0 == w.mode))
        }
        DIRECTION_LIST => (
            TILE_DIRECTIONS.iter().map(|m| m.1.to_owned()).collect(),
            TILE_DIRECTIONS.iter().position(|m| m.0 == w.direction),
        ),
        _ => return None,
    })
}

/// Item `i` of one of the page's lists chosen.
pub fn choose(w: &mut Watermark, list: u8, i: usize) {
    match list {
        BLEND_LIST => w.blend = LAYER_MODES.get(i).copied().unwrap_or(w.blend),
        MODE_LIST => w.mode = TILE_MODES.get(i).map_or(w.mode, |m| m.0),
        DIRECTION_LIST => w.direction = TILE_DIRECTIONS.get(i).map_or(w.direction, |m| m.0),
        _ => {}
    }
}

/// The page's box over the settings dialog at `r`.
pub fn page_rect(r: R) -> R {
    let (w, h) = (548.0, 380.0);
    R::new(r.x + (r.w - w) / 2.0, r.y + 50.0, w, h)
}

/// The preview's box on the page `b`.
pub fn preview_rect(b: R) -> R {
    R::new(b.x + 12.0, b.y + 32.0, 300.0, 300.0)
}

/// Where the output `out` (pixels across, down) is drawn in the preview `v`: fitted, in its middle.
pub fn picture_rect(v: R, out: (u32, u32)) -> R {
    let (w, h) = (out.0.max(1) as f32, out.1.max(1) as f32);
    let k = ((v.w - 16.0) / w).min((v.h - 16.0) / h);
    R::new(v.x + (v.w - w * k) / 2.0, v.y + (v.h - h * k) / 2.0, w * k, h * k)
}

/// The watermark's frame in the preview: its corners (as `Watermark::corners`) on the picture
/// drawn at `pic` for an output `out`.
pub fn frame(w: &Watermark, pic: R, out: (u32, u32)) -> [(f32, f32); 4] {
    let k = pic.w / out.0.max(1) as f32;
    w.corners(out).map(|(x, y)| (pic.x + x * k, pic.y + y * k))
}

/// A handle's square, units across (read: 9 screen pixels times the display's ratio).
pub const SQUARE: f32 = 9.0;
/// How far past its square a handle still takes a press: a mouse or pen every way, a finger away
/// from the frame (read: 4 and 25; a finger's grip reaches 4 the other ways, the knob's half of 25
/// every way).
const GRIP: f32 = 4.0;
const GRIP_FINGER: f32 = 25.0;
/// The order the sides' handles are tried in: top, bottom, left, right (read).
const SIDES: [u8; 4] = [SIDE, SIDE + 2, SIDE + 3, SIDE + 1];
/// How near a side a press moves the frame (read: 5, a finger 20), and how far outside a side it
/// still turns it (read: 20).
const ON_SIDE: f32 = 5.0;
const ON_SIDE_FINGER: f32 = 20.0;
const TURN_BAND: f32 = 20.0;

/// The handle `k` (`CORNER..`, `SIDE..`) of a frame `f`: where it is.
pub fn handle_at(f: &[(f32, f32); 4], k: u8) -> (f32, f32) {
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let [tl, tr, br, bl] = *f;
    match k {
        1 => tl,
        2 => tr,
        3 => br,
        4 => bl,
        5 => mid(tl, tr),
        6 => mid(tr, br),
        7 => mid(br, bl),
        8 => mid(bl, tl),
        _ => mid(tl, br),
    }
}

/// The frame's turning knob: [`KNOB`] units out from its top's middle, square to it.
pub fn knob(f: &[(f32, f32); 4]) -> (f32, f32) {
    let [tl, tr, br, _] = *f;
    let top = ((tl.0 + tr.0) / 2.0, (tl.1 + tr.1) / 2.0);
    let up = (tr.0 - br.0, tr.1 - br.1);
    let len = up.0.hypot(up.1).max(1e-3);
    (top.0 + up.0 * KNOB / len, top.1 + up.1 * KNOB / len)
}

/// Whether `p` lies inside the frame `f` (its corners in order round).
pub fn inside(f: &[(f32, f32); 4], p: (f32, f32)) -> bool {
    let mut sign = 0.0f32;
    for (a, b) in f.iter().zip(f.iter().cycle().skip(1)) {
        let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        if cross.abs() < 1e-6 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// How far `p` is from the segment `a`..`b`.
fn to_segment(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 1e-9 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

/// Which of the frame's parts a press at `p` takes (`finger`: a finger's press), as the image
/// transform's hit test finds them (read), in its order: the knob, the corners (top left, top
/// right, bottom right, bottom left), the sides' handles (top, bottom, left, right); then within 5
/// units of a side (a finger 20) or inside the frame, the move; outside it within 20 units of a
/// side, the turn; anywhere else nothing (read: the watermark's preview asks without "outside
/// turns"). A handle's grip ([`grips`]): for a mouse or pen a square on the screen about it, 9
/// units and 4 more each way, not turned with the frame; for a finger its square turned with the
/// frame, 25 more away from the frame and 4 the other ways, the knob's 12.5 every way (read).
pub fn hit(w: &Watermark, pic: R, out: (u32, u32), p: (f32, f32), finger: bool) -> Option<u8> {
    w.picture.as_ref()?;
    hit_frame(&frame(w, pic, out), p, finger, true, 1.0)
}

/// The tests of [`hit`] on a frame `f` (units; corners top left, top right, bottom right, bottom
/// left), the knob tried only when `knob`, the handles `size` times as large as they are at first: what
/// the canvas transform asks too.
pub fn hit_frame(f: &[(f32, f32); 4], p: (f32, f32), finger: bool, knob: bool, size: f32) -> Option<u8> {
    if knob && grips(f, TURN, p, finger, size) {
        return Some(TURN);
    }
    if let Some(k) = (CORNER..SIDE).chain(SIDES).find(|&k| grips(f, k, p, finger, size)) {
        return Some(k);
    }
    let near = f.iter().zip(f.iter().cycle().skip(1)).map(|(a, b)| to_segment(p, *a, *b)).fold(f32::MAX, f32::min);
    let on_side = if finger { ON_SIDE_FINGER } else { ON_SIDE };
    if near <= on_side || inside(f, p) {
        return Some(MOVE);
    }
    (near <= TURN_BAND).then_some(TURN)
}

/// Whether the grip of the frame `f`'s handle `k` (`CORNER..TURN`, or `TURN`: the knob) takes a
/// press at `p` (`finger`: a finger's). A mouse's or a pen's: a square on the screen about the
/// handle, half of 9 units and 4 more each way, as the frame lies or turned (read). A finger's:
/// the handle's square turned with the frame (ours: 9 units, as drawn), stretched 25 units away
/// from the frame where the handle sits on its edge (out past a corner both ways, a side's
/// outwards) and 4 every other way; the knob's stretched 12.5 every way (read). `size`: how large the
/// handle is beside that.
pub fn grips(f: &[(f32, f32); 4], k: u8, p: (f32, f32), finger: bool, size: f32) -> bool {
    let c = if k == TURN { knob(f) } else { handle_at(f, k) };
    let d = (p.0 - c.0, p.1 - c.1);
    let half = SQUARE * size / 2.0;
    if !finger {
        return d.0.abs() <= half + GRIP && d.1.abs() <= half + GRIP;
    }
    let [tl, tr, _, bl] = *f;
    let unit = |a: (f32, f32), b: (f32, f32)| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = dx.hypot(dy);
        if len > 1e-6 { (dx / len, dy / len) } else { (1.0, 0.0) }
    };
    let (across, down) = (unit(tl, tr), unit(tl, bl));
    let (u, v) = (d.0 * across.0 + d.1 * across.1, d.0 * down.0 + d.1 * down.1);
    // how far the grip reaches each way along one of the frame's axes: away from the frame where
    // the handle stands on that edge (`side` -1 or 1), else 4
    let within = |t: f32, side: f32| {
        let (back, ahead) = if k == TURN {
            (GRIP_FINGER / 2.0, GRIP_FINGER / 2.0)
        } else if side < 0.0 {
            (GRIP_FINGER, GRIP)
        } else if side > 0.0 {
            (GRIP, GRIP_FINGER)
        } else {
            (GRIP, GRIP)
        };
        t >= -half - back && t <= half + ahead
    };
    let (sx, sy) = HANDLES.get(usize::from(k.wrapping_sub(CORNER))).copied().unwrap_or((0.0, 0.0));
    within(u, sx) && within(v, sy)
}

/// How far the pointer must go from its press (units, across and down added) before a press on
/// the frame drags it: under the first nothing moves; from the second it drags; between them only
/// once it has been held long enough that the time held (milliseconds) times the way gone times
/// [`DRAG_HOLD`] reaches the second (read: 1 and 3 screen pixels times the display's ratio, and
/// 0.006; GUESS: the event's time in milliseconds).
pub const DRAG_START: (f32, f32) = (1.0, 3.0);
pub const DRAG_HOLD: f64 = 0.006;

/// Whether a press at `from` with the pointer now at `to`, held `held` seconds, has become a drag
/// of the frame ([`DRAG_START`]).
pub fn drag_starts(from: (f32, f32), to: (f32, f32), held: f64) -> bool {
    let d = (to.0 - from.0).abs() + (to.1 - from.1).abs();
    if d.is_nan() || d < DRAG_START.0 {
        return false;
    }
    d >= DRAG_START.1 || held.max(0.0) * 1000.0 * f64::from(d) * DRAG_HOLD >= f64::from(DRAG_START.1)
}

/// A drag `d` kept to the nearest of eight ways (Shift while moving, as an image transform's):
/// within 22.5 degrees of across or down that part alone, between them both parts the mean of
/// their sizes, each keeping its sign.
fn eight_ways(d: (f32, f32)) -> (f32, f32) {
    let (ax, ay) = (d.0.abs(), d.1.abs());
    let t = 22.5f32.to_radians().tan();
    if ay < ax * t {
        (d.0, 0.0)
    } else if ax <= ay * t {
        (0.0, d.1)
    } else {
        let m = (ax + ay) / 2.0;
        (m.copysign(d.0), m.copysign(d.1))
    }
}

/// An angle (degrees) taken round to 0..360 and then to the nearest multiple of 45.
fn snap_45(a: f32) -> f32 {
    ((a.rem_euclid(360.0) / 45.0 + 0.5).floor() * 45.0).rem_euclid(360.0)
}

/// The watermark dragged by its part `k` (as [`hit`] found it) from `from` to `to` (units, in the
/// preview), the pointer having gone down with the watermark as `start`, its picture at `pic` for
/// an output `out`, with Shift and Alt held as `keys`. It works as an image being transformed
/// (read: the watermark's frame is that manipulator, its drag going through the transform's move,
/// turn and scaling; the preview hands it the keys as Alt bit 0, Shift bit 1, its drag reading
/// them so):
/// - the move goes by whole output pixels (read: the pointer's place and the press's each rounded
///   half away from zero), Shift keeping it to eight ways from the press;
/// - the turn goes round its middle by the angle the pointer sweeps, the angle taken round
///   0..360, Shift putting the whole angle in 45-degree steps;
/// - a corner scales both ways and a side its own way, from the opposite corner or side; Shift
///   keeps the shape (a side then scales the other way too, about the middle), Alt scales about
///   the middle (ours: the watermark's reference point is its middle). Never turned inside out
///   nor under 1 % (ours).
pub fn drag(
    w: &mut Watermark,
    start: &Watermark,
    k: u8,
    (from, to): ((f32, f32), (f32, f32)),
    pic: R,
    out: (u32, u32),
    keys: (bool, bool),
) {
    let Some(p) = start.picture.as_ref() else { return };
    let (shift, alt) = keys;
    let (ow, oh) = (out.0.max(1) as f32, out.1.max(1) as f32);
    let kx = pic.w / ow;
    // the frame's middle in the preview
    let c = (pic.x + start.position.0 * ow * kx, pic.y + start.position.1 * oh * kx);
    let (s, co) = start.rotation.to_radians().sin_cos();
    // a point in the picture's own turned frame, from its middle, units; and back
    let local = |q: (f32, f32)| {
        let (dx, dy) = (q.0 - c.0, q.1 - c.1);
        (dx * co + dy * s, -dx * s + dy * co)
    };
    let world = |v: (f32, f32)| (v.0 * co - v.1 * s, v.0 * s + v.1 * co);
    let share = |d: (f32, f32)| (d.0 / (ow * kx), d.1 / (oh * kx));
    *w = start.clone();
    match k {
        MOVE => {
            let d = (to.0 - from.0, to.1 - from.1);
            let d = if shift { eight_ways(d) } else { d };
            // whole output pixels: where the pointer is and where it went down, each rounded
            let px = |x: f32, o: f32| (x - o) / kx;
            let whole = |a: f32, b: f32, o: f32| (px(a, o).round() - px(b, o).round()) * kx;
            let (dx, dy) = share((whole(from.0 + d.0, from.0, pic.x), whole(from.1 + d.1, from.1, pic.y)));
            w.position = (start.position.0 + dx, start.position.1 + dy);
        }
        CORNER..TURN => {
            let Some(&(sx, sy)) = HANDLES.get(usize::from(k - CORNER)) else { return };
            let (hw, hh) = (p.width as f32 * start.scale.0 / 200.0 * kx, p.height as f32 * start.scale.1 / 200.0 * kx);
            let u = local(to);
            // the point that stays: the opposite corner or side, or with Alt the middle
            let a = if alt { (0.0, 0.0) } else { (-sx * hw, -sy * hh) };
            let ratio = |now: f32, was: f32| if was.abs() > 1e-3 { now / was } else { 1.0 };
            let mut rx = if sx != 0.0 { ratio(u.0 - a.0, sx * hw - a.0) } else { 1.0 };
            let mut ry = if sy != 0.0 { ratio(u.1 - a.1, sy * hh - a.1) } else { 1.0 };
            if shift {
                let r = match (sx != 0.0, sy != 0.0) {
                    (true, false) => rx,
                    (false, true) => ry,
                    _ if (rx - 1.0).abs() >= (ry - 1.0).abs() => rx,
                    _ => ry,
                };
                (rx, ry) = (r, r);
            }
            let scale = ((start.scale.0 * rx).clamp(1.0, 10_000.0), (start.scale.1 * ry).clamp(1.0, 10_000.0));
            let (rx, ry) = (scale.0 / start.scale.0.max(1e-3), scale.1 / start.scale.1.max(1e-3));
            // the middle moves so the point that stays does: by a x (1 - r) along each side
            let (dx, dy) = share(world((a.0 * (1.0 - rx), a.1 * (1.0 - ry))));
            w.scale = scale;
            w.position = (start.position.0 + dx, start.position.1 + dy);
        }
        _ => {
            let (a0, a1) = ((from.1 - c.1).atan2(from.0 - c.0), (to.1 - c.1).atan2(to.0 - c.0));
            let angle = (start.rotation + (a1 - a0).to_degrees()).rem_euclid(360.0);
            w.rotation = if shift { snap_45(angle) } else { angle };
        }
    }
}

/// The preview at `view`: the output fitted, the watermark on it, its frame and handles.
pub fn draw_preview(out: &mut Out, view: R, x: &ExportSettings, th: &Theme) {
    let w = &x.options.watermark;
    out.rect(view, 0x2C2C2C);
    out.outline(view, th.splitter, 1.0, 0.0);
    let size = x.out_size();
    let pic = picture_rect(view, size);
    out.hit(view, Hit::Slider(SliderId::Watermark(TURN)));
    if let Some((id, version)) = x.watermark_image {
        out.image(pic, id, version);
    } else {
        out.rect(pic, 0xFFFFFF);
    }
    if w.picture.is_some() {
        // drawn as an image transform's frame: its sides, the stem to its knob, round handles
        let f = frame(w, pic, size);
        out.clip(view);
        for (a, c) in f.iter().zip(f.iter().cycle().skip(1)) {
            out.line(a.0, a.1, c.0, c.1, 0x0097FF, 1.0);
        }
        let (top, (kx, ky)) = (handle_at(&f, SIDE), knob(&f));
        out.line(top.0, top.1, kx, ky, 0x0097FF, 1.0);
        let (x0, y0, x1, y1) = f.iter().fold((f32::MAX, f32::MAX, f32::MIN, f32::MIN), |m, p| {
            (m.0.min(p.0), m.1.min(p.1), m.2.max(p.0), m.3.max(p.1))
        });
        // the box round it and each handle's square as a mouse takes them (the knob is under the
        // preview's own); which part a press takes is worked out from where it went down (`hit`)
        out.hit(R::new(x0, y0, x1 - x0, y1 - y0), Hit::Slider(SliderId::Watermark(MOVE)));
        let reach = SQUARE + 2.0 * GRIP;
        let square = |(hx, hy): (f32, f32)| R::new(hx - reach / 2.0, hy - reach / 2.0, reach, reach);
        for k in CORNER..TURN {
            let (hx, hy) = handle_at(&f, k);
            out.disc(hx, hy, 5.0, 0xFFFFFF);
            out.disc(hx, hy, 4.0, 0x52A3D9);
            out.hit(square((hx, hy)), Hit::Slider(SliderId::Watermark(k)));
        }
        out.disc(kx, ky, 5.0, 0x87BFE4);
        out.disc(kx, ky, 4.0, 0xFFFFFF);
        out.unclip();
    }
}

/// The page drawn over the settings (`image`: the preview's picture as the frame names it).
pub fn draw_page(out: &mut Out, r: R, x: &ExportSettings, th: &Theme, typing: Option<FieldId>) {
    let w = &x.options.watermark;
    let b = page_rect(r);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    let (bar, _) = b.split_top(21.0);
    out.rect(bar, th.header);
    out.system_words(bar, "Watermark settings", TEXT, th.text_dim, Align::Centre);
    out.hit(b, Hit::Block);
    draw_preview(out, preview_rect(b), x, th);
    let col = b.x + 326.0;
    let label = |out: &mut Out, y: f32, text: &str, live: bool| {
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(col, b.y + y, 100.0, 20.0), text, TEXT, colour, Align::Left);
    };
    let button = |out: &mut Out, at: R, text: &str, hit: Hit, chosen: bool| {
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, hit);
    };
    let dropdown = |out: &mut Out, y: f32, text: &str, list: u8, live: bool| {
        let d = R::new(col + 98.0, b.y + y, 112.0, 20.0);
        out.round(d, th.field, 2.0);
        let colour = if live { th.text } else { th.text_disabled };
        out.text(R::new(d.x, d.y, d.w - 18.0, d.h), text, TEXT, colour, Align::Centre);
        out.icon(R::new(d.right() - 20.0, d.y, 18.0, d.h), Icon::ChevronDown, 14.0, th.icon);
        out.hit(d, if live { Hit::Choice(ChoiceId::AdjustList(list)) } else { Hit::Block });
    };
    let number = |out: &mut Out, y: f32, id: u8, live: bool| {
        let f = R::new(col + 98.0, b.y + y, 56.0, 20.0);
        out.rect(f, th.list);
        out.outline(f, th.splitter, 1.0, 0.0);
        if typing != Some(FieldId::Adjust(id)) {
            let text = field(x, id).unwrap_or_default();
            let colour = if live { th.text } else { th.text_disabled };
            out.text(R::new(f.x + 4.0, f.y, f.w - 6.0, f.h), text, TEXT, colour, Align::Left);
        }
        out.hit(f, if live { Hit::Field(FieldId::Adjust(id)) } else { Hit::Block });
    };
    let tick = |out: &mut Out, y: f32, on: bool, text: &str, k: u8| {
        let t = R::new(col, b.y + y + 3.0, 14.0, 14.0);
        out.rect(t, th.list);
        out.outline(t, th.separator, 1.0, 0.0);
        if on {
            out.icon(t, Icon::Check, 12.0, th.text);
        }
        out.text(R::new(t.right() + 6.0, b.y + y, 180.0, 20.0), text, TEXT, th.text, Align::Left);
        out.hit(R::new(t.x, b.y + y, 160.0, 20.0), Hit::Toggle(ToggleId::Export(k)));
    };
    // the picture: its name and the button choosing its file
    label(out, 32.0, "Image:", true);
    let name = w.picture.as_ref().map_or("None", |p| p.name.as_str());
    let at = R::new(col + 40.0, b.y + 32.0, 170.0, 20.0);
    out.clip(at);
    out.text(at, name, TEXT, th.text, Align::Left);
    out.unclip();
    button(out, R::new(col + 98.0, b.y + 56.0, 112.0, 21.0), "Files", Hit::Act(Action::WatermarkPicture), false);
    label(out, 86.0, "Blending mode:", true);
    dropdown(out, 86.0, w.blend.name(), BLEND_LIST, true);
    // the opacity: a slider with its number (read: 0 to 100), typed too, and its arrows
    label(out, 112.0, "Opacity:", true);
    let track = opacity_track(b);
    out.rect(track, th.track);
    out.rect(R::new(track.x, track.y, track.w * f32::from(w.opacity.min(100)) / 100.0, track.h), th.icon);
    out.hit(R::new(track.x, b.y + 112.0, track.w, 20.0), Hit::Slider(SliderId::Watermark(OPACITY_BAR)));
    let f = R::new(track.right() + 4.0, b.y + 112.0, 30.0, 20.0);
    if typing != Some(FieldId::Adjust(OPACITY)) {
        out.text(R::new(f.x, f.y, f.w - 2.0, f.h), field(x, OPACITY).unwrap_or_default(), TEXT, th.text, Align::Right);
    }
    out.hit(f, Hit::Field(FieldId::Adjust(OPACITY)));
    let (up, down) = (R::new(f.right() + 1.0, f.y, 12.0, 10.0), R::new(f.right() + 1.0, f.y + 10.0, 12.0, 10.0));
    out.icon(up, Icon::ChevronUp, 10.0, th.icon);
    out.icon(down, Icon::ChevronDown, 10.0, th.icon);
    out.hit(up, Hit::Spin(SliderId::Watermark(OPACITY_BAR), true));
    out.hit(down, Hit::Spin(SliderId::Watermark(OPACITY_BAR), false));
    // tiling: its check, then how and which way (live once ticked)
    tick(out, 140.0, w.tiling, "Tiling", TILING);
    let mode = TILE_MODES.iter().find(|m| m.0 == w.mode).map_or("", |m| m.1);
    label(out, 164.0, "Tiling mode:", w.tiling);
    dropdown(out, 164.0, mode, MODE_LIST, w.tiling);
    let direction = TILE_DIRECTIONS.iter().find(|m| m.0 == w.direction).map_or("", |m| m.1);
    label(out, 190.0, "Tiling direction:", w.tiling);
    dropdown(out, 190.0, direction, DIRECTION_LIST, w.tiling);
    // the noise pattern and its strength (live once ticked)
    tick(out, 222.0, x.options.noise.on, "Noise pattern", NOISE);
    // the strength: typed, or set on the popup slider its button opens (read: 1 to 100)
    let noise = x.options.noise.on;
    label(out, 246.0, "Strength:", noise);
    number(out, 246.0, STRENGTH, noise);
    let pop = strength_button(b);
    out.round(pop, th.field, 2.0);
    out.icon(pop, Icon::ChevronDown, 14.0, if noise { th.icon } else { th.text_disabled });
    out.hit(pop, if noise { Hit::Toggle(ToggleId::Export(STRENGTH_POP)) } else { Hit::Block });
    button(
        out,
        R::new(col, b.y + 290.0, 210.0, 21.0),
        "Reset transformation",
        Hit::Toggle(ToggleId::Export(RESET)),
        false,
    );
    let foot = b.bottom() - 33.0;
    button(out, R::new(b.right() - 170.0, foot, 74.0, 21.0), "OK", Hit::Toggle(ToggleId::Export(OK)), true);
    button(out, R::new(b.right() - 86.0, foot, 74.0, 21.0), "Cancel", Hit::Toggle(ToggleId::Export(CANCEL)), false);
    // the strength's popup slider over the rows while open
    if x.strength_popup && noise {
        let panel = strength_popup_rect(b);
        out.rect_a(R::new(panel.x + 2.0, panel.y + 2.0, panel.w, panel.h), 0x5000_0000, 2.0);
        out.rect(panel, th.bar);
        out.outline(panel, th.menu_rim, 1.0, 0.0);
        let track = strength_track(b);
        out.rect(R::new(track.x, track.y + track.h / 2.0 - 2.0, track.w, 4.0), th.scroll_track);
        let (lo, hi) = STRENGTH_RANGE;
        let t = f32::from(shown_strength(x.options.noise.strength) - lo) / f32::from(hi - lo);
        out.round(R::new(track.x + track.w * t - 4.0, track.y, 8.0, track.h), th.scroll_thumb, 2.0);
        out.hit(panel, Hit::Block);
        out.hit(track, Hit::Slider(SliderId::Watermark(STRENGTH_BAR)));
    }
}

/// The opacity's bar on the page `b` (ours).
pub fn opacity_track(b: R) -> R {
    R::new(b.x + 326.0 + 98.0, b.y + 112.0 + 7.0, 62.0, 6.0)
}

/// The strength's popup button beside its field on the page `b` (ours).
pub fn strength_button(b: R) -> R {
    R::new(b.x + 326.0 + 156.0, b.y + 246.0, 20.0, 20.0)
}

/// The strength's popup slider's panel, under its field on the page `b` (ours).
pub fn strength_popup_rect(b: R) -> R {
    R::new(b.x + 326.0 + 26.0, b.y + 268.0, 184.0, 30.0)
}

/// The popup slider's track (1 at its left end, 100 at its right).
pub fn strength_track(b: R) -> R {
    let p = strength_popup_rect(b);
    R::new(p.x + 10.0, p.y + 6.0, p.w - 20.0, p.h - 12.0)
}

/// The question asked when the export goes ahead with the watermark on and no picture chosen:
/// export without one (Yes), or go back (No). Its words ours.
pub fn draw_ask(out: &mut Out, r: R, th: &Theme) {
    let b = R::new(r.x + (r.w - 380.0) / 2.0, r.y + 200.0, 380.0, 110.0);
    out.hit(r, Hit::Block);
    out.rect_a(R::new(b.x + 3.0, b.y + 3.0, b.w, b.h), 0x5000_0000, 2.0);
    out.rect(b, th.bar);
    out.outline(b, th.menu_rim, 1.0, 0.0);
    out.hit(b, Hit::Block);
    out.text(
        R::new(b.x + 16.0, b.y + 16.0, b.w - 32.0, 20.0),
        "No watermark picture is chosen.",
        TEXT,
        th.text,
        Align::Left,
    );
    out.text(
        R::new(b.x + 16.0, b.y + 36.0, b.w - 32.0, 20.0),
        "Export without the watermark?",
        TEXT,
        th.text,
        Align::Left,
    );
    for (i, (text, k, chosen)) in [("Yes", ASK_YES, true), ("No", ASK_NO, false)].into_iter().enumerate() {
        let at = R::new(b.right() - 170.0 + i as f32 * 84.0, b.bottom() - 33.0, 74.0, 21.0);
        out.round(at, if chosen { th.chosen } else { th.field }, 2.0);
        out.text(at, text, TEXT, th.text, Align::Centre);
        out.hit(at, Hit::Toggle(ToggleId::Export(k)));
    }
}
