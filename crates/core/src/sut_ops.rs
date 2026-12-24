//! The sub tools of a file that lay no strokes: the selection tools, the fills and the gradients, each
//! recognised by how it is used (a press, a lasso, a pen's stroke), what it makes and how it finds its
//! area, with the settings the file has for it over ours (a kind the app has not is none here).

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::curve::Curve;
use craftstudiopaint_engine::flood::ScaleMode;
use craftstudiopaint_engine::optools::{
    self, EdgeProcess, FillKind, FillTool, GradientForm, GradientNode, GradientTool, NodeColour, OpSettings, Refer,
    SelectShape, SelectTool,
};
use craftstudiopaint_engine::selection::SelectMode;
use craftstudiopaint_engine::subtool::{AntiAliasing, BlendMode, BrushSettings, ToolKind};
use craftstudiopaint_engine::tools::ToolSet;

use super::{Materials, Row, be_f64, be32, set, settings_of};

/// What a sub tool of the numbers `input` (how it is used), `output` (what it makes) and `range` (how it
/// finds its area) is, and the brush settings it carries (a pen's; else none of them count).
pub(super) fn read(r: &Row, input: i64, output: i64, range: i64) -> Option<(OpSettings, BrushSettings)> {
    let mut carried = optools::carrier();
    let fill = |kind: FillKind| -> Option<OpSettings> {
        let mut f = ours(|op| matches!(op, OpSettings::Fill(f) if f.kind == kind)).and_then(|op| match op {
            OpSettings::Fill(f) => Some(f),
            _ => None,
        })?;
        read_fill(r, &mut f);
        Some(OpSettings::Fill(f))
    };
    let select = |shape: SelectShape| -> Option<OpSettings> {
        let mut s = ours(|op| matches!(op, OpSettings::Select(s) if s.shape == shape)).and_then(|op| match op {
            OpSettings::Select(s) => Some(s),
            _ => None,
        })?;
        read_select(r, &mut s);
        Some(OpSettings::Select(s))
    };
    let op = match (input, output, range) {
        (50, 50, _) => fill(FillKind::Press),
        (50, 20, _) => fill(FillKind::Select),
        (50, 54, _) => fill(FillKind::Freeform),
        (31, 51, _) => fill(FillKind::Enclose),
        (10, 51, _) => fill(FillKind::Leftover),
        (30, 20, _) => {
            select(if r.int("FixedShapeKind") == Some(1) { SelectShape::Ellipse } else { SelectShape::Rectangle })
        }
        (31, 20, 51) => select(SelectShape::Shrink),
        (31, 20, 0) => select(SelectShape::Lasso),
        (33, 20, _) => select(SelectShape::Polyline),
        (10, 20, _) => {
            carried = settings_of(r, ToolKind::Pen, &Materials { thumbs: Default::default() });
            carried.shown = Vec::new();
            select(SelectShape::Pen)
        }
        (52, 52, _) => {
            let first = ours(|op| matches!(op, OpSettings::Gradient(_)));
            first.and_then(|op| match op {
                OpSettings::Gradient(mut g) => {
                    read_gradient(r, &mut g);
                    Some(OpSettings::Gradient(g))
                }
                _ => None,
            })
        }
        _ => None,
    };
    Some((op?, carried))
}

/// The first of our own sub tools `like` holds for: what a file leaves out is as that one has it.
fn ours(like: impl Fn(&OpSettings) -> bool) -> Option<OpSettings> {
    let set = ToolSet::defaults();
    let mut all = set.tools.into_iter().flat_map(|t| t.groups).flat_map(|g| g.sub_tools).filter_map(|s| s.op);
    all.find(|op| like(op))
}

fn mode_of(code: i32) -> SelectMode {
    match code {
        1 => SelectMode::Add,
        2 => SelectMode::Remove,
        3 => SelectMode::Intersect,
        _ => SelectMode::New,
    }
}

fn read_fill(r: &Row, f: &mut FillTool) {
    set(&mut f.lasso_multi, r.int("SelectOperationMethod").map(|v| v == 1));
    set(&mut f.size, r.length("BrushSize", "BrushSizeUnit").map(|l| l.pixels()));
    set(&mut f.connected, r.flag("FillContinuousPixel"));
    set(&mut f.close_gap_on, r.flag("FillUseCloseGap"));
    set(&mut f.close_gap, r.length("FillCloseGap", "FillCloseGapUnit").map(|l| l.pixels()));
    set(&mut f.narrow, r.flag("FillSoakIntoNarrowArea"));
    set(&mut f.skip_on, r.flag("FillUseNotStartColor"));
    // (a level in 32 bits, its byte four times over)
    let level = |c: &str| r.int(c).map(|v| if v > 255 { (v >> 24) as u8 } else { v as u8 });
    for (slot, c) in
        f.skip_colour.iter_mut().zip(["FillNotStartColorRed", "FillNotStartColorGreen", "FillNotStartColorBlue"])
    {
        set(slot, level(c));
    }
    set(&mut f.tolerance, r.num("FillColorMargin").map(|v| v.clamp(0.0, 100.0)));
    set(&mut f.scaling_on, r.flag("FillUseExpand"));
    set(&mut f.scaling, r.length("FillExpandLength", "FillExpandLengthUnit").map(|l| l.pixels()));
    set(&mut f.scale_mode, r.code("FillExpandType").map(ScaleMode::from_code));
    set(&mut f.refer_multiple, r.flag("FillReferMultiLayer"));
    let refer = r.int("FillReferLayerType").and_then(|v| Refer::ALL.get(usize::try_from(v).ok()?).copied());
    set(&mut f.refer, refer);
    set(&mut f.exclude.text, r.flag("FillNotReferText"));
    set(&mut f.exclude.editing, r.flag("FillNotReferCurrent"));
    set(&mut f.exclude.paper, r.flag("FillNotReferPaper"));
    set(&mut f.exclude.locked, r.flag("FillNotReferLocked"));
    set(&mut f.exclude.draft, r.flag("FillNotReferDraft"));
    set(&mut f.vector_path, r.flag("FillReferVectorCenter"));
    set(&mut f.opacity, r.num("Opacity").map(|v| v.clamp(0.0, 100.0)));
    // (a lasso's or a pen's edge is the stroke's, a press's the area's)
    let smooth = if matches!(f.kind, FillKind::Enclose | FillKind::Leftover) {
        r.int("AntiAlias").map(|v| v != 0)
    } else {
        r.flag("FillAntiAlias")
    };
    set(&mut f.anti_aliasing, smooth);
    set(&mut f.mode, r.code("SelectCreateType").map(mode_of));
    let kept_or_not = |c: &str| r.int(c).and_then(|v| u8::try_from(v).ok()).filter(|v| *v <= 2);
    set(&mut f.black, kept_or_not("ContourFillUseBlack"));
    set(&mut f.transparent, kept_or_not("ContourFillUseTrans"));
    set(&mut f.graph, r.bytes("ContourFillBlendGraph").and_then(super::curve_of));
}

fn read_select(r: &Row, s: &mut SelectTool) {
    set(&mut s.mode, r.code("SelectCreateType").map(mode_of));
    set(&mut s.anti_aliasing, r.code("AntiAlias").map(AntiAliasing::from_code));
    // (a length given for the sides rather than a ratio: not something the app has)
    set(&mut s.fixed_aspect, r.flag("FixedShapeUseAspect"));
    if let (Some(w), Some(h)) = (r.num("FixedShapeWidthRate"), r.num("FixedShapeHeightRate"))
        && w > 0.0
        && h > 0.0
    {
        s.aspect = (w, h);
    }
    set(&mut s.adjust_angle, r.flag("RotateShape"));
    set(&mut s.magnetic, r.flag("SelectUseSnap"));
    set(&mut s.lasso_multi, r.int("SelectOperationMethod").map(|v| v == 1));
    set(&mut s.magnet_vectors, r.flag("SelectSnapToVectorCenter"));
    set(&mut s.interlock, r.flag("SelectMoveImage"));
    set(&mut s.start_centre, r.flag("ShapeStartCenter"));
}

fn read_gradient(r: &Row, g: &mut GradientTool) {
    if let Some(nodes) = r.bytes("GradationData").and_then(nodes_of) {
        g.nodes = nodes;
        g.node = 0;
    }
    let form = |c| match c {
        1 => GradientForm::Circle,
        2 => GradientForm::Ellipse,
        _ => GradientForm::Line,
    };
    let edge = |c| match c {
        1 => EdgeProcess::Repeat,
        2 => EdgeProcess::Reverse,
        3 => EdgeProcess::NotDraw,
        _ => EdgeProcess::NoRepeat,
    };
    set(&mut g.form, r.code("GradationShapeKind").map(form));
    set(&mut g.edge, r.code("GradationRepeatType").map(edge));
    set(&mut g.snap, r.flag("LineLockAngle"));
    set(&mut g.snap_step, r.num("LineLockAngleStep").filter(|v| *v > 0.0));
    set(&mut g.new_layer, r.flag("GradationMakeLayer"));
    set(&mut g.opacity, r.num("Opacity").map(|v| v.clamp(0.0, 100.0)));
    set(&mut g.blend, r.code("CompositeMode").map(BlendMode::from_code));
}

/// A gradient bar's nodes: a head (its size, a node's size, how many), each node's red, green, blue and
/// opacity (32 bits each), its flags (1 the main colour, 2 the sub colour, 16 a curve of its own), its
/// place in 32768ths and its curve's points; then the curves.
fn nodes_of(b: &[u8]) -> Option<Vec<GradientNode>> {
    let (head, each, count) = (be32(b, 0)? as usize, be32(b, 4)? as usize, be32(b, 8)? as usize);
    if each < 28 || !(1..=256).contains(&count) {
        return None;
    }
    let mut curves = head + count * each;
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let word = |k: usize| be32(b, head + i * each + k * 4);
        let (flags, points) = (word(4)?, word(6)? as usize);
        let part = |k: usize| word(k).map(|v| (v >> 24) as u8);
        let colour = match flags & 3 {
            1 => NodeColour::Main,
            2 => NodeColour::Sub,
            _ => NodeColour::Own(Rgba::from_rgb_hex(word(0)? >> 24 << 16 | word(1)? >> 24 << 8 | word(2)? >> 24)),
        };
        let mut node = GradientNode::new(word(5)? as f32 / 32_768.0, f32::from(part(3)?) / 255.0, colour);
        if points > 0 {
            let at = |k: usize| Some((be_f64(b, curves + k * 16)? as f32, be_f64(b, curves + k * 16 + 8)? as f32));
            let list: Vec<(f32, f32)> = (0..points.min(64)).map(at).collect::<Option<_>>()?;
            curves += points * 16;
            node.curve = (flags & 16 != 0 && list.len() >= 2).then(|| Curve::new(&list));
        }
        out.push(node);
    }
    Some(out)
}
