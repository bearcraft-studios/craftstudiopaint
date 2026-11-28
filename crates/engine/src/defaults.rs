//! Our default tools, tool groups and sub tools: their settings' numbers, with our own names and
//! our own tip pictures and papers.
//!
//! Generated (the generator lives outside the repository): edit by hand only the part above the
//! tools' table.

use crate::curve::Curve;
use crate::dynamics::Effector;
use crate::materials::{paper, tip};
use crate::subtool::{
    AntiAliasing, BlendMode, BrushSettings, ColourMixing, Correction, Direction, DualMode, Flip, Gap, JitterTarget,
    Length, Quality, Repeat, StabilizationMode, TextureMode, ToolKind,
};

/// A default sub tool: its name and its settings.
#[derive(Clone, Copy, Debug)]
pub struct SubToolDef {
    pub name: &'static str,
    pub settings: fn() -> BrushSettings,
}

/// A default tool group: its sub tools and the one first chosen.
#[derive(Clone, Copy, Debug)]
pub struct GroupDef {
    pub name: &'static str,
    pub selected: usize,
    pub sub_tools: &'static [SubToolDef],
}

/// A default tool: its key, its groups and the one first chosen.
#[derive(Clone, Copy, Debug)]
pub struct ToolDef {
    pub name: &'static str,
    pub key: char,
    pub selected: usize,
    pub groups: &'static [GroupDef],
}

/// The tool chosen when the app starts (the pencil).
pub const START_TOOL: usize = 1;

/// The settings every sub tool starts from before its own.
fn base(kind: ToolKind) -> BrushSettings {
    let mut s = BrushSettings::round(10.0);
    s.kind = kind;
    s.correction = Correction::default_pen();
    s
}

/// An effector from its stored numbers: the inputs it may use and those on (bits), the
/// minimums (percent: pressure, tilt, velocity, random) and tilt's maximum (percent).
fn eff(available: u32, on: u32, mins: [i32; 4], tilt_max: i32) -> Effector {
    let [p, t, v, r] = mins.map(|m| m as f32 / 100.0);
    Effector {
        available,
        on,
        pressure_min: p,
        tilt_min: t,
        velocity_min: v,
        random_min: r,
        tilt_max: tilt_max as f32 / 100.0,
        ..Effector::off()
    }
    .clamped()
}

/// The effector with its pressure, tilt and velocity curves (an empty list keeps the default).
fn curves(mut e: Effector, pressure: &[(f32, f32)], tilt: &[(f32, f32)], velocity: &[(f32, f32)]) -> Effector {
    if !pressure.is_empty() {
        e.pressure_curve = Curve::new(pressure);
    }
    if !tilt.is_empty() {
        e.tilt_curve = Curve::new(tilt);
    }
    if !velocity.is_empty() {
        e.velocity_curve = Curve::new(velocity);
    }
    e
}

/// The default tools in palette order.
pub const TOOLS: &[ToolDef] = &[
    ToolDef {
        name: "Pen",
        key: 'P',
        selected: 0,
        groups: &[GroupDef {
            name: "Pen",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "G-pen", settings: pen_g_pen },
                SubToolDef { name: "Grainy G-pen", settings: pen_grainy_g_pen },
                SubToolDef { name: "Mapping pen", settings: pen_mapping_pen },
                SubToolDef { name: "Kabura pen", settings: pen_kabura_pen },
                SubToolDef { name: "Rough-edged pen", settings: pen_rough_edged_pen },
                SubToolDef { name: "Scratchy pen", settings: pen_scratchy_pen },
                SubToolDef { name: "Calligraphy", settings: pen_calligraphy },
                SubToolDef { name: "Fineliner", settings: pen_fineliner },
                SubToolDef { name: "Felt pen", settings: pen_felt_pen },
                SubToolDef { name: "Chisel marker", settings: pen_chisel_marker },
            ],
        }],
    },
    ToolDef {
        name: "Pencil",
        key: 'P',
        selected: 0,
        groups: &[GroupDef {
            name: "Pencil",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "Pencil", settings: pencil_pencil },
                SubToolDef { name: "Mechanical pencil", settings: pencil_mechanical_pencil },
                SubToolDef { name: "Charcoal", settings: pencil_charcoal },
                SubToolDef { name: "Crayon", settings: pencil_crayon },
                SubToolDef { name: "Pastel", settings: pencil_pastel },
                SubToolDef { name: "Chalk", settings: pencil_chalk },
            ],
        }],
    },
    ToolDef {
        name: "Brush",
        key: 'B',
        selected: 0,
        groups: &[
            GroupDef {
                name: "Watercolour",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Round watercolour", settings: brush_round_watercolour },
                    SubToolDef { name: "Flat watercolour", settings: brush_flat_watercolour },
                    SubToolDef { name: "Soft bloom", settings: brush_soft_bloom },
                    SubToolDef { name: "Wet-in-wet", settings: brush_wet_in_wet },
                    SubToolDef { name: "Dry wash", settings: brush_dry_wash },
                    SubToolDef { name: "Splatter wash", settings: brush_splatter_wash },
                    SubToolDef { name: "Water brush", settings: brush_water_brush },
                    SubToolDef { name: "Brush pen", settings: brush_brush_pen },
                    SubToolDef { name: "Dry-brush ink", settings: brush_dry_brush_ink },
                    SubToolDef { name: "Wash ink", settings: brush_wash_ink },
                    SubToolDef { name: "Bleeding ink", settings: brush_bleeding_ink },
                ],
            },
            GroupDef {
                name: "Thick paint",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Round blending brush", settings: brush_round_blending_brush },
                    SubToolDef { name: "Gouache", settings: brush_gouache },
                    SubToolDef { name: "Dry gouache", settings: brush_dry_gouache },
                    SubToolDef { name: "Fine gouache brush", settings: brush_fine_gouache_brush },
                    SubToolDef { name: "Oil paint", settings: brush_oil_paint },
                    SubToolDef { name: "Impasto oil", settings: brush_impasto_oil },
                    SubToolDef { name: "Stipple", settings: brush_stipple },
                    SubToolDef { name: "Gouache mixer", settings: brush_gouache_mixer },
                    SubToolDef { name: "Load and spread", settings: brush_load_and_spread },
                ],
            },
        ],
    },
    ToolDef {
        name: "Eraser",
        key: 'E',
        selected: 0,
        groups: &[GroupDef {
            name: "Eraser",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "Hard", settings: eraser_hard },
                SubToolDef { name: "Soft", settings: eraser_soft },
                SubToolDef { name: "Kneaded", settings: eraser_kneaded },
                SubToolDef { name: "Coarse", settings: eraser_coarse },
                SubToolDef { name: "Two-tip eraser", settings: eraser_two_tip_eraser },
                SubToolDef { name: "Vector", settings: eraser_vector },
                SubToolDef { name: "All layers", settings: eraser_all_layers },
            ],
        }],
    },
    ToolDef {
        name: "Airbrush",
        key: 'B',
        selected: 0,
        groups: &[GroupDef {
            name: "Airbrush",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "Soft", settings: airbrush_soft },
                SubToolDef { name: "Spray", settings: airbrush_spray },
                SubToolDef { name: "Spatter", settings: airbrush_spatter },
                SubToolDef { name: "Grain spray", settings: airbrush_grain_spray },
                SubToolDef { name: "Bleed spray", settings: airbrush_bleed_spray },
            ],
        }],
    },
    ToolDef {
        name: "Decoration",
        key: 'B',
        selected: 0,
        groups: &[
            GroupDef {
                name: "Effect",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Sparkle", settings: decoration_sparkle },
                    SubToolDef { name: "Glitter", settings: decoration_glitter },
                    SubToolDef { name: "Soft glow", settings: decoration_soft_glow },
                    SubToolDef { name: "Feather", settings: decoration_feather },
                    SubToolDef { name: "Petals", settings: decoration_petals },
                    SubToolDef { name: "Light dapples", settings: decoration_light_dapples },
                ],
            },
            GroupDef {
                name: "Background",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Leaves", settings: decoration_leaves },
                    SubToolDef { name: "Grass", settings: decoration_grass },
                    SubToolDef { name: "Fallen leaves", settings: decoration_fallen_leaves },
                    SubToolDef { name: "Crack", settings: decoration_crack },
                    SubToolDef { name: "Clouds", settings: decoration_clouds },
                    SubToolDef { name: "Rubble", settings: decoration_rubble },
                ],
            },
            GroupDef {
                name: "Hatching",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Gauze", settings: decoration_gauze },
                    SubToolDef { name: "Hatching", settings: decoration_hatching },
                    SubToolDef { name: "Cross-hatching", settings: decoration_cross_hatching },
                    SubToolDef { name: "Soft cross-hatching", settings: decoration_soft_cross_hatching },
                    SubToolDef { name: "Soot", settings: decoration_soot },
                    SubToolDef { name: "Sand", settings: decoration_sand },
                ],
            },
            GroupDef {
                name: "Line patterns",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Wavy line", settings: decoration_wavy_line },
                    SubToolDef { name: "Zigzag line", settings: decoration_zigzag_line },
                    SubToolDef { name: "Dashed line", settings: decoration_dashed_line },
                    SubToolDef { name: "Dotted line", settings: decoration_dotted_line },
                    SubToolDef { name: "Stars", settings: decoration_stars },
                ],
            },
        ],
    },
    ToolDef {
        name: "Blend",
        key: 'J',
        selected: 0,
        groups: &[GroupDef {
            name: "Blend",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "Blend", settings: blend_blend },
                SubToolDef { name: "Blur", settings: blend_blur },
                SubToolDef { name: "Smudge", settings: blend_smudge },
                SubToolDef { name: "Bristle blender", settings: blend_bristle_blender },
                SubToolDef { name: "Wet blender", settings: blend_wet_blender },
                SubToolDef { name: "Grain blender", settings: blend_grain_blender },
            ],
        }],
    },
];

fn pen_g_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 150),
        &[],
        &[(0.0, 1.0), (0.2455, 0.9273), (0.3909, 0.4), (0.6545, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_grainy_g_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.start_end.start_length = Length { value: 2.0, tens: true };
    s.start_end.end_length = Length { value: 2.0, tens: true };
    s.tip.thickness = 85.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 150),
        &[(0.0, 0.0), (0.7455, 0.2545), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2182, 0.9455), (0.4818, 0.2), (0.8, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x10, [50, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3455, 0.0), (0.6636, 0.9545), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.start_end.set_target(1001, true, 80.0);
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_mapping_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.tip.vertical = false;
    s.correction.stabilization = 10;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 150),
        &[(0.0, 0.0), (0.5, 0.2455), (0.9273, 0.7091), (1.0, 1.0)],
        &[(0.0, 1.0), (0.3364, 1.0), (0.6, 0.0), (0.8, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_kabura_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 8.0, tens: false };
    s.tip.vertical = false;
    s.correction.stabilization = 2;
    s.correction.taper = 1.0;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 175),
        &[(0.0, 0.0), (0.1818, 0.4), (0.7, 0.9636), (1.0, 1.0)],
        &[(0.0, 1.0), (0.3273, 1.0), (0.4818, 0.0727), (0.7182, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_rough_edged_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 12.0, tens: false };
    s.ink.blend = BlendMode::from_code(31);
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 60.0;
    s.tip.thickness = 60.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_scratchy_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 1.2, tens: true };
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 150.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.stroke.ribbon = true;
    s.start_end.start = false;
    s.start_end.start_percent = 10.0;
    s.start_end.end = false;
    s.start_end.end_percent = 10.0;
    s.start_end.by_speed = false;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = curves(
        eff(0xF0, 0xF0, [0, 100, 50, 80], 200),
        &[],
        &[(0.0, 1.0), (0.2182, 0.9455), (0.5545, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.thickness_effector = eff(0xF0, 0xC0, [0, 100, 50, 85], 500);
    s.tip.pictures = vec![tip::ROUGH_LINE];
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_calligraphy() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 50.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 18.0;
    s.tip.vertical = false;
    s.tip.direction = Direction { angle: 60.0, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 1050, 1060, 40, 41, 42];
    s
}

fn pen_fineliner() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector =
        curves(eff(0x1F0, 0x50, [80, 0, 60, 0], 100), &[(0.0, 0.0), (0.7182, 0.3091), (1.0, 1.0)], &[], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 30, 20, 40, 41, 42];
    s
}

fn pen_felt_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 20.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 80.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.adjust_velocity = false;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0x1F0, 0xD0, [70, 0, 70, 90], 100);
    s.tip.flow_effector = eff(0x1F0, 0x40, [0, 100, 18, 0], 500);
    s.tip.direction = Direction { angle: 90.0, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 1020, 40, 41, 42];
    s
}

fn pen_chisel_marker() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 50.0, tens: false };
    s.ink.blur = Length { value: 200.0, tens: false };
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.hardness = 70.0;
    s.tip.thickness = 30.0;
    s.tip.vertical = false;
    s.stroke.interval = 0.1;
    s.texture.density = 44.0;
    s.texture.scale = 25.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [60, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.557, 0.0614), (0.9342, 0.6009), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [0, 0, 49, 0], 100),
        &[(0.0, 0.0), (0.5877, 0.0), (0.9211, 0.6754), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 90.0, sources: 0x23, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 30, 1030, 1050, 1060, 40, 41, 42];
    s
}

fn pencil_pencil() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.dual.size = Length { value: 60.0, tens: false };
    s.ink.opacity = 90.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.flow = 85.0;
    s.stroke.gap = Gap::from_code(1);
    s.texture.density = 80.0;
    s.texture.scale = 10.0;
    s.texture.contrast = 50.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 5;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.tip.flow = 90.0;
    s.dual.tip.thickness = 60.0;
    s.dual.tip.flip_horizontal = Flip::from_code(2);
    s.dual.stroke.gap = Gap::from_code(3);
    s.dual.texture.mode = TextureMode::from_code(2);
    s.dual.texture.scale = 30.0;
    s.dual.texture.per_dab = true;
    s.dual.texture.density = 20.0;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = curves(
        eff(0x1F0, 0x30, [10, 85, 0, 0], 400),
        &[],
        &[(0.0, 1.0), (0.1818, 1.0), (0.1909, 0.2273), (0.2455, 0.0), (0.3909, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = eff(0xF0, 0x10, [80, 100, 0, 0], 500);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [60, 80, 0, 0], 300),
        &[],
        &[(0.0, 1.0), (0.25, 1.0), (0.3509, 0.6667), (0.4909, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0xB0, [50, 0, 0, 60], 100),
        &[(0.0, 0.0), (0.5214, 0.0571), (0.7857, 0.4357), (0.8714, 0.7857), (1.0, 1.0)],
        &[
            (0.0, 0.0),
            (0.1727, 0.0),
            (0.2909, 0.0),
            (0.3364, 0.2455),
            (0.5286, 0.9357),
            (0.6357, 1.0),
            (0.7643, 1.0),
            (1.0, 1.0),
        ],
        &[],
    );
    s.texture.density_effector = curves(
        eff(0x1F0, 0x30, [30, 100, 0, 0], 300),
        &[(0.0, 0.0), (0.2909, 0.0), (0.5857, 0.05), (0.8545, 0.4636), (1.0, 0.2636)],
        &[(0.0, 0.7455), (0.3182, 0.6273), (0.4429, 0.0357), (0.7364, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x20, [0, 10, 0, 0], 400),
        &[],
        &[
            (0.0, 0.6545),
            (0.2, 0.6545),
            (0.2091, 0.6545),
            (0.2455, 0.4909),
            (0.3273, 0.1818),
            (0.5, 0.0),
            (0.5857, 0.0),
            (1.0, 0.0),
        ],
        &[],
    );
    s.dual.tip.flow_effector = curves(
        eff(0xF0, 0x30, [0, 0, 0, 0], 280),
        &[(0.0, 0.0), (0.5, 0.1), (0.9, 0.9909), (0.9091, 1.0), (1.0, 1.0)],
        &[(0.0, 0.7364), (0.2857, 1.0), (0.4571, 1.0), (0.5143, 0.7714), (0.5214, 0.0), (0.5286, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.texture.density_effector = curves(
        eff(0xF0, 0x30, [1, 0, 0, 0], 400),
        &[],
        &[(0.0, 0.3091), (0.2273, 0.3818), (0.4455, 0.3636), (0.7714, 0.2714), (1.0, 0.1643)],
        &[],
    );
    s.tip.direction = Direction { angle: 180.0, sources: 0x93, random: 30.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.tip.pictures = vec![tip::PENCIL_A, tip::PENCIL_B, tip::PENCIL_C];
    s.dual.tip.pictures = vec![tip::PENCIL_B];
    s.texture.paper = Some(paper::ROUGH);
    s.dual.texture.paper = Some(paper::ROUGH);
    s.shown = vec![1000, 10, 50100, 50110, 50120, 40];
    s
}

fn pencil_mechanical_pencil() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 5.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.tip.flow = 85.0;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.3;
    s.texture.density = 45.0;
    s.texture.scale = 20.0;
    s.texture.brightness = 50.0;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.correction.stabilization = 5;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 80, 0], 200),
        &[(0.0, 0.0), (0.2273, 0.0), (0.6818, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1818, 1.0), (0.2818, 1.0), (0.4455, 0.5727), (0.5636, 0.0455), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = eff(0x1F0, 0, [83, 100, 90, 0], 100);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [45, 100, 63, 0], 200),
        &[(0.0, 1.0), (0.2364, 0.8636), (0.6727, 0.0), (1.0, 0.0)],
        &[(0.0, 0.0), (0.3364, 0.0), (0.5455, 0.0636), (0.8273, 0.8273), (1.0, 1.0)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [60, 100, 70, 76], 300), &[(0.0, 0.0), (0.8455, 0.1182), (1.0, 1.0)], &[], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x70, [18, 60, 60, 100], 300),
        &[(0.0, 1.0), (0.1545, 0.9182), (0.4818, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.3545, 1.0), (0.5636, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x93, random: 10.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::PENCIL_B];
    s.texture.paper = Some(paper::FINE_GRAIN);
    s.shown = vec![1000, 1020, 100, 110, 120, 40];
    s
}

fn pencil_charcoal() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 20.0, tens: false };
    s.water_edge.width = Length { value: 0.25, tens: true };
    s.start_end.start_length = Length { value: 5.0, tens: false };
    s.start_end.end_length = Length { value: 6.0, tens: false };
    s.dual.size = Length { value: 40.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.luminosity = -5.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.flip_horizontal = Flip::from_code(2);
    s.stroke.gap = Gap::from_code(1);
    s.texture.density = 100.0;
    s.texture.scale = 30.0;
    s.texture.rotation = 90.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 3.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.density = 2.0;
    s.dual.spray.bias = 100.0;
    s.dual.texture.scale = 25.0;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [50, 100, 0, 0], 350),
        &[(0.0, 0.0), (0.2588, 0.0), (0.75, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2325, 0.864), (0.2895, 0.4561), (0.5175, 0.0833), (0.7632, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = eff(0xF0, 0x80, [0, 100, 0, -50], 500);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [90, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.2818, 0.9818), (0.4364, 0.7091), (0.4909, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [30, 0, 0, 0], 300),
        &[(0.0, 0.0), (0.6, 0.0), (0.693, 1.0), (0.8909, 1.0), (1.0, 1.0)],
        &[
            (0.0, 0.0),
            (0.2061, 0.1623),
            (0.6273, 0.5636),
            (0.7585, 0.7727),
            (0.7675, 0.9868),
            (0.7719, 1.0),
            (1.0, 1.0),
        ],
        &[],
    );
    s.texture.density_effector = curves(
        eff(0x1F0, 0xB0, [10, 100, 0, 70], 350),
        &[(0.0, 1.0), (0.1273, 0.6455), (0.973, 0.4909), (0.9821, 0.4727), (0.9912, 0.0), (1.0, 0.2)],
        &[(0.0, 1.0), (0.6727, 0.0), (0.7545, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x30, [0, 0, 0, 0], 250),
        &[(0.0, 0.0), (0.0091, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5, 1.0), (0.7727, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.flow_effector = eff(0x1F0, 0x10, [30, 0, 0, 0], 100);
    s.dual.spray.size_effector = eff(0x1F0, 0x80, [0, 0, 0, 0], 100);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[(0.0, 0.0), (0.9636, 0.0091), (1.0, 1.0)], &[], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::CHARCOAL_A, tip::CHARCOAL_B];
    s.texture.paper = Some(paper::DRAWING);
    s.shown = vec![1000, 10, 100, 110, 120, 1910];
    s
}

fn pencil_crayon() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.0, tens: false };
    s.ink.perceptual = true;
    s.ink.paint_amount = 80.0;
    s.ink.paint_density = 100.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 10.0;
    s.jitter.saturation = -10.0;
    s.jitter.luminosity = -3.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 3.0;
    s.jitter.stroke_saturation = 3.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 80.0;
    s.tip.flow = 80.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.0;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 90.0;
    s.texture.invert = true;
    s.texture.scale = 80.0;
    s.texture.rotation = 100.0;
    s.texture.contrast = 8.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector =
        curves(eff(0xF0, 0x30, [30, 100, 0, 0], 400), &[], &[(0.0, 1.0), (0.2545, 0.0273), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = eff(0xF0, 0x80, [0, 100, 0, -35], 500);
    s.jitter.saturation_effector = eff(0xF0, 0x80, [0, 100, 0, -20], 500);
    s.jitter.luminosity_effector = eff(0xF0, 0x0, [100, 100, 40, -100], 500);
    s.tip.thickness_effector = eff(0x1F0, 0, [0, 100, 0, 80], 100);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 0, 50, 13], 100),
        &[(0.0, 0.0), (0.2545, 0.0818), (0.5273, 0.5545), (0.9909, 0.7182), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0xC3, random: 80.0 };
    s.tip.pictures = vec![tip::GOUACHE];
    s.texture.paper = Some(paper::COARSE);
    s.shown = vec![1000, 1020, 100, 110, 120];
    s
}

fn pencil_pastel() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 40.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 70.0;
    s.ink.colour_stretch = 25.0;
    s.jitter.per_dab = true;
    s.jitter.saturation = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.hardness = 1.0;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.tip.flow = 50.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.darken_tips = true;
    s.texture.density = 60.0;
    s.texture.scale = 45.0;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = eff(0xF0, 0x30, [40, 100, 0, 0], 400);
    s.ink.paint_density_effector = eff(0x1F0, 0, [11, 100, 0, 0], 100);
    s.tip.thickness_effector = eff(0x1F0, 0, [0, 100, 0, 80], 100);
    s.tip.flow_effector = eff(0xF0, 0x10, [15, 0, 80, 90], 100);
    s.stroke.interval_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.texture.density_effector = eff(0x1F0, 0, [50, 100, 0, 0], 100);
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::COLOUR_PENCIL];
    s.texture.paper = Some(paper::COARSE);
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1020, 100, 110, 120];
    s
}

fn pencil_chalk() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.0, tens: false };
    s.start_end.start_length = Length { value: 5.0, tens: false };
    s.start_end.end_length = Length { value: 6.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 70.0;
    s.ink.paint_density = 100.0;
    s.jitter.per_dab = true;
    s.jitter.saturation = 5.0;
    s.jitter.luminosity = -10.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 81.0;
    s.tip.thickness = 50.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(1);
    s.texture.density = 80.0;
    s.texture.scale = 20.0;
    s.texture.rotation = 90.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(
        eff(0x1F0, 0x30, [50, 100, 69, 90], 350),
        &[(0.0, 0.0), (0.1364, 0.6909), (0.75, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2325, 0.864), (0.2895, 0.4561), (0.5175, 0.0833), (0.7632, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = eff(0x1F0, 0, [60, 100, 90, 46], 100);
    s.ink.paint_amount_effector = eff(0x1F0, 0, [44, 100, 0, 0], 100);
    s.jitter.saturation_effector = eff(0xF0, 0x80, [0, 100, 0, -50], 500);
    s.jitter.luminosity_effector = eff(0xF0, 0x80, [0, 100, 0, -50], 500);
    s.tip.thickness_effector = eff(0x1F0, 0x10, [70, 100, 0, 31], 561);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [50, 0, 80, 63], 300),
        &[(0.0, 0.0), (0.6, 0.0), (0.693, 1.0), (0.8772, 1.0), (1.0, 1.0)],
        &[
            (0.0, 0.0),
            (0.2061, 0.1623),
            (0.6273, 0.5636),
            (0.7585, 0.7727),
            (0.7675, 0.9868),
            (0.7719, 1.0),
            (1.0, 1.0),
        ],
        &[],
    );
    s.texture.density_effector =
        curves(eff(0x1F0, 0xB0, [30, 100, 70, 40], 350), &[(0.0, 1.0), (1.0, 0.0)], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 4.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::CHALK];
    s.texture.paper = Some(paper::DRAWING);
    s.shown = vec![1000, 10, 100, 110, 120];
    s
}

fn brush_round_watercolour() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.ink.blur = Length { value: 2.5, tens: false };
    s.spray.size = Length { value: 15.0, tens: false };
    s.water_edge.width = Length { value: 2.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.ink.fixed_blur = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.tip.flow = 60.0;
    s.spray.density = 1.0;
    s.stroke.gap = Gap::from_code(3);
    s.texture.density = 70.0;
    s.texture.scale = 28.0;
    s.texture.mode = TextureMode::from_code(1);
    s.water_edge.on = true;
    s.water_edge.opacity = 5.0;
    s.start_end.start = false;
    s.start_end.start_percent = 23.0;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0x30, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3182, 0.7455), (1.0, 1.0)],
        &[(0.0, 1.0), (0.0909, 0.5364), (0.3818, 0.0727), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = eff(0xF0, 0x50, [0, 100, 80, 0], 500);
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.start_end.set_target(1001, true, 0.0);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204];
    s
}

fn brush_flat_watercolour() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.water_edge.width = Length { value: 2.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 25.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 45.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.5;
    s.texture.density = 60.0;
    s.texture.scale = 28.0;
    s.texture.mode = TextureMode::from_code(1);
    s.water_edge.on = true;
    s.water_edge.vivid = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.strength = 40.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 10.0;
    s.size_effector =
        curves(eff(0xF0, 0x10, [60, 100, 0, 0], 500), &[(0.0, 0.0), (0.7273, 0.2727), (1.0, 1.0)], &[], &[]);
    s.ink.opacity_effector = eff(0xF0, 0x50, [30, 100, 70, 0], 500);
    s.tip.direction = Direction { angle: 180.0, sources: 0x23, random: 100.0 };
    s.tip.pictures = vec![tip::FLAT_BRISTLE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 30, 1060, 100, 110, 120, 1201, 1207, 1208, 1204];
    s
}

fn brush_soft_bloom() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 120.0, tens: false };
    s.spray.size = Length { value: 30.0, tens: false };
    s.water_edge.width = Length { value: 2.0, tens: false };
    s.water_edge.blur = Length { value: 4.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.flow = 50.0;
    s.spray.density = 1.0;
    s.spray.bias = -100.0;
    s.stroke.interval = 15.0;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 80.0;
    s.texture.scale = 28.0;
    s.water_edge.on = true;
    s.water_edge.opacity = 25.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0x30, [70, 100, 0, 0], 300),
        &[(0.0, 0.0), (0.2455, 0.7455), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1273, 1.0), (0.2273, 0.7182), (0.3545, 0.2727), (0.6273, 0.0909), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1636, 0.4909), (0.8636, 0.5091), (1.0, 1.0)],
        &[],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0xF0, 0x20, [50, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.3273, 1.0), (0.8, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector = eff(0xF0, 0x10, [0, 100, 0, 0], 500);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 50.0 };
    s.tip.pictures = vec![tip::SOFT_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204, 1205];
    s
}

fn brush_wet_in_wet() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.0, tens: false };
    s.spray.size = Length { value: 120.0, tens: false };
    s.dual.size = Length { value: 125.0, tens: false };
    s.dual.spray.size = Length { value: 75.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 70.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.spray.bias = -50.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.97;
    s.stroke.continuous = true;
    s.texture.density = 54.0;
    s.texture.invert = true;
    s.texture.scale = 15.0;
    s.texture.rotation = 50.0;
    s.texture.brightness = 75.0;
    s.texture.contrast = -70.0;
    s.texture.mode = TextureMode::from_code(1);
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(12);
    s.dual.size_linked = true;
    s.dual.tip.flow = 30.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 5.0;
    s.dual.stroke.continuous = true;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.density = 4.0;
    s.dual.spray.bias = -15.0;
    s.dual.texture.mode = TextureMode::from_code(1);
    s.dual.texture.invert = true;
    s.dual.texture.scale = 25.0;
    s.dual.texture.brightness = -100.0;
    s.dual.texture.per_dab = true;
    s.dual.texture.density = 80.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.opacity_effector = eff(0xF0, 0x10, [10, 100, 0, 0], 500);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 1.0), (0.0727, 0.5909), (1.0, 0.4364)], &[], &[]);
    s.spray.size_effector = eff(0xF0, 0x10, [0, 100, 0, 0], 500);
    s.texture.density_effector = eff(0x1F0, 0, [35, 100, 0, 0], 100);
    s.dual.size_effector = curves(
        eff(0xF0, 0x10, [80, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.4545, 0.8818), (0.4636, 0.4909), (0.6, 0.0636), (1.0, 0.0)],
        &[],
        &[],
    );
    s.dual.tip.flow_effector = eff(0x1F0, 0, [0, 100, 0, 70], 100);
    s.dual.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 80], 500);
    s.dual.texture.density_effector = eff(0xF0, 0x10, [80, 100, 0, 0], 500);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 0.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x1, random: 0.0 };
    s.tip.pictures = vec![tip::SOFT_BLOT_B];
    s.dual.tip.pictures = vec![tip::NOISE];
    s.texture.paper = Some(paper::CLOUD_A);
    s.dual.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 30, 1080, 1081, 1085, 51133, 51135, 50100];
    s
}

fn brush_dry_wash() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.spray.size = Length { value: 20.0, tens: false };
    s.water_edge.width = Length { value: 1.0, tens: false };
    s.start_end.start_length = Length { value: 1.0, tens: false };
    s.start_end.end_length = Length { value: 1.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.flow = 60.0;
    s.spray.density = 8.0;
    s.stroke.interval = 15.0;
    s.stroke.darken_tips = true;
    s.texture.scale = 40.0;
    s.texture.rotation = 100.0;
    s.texture.per_dab = true;
    s.water_edge.on = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.size_effector =
        curves(eff(0xF0, 0x90, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.5219, 0.4737), (1.0, 1.0)], &[], &[]);
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3273, 0.0), (0.7636, 0.2545), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x90, [70, 100, 0, 50], 500), &[(0.0, 0.0), (0.1455, 0.8364), (1.0, 1.0)], &[], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x90, [80, 100, 0, 90], 500), &[(0.0, 0.0), (0.8114, 0.1316), (1.0, 1.0)], &[], &[]);
    s.spray.size_effector = eff(0xF0, 0x10, [50, 100, 0, 0], 500);
    s.spray.density_effector = eff(0xF0, 0x10, [40, 100, 0, 0], 500);
    s.tip.direction = Direction { angle: 0.0, sources: 0x93, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x201, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204];
    s
}

fn brush_splatter_wash() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 300.0, tens: false };
    s.spray.size = Length { value: 325.0, tens: false };
    s.dual.size = Length { value: 200.0, tens: false };
    s.dual.spray.size = Length { value: 200.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 1.0;
    s.stroke.gap = Gap::from_code(1);
    s.stroke.interval = 9.487633;
    s.stroke.continuous = true;
    s.texture.density = 15.0;
    s.texture.invert = true;
    s.texture.emphasize = true;
    s.texture.contrast = -70.0;
    s.texture.mode = TextureMode::from_code(9);
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(4);
    s.dual.size_linked = true;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.tip.flip_horizontal = Flip::from_code(2);
    s.dual.tip.flip_vertical = Flip::from_code(2);
    s.dual.stroke.gap = Gap::from_code(1);
    s.dual.stroke.interval = 35.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = -100.0;
    s.stroke.repeat = Repeat::from_code(1);
    s.size_effector = eff(0xF0, 0x10, [0, 100, 0, 0], 500);
    s.ink.opacity_effector = eff(0xF0, 0x90, [40, 100, 0, 50], 500);
    s.tip.thickness_effector = eff(0xF0, 0x10, [60, 100, 0, 0], 500);
    s.tip.flow_effector = eff(0x1F0, 0, [30, 100, 0, 0], 100);
    s.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.spray.density_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.dual.size_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.dual.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::SPLASH_A, tip::SPLASH_B, tip::SPLASH_C, tip::SPLASH_D];
    s.dual.tip.pictures = vec![tip::SPLASH_A];
    s.texture.paper = Some(paper::SAND);
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1130, 1131, 1136, 1133, 1135, 1042, 1043];
    s
}

fn brush_water_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 120.0, tens: false };
    s.spray.size = Length { value: 20.0, tens: false };
    s.water_edge.width = Length { value: 2.0, tens: false };
    s.ink.opacity = 75.0;
    s.ink.blend = BlendMode::from_code(27);
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.flow = 70.0;
    s.spray.density = 1.0;
    s.stroke.interval = 15.0;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 70.0;
    s.texture.invert = true;
    s.texture.scale = 28.0;
    s.water_edge.opacity = 5.0;
    s.water_edge.darkness = 70.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0xB0, [70, 100, 0, 70], 300),
        &[(0.0, 0.0), (0.2455, 0.7455), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2273, 1.0), (0.3727, 0.7909), (0.4182, 0.5182), (0.5273, 0.1091), (0.8, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1818, 0.4909), (0.8182, 0.5182), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0xF0, 0x10, [100, 100, 0, 0], 500), &[(0.0, 0.0), (0.1447, 0.9518), (1.0, 1.0)], &[], &[]);
    s.spray.size_effector = eff(0xF0, 0x10, [50, 100, 0, 0], 500);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 50.0 };
    s.tip.pictures = vec![tip::SOFT_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 1043, 100, 110, 120];
    s
}

fn brush_brush_pen() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 70.0, tens: false };
    s.dual.size = Length { value: 70.0, tens: false };
    s.ink.paint_amount = 30.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 2.0;
    s.stroke.continuous = true;
    s.stroke.adjust_velocity = false;
    s.texture.density = 100.0;
    s.texture.invert = true;
    s.texture.scale = 25.0;
    s.texture.rotation = 100.0;
    s.texture.brightness = 50.0;
    s.texture.contrast = -50.0;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.start = false;
    s.start_end.start_percent = 1.8;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 15;
    s.correction.mode = StabilizationMode::from_code(0);
    s.correction.taper = 10.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(11);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.ribbon = true;
    s.dual.stroke.repeat = Repeat::from_code(3);
    s.dual.texture.mode = TextureMode::from_code(6);
    s.dual.texture.invert = true;
    s.dual.texture.scale = 25.0;
    s.dual.texture.brightness = 50.0;
    s.dual.texture.contrast = -50.0;
    s.dual.texture.per_dab = true;
    s.dual.texture.density = 39.0;
    s.size_effector = curves(
        eff(0x1F0, 0x50, [0, 0, 60, 90], 100),
        &[(0.0, 0.0), (0.1455, 0.0), (0.3, 0.0727), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x50, [50, 0, 75, 0], 100),
        &[(0.0, 0.0), (0.1636, 0.0), (0.3364, 0.0), (0.4727, 0.3182), (0.7273, 0.8091), (1.0, 1.0)],
        &[],
        &[],
    );
    s.texture.density_effector = curves(
        eff(0x1F0, 0x50, [52, 0, 47, 0], 100),
        &[(0.0, 1.0), (0.2364, 1.0), (0.6, 0.1091), (0.6091, 0.0), (1.0, 0.0)],
        &[],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x10, [0, 100, 35, 0], 500), &[(0.0, 0.0), (0.5091, 0.0), (1.0, 1.0)], &[], &[]);
    s.dual.tip.flow_effector = curves(
        eff(0xF0, 0x50, [0, 100, 33, 0], 500),
        &[
            (0.0, 0.6091),
            (0.2182, 0.5273),
            (0.4182, 0.3727),
            (0.5364, 0.2727),
            (0.6727, 0.0455),
            (0.7818, 0.0),
            (1.0, 0.0),
        ],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x23, random: 0.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 100.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::BRUSH_PEN_A, tip::BRUSH_PEN_B];
    s.dual.tip.pictures = vec![tip::BRUSH_PEN_B];
    s.texture.paper = Some(paper::CLOUD_A);
    s.dual.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 1020, 40, 50];
    s
}

fn brush_dry_brush_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 60.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(3);
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.97;
    s.stroke.continuous = true;
    s.texture.invert = true;
    s.texture.scale = 112.0;
    s.texture.rotation = 60.0;
    s.texture.contrast = 30.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 5.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.stroke.interval = 1.0;
    s.size_effector =
        curves(eff(0xF0, 0xD0, [5, 100, 40, 90], 500), &[(0.0, 0.0), (0.7364, 0.2455), (1.0, 1.0)], &[], &[]);
    s.ink.opacity_effector = eff(0x1F0, 0, [0, 100, 80, 0], 100);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x50, [0, 100, 70, 0], 500),
        &[(0.0, 0.0), (0.2364, 0.7636), (0.5091, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.texture.density_effector = curves(
        eff(0xF0, 0x50, [35, 100, 90, 0], 500),
        &[(0.0, 1.0), (0.1818, 0.2364), (0.5273, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.spray.direction = Direction { angle: 0.0, sources: 0x1, random: 0.0 };
    s.tip.pictures = vec![tip::DRY_STREAK];
    s.texture.paper = Some(paper::CLOUD_B);
    s.shown = vec![1000, 10, 30, 1020];
    s
}

fn brush_wash_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(3);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.97;
    s.stroke.continuous = true;
    s.texture.density = 65.0;
    s.texture.invert = true;
    s.texture.scale = 25.0;
    s.texture.rotation = 100.0;
    s.texture.brightness = 50.0;
    s.texture.contrast = -50.0;
    s.texture.mode = TextureMode::from_code(7);
    s.water_edge.opacity = 5.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.size_effector =
        curves(eff(0xF0, 0xD0, [5, 100, 90, 60], 500), &[(0.0, 0.0), (0.2273, 0.0), (1.0, 1.0)], &[], &[]);
    s.ink.opacity_effector = curves(
        eff(0xF0, 0xD0, [10, 100, 80, 80], 500),
        &[(0.0, 0.0), (0.1091, 0.2), (0.8818, 0.2545), (1.0, 1.0)],
        &[],
        &[],
    );
    s.spray.direction = Direction { angle: 0.0, sources: 0x1, random: 0.0 };
    s.tip.pictures = vec![tip::INK_SHADE];
    s.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 30, 1020];
    s
}

fn brush_bleeding_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.0, tens: false };
    s.spray.size = Length { value: 115.0, tens: false };
    s.start_end.end_length = Length { value: 19.0, tens: false };
    s.dual.size = Length { value: 80.0, tens: false };
    s.dual.spray.size = Length { value: 45.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 8.0;
    s.spray.bias = -50.0;
    s.stroke.interval = 0.97;
    s.stroke.continuous = true;
    s.texture.density = 70.0;
    s.texture.invert = true;
    s.texture.scale = 25.0;
    s.texture.rotation = 100.0;
    s.texture.brightness = 70.0;
    s.texture.contrast = -70.0;
    s.texture.mode = TextureMode::from_code(1);
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.end_percent = 0.1;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(12);
    s.dual.size_linked = true;
    s.dual.tip.flow = 20.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.tip.thickness = 200.0;
    s.dual.stroke.gap = Gap::from_code(3);
    s.dual.stroke.interval = 1.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = 50.0;
    s.size_effector = curves(
        eff(0xF0, 0x50, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0818, 0.0), (0.2545, 1.0), (0.5182, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.opacity_effector = curves(eff(0xF0, 0x10, [10, 100, 0, 0], 500), &[(0.0, 0.2273), (1.0, 1.0)], &[], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.2364, 0.0), (1.0, 1.0)], &[], &[]);
    s.dual.spray.size_effector = eff(0xF0, 0x10, [50, 100, 0, 0], 500);
    s.spray.direction = Direction { angle: 0.0, sources: 0x41, random: 0.0 };
    s.tip.pictures = vec![tip::INK_BLOT];
    s.dual.tip.pictures = vec![tip::SOFT_BLOT];
    s.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 30, 51133, 51135];
    s
}

fn brush_round_blending_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 50.0, tens: false };
    s.water_edge.width = Length { value: 6.4, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 80.0;
    s.ink.colour_stretch = 100.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.continuous = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = eff(0x1F0, 0x10, [20, 100, 0, 0], 500);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.5182, 1.0), (1.0, 1.0)], &[], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x10, [90, 100, 0, 0], 500), &[(0.0, 0.0), (0.5273, 1.0), (1.0, 1.0)], &[], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.6364, 0.0091), (1.0, 1.0)], &[], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 1081, 1083, 1085, 1030, 1020, 40];
    s
}

fn brush_gouache() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.ink.blur = Length { value: 0.3, tens: true };
    s.water_edge.width = Length { value: 0.2, tens: true };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 80.0;
    s.ink.paint_density = 60.0;
    s.ink.colour_stretch = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.tip.flow = 75.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 3.0;
    s.texture.density = 100.0;
    s.texture.scale = 28.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.water_edge.opacity = 14.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3091, 0.2091), (0.5789, 0.8158), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x10, [10, 100, 0, 0], 500), &[(0.0, 0.0), (0.8772, 0.114), (1.0, 1.0)], &[], &[]);
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.4386, 0.1623), (0.5263, 0.8246), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [20, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1811, 0.3621), (0.8818, 0.6455), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 45.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::GOUACHE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1081, 1083, 1085, 100, 110, 120];
    s
}

fn brush_dry_gouache() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.ink.blur = Length { value: 0.3, tens: true };
    s.spray.size = Length { value: 10.0, tens: false };
    s.water_edge.width = Length { value: 0.2, tens: true };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 90.0;
    s.ink.paint_density = 80.0;
    s.ink.colour_stretch = 0.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.tip.flow = 50.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 5.0;
    s.texture.density = 100.0;
    s.texture.scale = 28.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.water_edge.opacity = 14.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(
        eff(0x1F0, 0x10, [30, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.4035, 0.1447), (0.5789, 0.8158), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x10, [10, 100, 0, 0], 500), &[(0.0, 0.0), (0.9868, 0.0), (1.0, 1.0)], &[], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x10, [50, 100, 0, 0], 500), &[(0.0, 0.0), (0.9956, 0.0), (1.0, 1.0)], &[], &[]);
    s.tip.thickness_effector = eff(0x1F0, 0x80, [0, 100, 0, 20], 500);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.2544, 0.7675), (1.0, 1.0)], &[], &[]);
    s.spray.size_effector = eff(0x1F0, 0, [0, 100, 0, 80], 100);
    s.tip.direction = Direction { angle: 45.0, sources: 0x93, random: 100.0 };
    s.spray.direction = Direction { angle: 45.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 1081, 1083, 1085, 100, 110, 120];
    s
}

fn brush_fine_gouache_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 20.0, tens: false };
    s.spray.size = Length { value: 5.0, tens: false };
    s.water_edge.width = Length { value: 1.0, tens: false };
    s.start_end.end_length = Length { value: 7.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 100.0;
    s.ink.paint_density = 55.0;
    s.ink.colour_stretch = 70.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 1.0;
    s.texture.density = 85.0;
    s.texture.scale = 25.0;
    s.texture.mode = TextureMode::from_code(3);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = eff(0x1F0, 0x10, [10, 100, 0, 0], 500);
    s.ink.opacity_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0091, 0.7545), (0.9909, 0.5), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0091, 0.0), (0.0182, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.blur_effector = eff(0x1F0, 0x10, [0, 100, 0, 0], 500);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.0091, 1.0), (1.0, 1.0)], &[], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 30, 0], 500), &[(0.0, 1.0), (0.9909, 1.0), (1.0, 0.0)], &[], &[]);
    s.tip.direction = Direction { angle: 63.0, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::FINE_BRISTLE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1081, 1083, 1085, 100, 110, 120, 40, 41];
    s
}

fn brush_oil_paint() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.spray.size = Length { value: 5.0, tens: false };
    s.water_edge.width = Length { value: 1.0, tens: false };
    s.start_end.end_length = Length { value: 7.0, tens: false };
    s.ink.perceptual = true;
    s.ink.paint_amount = 61.0;
    s.ink.paint_density = 81.0;
    s.ink.colour_stretch = 87.0;
    s.jitter.hue = 3.0;
    s.jitter.saturation = 50.0;
    s.jitter.luminosity = 16.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 4.0;
    s.jitter.stroke_saturation = 1.0;
    s.jitter.stroke_luminosity = 1.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(3);
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 1.0;
    s.texture.density = 12.0;
    s.texture.emphasize = true;
    s.texture.scale = 25.0;
    s.texture.contrast = -16.0;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector =
        curves(eff(0x1F0, 0x10, [10, 100, 0, 0], 500), &[(0.0, 0.0), (0.0071, 0.4), (1.0, 1.0)], &[], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0071, 0.8714), (0.9929, 0.5929), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0091, 0.0), (0.0182, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x50, [10, 100, 59, 0], 500),
        &[(0.0, 0.0), (0.0214, 0.4071), (0.7857, 0.5429), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.0091, 1.0), (1.0, 1.0)], &[], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x10, [15, 100, 12, 0], 500), &[(0.0, 1.0), (0.6357, 1.0), (1.0, 0.0)], &[], &[]);
    s.tip.direction = Direction { angle: 114.9, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::OIL_A];
    s.texture.paper = Some(paper::CANVAS);
    s.shown = vec![1000, 10, 1081, 1083, 1085, 1270, 100, 110, 120];
    s
}

fn brush_impasto_oil() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 60.0, tens: false };
    s.spray.size = Length { value: 5.0, tens: false };
    s.dual.size = Length { value: 58.0, tens: false };
    s.dual.spray.size = Length { value: 5.0, tens: false };
    s.ink.perceptual = true;
    s.ink.paint_amount = 85.0;
    s.ink.colour_stretch = 60.0;
    s.jitter.per_dab = true;
    s.jitter.luminosity = -3.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 3.0;
    s.jitter.stroke_saturation = 1.0;
    s.jitter.target = JitterTarget::from_code(0);
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 60.0;
    s.tip.flow = 85.0;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 2.0;
    s.stroke.continuous = true;
    s.texture.scale = 25.0;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(7);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.apply_rgb = true;
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.flow = 80.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.tip.thickness = 60.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 3.0;
    s.dual.spray.density = 8.0;
    s.dual.texture.mode = TextureMode::from_code(1);
    s.dual.texture.emphasize = true;
    s.dual.texture.scale = 25.0;
    s.dual.texture.brightness = 35.0;
    s.dual.texture.contrast = -30.0;
    s.dual.texture.per_dab = true;
    s.dual.texture.density = 35.0;
    s.ink.mixing = ColourMixing::from_codes(1, 2);
    s.size_effector = curves(eff(0x1F0, 0x30, [30, 100, 0, 0], 150), &[], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.2182, 0.0), (0.7182, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_density_effector = eff(0x1F0, 0, [29, 100, 0, 0], 100);
    s.jitter.hue_effector = eff(0xF0, 0x0, [0, 100, 0, -100], 500);
    s.jitter.saturation_effector = eff(0xF0, 0x0, [0, 100, 0, -100], 500);
    s.jitter.luminosity_effector = eff(0xF0, 0x0, [0, 100, 0, -100], 500);
    s.tip.thickness_effector = curves(eff(0x1F0, 0x50, [50, 100, 50, 0], 500), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [15, 100, 0, 0], 500), &[(0.0, 0.0), (0.2455, 0.0), (1.0, 1.0)], &[], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 1.0), (0.7636, 0.5727), (1.0, 0.0)], &[], &[]);
    s.dual.size_effector = curves(eff(0xF0, 0x30, [30, 100, 0, 0], 150), &[], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [20, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.4091, 0.0), (0.5, 0.6091), (1.0, 1.0)],
        &[],
        &[],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x50, [50, 100, 50, 0], 500), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x10, [40, 100, 0, 0], 500), &[(0.0, 1.0), (0.0091, 0.0), (1.0, 0.0)], &[], &[]);
    s.tip.direction = Direction { angle: 70.0, sources: 0x23, random: 3.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 160.0, sources: 0xA3, random: 5.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::OIL_B];
    s.dual.tip.pictures = vec![tip::OIL_A, tip::OIL_A];
    s.texture.paper = Some(paper::CANVAS);
    s.dual.texture.paper = Some(paper::CANVAS);
    s.shown = vec![1000, 1080, 1081, 1085, 1270, 51020, 50100, 50110, 50120];
    s
}

fn brush_stipple() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.spray.size = Length { value: 30.0, tens: false };
    s.water_edge.width = Length { value: 1.0, tens: false };
    s.water_edge.blur = Length { value: 4.0, tens: false };
    s.ink.perceptual = true;
    s.ink.colour_stretch = 15.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 30.0;
    s.jitter.saturation = 20.0;
    s.jitter.luminosity = 10.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 30.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = -100.0;
    s.stroke.gap = Gap::from_code(1);
    s.water_edge.opacity = 15.0;
    s.water_edge.darkness = 20.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.post_strength = 6.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(eff(0xF0, 0x90, [10, 100, 0, 0], 500), &[(0.0, 0.0), (0.0044, 1.0), (1.0, 1.0)], &[], &[]);
    s.jitter.hue_effector = eff(0xF0, 0x90, [0, 100, 0, -100], 500);
    s.jitter.saturation_effector = eff(0xF0, 0x90, [0, 100, 0, -100], 500);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 70], 200),
        &[],
        &[(0.0, 1.0), (0.3727, 1.0), (0.7636, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = eff(0xF0, 0x10, [50, 100, 0, 0], 500);
    s.spray.size_effector = eff(0xF0, 0x10, [50, 100, 0, 0], 500);
    s.tip.direction = Direction { angle: 45.0, sources: 0x83, random: 25.0 };
    s.spray.direction = Direction { angle: 90.0, sources: 0x41, random: 100.0 };
    s.tip.pictures = vec![tip::STIPPLE];
    s.shown = vec![1000, 1081, 1083, 1085, 1102, 1103, 1105, 1107, 1050, 1131, 1136, 1133];
    s
}

fn brush_gouache_mixer() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.spray.size = Length { value: 15.0, tens: false };
    s.water_edge.width = Length { value: 2.0, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.perceptual = true;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 20.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.tip.flow = 50.0;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.interval = 20.0;
    s.texture.density = 20.0;
    s.texture.invert = true;
    s.texture.emphasize = true;
    s.texture.scale = 28.0;
    s.water_edge.opacity = 25.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = eff(0x1F0, 0, [50, 100, 0, 0], 100);
    s.ink.paint_amount_effector = eff(0x1F0, 0, [100, 100, 0, 0], 100);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[(0.0, 0.0), (0.9956, 0.0), (1.0, 1.0)], &[], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 50.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::BLENDER_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1085, 100, 110, 120];
    s
}

fn brush_load_and_spread() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 40.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 80.0;
    s.ink.paint_density = 100.0;
    s.ink.colour_stretch = 50.0;
    s.tip.hardness = 40.0;
    s.tip.vertical = false;
    s.tip.flow = 80.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.size_effector = curves(
        eff(0x1F0, 0x20, [0, 100, 0, 0], 300),
        &[],
        &[(0.0, 1.0), (0.3364, 1.0), (0.6636, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3636, 0.0), (0.5727, 0.0), (0.6727, 0.7273), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3455, 0.0), (0.4909, 0.0091), (0.7, 0.7364), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.flow_effector = eff(0x1F0, 0x10, [40, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1081, 1083, 1085, 1091, 1092, 1030, 1020];
    s
}

fn eraser_hard() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 30.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.tip.vertical = false;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.size_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 20, 1030, 1020, 1210, 40];
    s
}

fn eraser_soft() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 50.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.tip.flow_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 1030, 1020, 1210, 40];
    s
}

fn eraser_kneaded() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 50.0, tens: false };
    s.ink.blur = Length { value: 10.0, tens: true };
    s.spray.size = Length { value: 10.0, tens: false };
    s.water_edge.width = Length { value: 1.0, tens: false };
    s.water_edge.blur = Length { value: 4.0, tens: false };
    s.ink.opacity = 90.0;
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 0.0;
    s.ink.fixed_blur = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.flow = 75.0;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(3);
    s.texture.density = 80.0;
    s.texture.invert = true;
    s.texture.scale = 75.0;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0x30, [0, 100, 0, 0], 300),
        &[(0.0, 0.0), (0.4868, 0.8202), (0.8455, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1909, 1.0), (0.3636, 0.5182), (0.5351, 0.2149), (0.7818, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x30, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3636, 0.0545), (0.7455, 0.3091), (1.0, 1.0)],
        &[(0.0, 0.0), (0.3545, 0.0636), (0.5545, 0.2636), (0.8182, 0.8727), (1.0, 1.0)],
        &[],
    );
    s.ink.blur_effector = eff(0xF0, 0x10, [0, 100, 0, 0], 500);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0x30, [0, 0, 37, 44], 150),
        &[],
        &[(0.0, 1.0), (0.3364, 1.0), (0.8909, 0.7364), (1.0, 0.2636)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3364, 0.2273), (0.8545, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0xC3, random: 15.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 20, 100, 110, 120, 1220, 40];
    s
}

fn eraser_coarse() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 100.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.erase.vector_kind = 2;
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 10, 20, 1210, 40];
    s
}

fn eraser_two_tip_eraser() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 20.0, tens: false };
    s.dual.size = Length { value: 80.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 30.0;
    s.tip.vertical = false;
    s.correction.stabilization = 2;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.density = 5.0;
    s.dual.texture.scale = 25.0;
    s.dual.size_effector = curves(
        eff(0xF0, 0x40, [0, 100, 0, 0], 500),
        &[],
        &[],
        &[(0.0, 0.0), (0.0545, 0.0), (0.0636, 0.0), (0.2818, 0.2636), (0.5364, 1.0), (0.5455, 1.0), (1.0, 1.0)],
    );
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 20, 51000, 40];
    s
}

fn eraser_vector() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 3.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.erase.vector_kind = 1;
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 20, 1210, 1211];
    s
}

fn eraser_all_layers() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 20.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.all_layers = true;
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 20, 1210, 40];
    s
}

fn airbrush_soft() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.tip.flow = 50.0;
    s.tip.adjust_flow_by_gap = true;
    s.texture.scale = 10.0;
    s.texture.brightness = 80.0;
    s.texture.contrast = -70.0;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0x1F0, 0x20, [0, 100, 0, 0], 400),
        &[],
        &[(0.0, 1.0), (0.2455, 0.4273), (0.5273, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x30, [0, 50, 0, 0], 100), &[], &[(0.0, 0.0), (0.3364, 1.0), (0.8, 1.0), (1.0, 1.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.texture.paper = Some(paper::SAND);
    s.shown = vec![1000, 30, 1030, 1020, 1043, 40, 1250, 5111, 5112];
    s
}

fn airbrush_spray() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 5.0, tens: false };
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.spray.size_effector = eff(0x1F0, 0x80, [0, 0, 0, 30], 100);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[(0.0, 0.0), (0.9636, 0.0091), (1.0, 1.0)], &[], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 30, 1030, 1020, 1131, 1133, 1135, 1043];
    s
}

fn airbrush_spatter() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 250.0, tens: false };
    s.spray.size = Length { value: 20.0, tens: false };
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 30.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 30], 200),
        &[],
        &[(0.0, 1.0), (0.2636, 0.3636), (0.6182, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.thickness_effector = eff(0xF0, 0x80, [0, 0, 0, 50], 100);
    s.spray.size_effector = curves(
        eff(0xF0, 0xA0, [0, 80, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.1273, 0.4545), (0.3909, 1.0), (0.6727, 1.0), (1.0, 1.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x30, [0, 60, 0, 0], 100), &[], &[(0.0, 0.0), (0.3545, 1.0), (0.5091, 1.0), (1.0, 1.0)], &[]);
    s.stroke.interval_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 90.0, sources: 0x201, random: 100.0 };
    s.tip.pictures = vec![
        tip::SPATTER_A,
        tip::SPATTER_B,
        tip::SPATTER_B,
        tip::SPATTER_C,
        tip::SPATTER_C,
        tip::SPATTER_C,
        tip::SPATTER_D,
        tip::SPATTER_D,
        tip::SPATTER_D,
        tip::SPATTER_D,
        tip::SPATTER_E,
        tip::SPATTER_E,
        tip::SPATTER_E,
        tip::SPATTER_E,
        tip::SPATTER_E,
    ];
    s.shown = vec![1000, 10, 30, 1050, 1131, 1136, 1133, 1061];
    s
}

fn airbrush_grain_spray() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 250.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 15.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0xF0, 0x10, [75, 0, 0, 0], 100);
    s.tip.flow_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::NOISE];
    s.shown = vec![1000, 30, 1020, 1042, 1040, 40];
    s
}

fn airbrush_bleed_spray() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 100.0, tens: false };
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 3.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.darken_tips = true;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector =
        curves(eff(0xF0, 0x20, [0, 100, 0, 0], 200), &[], &[(0.0, 1.0), (0.3636, 1.0), (0.6091, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.spray.size_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.spray.density_effector =
        curves(eff(0xF0, 0x20, [0, 90, 0, 0], 100), &[], &[(0.0, 0.0), (0.2, 1.0), (0.4091, 1.0), (1.0, 1.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::SPRAY_BLEED];
    s.shown = vec![1000, 30, 1020, 1131, 1133];
    s
}

fn decoration_sparkle() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.spray.size = Length { value: 80.0, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 80.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 100.0;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.spray.size_effector = eff(0x1F0, 0x80, [0, 100, 0, 30], 500);
    s.spray.direction = Direction { angle: 0.0, sources: 0x101, random: 100.0 };
    s.tip.pictures = vec![tip::SPARKLE];
    s.shown = vec![1000, 10, 1060, 1131, 1136, 1133];
    s
}

fn decoration_glitter() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.water_edge.width = Length { value: 0.35, tens: true };
    s.dual.size = Length { value: 280.0, tens: false };
    s.dual.spray.size = Length { value: 10.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 15.0;
    s.jitter.saturation = 50.0;
    s.jitter.luminosity = 100.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 100.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.continuous = true;
    s.texture.density = 17.0;
    s.texture.mode = TextureMode::from_code(5);
    s.water_edge.opacity = 15.0;
    s.water_edge.darkness = 40.0;
    s.start_end.start = false;
    s.start_end.end = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(2);
    s.dual.apply_rgb = true;
    s.dual.size_linked = true;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.density = 16.0;
    s.size_effector = eff(0x1F0, 0x10, [40, 0, 0, 0], 100);
    s.jitter.luminosity_effector = eff(0xF0, 0x80, [0, 100, 0, -10], 500);
    s.tip.flow_effector = eff(0x1F0, 0, [84, 100, 0, 0], 100);
    s.spray.size_effector = eff(0x1F0, 0x90, [35, 100, 0, 40], 500);
    s.spray.density_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.dual.tip.flow_effector = eff(0x1F0, 0, [100, 100, 0, 0], 100);
    s.dual.spray.size_effector = eff(0x1F0, 0x90, [35, 100, 0, 40], 500);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[(0.0, 0.0), (0.9636, 0.0091), (1.0, 1.0)], &[], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 1131, 1136, 1133, 1135, 1043];
    s
}

fn decoration_soft_glow() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 300.0, tens: false };
    s.spray.size = Length { value: 100.0, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 80.0;
    s.tip.vertical = false;
    s.tip.flow = 20.0;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 100.0;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 300),
        &[],
        &[(0.0, 1.0), (0.1545, 0.3273), (0.5, 0.0), (0.7, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0x1F0, 0xA0, [0, 100, 0, 20], 200),
        &[],
        &[(0.0, 1.0), (0.3091, 0.9636), (0.4455, 0.0364), (0.6182, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = curves(
        eff(0x1F0, 0x30, [0, 60, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.2545, 0.2727), (0.4364, 1.0), (0.6091, 1.0), (1.0, 1.0)],
        &[],
    );
    s.tip.pictures = vec![tip::SOFT_GLOW];
    s.shown = vec![1000, 30, 1020, 1131, 1133, 1043];
    s
}

fn decoration_feather() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 120.0, tens: false };
    s.dual.size = Length { value: 250.0, tens: false };
    s.dual.spray.size = Length { value: 200.0, tens: false };
    s.ink.opacity = 80.0;
    s.jitter.hue = 200.0;
    s.jitter.luminosity = 10.0;
    s.tip.thickness = 150.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 150.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.mode = DualMode::from_code(4);
    s.dual.tip.flow = 50.0;
    s.dual.tip.hardness = 1.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = 100.0;
    s.dual.texture.scale = 85.0;
    s.dual.texture.density = 100.0;
    s.tip.flow_effector = eff(0x1F0, 0, [0, 100, 0, 100], 100);
    s.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 40], 300);
    s.spray.density_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.dual.tip.thickness_effector = eff(0xF0, 0x80, [0, 100, 0, 80], 500);
    s.dual.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 60], 500);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::FEATHER, tip::FEATHER, tip::FEATHER, tip::FEATHER];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1020, 1130, 1131, 1133];
    s
}

fn decoration_petals() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 80.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 5.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 100.0;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 0], 250),
        &[],
        &[(0.0, 1.0), (0.2545, 0.9455), (0.5182, 0.2545), (0.7636, 0.0182), (1.0, 0.0)],
        &[],
    );
    s.tip.thickness_effector = eff(0xF0, 0x80, [0, 0, 0, 50], 100);
    s.tip.flow_effector = eff(0xF0, 0x80, [0, 0, 0, 70], 100);
    s.spray.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 20], 175),
        &[],
        &[(0.0, 1.0), (0.2545, 0.9545), (0.4364, 0.3909), (0.5727, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::PETAL];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1280, 1131, 1133, 1135, 1061];
    s
}

fn decoration_light_dapples() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 200.0, tens: false };
    s.dual.size = Length { value: 212.0, tens: false };
    s.dual.spray.size = Length { value: 100.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 20.0;
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.tip.flow = 25.0;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.7;
    s.texture.scale = 25.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(3);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(3);
    s.dual.tip.hardness = 1.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = -100.0;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = eff(0xF0, 0x80, [0, 0, 0, 70], 100);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x10, [30, 0, 0, 0], 100), &[(0.0, 0.0), (0.9956, 0.0), (1.0, 1.0)], &[], &[]);
    s.tip.flow_effector = eff(0xF0, 0x10, [50, 0, 0, 0], 100);
    s.spray.size_effector = eff(0xF0, 0x80, [0, 0, 0, 60], 100);
    s.spray.density_effector = eff(0xF0, 0x80, [0, 0, 0, 50], 100);
    s.stroke.interval_effector = eff(0xF0, 0x80, [50, 0, 0, 50], 100);
    s.dual.tip.flow_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.dual.tip.thickness_effector = eff(0xF0, 0x80, [0, 100, 0, 90], 500);
    s.dual.spray.size_effector = eff(0xF0, 0x80, [0, 100, 0, 0], 500);
    s.dual.spray.density_effector = eff(0xF0, 0x80, [0, 100, 0, 24], 500);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1280, 1910, 51130, 51131, 51136, 51133, 51135];
    s
}

fn decoration_leaves() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 200.0, tens: false };
    s.spray.size = Length { value: 100.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 17.0;
    s.jitter.saturation = 15.0;
    s.jitter.luminosity = 25.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = -100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 30.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = eff(0xF0, 0x90, [20, 0, 0, 71], 100);
    s.ink.opacity_effector = eff(0xF0, 0x10, [80, 100, 0, 0], 500);
    s.jitter.hue_effector = curves(eff(0xF0, 0x90, [0, 100, 0, -100], 500), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.jitter.saturation_effector = curves(eff(0xF0, 0x10, [0, 100, 0, -100], 500), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 65], 500),
        &[(0.0, 1.0), (0.1818, 1.0), (0.2455, 0.7636), (0.4727, 0.2364), (1.0, 0.0)],
        &[],
        &[],
    );
    s.spray.size_effector = eff(0xF0, 0x80, [0, 0, 0, 80], 100);
    s.stroke.interval_effector = curves(eff(0xF0, 0x90, [50, 0, 0, 50], 100), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 40.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 0.0 };
    s.tip.pictures = vec![tip::LEAF_A, tip::LEAF_B, tip::LEAF_C];
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1050, 1131, 1042, 1040];
    s
}

fn decoration_grass() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 250.0, tens: false };
    s.spray.size = Length { value: 150.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 17.0;
    s.jitter.luminosity = 10.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 50.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 50.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = eff(0xF0, 0x80, [20, 0, 0, 85], 100);
    s.jitter.saturation_effector = curves(eff(0xF0, 0x90, [0, 100, 0, -100], 500), &[(0.0, 1.0), (1.0, 0.0)], &[], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x10, [50, 0, 0, 80], 100), &[(0.0, 0.1), (0.7364, 1.0), (0.7455, 1.0), (1.0, 1.0)], &[], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x10, [10, 0, 0, 45], 100), &[(0.0, 0.1273), (0.6, 1.0), (0.6091, 1.0), (1.0, 1.0)], &[], &[]);
    s.stroke.interval_effector = curves(
        eff(0xF0, 0x10, [60, 0, 0, 20], 100),
        &[(0.0, 1.0), (0.7455, 0.0091), (0.7545, 0.0), (1.0, 0.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x3, random: 71.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 0.0 };
    s.tip.pictures = vec![tip::GRASS, tip::GRASS];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 20, 1131, 1133, 1042, 1040];
    s
}

fn decoration_fallen_leaves() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 120.0, tens: false };
    s.spray.size = Length { value: 150.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.hue = 25.0;
    s.jitter.luminosity = 10.0;
    s.jitter.target = JitterTarget::from_code(2);
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 2.0;
    s.spray.bias = -100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 100.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = eff(0xF0, 0x80, [0, 0, 0, 70], 100);
    s.spray.size_effector = eff(0x1F0, 0, [0, 100, 0, 90], 100);
    s.stroke.interval_effector = eff(0xF0, 0x80, [0, 0, 0, 80], 100);
    s.tip.direction = Direction { angle: 360.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 360.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![
        tip::LEAF_A,
        tip::LEAF_B,
        tip::LEAF_C,
        tip::LEAF_A,
        tip::LEAF_B,
        tip::LEAF_C,
        tip::LEAF_A,
        tip::LEAF_B,
        tip::LEAF_C,
        tip::LEAF_A,
    ];
    s.shown = vec![1000, 1102, 1103, 1105, 1107, 1280, 1130, 1131, 1133, 1061, 1042, 1040];
    s
}

fn decoration_crack() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 120.0, tens: false };
    s.tip.vertical = false;
    s.stroke.ribbon = true;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0x20, [0, 100, 0, 0], 225),
        &[],
        &[(0.0, 1.0), (0.2545, 1.0), (0.3273, 0.3273), (0.6727, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.pictures = vec![tip::CRACK];
    s.shown = vec![1000, 10, 30, 20, 40];
    s
}

fn decoration_clouds() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 300.0, tens: false };
    s.spray.size = Length { value: 300.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 30.0;
    s.texture.scale = 25.0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[(0.0, 0.0), (0.3169, 0.6948), (1.0, 1.0)], &[], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x90, [0, 0, 0, 0], 100), &[(0.0, 0.0), (0.7545, 0.2818), (1.0, 1.0)], &[], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x10, [3, 0, 0, 0], 100), &[(0.0, 0.0), (0.3169, 0.6948), (1.0, 1.0)], &[], &[]);
    s.spray.density_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.stroke.interval_effector = eff(0xF0, 0x80, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::CLOUD];
    s.shown = vec![1000, 30, 1020, 1131, 1136, 1133];
    s
}

fn decoration_rubble() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 300.0, tens: false };
    s.spray.size = Length { value: 200.0, tens: false };
    s.jitter.per_dab = true;
    s.jitter.luminosity = 20.0;
    s.jitter.target = JitterTarget::from_code(2);
    s.tip.vertical = false;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 100.0;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.stroke.repeat = Repeat::from_code(3);
    s.size_effector = curves(
        eff(0xF0, 0x20, [0, 100, 0, 0], 175),
        &[],
        &[(0.0, 1.0), (0.2727, 0.9182), (0.5364, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::STONE_A, tip::STONE_B, tip::STONE_C, tip::STONE_D];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1280, 20, 1042, 1040];
    s
}

fn decoration_gauze() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 50.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::GAUZE];
    s.shown = vec![1000, 30, 1060, 1020, 1042, 1040];
    s
}

fn decoration_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 50.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_ONE];
    s.shown = vec![1000, 10, 30, 1060, 1042, 1040];
    s
}

fn decoration_cross_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 65.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_FOUR];
    s.shown = vec![1000, 10, 30, 1060, 1042, 1040];
    s
}

fn decoration_soft_cross_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 65.0;
    s.texture.scale = 25.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0x1F0, 0, [100, 100, 0, 0], 100);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_SOFT];
    s.shown = vec![1000, 10, 30, 20, 1060, 1042, 1040];
    s
}

fn decoration_soot() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 300.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.tip.pictures = vec![tip::SOOT];
    s.shown = vec![1000, 30, 1020, 1042, 1040];
    s
}

fn decoration_sand() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.spray.size = Length { value: 3.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 10.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 200.0;
    s.stroke.darken_tips = true;
    s.correction.stabilization = 3;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.shown = vec![1000, 10, 30, 1030, 1131, 1133, 1135];
    s
}

fn decoration_wavy_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 80.0;
    s.stroke.interval = 100.0;
    s.stroke.ribbon = true;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0x1F0, 0, [0, 100, 0, 50], 100);
    s.tip.flow_effector = eff(0x1F0, 0, [0, 100, 0, 30], 100);
    s.stroke.interval_effector = eff(0x1F0, 0, [0, 100, 0, 50], 100);
    s.tip.pictures = vec![tip::WAVE];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_zigzag_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 20.0, tens: false };
    s.tip.vertical = false;
    s.stroke.ribbon = true;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.post_strength = 100.0;
    s.correction.taper = 0.0;
    s.tip.pictures = vec![tip::JAGGED];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_dashed_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 5.0, tens: false };
    s.tip.vertical = false;
    s.stroke.ribbon = true;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.tip.pictures = vec![tip::DASH];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_dotted_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 80.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 200.0;
    s.stroke.ribbon = true;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = eff(0x1F0, 0, [0, 100, 0, 50], 100);
    s.tip.flow_effector = eff(0x1F0, 0, [0, 100, 0, 30], 100);
    s.stroke.interval_effector = eff(0x1F0, 0, [0, 100, 0, 50], 100);
    s.shown = vec![1000, 20, 1050, 1052, 1020, 1042, 1040, 40, 1151];
    s
}

fn decoration_stars() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 60.0, tens: false };
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 150.0;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 44], 200),
        &[],
        &[(0.0, 1.0), (0.3, 1.0), (0.4, 0.2636), (0.6091, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::STAR];
    s.shown = vec![1000, 30, 20, 1060, 1020, 1042, 1040];
    s
}

fn blend_blend() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.tip.flow_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1085, 1030, 1020];
    s
}

fn blend_blur() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 80.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 0.0;
    s.ink.high_quality_blur = true;
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.size_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1091, 1092, 1020];
    s
}

fn blend_smudge() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.0, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 70.0;
    s.ink.fixed_blur = true;
    s.tip.hardness = 50.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 3.0;
    s.correction.stabilization = 4;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.size_effector = eff(0x1F0, 0x10, [0, 0, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 1085, 1030];
    s
}

fn blend_bristle_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 70.0;
    s.jitter.per_dab = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.tip.flow = 30.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 1.5;
    s.water_edge.opacity = 10.0;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 10.0;
    s.correction.snap = false;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = eff(0x1F0, 0x10, [0, 100, 0, 0], 500);
    s.tip.flow_effector = eff(0x1F0, 0x10, [0, 100, 0, 0], 100);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::SCRAPE];
    s.shown = vec![1000, 1085, 1020, 50];
    s
}

fn blend_wet_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 150.0, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.spray.size = Length { value: 10.0, tens: false };
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 25.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.hardness = 1.0;
    s.tip.vertical = false;
    s.tip.flow = 50.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.0;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 300),
        &[],
        &[(0.0, 1.0), (0.2182, 0.9), (0.5, 0.1455), (0.7, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [0, 75, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.2909, 0.0455), (0.5364, 1.0), (1.0, 1.0)],
        &[],
    );
    s.stroke.interval_effector = eff(0x1F0, 0x80, [0, 0, 0, 0], 100);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::FIBRE];
    s.shown = vec![1000, 1085, 1020];
    s
}

fn blend_grain_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 100.0, tens: false };
    s.spray.size = Length { value: 8.0, tens: false };
    s.water_edge.width = Length { value: 0.1, tens: true };
    s.water_edge.blur = Length { value: 5.0, tens: false };
    s.ink.opacity = 80.0;
    s.ink.perceptual = true;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.fixed_blur = true;
    s.tip.vertical = false;
    s.tip.flow = 60.0;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 25.0;
    s.texture.density = 80.0;
    s.texture.invert = true;
    s.texture.scale = 56.0;
    s.texture.mode = TextureMode::from_code(3);
    s.water_edge.on = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.darkness = 10.0;
    s.water_edge.after_stroke = true;
    s.start_end.start = false;
    s.start_end.end = false;
    s.start_end.by_speed = false;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.size_effector = curves(
        eff(0xF0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.5091, 0.7727), (0.8091, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.ink.opacity_effector = eff(0xF0, 0x50, [0, 100, 70, 0], 500);
    s.ink.blur_effector = eff(0xF0, 0x10, [0, 0, 0, 0], 100);
    s.tip.thickness_effector = eff(0xF0, 0x10, [0, 0, 37, 44], 100);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 0, 75, 86], 100),
        &[(0.0, 0.0), (0.3364, 0.2273), (0.8545, 1.0), (1.0, 1.0)],
        &[],
        &[],
    );
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 80.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 1085, 100, 110, 120, 1201, 1202, 1203];
    s
}
