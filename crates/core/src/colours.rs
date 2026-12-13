//! The colour sets and the colour history: the Color Set palette's sets of tiles (one chosen,
//! colours added in front of the chosen tile, replaced or deleted; sets made, copied, deleted,
//! renamed and ordered in the edit dialog) and the Color History palette's recent drawing colours,
//! newest first, the Intermediate Color palette's four corners and grid, and the Approximate Color
//! palette's grid and spreads. All are kept between launches.

use craftstudiopaint_engine::colour::Rgba;

/// The standard sets' colours (the measured sets, in their order: plain colour values), eight to a
/// row. A clear tile is `CLEAR`.
pub const BASIC: [u32; 48] = [
    0x000000, 0xFFFFFF, 0xFF3264, 0xFF5A50, 0xFF824B, 0xC37822, 0xFFC33C, 0xFFFAC8, //
    0xFFFF32, 0xCDFF7D, 0x87E169, 0x2DA023, 0x1E6437, 0x37AA87, 0x23E1D7, 0x91F5FF, //
    0xBFEBFF, 0x7DCDFF, 0x329BF0, 0x2D6EDC, 0x1941DC, 0x5A5FFF, 0x5A40D7, 0xB987FF, //
    0x912DCD, 0xF08CFF, 0xFFBEFA, 0xFF5AC3, 0xAF3C64, 0xAF7D78, 0x734B3C, 0x4B3723, //
    0xD7825F, 0xF0B091, 0xFFCDC3, 0xFFE1D7, 0xFFEBD7, 0xFFD7B4, 0xF0B98C, 0xD7915A, //
    0xE65569, 0xFF8C8C, 0xFFA591, 0xD7AAA5, 0xDAA3AE, 0xAAA5D2, 0xAF9B87, 0x8C8782,
];

/// The second standard set (measured: loaded after the first at the first start).
pub const ADDITIONAL: [u32; 371] = [
    0xFF0000, 0xFFFF00, 0x00FF00, 0x00FFFF, 0x0000FF, 0xFF00FF, 0x000000, 0xE50010, //
    0xFEF000, 0x009943, 0x00A0E8, 0x1C1F88, 0xE4007E, CLEAR, 0xFEFEFE, 0xF3F3F3, //
    0xE6E6E6, 0xD9D9D9, 0xCCCCCC, 0xBFBFBF, 0xB3B3B3, 0xA6A6A6, 0x9A9A9A, 0x8D8D8D, //
    0x7F7F7F, 0x737373, 0x676767, 0x5A5A5A, 0x4D4D4D, 0x414141, 0x333333, 0x262626, //
    0x1A1A1A, 0x0C0C0C, 0x000000, 0x550000, 0x7D0000, 0xA40001, 0xE60013, 0xEC6841, //
    0xF6B380, 0xFAD6AD, 0x571F00, 0x7F2E00, 0xA84200, 0xEB6101, 0xF19149, 0xF6B380, //
    0xFCDCB6, 0x5B3600, 0x834F00, 0xAD6B00, 0xF39800, 0xF7B551, 0xFACC89, 0xFDEABD, //
    0x625B00, 0x8A8100, 0xB7AB00, 0xFFF100, 0xFFF45C, 0xFFF899, 0xFFFDCA, 0x2D4200, //
    0x496A00, 0x648C0D, 0x8FC41F, 0xB3D465, 0xCCE199, 0xEAF3CA, 0x00370C, 0x005F16, //
    0x0D7D25, 0x24AC39, 0x7FC269, 0xACD598, 0xD7EEC9, 0x002E11, 0x005620, 0x007130, //
    0x009944, 0x31B16C, 0x8AC998, 0xBEE8C9, 0x00302D, 0x005853, 0x00736D, 0x009E97, //
    0x12B4B1, 0x85CCC9, 0xBAEAE8, 0x003D5A, 0x005982, 0x0075A9, 0x00A1E9, 0x00B7EE, //
    0x7FCEF4, 0xB5EBFB, 0x00203F, 0x003567, 0x004A86, 0x0069B7, 0x448AC9, 0x89ABDA, //
    0xBDD7F0, 0x000F30, 0x001D58, 0x002F73, 0x00479D, 0x556FB5, 0x8D97CB, 0xC1C9E9, //
    0x020024, 0x05004C, 0x110B64, 0x1E2188, 0x5F52A0, 0x8F82BC, 0xC3B8E1, 0x160022, //
    0x32004A, 0x450062, 0x601986, 0x8957A1, 0xAA89BE, 0xD6BDE2, 0x280023, 0x500047, //
    0x6A005F, 0x930883, 0xAD5DA1, 0xC491BF, 0xE5C4E2, 0x56002D, 0x7E0043, 0xA4005B, //
    0xE4007F, 0xEA68A2, 0xF19FC2, 0xFACEE4, 0x550017, 0x7D0023, 0xA40036, 0xE50050, //
    0xEB6877, 0xF29C9F, 0xFACCCE, 0x451B1B, 0x652828, 0x843435, 0xB94953, 0xCA8672, //
    0xDAAA96, 0xEBD1BF, 0x462A1B, 0x663E28, 0x875535, 0xBD7A4C, 0xD09E79, 0xDFBA9E, //
    0xEFDCC7, 0x49371D, 0x694F29, 0x8B6B37, 0xC3974D, 0xD6B37F, 0xE4CAA6, 0xF1E6CC, //
    0x4F4B1F, 0x6F6A2C, 0x938D3A, 0xCDC651, 0xDFD989, 0xEBE7B2, 0xF5F3D6, 0x2A3515, //
    0x455521, 0x5F7334, 0x89A451, 0xACBE82, 0xC7D3AA, 0xE5EBD3, 0x112D17, 0x1E4D29, //
    0x2F673B, 0x4C9156, 0x8CB180, 0xB1C9A6, 0xD9E7D1, 0x0E2517, 0x1B452B, 0x245B3B, //
    0x317B51, 0x569874, 0x99BDA1, 0xC7E0CE, 0x0F2725, 0x1C4744, 0x255D5A, 0x327F7B, //
    0x449492, 0x96BEBC, 0xC5E1DF, 0x1D3A49, 0x295569, 0x366E88, 0x4A98BB, 0x4CA4BF, //
    0x9DC8DD, 0xC6E4EE, 0x142333, 0x213A53, 0x2B4E6C, 0x3A6D93, 0x698EAF, 0x9CAFCA, //
    0xC8D7E6, 0x0F1627, 0x1C2A47, 0x253C5D, 0x32547E, 0x6E7CA2, 0x9BA1BF, 0xCACFE2, //
    0x0C0B1D, 0x1A183D, 0x292653, 0x3D3E73, 0x6D6691, 0x9790B1, 0xC7C1D9, 0x160B1C, //
    0x30173C, 0x401F4F, 0x5D3971, 0x856A93, 0xA895B4, 0xD4C5DB, 0x210D1E, 0x41193C, //
    0x55214F, 0x783370, 0x9E7297, 0xBA9CB7, 0xDFCBDD, 0x451B31, 0x652848, 0x843460, //
    0xB74986, 0xD18BAA, 0xE1B3C6, 0xF2D8E5, 0x451B26, 0x652839, 0x84344E, 0xB84970, //
    0xD18B93, 0xE1B1B2, 0xF1D6D7, 0x3D2626, 0x593838, 0x754A4A, 0xA3676D, 0xB99388, //
    0xCDB1A6, 0xE3D3C9, 0x3E2F27, 0x5A4439, 0x775C4B, 0xA7836B, 0xBFA38F, 0xD3BDAE, //
    0xE8DCD0, 0x413729, 0x5D4F3A, 0x7B6A4E, 0xAC946D, 0xC5B194, 0xD8C9B4, 0xEAE3D4, //
    0x46432C, 0x625F3E, 0x827E52, 0xB5B173, 0xCECA9E, 0xE0DDBF, 0xEFEDDC, 0x292F1D, //
    0x424B2F, 0x5C6745, 0x859467, 0xA8B391, 0xC4CBB3, 0xE3E7D8, 0x19281C, 0x2B4430, //
    0x3D5C44, 0x5E8463, 0x92A88C, 0xB5C3AE, 0xDAE3D6, 0x142119, 0x263D2F, 0x33513F, //
    0x456D56, 0x668B77, 0xA1B6A5, 0xCDDCD1, 0x162321, 0x283F3D, 0x345250, 0x47706D, //
    0x598583, 0x9FB7B5, 0xCBDCDA, 0x293841, 0x3A525D, 0x4C6A78, 0x6992A5, 0x6B9AA9, //
    0xACC5D1, 0xCFE1E7, 0x1C242D, 0x2F3C4A, 0x3D5060, 0x526D82, 0x7B8FA2, 0xA6B1C1, //
    0xCFD8E1, 0x161923, 0x282F3F, 0x344052, 0x46586F, 0x7A8298, 0xA3A6B8, 0xCFD2DE, //
    0x10101A, 0x232236, 0x34324B, 0x4B4B69, 0x747089, 0x9B97AB, 0xCAC6D5, 0x150F19, //
    0x2E2135, 0x3E2C46, 0x5B4766, 0x83738B, 0xA79CAE, 0xD2CAD7, 0x1E131C, 0x3A2437, //
    0x4B2F47, 0x6B4666, 0x967C92, 0xB5A3B3, 0xDCD0DA, 0x3D2632, 0x593849, 0x754A61, //
    0xA26787, 0xC49CAE, 0xD8BDC8, 0xEDDDE3, 0x3D262C, 0x593841, 0x754A58, 0xA2677B, //
    0xC49CA1, 0xD8BCBC, 0xECDCDC,
];

/// A clear tile (no colour; choosing it leaves the drawing colour as it is).
pub const CLEAR: u32 = 0x0100_0000;

/// The standard sets' names (measured).
pub const BASIC_NAME: &str = "Default color set";
pub const ADDITIONAL_NAME: &str = "Additional color set";

/// How many colours a set may hold, and how many the history keeps.
pub const MAX_SET: usize = 4096;
pub const MAX_HISTORY: usize = 1000;

/// One set of colour tiles.
#[derive(Clone, Debug, PartialEq)]
pub struct ColourSet {
    pub name: String,
    /// `0xRRGGBB` each.
    pub colours: Vec<u32>,
    /// Each tile's name in the tiles' order (empty: none; it may run short, the rest unnamed).
    pub names: Vec<String>,
}

impl ColourSet {
    /// A set of unnamed tiles.
    pub fn new(name: &str, colours: Vec<u32>) -> ColourSet {
        ColourSet { name: name.to_owned(), colours, names: Vec::new() }
    }

    /// The standard set, its first two tiles named (measured).
    pub fn basic() -> ColourSet {
        ColourSet { names: vec!["Black".to_owned(), "White".to_owned()], ..ColourSet::new(BASIC_NAME, BASIC.to_vec()) }
    }

    pub fn additional() -> ColourSet {
        ColourSet::new(ADDITIONAL_NAME, ADDITIONAL.to_vec())
    }

    /// The names for a set kept before tiles had names: the standard set's when it is that set
    /// (its name, and its first tiles the named ones as they started), else none.
    pub fn names_before_naming(name: &str, colours: &[u32]) -> Vec<String> {
        let basic = ColourSet::basic();
        let named = basic.names.len();
        if name == BASIC_NAME && colours.get(..named).is_some_and(|c| Some(c) == basic.colours.get(..named)) {
            basic.names
        } else {
            Vec::new()
        }
    }

    /// Tile `i`'s name, when it has one.
    pub fn tile_name(&self, i: usize) -> Option<&str> {
        self.names.get(i).map(String::as_str).filter(|n| !n.is_empty() && i < self.colours.len())
    }

    /// The names as long as the tiles, for an edit of both.
    fn names_as_tiles(&mut self) -> &mut Vec<String> {
        self.names.resize(self.colours.len(), String::new());
        &mut self.names
    }
}

/// How the Intermediate Color palette's grid is divided (its menu, measured): so many tiles across and
/// down, stretched over the palette (10 x 10 ticked at first), or tiles of a size (7, 10 or 15 pt), as
/// many as fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlendGrid {
    Divided(u8),
    Tiles(u8),
}

impl BlendGrid {
    /// The menu's choices in its order.
    pub const ALL: [BlendGrid; 6] = [
        BlendGrid::Divided(10),
        BlendGrid::Divided(20),
        BlendGrid::Divided(30),
        BlendGrid::Tiles(7),
        BlendGrid::Tiles(10),
        BlendGrid::Tiles(15),
    ];

    /// How it is kept: "10x10", "20x20", "30x30", "7pt", "10pt" or "15pt".
    pub fn key(self) -> String {
        match self {
            BlendGrid::Divided(n) => format!("{n}x{n}"),
            BlendGrid::Tiles(pt) => format!("{pt}pt"),
        }
    }

    pub fn from_key(k: &str) -> Option<BlendGrid> {
        BlendGrid::ALL.into_iter().find(|g| g.key() == k)
    }

    /// The grid's tiles across and down in `w` x `h` (any length unit with `pt` the length of a point):
    /// a division as it is; tiles of a size as many as fit, at least five each way (ours: the
    /// tablet library's floor of five).
    pub fn cells(self, w: f32, h: f32, pt: f32) -> (usize, usize) {
        match self {
            BlendGrid::Divided(n) => (usize::from(n.max(1)), usize::from(n.max(1))),
            BlendGrid::Tiles(size) => {
                let side = (f32::from(size) * pt).max(1e-3);
                // (a hair over before the floor, so a room of whole tiles isn't one short by rounding)
                let fit = |len: f32| if len.is_finite() { ((len / side + 1e-3).floor() as usize).max(5) } else { 5 };
                (fit(w), fit(h))
            }
        }
    }

    /// The Approximate Color palette's tiles across and down in `w` x `h`: a division one more each
    /// way, so one is the middle (measured: 11 x 11 under 10-by-10); tiles of a size as many as fit,
    /// one fewer when that is even (ours: not measured).
    pub fn odd_cells(self, w: f32, h: f32, pt: f32) -> (usize, usize) {
        match self {
            BlendGrid::Divided(n) => (usize::from(n.max(1)) + 1, usize::from(n.max(1)) + 1),
            BlendGrid::Tiles(_) => {
                let (c, r) = self.cells(w, h, pt);
                let odd = |n: usize| if n.is_multiple_of(2) { n.saturating_sub(1).max(1) } else { n };
                (odd(c), odd(r))
            }
        }
    }

    /// How far apart `n` tiles stand along a room `len` long, and how far in the first starts, on
    /// whole device pixels (`density` of them a unit; `pt` the length of a point): a division's the
    /// room's share in whole pixels, a tile size's its points rounded to pixels, the tiles centred in
    /// the room by whole pixels (measured at 150 %: 20 tiles across 270 px 13 px apart from 5 px in).
    pub fn spacing(self, len: f32, n: usize, pt: f32, density: f32) -> (f32, f32) {
        let d = if density > 0.0 && density.is_finite() { density } else { 1.0 };
        let room = if len.is_finite() { (len * d + 1e-3).floor().max(0.0) } else { 0.0 };
        let n = n.max(1) as f32;
        let pitch = match self {
            BlendGrid::Divided(_) => (room / n).floor(),
            BlendGrid::Tiles(size) => (f32::from(size) * pt * d).round(),
        }
        .max(1.0);
        let from = ((room - pitch * n) / 2.0).floor().max(0.0);
        (pitch / d, from / d)
    }
}

/// The Intermediate Color palette: its corners (top left, top right, bottom left, bottom right, `0xRRGGBB`;
/// white, red, white and black at first, as the reference's first settings hold them), its grid, whether
/// the grid's lines show, and the tile last taken (its row and column).
#[derive(Clone, Debug, PartialEq)]
pub struct Blend {
    pub corners: [u32; 4],
    pub grid: BlendGrid,
    pub lines: bool,
    pub chosen: Option<(usize, usize)>,
}

impl Default for Blend {
    fn default() -> Blend {
        Blend {
            corners: [0xFFFFFF, 0xFF0000, 0xFFFFFF, 0x000000],
            grid: BlendGrid::Divided(10),
            lines: true,
            chosen: None,
        }
    }
}

/// The Intermediate Color palette's tiles, `rows` x `cols` row by row from the top left, mixed from the
/// four `corners` (top left, top right, bottom left, bottom right) as measured to the level on every
/// tile: each column's top and bottom colours first, the top corners and the bottom ones mixed by the
/// column's share j / cols (the left corner's weight 1 - j / cols) and rounded to 8 bits, then each tile
/// between its column's two by the row's share i / rows, rounded again; plain 8-bit sRGB, a half
/// rounding up. So the first tile is the top left corner's colour and the last stops a share short of
/// the bottom right's.
pub fn blend_tiles(corners: [u32; 4], rows: usize, cols: usize) -> Vec<u32> {
    let rows = rows.max(1);
    let cols = cols.max(1);
    let channels = |c: u32| [f64::from((c >> 16) & 0xFF), f64::from((c >> 8) & 0xFF), f64::from(c & 0xFF)];
    let [tl, tr, bl, br] = corners.map(channels);
    // a half rounding up, onto 8 bits
    let level = |v: f64| (v + 0.5).floor().clamp(0.0, 255.0);
    let mix = |a: [f64; 3], b: [f64; 3], s: f64| {
        let t = 1.0 - s;
        [level(s * a[0] + t * b[0]), level(s * a[1] + t * b[1]), level(s * a[2] + t * b[2])]
    };
    let step_across = 1.0 / cols as f64;
    let step_down = 1.0 / rows as f64;
    let columns: Vec<([f64; 3], [f64; 3])> = (0..cols)
        .map(|j| {
            let s = 1.0 - j as f64 * step_across;
            (mix(tl, tr, s), mix(bl, br, s))
        })
        .collect();
    let mut out = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        let s = 1.0 - i as f64 * step_down;
        for (top, bottom) in &columns {
            let c = mix(*top, *bottom, s);
            out.push(((c[0] as u32) << 16) | ((c[1] as u32) << 8) | c[2] as u32);
        }
    }
    out
}

/// How far the Approximate Color palette's grid spreads value and saturation at first: its sliders'
/// measured 40 %, which the 121 measured tiles pin between 0.39966 and 0.39968 of the whole (a hair
/// under 0.4; exactly 0.4 leaves one tile a level dark).
pub const APPROX_RANGE: f64 = 0.39967;

/// The Approximate Color palette: its grid (the Intermediate palette's choices), whether its lines
/// show, how far it spreads value across and saturation down (0 to 1), the colour it was last made
/// from, the colour last taken from it and that tile (its row and column).
#[derive(Clone, Debug, PartialEq)]
pub struct Approx {
    pub grid: BlendGrid,
    pub lines: bool,
    pub v_range: f64,
    pub s_range: f64,
    pub base: u32,
    pub taken: Option<u32>,
    pub chosen: Option<(usize, usize)>,
}

impl Default for Approx {
    fn default() -> Approx {
        // measured: 10-by-10 and Show grid ticked at first, both sliders at 40 %
        Approx {
            grid: BlendGrid::Divided(10),
            lines: true,
            v_range: APPROX_RANGE,
            s_range: APPROX_RANGE,
            base: 0,
            taken: None,
            chosen: None,
        }
    }
}

impl Approx {
    /// The colour the grid is made from and its framed tile, `current` (`0xRRGGBB`) in use: the grid
    /// follows the colour in use with its middle framed, except while that colour is the one last
    /// taken from it (measured: a tile pressed moves the frame and leaves the grid as it was).
    pub fn view(&self, current: u32, rows: usize, cols: usize) -> (u32, Option<(usize, usize)>) {
        let current = current & 0xFF_FFFF;
        if self.taken == Some(current) { (self.base, self.chosen) } else { (current, Some((rows / 2, cols / 2))) }
    }
}

/// The Approximate Color palette's tiles, `rows` x `cols` row by row from the top left, around `base`
/// (`0xRRGGBB`, the middle tile): its hue kept, the value stepping `v_range / cols` a tile across
/// (darker to the left) and the saturation `s_range / rows` a tile down (less at the top), each clamped
/// to 0-1 (ours: past the ends not measured); worked out in doubles, each channel's 16 bits cut to 8 by
/// dropping the low byte (measured to the level on all 121 tiles of a 10-by-10 grid).
pub fn approx_tiles(base: u32, rows: usize, cols: usize, v_range: f64, s_range: f64) -> Vec<u32> {
    let (rows, cols) = (rows.max(1), cols.max(1));
    let [r, g, b] = [16, 8, 0].map(|s| f64::from((base >> s) & 0xFF) / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let c = hi - lo;
    let hue = if c <= 0.0 {
        0.0
    } else if hi <= r {
        ((g - b) / c).rem_euclid(6.0)
    } else if hi <= g {
        (b - r) / c + 2.0
    } else {
        (r - g) / c + 4.0
    };
    let sat = if hi > 0.0 { c / hi } else { 0.0 };
    let level = |x: f64| ((x.clamp(0.0, 1.0) * 65535.0) as u32) >> 8;
    let (mid_row, mid_col) = ((rows / 2) as f64, (cols / 2) as f64);
    let mut out = Vec::with_capacity(rows * cols);
    for i in 0..rows {
        let s = (sat + (i as f64 - mid_row) * s_range / rows as f64).clamp(0.0, 1.0);
        for j in 0..cols {
            let v = (hi + (j as f64 - mid_col) * v_range / cols as f64).clamp(0.0, 1.0);
            let [r, g, b] = hsv_rgb(hue, s, v);
            out.push((level(r) << 16) | (level(g) << 8) | level(b));
        }
    }
    out
}

/// A colour from its hue (0-6, a sixth of the circle a unit), saturation and value (0-1).
fn hsv_rgb(h: f64, s: f64, v: f64) -> [f64; 3] {
    let sector = h.rem_euclid(6.0);
    let i = sector.floor();
    let f = sector - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as u8 {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

/// The sets, the one shown, its chosen tile, the history, and the Intermediate and Approximate Color
/// palettes.
#[derive(Clone, Debug, PartialEq)]
pub struct Colours {
    pub sets: Vec<ColourSet>,
    pub current: usize,
    pub chosen: Option<usize>,
    /// Newest first, `0xRRGGBB` each.
    pub history: Vec<u32>,
    pub blend: Blend,
    pub approx: Approx,
}

impl Default for Colours {
    fn default() -> Colours {
        // measured: both standard sets at the first start, the first shown
        Colours {
            sets: vec![ColourSet::basic(), ColourSet::additional()],
            current: 0,
            chosen: None,
            history: Vec::new(),
            blend: Blend::default(),
            approx: Approx::default(),
        }
    }
}

fn hex(c: Rgba) -> u32 {
    c.clamped().rgb_hex()
}

impl Colours {
    /// The set shown.
    pub fn set(&self) -> Option<&ColourSet> {
        self.sets.get(self.current)
    }

    fn set_mut(&mut self) -> Option<&mut ColourSet> {
        self.sets.get_mut(self.current)
    }

    /// Chooses tile `i` of the shown set; its colour, if there is one.
    pub fn choose(&mut self, i: usize) -> Option<u32> {
        let c = self.set().and_then(|s| s.colours.get(i)).copied()?;
        self.chosen = Some(i);
        Some(c)
    }

    /// Adds `colour` in front of the chosen tile (at the end when none is chosen), the new tile
    /// chosen.
    pub fn add(&mut self, colour: Rgba) -> bool {
        let chosen = self.chosen;
        let Some(s) = self.set_mut() else { return false };
        if s.colours.len() >= MAX_SET {
            return false;
        }
        let at = chosen.filter(|i| *i < s.colours.len()).unwrap_or(s.colours.len());
        s.names_as_tiles().insert(at, String::new());
        s.colours.insert(at, hex(colour));
        self.chosen = Some(at);
        true
    }

    /// The chosen tile takes `colour`, its name gone with its old colour (ours).
    pub fn replace(&mut self, colour: Rgba) -> bool {
        let Some(i) = self.chosen else { return false };
        let c = hex(colour);
        let Some(s) = self.set_mut() else { return false };
        match s.colours.get_mut(i) {
            Some(t) if *t != c => {
                *t = c;
                if let Some(n) = s.names.get_mut(i) {
                    n.clear();
                }
                true
            }
            _ => false,
        }
    }

    /// Names the chosen tile (an empty name: none again).
    pub fn name_tile(&mut self, name: &str) -> bool {
        let Some(i) = self.chosen else { return false };
        let Some(s) = self.set_mut() else { return false };
        if i >= s.colours.len() || s.tile_name(i).unwrap_or_default() == name {
            return false;
        }
        if let Some(n) = s.names_as_tiles().get_mut(i) {
            name.clone_into(n);
        }
        true
    }

    /// Deletes the chosen tile (the next one, else the last, chosen after).
    pub fn delete(&mut self) -> bool {
        let Some(i) = self.chosen else { return false };
        let Some(s) = self.set_mut() else { return false };
        if i >= s.colours.len() {
            return false;
        }
        s.names_as_tiles().remove(i);
        s.colours.remove(i);
        let n = s.colours.len();
        self.chosen = if n == 0 { None } else { Some(i.min(n - 1)) };
        true
    }

    /// Moves tile `from` of the shown set to slot `to` (before the tile there; the set's length
    /// puts it last); the chosen tile stays chosen where it goes.
    pub fn move_tile(&mut self, from: usize, to: usize) -> bool {
        let chosen = self.chosen;
        let Some(s) = self.set_mut() else { return false };
        let n = s.colours.len();
        if from >= n {
            return false;
        }
        let at = if to > from { to.min(n) - 1 } else { to };
        if at == from {
            return false;
        }
        let names = s.names_as_tiles();
        let name = names.remove(from);
        names.insert(at, name);
        let c = s.colours.remove(from);
        s.colours.insert(at, c);
        self.chosen = chosen.map(|k| match k {
            k if k == from => at,
            k if from < k && k <= at => k - 1,
            k if at <= k && k < from => k + 1,
            k => k,
        });
        true
    }

    /// Shows set `i`.
    pub fn show_set(&mut self, i: usize) -> bool {
        if i >= self.sets.len() || i == self.current {
            return false;
        }
        self.current = i;
        self.chosen = None;
        true
    }

    /// A new empty set named `name` after the shown one, shown.
    pub fn new_set(&mut self, name: &str) -> bool {
        let name = name.trim();
        if name.is_empty() {
            return false;
        }
        let at = (self.current + 1).min(self.sets.len());
        self.sets.insert(at, ColourSet::new(name, Vec::new()));
        self.current = at;
        self.chosen = None;
        true
    }

    /// The first standard set added again after the shown one.
    pub fn add_basic_set(&mut self) {
        let at = (self.current + 1).min(self.sets.len());
        self.sets.insert(at, ColourSet::basic());
        self.current = at;
        self.chosen = None;
    }

    /// A copy of the shown set after it, named with " copy".
    pub fn duplicate_set(&mut self) -> bool {
        let Some(s) = self.set().cloned() else { return false };
        let at = self.current + 1;
        self.sets.insert(at, ColourSet { name: format!("{} copy", s.name), ..s });
        self.current = at;
        self.chosen = None;
        true
    }

    /// Deletes the shown set; the last one stays.
    pub fn delete_set(&mut self) -> bool {
        if self.sets.len() <= 1 || self.current >= self.sets.len() {
            return false;
        }
        self.sets.remove(self.current);
        self.current = self.current.min(self.sets.len() - 1);
        self.chosen = None;
        true
    }

    /// Renames the shown set.
    pub fn rename_set(&mut self, name: &str) -> bool {
        let name = name.trim();
        match self.set_mut() {
            Some(s) if !name.is_empty() && s.name != name => {
                s.name = name.to_owned();
                true
            }
            _ => false,
        }
    }

    /// Moves the shown set one place up or down the list.
    pub fn move_set(&mut self, up: bool) -> bool {
        let i = self.current;
        let j = if up { i.checked_sub(1) } else { Some(i + 1).filter(|j| *j < self.sets.len()) };
        let Some(j) = j else { return false };
        self.sets.swap(i, j);
        self.current = j;
        true
    }

    /// Moves the shown set to slot `to` of the list (before the set there; the list's length puts
    /// it last), still shown.
    pub fn move_shown_to(&mut self, to: usize) -> bool {
        let from = self.current;
        if from >= self.sets.len() {
            return false;
        }
        let at = if to > from { to.min(self.sets.len()) - 1 } else { to };
        if at == from {
            return false;
        }
        let s = self.sets.remove(from);
        self.sets.insert(at, s);
        self.current = at;
        true
    }

    /// `colour` drawn with: first in the history (moved there when it was already in it).
    pub fn record(&mut self, colour: Rgba) -> bool {
        let c = hex(colour);
        if self.history.first() == Some(&c) {
            return false;
        }
        self.history.retain(|h| *h != c);
        self.history.insert(0, c);
        self.history.truncate(MAX_HISTORY);
        true
    }

    /// The history's tiles as the palette shows them: one clear tile while nothing has been
    /// drawn with yet.
    pub fn history_tiles(&self) -> Vec<u32> {
        if self.history.is_empty() { vec![CLEAR] } else { self.history.clone() }
    }

    /// Forgets the history.
    pub fn clear_history(&mut self) -> bool {
        let had = !self.history.is_empty();
        self.history.clear();
        had
    }

    /// The history saved as a new set named `name`, shown.
    pub fn history_to_set(&mut self, name: &str) -> bool {
        let colours = self.history.clone();
        if !self.new_set(name) {
            return false;
        }
        if let Some(s) = self.set_mut() {
            *s = ColourSet::new(&s.name, colours);
        }
        true
    }

    /// Set `set` (a swatch file brought in) added after the shown one and shown.
    pub fn add_set(&mut self, set: ColourSet) {
        let at = (self.current + 1).min(self.sets.len());
        self.sets.insert(at, set);
        self.current = at;
        self.chosen = None;
    }
}

/// The common swatch file's colour spaces.
const ACO_RGB: u16 = 0;
const ACO_HSB: u16 = 1;
const ACO_CMYK: u16 = 2;
const ACO_LAB: u16 = 7;
const ACO_GREY: u16 = 8;

/// A colour set from swatch file `name` (`.aco`, version 1, or version 2 with each colour's name;
/// a version 2 part after the first is read in its place). Each colour is a space and four 16-bit
/// words: RGB (each word's high byte), HSB, CMYK (each word 0 for full ink), Lab (L in hundredths,
/// a and b signed hundredths) and grey (0..10000, 10000 black); any other space reads as white.
/// The set is named after the file, its colours kept to the set's limit.
pub fn read_aco(name: &str, bytes: &[u8]) -> Result<ColourSet, String> {
    let bad = || format!("{name} is not a color set file that can be read.");
    let mut r = AcoReader { bytes, at: 0 };
    let mut part = r.part(false).ok_or_else(bad)?;
    if part.0 != 1 && part.0 != 2 {
        return Err(bad());
    }
    if part.0 == 1
        && let Some(two) = r.part(true).filter(|p| p.0 == 2)
    {
        part = two;
    }
    let (_, mut colours, names) = part;
    colours.truncate(MAX_SET);
    let mut names: Vec<String> = names.into_iter().take(colours.len()).collect();
    while names.last().is_some_and(String::is_empty) {
        names.pop();
    }
    let set_name = name.rsplit_once('.').map_or(name, |(stem, _)| stem).trim();
    Ok(ColourSet { name: if set_name.is_empty() { "Color set" } else { set_name }.to_owned(), colours, names })
}

struct AcoReader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl AcoReader<'_> {
    fn u16(&mut self) -> Option<u16> {
        let b = self.bytes.get(self.at..self.at + 2)?;
        self.at += 2;
        Some(u16::from_be_bytes([*b.first()?, *b.get(1)?]))
    }

    fn u32(&mut self) -> Option<u32> {
        Some((u32::from(self.u16()?) << 16) | u32::from(self.u16()?))
    }

    /// One version's part: its version, colours and (version 2) names; `None` when it runs short.
    fn part(&mut self, second: bool) -> Option<(u16, Vec<u32>, Vec<String>)> {
        if second && self.at >= self.bytes.len() {
            return None;
        }
        let version = self.u16()?;
        let count = usize::from(self.u16()?);
        let (mut colours, mut names) = (Vec::with_capacity(count.min(MAX_SET)), Vec::new());
        for _ in 0..count {
            let space = self.u16()?;
            let w = [self.u16()?, self.u16()?, self.u16()?, self.u16()?];
            colours.push(aco_colour(space, w));
            if version == 2 {
                let len = usize::try_from(self.u32()?).ok()?;
                let mut units = Vec::with_capacity(len.min(256));
                for _ in 0..len {
                    units.push(self.u16()?);
                }
                while units.last() == Some(&0) {
                    units.pop();
                }
                names.push(String::from_utf16_lossy(&units));
            }
        }
        Some((version, colours, names))
    }
}

/// One swatch colour as `0xRRGGBB`.
fn aco_colour(space: u16, w: [u16; 4]) -> u32 {
    let [w0, w1, w2, w3] = w;
    let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    let pack = |c: [f64; 3]| (byte(c[0]) << 16) | (byte(c[1]) << 8) | byte(c[2]);
    let unit = |v: u16| f64::from(v) / 65535.0;
    match space {
        ACO_RGB => (u32::from(w0 >> 8) << 16) | (u32::from(w1 >> 8) << 8) | u32::from(w2 >> 8),
        // the hue's word a turn, in sixths here
        ACO_HSB => pack(hsv_rgb(unit(w0) * 6.0, unit(w1), unit(w2))),
        // each word the paper's share (0 full ink); ours a plain conversion, no CMYK profile
        ACO_CMYK => {
            let k = unit(w3);
            pack([unit(w0) * k, unit(w1) * k, unit(w2) * k])
        }
        ACO_LAB => pack(lab_rgb(f64::from(w0) / 100.0, f64::from(w1 as i16) / 100.0, f64::from(w2 as i16) / 100.0)),
        ACO_GREY => {
            let v = u32::from(w0.min(10000));
            (255 - (v * 255 + 5000) / 10000) * 0x010101
        }
        _ => 0xFFFFFF,
    }
}

/// CIE Lab (D65 white, GUESS) to sRGB, each 0..1 before clipping.
fn lab_rgb(l: f64, a: f64, b: f64) -> [f64; 3] {
    let fy = (l + 16.0) / 116.0;
    let (fx, fz) = (fy + a / 500.0, fy - b / 200.0);
    let inv = |t: f64| if t > 6.0 / 29.0 { t * t * t } else { 3.0 * (6.0f64 / 29.0).powi(2) * (t - 4.0 / 29.0) };
    let (x, y, z) = (0.95047 * inv(fx), inv(fy), 1.08883 * inv(fz));
    let lin = [
        3.2404542 * x - 1.5371385 * y - 0.4985314 * z,
        -0.969266 * x + 1.8760108 * y + 0.041556 * z,
        0.0556434 * x - 0.2040259 * y + 1.0572252 * z,
    ];
    lin.map(|c| if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.max(0.0).powf(1.0 / 2.4) - 0.055 })
}

/// Set `set` as a swatch file (`.aco`): a version 1 part then a version 2 part with each
/// colour's name, every colour RGB (each byte in both of its word's bytes).
pub fn write_aco(set: &ColourSet) -> Vec<u8> {
    let n = u16::try_from(set.colours.len()).unwrap_or(u16::MAX);
    let colours = set.colours.iter().take(usize::from(n));
    let mut out = Vec::new();
    for version in [1u16, 2] {
        out.extend(version.to_be_bytes());
        out.extend(n.to_be_bytes());
        for (i, c) in colours.clone().enumerate() {
            out.extend(ACO_RGB.to_be_bytes());
            for shift in [16, 8, 0] {
                out.extend((((c >> shift) & 0xFF) as u16 * 257).to_be_bytes());
            }
            out.extend(0u16.to_be_bytes());
            if version == 2 {
                let mut units: Vec<u16> = set.tile_name(i).unwrap_or("").encode_utf16().collect();
                units.push(0);
                out.extend((units.len() as u32).to_be_bytes());
                units.iter().for_each(|u| out.extend(u.to_be_bytes()));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_intermediate_tiles_mix_their_columns_first_as_measured_to_the_level() {
        // measured on the reference's palette (10 x 10, 150 %): its first corners and, after the top
        // left corner took 204, 128, 128, those; every tile matched to the level by mixing each
        // column's top and bottom first (the order the other way round is off by one on 18 and 28 of
        // the 100 tiles)
        let first = blend_tiles([0xFFFFFF, 0xFF0000, 0xFFFFFF, 0x000000], 10, 10);
        assert_eq!(first.len(), 100);
        let at = |t: &[u32], i: usize, j: usize| t.get(i * 10 + j).copied();
        // the top row: white to a share short of red; the right column falling towards black
        assert_eq!(at(&first, 0, 0), Some(0xFFFFFF));
        assert_eq!(at(&first, 0, 9), Some(0xFF1919));
        assert_eq!(at(&first, 1, 1), Some(0xFDE6E6));
        assert_eq!(at(&first, 1, 9), Some(0xE81919));
        assert_eq!(at(&first, 1, 3), Some(0xF7B3B3));
        assert_eq!(at(&first, 1, 5), Some(0xF28080));
        assert_eq!(at(&first, 3, 9), Some(0xBA1919));
        assert_eq!(at(&first, 8, 9), Some(0x471919));
        // the left column stays white (both left corners white)
        assert!((0..10).all(|i| at(&first, i, 0) == Some(0xFFFFFF)));
        let picked = blend_tiles([0xCC8080, 0xFF0000, 0xFFFFFF, 0x000000], 10, 10);
        assert_eq!(at(&picked, 0, 0), Some(0xCC8080));
        assert_eq!(at(&picked, 1, 2), Some(0xD57070));
        assert_eq!(at(&picked, 1, 5), Some(0xDC4646));
        assert_eq!(at(&picked, 1, 8), Some(0xE21D1D));
        assert_eq!(at(&picked, 2, 3), Some(0xD36C6C));
        // no tiles asked for: one
        assert_eq!(blend_tiles([0x123456; 4], 0, 0), vec![0x123456]);
    }

    #[test]
    fn the_intermediate_grid_divides_or_fits_tiles_and_is_kept_by_its_key() {
        assert_eq!(BlendGrid::Divided(20).cells(300.0, 100.0, 2.0), (20, 20));
        // 10 pt tiles at 2 a point: 20 across a 300-long row (15), 5 at least down a short one
        assert_eq!(BlendGrid::Tiles(10).cells(300.0, 60.0, 2.0), (15, 5));
        assert_eq!(BlendGrid::Tiles(7).cells(f32::NAN, 0.0, 2.0), (5, 5));
        for g in BlendGrid::ALL {
            assert_eq!(BlendGrid::from_key(&g.key()), Some(g));
        }
        assert_eq!(BlendGrid::from_key("11x11"), None);
        // on whole pixels, centred (measured at 150 %: 20 tiles across 270 px 13 px apart from 5 px in,
        // 7 pt tiles across 240 px 7 px apart from 1 px in)
        let near = |(a, b): (f32, f32), (c, d): (f32, f32)| (a * 1.5 - c).abs() < 1e-3 && (b * 1.5 - d).abs() < 1e-3;
        assert!(near(BlendGrid::Divided(20).spacing(180.0, 20, 1.0 / 1.5, 1.5), (13.0, 5.0)));
        assert!(near(BlendGrid::Divided(10).spacing(160.0, 10, 1.0 / 1.5, 1.5), (24.0, 0.0)));
        assert!(near(BlendGrid::Tiles(7).spacing(160.0, 34, 1.0 / 1.5, 1.5), (7.0, 1.0)));
        // a room of whole tiles holds them all (180 units of 10 pt tiles at 150 %: 27, not 26 by rounding)
        assert_eq!(BlendGrid::Tiles(10).cells(180.0, 160.0, 1.0 / 1.5), (27, 24));
        assert_eq!(BlendGrid::Tiles(15).cells(180.0, 160.0, 1.0 / 1.5), (18, 16));
        let b = Blend::default();
        assert_eq!(
            (b.corners, b.grid, b.lines),
            ([0xFFFFFF, 0xFF0000, 0xFFFFFF, 0x000000], BlendGrid::Divided(10), true)
        );
    }

    #[test]
    fn a_set_kept_before_names_takes_the_standard_names_only_when_it_is_the_standard_set() {
        let basic = ColourSet::basic();
        assert_eq!(ColourSet::names_before_naming(BASIC_NAME, &basic.colours), ["Black", "White"]);
        // its first tiles as they started, the rest changed: still named
        assert_eq!(ColourSet::names_before_naming(BASIC_NAME, &[0x000000, 0xFFFFFF, 0x123456]), ["Black", "White"]);
        // renamed, its first tiles moved or deleted, too short, another set: none
        assert!(ColourSet::names_before_naming("Mine", &basic.colours).is_empty());
        assert!(ColourSet::names_before_naming(BASIC_NAME, &[0xFFFFFF, 0x000000]).is_empty());
        assert!(ColourSet::names_before_naming(BASIC_NAME, &[0x000000]).is_empty());
        assert!(ColourSet::names_before_naming(ADDITIONAL_NAME, &ADDITIONAL).is_empty());
    }

    #[test]
    fn colours_go_in_front_of_the_chosen_tile_and_are_replaced_and_deleted() {
        let mut c = Colours::default();
        assert_eq!(c.set().map(|s| (s.name.as_str(), s.colours.len())), Some((BASIC_NAME, 48)));
        // none chosen: at the end
        assert!(c.add(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(c.set().map(|s| s.colours[48]), Some(0xFF0000));
        assert_eq!(c.choose(2), Some(0xFF3264));
        assert!(c.add(Rgba::new(0.0, 0.0, 1.0, 1.0)));
        assert_eq!(c.chosen, Some(2));
        assert_eq!(c.set().map(|s| (s.colours[2], s.colours[3])), Some((0x0000FF, 0xFF3264)));
        assert!(c.replace(Rgba::WHITE) && !c.replace(Rgba::WHITE));
        assert!(c.delete());
        assert_eq!((c.set().map(|s| s.colours.len()), c.chosen), (Some(49), Some(2)));
    }

    #[test]
    fn tiles_keep_their_names_as_they_are_added_moved_replaced_and_deleted() {
        let mut c = Colours::default();
        let named =
            |c: &Colours| (0..4).map(|i| c.set().and_then(|s| s.tile_name(i)).map(str::to_owned)).collect::<Vec<_>>();
        let n = |s: &str| Some(s.to_owned());
        // measured: the standard set's first two named, the other set's none
        assert_eq!(named(&c), [n("Black"), n("White"), None, None]);
        assert_eq!(c.sets[1].names.len(), 0);
        c.choose(1);
        assert!(c.add(Rgba::new(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(named(&c), [n("Black"), None, n("White"), None]);
        assert!(c.move_tile(0, 4));
        assert_eq!(named(&c), [None, n("White"), None, n("Black")]);
        c.choose(1);
        assert!(c.delete());
        assert_eq!(named(&c), [None, None, n("Black"), None]);
        c.choose(2);
        assert!(c.replace(Rgba::new(0.0, 1.0, 0.0, 1.0)));
        assert_eq!(named(&c), [None, None, None, None]);
        assert!(c.duplicate_set() && c.set().is_some_and(|s| s.names == c.sets[0].names));
    }

    #[test]
    fn tiles_move_within_their_set_and_the_chosen_one_follows() {
        let mut c = Colours::default();
        c.sets[0].colours = vec![1, 2, 3, 4, 5];
        let tiles = |c: &Colours| c.set().map(|s| s.colours.clone()).unwrap_or_default();
        // to its own slot or the next: nothing moves
        assert!(!c.move_tile(1, 1) && !c.move_tile(1, 2) && !c.move_tile(9, 0));
        c.chosen = Some(2);
        // forward: before the tile at the slot; the chosen tile's colour stays chosen
        assert!(c.move_tile(0, 3));
        assert_eq!((tiles(&c), c.chosen), (vec![2, 3, 1, 4, 5], Some(1)));
        // back, and last (past the end)
        assert!(c.move_tile(4, 0));
        assert_eq!((tiles(&c), c.chosen), (vec![5, 2, 3, 1, 4], Some(2)));
        assert!(c.move_tile(2, 99));
        assert_eq!((tiles(&c), c.chosen), (vec![5, 2, 1, 4, 3], Some(4)));
    }

    #[test]
    fn the_standard_sets_are_the_measured_ones() {
        let c = Colours::default();
        let names: Vec<&str> = c.sets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Default color set", "Additional color set"]);
        // the first row of the first set and its last tile, as the set's file has them
        assert_eq!(&BASIC[..8], &[0x000000, 0xFFFFFF, 0xFF3264, 0xFF5A50, 0xFF824B, 0xC37822, 0xFFC33C, 0xFFFAC8]);
        assert_eq!(BASIC[47], 0x8C8782);
        // the second: 371 tiles, one of them clear
        assert_eq!(c.sets[1].colours.len(), 371);
        assert_eq!(c.sets[1].colours.iter().filter(|t| **t == CLEAR).count(), 1);
        assert_eq!(c.sets[1].colours[13], CLEAR);
    }

    #[test]
    fn sets_are_made_copied_renamed_ordered_and_deleted_but_one_stays() {
        let mut c = Colours::default();
        assert!(!c.new_set("  "));
        assert!(c.new_set("Skin"));
        assert_eq!((c.current, c.set().map(|s| s.colours.len())), (1, Some(0)));
        assert!(c.duplicate_set());
        assert_eq!(c.set().map(|s| s.name.as_str()), Some("Skin copy"));
        assert!(c.rename_set("Hair"));
        assert!(c.move_set(true) && c.current == 1);
        // dragged along the list: before the set at the slot, or last
        let names = |c: &Colours| c.sets.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        let before = names(&c);
        assert!(!c.move_shown_to(1) && !c.move_shown_to(2));
        assert!(c.move_shown_to(0) && c.current == 0 && c.sets[0].name == before[1]);
        assert!(c.move_shown_to(99) && c.current == c.sets.len() - 1 && c.sets[c.current].name == before[1]);
        assert!(c.move_shown_to(1) && c.current == 1 && names(&c) == before);
        assert!(c.delete_set() && c.delete_set() && c.delete_set());
        assert!(!c.delete_set());
        assert_eq!(c.sets.len(), 1);
    }

    #[test]
    fn an_empty_history_shows_one_clear_tile() {
        // nothing drawn with: one clear tile; the first colour takes its place
        let mut c = Colours::default();
        assert_eq!(c.history_tiles(), vec![CLEAR]);
        c.record(Rgba::WHITE);
        assert_eq!(c.history_tiles(), vec![0xFFFFFF]);
        assert!(c.clear_history());
        assert_eq!(c.history_tiles(), vec![CLEAR]);
    }

    #[test]
    fn the_history_keeps_recent_colours_newest_first() {
        let mut c = Colours::default();
        assert!(c.record(Rgba::BLACK));
        assert!(!c.record(Rgba::BLACK));
        assert!(c.record(Rgba::WHITE));
        assert!(c.record(Rgba::BLACK));
        assert_eq!(c.history, vec![0x000000, 0xFFFFFF]);
        for i in 0..1001u32 {
            c.record(Rgba::from_rgb_hex(0x10_0000 + i));
        }
        // a thousand kept, the oldest dropped as the newest goes in front
        assert_eq!(MAX_HISTORY, 1000);
        assert_eq!(c.history.len(), MAX_HISTORY);
        assert_eq!((c.history[0], c.history[999]), (0x10_0000 + 1000, 0x10_0000 + 1));
        assert!(c.history_to_set("Recent"));
        assert_eq!(c.set().map(|s| s.colours.len()), Some(MAX_HISTORY));
        assert!(c.clear_history() && c.history.is_empty());
    }

    #[test]
    fn the_approximate_grid_matches_the_measured_tiles_to_the_level() {
        // measured at 150 % (round 94): the 11 x 11 tiles around #CC8080 with both sliders at 40 %
        const MEASURED: [u32; 121] = [
            0x9E8080, 0xA78787, 0xB08F8F, 0xBA9696, 0xC39E9E, 0xCCA5A5, 0xD6ADAD, 0xDFB4B4, 0xE8BCBC, 0xF2C3C3,
            0xFBCBCB, 0x9E7A7A, 0xA78181, 0xB08888, 0xBA8F8F, 0xC39797, 0xCC9E9E, 0xD6A5A5, 0xDFACAC, 0xE8B3B3,
            0xF2BBBB, 0xFBC2C2, 0x9E7474, 0xA77B7B, 0xB08282, 0xBA8989, 0xC38F8F, 0xCC9696, 0xD69D9D, 0xDFA4A4,
            0xE8ABAB, 0xF2B2B2, 0xFBB9B9, 0x9E6E6E, 0xA77575, 0xB07B7B, 0xBA8282, 0xC38888, 0xCC8F8F, 0xD69595,
            0xDF9C9C, 0xE8A2A2, 0xF2A9A9, 0xFBAFAF, 0x9E6969, 0xA76F6F, 0xB07575, 0xBA7B7B, 0xC38181, 0xCC8787,
            0xD68E8E, 0xDF9494, 0xE89A9A, 0xF2A0A0, 0xFBA6A6, 0x9E6363, 0xA76969, 0xB06E6E, 0xBA7474, 0xC37A7A,
            0xCC8080, 0xD68686, 0xDF8C8C, 0xE89292, 0xF29797, 0xFB9D9D, 0x9E5D5D, 0xA76363, 0xB06868, 0xBA6E6E,
            0xC37373, 0xCC7979, 0xD67E7E, 0xDF8484, 0xE88989, 0xF28F8F, 0xFB9494, 0x9E5757, 0xA75C5C, 0xB06262,
            0xBA6767, 0xC36C6C, 0xCC7171, 0xD67676, 0xDF7B7B, 0xE88181, 0xF28686, 0xFB8B8B, 0x9E5252, 0xA75656,
            0xB05B5B, 0xBA6060, 0xC36565, 0xCC6A6A, 0xD66E6E, 0xDF7373, 0xE87878, 0xF27D7D, 0xFB8282, 0x9E4C4C,
            0xA75050, 0xB05555, 0xBA5959, 0xC35E5E, 0xCC6262, 0xD66767, 0xDF6B6B, 0xE87070, 0xF27474, 0xFB7979,
            0x9E4646, 0xA74A4A, 0xB04E4E, 0xBA5353, 0xC35757, 0xCC5B5B, 0xD65F5F, 0xDF6363, 0xE86767, 0xF26B6B,
            0xFB7070,
        ];
        let tiles = approx_tiles(0xCC8080, 11, 11, APPROX_RANGE, APPROX_RANGE);
        let off: Vec<(usize, u32, u32)> = tiles
            .iter()
            .zip(MEASURED)
            .enumerate()
            .filter(|(_, (a, b))| **a != *b)
            .map(|(k, (a, b))| (k, *a, b))
            .collect();
        assert!(off.is_empty(), "{} of 121 tiles off: {off:06X?}", off.len());
        assert_eq!(tiles.get(60), Some(&0xCC8080), "the middle is the colour it was made from");
        // a 16-bit channel's low byte dropped, not rounded: V 0.8 + 5 x 0.4/11 gives red 251 (rounding: 250)
        assert_eq!(tiles.get(10).map(|t| t >> 16), Some(0xFB));
        // past the ends clamped, a grey keeps no hue
        let grey = approx_tiles(0xFFFFFF, 3, 3, 1.0, 1.0);
        assert_eq!(grey.get(2).map(|t| t >> 16), Some(0xFF));
        assert!(approx_tiles(0x808080, 11, 11, 0.4, 0.4).iter().all(|t| t >> 16 >= (t >> 8) & 0xFF));
        // the grid follows the colour in use, except while that is the colour last taken from it
        let mut a = Approx::default();
        assert_eq!((a.grid, a.lines, a.v_range, a.s_range), (BlendGrid::Divided(10), true, APPROX_RANGE, APPROX_RANGE));
        assert_eq!(a.view(0xCC8080, 11, 11), (0xCC8080, Some((5, 5))));
        (a.base, a.taken, a.chosen) = (0xCC8080, Some(0xB08888), Some((1, 2)));
        assert_eq!(a.view(0xB08888, 11, 11), (0xCC8080, Some((1, 2))));
        assert_eq!(a.view(0x123456, 11, 11), (0x123456, Some((5, 5))));
        // one tile more each way than the division, so one is the middle; tile sizes made odd
        assert_eq!(BlendGrid::Divided(10).odd_cells(160.0, 140.0, 1.0 / 1.5), (11, 11));
        assert_eq!(BlendGrid::Divided(20).odd_cells(160.0, 140.0, 1.0 / 1.5), (21, 21));
        assert_eq!(BlendGrid::Tiles(10).odd_cells(160.0, 140.0, 1.0 / 1.5), (23, 21));
    }

    /// A swatch file of one version from (space, words, name) entries.
    fn aco(version: u16, entries: &[(u16, [u16; 4], &str)]) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(version.to_be_bytes());
        b.extend((entries.len() as u16).to_be_bytes());
        for (space, w, name) in entries {
            b.extend(space.to_be_bytes());
            w.iter().for_each(|v| b.extend(v.to_be_bytes()));
            if version == 2 {
                let units: Vec<u16> = name.encode_utf16().chain([0]).collect();
                b.extend((units.len() as u32).to_be_bytes());
                units.iter().for_each(|u| b.extend(u.to_be_bytes()));
            }
        }
        b
    }

    #[test]
    fn swatch_files_read_each_colour_space_and_write_back_with_names() {
        let entries = [
            (ACO_RGB, [0xFF00, 0x80FF, 0x0000, 0], "Red"),
            (ACO_HSB, [21845, 65535, 65535, 0], ""),
            (ACO_CMYK, [0, 65535, 65535, 65535], "Cyan"),
            (ACO_LAB, [10000, 0, 0, 0], ""),
            (ACO_LAB, [5000, 0, 0, 0], ""),
            (ACO_GREY, [10000, 0, 0, 0], ""),
            (ACO_GREY, [2500, 0, 0, 0], ""),
            (3, [1, 2, 3, 4], ""),
        ];
        let want = [0xFF8000, 0x00FF00, 0x00FFFF, 0xFFFFFF, 0x777777, 0x000000, 0xBFBFBF, 0xFFFFFF];
        // version 1 alone: no names; the name after the file
        let one = read_aco("Swatches.aco", &aco(1, &entries)).expect("read");
        assert_eq!(one.name, "Swatches");
        assert_eq!(one.colours, want);
        assert!(one.names.is_empty());
        // a version 2 part after it is read in its place, with the names
        let mut both = aco(1, &entries);
        both.extend(aco(2, &entries));
        let two = read_aco("Mine.aco", &both).expect("read");
        assert_eq!(two.colours, want);
        assert_eq!(two.tile_name(0), Some("Red"));
        assert_eq!(two.tile_name(1), None);
        assert_eq!(two.tile_name(2), Some("Cyan"));
        // a broken version 2 part leaves the version 1 one
        let cut = both.len() - 3;
        assert_eq!(read_aco("Mine.aco", both.get(..cut).expect("cut")).map(|s| s.colours), Ok(want.to_vec()));
        // written back: the same colours and names, the version 1 part first
        let written = write_aco(&two);
        assert_eq!(written.get(..4), Some(&[0, 1, 0, 8][..]));
        let back = read_aco("Mine.aco", &written).expect("read back");
        assert_eq!((&back.colours, &back.names), (&two.colours, &two.names));
        let v1 = read_aco("Mine.aco", written.get(..4 + 8 * 10).expect("v1")).expect("v1 read");
        assert_eq!(v1.colours, want);
        // not a swatch file
        assert!(read_aco("x.aco", &[0, 9, 0, 0]).is_err());
        assert!(read_aco("x.aco", &[0, 1, 0, 2, 0, 0]).is_err());
        // brought in after the shown set, shown
        let mut c = Colours::default();
        let n = c.sets.len();
        c.add_set(back);
        assert_eq!((c.sets.len(), c.current, c.set().map(|s| s.name.as_str())), (n + 1, 1, Some("Mine")));
    }
}
