//! The tools that don't lay strokes: the selection area (rectangle, ellipse, lasso, polyline), the
//! fill (referring to the editing layer or to the other layers too), the gradient and the text
//! tool. Their sub tools' settings, each row's item number as the tool settings palette shows them
//! (the numbers sub tool files keep), our defaults (set from the measured ones), and laying a
//! gradient onto a layer.

use std::sync::Arc;

use crate::blend::{self, Px};
use crate::colour::Rgba;
use crate::curve::Curve;
use crate::fills::{GRADIENT_CORRECTION, GRADIENT_MIX, Gradient, GradientEdge, GradientShape, GradientStop};
use crate::flood::{FillSettings, ScaleMode};
use crate::geom::IRect;
use crate::raster::{Raster, TILE, TILE_BYTES, Tile, next_version};
use crate::selection::{SelectMode, Selection};
use crate::subtool::{AntiAliasing, BlendMode, BrushSettings};

/// The items (rows) these tools show, by the numbers their files keep.
pub mod item {
    pub const SELECT_MODE: u32 = 3000;
    /// Interlock selection and image (a toggle the advanced settings show).
    pub const INTERLOCK: u32 = 3010;
    /// The rectangle's and ellipse's Snap angle (under Adjust angle after fixed), Start from
    /// center and Enable snapping.
    pub const ROTATE_SNAP: u32 = 3211;
    pub const START_CENTRE: u32 = 3220;
    pub const ENABLE_SNAP: u32 = 3240;
    pub const ASPECT: u32 = 3310;
    pub const ADJUST_ANGLE: u32 = 3212;
    pub const MAGNETIC: u32 = 3700;
    pub const MAGNET_LEVEL: u32 = 3701;
    pub const MAGNET_VECTOR: u32 = 3702;
    pub const LASSO_MODE: u32 = 3600;
    pub const CONNECTED: u32 = 5200;
    pub const CLOSE_GAP: u32 = 5101;
    pub const TOLERANCE: u32 = 5120;
    pub const AREA_SCALING: u32 = 5111;
    pub const SCALING_MODE: u32 = 5112;
    pub const REFER_MULTIPLE: u32 = 5001;
    pub const VECTOR_PATH: u32 = 5020;
    pub const FILL_ANTI_ALIASING: u32 = 5130;
    pub const GRADIENT: u32 = 5400;
    pub const SHAPE: u32 = 5402;
    pub const EDGE: u32 = 5401;
    pub const SNAP_ANGLE: u32 = 3231;
    pub const WHERE: u32 = 5430;
    pub const APPLY_TO: u32 = 7052;
    pub const DRAG: u32 = 7051;
    pub const TEXT_SELECT_MODE: u32 = 7053;
    pub const FONT: u32 = 7000;
    pub const FONT_SIZE: u32 = 7001;
    pub const STYLE: u32 = 7002;
    pub const ALIGNMENT: u32 = 7004;
    pub const WRAP: u32 = 7032;
    pub const DIRECTION: u32 = 7003;
    pub const TEXT_COLOUR: u32 = 7025;
    pub const TEXT_MODE: u32 = 7043;
    pub const KEEP_ASPECT: u32 = 7044;
    /// The rows a text being typed shows besides (our own numbers: never stored).
    pub const TEXT_ANTI_ALIASING: u32 = 7060;
    pub const TEXT_LIST: u32 = 7061;
    pub const CIRCULAR: u32 = 7062;
    pub const JUSTIFY: u32 = 7063;
    /// Circular text's rows under its "+" (our own numbers: never stored).
    pub const CIRCLE_RADIUS: u32 = 7064;
    pub const CIRCLE_DIRECTION: u32 = 7065;
    pub const CIRCLE_EVEN: u32 = 7066;
    /// The Reading rows while a text is typed (our own numbers: never stored): Reading setting
    /// (the selected characters' reading), Reading size, Reading position with Adjust reading and
    /// the space from the text, Reading space with its Free spacing.
    pub const READING: u32 = 7067;
    pub const READING_SIZE: u32 = 7068;
    pub const READING_POSITION: u32 = 7069;
    pub const READING_ADJUST: u32 = 7070;
    pub const READING_DISTANCE: u32 = 7071;
    pub const READING_SPACE: u32 = 7072;
    pub const READING_SPACE_VALUE: u32 = 7073;
    pub const TARGET_COLOUR: u32 = 5300;
    /// The freeform gradient's Black, Transparent color and output curve.
    pub const BLACK: u32 = 5600;
    pub const TRANSPARENT: u32 = 5601;
    pub const BLEND_GRAPH: u32 = 5602;
}

/// The shape a selection sub tool draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SelectShape {
    /// Dragged from corner to corner.
    Rectangle,
    Ellipse,
    /// Drawn freehand, closed when let go.
    Lasso,
    /// A corner at each press, closed on the first corner or a double press.
    Polyline,
    /// Painted like a brush (the selection pen; the erase selection pen takes away): its size,
    /// hardness, density and stabilization are the sub tool's brush settings.
    Pen,
    /// Drawn freehand round a drawing: the shape less the clear area reaching its edge (Shrink
    /// selection, measured).
    Shrink,
}

/// A selection sub tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectTool {
    pub shape: SelectShape,
    pub mode: SelectMode,
    pub anti_aliasing: AntiAliasing,
    /// The rectangle or ellipse keeps a width-to-height ratio (1:1 at first).
    pub fixed_aspect: bool,
    pub aspect: (f32, f32),
    pub adjust_angle: bool,
    /// The lasso snaps (the magnetic lasso, measured: onto vector lines' paths).
    pub magnetic: bool,
    /// The lasso takes several strokes (else one).
    pub lasso_multi: bool,
    /// The magnetic lasso snaps onto vector paths (measured: on at first).
    pub magnet_vectors: bool,
    /// Interlock selection and image: a drag moves the selection with the pixels under it (off
    /// in every stored sub tool).
    pub interlock: bool,
    /// The rectangle or ellipse is dragged out from its middle (off in every stored sub tool).
    pub start_centre: bool,
}

/// How far (canvas pixels) the magnetic lasso's presses snap onto a vector line's path (measured:
/// 140 px snapped, 350 didn't; stored 200).
pub const MAGNET_REACH: f32 = 200.0;

/// The kinds of layer "refer multiple" leaves out (Exclude from reference: one toggle each).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ReferExclude {
    /// Text and balloon layers.
    pub text: bool,
    /// The layer being filled.
    pub editing: bool,
    pub paper: bool,
    pub locked: bool,
    pub draft: bool,
}

impl ReferExclude {
    /// Every stored sub tool's: the draft layers and the paper left out.
    pub const STORED: ReferExclude =
        ReferExclude { text: false, editing: false, paper: true, locked: false, draft: true };

    /// Whether layer `l` is left out while `editing` is the layer being filled (a folder left out
    /// takes its layers with it).
    pub fn drops(&self, l: &crate::document::Layer, editing: crate::document::LayerId) -> bool {
        use crate::document::LayerKind;
        (self.text && matches!(l.kind, LayerKind::Text | LayerKind::Balloon))
            || (self.editing && l.id == editing)
            || (self.locked && l.locked)
            || (self.draft && l.draft)
    }
}

/// Which layers "refer multiple" looks at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Refer {
    #[default]
    All,
    Reference,
    Selected,
    Folder,
}

impl Refer {
    pub const ALL: [Refer; 4] = [Refer::All, Refer::Reference, Refer::Selected, Refer::Folder];
}

/// How a fill sub tool finds its area.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FillKind {
    /// The area joined to the press.
    Press,
    /// The closed areas lying wholly inside a lasso (Enclose and fill).
    Enclose,
    /// The closed areas a stroke covers all of (the Leftover pen).
    Leftover,
    /// The area joined to the press made the selection (the auto select tool).
    Select,
    /// The area joined to the press filled with a gradient of its edge's two main colours (the
    /// freeform gradient, see `freeform`).
    Freeform,
}

/// A fill sub tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct FillTool {
    pub kind: FillKind,
    /// The lasso takes several strokes (Enclose and fill).
    pub lasso_multi: bool,
    /// The Leftover pen's width, pixels.
    pub size: f32,
    pub connected: bool,
    pub close_gap_on: bool,
    pub close_gap: f32,
    /// Fill narrow areas: with the gaps closed, the slivers they would leave filled too (a hidden
    /// row, on for every sub tool closing gaps but the Leftover pen).
    pub narrow: bool,
    /// Do not start filling on a colour: a press on `skip_colour` (straight, any opacity) fills
    /// nothing (off, black, in every stored sub tool).
    pub skip_on: bool,
    pub skip_colour: [u8; 3],
    /// 0..100.
    pub tolerance: f32,
    pub scaling_on: bool,
    pub scaling: f32,
    pub scale_mode: ScaleMode,
    /// Looks at the other layers (by `refer`), else the editing layer only.
    pub refer_multiple: bool,
    pub refer: Refer,
    /// The kinds of layer the other layers looked at leave out.
    pub exclude: ReferExclude,
    pub vector_path: bool,
    /// 0..100.
    pub opacity: f32,
    pub anti_aliasing: bool,
    /// How the area joins what is selected (the auto select tool).
    pub mode: SelectMode,
    /// The freeform gradient's Black and Transparent color (`freeform::LEAVE_OUT`, `INCLUDE`,
    /// `REPLACE`) and its output curve.
    pub black: u8,
    pub transparent: u8,
    pub graph: Curve,
}

impl FillTool {
    /// The settings the area is worked out with.
    pub fn fill_settings(&self) -> FillSettings {
        FillSettings {
            connected: self.connected,
            close_gap: self.close_gap_on.then_some(self.close_gap),
            narrow: self.narrow,
            skip: self.skip_on.then_some(self.skip_colour),
            tolerance: self.tolerance,
            scaling: self.scaling_on.then_some((self.scaling, self.scale_mode)),
            smooth: self.anti_aliasing,
        }
    }
}

/// Which colours a gradient sub tool runs between.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GradientColours {
    /// The drawing colour to clear.
    MainToClear,
    /// The main colour to the sub colour.
    MainToSub,
    /// Bands of the drawing colour and clear.
    Stripe,
    /// Bands of the main and sub colours.
    SubStripe,
    /// Nodes the sub tool carries itself (the sky, rainbow, erase and manga presets).
    Own,
}

/// How a gradient sub tool spreads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GradientForm {
    Line,
    Circle,
    Ellipse,
}

/// What a gradient sub tool shows past its ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EdgeProcess {
    /// The end colours on and on.
    NoRepeat,
    Repeat,
    /// Mirrored, back and forth.
    Reverse,
    /// Nothing past them.
    NotDraw,
}

impl EdgeProcess {
    pub const ALL: [EdgeProcess; 4] =
        [EdgeProcess::NoRepeat, EdgeProcess::Repeat, EdgeProcess::Reverse, EdgeProcess::NotDraw];

    fn edge(self) -> GradientEdge {
        match self {
            EdgeProcess::NoRepeat => GradientEdge::Extend,
            EdgeProcess::Repeat => GradientEdge::Repeat,
            EdgeProcess::Reverse => GradientEdge::Reflect,
            EdgeProcess::NotDraw => GradientEdge::Nothing,
        }
    }
}

/// A gradient sub tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientTool {
    pub colours: GradientColours,
    pub form: GradientForm,
    pub edge: EdgeProcess,
    pub snap: bool,
    /// Degrees.
    pub snap_step: f32,
    /// Makes a gradient layer (else draws on the editing layer).
    pub new_layer: bool,
    /// 0..100.
    pub opacity: f32,
    pub blend: BlendMode,
    /// The bar's nodes, in order along it.
    pub nodes: Vec<GradientNode>,
    /// The chosen node.
    pub node: usize,
    /// How colours mix between nodes ([`crate::gradmap::MIX_MODES`]) and Perceptual's brightness
    /// correction ([`crate::gradmap::CORRECTIONS`]).
    pub mix: u8,
    pub correction: u8,
}

/// Where a gradient node's colour comes from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeColour {
    Main,
    Sub,
    /// A colour of its own.
    Own(Rgba),
}

/// A node on a gradient sub tool's bar.
#[derive(Clone, Debug, PartialEq)]
pub struct GradientNode {
    /// 0..1 along the bar.
    pub at: f32,
    /// 0..1.
    pub opacity: f32,
    pub colour: NodeColour,
    /// Its mixing rate curve towards the next node when ticked (else the standard one,
    /// [`crate::fills::MIX_CURVE`]).
    pub curve: Option<Curve>,
}

impl GradientNode {
    pub fn new(at: f32, opacity: f32, colour: NodeColour) -> GradientNode {
        GradientNode { at, opacity, colour, curve: None }
    }

    /// Its colour with `main` and `sub` as the drawing colours, its opacity in the alpha.
    pub fn resolve(&self, main: Rgba, sub: Rgba) -> Rgba {
        let c = match self.colour {
            NodeColour::Main => main,
            NodeColour::Sub => sub,
            NodeColour::Own(c) => c,
        }
        .clamped();
        c.with_alpha(c.a * self.opacity.clamp(0.0, 1.0))
    }
}

/// A preset's nodes (measured: the clear end is white at opacity 0).
pub fn preset_nodes(colours: GradientColours) -> Vec<GradientNode> {
    let n = GradientNode::new;
    let clear = NodeColour::Own(Rgba::WHITE);
    match colours {
        GradientColours::MainToClear => vec![n(0.0, 1.0, NodeColour::Main), n(1.0, 0.0, clear)],
        GradientColours::MainToSub => vec![n(0.0, 1.0, NodeColour::Main), n(1.0, 1.0, NodeColour::Sub)],
        GradientColours::Stripe => {
            vec![n(0.0, 1.0, NodeColour::Main), n(0.5, 1.0, NodeColour::Main), n(0.5, 0.0, clear), n(1.0, 0.0, clear)]
        }
        GradientColours::SubStripe => vec![
            n(0.0, 1.0, NodeColour::Main),
            n(0.5, 1.0, NodeColour::Main),
            n(0.5, 1.0, NodeColour::Sub),
            n(1.0, 1.0, NodeColour::Sub),
        ],
        // the sub tool carries its nodes
        GradientColours::Own => Vec::new(),
    }
}

/// One of a stock preset's nodes: its place in 32768ths of the bar, its own colour, opacity 1.
fn stock_node(at: u16, rgb: u32) -> GradientNode {
    GradientNode::new(f32::from(at) / 32768.0, 1.0, NodeColour::Own(Rgba::from_rgb_hex(rgb)))
}

/// The stock gradient presets after the four main / sub ones, in the list's order, with the
/// stored nodes, shape, edge, blending and where each one goes.
pub fn stock_gradients() -> Vec<(&'static str, GradientTool)> {
    let tool = |form, edge, blend, new_layer, nodes: Vec<GradientNode>| GradientTool {
        colours: GradientColours::Own,
        form,
        edge,
        snap: false,
        snap_step: 45.0,
        new_layer,
        opacity: 100.0,
        blend,
        nodes,
        node: 0,
        mix: GRADIENT_MIX,
        correction: GRADIENT_CORRECTION,
    };
    let line = |nodes: &[(u16, u32)]| {
        let nodes = nodes.iter().map(|&(at, rgb)| stock_node(at, rgb)).collect();
        tool(GradientForm::Line, EdgeProcess::NoRepeat, BlendMode::Normal, false, nodes)
    };
    // a colour to white at opacity 0
    let to_clear = |rgb| vec![stock_node(0, rgb), GradientNode::new(1.0, 0.0, NodeColour::Own(Rgba::WHITE))];
    let mut list = vec![
        (
            "Photosphere",
            tool(
                GradientForm::Circle,
                EdgeProcess::NotDraw,
                BlendMode::Normal,
                false,
                vec![
                    stock_node(3287, 0xFFFFFF),
                    GradientNode::new(22938.0 / 32768.0, 1.0, NodeColour::Main),
                    GradientNode::new(1.0, 0.0, NodeColour::Sub),
                ],
            ),
        ),
        ("Blue sky", line(&[(0, 0x002073), (11241, 0x0069B7), (22482, 0x00A2BF), (32768, 0xB8FFFB)])),
        ("Midday sky", line(&[(0, 0x187EDD), (17039, 0x73DBFE), (26870, 0xB8F5FF), (32768, 0xDEFCFF)])),
        (
            "Sunset",
            line(&[
                (0, 0x000000),
                (8582, 0x772B34),
                (16384, 0xF73C1C),
                (22800, 0xFF871D),
                (28555, 0xFFE235),
                (32768, 0xFFFFA3),
            ]),
        ),
        ("Night sky", line(&[(0, 0x000000), (15729, 0x1B2155), (32768, 0x3E77BA)])),
        (
            "Rainbow",
            GradientTool {
                edge: EdgeProcess::Repeat,
                ..line(&[
                    (0, 0xFF0000),
                    (5571, 0xFFFF00),
                    (10817, 0x00FF00),
                    (16384, 0x00FFFF),
                    (21955, 0x0000FF),
                    (27197, 0xFF00FF),
                    (32768, 0xFF0000),
                ])
            },
        ),
        (
            "Gradient erase",
            tool(GradientForm::Line, EdgeProcess::NoRepeat, BlendMode::Erase, false, to_clear(0xFFFFFF)),
        ),
        (
            "Manga gradient",
            tool(GradientForm::Line, EdgeProcess::NoRepeat, BlendMode::Normal, true, to_clear(0x000000)),
        ),
    ];
    // the stored mixing rate curves, ticked, node by node from the first
    type Points = &'static [(f32, f32)];
    let sky: [Points; 3] = [
        &[(0.0, 0.0), (0.25, 0.1), (0.8384, 0.9044), (1.0, 1.0)],
        &[(0.0, 0.0), (1.0, 1.0)],
        &[(0.0, 0.0), (0.197, 0.1176), (0.75, 0.9), (1.0, 1.0)],
    ];
    let curves: [(&str, &[Points]); 5] = [
        ("Photosphere", &[&[(0.0, 0.0), (0.5303, 0.1103), (0.8586, 0.9632), (1.0, 1.0)]]),
        ("Blue sky", &sky),
        ("Midday sky", &sky),
        (
            "Sunset",
            &[
                &[(0.0, 0.0), (0.2525, 0.0515), (0.8535, 0.9118), (1.0, 1.0)],
                &[(0.0, 0.0), (0.1465, 0.0662), (0.75, 0.9), (1.0, 1.0)],
                &[(0.0, 0.0), (0.25, 0.1), (1.0, 1.0)],
                &[(0.0, 0.0), (1.0, 1.0)],
                &[(0.0, 0.0), (0.75, 0.9), (1.0, 1.0)],
            ],
        ),
        (
            "Night sky",
            &[
                &[(0.0, 0.0), (0.3636, 0.0147), (0.8131, 0.8529), (1.0, 1.0)],
                &[(0.0, 0.0), (0.2424, 0.1618), (0.6869, 1.0), (1.0, 1.0)],
            ],
        ),
    ];
    for (name, stored) in curves {
        if let Some((_, t)) = list.iter_mut().find(|(n, _)| *n == name) {
            for (node, pts) in t.nodes.iter_mut().zip(stored) {
                node.curve = Some(Curve::new(pts));
            }
        }
    }
    list
}

impl GradientTool {
    /// The bar's gradient in `main` and `sub`, from 0 to 1.
    fn bar(&self, main: Rgba, sub: Rgba) -> Gradient {
        self.gradient(main, sub, (0.0, 0.0), (1.0, 0.0))
    }

    /// Picks the node near share `t` of the bar (within `reach`), or adds one there in the
    /// gradient's colour and opacity at that point, a colour of its own (measured): its index,
    /// chosen.
    pub fn grab_node(&mut self, t: f32, reach: f32, main: Rgba, sub: Rgba) -> usize {
        let t = if t.is_finite() { t.clamp(0.0, 1.0) } else { 0.0 };
        let near = self
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (i, (n.at - t).abs()))
            .filter(|(_, d)| *d <= reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let i = near.unwrap_or_else(|| {
            let c = self.bar(main, sub).colour_at(t);
            let at = self.nodes.iter().position(|n| n.at > t).unwrap_or(self.nodes.len());
            self.nodes.insert(at, GradientNode::new(t, c.a, NodeColour::Own(c.with_alpha(1.0))));
            at
        });
        self.node = i;
        i
    }

    /// Node `i` moved to share `t`, kept between its neighbours.
    pub fn move_node(&mut self, i: usize, t: f32) {
        if !t.is_finite() {
            return;
        }
        let lo = i.checked_sub(1).and_then(|j| self.nodes.get(j)).map_or(0.0, |n| n.at);
        let hi = self.nodes.get(i + 1).map_or(1.0, |n| n.at);
        if let Some(n) = self.nodes.get_mut(i) {
            n.at = t.clamp(lo, hi);
        }
    }

    /// Node `i` taken away (two always stay): the one to its right chosen. Whether it went.
    pub fn delete_node(&mut self, i: usize) -> bool {
        if self.nodes.len() <= 2 || i >= self.nodes.len() {
            return false;
        }
        self.nodes.remove(i);
        self.node = i.min(self.nodes.len() - 1);
        true
    }

    /// The bar turned end for end: each stretch's mixing rate curve turned with it, onto the node
    /// now starting it.
    pub fn flip(&mut self) {
        let turned: Vec<Option<Curve>> = self
            .nodes
            .iter()
            .map(|n| {
                n.curve.as_ref().map(|c| {
                    let pts: Vec<(f32, f32)> = c.points().iter().rev().map(|&(x, y)| (1.0 - x, 1.0 - y)).collect();
                    Curve::new(&pts)
                })
            })
            .collect();
        for n in &mut self.nodes {
            n.at = 1.0 - n.at;
        }
        self.nodes.reverse();
        // node i now starts the stretch the node after it started before the turn
        let count = self.nodes.len();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let before = count - 1 - i;
            n.curve = before.checked_sub(1).and_then(|j| turned.get(j).cloned()).flatten();
        }
        self.node = self.nodes.len().saturating_sub(1).saturating_sub(self.node);
    }

    /// The gradient from `start` to `end` (canvas pixels) in `main` and `sub`.
    pub fn gradient(&self, main: Rgba, sub: Rgba, start: (f32, f32), end: (f32, f32)) -> Gradient {
        let main = main.clamped();
        let sub = sub.clamped();
        let stops = self
            .nodes
            .iter()
            .map(|n| GradientStop { at: n.at, colour: n.resolve(main, sub), curve: n.curve.clone() })
            .collect();
        let forced = match self.colours {
            GradientColours::Stripe | GradientColours::SubStripe => Some(GradientEdge::Repeat),
            _ => None,
        };
        let shape = match self.form {
            GradientForm::Line => GradientShape::Line,
            GradientForm::Circle => GradientShape::Circle,
            GradientForm::Ellipse => GradientShape::Ellipse,
        };
        let edge =
            if self.edge == EdgeProcess::NoRepeat { forced.unwrap_or(self.edge.edge()) } else { self.edge.edge() };
        Gradient { stops, start, end, shape, edge, thickness: 1.0, mix: self.mix, correction: self.correction }
    }

    /// The ellipse gradient round `centre` (canvas pixels) with radii `radii` (along the canvas's
    /// width and height before the turn), turned by `angle` (radians, clockwise on the canvas).
    pub fn ellipse(&self, main: Rgba, sub: Rgba, centre: (f32, f32), radii: (f32, f32), angle: f32) -> Gradient {
        let (rx, ry) = (radii.0.abs().max(1.0), radii.1.abs().max(1.0));
        let end = (centre.0 + rx * angle.cos(), centre.1 + rx * angle.sin());
        Gradient { shape: GradientShape::Ellipse, thickness: ry / rx, ..self.gradient(main, sub, centre, end) }
    }
}

/// Where the text tool's colour comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextColour {
    Main,
    Sub,
    Own,
}

/// The text tool's settings.
#[derive(Clone, Debug, PartialEq)]
pub struct TextTool {
    /// Points.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    /// 0 left, 1 centre, 2 right.
    pub alignment: u8,
    pub wrap: bool,
    pub vertical: bool,
    pub colour: TextColour,
    pub own: Rgba,
    pub keep_aspect: bool,
    /// The face's PostScript name (empty: the system's text font, as the tool starts).
    pub font: String,
    /// What a drag does (measured list): 0 makes a text box, 1 selects text, 2 nothing more than a
    /// press.
    pub drag: u8,
    /// New texts set round a circle (stored `TextLayoutCircularEnabled`), its radius in canvas
    /// pixels (`TextLayoutCircularRadius`), clockwise or not (`TextLayoutCircularDirection` 0 or
    /// 1) and spaced evenly (`TextLayoutCircularJustify`).
    pub circular: bool,
    pub radius: f32,
    pub clockwise: bool,
    pub even: bool,
    /// The look new readings take (stored `TextRubySize` 50, `TextRubyAlignment` 0,
    /// `TextRubyPosition` 0, `TextRubyDistance` 0, `TextRubyWordSpaceJustify` 4 (Free),
    /// `TextRubyWordSpace` 0): their run and text unset.
    pub reading: crate::text::Reading,
}

impl TextTool {
    /// The rows while a text is typed (measured: the text colour goes; anti-aliasing, the text list
    /// and circular text come in after the direction).
    pub fn editing_shown() -> Vec<u32> {
        use item::*;
        vec![
            APPLY_TO,
            DRAG,
            TEXT_SELECT_MODE,
            FONT,
            FONT_SIZE,
            STYLE,
            ALIGNMENT,
            WRAP,
            JUSTIFY,
            DIRECTION,
            TEXT_ANTI_ALIASING,
            TEXT_LIST,
            READING,
            READING_SIZE,
            READING_POSITION,
            READING_ADJUST,
            READING_DISTANCE,
            READING_SPACE,
            READING_SPACE_VALUE,
            CIRCULAR,
            CIRCLE_RADIUS,
            CIRCLE_DIRECTION,
            CIRCLE_EVEN,
            TEXT_MODE,
            KEEP_ASPECT,
        ]
    }

    /// The circle a new text is set round, when the tool sets new texts round one (its stretch as
    /// the tool's alignment, direction and spacing set it).
    pub fn circle(&self) -> Option<crate::text::TextCircle> {
        let align = crate::text::TextAlign::from_code(self.alignment);
        self.circular
            .then(|| crate::text::TextCircle::new(self.radius, self.clockwise, self.even, align, self.vertical))
    }
}

/// The lasso fill's settings (it fills the shape drawn with the main colour).
#[derive(Clone, Debug, PartialEq)]
pub struct LassoFillTool {
    pub magnetic: bool,
    /// The lasso takes several strokes (else one).
    pub lasso_multi: bool,
    /// 0..100.
    pub opacity: f32,
    pub blend: BlendMode,
    pub anti_aliasing: AntiAliasing,
    pub stabilization: u8,
}

/// A sub tool's settings when it isn't a brush.
#[derive(Clone, Debug, PartialEq)]
pub enum OpSettings {
    Select(SelectTool),
    Fill(FillTool),
    Gradient(GradientTool),
    Text(TextTool),
    LassoFill(LassoFillTool),
}

impl OpSettings {
    /// The rows the tool settings palette shows, in order (the sub tool's own list).
    pub fn shown(&self) -> Vec<u32> {
        use item::*;
        match self {
            OpSettings::Select(s) => match s.shape {
                SelectShape::Rectangle | SelectShape::Ellipse => {
                    vec![SELECT_MODE, ASPECT, ADJUST_ANGLE, crate::subtool::item::ANTI_ALIASING]
                }
                // the magnetic lasso's section open, the lasso's folded (measured)
                SelectShape::Lasso if s.magnetic => vec![
                    SELECT_MODE,
                    MAGNETIC,
                    MAGNET_LEVEL,
                    MAGNET_VECTOR,
                    LASSO_MODE,
                    crate::subtool::item::ANTI_ALIASING,
                ],
                SelectShape::Lasso => vec![SELECT_MODE, MAGNETIC, LASSO_MODE, crate::subtool::item::ANTI_ALIASING],
                SelectShape::Polyline => vec![SELECT_MODE, crate::subtool::item::ANTI_ALIASING],
                // measured
                SelectShape::Shrink => vec![
                    SELECT_MODE,
                    TARGET_COLOUR,
                    CLOSE_GAP,
                    TOLERANCE,
                    AREA_SCALING,
                    REFER_MULTIPLE,
                    VECTOR_PATH,
                    FILL_ANTI_ALIASING,
                ],
                SelectShape::Pen => vec![
                    SELECT_MODE,
                    crate::subtool::item::SIZE,
                    crate::subtool::item::ANTI_ALIASING,
                    crate::subtool::item::HARDNESS,
                    crate::subtool::item::FLOW,
                    crate::subtool::item::STABILIZATION,
                ],
            },
            OpSettings::Fill(f) => match f.kind {
                // measured
                FillKind::Select => {
                    let mut v = vec![SELECT_MODE, CONNECTED, CLOSE_GAP, TOLERANCE, AREA_SCALING, REFER_MULTIPLE];
                    if f.refer == Refer::Reference {
                        v.push(VECTOR_PATH);
                    }
                    v.push(FILL_ANTI_ALIASING);
                    v
                }
                FillKind::Press => {
                    let mut v = vec![CONNECTED, CLOSE_GAP, TOLERANCE, AREA_SCALING, REFER_MULTIPLE];
                    if f.refer_multiple {
                        v.push(VECTOR_PATH);
                    }
                    v.extend([crate::subtool::item::OPACITY, FILL_ANTI_ALIASING]);
                    v
                }
                // measured (the stored shown items 5300, 5101, 5120, 5111, 5001, 5020, 3600, 10)
                FillKind::Enclose => vec![
                    TARGET_COLOUR,
                    CLOSE_GAP,
                    TOLERANCE,
                    AREA_SCALING,
                    REFER_MULTIPLE,
                    VECTOR_PATH,
                    LASSO_MODE,
                    crate::subtool::item::OPACITY,
                ],
                FillKind::Leftover => {
                    vec![TARGET_COLOUR, TOLERANCE, AREA_SCALING, REFER_MULTIPLE, crate::subtool::item::SIZE]
                }
                // stored: 5600, 5601, 5602, 5101, 5120, 5001
                FillKind::Freeform => vec![BLACK, TRANSPARENT, BLEND_GRAPH, CLOSE_GAP, TOLERANCE, REFER_MULTIPLE],
            },
            OpSettings::Gradient(_) => vec![
                GRADIENT,
                SHAPE,
                EDGE,
                SNAP_ANGLE,
                WHERE,
                crate::subtool::item::OPACITY,
                crate::subtool::item::BLEND_MODE,
            ],
            OpSettings::LassoFill(_) => vec![
                MAGNETIC,
                LASSO_MODE,
                crate::subtool::item::OPACITY,
                crate::subtool::item::BLEND_MODE,
                crate::subtool::item::ANTI_ALIASING,
                crate::subtool::item::STABILIZATION,
            ],
            // a circular text's sub tool shows its circle's rows after the direction (ours)
            OpSettings::Text(t) if t.circular => vec![
                APPLY_TO,
                DRAG,
                TEXT_SELECT_MODE,
                FONT,
                FONT_SIZE,
                STYLE,
                ALIGNMENT,
                WRAP,
                DIRECTION,
                CIRCULAR,
                CIRCLE_RADIUS,
                CIRCLE_DIRECTION,
                CIRCLE_EVEN,
                TEXT_COLOUR,
                TEXT_MODE,
                KEEP_ASPECT,
            ],
            OpSettings::Text(_) => vec![
                APPLY_TO,
                DRAG,
                TEXT_SELECT_MODE,
                FONT,
                FONT_SIZE,
                STYLE,
                ALIGNMENT,
                WRAP,
                DIRECTION,
                TEXT_COLOUR,
                TEXT_MODE,
                KEEP_ASPECT,
            ],
        }
    }
}

/// A default sub tool of these tools: its name, its settings, and the brush settings it carries
/// (none: [`carrier`]; the selection pens keep their size and tip there).
#[derive(Clone, Debug)]
pub struct OpSubToolDef {
    pub name: &'static str,
    pub settings: OpSettings,
    pub carrier: Option<BrushSettings>,
}

/// The selection pens' brush (measured: 30 px, hardness and density full, stabilization 2).
pub fn pen_carrier() -> BrushSettings {
    let mut s = carrier();
    s.set_size_px(30.0);
    s.correction.stabilization = 2;
    s.anti_aliasing = AntiAliasing::None;
    s
}

fn pen(mode: SelectMode) -> OpSettings {
    OpSettings::Select(SelectTool {
        shape: SelectShape::Pen,
        mode,
        anti_aliasing: AntiAliasing::None,
        fixed_aspect: false,
        aspect: (1.0, 1.0),
        adjust_angle: false,
        magnetic: false,
        lasso_multi: false,
        magnet_vectors: true,
        interlock: false,
        start_centre: false,
    })
}

/// A default tool of these: its name, key, group name, sub tools and the one first chosen.
#[derive(Clone, Debug)]
pub struct OpToolDef {
    pub name: &'static str,
    pub key: char,
    pub group: &'static str,
    pub selected: usize,
    pub sub_tools: Vec<OpSubToolDef>,
    /// The tool's groups after its first: each one's name and sub tools (its first chosen).
    pub more: Vec<(&'static str, Vec<OpSubToolDef>)>,
}

impl OpSettings {
    /// Whether `other` is a sub tool of the same sort: the two can share a group.
    pub fn same_sort(&self, other: &OpSettings) -> bool {
        let sort = |f: &FillTool| match f.kind {
            FillKind::Press | FillKind::Enclose | FillKind::Leftover => 0,
            FillKind::Select => 1,
            FillKind::Freeform => 2,
        };
        match (self, other) {
            (OpSettings::Fill(a), OpSettings::Fill(b)) => sort(a) == sort(b),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// The freeform gradient's sub tools (stored: Black and Transparent color left out, or replaced
/// with the drawing colour for the third; the output curve straight, or rising fast to the
/// lighter colour; the area as the fill's: other layers referred to without drafts or paper,
/// gaps of 1 px closed, tolerance 10, no area scaling, no anti-aliasing).
pub fn freeform(black: u8, transparent: u8, graph: &[(f32, f32)]) -> OpSettings {
    let OpSettings::Fill(mut f) = fill(true) else { return fill(true) };
    f.kind = FillKind::Freeform;
    f.close_gap = 1.0;
    f.narrow = false;
    f.scaling_on = false;
    f.anti_aliasing = false;
    f.black = black;
    f.transparent = transparent;
    f.graph = Curve::new(graph);
    OpSettings::Fill(f)
}

fn select(shape: SelectShape, anti_aliasing: AntiAliasing) -> OpSettings {
    OpSettings::Select(SelectTool {
        shape,
        mode: SelectMode::New,
        anti_aliasing,
        fixed_aspect: false,
        aspect: (1.0, 1.0),
        adjust_angle: false,
        magnetic: false,
        lasso_multi: false,
        magnet_vectors: true,
        interlock: false,
        start_centre: false,
    })
}

/// The magnetic lasso (measured: snapping on, several presses, anti-aliasing middle).
fn magnetic_lasso() -> OpSettings {
    OpSettings::Select(SelectTool {
        shape: SelectShape::Lasso,
        mode: SelectMode::New,
        anti_aliasing: AntiAliasing::Middle,
        fixed_aspect: false,
        aspect: (1.0, 1.0),
        adjust_angle: false,
        magnetic: true,
        lasso_multi: true,
        magnet_vectors: true,
        interlock: false,
        start_centre: false,
    })
}

fn fill(refer_multiple: bool) -> OpSettings {
    OpSettings::Fill(FillTool {
        kind: FillKind::Press,
        lasso_multi: false,
        size: 50.0,
        connected: true,
        close_gap_on: true,
        close_gap: 2.0,
        narrow: true,
        skip_on: false,
        skip_colour: [0, 0, 0],
        tolerance: 10.0,
        scaling_on: refer_multiple,
        scaling: 10.0,
        scale_mode: ScaleMode::Darkest,
        refer_multiple,
        refer: Refer::All,
        exclude: ReferExclude::STORED,
        vector_path: false,
        opacity: 100.0,
        anti_aliasing: true,
        mode: SelectMode::New,
        black: crate::freeform::LEAVE_OUT,
        transparent: crate::freeform::LEAVE_OUT,
        graph: Curve::linear(),
    })
}

/// Enclose and fill and the Leftover pen (their stored settings: close gap 2 for the lasso only,
/// tolerance 30 / 70, area scaling 10 px to the darkest pixel for the lasso only, all layers).
fn closed(kind: FillKind) -> OpSettings {
    let enclose = kind == FillKind::Enclose;
    OpSettings::Fill(FillTool {
        kind,
        lasso_multi: false,
        size: 50.0,
        connected: true,
        close_gap_on: enclose,
        close_gap: 2.0,
        narrow: enclose,
        skip_on: false,
        skip_colour: [0, 0, 0],
        tolerance: if enclose { 30.0 } else { 70.0 },
        scaling_on: enclose,
        scaling: 10.0,
        scale_mode: ScaleMode::Darkest,
        refer_multiple: true,
        refer: Refer::All,
        exclude: ReferExclude::STORED,
        vector_path: false,
        opacity: 100.0,
        anti_aliasing: true,
        mode: SelectMode::New,
        black: crate::freeform::LEAVE_OUT,
        transparent: crate::freeform::LEAVE_OUT,
        graph: Curve::linear(),
    })
}

/// The auto select tool's sub tools (their stored settings: those of the fill tool's referring
/// ones; the third refers to the reference layers up to vector paths, without area scaling).
fn auto_select(refer_multiple: bool, referred: bool) -> OpSettings {
    let OpSettings::Fill(mut f) = fill(refer_multiple && !referred) else { return fill(false) };
    f.kind = FillKind::Select;
    f.refer_multiple = refer_multiple;
    if referred {
        f.refer = Refer::Reference;
        f.vector_path = true;
        // its stored exclusions keep the draft layers
        f.exclude.draft = false;
    }
    OpSettings::Fill(f)
}

/// Shrink selection's own fixed settings (measured: close gap 2, tolerance 0, all layers, no
/// area scaling; its stored narrow areas on).
pub fn shrink_settings() -> FillSettings {
    FillSettings {
        connected: true,
        close_gap: Some(2.0),
        narrow: true,
        skip: None,
        tolerance: 0.0,
        scaling: None,
        smooth: false,
    }
}

fn gradient(colours: GradientColours) -> OpSettings {
    OpSettings::Gradient(GradientTool {
        colours,
        form: GradientForm::Line,
        edge: EdgeProcess::NoRepeat,
        snap: false,
        snap_step: 45.0,
        new_layer: false,
        opacity: 100.0,
        blend: BlendMode::Normal,
        nodes: preset_nodes(colours),
        node: 0,
        mix: GRADIENT_MIX,
        correction: GRADIENT_CORRECTION,
    })
}

/// The text tool's defaults (measured: 30 pt, the main colour).
pub fn text_defaults() -> TextTool {
    TextTool {
        size: 30.0,
        bold: false,
        italic: false,
        underline: false,
        strike: false,
        alignment: 0,
        wrap: false,
        vertical: false,
        colour: TextColour::Main,
        own: Rgba::BLACK,
        keep_aspect: false,
        font: String::new(),
        drag: 0,
        circular: false,
        radius: crate::text::CIRCLE_RADIUS,
        clockwise: true,
        even: false,
        reading: crate::text::Reading::new(0, 0, ""),
    }
}

/// The circular text sub tool's settings (stored: the text's with circular text on, radius 100,
/// clockwise, not spaced evenly, a drag selecting text, the stored alignment 2: centred).
pub fn circular_text_defaults() -> TextTool {
    TextTool { circular: true, alignment: 1, drag: 1, ..text_defaults() }
}

/// Our default selection, fill, gradient and text tools (in the measured order of their sub
/// tools, each starting on the measured one).
pub fn tools() -> Vec<OpToolDef> {
    let sub = |name, settings| OpSubToolDef { name, settings, carrier: None };
    let pen_sub = |name, mode| OpSubToolDef { name, settings: pen(mode), carrier: Some(pen_carrier()) };
    vec![
        OpToolDef {
            name: "Selection area",
            key: 'M',
            group: "Selection area",
            selected: 0,
            sub_tools: vec![
                sub("Lasso", select(SelectShape::Lasso, AntiAliasing::Middle)),
                sub("Rectangle", select(SelectShape::Rectangle, AntiAliasing::None)),
                sub("Ellipse", select(SelectShape::Ellipse, AntiAliasing::Middle)),
                sub("Polyline", select(SelectShape::Polyline, AntiAliasing::Middle)),
                pen_sub("Selection pen", SelectMode::Add),
                pen_sub("Erase selection", SelectMode::Remove),
                sub("Shrink selection", select(SelectShape::Shrink, AntiAliasing::None)),
                sub("Magnetic lasso", magnetic_lasso()),
            ],
            more: Vec::new(),
        },
        OpToolDef {
            name: "Fill",
            key: 'G',
            group: "Fill",
            selected: 0,
            sub_tools: vec![
                sub("Refer other layers", fill(true)),
                sub("Refer only to editing layer", fill(false)),
                // measured: tolerance 30, area scaling 10 to the darkest pixel, all layers
                sub("Enclose and fill", closed(FillKind::Enclose)),
                // measured: opacity 100, normal, anti-aliasing middle, stabilization 6
                sub(
                    "Lasso fill",
                    OpSettings::LassoFill(LassoFillTool {
                        magnetic: false,
                        lasso_multi: false,
                        opacity: 100.0,
                        blend: BlendMode::Normal,
                        anti_aliasing: AntiAliasing::Middle,
                        stabilization: 6,
                    }),
                ),
                // measured: tolerance 70, no area scaling, all layers, 50 px
                sub("Leftover pen", closed(FillKind::Leftover)),
            ],
            more: Vec::new(),
        },
        OpToolDef {
            name: "Gradient",
            key: 'G',
            group: "Gradient",
            selected: 0,
            sub_tools: vec![
                sub("Foreground to transparent", gradient(GradientColours::MainToClear)),
                sub("Foreground to background", gradient(GradientColours::MainToSub)),
                sub("Stripe", gradient(GradientColours::Stripe)),
                sub("Background color stripe", gradient(GradientColours::SubStripe)),
            ]
            .into_iter()
            .chain(stock_gradients().into_iter().map(|(name, g)| sub(name, OpSettings::Gradient(g))))
            .collect(),
            // stored: the freeform gradient's three sub tools, the first chosen
            more: vec![(
                "Freeform gradient",
                vec![
                    sub("Normal paint", freeform(0, 0, &[(0.0, 0.0), (1.0, 1.0)])),
                    sub(
                        "The lightest shadow",
                        freeform(0, 0, &[(0.0, 0.0), (126.0 / 255.0, 252.0 / 255.0), (1.0, 1.0)]),
                    ),
                    sub("The deepest shadow", freeform(2, 2, &[(0.0, 0.0), (37.0 / 255.0, 249.0 / 255.0), (1.0, 1.0)])),
                ],
            )],
        },
        OpToolDef {
            name: "Text",
            key: 'T',
            group: "Text",
            selected: 0,
            // stored: Text, then Circular text
            sub_tools: vec![
                sub("Text", OpSettings::Text(text_defaults())),
                sub("Circular text", OpSettings::Text(circular_text_defaults())),
            ],
            more: Vec::new(),
        },
        // measured: three sub tools, the first chosen
        OpToolDef {
            name: "Auto select",
            key: 'W',
            group: "Auto select",
            selected: 0,
            sub_tools: vec![
                sub("Refer to all layers", auto_select(true, false)),
                sub("Refer to editing layer only", auto_select(false, false)),
                sub("Selection for referred layers", auto_select(true, true)),
            ],
            more: Vec::new(),
        },
    ]
}

/// The brush settings these sub tools carry alongside (none of their rows show).
pub fn carrier() -> BrushSettings {
    let mut s = BrushSettings::round(10.0);
    s.shown = Vec::new();
    s
}

/// Lays `g` onto `target` at `opacity` (0..1) by `mode`, only inside `selection` when there is
/// one; each pixel keeps its opacity when `keep_alpha`. Returns the pixels changed.
pub fn paint_gradient(
    target: &mut Raster,
    g: &Gradient,
    opacity: f32,
    mode: BlendMode,
    keep_alpha: bool,
    selection: Option<&Selection>,
) -> IRect {
    let (w, h) = (target.width(), target.height());
    let opacity = if opacity.is_finite() { opacity.clamp(0.0, 1.0) } else { 0.0 };
    let ramp = g.ramp_of(g.tool_places());
    let area = selection.map_or(IRect::from_size(w, h), Selection::bounds).intersect(target.bounds());
    // each tile on its own, several at once
    let at: Vec<(u32, u32)> = target.tiles_in(area).collect();
    let made = crate::par::map(&at, |&(tx, ty)| {
        let under = target.tile(tx, ty);
        if keep_alpha && under.is_none() {
            return None;
        }
        let mut px = under.map_or_else(|| vec![0u8; TILE_BYTES].into(), |t| t.px.clone());
        let (left, top) = ((tx * TILE) as i32, (ty * TILE) as i32);
        let mut here = IRect::EMPTY;
        for (i, px) in px.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = (left + (i as u32 % TILE) as i32, top + (i as u32 / TILE) as i32);
            if x < area.x0 || y < area.y0 || x >= area.x1 || y >= area.y1 {
                continue;
            }
            let sel = selection.map_or(1.0, |s| s.amount(x, y));
            if sel <= 0.0 {
                continue;
            }
            let p = g.at_on(&ramp, x as u32, y as u32);
            let a = p[3] * opacity * sel;
            if a <= 0.0 {
                continue;
            }
            let bytes = laid(px.map(|v| f32::from(v) / 255.0), p, a, opacity, mode, keep_alpha);
            if bytes != *px {
                *px = bytes;
                here = here.union(IRect::new(x, y, x + 1, y + 1));
            }
        }
        (!here.is_empty()).then_some((px, here))
    });
    let mut changed = IRect::EMPTY;
    for ((tx, ty), made) in at.into_iter().zip(made) {
        if let Some((px, here)) = made
            && let Some(tile) = target.tile_mut(tx, ty)
        {
            tile.px = px;
            changed = changed.union(here);
        }
    }
    changed
}

/// How a gradient is laid: its opacity (0..1) and mode, each pixel keeping its own opacity with
/// `keep_alpha`, and only inside `selection` when there is one.
#[derive(Clone, Copy, Debug)]
pub struct Laying<'a> {
    pub opacity: f32,
    pub mode: BlendMode,
    pub keep_alpha: bool,
    pub selection: Option<&'a Selection>,
}

/// What [`paint_gradient`] makes of `was`, put into `shown` while the gradient is dragged: only in the tiles
/// of `area`, the part on the screen, and each `shrink` pixels across and down alike (the power of two within
/// it), as that screen doesn't tell them apart. What is under is taken as the same screen shows it: each
/// block's mean. The tiles that come out as `shown` has them stay the ones they are, so that nobody has to
/// look at them again. With `shrink` 1 every pixel in `area` is the final one. The pictures may be `scale`
/// times smaller than the canvas the gradient and the selection are on.
pub fn draft_gradient(
    shown: &mut Raster,
    was: &Raster,
    g: &Gradient,
    by: Laying,
    area: IRect,
    shrink: u32,
    scale: u32,
) {
    let opacity = if by.opacity.is_finite() { by.opacity.clamp(0.0, 1.0) } else { 0.0 };
    let ramp = g.ramp_of(g.tool_places());
    let step = 1u32 << shrink.clamp(1, TILE).ilog2();
    let (w, h) = (was.width(), was.height());
    let area = area.intersect(was.bounds());
    let inside = by.selection.map(Selection::bounds);
    let at: Vec<(u32, u32)> = shown.tiles_in(area).collect();
    let made = crate::par::map(&at, |&(tx, ty)| {
        let under = was.tile(tx, ty);
        let (left, top) = (tx * TILE, ty * TILE);
        let edge = |v: u32| (v * scale) as i32;
        let here = IRect::new(edge(left), edge(top), edge(left + TILE), edge(top + TILE));
        if (by.keep_alpha && under.is_none()) || inside.is_some_and(|r| r.intersect(here).is_empty()) {
            return None;
        }
        let flat = under.map_or(Some([0; 4]), |t| t.px.colour());
        let look = under.filter(|_| flat.is_none()).map(|t| t.px.look());
        let below = look.as_ref().map(|l| l.as_chunks::<4>().0);
        let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
        let out = px.as_chunks_mut::<4>().0;
        match (flat, below) {
            (Some(c), _) if c != [0; 4] => out.fill(c),
            (None, Some(b)) => out.iter_mut().zip(b).for_each(|(o, b)| *o = *b),
            _ => {}
        }
        // (a tile over the canvas's edge: what is past it stays clear)
        let (across, down) = ((w - left).min(TILE), (h - top).min(TILE));
        for y in (0..down).step_by(step as usize) {
            for x in (0..across).step_by(step as usize) {
                let (x1, y1) = ((x + step).min(across), (y + step).min(down));
                let count = ((x1 - x) * (y1 - y)) as f32;
                let sel = by.selection.map_or(1.0, |s| {
                    let across = edge(left + x)..edge(left + x1);
                    let rows = (edge(top + y)..edge(top + y1)).flat_map(|v| across.clone().map(move |u| (u, v)));
                    rows.map(|(u, v)| s.amount(u, v)).sum::<f32>() / (count * (scale * scale) as f32)
                });
                if sel <= 0.0 {
                    continue;
                }
                let middle = |v: u32| (v as f32 + step as f32 / 2.0) * scale as f32;
                let p = g.at_point(&ramp, middle(left + x), middle(top + y));
                let a = p[3] * opacity * sel;
                if a <= 0.0 {
                    continue;
                }
                let rows = |v: u32| ((v * TILE + x) as usize)..((v * TILE + x1) as usize);
                let mean = match flat {
                    Some(c) => c.map(|v| f32::from(v) / 255.0),
                    None => {
                        let mut sum = [0u32; 4];
                        for p in (y..y1).filter_map(|v| out.get(rows(v))).flatten() {
                            sum.iter_mut().zip(p).for_each(|(s, v)| *s += u32::from(*v));
                        }
                        sum.map(|s| s as f32 / count / 255.0)
                    }
                };
                let made = laid(mean, p, a, opacity, by.mode, by.keep_alpha);
                for v in y..y1 {
                    if let Some(row) = out.get_mut(rows(v)) {
                        row.fill(made);
                    }
                }
            }
        }
        Some(px)
    });
    for ((tx, ty), px) in at.into_iter().zip(made) {
        let same = |t: Option<&Arc<Tile>>, px: &[u8]| match t {
            None => px.iter().all(|v| *v == 0),
            Some(t) => match t.px.colour() {
                Some(c) => px.as_chunks::<4>().0.iter().all(|p| *p == c),
                None => *t.px.look() == *px,
            },
        };
        match px {
            Some(px) if same(shown.tile(tx, ty), &px) => {}
            Some(px) if !same(was.tile(tx, ty), &px) => {
                shown.set_tile(tx, ty, Some(Arc::new(Tile { px: px.into(), version: next_version() })));
            }
            // (nothing of it here: what was there)
            _ => shown.set_tile(tx, ty, was.tile(tx, ty).cloned()),
        }
    }
}

/// Pixel `was` with a gradient's colour `p` laid on it by `mode`: `a` of it here, where the tool's whole
/// opacity is `opacity`.
#[inline]
fn laid(was: Px, p: Px, a: f32, opacity: f32, mode: BlendMode, keep_alpha: bool) -> [u8; 4] {
    let mut out = blend::lay(mode, was, blend::straight(p), a, p[3] * opacity, 0.0);
    if keep_alpha {
        let k = if out[3] > 0.0 { was[3] / out[3] } else { 0.0 };
        out = [out[0] * k, out[1] * k, out[2] * k, was[3]];
    }
    out.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// The angle (degrees) a drag from `a` to `b` snaps to with steps of `step`: `b` moved onto it.
pub fn snap_angle(a: (f32, f32), b: (f32, f32), step: f32) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx.hypot(dy);
    if !(step.is_finite() && step > 0.0) || len <= 0.0 {
        return b;
    }
    let angle = dy.atan2(dx).to_degrees();
    let snapped = ((angle / step).round() * step).to_radians();
    (a.0 + len * snapped.cos(), a.1 + len * snapped.sin())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A layer with a flat part, a clear one, soft paint and a hard-edged pattern.
    fn drawn(w: u32, h: u32) -> Raster {
        Raster::by_tile(w, h, |tx, ty| {
            if (tx + ty) % 4 == 3 {
                return None;
            }
            let mut px = vec![0u8; TILE_BYTES].into_boxed_slice();
            for (i, p) in (0..TILE * TILE).zip(px.as_chunks_mut::<4>().0) {
                let (x, y) = (tx * TILE + i % TILE, ty * TILE + i / TILE);
                if x < w && y < h {
                    *p = match (tx + ty) % 4 {
                        0 => [40, 90, 160, 255],
                        1 => {
                            let a = (x * 3 + y * 5) % 256;
                            [(a / 2) as u8, (a / 3) as u8, a as u8, a as u8]
                        }
                        _ if (x / 3 + y / 5) % 2 == 0 => [0, 0, 0, 255],
                        _ => [0; 4],
                    };
                }
            }
            Some(px)
        })
    }

    #[test]
    fn a_dragged_gradient_shows_at_the_screens_size_what_is_laid_in_the_end() {
        let was = drawn(500, 400);
        let whole = was.bounds();
        let half = Selection::ellipse(
            500,
            400,
            crate::geom::Vec2::new(60.0, 50.0),
            crate::geom::Vec2::new(430.0, 390.0),
            true,
        );
        let Some(OpSettings::Gradient(tool)) = Some(gradient(GradientColours::MainToSub)) else { return };
        let (red, blue) = (Rgba::new(0.9, 0.1, 0.1, 1.0), Rgba::new(0.1, 0.2, 0.9, 0.3));
        let line = |to: (f32, f32)| tool.gradient(red, blue, (100.0, 80.0), to);
        let round = tool.ellipse(red, blue, (250.0, 200.0), (180.0, 90.0), 0.4);
        for (k, g) in [line((400.0, 300.0)), line((130.0, 90.0)), round].into_iter().enumerate() {
            for (opacity, mode, keep_alpha, selection) in [
                (1.0, BlendMode::Normal, false, None),
                (0.7, BlendMode::Multiply, false, Some(&half)),
                (0.8, BlendMode::Normal, true, None),
                (1.0, BlendMode::Erase, false, Some(&half)),
            ] {
                let case = format!("{k} {mode:?} {keep_alpha}");
                let by = Laying { opacity, mode, keep_alpha, selection };
                let mut full = was.clone();
                paint_gradient(&mut full, &g, opacity, mode, keep_alpha, selection);
                // seen pixel for pixel, it is what is laid, whatever it showed before
                let mut shown = was.clone();
                draft_gradient(&mut shown, &was, &line((20.0, 390.0)), by, whole, 4, 1);
                draft_gradient(&mut shown, &was, &g, by, whole, 1, 1);
                assert!(shown == full, "{case}");
                // seen four times smaller: each four pixels across and down as near as their mean
                draft_gradient(&mut shown, &was, &g, by, whole, 5, 1);
                let mean = |r: &Raster, x: u32, y: u32| {
                    let mut sum = [0f32; 4];
                    for (dx, dy) in (0..16).map(|i| (i % 4, i / 4)) {
                        let p = r.pixel(x + dx, y + dy);
                        sum.iter_mut().zip(p).for_each(|(s, v)| *s += f32::from(v) / 16.0);
                    }
                    sum
                };
                let (mut worst, mut sum, mut n) = (0f32, 0f32, 0f32);
                for (x, y) in (0..100 * 124).map(|i| (i % 124 * 4, i / 124 * 4)) {
                    let off = mean(&shown, x, y)
                        .iter()
                        .zip(mean(&full, x, y))
                        .map(|(a, b)| (a - b).abs())
                        .fold(0.0, f32::max);
                    (worst, sum, n) = (worst.max(off), sum + off, n + 1.0);
                }
                // (a pixel keeping its opacity isn't a straight sum: a hard-edged pattern's mean is a little off)
                assert!(
                    sum / n < if keep_alpha { 5.0 } else { 1.5 },
                    "{case}: {} on the whole, {worst} at the most",
                    sum / n
                );
            }
        }
    }

    #[test]
    fn a_dragged_gradient_is_worked_out_only_where_it_is_seen_and_changed() {
        let was = drawn(640, 640);
        let Some(OpSettings::Gradient(tool)) = Some(gradient(GradientColours::MainToSub)) else { return };
        let g = tool.gradient(Rgba::BLACK, Rgba::WHITE, (0.0, 0.0), (0.0, 640.0));
        let by = Laying { opacity: 1.0, mode: BlendMode::Normal, keep_alpha: false, selection: None };
        let mut shown = was.clone();
        draft_gradient(&mut shown, &was, &g, by, IRect::new(100, 100, 200, 260), 2, 1);
        // (columns 1 to 3, rows 1 to 4)
        let changed: Vec<_> = shown.changed_since(was.stamp()).into_iter().flatten().collect();
        assert_eq!(changed.len(), 3 * 4, "{changed:?}");
        assert!(changed.iter().all(|(tx, ty)| (1..=3).contains(tx) && (1..=4).contains(ty)));
        // the same again: nobody has anything to look at
        let stamp = shown.stamp();
        draft_gradient(&mut shown, &was, &g, by, IRect::new(100, 100, 200, 260), 2, 1);
        assert_eq!(shown.stamp(), stamp);
        // nothing of it on the layer any more: its own tiles again
        let none = Laying { opacity: 0.0, ..by };
        draft_gradient(&mut shown, &was, &g, none, was.bounds(), 2, 1);
        assert!(shown == was);
        let same = |(tx, ty): (u32, u32)| shown.tile(tx, ty).map(Arc::as_ptr) == was.tile(tx, ty).map(Arc::as_ptr);
        assert!(was.tiles_in(was.bounds()).all(same));
    }

    #[test]
    fn a_gradient_tool_mixes_perceptually_and_turns_its_curves_with_a_flip() {
        let Some(OpSettings::Gradient(mut g)) = Some(gradient(GradientColours::MainToSub)) else { return };
        // as Edit gradient shows it at first (measured): Perceptual, High
        assert_eq!((g.mix, g.correction), (1, 3));
        let grad = g.gradient(Rgba::BLACK, Rgba::WHITE, (0.0, 0.0), (255.0, 0.0));
        assert_eq!((grad.mix, grad.correction), (1, 3));
        // black to white half way: the measured map's 57
        let mid = (grad.colour_at(128.0 / 255.0).r * 255.0).round();
        assert!((mid - 57.0).abs() <= 1.0, "{mid}");
        // a node's ticked curve goes with its stop
        let held = Curve::new(&[(0.0, 0.0), (1.0, 0.0)]);
        g.nodes[0].curve = Some(held.clone());
        assert_eq!(g.gradient(Rgba::BLACK, Rgba::WHITE, (0.0, 0.0), (1.0, 0.0)).stops[0].curve, Some(held));
        // flipped, the first stretch's curve starts what is now the second stretch, end for end
        let n = |at: f32| GradientNode::new(at, 1.0, NodeColour::Main);
        g.nodes = vec![n(0.0), n(0.5), n(1.0)];
        g.nodes[0].curve = Some(Curve::new(&[(0.0, 0.0), (0.2, 0.8), (1.0, 1.0)]));
        g.flip();
        assert!(g.nodes[0].curve.is_none() && g.nodes[2].curve.is_none());
        let pts = g.nodes[1].curve.as_ref().map(|c| c.points().to_vec()).unwrap_or_default();
        let want = [(0.0, 0.0), (0.8, 0.2), (1.0, 1.0)];
        assert!(
            pts.len() == 3 && pts.iter().zip(want).all(|(p, w)| (p.0 - w.0).abs() < 1e-5 && (p.1 - w.1).abs() < 1e-5)
        );
    }

    #[test]
    fn the_tools_hold_the_measured_sub_tools_and_defaults() {
        let t = tools();
        let names: Vec<&str> = t.iter().map(|t| t.name).collect();
        assert_eq!(names, ["Selection area", "Fill", "Gradient", "Text", "Auto select"]);
        // measured: auto select's three sub tools with the fill's settings and a selection mode
        let auto: Vec<&str> = t[4].sub_tools.iter().map(|s| s.name).collect();
        assert_eq!(auto, ["Refer to all layers", "Refer to editing layer only", "Selection for referred layers"]);
        assert!(matches!(&t[4].sub_tools[0].settings, OpSettings::Fill(f) if f.kind == FillKind::Select
            && f.refer_multiple && f.scaling_on && f.tolerance == 10.0 && f.close_gap_on));
        assert!(matches!(&t[4].sub_tools[2].settings, OpSettings::Fill(f) if f.refer == Refer::Reference
            && f.vector_path && !f.scaling_on));
        let subs: Vec<&str> = t[0].sub_tools.iter().map(|s| s.name).collect();
        assert_eq!(
            subs,
            [
                "Lasso",
                "Rectangle",
                "Ellipse",
                "Polyline",
                "Selection pen",
                "Erase selection",
                "Shrink selection",
                "Magnetic lasso"
            ]
        );
        // the rectangle hard-edged, the others smoothed (measured)
        let aa: Vec<AntiAliasing> = t[0]
            .sub_tools
            .iter()
            .filter_map(|s| match &s.settings {
                OpSettings::Select(s) => Some(s.anti_aliasing),
                _ => None,
            })
            .collect();
        assert_eq!(
            aa,
            [
                AntiAliasing::Middle,
                AntiAliasing::None,
                AntiAliasing::Middle,
                AntiAliasing::Middle,
                AntiAliasing::None,
                AntiAliasing::None,
                AntiAliasing::None,
                AntiAliasing::Middle
            ]
        );
        // the pens: adding and taking away, a 30 px brush steadied at 2 (measured)
        let modes: Vec<SelectMode> = t[0].sub_tools[4..6]
            .iter()
            .filter_map(|s| match &s.settings {
                OpSettings::Select(s) => Some(s.mode),
                _ => None,
            })
            .collect();
        assert_eq!(modes, [SelectMode::Add, SelectMode::Remove]);
        let pen = t[0].sub_tools[4].carrier.clone().unwrap();
        assert_eq!(
            (pen.size_px(), pen.correction.stabilization, pen.tip.hardness, pen.tip.flow),
            (30.0, 2, 100.0, 100.0)
        );
        // Enclose and fill after the two flood fills, then the lasso fill and the Leftover pen
        // (measured order and settings)
        let fills: Vec<&str> = t[1].sub_tools.iter().map(|s| s.name).collect();
        assert_eq!(
            fills,
            ["Refer other layers", "Refer only to editing layer", "Enclose and fill", "Lasso fill", "Leftover pen"]
        );
        assert!(matches!(t[1].sub_tools[3].settings, OpSettings::LassoFill(LassoFillTool { stabilization: 6, .. })));
        let OpSettings::Fill(enclose) = &t[1].sub_tools[2].settings else { panic!() };
        assert_eq!((enclose.kind, enclose.tolerance, enclose.scaling_on), (FillKind::Enclose, 30.0, true));
        let OpSettings::Fill(left) = &t[1].sub_tools[4].settings else { panic!() };
        assert_eq!((left.kind, left.tolerance, left.scaling_on, left.size), (FillKind::Leftover, 70.0, false, 50.0));
        // the fills: tolerance 10, gap 2 on, area scaling on only when referring to other layers
        for (s, multi) in t[1].sub_tools.iter().take(2).zip([true, false]) {
            let OpSettings::Fill(f) = &s.settings else { panic!() };
            assert_eq!(
                (f.tolerance, f.close_gap_on, f.close_gap, f.scaling_on, f.refer_multiple),
                (10.0, true, 2.0, multi, multi)
            );
            assert_eq!(f.scale_mode, ScaleMode::Darkest);
        }
        let OpSettings::Text(tx) = &t[3].sub_tools[0].settings else { panic!() };
        assert_eq!(tx.size, 30.0);
        // the shown rows, in the measured order
        assert_eq!(t[0].sub_tools[3].settings.shown(), [item::SELECT_MODE, crate::subtool::item::ANTI_ALIASING]);
        assert_eq!(t[1].sub_tools[1].settings.shown().len(), 7);
        assert_eq!(t[1].sub_tools[0].settings.shown().len(), 8);
        assert_eq!(t[2].sub_tools[0].settings.shown().len(), 7);
        assert_eq!(t[3].sub_tools[0].settings.shown().len(), 12);
    }

    #[test]
    fn a_gradient_runs_from_the_colour_to_clear_inside_the_selection() {
        let OpSettings::Gradient(g) = gradient(GradientColours::MainToClear) else { panic!() };
        let grad = g.gradient(Rgba::new(1.0, 0.0, 0.0, 1.0), Rgba::WHITE, (0.0, 0.0), (10.0, 0.0));
        let mut r = Raster::new(12, 2);
        let changed = paint_gradient(&mut r, &grad, 1.0, BlendMode::Normal, false, None);
        assert_eq!(changed, IRect::new(0, 0, 10, 2));
        let a: Vec<u8> = (0..12).map(|x| r.pixel(x, 0)[3]).collect();
        assert!(a.windows(2).take(9).all(|w| w[0] > w[1]), "{a:?}");
        assert_eq!((a[0] > 240, a[10], a[11]), (true, 0, 0));
        // inside a selection only
        let sel =
            Selection::rectangle(12, 2, crate::geom::Vec2::new(0.0, 1.0), crate::geom::Vec2::new(12.0, 2.0), false);
        let mut s = Raster::new(12, 2);
        paint_gradient(&mut s, &grad, 1.0, BlendMode::Normal, false, Some(&sel));
        assert_eq!((s.pixel(0, 0)[3], s.pixel(0, 1)[3] > 240), (0, true));
        // stripes repeat in bands
        let OpSettings::Gradient(st) = gradient(GradientColours::Stripe) else { panic!() };
        let bands = st.gradient(Rgba::BLACK, Rgba::WHITE, (0.0, 0.0), (4.0, 0.0));
        let mut b = Raster::new(8, 1);
        paint_gradient(&mut b, &bands, 1.0, BlendMode::Normal, false, None);
        let on: Vec<bool> = (0..8).map(|x| b.pixel(x, 0)[3] > 128).collect();
        assert_eq!(on, [true, true, false, false, true, true, false, false]);
    }

    #[test]
    fn a_gradient_replacing_the_opacity_leaves_paint_whole_at_a_soft_selections_edge() {
        let solid = |colour: [u8; 4]| {
            let mut r = Raster::new(64, 64);
            for px in r.tile_mut(0, 0).unwrap().px.as_chunks_mut::<4>().0 {
                *px = colour;
            }
            r
        };
        let grad = Gradient::new_layer(Rgba::BLACK, Rgba::BLACK, 64, 64);
        let sel =
            Selection::ellipse(64, 64, crate::geom::Vec2::new(10.0, 10.0), crate::geom::Vec2::new(50.0, 50.0), true)
                .blurred(6.0);
        let soft = (0..64).filter(|&x| (0.01..0.99).contains(&sel.amount(x, 30))).count();
        assert!(soft >= 4, "{soft}");
        // black over black at full opacity: nothing changes
        let mut r = solid([0, 0, 0, 255]);
        paint_gradient(&mut r, &grad, 1.0, BlendMode::ReplaceAlpha, false, Some(&sel));
        assert!(
            (0..64).all(|x| r.pixel(x, 30) == [0, 0, 0, 255]),
            "{:?}",
            (0..64).map(|x| r.pixel(x, 30)[3]).collect::<Vec<_>>()
        );
        // at 40 %: that inside, all of it outside, between the two on the edge
        paint_gradient(&mut r, &grad, 0.4, BlendMode::ReplaceAlpha, false, Some(&sel));
        assert_eq!((r.pixel(30, 30)[3], r.pixel(2, 30)[3]), (102, 255));
        assert!((0..64).all(|x| r.pixel(x, 30)[3] >= 102));
    }

    #[test]
    fn the_gradient_list_has_the_stock_presets_with_their_stored_nodes() {
        let all = tools();
        let tool = all.iter().find(|t| t.name == "Gradient").unwrap();
        let names: Vec<&str> = tool.sub_tools.iter().map(|s| s.name).collect();
        assert_eq!(
            names,
            [
                "Foreground to transparent",
                "Foreground to background",
                "Stripe",
                "Background color stripe",
                "Photosphere",
                "Blue sky",
                "Midday sky",
                "Sunset",
                "Night sky",
                "Rainbow",
                "Gradient erase",
                "Manga gradient"
            ]
        );
        let get = |name: &str| match &tool.sub_tools.iter().find(|s| s.name == name).unwrap().settings {
            OpSettings::Gradient(g) => g.clone(),
            _ => panic!("{name}"),
        };
        let (red, blue) = (Rgba::new(1.0, 0.0, 0.0, 1.0), Rgba::new(0.0, 0.0, 1.0, 1.0));
        // the rainbow: red, yellow at 5571 / 32768, cyan halfway, red again, repeating
        let rainbow = get("Rainbow").gradient(red, blue, (0.0, 0.0), (100.0, 0.0));
        assert_eq!((rainbow.edge, rainbow.stops.len()), (GradientEdge::Repeat, 7));
        assert_eq!(rainbow.colour_at(5571.0 / 32768.0).rgb_hex(), 0xFFFF00);
        assert_eq!((rainbow.colour_at(0.5).rgb_hex(), rainbow.colour_at(1.0).rgb_hex()), (0x00FFFF, 0xFF0000));
        // the skies: their own colours whatever the drawing colours, ends as stored
        let sky = get("Blue sky").gradient(red, blue, (0.0, 0.0), (1.0, 0.0));
        assert_eq!((sky.colour_at(0.0).rgb_hex(), sky.colour_at(1.0).rgb_hex()), (0x002073, 0xB8FFFB));
        let sunset = get("Sunset").gradient(red, blue, (0.0, 0.0), (1.0, 0.0));
        assert_eq!((sunset.stops.len(), sunset.colour_at(0.5).rgb_hex()), (6, 0xF73C1C));
        assert_eq!(get("Night sky").nodes.len(), 3);
        assert_eq!(get("Midday sky").gradient(red, blue, (0.0, 0.0), (1.0, 0.0)).colour_at(1.0).rgb_hex(), 0xDEFCFF);
        // photosphere: a circle, white to a tenth, the main colour at 70 %, the sub colour
        // clear at the end, nothing past it
        let sphere = get("Photosphere");
        assert_eq!((sphere.form, sphere.edge), (GradientForm::Circle, EdgeProcess::NotDraw));
        let glow = sphere.gradient(red, blue, (0.0, 0.0), (1.0, 0.0));
        assert_eq!(glow.colour_at(0.05).rgb_hex(), 0xFFFFFF);
        assert_eq!(glow.colour_at(22938.0 / 32768.0).rgb_hex(), 0xFF0000);
        assert!(glow.colour_at(1.0).a < 1e-4);
        // gradient erase: a full layer goes clear at the start and stays at the end
        let erase = get("Gradient erase");
        assert_eq!(erase.blend, BlendMode::Erase);
        let mut layer = Raster::new(12, 1);
        (0..12).for_each(|x| layer.set_pixel(x, 0, [0, 0, 255, 255]));
        let g = erase.gradient(red, blue, (0.0, 0.0), (10.0, 0.0));
        paint_gradient(&mut layer, &g, 1.0, erase.blend, false, None);
        let a: Vec<u8> = (0..12).map(|x| layer.pixel(x, 0)[3]).collect();
        assert!(a[0] < 30 && a[11] == 255 && a.windows(2).take(10).all(|w| w[0] <= w[1]), "{a:?}");
        // manga gradient: black to clear, as a gradient layer
        let manga = get("Manga gradient");
        let g = manga.gradient(red, blue, (0.0, 0.0), (1.0, 0.0));
        assert!(manga.new_layer);
        assert_eq!((g.colour_at(0.0).rgb_hex(), g.colour_at(0.0).a, g.colour_at(1.0).a), (0x000000, 1.0, 0.0));
    }

    #[test]
    fn gradient_nodes_are_added_moved_deleted_and_flipped_as_measured() {
        let OpSettings::Gradient(mut g) = gradient(GradientColours::MainToClear) else { panic!() };
        // the clear end is white at opacity 0, the first node the main colour
        assert_eq!(g.nodes[1], GradientNode::new(1.0, 0.0, NodeColour::Own(Rgba::WHITE)));
        assert_eq!((g.nodes[0].colour, g.node), (NodeColour::Main, 0));
        // a press at the middle adds a node of its own colour: black at opacity 50, chosen
        let i = g.grab_node(0.5, 0.02, Rgba::BLACK, Rgba::WHITE);
        assert_eq!((i, g.node, g.nodes.len()), (1, 1, 3));
        let NodeColour::Own(c) = g.nodes[1].colour else { panic!() };
        assert!(c.r < 0.01 && c.g < 0.01 && c.b < 0.01 && (g.nodes[1].opacity - 0.5).abs() < 1e-4, "{:?}", g.nodes[1]);
        // a press near a node picks it rather than adding one
        assert_eq!((g.grab_node(0.51, 0.02, Rgba::BLACK, Rgba::WHITE), g.nodes.len()), (1, 3));
        // dragged sideways: kept between its neighbours, its opacity kept
        g.move_node(1, 0.75);
        assert_eq!((g.nodes[1].at, g.nodes[1].opacity), (0.75, 0.5));
        g.move_node(1, 1.4);
        assert_eq!(g.nodes[1].at, 1.0);
        g.move_node(1, 0.75);
        // the drawn gradient has the node: black at half opacity three quarters along
        let mid = g.gradient(Rgba::BLACK, Rgba::WHITE, (0.0, 0.0), (1.0, 0.0)).colour_at(0.75);
        assert!((mid.a - 0.5).abs() < 1e-4 && mid.r < 0.01, "{mid:?}");
        // flipped end for end, the chosen node following
        g.flip();
        assert_eq!((g.nodes[0].opacity, g.nodes[1].at, g.nodes[2].colour, g.node), (0.0, 0.25, NodeColour::Main, 1));
        g.flip();
        // deleted: the one to its right chosen; two always stay
        assert!(g.delete_node(1));
        assert_eq!((g.nodes.len(), g.node), (2, 1));
        assert!(!g.delete_node(0));
        assert_eq!(g.nodes.len(), 2);
    }

    #[test]
    fn snapping_turns_the_drag_to_the_nearest_step() {
        let (x, y) = snap_angle((0.0, 0.0), (10.0, 1.0), 45.0);
        assert!((x - 10.05).abs() < 0.01 && y.abs() < 1e-4, "{x} {y}");
        let (x, y) = snap_angle((0.0, 0.0), (10.0, 9.0), 45.0);
        assert!((x - y).abs() < 1e-3);
        assert_eq!(snap_angle((0.0, 0.0), (3.0, 4.0), 0.0), (3.0, 4.0));
    }
}
