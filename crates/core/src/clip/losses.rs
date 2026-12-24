//! What saving a document over its `.clip` file would lose: looked at when it is saved. A layer
//! still as it was read goes back as the file had it, whatever it holds (see [`super::keep`]); one
//! changed is written anew, so whatever of it this app doesn't read ([`unread`], found when the file
//! is opened) would be gone; so would all the file holds beside its layers when the canvas was
//! resized, timelines this app reads in part when they were changed, anything in a file that didn't
//! read whole, and what this app's layers hold that a `.clip` doesn't keep (rulers, correction
//! layers, textured vector lines ...). With none of it the save goes over the file; else it is saved
//! as a new one, told why in one line ([`reason`]).

use std::collections::{HashMap, HashSet};

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::comic::{Balloon, TailBend};
use craftstudiopaint_engine::document::{Document, Layer, LayerId, LayerKind};
use craftstudiopaint_engine::fills::{Expression, Gradient, Tone};
use craftstudiopaint_engine::geom::Vec2;
use craftstudiopaint_engine::subtool::AntiAliasing;

use super::sqlite::Value;
use super::{QUICK_MASK_TYPE, Rows, SELECTION_TYPE, effects, fills, has_off, keep, kinds, set, text, vector};

/// What of a whole file a save can lose, whichever layers changed (found when it is opened).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Told {
    /// Some of it couldn't be read.
    pub damaged: bool,
    /// It holds more than this app's own files do: lost when the canvas is resized.
    pub more: bool,
    /// Its timelines hold something this app doesn't read.
    pub timelines: bool,
}

/// One thing a save would lose.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Loss {
    /// The file didn't read whole.
    Damaged,
    /// The canvas changed its shape or resolution: the file's further parts don't fit it.
    Reshaped,
    /// The timelines were changed and hold something this app doesn't read.
    Timelines,
    /// Layer `.0` was changed; `.1` of it isn't read here.
    Unread(LayerId, &'static str),
    /// The document's layer `.0` holds `.1`, which a `.clip` file doesn't keep.
    Ours(LayerId, &'static str),
}

/// What a layer with keyframes keeps past the canvas's edges: told beside whatever else is lost.
const OFF_CANVAS: &str = "paint moved off the canvas";

/// What saving `doc` over the `.clip` file it belongs to would lose (empty: nothing).
pub fn losses(doc: &Document) -> Vec<Loss> {
    let mut out = Vec::new();
    let source = keep::source(doc);
    let reshaped = source.as_ref().is_some_and(|s| keep::reshaped(doc, s));
    if let Some(s) = &source {
        if s.told.damaged {
            out.push(Loss::Damaged);
        }
        if reshaped && s.told.more {
            out.push(Loss::Reshaped);
        }
        let lost = if reshaped { doc.animation.is_some() } else { keep::lines(doc, s) == keep::Lines::Anew };
        if s.told.timelines && lost {
            out.push(Loss::Timelines);
        }
    }
    for l in doc.all() {
        let read = source.as_ref().and_then(|s| s.layers.get(&l.id));
        let kept = !reshaped && read.is_some_and(|r| keep::goes_back(doc, l, r));
        // (a layer made another kind of is the person's own doing)
        if let Some(what) = read.filter(|r| !kept && r.layer.kind == l.kind).and_then(|r| r.unread) {
            out.push(Loss::Unread(l.id, what));
        }
        if let Some(what) = ours(l, kept) {
            out.push(Loss::Ours(l.id, what));
        }
        // (written along with a layer without keyframes)
        let off =
            || l.kind == LayerKind::Raster && has_off(&l.pixels) || l.mask.as_ref().is_some_and(|m| has_off(&m.hidden));
        if !kept && keep::keyed(doc, l.id) && off() {
            out.push(Loss::Ours(l.id, OFF_CANVAS));
        }
    }
    out
}

/// What laying `doc` out anew as part of another page would lose of the file it was read from (two
/// pages put into a spread, a spread cut in two): every layer is written anew then.
pub fn remade(doc: &Document) -> Vec<Loss> {
    let mut d = doc.clone();
    d.kept = d.kept.as_ref().map(craftstudiopaint_engine::document::Kept::reshaped);
    losses(&d)
}

/// Whether a project file keeps everything `losses` names (the layers hold it here): the format the
/// new file is first offered in.
pub fn project_keeps(losses: &[Loss]) -> bool {
    !losses.is_empty() && losses.iter().all(|l| matches!(l, Loss::Ours(..)))
}

/// Why a save that would lose `losses` goes to a new file, in one line.
pub fn reason(doc: &Document, losses: &[Loss]) -> String {
    let what = what(doc, losses);
    if what.is_empty() { what } else { format!("{what} Save it as a new file?") }
}

/// What [`remade`] found in `doc`, in one sentence.
pub fn remade_reason(doc: &Document, losses: &[Loss]) -> String {
    // (a layer's own first: it says more)
    let first = losses.iter().find(|l| matches!(l, Loss::Unread(..) | Loss::Ours(..))).or(losses.first());
    match first {
        Some(Loss::Reshaped) => "Parts of the page that this app doesn't read can't be kept.".to_owned(),
        Some(Loss::Timelines) => "Parts of the page's timeline can't be kept.".to_owned(),
        Some(Loss::Unread(id, what)) => {
            let name: String = doc.layer(*id).map_or_else(String::new, |l| l.name.chars().take(40).collect());
            let what: &str = what;
            let (first, rest) = what.split_at_checked(1).unwrap_or(("", what));
            format!("{}{rest} (layer \u{201C}{name}\u{201D}) can't be kept.", first.to_ascii_uppercase())
        }
        Some(l) => what(doc, &[*l]),
        None => String::new(),
    }
}

/// What would be lost, the first of `losses`, in one sentence (empty for none), and in one more that
/// paint moved off the canvas is lost too.
pub fn what(doc: &Document, losses: &[Loss]) -> String {
    let name = |id: LayerId| doc.layer(id).map_or_else(String::new, |l| l.name.chars().take(40).collect());
    let off = losses.iter().find(|l| matches!(l, Loss::Ours(_, OFF_CANVAS)));
    let first = losses.iter().find(|l| !matches!(l, Loss::Ours(_, OFF_CANVAS)));
    if let (Some(first), Some(Loss::Ours(id, _))) = (first, off) {
        let first = what(doc, &[*first]);
        return format!("{first} Paint moved off the canvas (layer \u{201C}{}\u{201D}) isn't kept either.", name(*id));
    }
    match losses.first() {
        Some(Loss::Damaged) => "Parts of this file couldn't be read.".to_owned(),
        Some(Loss::Reshaped) => "The canvas was resized, and parts of this file wouldn't fit it.".to_owned(),
        Some(Loss::Timelines) => "The timeline was changed, and parts of it can't be kept.".to_owned(),
        Some(Loss::Unread(id, what)) => format!("\u{201C}{}\u{201D} was changed, and {what} can't be kept.", name(*id)),
        Some(Loss::Ours(id, what)) => {
            format!("A .clip file can't keep {what} (layer \u{201C}{}\u{201D}).", name(*id))
        }
        None => String::new(),
    }
}

/// What layer `l` holds that a `.clip` file doesn't keep (`kept`: its row goes back as the file had
/// it, only its rulers being new), in words.
fn ours(l: &Layer, kept: bool) -> Option<&'static str> {
    if !l.rulers.is_empty() {
        return Some("rulers");
    }
    if kept {
        return None;
    }
    match l.kind {
        LayerKind::Correction => return Some("a correction layer"),
        LayerKind::Streams => return Some("focus and speed lines"),
        LayerKind::Vector if l.strokes.iter().any(|s| s.held.is_some() && s.settings.overflow.on) => {
            return Some("vector lines kept inside a reference layer's lines");
        }
        LayerKind::Vector if l.strokes.iter().any(|s| !vector::kept_whole(&s.settings)) => {
            return Some("vector lines of textured brushes");
        }
        LayerKind::Gradient if l.gradient.as_ref().is_some_and(|g| !plain_gradient(g)) => {
            return Some("this gradient's shape or mixing");
        }
        LayerKind::Image if l.material.as_ref().is_some_and(|m| m.tiling) => return Some("a tiled image"),
        _ => {}
    }
    if l.text.iter().chain(&l.texts).any(|t| !t.readings.is_empty()) {
        return Some("a text's readings");
    }
    let plain_balloon = |b: &Balloon| {
        b.draw_line
            && b.draw_fill
            && !b.rough
            && b.fill_opacity == 1.0
            && b.tails.iter().all(|t| t.bend == TailBend::Straight && !t.thought)
    };
    if !l.balloons.iter().all(plain_balloon) {
        return Some("these balloons' settings");
    }
    let plain_tone = |t: &Tone| {
        let first = Tone::default();
        t.shape == first.shape && t.reflect_opacity == first.reflect_opacity
    };
    if !l.tone.as_ref().is_none_or(plain_tone) {
        return Some("this tone's dots");
    }
    match l.expression {
        Expression::Mono { black, white, .. }
            if l.expression != with_halves(Expression::from_index(l.expression.index()), black, white) =>
        {
            Some("this layer's threshold")
        }
        _ => None,
    }
}

/// A black and white expression showing the halves `black` and `white`.
fn with_halves(e: Expression, black: bool, white: bool) -> Expression {
    match e {
        Expression::Mono { threshold, alpha, .. } => Expression::Mono { threshold, alpha, black, white },
        e => e,
    }
}

/// Whether gradient `g` is a straight one mixed as a new one is.
fn plain_gradient(g: &Gradient) -> bool {
    let first = Gradient::new_layer(Rgba::BLACK, Rgba::WHITE, 2, 2);
    *g == Gradient { stops: g.stops.clone(), start: g.start, end: g.end, ..first }
}

/// The tables a file's layers are read from.
pub(super) struct Opened<'a> {
    pub layers: &'a Rows,
    pub lists: &'a Rows,
    pub chunks: &'a HashMap<Vec<u8>, &'a [u8]>,
    pub styles: &'a HashMap<u32, vector::Style>,
    pub dpi: u32,
    /// The id strings of layers whose keyframes do more than fade them.
    pub moved: &'a HashSet<String>,
    /// The layer rows whose picture or mask didn't read whole.
    pub broken: &'a HashSet<i64>,
    /// The layer rows whose picture or mask lies further past the canvas's edges than is kept.
    pub past: &'a HashSet<i64>,
}

/// What of layer row `main`, read as `l`, this app doesn't read, in words: gone if the layer were
/// written anew (none: it would come back whole).
pub(super) fn unread(f: &Opened, main: i64, l: &Layer) -> Option<&'static str> {
    let t = f.layers;
    let row = t.main(main)?;
    let has = |c: &str| set(t, row, c);
    let blob = |c: &str| t.get(row, c).and_then(Value::as_bytes);
    // what makes it another kind of layer than this app has
    for (column, what) in [
        ("FilterLayerInfo", "its correction"),
        ("FirstLayerObject", "its 3D objects"),
        ("Manager3D", "its 3D objects"),
        ("Manager3DOd", "its 3D objects"),
        ("StreamLineIndex", "its line settings"),
        ("AudioLayer", "its sound"),
        ("VoiceSpeakParam", "its sound"),
        ("Camera2DResizableImageInfo", "its camera work"),
        ("LinkLayerUUID", "the file it links to"),
        ("LinkLayerItemUUID", "the file it links to"),
    ] {
        if has(column) {
            return Some(what);
        }
    }
    // a type beside the raster and mask bits and the selection layers' own
    let mut kind = t.int(row, "LayerType") & !3;
    if has("SelectAreaLayerInfo") {
        kind &= !SELECTION_TYPE;
    }
    if has("SelectAreaQuickMask") {
        kind &= !QUICK_MASK_TYPE;
    }
    if kind != 0 {
        return Some("what makes it a special layer");
    }
    let id = t.get(row, "LayerUuid").and_then(Value::as_text).map(super::anim::uuid_key).unwrap_or_default();
    if f.moved.contains(&id) || (has("TimeLineLayerKeyFrameEnabled") && has("TimeLineOriginalMaskMipmap")) {
        return Some("its keyframes");
    }
    // its effects, when not laid out as this app sets them in place
    if blob("LayerEffectInfo").is_some_and(|b| effects::patched(b, &l.border, l.tone.as_ref()).is_none()) {
        return Some("its effects");
    }
    // rulers drawn on a layer moved off its place: the layer is written back unmoved
    let moved = t.int(row, "LayerOffsetX") != 0 || t.int(row, "LayerOffsetY") != 0;
    if moved && (has("RulerVectorIndex") || has("SpecialRulerManager")) {
        return Some("its rulers");
    }
    if f.broken.contains(&main) {
        return Some("its picture");
    }
    if f.past.contains(&main) {
        return Some("what lies far off the canvas");
    }
    let objects = |c: &str| super::vector_objects(f.lists, f.chunks, t.int(row, c));
    let plain = |aa: AntiAliasing| {
        move |n: u32| {
            f.styles.get(&n).is_some_and(|s| s.plain && s.anti_aliasing == aa && s.hardness >= 100.0 && s.flow >= 100.0)
        }
    };
    let shapes = || kinds::balloon_shapes(t, row, f.lists, f.chunks, Vec2::ZERO);
    match l.kind {
        LayerKind::Folder => (has("ComicFrameLineMipmap")
            && super::comic::unread(&shapes(), true, &plain(AntiAliasing::None)))
        .then_some("its frames"),
        LayerKind::Vector => {
            let lines = objects("VectorNormalStrokeIndex");
            (!vector::all_plain(&lines, f.styles)).then_some("its lines' brushes")
        }
        LayerKind::Text | LayerKind::Balloon => {
            let bytes = |c: &str| blob(c).unwrap_or_default();
            let blocks = text::blocks(
                bytes("TextLayerString"),
                bytes("TextLayerAttributes"),
                bytes("TextLayerStringArray"),
                bytes("TextLayerAttributesArray"),
            );
            // (the layer's texts in the file's order: the last of them its own)
            let written: Vec<_> = blocks.iter().filter(|b| !b.text.is_empty()).collect();
            let mut texts: Vec<_> = l.texts.iter().collect();
            texts.extend(l.text.as_ref());
            if written.len() != texts.len() || written.iter().zip(texts).any(|(b, t)| text::unread(b, t, f.dpi)) {
                return Some("its text's further settings");
            }
            super::comic::unread(&shapes(), false, &plain(AntiAliasing::Middle)).then_some("its balloons' shapes")
        }
        LayerKind::Gradient => {
            blob("GradationFillInfo").is_none_or(fills::unread).then_some("its gradient's further settings")
        }
        LayerKind::Fill => blob("GradationFillInfo")
            .is_none_or(|b| fills::patched(b, l.fill).is_none())
            .then_some("its fill's settings"),
        LayerKind::Image => {
            let same = l.material.as_ref().zip(blob("ResizableImageInfo")).is_some_and(|(m, b)| {
                let ours = kinds::material_blob(m);
                // the words beside its picture's size and place
                b.len() == ours.len() && b.get(..32) == ours.get(..32) && b.get(96..120) == ours.get(96..120)
            });
            (!same).then_some("its image's further settings")
        }
        _ => {
            // a vector layer read as its picture (it holds fills), or a picture this app can't read
            if has("VectorNormalStrokeIndex") || has("VectorNormalFillIndex") || has("VectorNormalBalloonIndex") {
                let lists = ["VectorNormalStrokeIndex", "VectorNormalFillIndex", "VectorNormalBalloonIndex"];
                if lists.iter().any(|c| !objects(c).is_empty()) {
                    return Some("its vector fills");
                }
            }
            if has("ResizableImageInfo") {
                return Some("its image's further settings");
            }
            (has("GradationFillInfo") || has("TextLayerString")).then_some("its settings")
        }
    }
}
