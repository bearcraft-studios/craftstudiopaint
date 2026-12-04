//! Our default tools, tool groups and sub tools: their settings' numbers, with our own names and
//! our own tip pictures and papers.
//!
//! Generated (the generator lives outside the repository): edit by hand only the part above the
//! tools' table.

// numbers that land near a constant (a quarter turn, 1/pi) are settings, not those constants
#![allow(clippy::approx_constant)]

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
        name: "Sketch",
        key: 'P',
        selected: 0,
        groups: &[GroupDef {
            name: "Sketch",
            selected: 0,
            sub_tools: &[
                SubToolDef { name: "Pencil", settings: sketch_pencil },
                SubToolDef { name: "Mechanical pencil", settings: sketch_mechanical_pencil },
                SubToolDef { name: "Charcoal", settings: sketch_charcoal },
                SubToolDef { name: "Crayon", settings: sketch_crayon },
                SubToolDef { name: "Pastel", settings: sketch_pastel },
                SubToolDef { name: "Chalk", settings: sketch_chalk },
            ],
        }],
    },
    ToolDef {
        name: "Brush",
        key: 'B',
        selected: 0,
        groups: &[
            GroupDef {
                name: "Watercolor",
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
                    SubToolDef { name: "Dry-brush gouache", settings: brush_dry_brush_gouache },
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
                    SubToolDef { name: "Light dapples", settings: decoration_light_dapples },
                    SubToolDef { name: "Glitter", settings: decoration_glitter },
                    SubToolDef { name: "Soft glow", settings: decoration_soft_glow },
                    SubToolDef { name: "Feather", settings: decoration_feather },
                    SubToolDef { name: "Petals", settings: decoration_petals },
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
                name: "Hatching and sand pattern",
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
                name: "Ruled line",
                selected: 0,
                sub_tools: &[
                    SubToolDef { name: "Squiggle line", settings: decoration_squiggle_line },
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
    s.size = Length { value: 9.736, tens: false };
    s.ink.blur = Length { value: 4.88, tens: false };
    s.spray.size = Length { value: 1.952, tens: false };
    s.water_edge.width = Length { value: 3.03, tens: false };
    s.start_end.start_length = Length { value: 19.76, tens: false };
    s.start_end.end_length = Length { value: 20.57, tens: false };
    s.dual.size = Length { value: 30.67, tens: false };
    s.dual.spray.size = Length { value: 2.036, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 101.0;
    s.stroke.interval = 9.817;
    s.texture.density = 51.0;
    s.texture.scale = 101.2;
    s.start_end.start_percent = 29.26;
    s.start_end.end_percent = 30.61;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.881;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.6;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 152),
        &[],
        &[(0.0, 1.0), (0.2492, 0.944), (0.3981, 0.3944), (0.637, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8203, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.7904, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.8082, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8194, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.512, 1.0), (0.8117, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5077, 1.0), (0.811, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4924, 1.0), (0.7764, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.8204, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8211, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7806, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7832, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.512, 1.0), (0.8187, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.489, 1.0), (0.7845, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7813, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4876, 1.0), (0.8141, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.8188, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4949, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_grainy_g_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 10.16, tens: false };
    s.ink.blur = Length { value: 5.087, tens: false };
    s.spray.size = Length { value: 2.037, tens: false };
    s.water_edge.width = Length { value: 2.945, tens: false };
    s.start_end.start_length = Length { value: 2.051, tens: true };
    s.start_end.end_length = Length { value: 1.95, tens: true };
    s.dual.size = Length { value: 29.16, tens: false };
    s.dual.spray.size = Length { value: 1.962, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 84.0;
    s.stroke.interval = 10.19;
    s.texture.density = 49.0;
    s.texture.scale = 97.45;
    s.start_end.start = false;
    s.start_end.start_percent = 29.17;
    s.start_end.end = false;
    s.start_end.end_percent = 30.41;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 10.11;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 101.5;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 154),
        &[(0.0, 0.0), (0.7246, 0.2487), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2139, 0.9242), (0.4769, 0.1974), (0.8112, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.782, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.8149, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.492, 1.0), (0.8169, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5066, 1.0), (0.812, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.508, 1.0), (0.8136, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x10, [49, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3493, 0.0), (0.6463, 0.9315), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4474, 1.0), (0.7998, 0.8135), (1.0, 0.5404)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5093, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.7912, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4873, 1.0), (0.8097, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.7861, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4895, 1.0), (0.8196, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7835, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.start_end.set_target(1001, true, 81.0);
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_mapping_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 10.27, tens: false };
    s.ink.blur = Length { value: 4.858, tens: false };
    s.spray.size = Length { value: 1.948, tens: false };
    s.water_edge.width = Length { value: 3.056, tens: false };
    s.start_end.start_length = Length { value: 20.53, tens: false };
    s.start_end.end_length = Length { value: 19.56, tens: false };
    s.dual.size = Length { value: 30.6, tens: false };
    s.dual.spray.size = Length { value: 1.959, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.15;
    s.texture.density = 49.0;
    s.texture.scale = 102.1;
    s.start_end.start_percent = 30.41;
    s.start_end.end_percent = 29.36;
    s.correction.stabilization = 10;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 9.88;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.49;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 147),
        &[(0.0, 0.0), (0.5137, 0.2422), (0.901, 0.6887), (1.0, 1.0)],
        &[(0.0, 1.0), (0.3458, 1.0), (0.5875, 0.0), (0.8109, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5094, 1.0), (0.8098, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4876, 1.0), (0.8095, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4905, 1.0), (0.7863, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, -100], 500), &[], &[(0.0, 1.0), (0.489, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5085, 1.0), (0.8171, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.8214, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.808, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.7879, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7771, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.7866, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8133, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.7769, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.8108, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.492, 1.0), (0.8119, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5083, 1.0), (0.8189, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_kabura_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 7.814, tens: false };
    s.ink.blur = Length { value: 5.082, tens: false };
    s.spray.size = Length { value: 1.955, tens: false };
    s.water_edge.width = Length { value: 3.07, tens: false };
    s.start_end.start_length = Length { value: 19.72, tens: false };
    s.start_end.end_length = Length { value: 19.62, tens: false };
    s.dual.size = Length { value: 30.47, tens: false };
    s.dual.spray.size = Length { value: 1.958, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.29;
    s.texture.density = 51.0;
    s.texture.scale = 98.95;
    s.start_end.start_percent = 30.87;
    s.start_end.end_percent = 30.78;
    s.correction.stabilization = 2;
    s.correction.taper = 1.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.18;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 101.7;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 179),
        &[(0.0, 0.0), (0.1794, 0.4047), (0.7141, 0.9871), (1.0, 1.0)],
        &[(0.0, 1.0), (0.332, 1.0), (0.4903, 0.0708), (0.7075, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5139, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.8198, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7865, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5056, 1.0), (0.811, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4909, 1.0), (0.8199, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5139, 1.0), (0.8139, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.487, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x0, [0, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.3065, 0.9314), (0.3808, 0.5208), (0.5872, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4876, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.512, 1.0), (0.7772, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8194, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8157, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.8177, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8119, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4855, 1.0), (0.7868, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.8177, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7818, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5135, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_rough_edged_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 11.85, tens: false };
    s.ink.blur = Length { value: 5.073, tens: false };
    s.spray.size = Length { value: 2.029, tens: false };
    s.water_edge.width = Length { value: 2.958, tens: false };
    s.start_end.start_length = Length { value: 19.5, tens: false };
    s.start_end.end_length = Length { value: 19.7, tens: false };
    s.dual.size = Length { value: 29.47, tens: false };
    s.dual.spray.size = Length { value: 2.053, tens: false };
    s.ink.blend = BlendMode::from_code(31);
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 59.0;
    s.tip.thickness = 60.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 10.21;
    s.texture.density = 49.0;
    s.texture.scale = 98.42;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.8;
    s.start_end.end = false;
    s.start_end.end_percent = 29.12;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 9.757;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.3;
    s.size_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.7842, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.509, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.8114, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5104, 1.0), (0.8126, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4927, 1.0), (0.8128, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5112, 1.0), (0.8118, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4895, 1.0), (0.789, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8199, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.7917, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5096, 1.0), (0.8155, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5104, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.8216, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8135, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_scratchy_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 1.179, tens: true };
    s.ink.blur = Length { value: 4.936, tens: false };
    s.spray.size = Length { value: 1.977, tens: false };
    s.water_edge.width = Length { value: 2.954, tens: false };
    s.start_end.start_length = Length { value: 19.76, tens: false };
    s.start_end.end_length = Length { value: 20.43, tens: false };
    s.dual.size = Length { value: 30.36, tens: false };
    s.dual.spray.size = Length { value: 1.951, tens: false };
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 152.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.stroke.interval = 9.862;
    s.stroke.ribbon = true;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 51.0;
    s.texture.scale = 97.21;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 9.891;
    s.start_end.end = false;
    s.start_end.end_percent = 9.815;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 10.2;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.21;
    s.size_effector = curves(
        eff(0xF0, 0xF0, [0, 100, 49, 81], 196),
        &[],
        &[(0.0, 1.0), (0.2126, 0.9554), (0.5611, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.8142, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.8101, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.7919, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5137, 1.0), (0.8215, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4924, 1.0), (0.8084, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4854, 1.0), (0.8106, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4915, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0xC0, [0, 100, 49, 87], 500),
        &[],
        &[(0.0, 1.0), (0.4922, 1.0), (0.7874, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.512, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8139, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8121, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8169, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.7829, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4932, 1.0), (0.8229, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::ROUGH_LINE];
    s.shown = vec![1000, 10, 20, 40, 41, 42, 1241];
    s
}

fn pen_calligraphy() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 50.61, tens: false };
    s.ink.blur = Length { value: 4.911, tens: false };
    s.spray.size = Length { value: 1.963, tens: false };
    s.water_edge.width = Length { value: 2.918, tens: false };
    s.start_end.start_length = Length { value: 20.35, tens: false };
    s.start_end.end_length = Length { value: 20.33, tens: false };
    s.dual.size = Length { value: 30.39, tens: false };
    s.dual.spray.size = Length { value: 1.953, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 18.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.22;
    s.texture.density = 51.0;
    s.texture.scale = 102.7;
    s.start_end.start_percent = 30.77;
    s.start_end.end_percent = 29.16;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 10.11;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5104, 1.0), (0.8178, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4919, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.7798, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.8135, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.8219, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5078, 1.0), (0.788, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5066, 1.0), (0.8223, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4861, 1.0), (0.8196, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7919, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.7914, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.8176, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5076, 1.0), (0.8231, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8128, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.8124, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.8167, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.7898, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5102, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.7849, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4857, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 58.69, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 1050, 1060, 40, 41, 42];
    s
}

fn pen_fineliner() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 9.865, tens: false };
    s.ink.blur = Length { value: 4.899, tens: false };
    s.spray.size = Length { value: 2.025, tens: false };
    s.water_edge.width = Length { value: 2.931, tens: false };
    s.start_end.start_length = Length { value: 19.58, tens: false };
    s.start_end.end_length = Length { value: 20.27, tens: false };
    s.dual.size = Length { value: 29.36, tens: false };
    s.dual.spray.size = Length { value: 2.021, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.15;
    s.texture.density = 49.0;
    s.texture.scale = 97.47;
    s.start_end.start_percent = 29.54;
    s.start_end.end_percent = 30.4;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.25;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.7;
    s.size_effector = curves(
        eff(0x1F0, 0x50, [78, 0, 60, 0], 100),
        &[(0.0, 0.0), (0.6991, 0.3023), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4881, 1.0), (0.7774, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.495, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4948, 1.0), (0.7803, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5135, 1.0), (0.8149, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4886, 1.0), (0.8198, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4871, 1.0), (0.7773, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4908, 1.0), (0.7896, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5101, 1.0), (0.8194, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7802, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.7865, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7889, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.8187, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4934, 1.0), (0.7847, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7865, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.509, 1.0), (0.7774, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.785, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5094, 1.0), (0.8092, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 30, 20, 40, 41, 42];
    s
}

fn pen_felt_pen() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 20.46, tens: false };
    s.ink.blur = Length { value: 5.105, tens: false };
    s.spray.size = Length { value: 1.977, tens: false };
    s.water_edge.width = Length { value: 3.061, tens: false };
    s.start_end.start_length = Length { value: 19.63, tens: false };
    s.start_end.end_length = Length { value: 19.74, tens: false };
    s.dual.size = Length { value: 29.61, tens: false };
    s.dual.spray.size = Length { value: 2.039, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 81.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 10.23;
    s.stroke.adjust_velocity = false;
    s.texture.density = 51.0;
    s.texture.scale = 97.16;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.54;
    s.start_end.end = false;
    s.start_end.end_percent = 30.82;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 9.729;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.8;
    s.size_effector = curves(
        eff(0x1F0, 0xD0, [68, 0, 72, 88], 100),
        &[],
        &[(0.0, 1.0), (0.4904, 1.0), (0.8186, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.7908, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4935, 1.0), (0.8205, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4911, 1.0), (0.819, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5086, 1.0), (0.7781, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5122, 1.0), (0.7777, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5107, 1.0), (0.8109, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.508, 1.0), (0.8144, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x40, [0, 100, 18, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4906, 1.0), (0.8196, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.8151, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.8136, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.513, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.7839, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.7876, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.813, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.8161, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.514, 1.0), (0.8101, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.8102, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 88.74, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 20, 1020, 40, 41, 42];
    s
}

fn pen_chisel_marker() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 48.93, tens: false };
    s.ink.blur = Length { value: 204.0, tens: false };
    s.spray.size = Length { value: 2.036, tens: false };
    s.water_edge.width = Length { value: 2.926, tens: false };
    s.start_end.start_length = Length { value: 19.74, tens: false };
    s.start_end.end_length = Length { value: 19.6, tens: false };
    s.dual.size = Length { value: 29.5, tens: false };
    s.dual.spray.size = Length { value: 2.053, tens: false };
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.hardness = 72.0;
    s.tip.thickness = 30.0;
    s.tip.vertical = false;
    s.stroke.interval = 0.1;
    s.texture.density = 45.0;
    s.texture.scale = 25.34;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.46;
    s.start_end.end = false;
    s.start_end.end_percent = 29.15;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 9.863;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [59, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.5467, 0.0628), (0.9069, 0.5917), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5108, 1.0), (0.788, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [0, 0, 48, 0], 100),
        &[(0.0, 0.0), (0.5979, 0.0), (0.9304, 0.6651), (1.0, 1.0)],
        &[(0.0, 0.0), (0.5058, 1.0), (0.7878, 1.0), (1.0, 0.5066)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x0, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (1.0, 0.9367)],
        &[(0.0, 1.0), (0.4926, 1.0), (0.8221, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.8196, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5142, 1.0), (0.8121, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4939, 1.0), (0.7841, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4861, 1.0), (0.8112, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.81, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x0, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.5626, 0.0), (0.9038, 0.6144), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5099, 1.0), (0.7765, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.493, 1.0), (0.7896, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.8116, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.489, 1.0), (0.7879, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7819, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5114, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.7796, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.779, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.8111, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4913, 1.0), (0.8213, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 91.09, sources: 0x23, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 30, 1030, 1050, 1060, 40, 41, 42];
    s
}

fn sketch_pencil() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 10.25, tens: false };
    s.ink.blur = Length { value: 4.942, tens: false };
    s.spray.size = Length { value: 1.944, tens: false };
    s.water_edge.width = Length { value: 3.079, tens: false };
    s.start_end.start_length = Length { value: 19.6, tens: false };
    s.start_end.end_length = Length { value: 20.43, tens: false };
    s.dual.size = Length { value: 60.64, tens: false };
    s.dual.spray.size = Length { value: 1.951, tens: false };
    s.ink.opacity = 89.0;
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 102.0;
    s.tip.flow = 84.0;
    s.stroke.gap = Gap::from_code(1);
    s.stroke.interval = 9.852;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 81.0;
    s.texture.scale = 9.857;
    s.texture.contrast = 51.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.87;
    s.start_end.end = false;
    s.start_end.end_percent = 30.57;
    s.correction.stabilization = 5;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.tip.thickness = 59.0;
    s.dual.tip.flip_horizontal = Flip::from_code(2);
    s.dual.tip.flow = 91.0;
    s.dual.stroke.gap = Gap::from_code(3);
    s.dual.stroke.interval = 10.24;
    s.dual.texture.density = 20.0;
    s.dual.texture.scale = 29.51;
    s.dual.texture.mode = TextureMode::from_code(2);
    s.dual.texture.per_dab = true;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [10, 86, 0, 0], 392),
        &[],
        &[(0.0, 1.0), (0.1794, 1.0), (0.1874, 0.2312), (0.248, 0.0), (0.4, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [78, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.7981, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4921, 1.0), (0.8123, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4932, 1.0), (0.8161, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.7889, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5111, 1.0), (0.8185, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5126, 1.0), (0.8081, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5136, 1.0), (0.8197, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5107, 1.0), (0.8216, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [60, 78, 0, 0], 293),
        &[],
        &[(0.0, 1.0), (0.2573, 1.0), (0.3576, 0.6862), (0.4818, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0xB0, [51, 0, 0, 59], 100),
        &[(0.0, 0.0), (0.5336, 0.0565), (0.7682, 0.4465), (0.8592, 0.8073), (1.0, 1.0)],
        &[
            (0.0, 0.0),
            (0.1777, 0.0),
            (0.2947, 0.0),
            (0.3425, 0.2428),
            (0.5197, 0.9499),
            (0.6534, 1.0),
            (0.7867, 1.0),
            (1.0, 1.0),
        ],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7767, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8181, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7939, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x30, [30, 100, 0, 0], 293),
        &[(0.0, 0.0), (0.2864, 0.0), (0.5965, 0.0486), (0.8341, 0.4541), (1.0, 0.2593)],
        &[(0.0, 0.7604), (0.3275, 0.6361), (0.4378, 0.0362), (0.7282, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x20, [0, 10, 0, 0], 408),
        &[],
        &[
            (0.0, 0.6422),
            (0.1975, 0.6694),
            (0.2119, 0.6431),
            (0.2492, 0.4816),
            (0.3193, 0.1799),
            (0.5091, 0.0),
            (0.5925, 0.0),
            (1.0, 0.0),
        ],
        &[],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.8189, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector = curves(
        eff(0xF0, 0x30, [0, 0, 0, 0], 287),
        &[(0.0, 0.0), (0.4863, 0.1015), (0.8862, 0.9756), (0.8874, 1.0), (1.0, 1.0)],
        &[(0.0, 0.7239), (0.2801, 1.0), (0.4488, 1.0), (0.5269, 0.7628), (0.5275, 0.0), (0.5412, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5109, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4935, 1.0), (0.7807, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector = curves(
        eff(0xF0, 0x30, [1, 0, 0, 0], 388),
        &[],
        &[(0.0, 0.3025), (0.2333, 0.3764), (0.4524, 0.3542), (0.7524, 0.2664), (1.0, 0.1676)],
        &[],
    );
    s.tip.direction = Direction { angle: 184.1, sources: 0x93, random: 30.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.tip.pictures = vec![tip::PENCIL_A, tip::PENCIL_B, tip::PENCIL_C];
    s.dual.tip.pictures = vec![tip::PENCIL_SIDE];
    s.texture.paper = Some(paper::ROUGH);
    s.dual.texture.paper = Some(paper::ROUGH);
    s.shown = vec![1000, 10, 50100, 50110, 50120, 40];
    s
}

fn sketch_mechanical_pencil() -> BrushSettings {
    let mut s = base(ToolKind::Pen);
    s.size = Length { value: 4.926, tens: false };
    s.ink.blur = Length { value: 4.867, tens: false };
    s.spray.size = Length { value: 1.966, tens: false };
    s.water_edge.width = Length { value: 2.957, tens: false };
    s.start_end.start_length = Length { value: 19.43, tens: false };
    s.start_end.end_length = Length { value: 19.74, tens: false };
    s.dual.size = Length { value: 29.14, tens: false };
    s.dual.spray.size = Length { value: 2.044, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 97.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.tip.flow = 87.0;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.2925;
    s.texture.density = 44.0;
    s.texture.scale = 19.52;
    s.texture.brightness = 49.0;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.start_end.start_percent = 29.66;
    s.start_end.end_percent = 30.44;
    s.correction.stabilization = 5;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.26;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.1;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 81, 0], 197),
        &[(0.0, 0.0), (0.2325, 0.0), (0.7018, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1792, 1.0), (0.2788, 1.0), (0.4542, 0.5649), (0.5479, 0.0465), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [85, 0, 91, 0], 100), &[], &[(0.0, 1.0), (0.4936, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5104, 1.0), (0.8167, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5104, 1.0), (0.7854, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5092, 1.0), (0.7798, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5075, 1.0), (0.7779, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4856, 1.0), (0.7845, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.507, 1.0), (0.7796, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [45, 100, 64, 0], 195),
        &[(0.0, 1.0), (0.241, 0.8771), (0.6553, 0.0), (1.0, 0.0)],
        &[(0.0, 0.0), (0.3451, 0.0), (0.5563, 0.0623), (0.8494, 0.8377), (1.0, 1.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [61, 100, 69, 75], 308),
        &[(0.0, 0.0), (0.8548, 0.1214), (1.0, 1.0)],
        &[(0.0, 0.0), (0.6474, 0.3195), (1.0, 1.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8168, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.8181, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x70, [18, 61, 61, 100], 305),
        &[(0.0, 1.0), (0.1517, 0.8989), (0.4911, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.3606, 1.0), (0.5798, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.8156, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5087, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4922, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x93, random: 10.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::PENCIL_B];
    s.texture.paper = Some(paper::FINE_GRAIN);
    s.shown = vec![1000, 1020, 100, 110, 120, 40];
    s
}

fn sketch_charcoal() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 19.65, tens: false };
    s.ink.blur = Length { value: 5.053, tens: false };
    s.spray.size = Length { value: 1.969, tens: false };
    s.water_edge.width = Length { value: 0.2438, tens: true };
    s.start_end.start_length = Length { value: 4.896, tens: false };
    s.start_end.end_length = Length { value: 5.937, tens: false };
    s.dual.size = Length { value: 38.82, tens: false };
    s.dual.spray.size = Length { value: 1.965, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.jitter.per_dab = true;
    s.jitter.luminosity = -5.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 102.0;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.stroke.gap = Gap::from_code(1);
    s.stroke.interval = 10.13;
    s.texture.density = 100.0;
    s.texture.scale = 30.78;
    s.texture.rotation = 92.46;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 3.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.34;
    s.start_end.end = false;
    s.start_end.end_percent = 30.32;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.thickness = 102.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.density = 2.0;
    s.dual.spray.bias = 100.0;
    s.dual.stroke.interval = 9.869;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 24.66;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [49, 100, 0, 0], 342),
        &[(0.0, 0.0), (0.2651, 0.0), (0.7681, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2359, 0.8859), (0.2954, 0.4619), (0.5311, 0.0847), (0.7541, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.7889, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4922, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.779, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4903, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5118, 1.0), (0.8153, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5059, 1.0), (0.7896, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -51], 500),
        &[],
        &[(0.0, 1.0), (0.4947, 1.0), (0.7851, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8138, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x30, [89, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.2888, 0.963), (0.4487, 0.7014), (0.4982, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [30, 0, 0, 0], 308),
        &[(0.0, 0.0), (0.6176, 0.0), (0.6734, 1.0), (0.8708, 1.0), (1.0, 1.0)],
        &[
            (0.0, 0.0),
            (0.2061, 0.1593),
            (0.6273, 0.5701),
            (0.7585, 0.7949),
            (0.7675, 0.9597),
            (0.7719, 1.0),
            (1.0, 1.0),
        ],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4876, 1.0), (0.7853, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.7835, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0xB0, [10, 100, 0, 68], 346),
        &[(0.0, 1.0), (0.1273, 0.6358), (0.973, 0.4827), (0.9821, 0.4672), (0.9912, 0.0), (1.0, 0.2059)],
        &[(0.0, 1.0), (0.6637, 0.0), (0.7644, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x30, [0, 0, 0, 0], 256),
        &[(0.0, 0.0), (0.0093, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5079, 1.0), (0.7921, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [30, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0x1F0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.8162, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.9822, 0.0089), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5132, 1.0), (0.8209, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.8202, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4927, 1.0), (0.8199, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::CHARCOAL_A, tip::CHARCOAL_B];
    s.texture.paper = Some(paper::DRAWING);
    s.shown = vec![1000, 10, 100, 110, 120, 1910];
    s
}

fn sketch_crayon() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 29.38, tens: false };
    s.ink.blur = Length { value: 4.916, tens: false };
    s.spray.size = Length { value: 2.049, tens: false };
    s.water_edge.width = Length { value: 2.929, tens: false };
    s.start_end.start_length = Length { value: 20.35, tens: false };
    s.start_end.end_length = Length { value: 19.68, tens: false };
    s.dual.size = Length { value: 30.58, tens: false };
    s.dual.spray.size = Length { value: 2.045, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.paint_amount = 81.0;
    s.ink.paint_density = 100.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 10.0;
    s.jitter.saturation = -10.0;
    s.jitter.luminosity = -3.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 3.0;
    s.jitter.stroke_saturation = 3.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 79.0;
    s.tip.flow = 79.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.26;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 88.0;
    s.texture.invert = true;
    s.texture.scale = 79.19;
    s.texture.rotation = 97.72;
    s.texture.contrast = 8.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.start_end.start_percent = 30.34;
    s.start_end.end_percent = 30.82;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.16;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.75;
    s.size_effector =
        curves(eff(0xF0, 0x30, [30, 100, 0, 0], 410), &[], &[(0.0, 1.0), (0.2484, 0.027), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0xF0, 0x0, [0, 0, 0, 0], 100),
        &[(0.0, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5105, 1.0), (0.8095, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0xF0, 0x0, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4923, 1.0), (0.817, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5087, 1.0), (0.7873, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -36], 500),
        &[],
        &[(0.0, 1.0), (0.5138, 1.0), (0.8101, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -20], 500),
        &[],
        &[(0.0, 1.0), (0.5088, 1.0), (0.7858, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x0, [100, 100, 41, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5079, 1.0), (0.8088, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.7815, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(eff(0xF0, 0x0, [0, 100, 0, 79], 295), &[], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 0, 51, 13], 100),
        &[(0.0, 0.0), (0.2579, 0.084), (0.5389, 0.5602), (0.9784, 0.6994), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4894, 1.0), (0.7865, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4929, 1.0), (0.7864, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7831, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.7887, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4935, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4882, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4929, 1.0), (0.8126, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4894, 1.0), (0.822, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7889, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.8125, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.8166, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0xc3, random: 79.0 };
    s.tip.pictures = vec![tip::GOUACHE];
    s.texture.paper = Some(paper::COARSE);
    s.shown = vec![1000, 1020, 100, 110, 120];
    s
}

fn sketch_pastel() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 40.54, tens: false };
    s.ink.blur = Length { value: 5.141, tens: false };
    s.spray.size = Length { value: 2.024, tens: false };
    s.water_edge.width = Length { value: 3.066, tens: false };
    s.start_end.start_length = Length { value: 19.45, tens: false };
    s.start_end.end_length = Length { value: 20.55, tens: false };
    s.dual.size = Length { value: 30.85, tens: false };
    s.dual.spray.size = Length { value: 1.949, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 72.0;
    s.ink.paint_density = 49.0;
    s.ink.colour_stretch = 25.0;
    s.jitter.per_dab = true;
    s.jitter.saturation = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.hardness = 1.0;
    s.tip.thickness = 98.0;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.tip.flow = 49.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 10.15;
    s.stroke.darken_tips = true;
    s.texture.density = 61.0;
    s.texture.scale = 45.76;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.start_end.start_percent = 29.14;
    s.start_end.end_percent = 29.3;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 10.22;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.0;
    s.size_effector =
        curves(eff(0xF0, 0x30, [39, 100, 0, 0], 389), &[], &[(0.0, 1.0), (0.4916, 1.0), (0.816, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.8125, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [11, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4916, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.8108, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5102, 1.0), (0.8224, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5079, 1.0), (0.7913, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4855, 1.0), (0.7866, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4916, 1.0), (0.7856, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 78], 500), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.8129, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x10, [15, 0, 78, 89], 100), &[], &[(0.0, 1.0), (0.511, 1.0), (0.8098, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.8113, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.7915, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0xF0, 0x0, [51, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.5874, 0.2877), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4928, 1.0), (0.79, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5319, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.489, 1.0), (0.7799, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.788, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4915, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5123, 1.0), (0.8083, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.8085, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::COLOUR_PENCIL];
    s.texture.paper = Some(paper::COARSE);
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1020, 100, 110, 120];
    s
}

fn sketch_chalk() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 29.68, tens: false };
    s.ink.blur = Length { value: 4.925, tens: false };
    s.spray.size = Length { value: 1.949, tens: false };
    s.water_edge.width = Length { value: 2.927, tens: false };
    s.start_end.start_length = Length { value: 5.093, tens: false };
    s.start_end.end_length = Length { value: 6.083, tens: false };
    s.dual.size = Length { value: 30.78, tens: false };
    s.dual.spray.size = Length { value: 1.961, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 69.0;
    s.ink.paint_density = 100.0;
    s.jitter.per_dab = true;
    s.jitter.saturation = 5.0;
    s.jitter.luminosity = -10.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 82.0;
    s.tip.thickness = 51.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(1);
    s.stroke.interval = 10.17;
    s.texture.density = 82.0;
    s.texture.scale = 19.52;
    s.texture.rotation = 92.36;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.15;
    s.start_end.end = false;
    s.start_end.end_percent = 29.26;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 9.84;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.72;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [49, 100, 67, 92], 345),
        &[(0.0, 0.0), (0.1335, 0.6706), (0.7303, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2269, 0.8519), (0.2818, 0.4616), (0.5067, 0.0842), (0.7531, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x0, [61, 100, 88, 47], 692),
        &[],
        &[(0.0, 1.0), (0.7817, 1.0), (0.792, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [43, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.788, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4883, 1.0), (0.809, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -49], 500),
        &[],
        &[(0.0, 1.0), (0.4945, 1.0), (0.8201, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -49], 500),
        &[],
        &[(0.0, 1.0), (0.5053, 1.0), (0.814, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.7779, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x10, [72, 100, 0, 31], 561),
        &[],
        &[(0.0, 1.0), (0.289, 0.9582), (0.4274, 0.7231), (0.5029, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [49, 0, 81, 64], 295),
        &[(0.0, 0.0), (0.6106, 0.0), (0.6857, 1.0), (0.8935, 1.0), (1.0, 1.0)],
        &[(0.0, 0.0), (0.2061, 0.1658), (0.6273, 0.556), (0.7585, 0.76), (0.7675, 0.9693), (0.7719, 1.0), (1.0, 1.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4874, 1.0), (0.8231, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector = curves(
        eff(0x1F0, 0x0, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.7193, 1.0), (0.7237, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5128, 1.0), (0.7684, 0.0), (1.0, 0.0)],
        &[],
    );
    s.texture.density_effector =
        curves(eff(0x1F0, 0xB0, [30, 100, 71, 41], 355), &[(0.0, 1.0), (1.0, 0.0)], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.7908, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4889, 1.0), (0.8155, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5101, 1.0), (0.8127, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5096, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4903, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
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
    s.size = Length { value: 79.11, tens: false };
    s.ink.blur = Length { value: 2.455, tens: false };
    s.spray.size = Length { value: 14.81, tens: false };
    s.water_edge.width = Length { value: 1.977, tens: false };
    s.start_end.start_length = Length { value: 19.65, tens: false };
    s.start_end.end_length = Length { value: 20.3, tens: false };
    s.dual.size = Length { value: 29.47, tens: false };
    s.dual.spray.size = Length { value: 1.96, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 49.0;
    s.ink.fixed_blur = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.tip.flow = 61.0;
    s.spray.density = 1.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 10.16;
    s.texture.density = 69.0;
    s.texture.scale = 28.76;
    s.texture.mode = TextureMode::from_code(1);
    s.water_edge.on = true;
    s.water_edge.opacity = 5.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 22.62;
    s.start_end.end = false;
    s.start_end.end_percent = 30.55;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.892;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 101.2;
    s.size_effector = curves(
        eff(0xF0, 0x30, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3142, 0.7293), (1.0, 1.0)],
        &[(0.0, 1.0), (0.0899, 0.5211), (0.3715, 0.0711), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x50, [0, 100, 81, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5069, 1.0), (0.8199, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 100), &[], &[(0.0, 1.0), (0.5318, 1.0), (0.7512, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.7727, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4879, 1.0), (0.8201, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4905, 1.0), (0.8192, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5118, 1.0), (0.7797, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4894, 1.0), (0.8034, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4989, 1.0), (0.8061, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7084, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.8123, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7885, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4924, 1.0), (0.7911, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5061, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5064, 1.0), (0.7861, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4941, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.7865, 0.0), (1.0, 0.0)], &[]);
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.start_end.set_target(1001, true, 0.0);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204];
    s
}

fn brush_flat_watercolour() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 101.7, tens: false };
    s.ink.blur = Length { value: 4.905, tens: false };
    s.spray.size = Length { value: 2.039, tens: false };
    s.water_edge.width = Length { value: 2.043, tens: false };
    s.start_end.start_length = Length { value: 20.47, tens: false };
    s.start_end.end_length = Length { value: 19.7, tens: false };
    s.dual.size = Length { value: 30.76, tens: false };
    s.dual.spray.size = Length { value: 1.946, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 25.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 46.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.5141;
    s.texture.density = 60.0;
    s.texture.scale = 28.79;
    s.texture.mode = TextureMode::from_code(1);
    s.water_edge.on = true;
    s.water_edge.vivid = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.strength = 41.0;
    s.water_edge.vividness = 51.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.82;
    s.start_end.end = false;
    s.start_end.end_percent = 29.66;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 10.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 9.879;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 101.8;
    s.size_effector = curves(
        eff(0xF0, 0x10, [61, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.7189, 0.2668), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5157, 1.0), (0.7521, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x50, [30, 100, 69, 0], 500), &[], &[(0.0, 1.0), (0.493, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5179, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.7742, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4905, 1.0), (0.8209, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5053, 1.0), (0.7896, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.815, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.7857, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.768, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.7684, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.7839, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.8205, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5101, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7869, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.494, 1.0), (0.8231, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.512, 1.0), (0.8203, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7896, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.784, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.7842, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 185.3, sources: 0x23, random: 100.0 };
    s.tip.pictures = vec![tip::FLAT_BRISTLE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 30, 1060, 100, 110, 120, 1201, 1207, 1208, 1204];
    s
}

fn brush_soft_bloom() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 122.6, tens: false };
    s.ink.blur = Length { value: 5.139, tens: false };
    s.spray.size = Length { value: 29.19, tens: false };
    s.water_edge.width = Length { value: 1.963, tens: false };
    s.water_edge.blur = Length { value: 4.059, tens: false };
    s.start_end.start_length = Length { value: 19.72, tens: false };
    s.start_end.end_length = Length { value: 19.77, tens: false };
    s.dual.size = Length { value: 29.66, tens: false };
    s.dual.spray.size = Length { value: 1.967, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.tip.flow = 51.0;
    s.spray.density = 1.0;
    s.spray.bias = -100.0;
    s.stroke.interval = 15.42;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 82.0;
    s.texture.scale = 28.72;
    s.water_edge.on = true;
    s.water_edge.opacity = 25.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.85;
    s.start_end.end = false;
    s.start_end.end_percent = 29.27;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.15;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 101.2;
    s.size_effector = curves(
        eff(0xF0, 0x30, [71, 100, 0, 0], 296),
        &[(0.0, 0.0), (0.2422, 0.7541), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1236, 1.0), (0.2242, 0.7077), (0.3442, 0.2685), (0.6201, 0.0922), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1594, 0.5008), (0.876, 0.5213), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4927, 1.0), (0.7913, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.8139, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7833, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4936, 1.0), (0.8113, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.507, 1.0), (0.8171, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4894, 1.0), (0.792, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5076, 1.0), (0.8094, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4883, 1.0), (0.8136, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.7545, 0.1653), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4907, 1.0), (0.7895, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0xF0, 0x20, [51, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.3183, 1.0), (0.7918, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.8164, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.7817, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.814, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8161, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.505, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.8088, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 49.0 };
    s.tip.pictures = vec![tip::SOFT_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204, 1205];
    s
}

fn brush_wet_in_wet() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 29.4, tens: false };
    s.ink.blur = Length { value: 4.866, tens: false };
    s.spray.size = Length { value: 116.8, tens: false };
    s.water_edge.width = Length { value: 2.917, tens: false };
    s.start_end.start_length = Length { value: 20.39, tens: false };
    s.start_end.end_length = Length { value: 19.75, tens: false };
    s.dual.size = Length { value: 122.7, tens: false };
    s.dual.spray.size = Length { value: 73.99, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 72.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 102.0;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.spray.bias = -49.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.9487;
    s.stroke.continuous = true;
    s.texture.density = 55.0;
    s.texture.invert = true;
    s.texture.scale = 15.19;
    s.texture.rotation = 48.9;
    s.texture.brightness = 73.0;
    s.texture.contrast = -68.0;
    s.texture.mode = TextureMode::from_code(1);
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.56;
    s.start_end.end = false;
    s.start_end.end_percent = 30.8;
    s.correction.stabilization = 0;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(12);
    s.dual.size_linked = true;
    s.dual.tip.thickness = 102.0;
    s.dual.tip.flow = 30.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.density = 4.0;
    s.dual.spray.bias = -15.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 5.08;
    s.dual.stroke.continuous = true;
    s.dual.texture.density = 79.0;
    s.dual.texture.invert = true;
    s.dual.texture.scale = 24.67;
    s.dual.texture.brightness = -100.0;
    s.dual.texture.mode = TextureMode::from_code(1);
    s.dual.texture.per_dab = true;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.8122, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x10, [10, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.0741, 0.6006), (1.0, 0.429)],
        &[(0.0, 1.0), (0.5072, 1.0), (0.8134, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4886, 1.0), (0.8128, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5051, 1.0), (0.8103, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4924, 1.0), (0.8212, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4895, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4916, 1.0), (0.8164, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.8156, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0xF0, 0x0, [34, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.9722, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4879, 1.0), (0.7772, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x10, [82, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.4545, 0.9), (0.4636, 0.4991), (0.6, 0.065), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4909, 1.0), (0.8176, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 69], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.8212, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 82], 500),
        &[],
        &[(0.0, 1.0), (0.4872, 1.0), (0.7865, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4889, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.7858, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector = curves(
        eff(0xF0, 0x10, [79, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4926, 1.0), (0.7778, 0.0), (1.0, 0.0)],
        &[],
    );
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
    s.size = Length { value: 152.7, tens: false };
    s.ink.blur = Length { value: 5.079, tens: false };
    s.spray.size = Length { value: 20.35, tens: false };
    s.water_edge.width = Length { value: 0.9762, tens: false };
    s.start_end.start_length = Length { value: 1.0, tens: false };
    s.start_end.end_length = Length { value: 1.0, tens: false };
    s.dual.size = Length { value: 29.22, tens: false };
    s.dual.spray.size = Length { value: 2.026, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.tip.flow = 61.0;
    s.spray.density = 8.0;
    s.stroke.interval = 15.43;
    s.stroke.darken_tips = true;
    s.texture.density = 49.0;
    s.texture.scale = 41.14;
    s.texture.rotation = 97.61;
    s.texture.per_dab = true;
    s.water_edge.on = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.56;
    s.start_end.end = false;
    s.start_end.end_percent = 30.74;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.14;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.0;
    s.size_effector = curves(
        eff(0xF0, 0x90, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.5157, 0.4805), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5031, 1.0), (0.7791, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3221, 0.0), (0.7731, 0.2504), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4942, 1.0), (0.7912, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5076, 1.0), (0.7885, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8235, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5065, 1.0), (0.7904, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5083, 1.0), (0.8128, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5138, 1.0), (0.8112, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.82, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0x90, [71, 100, 0, 51], 500),
        &[(0.0, 0.0), (0.1477, 0.8269), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4864, 1.0), (0.8231, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0xF0, 0x90, [82, 100, 0, 91], 500),
        &[(0.0, 0.0), (0.8012, 0.1338), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5147, 1.0), (0.8116, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [51, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5144, 1.0), (0.7822, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = curves(
        eff(0xF0, 0x10, [41, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4902, 1.0), (0.7901, 0.0), (1.0, 0.0)],
        &[],
    );
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.8211, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7856, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4941, 1.0), (0.8225, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5101, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x93, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x201, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 30, 100, 110, 120, 1201, 1202, 1203, 1204];
    s
}

fn brush_splatter_wash() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 296.3, tens: false };
    s.ink.blur = Length { value: 5.083, tens: false };
    s.spray.size = Length { value: 329.9, tens: false };
    s.water_edge.width = Length { value: 2.966, tens: false };
    s.start_end.start_length = Length { value: 20.45, tens: false };
    s.start_end.end_length = Length { value: 20.4, tens: false };
    s.dual.size = Length { value: 197.1, tens: false };
    s.dual.spray.size = Length { value: 195.5, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 49.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 103.0;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.tip.flip_vertical = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 1.0;
    s.stroke.gap = Gap::from_code(1);
    s.stroke.interval = 9.387;
    s.stroke.continuous = true;
    s.stroke.repeat = Repeat::from_code(1);
    s.texture.density = 15.0;
    s.texture.invert = true;
    s.texture.emphasize = true;
    s.texture.scale = 98.17;
    s.texture.contrast = -68.0;
    s.texture.mode = TextureMode::from_code(9);
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.62;
    s.start_end.end = false;
    s.start_end.end_percent = 29.37;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(4);
    s.dual.size_linked = true;
    s.dual.tip.thickness = 102.0;
    s.dual.tip.flip_horizontal = Flip::from_code(2);
    s.dual.tip.flip_vertical = Flip::from_code(2);
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = -100.0;
    s.dual.stroke.gap = Gap::from_code(1);
    s.dual.stroke.interval = 35.97;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 101.3;
    s.size_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.816, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x90, [41, 100, 0, 49], 500),
        &[],
        &[(0.0, 1.0), (0.4909, 1.0), (0.8131, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4903, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.8214, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.7882, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4914, 1.0), (0.7821, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4929, 1.0), (0.7802, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5138, 1.0), (0.7865, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.7792, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0x10, [61, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5077, 1.0), (0.7899, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [30, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7858, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.7806, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.8128, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.8207, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.8219, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7861, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5107, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::SPLASH_A, tip::SPLASH_B, tip::SPLASH_C, tip::SPLASH_D];
    s.dual.tip.pictures = vec![tip::SPLASH_E];
    s.texture.paper = Some(paper::SAND);
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1130, 1131, 1136, 1133, 1135, 1042, 1043];
    s
}

fn brush_water_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 118.6, tens: false };
    s.ink.blur = Length { value: 4.92, tens: false };
    s.spray.size = Length { value: 20.56, tens: false };
    s.water_edge.width = Length { value: 1.954, tens: false };
    s.start_end.start_length = Length { value: 20.45, tens: false };
    s.start_end.end_length = Length { value: 19.66, tens: false };
    s.dual.size = Length { value: 30.5, tens: false };
    s.dual.spray.size = Length { value: 1.975, tens: false };
    s.ink.opacity = 77.0;
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.tip.flow = 69.0;
    s.spray.density = 1.0;
    s.stroke.interval = 15.35;
    s.stroke.continuous = true;
    s.stroke.darken_tips = true;
    s.texture.density = 68.0;
    s.texture.invert = true;
    s.texture.scale = 28.52;
    s.water_edge.opacity = 5.0;
    s.water_edge.darkness = 69.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.35;
    s.start_end.end = false;
    s.start_end.end_percent = 30.79;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.815;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.26;
    s.size_effector = curves(
        eff(0xF0, 0xB0, [72, 100, 0, 69], 307),
        &[(0.0, 0.0), (0.2508, 0.7316), (1.0, 1.0)],
        &[(0.0, 1.0), (0.2207, 1.0), (0.3624, 0.7812), (0.4079, 0.5052), (0.5166, 0.1114), (0.7841, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1789, 0.4994), (0.8326, 0.5036), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5124, 1.0), (0.7913, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5107, 1.0), (0.7786, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5092, 1.0), (0.7854, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5074, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4881, 1.0), (0.8153, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4899, 1.0), (0.7857, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5061, 1.0), (0.7843, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.8208, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [100, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1415, 0.9617), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5113, 1.0), (0.79, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [51, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5104, 1.0), (0.8149, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.505, 1.0), (0.7836, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.51, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5052, 1.0), (0.7892, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.7874, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5063, 1.0), (0.7835, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 51.0 };
    s.tip.pictures = vec![tip::SOFT_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 1043, 100, 110, 120];
    s
}

fn brush_brush_pen() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 68.85, tens: false };
    s.ink.blur = Length { value: 4.918, tens: false };
    s.spray.size = Length { value: 2.042, tens: false };
    s.water_edge.width = Length { value: 2.931, tens: false };
    s.start_end.start_length = Length { value: 20.26, tens: false };
    s.start_end.end_length = Length { value: 20.34, tens: false };
    s.dual.size = Length { value: 71.57, tens: false };
    s.dual.spray.size = Length { value: 1.977, tens: false };
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 1.97;
    s.stroke.continuous = true;
    s.stroke.adjust_velocity = false;
    s.texture.density = 100.0;
    s.texture.invert = true;
    s.texture.scale = 25.53;
    s.texture.rotation = 102.7;
    s.texture.brightness = 51.0;
    s.texture.contrast = -51.0;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 1.781;
    s.start_end.end = false;
    s.start_end.end_percent = 30.48;
    s.correction.stabilization = 15;
    s.correction.mode = StabilizationMode::from_code(0);
    s.correction.taper = 10.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(11);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.thickness = 97.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 9.805;
    s.dual.stroke.ribbon = true;
    s.dual.stroke.repeat = Repeat::from_code(3);
    s.dual.texture.density = 38.0;
    s.dual.texture.invert = true;
    s.dual.texture.scale = 24.29;
    s.dual.texture.brightness = 51.0;
    s.dual.texture.contrast = -51.0;
    s.dual.texture.mode = TextureMode::from_code(6);
    s.dual.texture.per_dab = true;
    s.size_effector = curves(
        eff(0x1F0, 0x50, [0, 0, 61, 92], 100),
        &[(0.0, 0.0), (0.1423, 0.0), (0.2935, 0.0714), (1.0, 1.0)],
        &[(0.0, 1.0), (0.492, 1.0), (0.8167, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5061, 1.0), (0.7896, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.7833, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4862, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4934, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5142, 1.0), (0.7849, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.494, 1.0), (0.823, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4904, 1.0), (0.821, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.7891, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.7809, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x50, [51, 0, 76, 0], 100),
        &[(0.0, 0.0), (0.168, 0.0), (0.3321, 0.0), (0.4624, 0.3225), (0.7076, 0.7921), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5128, 1.0), (0.7896, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.8164, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.7863, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x50, [53, 0, 48, 0], 100),
        &[(0.0, 1.0), (0.2399, 1.0), (0.6108, 0.1122), (0.6208, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.489, 1.0), (0.788, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(
        eff(0xF0, 0x10, [0, 100, 36, 0], 500),
        &[(0.0, 0.0), (0.4985, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4856, 1.0), (0.8235, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector = curves(
        eff(0xF0, 0x50, [0, 100, 33, 0], 500),
        &[
            (0.0, 0.6263),
            (0.2208, 0.5354),
            (0.4126, 0.3828),
            (0.5306, 0.2801),
            (0.687, 0.0442),
            (0.7957, 0.0),
            (1.0, 0.0),
        ],
        &[(0.0, 1.0), (0.5081, 1.0), (0.783, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5108, 1.0), (0.7882, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.8225, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x23, random: 0.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 98.02, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::BRUSH_PEN_A, tip::BRUSH_PEN_B];
    s.dual.tip.pictures = vec![tip::BRUSH_PEN_B];
    s.texture.paper = Some(paper::CLOUD_A);
    s.dual.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 1020, 40, 50];
    s
}

fn brush_dry_brush_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 58.95, tens: false };
    s.ink.blur = Length { value: 4.937, tens: false };
    s.spray.size = Length { value: 2.049, tens: false };
    s.water_edge.width = Length { value: 3.067, tens: false };
    s.start_end.start_length = Length { value: 20.37, tens: false };
    s.start_end.end_length = Length { value: 20.51, tens: false };
    s.dual.size = Length { value: 29.26, tens: false };
    s.dual.spray.size = Length { value: 1.97, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(3);
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.9876;
    s.stroke.continuous = true;
    s.texture.density = 51.0;
    s.texture.invert = true;
    s.texture.scale = 109.0;
    s.texture.rotation = 60.63;
    s.texture.contrast = 30.0;
    s.texture.mode = TextureMode::from_code(2);
    s.texture.per_dab = true;
    s.water_edge.opacity = 5.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.47;
    s.start_end.end = false;
    s.start_end.end_percent = 29.43;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 0.9864;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.99;
    s.size_effector = curves(
        eff(0xF0, 0xD0, [5, 100, 40, 90], 500),
        &[(0.0, 0.0), (0.752, 0.2422), (1.0, 1.0)],
        &[(0.0, 1.0), (0.3815, 0.9669), (0.9072, 0.1749), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 78, 0], 500), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8086, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5085, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.7846, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5053, 1.0), (0.7842, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5113, 1.0), (0.8107, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x50, [0, 100, 68, 0], 500),
        &[(0.0, 0.0), (0.2335, 0.7419), (0.5158, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5062, 1.0), (0.781, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.7912, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0xF0, 0x50, [34, 100, 92, 0], 500),
        &[(0.0, 1.0), (0.1793, 0.2299), (0.5386, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5063, 1.0), (0.8219, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4883, 1.0), (0.7869, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5094, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.8188, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5118, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.511, 1.0), (0.7873, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x1, random: 0.0 };
    s.tip.pictures = vec![tip::DRY_STREAK];
    s.texture.paper = Some(paper::CLOUD_B);
    s.shown = vec![1000, 10, 30, 1020];
    s
}

fn brush_wash_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 101.1, tens: false };
    s.ink.blur = Length { value: 5.071, tens: false };
    s.spray.size = Length { value: 1.967, tens: false };
    s.water_edge.width = Length { value: 2.942, tens: false };
    s.start_end.start_length = Length { value: 19.71, tens: false };
    s.start_end.end_length = Length { value: 19.7, tens: false };
    s.dual.size = Length { value: 30.3, tens: false };
    s.dual.spray.size = Length { value: 1.969, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(0, 2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(3);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 97.0;
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 0.948;
    s.stroke.continuous = true;
    s.texture.density = 66.0;
    s.texture.invert = true;
    s.texture.scale = 24.35;
    s.texture.rotation = 101.3;
    s.texture.brightness = 51.0;
    s.texture.contrast = -49.0;
    s.texture.mode = TextureMode::from_code(7);
    s.water_edge.opacity = 5.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.64;
    s.start_end.end = false;
    s.start_end.end_percent = 30.87;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 9.778;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.7;
    s.size_effector = curves(
        eff(0xF0, 0xD0, [5, 100, 92, 61], 500),
        &[(0.0, 0.0), (0.2328, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4883, 1.0), (0.8082, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0xD0, [10, 100, 78, 81], 500),
        &[(0.0, 0.0), (0.1064, 0.1969), (0.862, 0.2614), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5053, 1.0), (0.7788, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8174, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.494, 1.0), (0.7792, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.506, 1.0), (0.782, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5064, 1.0), (0.813, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.8209, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.7837, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.8159, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4877, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.8096, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.8153, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4913, 1.0), (0.7798, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x1, random: 0.0 };
    s.tip.pictures = vec![tip::INK_SHADE];
    s.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 30, 1020];
    s
}

fn brush_bleeding_ink() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.83, tens: false };
    s.ink.blur = Length { value: 5.076, tens: false };
    s.spray.size = Length { value: 113.4, tens: false };
    s.water_edge.width = Length { value: 2.933, tens: false };
    s.start_end.start_length = Length { value: 19.72, tens: false };
    s.start_end.end_length = Length { value: 19.26, tens: false };
    s.dual.size = Length { value: 81.71, tens: false };
    s.dual.spray.size = Length { value: 44.44, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 8.0;
    s.spray.bias = -51.0;
    s.stroke.interval = 0.9552;
    s.stroke.continuous = true;
    s.texture.density = 72.0;
    s.texture.invert = true;
    s.texture.scale = 25.27;
    s.texture.rotation = 102.6;
    s.texture.brightness = 69.0;
    s.texture.contrast = -71.0;
    s.texture.mode = TextureMode::from_code(1);
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.27;
    s.start_end.end = false;
    s.start_end.end_percent = 0.1012;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(12);
    s.dual.size_linked = true;
    s.dual.tip.thickness = 202.0;
    s.dual.tip.flow = 20.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = 51.0;
    s.dual.stroke.gap = Gap::from_code(3);
    s.dual.stroke.interval = 0.9775;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.51;
    s.size_effector = curves(
        eff(0xF0, 0x50, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0797, 0.0), (0.2592, 1.0), (0.5262, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5125, 1.0), (0.8211, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.2326), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5083, 1.0), (0.7885, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5145, 1.0), (0.812, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5074, 1.0), (0.8171, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4854, 1.0), (0.7858, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5107, 1.0), (0.8153, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.816, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.2312, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4934, 1.0), (0.7875, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (1.0, 0.9637)],
        &[(0.0, 1.0), (0.5087, 1.0), (0.8159, 0.0), (1.0, 0.0)],
        &[],
    );
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.7796, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5074, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector = curves(
        eff(0xF0, 0x10, [51, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5077, 1.0), (0.7871, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x41, random: 0.0 };
    s.tip.pictures = vec![tip::INK_BLOT];
    s.dual.tip.pictures = vec![tip::BLEED_HALO];
    s.texture.paper = Some(paper::CLOUD_A);
    s.shown = vec![1000, 10, 30, 51133, 51135];
    s
}

fn brush_round_blending_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 51.13, tens: false };
    s.ink.blur = Length { value: 4.885, tens: false };
    s.spray.size = Length { value: 2.02, tens: false };
    s.water_edge.width = Length { value: 6.242, tens: false };
    s.start_end.start_length = Length { value: 20.31, tens: false };
    s.start_end.end_length = Length { value: 19.49, tens: false };
    s.dual.size = Length { value: 30.87, tens: false };
    s.dual.spray.size = Length { value: 1.974, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 81.0;
    s.ink.paint_density = 49.0;
    s.ink.colour_stretch = 100.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 9.826;
    s.stroke.continuous = true;
    s.texture.density = 51.0;
    s.texture.scale = 101.1;
    s.start_end.start = false;
    s.start_end.start_percent = 30.33;
    s.start_end.end = false;
    s.start_end.end_percent = 30.37;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.13;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.81;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [20, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.8174, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.5117, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5107, 1.0), (0.7786, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [90, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.5123, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5127, 1.0), (0.7916, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.513, 1.0), (0.8159, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5057, 1.0), (0.8198, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4916, 1.0), (0.8221, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5095, 1.0), (0.7893, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.818, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4926, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.6238, 0.0093), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4891, 1.0), (0.8161, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.8123, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5094, 1.0), (0.7821, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4873, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.486, 1.0), (0.7802, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.7774, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7844, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.8219, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5096, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 1081, 1083, 1085, 1030, 1020, 40];
    s
}

fn brush_gouache() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 78.67, tens: false };
    s.ink.blur = Length { value: 0.3045, tens: true };
    s.spray.size = Length { value: 1.948, tens: false };
    s.water_edge.width = Length { value: 0.1946, tens: true };
    s.start_end.start_length = Length { value: 20.24, tens: false };
    s.start_end.end_length = Length { value: 20.51, tens: false };
    s.dual.size = Length { value: 30.77, tens: false };
    s.dual.spray.size = Length { value: 1.972, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 78.0;
    s.ink.paint_density = 59.0;
    s.ink.colour_stretch = 15.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.tip.flow = 73.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 3.056;
    s.texture.density = 100.0;
    s.texture.scale = 28.58;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.water_edge.opacity = 14.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.33;
    s.start_end.end = false;
    s.start_end.end_percent = 29.15;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 10.15;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.3;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.305, 0.2112), (0.5639, 0.8264), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5103, 1.0), (0.7824, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.8664, 0.1167), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4938, 1.0), (0.7838, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.432, 0.1602), (0.5399, 0.8403), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4929, 1.0), (0.7825, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5074, 1.0), (0.8193, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5109, 1.0), (0.8197, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4873, 1.0), (0.8096, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.7914, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [20, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.1784, 0.3558), (0.9009, 0.6303), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5073, 1.0), (0.7911, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.817, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5092, 1.0), (0.8101, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4941, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.8116, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.8179, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5118, 1.0), (0.7891, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.493, 1.0), (0.8229, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.8089, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 44.15, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::GOUACHE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1081, 1083, 1085, 100, 110, 120];
    s
}

fn brush_dry_brush_gouache() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 77.91, tens: false };
    s.ink.blur = Length { value: 0.2951, tens: true };
    s.spray.size = Length { value: 9.811, tens: false };
    s.water_edge.width = Length { value: 0.204, tens: true };
    s.start_end.start_length = Length { value: 19.53, tens: false };
    s.start_end.end_length = Length { value: 20.41, tens: false };
    s.dual.size = Length { value: 29.31, tens: false };
    s.dual.spray.size = Length { value: 2.025, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 92.0;
    s.ink.paint_density = 78.0;
    s.ink.colour_stretch = 0.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.tip.flow = 49.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 5.132;
    s.texture.density = 100.0;
    s.texture.scale = 28.33;
    s.texture.mode = TextureMode::from_code(4);
    s.texture.per_dab = true;
    s.water_edge.opacity = 14.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.27;
    s.start_end.end = false;
    s.start_end.end_percent = 29.42;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.18;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.4;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [30, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3948, 0.1469), (0.586, 0.8317), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4859, 1.0), (0.7778, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4857, 1.0), (0.8162, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.9675, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4925, 1.0), (0.7804, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [49, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.9768, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.492, 1.0), (0.7908, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5063, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5137, 1.0), (0.7904, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4863, 1.0), (0.814, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4898, 1.0), (0.815, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4932, 1.0), (0.7902, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x80, [0, 100, 0, 20], 500),
        &[],
        &[(0.0, 1.0), (0.5096, 1.0), (0.8096, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.257, 0.7497), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5147, 1.0), (0.8081, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 78], 100), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.7776, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8111, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4857, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.8094, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.492, 1.0), (0.8098, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7896, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.7829, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 44.0, sources: 0x93, random: 100.0 };
    s.spray.direction = Direction { angle: 45.81, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 10, 1081, 1083, 1085, 100, 110, 120];
    s
}

fn brush_fine_gouache_brush() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 19.68, tens: false };
    s.ink.blur = Length { value: 4.923, tens: false };
    s.spray.size = Length { value: 4.941, tens: false };
    s.water_edge.width = Length { value: 0.988, tens: false };
    s.start_end.start_length = Length { value: 20.54, tens: false };
    s.start_end.end_length = Length { value: 7.17, tens: false };
    s.dual.size = Length { value: 29.12, tens: false };
    s.dual.spray.size = Length { value: 1.944, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 100.0;
    s.ink.paint_density = 56.0;
    s.ink.colour_stretch = 71.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.9713;
    s.texture.density = 84.0;
    s.texture.scale = 24.46;
    s.texture.mode = TextureMode::from_code(3);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.3;
    s.start_end.end = false;
    s.start_end.end_percent = 30.7;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.15;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.3;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4874, 1.0), (0.7859, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.815, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0092, 0.7339), (0.9668, 0.4929), (1.0, 1.0)],
        &[(0.0, 1.0), (0.507, 1.0), (0.811, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0094, 0.0), (0.0177, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4868, 1.0), (0.79, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4937, 1.0), (0.7769, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5136, 1.0), (0.7841, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5084, 1.0), (0.7776, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4855, 1.0), (0.8139, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5121, 1.0), (0.8193, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0093, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5054, 1.0), (0.8214, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.511, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.488, 1.0), (0.8102, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 30, 0], 500),
        &[(0.0, 1.0), (0.9716, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5092, 1.0), (0.8207, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7798, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.8161, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.8101, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.7903, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 64.63, sources: 0x3, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::FINE_BRISTLE];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1081, 1083, 1085, 100, 110, 120, 40, 41];
    s
}

fn brush_oil_paint() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 78.6, tens: false };
    s.ink.blur = Length { value: 5.065, tens: false };
    s.spray.size = Length { value: 5.088, tens: false };
    s.water_edge.width = Length { value: 1.022, tens: false };
    s.start_end.start_length = Length { value: 20.54, tens: false };
    s.start_end.end_length = Length { value: 6.88, tens: false };
    s.dual.size = Length { value: 30.48, tens: false };
    s.dual.spray.size = Length { value: 1.956, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.paint_amount = 61.0;
    s.ink.paint_density = 80.0;
    s.ink.colour_stretch = 89.0;
    s.jitter.hue = 3.0;
    s.jitter.saturation = 49.0;
    s.jitter.luminosity = 16.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 4.0;
    s.jitter.stroke_saturation = 1.0;
    s.jitter.stroke_luminosity = 1.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(3);
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 0.9869;
    s.texture.density = 12.0;
    s.texture.emphasize = true;
    s.texture.scale = 25.55;
    s.texture.contrast = -16.0;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.38;
    s.start_end.end = false;
    s.start_end.end_percent = 29.46;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.26;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.13;
    s.size_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.007, 0.3901), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4898, 1.0), (0.812, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8097, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0069, 0.8926), (0.9819, 0.6005), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5112, 1.0), (0.8131, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0093, 0.0), (0.0179, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4882, 1.0), (0.7836, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.487, 1.0), (0.8159, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4885, 1.0), (0.7785, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4895, 1.0), (0.7817, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x50, [10, 100, 60, 0], 500),
        &[(0.0, 0.0), (0.0211, 0.401), (0.7679, 0.5275), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5063, 1.0), (0.7899, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0089, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5087, 1.0), (0.8153, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4883, 1.0), (0.8122, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7847, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x10, [15, 100, 12, 0], 500),
        &[(0.0, 1.0), (0.6174, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4925, 1.0), (0.7847, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.7864, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.493, 1.0), (0.7849, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4932, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4926, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 112.1, sources: 0x13, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::OIL_A];
    s.texture.paper = Some(paper::CANVAS);
    s.shown = vec![1000, 10, 1081, 1083, 1085, 1270, 100, 110, 120];
    s
}

fn brush_impasto_oil() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 61.36, tens: false };
    s.ink.blur = Length { value: 4.899, tens: false };
    s.spray.size = Length { value: 5.055, tens: false };
    s.water_edge.width = Length { value: 3.057, tens: false };
    s.start_end.start_length = Length { value: 20.38, tens: false };
    s.start_end.end_length = Length { value: 20.2, tens: false };
    s.dual.size = Length { value: 58.9, tens: false };
    s.dual.spray.size = Length { value: 4.864, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 2);
    s.ink.perceptual = true;
    s.ink.paint_amount = 84.0;
    s.ink.paint_density = 49.0;
    s.ink.colour_stretch = 59.0;
    s.jitter.per_dab = true;
    s.jitter.luminosity = -3.0;
    s.jitter.per_stroke = true;
    s.jitter.stroke_hue = 3.0;
    s.jitter.stroke_saturation = 1.0;
    s.jitter.target = JitterTarget::from_code(0);
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 60.0;
    s.tip.flow = 83.0;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 1.974;
    s.stroke.continuous = true;
    s.texture.density = 51.0;
    s.texture.scale = 24.41;
    s.texture.contrast = -30.0;
    s.texture.mode = TextureMode::from_code(7);
    s.texture.per_dab = true;
    s.water_edge.opacity = 25.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.17;
    s.start_end.end = false;
    s.start_end.end_percent = 29.47;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.apply_rgb = true;
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(1);
    s.dual.tip.thickness = 59.0;
    s.dual.tip.flow = 79.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.density = 8.0;
    s.dual.stroke.gap = Gap::from_code(0);
    s.dual.stroke.interval = 2.926;
    s.dual.texture.density = 34.0;
    s.dual.texture.emphasize = true;
    s.dual.texture.scale = 25.58;
    s.dual.texture.brightness = 34.0;
    s.dual.texture.contrast = -30.0;
    s.dual.texture.mode = TextureMode::from_code(1);
    s.dual.texture.per_dab = true;
    s.size_effector = curves(eff(0x1F0, 0x30, [30, 100, 0, 0], 148), &[], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.2224, 0.0), (0.7285, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4919, 1.0), (0.8067, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x0, [29, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0089, 0.0), (0.0184, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5071, 1.0), (0.8098, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.512, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4875, 1.0), (0.7803, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4939, 1.0), (0.8153, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5095, 1.0), (0.8105, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.7919, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0x1F0, 0x50, [49, 100, 49, 0], 500),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5072, 1.0), (0.7782, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [15, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.2393, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5069, 1.0), (0.7793, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4913, 1.0), (0.8177, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.7835, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.7768, 0.5836), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4939, 1.0), (0.8154, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.size_effector = curves(eff(0xF0, 0x30, [30, 100, 0, 0], 147), &[], &[(0.0, 1.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector = curves(
        eff(0x1F0, 0x50, [51, 100, 51, 0], 500),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5118, 1.0), (0.8081, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [20, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.4158, 0.0), (0.5113, 0.6168), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4917, 1.0), (0.7808, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5056, 1.0), (0.7896, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4896, 1.0), (0.8143, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector = curves(
        eff(0x1F0, 0x0, [0, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.3342, 0.8925), (0.6564, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4877, 1.0), (0.7909, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.texture.density_effector = curves(
        eff(0x1F0, 0x10, [40, 100, 0, 0], 500),
        &[(0.0, 1.0), (0.0088, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5084, 1.0), (0.8096, 0.0), (1.0, 0.0)],
        &[],
    );
    s.tip.direction = Direction { angle: 71.66, sources: 0x23, random: 3.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 157.1, sources: 0xa3, random: 5.0 };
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
    s.size = Length { value: 80.91, tens: false };
    s.ink.blur = Length { value: 4.878, tens: false };
    s.spray.size = Length { value: 30.53, tens: false };
    s.water_edge.width = Length { value: 0.9804, tens: false };
    s.water_edge.blur = Length { value: 4.115, tens: false };
    s.start_end.start_length = Length { value: 20.48, tens: false };
    s.start_end.end_length = Length { value: 19.5, tens: false };
    s.dual.size = Length { value: 29.63, tens: false };
    s.dual.spray.size = Length { value: 2.021, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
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
    s.stroke.interval = 10.22;
    s.texture.density = 49.0;
    s.texture.scale = 101.5;
    s.water_edge.opacity = 15.0;
    s.water_edge.darkness = 20.0;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.23;
    s.start_end.end = false;
    s.start_end.end_percent = 29.53;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.post_strength = 6.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 9.761;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.61;
    s.size_effector = curves(
        eff(0xF0, 0x90, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.0045, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4891, 1.0), (0.7847, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.7809, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.8232, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x90, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5088, 1.0), (0.8168, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x90, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.512, 1.0), (0.8111, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5099, 1.0), (0.8085, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.815, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0xA0, [0, 100, 0, 69], 203), &[], &[(0.0, 1.0), (0.3642, 1.0), (0.772, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [49, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4882, 1.0), (0.7917, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [49, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5083, 1.0), (0.8177, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.512, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.7837, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4927, 1.0), (0.8206, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.8178, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4924, 1.0), (0.7909, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 46.26, sources: 0x83, random: 25.0 };
    s.spray.direction = Direction { angle: 92.54, sources: 0x41, random: 100.0 };
    s.tip.pictures = vec![tip::STIPPLE];
    s.shown = vec![1000, 1081, 1083, 1085, 1102, 1103, 1105, 1107, 1050, 1131, 1136, 1133];
    s
}

fn brush_gouache_mixer() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 81.18, tens: false };
    s.ink.blur = Length { value: 4.853, tens: false };
    s.spray.size = Length { value: 15.38, tens: false };
    s.water_edge.width = Length { value: 1.941, tens: false };
    s.start_end.start_length = Length { value: 19.69, tens: false };
    s.start_end.end_length = Length { value: 20.53, tens: false };
    s.dual.size = Length { value: 29.42, tens: false };
    s.dual.spray.size = Length { value: 1.98, tens: false };
    s.ink.blend = BlendMode::from_code(2);
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 20.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.tip.flow = 49.0;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.interval = 20.45;
    s.texture.density = 20.0;
    s.texture.invert = true;
    s.texture.emphasize = true;
    s.texture.scale = 27.37;
    s.water_edge.opacity = 25.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.7;
    s.start_end.end = false;
    s.start_end.end_percent = 30.86;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 10.25;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.69;
    s.size_effector = curves(
        eff(0x1F0, 0x0, [51, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4893, 1.0), (0.7897, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x0, [100, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4874, 1.0), (0.7804, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5087, 1.0), (0.821, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4855, 1.0), (0.7828, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5074, 1.0), (0.8173, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4882, 1.0), (0.7861, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5123, 1.0), (0.8205, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4924, 1.0), (0.7818, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.8168, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.9765, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4928, 1.0), (0.7787, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector = curves(
        eff(0x1F0, 0x0, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.9784, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4855, 1.0), (0.823, 0.0), (1.0, 0.0)],
        &[],
    );
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.8172, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4945, 1.0), (0.7777, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7902, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.8126, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4882, 1.0), (0.7803, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 49.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::BLENDER_BLOT];
    s.texture.paper = Some(paper::WATERCOLOUR);
    s.shown = vec![1000, 1085, 100, 110, 120];
    s
}

fn brush_load_and_spread() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 41.05, tens: false };
    s.ink.blur = Length { value: 5.116, tens: false };
    s.spray.size = Length { value: 2.026, tens: false };
    s.water_edge.width = Length { value: 3.078, tens: false };
    s.start_end.start_length = Length { value: 19.47, tens: false };
    s.start_end.end_length = Length { value: 20.57, tens: false };
    s.dual.size = Length { value: 30.31, tens: false };
    s.dual.spray.size = Length { value: 1.973, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 82.0;
    s.ink.paint_density = 100.0;
    s.ink.colour_stretch = 51.0;
    s.tip.hardness = 39.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.tip.flow = 78.0;
    s.stroke.interval = 9.861;
    s.texture.density = 51.0;
    s.texture.scale = 101.9;
    s.start_end.start_percent = 29.48;
    s.start_end.end_percent = 30.6;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 10.22;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.2;
    s.size_effector = curves(
        eff(0x1F0, 0x20, [0, 100, 0, 0], 295),
        &[],
        &[(0.0, 1.0), (0.3293, 1.0), (0.6526, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7829, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3709, 0.0), (0.556, 0.0), (0.6644, 0.7106), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4936, 1.0), (0.8224, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_density_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3381, 0.0), (0.4853, 0.0093), (0.7197, 0.7468), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4879, 1.0), (0.8125, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5145, 1.0), (0.7828, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5121, 1.0), (0.7773, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5073, 1.0), (0.8115, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.7791, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4874, 1.0), (0.8129, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [41, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.7786, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4877, 1.0), (0.8216, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.8189, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.8128, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.822, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8119, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1081, 1083, 1085, 1091, 1092, 1030, 1020];
    s
}

fn eraser_hard() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 29.67, tens: false };
    s.ink.blur = Length { value: 4.934, tens: false };
    s.spray.size = Length { value: 1.957, tens: false };
    s.water_edge.width = Length { value: 3.035, tens: false };
    s.start_end.start_length = Length { value: 19.77, tens: false };
    s.start_end.end_length = Length { value: 19.67, tens: false };
    s.dual.size = Length { value: 30.4, tens: false };
    s.dual.spray.size = Length { value: 1.964, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.stroke.interval = 9.785;
    s.texture.density = 49.0;
    s.texture.scale = 101.0;
    s.start_end.start_percent = 30.44;
    s.start_end.end_percent = 30.45;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.839;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.76;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.513, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.7784, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5052, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.787, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5102, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5108, 1.0), (0.7814, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4937, 1.0), (0.8206, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5065, 1.0), (0.7847, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.7854, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.8138, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5147, 1.0), (0.8123, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4906, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.7889, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.8206, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.8096, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5076, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.7816, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 20, 1030, 1020, 1210, 40];
    s
}

fn eraser_soft() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 50.7, tens: false };
    s.ink.blur = Length { value: 5.142, tens: false };
    s.spray.size = Length { value: 10.17, tens: false };
    s.water_edge.width = Length { value: 2.955, tens: false };
    s.start_end.start_length = Length { value: 20.41, tens: false };
    s.start_end.end_length = Length { value: 20.41, tens: false };
    s.dual.size = Length { value: 29.16, tens: false };
    s.dual.spray.size = Length { value: 1.946, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.interval = 9.787;
    s.texture.density = 49.0;
    s.texture.scale = 97.64;
    s.start_end.start_percent = 29.18;
    s.start_end.end_percent = 30.53;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 9.719;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.8127, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.513, 1.0), (0.7897, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.487, 1.0), (0.8126, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.493, 1.0), (0.8184, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5115, 1.0), (0.7769, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.7771, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.782, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.7849, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.8116, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7908, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 1030, 1020, 1210, 40];
    s
}

fn eraser_kneaded() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 51.02, tens: false };
    s.ink.blur = Length { value: 10.19, tens: true };
    s.spray.size = Length { value: 10.11, tens: false };
    s.water_edge.width = Length { value: 0.9716, tens: false };
    s.water_edge.blur = Length { value: 3.93, tens: false };
    s.start_end.start_length = Length { value: 20.58, tens: false };
    s.start_end.end_length = Length { value: 20.38, tens: false };
    s.dual.size = Length { value: 29.6, tens: false };
    s.dual.spray.size = Length { value: 1.971, tens: false };
    s.ink.opacity = 92.0;
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 0.0;
    s.ink.fixed_blur = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.tip.flow = 73.0;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 9.749;
    s.texture.density = 81.0;
    s.texture.invert = true;
    s.texture.scale = 73.07;
    s.texture.mode = TextureMode::from_code(1);
    s.texture.per_dab = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.darkness = 20.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 29.61;
    s.start_end.end = false;
    s.start_end.end_percent = 30.46;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 9.778;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.24;
    s.size_effector = curves(
        eff(0xF0, 0x30, [0, 100, 0, 0], 292),
        &[(0.0, 0.0), (0.4794, 0.8427), (0.8573, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.1864, 1.0), (0.3699, 0.5071), (0.5455, 0.2182), (0.7703, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x30, [10, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3585, 0.0553), (0.7571, 0.3135), (1.0, 1.0)],
        &[(0.0, 0.0), (0.3476, 0.0655), (0.5638, 0.2694), (0.7993, 0.8558), (1.0, 1.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5077, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.7859, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x10, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.7917, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.493, 1.0), (0.7867, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4853, 1.0), (0.7888, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 500), &[], &[(0.0, 1.0), (0.4862, 1.0), (0.7488, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0x30, [0, 0, 36, 43], 154),
        &[],
        &[(0.0, 1.0), (0.3308, 1.0), (0.9003, 0.758), (1.0, 0.2563)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.3443, 0.2225), (0.8741, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5102, 1.0), (0.7624, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.789, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8232, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8105, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5084, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.7907, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.8172, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.7844, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.8209, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.7809, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0xc3, random: 15.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 20, 100, 110, 120, 1220, 40];
    s
}

fn eraser_coarse() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 98.36, tens: false };
    s.ink.blur = Length { value: 5.144, tens: false };
    s.spray.size = Length { value: 9.812, tens: false };
    s.water_edge.width = Length { value: 2.919, tens: false };
    s.start_end.start_length = Length { value: 19.44, tens: false };
    s.start_end.end_length = Length { value: 19.54, tens: false };
    s.dual.size = Length { value: 30.71, tens: false };
    s.dual.spray.size = Length { value: 1.965, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.17;
    s.texture.density = 51.0;
    s.texture.scale = 102.0;
    s.start_end.start_percent = 30.51;
    s.start_end.end_percent = 30.51;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.erase.vector_kind = 2;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 9.856;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.75;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.7766, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.8159, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4885, 1.0), (0.7829, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4874, 1.0), (0.7791, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5146, 1.0), (0.7887, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.512, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.782, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.8229, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.783, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.8213, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4873, 1.0), (0.7842, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.779, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7887, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.8157, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 10, 20, 1210, 40];
    s
}

fn eraser_two_tip_eraser() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 20.29, tens: false };
    s.ink.blur = Length { value: 4.863, tens: false };
    s.spray.size = Length { value: 1.972, tens: false };
    s.water_edge.width = Length { value: 2.914, tens: false };
    s.start_end.start_length = Length { value: 20.38, tens: false };
    s.start_end.end_length = Length { value: 19.46, tens: false };
    s.dual.size = Length { value: 81.69, tens: false };
    s.dual.spray.size = Length { value: 1.955, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 30.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.27;
    s.texture.density = 49.0;
    s.texture.scale = 98.26;
    s.start_end.start_percent = 29.46;
    s.start_end.end_percent = 30.63;
    s.correction.stabilization = 2;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(0);
    s.dual.size_linked = true;
    s.dual.tip.thickness = 99.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.density = 5.0;
    s.dual.stroke.interval = 10.16;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 25.44;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5074, 1.0), (0.7876, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5095, 1.0), (0.7917, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5108, 1.0), (0.7915, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5112, 1.0), (0.8213, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5135, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.8207, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.8171, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5072, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5077, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.814, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4877, 1.0), (0.7799, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector = curves(
        eff(0xF0, 0x40, [0, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4885, 1.0), (0.8128, 0.0), (1.0, 0.0)],
        &[(0.0, 0.0), (0.0535, 0.0), (0.0648, 0.0), (0.2871, 0.2605), (0.5278, 1.0), (0.5335, 1.0), (1.0, 1.0)],
    );
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8097, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.7863, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8085, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8187, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 20, 51000, 40];
    s
}

fn eraser_vector() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 3.056, tens: false };
    s.ink.blur = Length { value: 4.874, tens: false };
    s.spray.size = Length { value: 10.27, tens: false };
    s.water_edge.width = Length { value: 3.035, tens: false };
    s.start_end.start_length = Length { value: 20.56, tens: false };
    s.start_end.end_length = Length { value: 19.5, tens: false };
    s.dual.size = Length { value: 29.23, tens: false };
    s.dual.spray.size = Length { value: 2.052, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.14;
    s.texture.density = 49.0;
    s.texture.scale = 98.93;
    s.start_end.start_percent = 29.22;
    s.start_end.end_percent = 29.5;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.vector_eraser = true;
    s.erase.vector_kind = 1;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 10.18;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.86;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.8123, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.7858, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.51, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4931, 1.0), (0.7884, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.7863, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4902, 1.0), (0.7882, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4883, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.509, 1.0), (0.8128, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.787, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.7819, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.7869, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5063, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4922, 1.0), (0.8145, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.8228, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4855, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.8181, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8235, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 20, 1210, 1211];
    s
}

fn eraser_all_layers() -> BrushSettings {
    let mut s = base(ToolKind::Eraser);
    s.size = Length { value: 19.76, tens: false };
    s.ink.blur = Length { value: 5.12, tens: false };
    s.spray.size = Length { value: 10.17, tens: false };
    s.water_edge.width = Length { value: 2.928, tens: false };
    s.start_end.start_length = Length { value: 19.52, tens: false };
    s.start_end.end_length = Length { value: 20.35, tens: false };
    s.dual.size = Length { value: 30.39, tens: false };
    s.dual.spray.size = Length { value: 1.956, tens: false };
    s.ink.blend = BlendMode::from_code(27);
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.interval = 9.741;
    s.texture.density = 51.0;
    s.texture.scale = 97.83;
    s.start_end.start_percent = 29.41;
    s.start_end.end_percent = 30.34;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.erase.all_layers = true;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 9.766;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.0;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.7901, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5129, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5118, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4914, 1.0), (0.7858, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4929, 1.0), (0.7791, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4884, 1.0), (0.816, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7778, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.507, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.8166, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5074, 1.0), (0.7784, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.8111, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.494, 1.0), (0.814, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5077, 1.0), (0.7813, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.7904, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1002, 20, 1210, 40];
    s
}

fn airbrush_soft() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 152.1, tens: false };
    s.ink.blur = Length { value: 5.142, tens: false };
    s.spray.size = Length { value: 10.17, tens: false };
    s.water_edge.width = Length { value: 2.955, tens: false };
    s.start_end.start_length = Length { value: 20.41, tens: false };
    s.start_end.end_length = Length { value: 20.41, tens: false };
    s.dual.size = Length { value: 29.16, tens: false };
    s.dual.spray.size = Length { value: 1.946, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.tip.flow = 51.0;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.interval = 9.787;
    s.texture.density = 49.0;
    s.texture.scale = 9.764;
    s.texture.brightness = 82.0;
    s.texture.contrast = -69.0;
    s.start_end.start_percent = 29.18;
    s.start_end.end_percent = 30.53;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 9.719;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector = curves(
        eff(0x1F0, 0x20, [0, 100, 0, 0], 394),
        &[],
        &[(0.0, 1.0), (0.2512, 0.4362), (0.5148, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.8127, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.513, 1.0), (0.7897, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.487, 1.0), (0.8126, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.493, 1.0), (0.8184, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5115, 1.0), (0.7769, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x30, [0, 49, 0, 0], 100), &[], &[(0.0, 0.0), (0.3448, 1.0), (0.7788, 1.0), (1.0, 1.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.7771, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.782, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.7849, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.8116, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7908, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.texture.paper = Some(paper::SAND);
    s.shown = vec![1000, 30, 1030, 1020, 1043, 40, 1250, 5111, 5112];
    s
}

fn airbrush_spray() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 204.4, tens: false };
    s.ink.blur = Length { value: 4.94, tens: false };
    s.spray.size = Length { value: 4.87, tens: false };
    s.water_edge.width = Length { value: 3.048, tens: false };
    s.start_end.start_length = Length { value: 20.58, tens: false };
    s.start_end.end_length = Length { value: 20.53, tens: false };
    s.dual.size = Length { value: 30.72, tens: false };
    s.dual.spray.size = Length { value: 2.046, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.stroke.interval = 10.2;
    s.texture.density = 51.0;
    s.texture.scale = 98.82;
    s.start_end.start_percent = 29.56;
    s.start_end.end_percent = 30.77;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.863;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.96;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.7918, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.788, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.7853, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5114, 1.0), (0.7902, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.513, 1.0), (0.7768, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4912, 1.0), (0.8107, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4946, 1.0), (0.819, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4874, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.8222, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4879, 1.0), (0.8128, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x80, [0, 0, 0, 30], 100), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.8119, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.9525, 0.0089), (1.0, 1.0)],
        &[(0.0, 1.0), (0.489, 1.0), (0.8135, 0.0), (1.0, 0.0)],
        &[],
    );
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5129, 1.0), (0.779, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.7876, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.7779, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.8086, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.8136, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4948, 1.0), (0.8167, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5094, 1.0), (0.82, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 30, 1030, 1020, 1131, 1133, 1135, 1043];
    s
}

fn airbrush_spatter() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 244.3, tens: false };
    s.ink.blur = Length { value: 5.097, tens: false };
    s.spray.size = Length { value: 19.59, tens: false };
    s.water_edge.width = Length { value: 2.942, tens: false };
    s.start_end.start_length = Length { value: 20.52, tens: false };
    s.start_end.end_length = Length { value: 19.69, tens: false };
    s.dual.size = Length { value: 30.83, tens: false };
    s.dual.spray.size = Length { value: 1.959, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 29.68;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 49.0;
    s.texture.scale = 101.1;
    s.start_end.start_percent = 29.24;
    s.start_end.end_percent = 29.49;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 9.74;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.27;
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 30], 205),
        &[],
        &[(0.0, 1.0), (0.2559, 0.3729), (0.6357, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.7893, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.8227, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.778, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4947, 1.0), (0.7898, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4913, 1.0), (0.7786, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5137, 1.0), (0.8188, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4927, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 51], 100), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.7855, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.7903, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0xF0, 0xA0, [0, 82, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.1241, 0.4669), (0.3991, 1.0), (0.6897, 1.0), (1.0, 1.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x30, [0, 59, 0, 0], 100), &[], &[(0.0, 0.0), (0.3637, 1.0), (0.5239, 1.0), (1.0, 1.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.8207, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.7822, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4945, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7878, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 88.03, sources: 0x201, random: 100.0 };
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
    s.size = Length { value: 246.2, tens: false };
    s.ink.blur = Length { value: 5.07, tens: false };
    s.spray.size = Length { value: 2.034, tens: false };
    s.water_edge.width = Length { value: 3.059, tens: false };
    s.start_end.start_length = Length { value: 20.3, tens: false };
    s.start_end.end_length = Length { value: 20.58, tens: false };
    s.dual.size = Length { value: 30.7, tens: false };
    s.dual.spray.size = Length { value: 1.969, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 15.43;
    s.texture.density = 51.0;
    s.texture.scale = 98.25;
    s.start_end.start_percent = 29.66;
    s.start_end.end_percent = 29.32;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.84;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 101.5;
    s.size_effector =
        curves(eff(0xF0, 0x10, [73, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5071, 1.0), (0.808, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.8155, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.507, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.493, 1.0), (0.781, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.7813, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5069, 1.0), (0.7852, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4934, 1.0), (0.8148, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.8194, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.8134, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4926, 1.0), (0.8081, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4949, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.7789, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.7844, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5087, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.8216, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4948, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.8114, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.8095, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7899, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::NOISE];
    s.shown = vec![1000, 30, 1020, 1042, 1040, 40];
    s
}

fn airbrush_bleed_spray() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 197.6, tens: false };
    s.ink.blur = Length { value: 5.129, tens: false };
    s.spray.size = Length { value: 101.9, tens: false };
    s.water_edge.width = Length { value: 3.082, tens: false };
    s.start_end.start_length = Length { value: 20.26, tens: false };
    s.start_end.end_length = Length { value: 19.43, tens: false };
    s.dual.size = Length { value: 30.71, tens: false };
    s.dual.spray.size = Length { value: 1.956, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.tip.thickness = 97.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 3.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 9.88;
    s.stroke.darken_tips = true;
    s.texture.density = 51.0;
    s.texture.scale = 97.63;
    s.start_end.start_percent = 30.69;
    s.start_end.end_percent = 30.75;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.12;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.83;
    s.size_effector =
        curves(eff(0xF0, 0x20, [0, 100, 0, 0], 194), &[], &[(0.0, 1.0), (0.3537, 1.0), (0.6244, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.7851, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4929, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.8219, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.785, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5104, 1.0), (0.8227, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5081, 1.0), (0.8211, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5052, 1.0), (0.7862, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.508, 1.0), (0.8168, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.494, 1.0), (0.8214, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x20, [0, 89, 0, 0], 100), &[], &[(0.0, 0.0), (0.2058, 1.0), (0.4194, 1.0), (1.0, 1.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.486, 1.0), (0.786, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4874, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.783, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.505, 1.0), (0.8213, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.8134, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5081, 1.0), (0.8088, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.817, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::SPRAY_BLEED];
    s.shown = vec![1000, 30, 1020, 1131, 1133];
    s
}

fn decoration_sparkle() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 102.8, tens: false };
    s.ink.blur = Length { value: 5.116, tens: false };
    s.spray.size = Length { value: 80.8, tens: false };
    s.water_edge.width = Length { value: 2.917, tens: false };
    s.start_end.start_length = Length { value: 19.68, tens: false };
    s.start_end.end_length = Length { value: 19.56, tens: false };
    s.dual.size = Length { value: 30.65, tens: false };
    s.dual.spray.size = Length { value: 1.971, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 79.0;
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 101.9;
    s.texture.density = 49.0;
    s.texture.scale = 98.69;
    s.start_end.by_speed = false;
    s.start_end.start_percent = 29.56;
    s.start_end.end_percent = 29.59;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.28;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.17;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5201, 1.0), (0.799, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.7777, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.8109, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4902, 1.0), (0.7822, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5108, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5101, 1.0), (0.7889, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5074, 1.0), (0.8149, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.8201, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4894, 1.0), (0.8129, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.51, 1.0), (0.779, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7841, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0x1F0, 0x80, [0, 100, 0, 30], 500),
        &[],
        &[(0.0, 1.0), (0.5117, 1.0), (0.7795, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5178, 1.0), (0.8135, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.511, 1.0), (0.7778, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5121, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.489, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.509, 1.0), (0.819, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.7887, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.7815, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4879, 1.0), (0.7778, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.7835, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x101, random: 100.0 };
    s.tip.pictures = vec![tip::SPARKLE];
    s.shown = vec![1000, 10, 1060, 1131, 1136, 1133];
    s
}

fn decoration_light_dapples() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 195.3, tens: false };
    s.ink.blur = Length { value: 4.874, tens: false };
    s.spray.size = Length { value: 204.8, tens: false };
    s.water_edge.width = Length { value: 2.941, tens: false };
    s.start_end.start_length = Length { value: 20.48, tens: false };
    s.start_end.end_length = Length { value: 20.4, tens: false };
    s.dual.size = Length { value: 214.8, tens: false };
    s.dual.spray.size = Length { value: 101.6, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 20.0;
    s.quality = Quality::from_code(3);
    s.tip.hardness = 1.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.tip.flow = 25.0;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.97;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 49.0;
    s.texture.scale = 24.45;
    s.start_end.start_percent = 29.22;
    s.start_end.end_percent = 29.21;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(3);
    s.dual.size_linked = true;
    s.dual.anti_aliasing = AntiAliasing::from_code(3);
    s.dual.tip.hardness = 1.0;
    s.dual.tip.thickness = 103.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = -100.0;
    s.dual.stroke.interval = 9.88;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.2;
    s.size_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 69], 100), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [30, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.9719, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5055, 1.0), (0.7825, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.8082, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5102, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5072, 1.0), (0.7817, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5068, 1.0), (0.7795, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5065, 1.0), (0.7774, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4921, 1.0), (0.7847, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5125, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x10, [51, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.492, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 59], 100), &[], &[(0.0, 1.0), (0.5092, 1.0), (0.7827, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 49], 100), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7887, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x80, [51, 0, 0, 51], 100), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5056, 1.0), (0.8151, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.492, 1.0), (0.7862, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 92], 500),
        &[],
        &[(0.0, 1.0), (0.5073, 1.0), (0.7809, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4949, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.791, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 24], 500),
        &[],
        &[(0.0, 1.0), (0.5132, 1.0), (0.8081, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.8232, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.784, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.dual.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1280, 1910, 51130, 51131, 51136, 51133, 51135];
    s
}

fn decoration_glitter() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 101.6, tens: false };
    s.ink.blur = Length { value: 4.891, tens: false };
    s.spray.size = Length { value: 10.28, tens: false };
    s.water_edge.width = Length { value: 0.3594, tens: true };
    s.start_end.start_length = Length { value: 20.49, tens: false };
    s.start_end.end_length = Length { value: 20.22, tens: false };
    s.dual.size = Length { value: 285.7, tens: false };
    s.dual.spray.size = Length { value: 10.16, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 15.0;
    s.jitter.saturation = 49.0;
    s.jitter.luminosity = 100.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 100.0;
    s.stroke.gap = Gap::from_code(3);
    s.stroke.interval = 10.15;
    s.stroke.continuous = true;
    s.texture.density = 17.0;
    s.texture.scale = 102.8;
    s.texture.mode = TextureMode::from_code(5);
    s.water_edge.opacity = 15.0;
    s.water_edge.darkness = 40.0;
    s.start_end.start = false;
    s.start_end.start_percent = 30.69;
    s.start_end.end = false;
    s.start_end.end_percent = 30.36;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.on = true;
    s.dual.mode = DualMode::from_code(2);
    s.dual.apply_rgb = true;
    s.dual.size_linked = true;
    s.dual.tip.thickness = 101.0;
    s.dual.tip.adjust_flow_by_gap = false;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.density = 16.0;
    s.dual.stroke.interval = 10.17;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.63;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [39, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5056, 1.0), (0.8196, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7773, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4941, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4868, 1.0), (0.8202, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[(0.0, 0.0), (0.0088, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.487, 1.0), (0.7907, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -10], 500),
        &[],
        &[(0.0, 1.0), (0.4864, 1.0), (0.8224, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.51, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [85, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0x1F0, 0x90, [35, 100, 0, 40], 500),
        &[],
        &[(0.0, 1.0), (0.5122, 1.0), (0.7816, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.821, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.7904, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4926, 1.0), (0.7918, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5081, 1.0), (0.813, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector = curves(
        eff(0x1F0, 0x0, [100, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.0089, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5123, 1.0), (0.7893, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.size_effector = curves(
        eff(0x1F0, 0x90, [36, 100, 0, 41], 500),
        &[],
        &[(0.0, 1.0), (0.5093, 1.0), (0.7866, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.density_effector = curves(
        eff(0x1F0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.9478, 0.0092), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4912, 1.0), (0.7853, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.7804, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.8148, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.dual.spray.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.shown = vec![1000, 10, 1131, 1136, 1133, 1135, 1043];
    s
}

fn decoration_soft_glow() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 308.6, tens: false };
    s.ink.blur = Length { value: 5.099, tens: false };
    s.spray.size = Length { value: 101.8, tens: false };
    s.water_edge.width = Length { value: 3.062, tens: false };
    s.start_end.start_length = Length { value: 19.47, tens: false };
    s.start_end.end_length = Length { value: 19.71, tens: false };
    s.dual.size = Length { value: 29.34, tens: false };
    s.dual.spray.size = Length { value: 2.049, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 82.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.tip.flow = 20.0;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 102.5;
    s.texture.density = 51.0;
    s.texture.scale = 101.8;
    s.start_end.start_percent = 30.69;
    s.start_end.end_percent = 29.36;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 9.743;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.95;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 304),
        &[],
        &[(0.0, 1.0), (0.1511, 0.3237), (0.4871, 0.0), (0.7117, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.7856, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8193, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8094, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4872, 1.0), (0.8081, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.506, 1.0), (0.8203, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5104, 1.0), (0.8223, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.8142, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0x1F0, 0xA0, [0, 100, 0, 20], 195),
        &[],
        &[(0.0, 1.0), (0.3052, 0.9737), (0.4534, 0.0373), (0.6247, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = curves(
        eff(0x1F0, 0x30, [0, 61, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.2606, 0.2695), (0.4451, 1.0), (0.5925, 1.0), (1.0, 1.0)],
        &[],
    );
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.49, 1.0), (0.7768, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.7786, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4863, 1.0), (0.8086, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.8217, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.495, 1.0), (0.7892, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5123, 1.0), (0.8098, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.7796, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.509, 1.0), (0.7774, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::SOFT_GLOW];
    s.shown = vec![1000, 30, 1020, 1131, 1133, 1043];
    s
}

fn decoration_feather() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 202.5, tens: false };
    s.ink.blur = Length { value: 4.917, tens: false };
    s.spray.size = Length { value: 116.7, tens: false };
    s.water_edge.width = Length { value: 3.049, tens: false };
    s.start_end.start_length = Length { value: 19.61, tens: false };
    s.start_end.end_length = Length { value: 19.54, tens: false };
    s.dual.size = Length { value: 242.8, tens: false };
    s.dual.spray.size = Length { value: 202.9, tens: false };
    s.ink.opacity = 78.0;
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.jitter.hue = 205.0;
    s.jitter.luminosity = 10.0;
    s.tip.thickness = 152.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 148.1;
    s.texture.density = 51.0;
    s.texture.scale = 97.36;
    s.start_end.start_percent = 30.32;
    s.start_end.end_percent = 30.53;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.mode = DualMode::from_code(4);
    s.dual.tip.hardness = 1.0;
    s.dual.tip.thickness = 103.0;
    s.dual.tip.flow = 51.0;
    s.dual.spray.on = true;
    s.dual.spray.size_linked = true;
    s.dual.spray.bias = 100.0;
    s.dual.stroke.interval = 9.852;
    s.dual.texture.density = 100.0;
    s.dual.texture.scale = 84.13;
    s.size_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, 0], 137),
        &[],
        &[(0.0, 1.0), (0.332, 1.0), (0.4247, 0.0), (0.6348, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.7842, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.8167, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.7903, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5058, 1.0), (0.8226, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4897, 1.0), (0.8169, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.506, 1.0), (0.7904, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8216, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5056, 1.0), (0.7866, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 100], 100), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7917, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 40], 305),
        &[],
        &[(0.0, 1.0), (0.3005, 0.9076), (0.4304, 0.0), (0.6314, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5096, 1.0), (0.7898, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5109, 1.0), (0.7891, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 79], 500),
        &[],
        &[(0.0, 1.0), (0.5071, 1.0), (0.8131, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.7919, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, 59], 500),
        &[],
        &[(0.0, 1.0), (0.4868, 1.0), (0.7842, 0.0), (1.0, 0.0)],
        &[],
    );
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7776, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.7915, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.81, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::FEATHER_B, tip::FEATHER, tip::FEATHER_C, tip::FEATHER_D];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1020, 1130, 1131, 1133];
    s
}

fn decoration_petals() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 197.4, tens: false };
    s.ink.blur = Length { value: 5.082, tens: false };
    s.spray.size = Length { value: 82.32, tens: false };
    s.water_edge.width = Length { value: 2.918, tens: false };
    s.start_end.start_length = Length { value: 20.52, tens: false };
    s.start_end.end_length = Length { value: 20.29, tens: false };
    s.dual.size = Length { value: 30.5, tens: false };
    s.dual.spray.size = Length { value: 1.978, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 5.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 102.4;
    s.texture.density = 51.0;
    s.texture.scale = 102.3;
    s.start_end.start_percent = 30.35;
    s.start_end.end_percent = 30.4;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 9.857;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 98.72;
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 0], 246),
        &[],
        &[(0.0, 1.0), (0.2492, 0.9553), (0.5051, 0.2578), (0.7848, 0.0178), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.8205, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5077, 1.0), (0.781, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5147, 1.0), (0.8227, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5084, 1.0), (0.8082, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 51], 100), &[], &[(0.0, 1.0), (0.4855, 1.0), (0.7897, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 69], 100), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7786, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 20], 171),
        &[],
        &[(0.0, 1.0), (0.2492, 0.9755), (0.4289, 0.4004), (0.5596, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5084, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.7885, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.7906, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4914, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8135, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5072, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.8106, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::PETAL];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1280, 1131, 1133, 1135, 1061];
    s
}

fn decoration_leaves() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 204.4, tens: false };
    s.ink.blur = Length { value: 5.103, tens: false };
    s.spray.size = Length { value: 102.8, tens: false };
    s.water_edge.width = Length { value: 3.07, tens: false };
    s.start_end.start_length = Length { value: 19.47, tens: false };
    s.start_end.end_length = Length { value: 20.3, tens: false };
    s.dual.size = Length { value: 30.33, tens: false };
    s.dual.spray.size = Length { value: 2.028, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 17.0;
    s.jitter.saturation = 15.0;
    s.jitter.luminosity = 25.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 99.0;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = -100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 29.26;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 49.0;
    s.texture.scale = 97.22;
    s.start_end.start_percent = 29.46;
    s.start_end.end_percent = 29.54;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.13;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 101.5;
    s.size_effector =
        curves(eff(0xF0, 0x90, [20, 0, 0, 70], 100), &[], &[(0.0, 1.0), (0.486, 1.0), (0.8195, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x10, [82, 100, 0, 0], 500),
        &[],
        &[(0.0, 1.0), (0.5124, 1.0), (0.7874, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.7813, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.8138, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5135, 1.0), (0.8214, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x90, [0, 100, 0, -100], 500),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5062, 1.0), (0.8178, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, -100], 500),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5115, 1.0), (0.8215, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x10, [0, 100, 0, 66], 500),
        &[(0.0, 1.0), (0.1848, 1.0), (0.2511, 0.7775), (0.4865, 0.2418), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4932, 1.0), (0.7781, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7818, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 79], 100), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.8206, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.81, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector = curves(
        eff(0xF0, 0x90, [51, 0, 0, 51], 100),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5079, 1.0), (0.7767, 0.0), (1.0, 0.0)],
        &[],
    );
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4945, 1.0), (0.7853, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7828, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8209, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7786, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.8162, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.7849, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.7803, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 39.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 0.0 };
    s.tip.pictures = vec![tip::LEAF_A, tip::LEAF_B, tip::LEAF_C];
    s.shown = vec![1000, 10, 1102, 1103, 1105, 1107, 1050, 1131, 1042, 1040];
    s
}

fn decoration_grass() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 244.2, tens: false };
    s.ink.blur = Length { value: 4.853, tens: false };
    s.spray.size = Length { value: 146.8, tens: false };
    s.water_edge.width = Length { value: 2.951, tens: false };
    s.start_end.start_length = Length { value: 19.79, tens: false };
    s.start_end.end_length = Length { value: 20.48, tens: false };
    s.dual.size = Length { value: 29.69, tens: false };
    s.dual.spray.size = Length { value: 1.958, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 17.0;
    s.jitter.luminosity = 10.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.tip.flip_horizontal = Flip::from_code(2);
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 51.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 49.37;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 51.0;
    s.texture.scale = 98.94;
    s.start_end.start_percent = 30.85;
    s.start_end.end_percent = 29.23;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.865;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.0;
    s.size_effector = curves(
        eff(0xF0, 0x80, [20, 0, 0, 84], 100),
        &[(0.0, 0.0971), (0.7475, 1.0), (0.7533, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4922, 1.0), (0.7867, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.7807, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.8211, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.7831, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5116, 1.0), (0.7775, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x90, [0, 100, 0, -100], 500),
        &[(0.0, 1.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.4913, 1.0), (0.8168, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5098, 1.0), (0.8154, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.7778, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.7833, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [51, 0, 0, 82], 100),
        &[(0.0, 0.1026), (0.7484, 1.0), (0.7637, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5136, 1.0), (0.7815, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector = curves(
        eff(0xF0, 0x10, [10, 0, 0, 44], 100),
        &[(0.0, 0.1292), (0.6, 1.0), (0.6091, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.5052, 1.0), (0.8105, 0.0), (1.0, 0.0)],
        &[],
    );
    s.stroke.interval_effector = curves(
        eff(0xF0, 0x10, [59, 0, 0, 20], 100),
        &[(0.0, 1.0), (0.7634, 0.0092), (0.7667, 0.0), (1.0, 0.0)],
        &[(0.0, 1.0), (0.5103, 1.0), (0.8123, 0.0), (1.0, 0.0)],
        &[],
    );
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.7807, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.7789, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.7777, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.508, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.82, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x3, random: 70.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 0.0 };
    s.tip.pictures = vec![tip::GRASS, tip::GRASS_B];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 20, 1131, 1133, 1042, 1040];
    s
}

fn decoration_fallen_leaves() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 117.3, tens: false };
    s.ink.blur = Length { value: 5.074, tens: false };
    s.spray.size = Length { value: 153.6, tens: false };
    s.water_edge.width = Length { value: 3.072, tens: false };
    s.start_end.start_length = Length { value: 20.45, tens: false };
    s.start_end.end_length = Length { value: 20.32, tens: false };
    s.dual.size = Length { value: 30.41, tens: false };
    s.dual.spray.size = Length { value: 1.957, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.jitter.per_dab = true;
    s.jitter.hue = 25.0;
    s.jitter.luminosity = 10.0;
    s.jitter.target = JitterTarget::from_code(2);
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 2.0;
    s.spray.bias = -100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 101.6;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 49.0;
    s.texture.scale = 98.95;
    s.start_end.start_percent = 29.37;
    s.start_end.end_percent = 30.41;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.21;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.91;
    s.size_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 69], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8097, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5108, 1.0), (0.8181, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5129, 1.0), (0.7804, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.786, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4922, 1.0), (0.7899, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4881, 1.0), (0.8232, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4898, 1.0), (0.7826, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.7861, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 92], 100), &[], &[(0.0, 1.0), (0.4893, 1.0), (0.7833, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.8142, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 81], 100), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7805, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5061, 1.0), (0.8115, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4935, 1.0), (0.8089, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.7777, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.8081, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4875, 1.0), (0.8167, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.8122, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.7907, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.785, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 360.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 360.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![
        tip::FALLEN_A,
        tip::FALLEN_B,
        tip::FALLEN_C,
        tip::FALLEN_A,
        tip::FALLEN_B,
        tip::FALLEN_C,
        tip::FALLEN_A,
        tip::FALLEN_B,
        tip::FALLEN_C,
        tip::FALLEN_A,
    ];
    s.shown = vec![1000, 1102, 1103, 1105, 1107, 1280, 1130, 1131, 1133, 1061, 1042, 1040];
    s
}

fn decoration_crack() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 122.5, tens: false };
    s.ink.blur = Length { value: 4.914, tens: false };
    s.spray.size = Length { value: 1.95, tens: false };
    s.water_edge.width = Length { value: 2.93, tens: false };
    s.start_end.start_length = Length { value: 20.37, tens: false };
    s.start_end.end_length = Length { value: 19.6, tens: false };
    s.dual.size = Length { value: 29.37, tens: false };
    s.dual.spray.size = Length { value: 1.946, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.18;
    s.stroke.ribbon = true;
    s.texture.density = 51.0;
    s.texture.scale = 98.94;
    s.start_end.start_percent = 30.83;
    s.start_end.end_percent = 30.77;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 10.23;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 101.8;
    s.size_effector = curves(
        eff(0xF0, 0x20, [0, 100, 0, 0], 230),
        &[],
        &[(0.0, 1.0), (0.2604, 1.0), (0.3333, 0.3323), (0.6644, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.7769, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4896, 1.0), (0.7778, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4883, 1.0), (0.8206, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5124, 1.0), (0.7775, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5128, 1.0), (0.7908, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.8115, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5063, 1.0), (0.8198, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.492, 1.0), (0.822, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5051, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.49, 1.0), (0.812, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.7802, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.492, 1.0), (0.8204, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.8162, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5061, 1.0), (0.8129, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4921, 1.0), (0.7868, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.7881, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::CRACK];
    s.shown = vec![1000, 10, 30, 20, 40];
    s
}

fn decoration_clouds() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 293.9, tens: false };
    s.ink.blur = Length { value: 4.929, tens: false };
    s.spray.size = Length { value: 292.4, tens: false };
    s.water_edge.width = Length { value: 3.044, tens: false };
    s.start_end.start_length = Length { value: 19.63, tens: false };
    s.start_end.end_length = Length { value: 19.76, tens: false };
    s.dual.size = Length { value: 29.24, tens: false };
    s.dual.spray.size = Length { value: 2.053, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.quality = Quality::from_code(3);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.tip.adjust_flow_by_gap = true;
    s.spray.on = true;
    s.spray.size_linked = true;
    s.spray.density = 2.0;
    s.spray.bias = 100.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 29.41;
    s.texture.density = 49.0;
    s.texture.scale = 25.71;
    s.start_end.start_percent = 30.78;
    s.start_end.end_percent = 29.34;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.16;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.22;
    s.size_effector = curves(
        eff(0xF0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3125, 0.6744), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4879, 1.0), (0.7867, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5091, 1.0), (0.7814, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4924, 1.0), (0.8193, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.8156, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.486, 1.0), (0.815, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4915, 1.0), (0.8109, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4867, 1.0), (0.7898, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4896, 1.0), (0.8166, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.488, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5135, 1.0), (0.7798, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0xF0, 0x90, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.7745, 0.2743), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4934, 1.0), (0.7899, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector = curves(
        eff(0xF0, 0x10, [3, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.3091, 0.7071), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4894, 1.0), (0.8092, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.density_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.514, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5084, 1.0), (0.7816, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.818, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8133, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4946, 1.0), (0.8176, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8209, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::CLOUD];
    s.shown = vec![1000, 30, 1020, 1131, 1136, 1133];
    s
}

fn decoration_rubble() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 296.5, tens: false };
    s.ink.blur = Length { value: 5.11, tens: false };
    s.spray.size = Length { value: 204.1, tens: false };
    s.water_edge.width = Length { value: 2.938, tens: false };
    s.start_end.start_length = Length { value: 19.41, tens: false };
    s.start_end.end_length = Length { value: 19.71, tens: false };
    s.dual.size = Length { value: 30.51, tens: false };
    s.dual.spray.size = Length { value: 2.025, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.jitter.per_dab = true;
    s.jitter.luminosity = 20.0;
    s.jitter.target = JitterTarget::from_code(2);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.spray.size_linked = true;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 97.98;
    s.stroke.repeat = Repeat::from_code(3);
    s.texture.density = 51.0;
    s.texture.scale = 102.3;
    s.start_end.start_percent = 29.18;
    s.start_end.end_percent = 30.81;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 101.0;
    s.dual.stroke.interval = 10.28;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.18;
    s.size_effector = curves(
        eff(0xF0, 0x20, [0, 100, 0, 0], 179),
        &[],
        &[(0.0, 1.0), (0.278, 0.9341), (0.5506, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5081, 1.0), (0.7916, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.7855, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5093, 1.0), (0.8162, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5147, 1.0), (0.8092, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5131, 1.0), (0.8139, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4923, 1.0), (0.8117, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8213, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.8163, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4891, 1.0), (0.8083, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4864, 1.0), (0.7856, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.8087, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.8122, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.7913, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5052, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4885, 1.0), (0.8099, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.7885, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x81, random: 100.0 };
    s.tip.pictures = vec![tip::STONE_A, tip::STONE_B, tip::STONE_C, tip::STONE_D];
    s.shown = vec![1000, 10, 30, 1102, 1103, 1105, 1107, 1280, 20, 1042, 1040];
    s
}

fn decoration_gauze() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 147.7, tens: false };
    s.ink.blur = Length { value: 5.123, tens: false };
    s.spray.size = Length { value: 2.053, tens: false };
    s.water_edge.width = Length { value: 2.924, tens: false };
    s.start_end.start_length = Length { value: 20.48, tens: false };
    s.start_end.end_length = Length { value: 20.53, tens: false };
    s.dual.size = Length { value: 30.48, tens: false };
    s.dual.spray.size = Length { value: 2.044, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 51.19;
    s.texture.density = 49.0;
    s.texture.scale = 101.2;
    s.start_end.start_percent = 30.73;
    s.start_end.end_percent = 29.57;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.809;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.6;
    s.size_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.814, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5123, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.7908, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.8111, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5056, 1.0), (0.783, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4929, 1.0), (0.8155, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4858, 1.0), (0.7905, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.493, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4873, 1.0), (0.7832, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.7802, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.791, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.8172, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5072, 1.0), (0.7789, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.7916, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.7804, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4926, 1.0), (0.7799, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4949, 1.0), (0.8157, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::GAUZE];
    s.shown = vec![1000, 30, 1060, 1020, 1042, 1040];
    s
}

fn decoration_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 101.1, tens: false };
    s.ink.blur = Length { value: 5.089, tens: false };
    s.spray.size = Length { value: 2.04, tens: false };
    s.water_edge.width = Length { value: 2.969, tens: false };
    s.start_end.start_length = Length { value: 19.76, tens: false };
    s.start_end.end_length = Length { value: 19.44, tens: false };
    s.dual.size = Length { value: 30.61, tens: false };
    s.dual.spray.size = Length { value: 1.95, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 50.88;
    s.texture.density = 49.0;
    s.texture.scale = 102.7;
    s.start_end.start_percent = 29.4;
    s.start_end.end_percent = 30.79;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 9.869;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.7797, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4945, 1.0), (0.8198, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5134, 1.0), (0.8103, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.7901, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8161, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5094, 1.0), (0.8093, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5143, 1.0), (0.7855, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4893, 1.0), (0.7769, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4936, 1.0), (0.8108, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4922, 1.0), (0.8192, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5129, 1.0), (0.7865, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.8202, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5118, 1.0), (0.8199, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.8174, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4919, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4935, 1.0), (0.8126, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.818, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5118, 1.0), (0.7776, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.8213, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_ONE];
    s.shown = vec![1000, 10, 30, 1060, 1042, 1040];
    s
}

fn decoration_cross_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 146.1, tens: false };
    s.ink.blur = Length { value: 4.917, tens: false };
    s.spray.size = Length { value: 1.974, tens: false };
    s.water_edge.width = Length { value: 3.039, tens: false };
    s.start_end.start_length = Length { value: 20.39, tens: false };
    s.start_end.end_length = Length { value: 19.58, tens: false };
    s.dual.size = Length { value: 30.64, tens: false };
    s.dual.spray.size = Length { value: 1.966, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 66.07;
    s.texture.density = 49.0;
    s.texture.scale = 101.3;
    s.start_end.start_percent = 30.35;
    s.start_end.end_percent = 30.41;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 10.2;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 102.8;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4859, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5064, 1.0), (0.8147, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4922, 1.0), (0.8233, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4939, 1.0), (0.7899, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4924, 1.0), (0.8203, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4936, 1.0), (0.814, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.505, 1.0), (0.7827, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.7918, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.8208, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4894, 1.0), (0.8135, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5061, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5121, 1.0), (0.7846, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.8132, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4882, 1.0), (0.8107, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7911, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.8133, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8104, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4896, 1.0), (0.7874, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4855, 1.0), (0.8221, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_FOUR];
    s.shown = vec![1000, 10, 30, 1060, 1042, 1040];
    s
}

fn decoration_soft_cross_hatching() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 154.1, tens: false };
    s.ink.blur = Length { value: 4.925, tens: false };
    s.spray.size = Length { value: 1.95, tens: false };
    s.water_edge.width = Length { value: 2.936, tens: false };
    s.start_end.start_length = Length { value: 20.54, tens: false };
    s.start_end.end_length = Length { value: 19.72, tens: false };
    s.dual.size = Length { value: 30.37, tens: false };
    s.dual.spray.size = Length { value: 2.045, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 66.38;
    s.texture.density = 51.0;
    s.texture.scale = 25.6;
    s.start_end.start_percent = 30.71;
    s.start_end.end_percent = 29.36;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 9.852;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.17;
    s.size_effector =
        curves(eff(0xF0, 0x0, [100, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5128, 1.0), (0.7855, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5099, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5056, 1.0), (0.7915, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4888, 1.0), (0.8101, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4878, 1.0), (0.7917, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.8218, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.8157, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.487, 1.0), (0.8234, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4869, 1.0), (0.8136, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4884, 1.0), (0.7819, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.8115, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.509, 1.0), (0.7812, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.49, 1.0), (0.8117, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5078, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4873, 1.0), (0.8103, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.8115, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5143, 1.0), (0.817, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::HATCH_SOFT];
    s.shown = vec![1000, 10, 30, 20, 1060, 1042, 1040];
    s
}

fn decoration_soot() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 292.8, tens: false };
    s.ink.blur = Length { value: 4.873, tens: false };
    s.spray.size = Length { value: 1.95, tens: false };
    s.water_edge.width = Length { value: 3.071, tens: false };
    s.start_end.start_length = Length { value: 19.77, tens: false };
    s.start_end.end_length = Length { value: 20.21, tens: false };
    s.dual.size = Length { value: 30.37, tens: false };
    s.dual.spray.size = Length { value: 1.974, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 99.0;
    s.tip.vertical = false;
    s.spray.density = 8.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 20.29;
    s.texture.density = 49.0;
    s.texture.scale = 101.6;
    s.start_end.start_percent = 30.66;
    s.start_end.end_percent = 30.77;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 97.0;
    s.dual.stroke.interval = 10.19;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.31;
    s.size_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.8157, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5147, 1.0), (0.7914, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7856, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5052, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5064, 1.0), (0.7804, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5104, 1.0), (0.7765, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4897, 1.0), (0.8182, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5135, 1.0), (0.7908, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5139, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5138, 1.0), (0.786, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.7857, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4928, 1.0), (0.8096, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.8182, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5077, 1.0), (0.7859, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.8104, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.7814, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.8098, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.8142, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4921, 1.0), (0.8118, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4921, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::SOOT];
    s.shown = vec![1000, 30, 1020, 1042, 1040];
    s
}

fn decoration_sand() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 146.6, tens: false };
    s.ink.blur = Length { value: 4.924, tens: false };
    s.spray.size = Length { value: 3.061, tens: false };
    s.water_edge.width = Length { value: 3.077, tens: false };
    s.start_end.start_length = Length { value: 20.35, tens: false };
    s.start_end.end_length = Length { value: 20.39, tens: false };
    s.dual.size = Length { value: 29.65, tens: false };
    s.dual.spray.size = Length { value: 2.036, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 49.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.spray.on = true;
    s.spray.density = 10.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 194.7;
    s.stroke.darken_tips = true;
    s.texture.density = 49.0;
    s.texture.scale = 102.9;
    s.start_end.start_percent = 29.41;
    s.start_end.end_percent = 30.41;
    s.correction.stabilization = 3;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 10.11;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.02;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.786, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.7899, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5052, 1.0), (0.7854, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4888, 1.0), (0.8169, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5105, 1.0), (0.7862, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5107, 1.0), (0.783, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5091, 1.0), (0.7846, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5089, 1.0), (0.8175, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4936, 1.0), (0.7875, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4931, 1.0), (0.8102, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5068, 1.0), (0.8082, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4877, 1.0), (0.8169, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7827, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7822, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.8152, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.8169, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.7808, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5108, 1.0), (0.7823, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5144, 1.0), (0.7892, 0.0), (1.0, 0.0)], &[]);
    s.shown = vec![1000, 10, 30, 1030, 1131, 1133, 1135];
    s
}

fn decoration_squiggle_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 10.25, tens: false };
    s.ink.blur = Length { value: 4.869, tens: false };
    s.spray.size = Length { value: 10.12, tens: false };
    s.water_edge.width = Length { value: 2.919, tens: false };
    s.start_end.start_length = Length { value: 19.67, tens: false };
    s.start_end.end_length = Length { value: 20.42, tens: false };
    s.dual.size = Length { value: 29.65, tens: false };
    s.dual.spray.size = Length { value: 2.03, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 82.0;
    s.tip.thickness = 103.0;
    s.stroke.interval = 98.63;
    s.stroke.ribbon = true;
    s.texture.density = 49.0;
    s.texture.scale = 101.6;
    s.start_end.start_percent = 30.33;
    s.start_end.end_percent = 29.68;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 99.0;
    s.dual.stroke.interval = 10.18;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.82;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 49], 100), &[], &[(0.0, 1.0), (0.4854, 1.0), (0.8125, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4853, 1.0), (0.8191, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.782, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.7904, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.506, 1.0), (0.7794, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.492, 1.0), (0.7888, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5074, 1.0), (0.8143, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5143, 1.0), (0.7878, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5121, 1.0), (0.7817, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.78, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 30], 100), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8209, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5096, 1.0), (0.8179, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5127, 1.0), (0.7827, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 51], 100), &[], &[(0.0, 1.0), (0.4899, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4929, 1.0), (0.7872, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.487, 1.0), (0.7833, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5131, 1.0), (0.7917, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.8184, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5081, 1.0), (0.8109, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.7822, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.509, 1.0), (0.8133, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::WAVE];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_zigzag_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 19.62, tens: false };
    s.ink.blur = Length { value: 5.122, tens: false };
    s.spray.size = Length { value: 2.055, tens: false };
    s.water_edge.width = Length { value: 3.052, tens: false };
    s.start_end.start_length = Length { value: 20.57, tens: false };
    s.start_end.end_length = Length { value: 19.54, tens: false };
    s.dual.size = Length { value: 30.79, tens: false };
    s.dual.spray.size = Length { value: 2.022, tens: false };
    s.ink.paint_amount = 51.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 102.0;
    s.tip.vertical = false;
    s.stroke.interval = 9.774;
    s.stroke.ribbon = true;
    s.texture.density = 51.0;
    s.texture.scale = 101.5;
    s.start_end.start_percent = 30.3;
    s.start_end.end_percent = 30.75;
    s.correction.stabilization = 2;
    s.correction.by_speed = false;
    s.correction.post_strength = 100.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.13;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.73;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4906, 1.0), (0.786, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.8154, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7789, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.492, 1.0), (0.7852, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5126, 1.0), (0.7911, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.509, 1.0), (0.8115, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4918, 1.0), (0.8208, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4864, 1.0), (0.7834, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4944, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5133, 1.0), (0.8137, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.494, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4894, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.7813, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5089, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4876, 1.0), (0.8205, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.8207, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.7897, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5072, 1.0), (0.7918, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5081, 1.0), (0.8148, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::JAGGED];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_dashed_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 4.884, tens: false };
    s.ink.blur = Length { value: 4.915, tens: false };
    s.spray.size = Length { value: 2.039, tens: false };
    s.water_edge.width = Length { value: 3.051, tens: false };
    s.start_end.start_length = Length { value: 20.43, tens: false };
    s.start_end.end_length = Length { value: 20.22, tens: false };
    s.dual.size = Length { value: 29.42, tens: false };
    s.dual.spray.size = Length { value: 1.942, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.15;
    s.stroke.ribbon = true;
    s.texture.density = 51.0;
    s.texture.scale = 102.6;
    s.start_end.start_percent = 29.59;
    s.start_end.end_percent = 29.53;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.762;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 102.8;
    s.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7792, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4913, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5124, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.8183, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.783, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5119, 1.0), (0.7909, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5137, 1.0), (0.8168, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.506, 1.0), (0.8098, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4938, 1.0), (0.7771, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4911, 1.0), (0.7765, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4878, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.7785, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.488, 1.0), (0.8137, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8145, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.7781, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.8091, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5053, 1.0), (0.7886, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4925, 1.0), (0.7807, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.513, 1.0), (0.7891, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5065, 1.0), (0.7909, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.7887, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4941, 1.0), (0.7905, 0.0), (1.0, 0.0)], &[]);
    s.tip.pictures = vec![tip::DASH];
    s.shown = vec![1000, 20, 1050, 1052, 1020, 40, 1151];
    s
}

fn decoration_dotted_line() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 9.852, tens: false };
    s.ink.blur = Length { value: 4.944, tens: false };
    s.spray.size = Length { value: 10.11, tens: false };
    s.water_edge.width = Length { value: 3.053, tens: false };
    s.start_end.start_length = Length { value: 20.37, tens: false };
    s.start_end.end_length = Length { value: 20.37, tens: false };
    s.dual.size = Length { value: 30.74, tens: false };
    s.dual.spray.size = Length { value: 1.955, tens: false };
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 30.0;
    s.tip.hardness = 81.0;
    s.tip.thickness = 99.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 203.1;
    s.stroke.ribbon = true;
    s.texture.density = 51.0;
    s.texture.scale = 102.9;
    s.start_end.start_percent = 29.48;
    s.start_end.end_percent = 29.44;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.788;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.22;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 49], 100), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.8152, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.512, 1.0), (0.822, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.489, 1.0), (0.823, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4939, 1.0), (0.8191, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.7782, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4914, 1.0), (0.8091, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4864, 1.0), (0.8224, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4947, 1.0), (0.8192, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.509, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7898, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 30], 100), &[], &[(0.0, 1.0), (0.4912, 1.0), (0.8152, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.8156, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.7844, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 51], 100), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.7811, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.787, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.7883, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4879, 1.0), (0.8227, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.7901, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.7816, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5111, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4948, 1.0), (0.815, 0.0), (1.0, 0.0)], &[]);
    s.shown = vec![1000, 20, 1050, 1052, 1020, 1042, 1040, 40, 1151];
    s
}

fn decoration_stars() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 60.69, tens: false };
    s.ink.blur = Length { value: 4.944, tens: false };
    s.spray.size = Length { value: 1.971, tens: false };
    s.water_edge.width = Length { value: 3.076, tens: false };
    s.start_end.start_length = Length { value: 19.44, tens: false };
    s.start_end.end_length = Length { value: 20.43, tens: false };
    s.dual.size = Length { value: 29.47, tens: false };
    s.dual.spray.size = Length { value: 2.046, tens: false };
    s.ink.paint_amount = 49.0;
    s.ink.paint_density = 51.0;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 153.3;
    s.texture.density = 49.0;
    s.texture.scale = 97.19;
    s.start_end.start_percent = 29.19;
    s.start_end.end_percent = 30.79;
    s.correction.stabilization = 5;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 10.21;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.47;
    s.size_effector = curves(
        eff(0xF0, 0xA0, [0, 100, 0, 43], 203),
        &[],
        &[(0.0, 1.0), (0.2967, 1.0), (0.3886, 0.2709), (0.6211, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.7871, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5139, 1.0), (0.7868, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5119, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4889, 1.0), (0.8176, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4891, 1.0), (0.8166, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4949, 1.0), (0.7846, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4911, 1.0), (0.8186, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7892, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5095, 1.0), (0.7829, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5115, 1.0), (0.7909, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.8155, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5146, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4857, 1.0), (0.8084, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4858, 1.0), (0.8215, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5074, 1.0), (0.82, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.7891, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.8226, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.8179, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.8107, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.tip.pictures = vec![tip::STAR];
    s.shown = vec![1000, 30, 20, 1060, 1020, 1042, 1040];
    s
}

fn blend_blend() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 78.79, tens: false };
    s.ink.blur = Length { value: 5.093, tens: false };
    s.spray.size = Length { value: 9.875, tens: false };
    s.water_edge.width = Length { value: 2.962, tens: false };
    s.start_end.start_length = Length { value: 19.43, tens: false };
    s.start_end.end_length = Length { value: 19.76, tens: false };
    s.dual.size = Length { value: 29.66, tens: false };
    s.dual.spray.size = Length { value: 2.05, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.tip.hardness = 1.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.13;
    s.texture.density = 49.0;
    s.texture.scale = 101.2;
    s.start_end.start_percent = 30.44;
    s.start_end.end_percent = 30.52;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 98.0;
    s.dual.stroke.interval = 9.746;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 98.95;
    s.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4881, 1.0), (0.8131, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4917, 1.0), (0.7867, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4889, 1.0), (0.7817, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4948, 1.0), (0.7791, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.486, 1.0), (0.7917, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5121, 1.0), (0.7862, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5144, 1.0), (0.7797, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5121, 1.0), (0.8199, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4933, 1.0), (0.8094, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5106, 1.0), (0.8227, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5055, 1.0), (0.7837, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5088, 1.0), (0.8086, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.7895, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.506, 1.0), (0.7843, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4895, 1.0), (0.8143, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5132, 1.0), (0.8093, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.513, 1.0), (0.8225, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5093, 1.0), (0.7807, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.7915, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5109, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5056, 1.0), (0.7817, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4906, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1085, 1030, 1020];
    s
}

fn blend_blur() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 81.09, tens: false };
    s.ink.blur = Length { value: 4.889, tens: false };
    s.spray.size = Length { value: 10.21, tens: false };
    s.water_edge.width = Length { value: 3.036, tens: false };
    s.start_end.start_length = Length { value: 20.27, tens: false };
    s.start_end.end_length = Length { value: 19.79, tens: false };
    s.dual.size = Length { value: 29.6, tens: false };
    s.dual.spray.size = Length { value: 1.95, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 0.0;
    s.ink.high_quality_blur = true;
    s.tip.hardness = 1.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.interval = 10.23;
    s.texture.density = 49.0;
    s.texture.scale = 97.94;
    s.start_end.start_percent = 30.71;
    s.start_end.end_percent = 29.2;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 103.0;
    s.dual.stroke.interval = 9.858;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.63;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5064, 1.0), (0.8081, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.8207, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5083, 1.0), (0.8082, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.823, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5079, 1.0), (0.8141, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5051, 1.0), (0.7861, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4927, 1.0), (0.8189, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.513, 1.0), (0.8218, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4897, 1.0), (0.8105, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.7859, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4905, 1.0), (0.8225, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4901, 1.0), (0.7857, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.512, 1.0), (0.7888, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5086, 1.0), (0.7809, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.7793, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4918, 1.0), (0.7911, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.8197, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4943, 1.0), (0.8211, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5077, 1.0), (0.7873, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4903, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.7855, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 1091, 1092, 1020];
    s
}

fn blend_smudge() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 30.31, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.spray.size = Length { value: 9.839, tens: false };
    s.water_edge.width = Length { value: 2.965, tens: false };
    s.start_end.start_length = Length { value: 20.39, tens: false };
    s.start_end.end_length = Length { value: 19.53, tens: false };
    s.dual.size = Length { value: 30.82, tens: false };
    s.dual.spray.size = Length { value: 2.032, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 1);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 68.0;
    s.ink.fixed_blur = true;
    s.tip.hardness = 51.0;
    s.tip.thickness = 98.0;
    s.tip.vertical = false;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 2.962;
    s.texture.density = 51.0;
    s.texture.scale = 97.85;
    s.start_end.start_percent = 29.51;
    s.start_end.end_percent = 29.65;
    s.correction.stabilization = 4;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.783;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.15;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5058, 1.0), (0.8129, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5092, 1.0), (0.811, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5103, 1.0), (0.7818, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4936, 1.0), (0.8119, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.512, 1.0), (0.8152, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4907, 1.0), (0.7884, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5143, 1.0), (0.7825, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5124, 1.0), (0.8183, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4937, 1.0), (0.8148, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5082, 1.0), (0.7801, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4915, 1.0), (0.8126, 0.0), (1.0, 0.0)], &[]);
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4909, 1.0), (0.7866, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5113, 1.0), (0.7834, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5097, 1.0), (0.813, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5112, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5066, 1.0), (0.8133, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5073, 1.0), (0.8112, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4883, 1.0), (0.7831, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5064, 1.0), (0.7817, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.8175, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4908, 1.0), (0.8148, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.81, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.shown = vec![1000, 10, 1085, 1030];
    s
}

fn blend_bristle_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 102.3, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.spray.size = Length { value: 2.047, tens: false };
    s.water_edge.width = Length { value: 2.95, tens: false };
    s.start_end.start_length = Length { value: 20.28, tens: false };
    s.start_end.end_length = Length { value: 19.69, tens: false };
    s.dual.size = Length { value: 29.31, tens: false };
    s.dual.spray.size = Length { value: 2.029, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 2;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 72.0;
    s.jitter.per_dab = true;
    s.anti_aliasing = AntiAliasing::from_code(1);
    s.tip.hardness = 1.0;
    s.tip.thickness = 101.0;
    s.tip.vertical = false;
    s.tip.flow = 30.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 1.457;
    s.texture.density = 49.0;
    s.texture.scale = 97.91;
    s.water_edge.opacity = 10.0;
    s.start_end.start_percent = 30.62;
    s.start_end.end_percent = 30.67;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 10.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.813;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.88;
    s.size_effector =
        curves(eff(0x1F0, 0x10, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.523, 1.0), (0.8097, 0.0), (1.0, 0.0)], &[]);
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5142, 1.0), (0.8185, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4887, 1.0), (0.7776, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4942, 1.0), (0.7858, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5137, 1.0), (0.8142, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4893, 1.0), (0.8171, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4924, 1.0), (0.8116, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5124, 1.0), (0.7861, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5069, 1.0), (0.7787, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5062, 1.0), (0.8198, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x10, [0, 100, 0, 0], 100),
        &[],
        &[(0.0, 1.0), (0.5025, 1.0), (0.8089, 0.0), (1.0, 0.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4871, 1.0), (0.8143, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4903, 1.0), (0.813, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5059, 1.0), (0.821, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4866, 1.0), (0.81, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5117, 1.0), (0.7826, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.8174, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4907, 1.0), (0.8201, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4867, 1.0), (0.8229, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4947, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4856, 1.0), (0.777, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5122, 1.0), (0.823, 0.0), (1.0, 0.0)], &[]);
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::BLOTCHES];
    s.shown = vec![1000, 1085, 1020, 50];
    s
}

fn blend_wet_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 153.0, tens: false };
    s.ink.blur = Length { value: 0.0, tens: false };
    s.spray.size = Length { value: 10.26, tens: false };
    s.water_edge.width = Length { value: 3.056, tens: false };
    s.start_end.start_length = Length { value: 20.34, tens: false };
    s.start_end.end_length = Length { value: 19.65, tens: false };
    s.dual.size = Length { value: 30.6, tens: false };
    s.dual.spray.size = Length { value: 2.055, tens: false };
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.brightness_correction = 1;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.colour_stretch = 25.0;
    s.anti_aliasing = AntiAliasing::from_code(0);
    s.tip.hardness = 1.0;
    s.tip.thickness = 97.0;
    s.tip.vertical = false;
    s.tip.flow = 49.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 19.52;
    s.texture.density = 49.0;
    s.texture.scale = 97.37;
    s.start_end.start_percent = 29.25;
    s.start_end.end_percent = 30.78;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.taper = 0.0;
    s.correction.snap = false;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.793;
    s.dual.texture.density = 51.0;
    s.dual.texture.scale = 97.64;
    s.size_effector = curves(
        eff(0x1F0, 0x30, [0, 100, 0, 0], 291),
        &[],
        &[(0.0, 1.0), (0.2236, 0.9243), (0.4892, 0.1424), (0.6847, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4874, 1.0), (0.8214, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_amount_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4898, 1.0), (0.8165, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4872, 1.0), (0.7804, 0.0), (1.0, 0.0)], &[]);
    s.ink.blur_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4886, 1.0), (0.7879, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.512, 1.0), (0.7808, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4915, 1.0), (0.8183, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4897, 1.0), (0.8201, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5116, 1.0), (0.8158, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.7775, 0.0), (1.0, 0.0)], &[]);
    s.tip.flow_effector = curves(
        eff(0x1F0, 0x30, [0, 74, 0, 0], 100),
        &[],
        &[(0.0, 0.0), (0.2972, 0.0466), (0.5209, 1.0), (1.0, 1.0)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5114, 1.0), (0.8223, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4923, 1.0), (0.821, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0x1F0, 0x80, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5057, 1.0), (0.7824, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0x1F0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5075, 1.0), (0.809, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5141, 1.0), (0.8134, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.7788, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5087, 1.0), (0.8159, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4882, 1.0), (0.7862, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.486, 1.0), (0.8134, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5101, 1.0), (0.7885, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.514, 1.0), (0.8208, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 100.0 };
    s.spray.direction = Direction { angle: 0.0, sources: 0x3, random: 100.0 };
    s.tip.pictures = vec![tip::FIBRE];
    s.shown = vec![1000, 1085, 1020];
    s
}

fn blend_grain_blender() -> BrushSettings {
    let mut s = base(ToolKind::Brush);
    s.size = Length { value: 98.58, tens: false };
    s.ink.blur = Length { value: 4.912, tens: false };
    s.spray.size = Length { value: 7.861, tens: false };
    s.water_edge.width = Length { value: 0.1013, tens: true };
    s.water_edge.blur = Length { value: 4.94, tens: false };
    s.start_end.start_length = Length { value: 19.5, tens: false };
    s.start_end.end_length = Length { value: 19.48, tens: false };
    s.dual.size = Length { value: 29.36, tens: false };
    s.dual.spray.size = Length { value: 1.979, tens: false };
    s.ink.opacity = 82.0;
    s.ink.mixing = ColourMixing::from_codes(1, 0);
    s.ink.perceptual = true;
    s.ink.paint_amount = 0.0;
    s.ink.paint_density = 0.0;
    s.ink.fixed_blur = true;
    s.tip.thickness = 103.0;
    s.tip.vertical = false;
    s.tip.flow = 60.0;
    s.spray.density = 4.0;
    s.stroke.gap = Gap::from_code(0);
    s.stroke.interval = 25.36;
    s.texture.density = 81.0;
    s.texture.invert = true;
    s.texture.scale = 56.59;
    s.texture.mode = TextureMode::from_code(3);
    s.water_edge.on = true;
    s.water_edge.opacity = 10.0;
    s.water_edge.darkness = 10.0;
    s.water_edge.after_stroke = true;
    s.start_end.by_speed = false;
    s.start_end.start = false;
    s.start_end.start_percent = 30.5;
    s.start_end.end = false;
    s.start_end.end_percent = 29.3;
    s.correction.stabilization = 0;
    s.correction.by_speed = false;
    s.correction.post_strength = 2.0;
    s.correction.taper = 0.0;
    s.dual.tip.thickness = 102.0;
    s.dual.stroke.interval = 9.781;
    s.dual.texture.density = 49.0;
    s.dual.texture.scale = 97.82;
    s.size_effector = curves(
        eff(0xF0, 0x10, [0, 0, 0, 0], 100),
        &[(0.0, 0.0), (0.523, 0.7625), (0.8262, 1.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4868, 1.0), (0.7695, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.opacity_effector = curves(
        eff(0xF0, 0x50, [0, 100, 71, 0], 500),
        &[],
        &[(0.0, 1.0), (0.4912, 1.0), (0.7879, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.paint_amount_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.506, 1.0), (0.8205, 0.0), (1.0, 0.0)], &[]);
    s.ink.paint_density_effector = curves(
        eff(0xF0, 0x0, [0, 100, 0, 0], 500),
        &[(0.0, 0.0), (0.2135, 0.0), (0.7605, 0.0), (1.0, 1.0)],
        &[(0.0, 1.0), (0.4865, 1.0), (0.8192, 0.0), (1.0, 0.0)],
        &[],
    );
    s.ink.blur_effector =
        curves(eff(0xF0, 0x10, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5054, 1.0), (0.8146, 0.0), (1.0, 0.0)], &[]);
    s.jitter.hue_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.5126, 1.0), (0.7815, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.saturation_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4864, 1.0), (0.8227, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.luminosity_effector = curves(
        eff(0xF0, 0x80, [0, 100, 0, -100], 500),
        &[],
        &[(0.0, 1.0), (0.4923, 1.0), (0.816, 0.0), (1.0, 0.0)],
        &[],
    );
    s.jitter.sub_colour_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5098, 1.0), (0.8125, 0.0), (1.0, 0.0)], &[]);
    s.tip.thickness_effector = curves(
        eff(0xF0, 0x10, [0, 0, 37, 43], 100),
        &[],
        &[(0.0, 0.0), (0.509, 1.0), (0.8129, 1.0), (1.0, 0.5053)],
        &[],
    );
    s.tip.flow_effector = curves(
        eff(0xF0, 0x10, [0, 0, 74, 87], 100),
        &[(0.0, 0.0), (0.3306, 0.2333), (0.8304, 1.0), (1.0, 1.0)],
        &[(0.0, 0.0), (0.5126, 1.0), (0.8139, 1.0), (1.0, 0.487)],
        &[],
    );
    s.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.5067, 1.0), (0.7818, 0.0), (1.0, 0.0)], &[]);
    s.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4919, 1.0), (0.7857, 0.0), (1.0, 0.0)], &[]);
    s.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 0, 0, 0], 100), &[], &[(0.0, 1.0), (0.4904, 1.0), (0.8164, 0.0), (1.0, 0.0)], &[]);
    s.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4868, 1.0), (0.7838, 0.0), (1.0, 0.0)], &[]);
    s.dual.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4865, 1.0), (0.7837, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.thickness_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4861, 1.0), (0.7783, 0.0), (1.0, 0.0)], &[]);
    s.dual.tip.flow_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5136, 1.0), (0.8186, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.size_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5093, 1.0), (0.7832, 0.0), (1.0, 0.0)], &[]);
    s.dual.spray.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.5145, 1.0), (0.7884, 0.0), (1.0, 0.0)], &[]);
    s.dual.stroke.interval_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.491, 1.0), (0.8219, 0.0), (1.0, 0.0)], &[]);
    s.dual.texture.density_effector =
        curves(eff(0xF0, 0x0, [0, 100, 0, 0], 500), &[], &[(0.0, 1.0), (0.4892, 1.0), (0.7868, 0.0), (1.0, 0.0)], &[]);
    s.tip.direction = Direction { angle: 0.0, sources: 0x83, random: 82.0 };
    s.tip.pictures = vec![tip::INKED_NIB];
    s.texture.paper = Some(paper::IMPASTO);
    s.shown = vec![1000, 10, 1085, 100, 110, 120, 1201, 1202, 1203];
    s
}
