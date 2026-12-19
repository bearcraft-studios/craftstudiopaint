//! The materials the material palettes show: the stock tree of folders (its names as the interface
//! shows them, read), our own starter set drawn here (tones at the measured frequencies, colour
//! patterns, textures and a few pictures, all our own), the pictures users register from their layers,
//! the tool materials, favourites and the ones used lately; each one's thumbnail, and its tags.

use std::sync::Arc;

use craftstudiopaint_engine::fills::{Noise, Tone, ToneShape};
use craftstudiopaint_engine::raster::Raster;
use serde_json::{Value, json};

/// A folder of the tree. The tree's own two leaves beside All materials list what was added to
/// Favorites and what was pasted lately.
#[derive(Clone, Debug, PartialEq)]
pub struct Folder {
    pub name: String,
    pub parent: Option<usize>,
    /// One of the stock tree's (never renamed or deleted).
    pub stock: bool,
    pub list: FolderList,
}

/// What a folder lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderList {
    /// The materials in it (and, as the palette shows them, in its folders).
    Plain,
    Favourites,
    Recent,
}

/// What a material is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// A tone: pasted as a tone layer of this density.
    Tone { tone: Tone, density: f32 },
    /// A picture: pasted as an image material layer (tiled over the canvas with `tiling`).
    Picture { picture: Arc<Raster>, tiling: bool },
    /// A sub tool kept as a material (the tool group palette's Register tool as material): added to the
    /// group in hand.
    Tool { index: usize },
}

/// A material.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// Stable between launches: ours by name and folder, users' by the order they were added.
    pub id: u64,
    pub name: String,
    pub folder: usize,
    pub kind: Kind,
    /// Its user tags.
    pub tags: Vec<String>,
    /// One of our starter set (never deleted).
    pub ours: bool,
    /// The order it was added in (Sorting › Date added).
    pub added: u64,
}

impl Material {
    /// Its default tag (read: the tags the tag list's Default tag part lists): a picture's is Image
    /// material; a tool's Brush shape (GUESS); a tone none of those (ours: "Tone").
    pub fn default_tag(&self) -> &'static str {
        match self.kind {
            Kind::Tone { .. } => "Tone",
            Kind::Picture { .. } => "Image material",
            Kind::Tool { .. } => "Brush shape",
        }
    }

    /// Its type tag (read: Created material for what users made, Additional materials for ours).
    pub fn type_tag(&self) -> &'static str {
        if self.ours { "Additional materials" } else { "Created material" }
    }

    /// The word the Details view shows after "Type :" (ours).
    pub fn type_name(&self) -> &'static str {
        match self.kind {
            Kind::Tone { .. } => "Tone",
            Kind::Picture { tiling: true, .. } => "Pattern",
            Kind::Picture { .. } => "Image",
            Kind::Tool { .. } => "Sub tool",
        }
    }
}

/// The stock folders, depth first: each one's depth under All materials and its name (read from the
/// interface's own words; which folder holds which below the first level from their order, GUESS where
/// the order alone tells).
const TREE: &[(u8, &str)] = &[
    (0, "All materials"),
    (1, "Color pattern"),
    (2, "Pattern"),
    (3, "Clothes pattern"),
    (3, "Japanese pattern"),
    (3, "Flower and plant pattern"),
    (3, "Other"),
    (2, "Effect and feeling"),
    (3, "Bright, Quiet, Soft and Delight"),
    (3, "Dark, Loud, Tense and Anger"),
    (2, "Background"),
    (3, "Nature"),
    (3, "Artificial"),
    (2, "Texture"),
    (1, "Monochromatic pattern"),
    (2, "Basic"),
    (3, "Dot"),
    (3, "Parallel line"),
    (3, "Sand pattern"),
    (2, "Gradient"),
    (3, "Dot"),
    (3, "Parallel line"),
    (3, "Sand pattern"),
    (3, "Cross-hatching"),
    (2, "Pattern"),
    (3, "Clothes pattern"),
    (3, "Japanese pattern"),
    (3, "Flower and plant pattern"),
    (3, "Other"),
    (2, "Effect and feeling"),
    (3, "Bright, Quiet, Soft and Delight"),
    (3, "Dark, Loud, Tense and Anger"),
    (2, "Background"),
    (3, "Nature"),
    (3, "Artificial"),
    (2, "Texture"),
    (1, "Manga material"),
    (2, "Framing template"),
    (2, "Balloon"),
    (3, "Dialog"),
    (3, "Feeling"),
    (3, "Narration"),
    (2, "Effect line"),
    (3, "Saturated line"),
    (3, "Speed line"),
    (3, "Sea urchin flash"),
    (3, "Beta flash"),
    (2, "Sound effect"),
    (3, "Movement and feeling"),
    (3, "Impact"),
    (3, "Voice and breath"),
    (3, "Sentiment"),
    (3, "Noise and machine sound"),
    (2, "Sign"),
    (3, "Notice and impact"),
    (3, "Movement and feeling"),
    (3, "Sweat and tear"),
    (3, "Smoke and breath"),
    (3, "Wound"),
    (3, "Light"),
    (3, "Code and figure"),
    (3, "Icon"),
    (3, "Other"),
    (1, "Image material"),
    (2, "Illustration"),
    (3, "Building"),
    (3, "Tool"),
    (3, "Flower and plant"),
    (3, "Nature"),
    (3, "Effect and stage direction"),
    (3, "Decoration"),
    (2, "Picture"),
    (2, "Brush"),
    (1, "3D"),
    (2, "Body type"),
    (2, "Head"),
    (2, "Hand model"),
    (2, "Primitive"),
    (2, "Panorama"),
    (2, "Pose"),
    (3, "Entire body"),
    (3, "Hand"),
    (3, "Pose sequence"),
    (2, "Character"),
    (2, "Small object"),
    (2, "Background"),
    (2, "Motion"),
    (1, "Download"),
];

/// The tree's two lists beside All materials (measured: Favorites, Recently used materials).
pub const FAVOURITES: &str = "Favorites";
pub const RECENT: &str = "Recently used materials";
/// The folder our tool materials are listed in (GUESS: the reference's isn't known; it holds no stock
/// material).
pub const TOOL_FOLDER: &str = "Tool";

/// The tones' frequencies (measured: the frequency list's ten values) and our starter densities.
pub const FREQUENCIES: [f32; 10] = [27.5, 30.0, 32.5, 42.5, 50.0, 55.0, 60.0, 65.0, 70.0, 85.0];
pub const DENSITIES: [u8; 5] = [10, 20, 30, 40, 50];
/// How many materials Recently used keeps (ours).
pub const RECENT_KEPT: usize = 40;
/// The most materials users may register (ours).
pub const MOST: usize = 2000;

/// The materials.
#[derive(Clone, Debug, PartialEq)]
pub struct Library {
    pub folders: Vec<Folder>,
    pub items: Vec<Material>,
    pub favourites: Vec<u64>,
    /// Newest first.
    pub recent: Vec<u64>,
    next: u64,
}

impl Default for Library {
    fn default() -> Library {
        Library::stock()
    }
}

/// A stable id for one of ours: its folder's path and name hashed (FNV-1a), under 2^62.
fn our_id(path: &str, name: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in path.bytes().chain([0]).chain(name.bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h >> 2
}

/// Users' materials' ids start here.
const USER_IDS: u64 = 1 << 62;

impl Library {
    /// The stock tree and our starter set.
    pub fn stock() -> Library {
        let mut folders: Vec<Folder> = Vec::new();
        let mut parents: Vec<usize> = Vec::new();
        for &(depth, name) in TREE {
            parents.truncate(usize::from(depth));
            let parent = parents.last().copied();
            folders.push(Folder { name: name.to_owned(), parent, stock: true, list: FolderList::Plain });
            parents.push(folders.len() - 1);
        }
        let root = Some(0);
        folders.push(Folder { name: TOOL_FOLDER.to_owned(), parent: root, stock: true, list: FolderList::Plain });
        for (name, list) in [(FAVOURITES, FolderList::Favourites), (RECENT, FolderList::Recent)] {
            folders.push(Folder { name: name.to_owned(), parent: None, stock: true, list });
        }
        let mut lib = Library { folders, items: Vec::new(), favourites: Vec::new(), recent: Vec::new(), next: 0 };
        lib.add_starter_set();
        lib
    }

    /// Folder `path` ("All materials/Color pattern/Pattern"), none when there is no such folder.
    pub fn folder(&self, path: &str) -> Option<usize> {
        (0..self.folders.len()).find(|i| self.path(*i) == path)
    }

    /// Folder `i`'s path from the tree's top.
    pub fn path(&self, i: usize) -> String {
        let mut parts = Vec::new();
        let mut at = Some(i);
        let mut guard = 0;
        while let Some(k) = at {
            let Some(f) = self.folders.get(k) else { break };
            parts.push(f.name.as_str());
            at = f.parent;
            guard += 1;
            if guard > 64 {
                break;
            }
        }
        parts.reverse();
        parts.join("/")
    }

    /// The folders right under folder `i` (none: the tree's top), in order.
    pub fn children(&self, i: Option<usize>) -> Vec<usize> {
        (0..self.folders.len()).filter(|k| self.folders.get(*k).is_some_and(|f| f.parent == i)).collect()
    }

    /// Whether folder `i` lies in folder `top` (or is it).
    pub fn within(&self, i: usize, top: usize) -> bool {
        let mut at = Some(i);
        let mut guard = 0;
        while let Some(k) = at {
            if k == top {
                return true;
            }
            at = self.folders.get(k).and_then(|f| f.parent);
            guard += 1;
            if guard > 64 {
                return false;
            }
        }
        false
    }

    pub fn item(&self, id: u64) -> Option<&Material> {
        self.items.iter().find(|m| m.id == id)
    }

    /// The materials folder `i` lists (with those of its folders, `deep`), as the palette shows them:
    /// whose name or user tags hold `words` (any case; nothing: all), with tag `tag` when one is chosen.
    pub fn listed(&self, i: usize, deep: bool, words: &str, tag: Option<&str>) -> Vec<&Material> {
        let words = words.trim().to_lowercase();
        let matches = |m: &Material| {
            let named = words.is_empty()
                || m.name.to_lowercase().contains(&words)
                || m.tags.iter().any(|t| t.to_lowercase().contains(&words));
            let tagged = tag.is_none_or(|t| m.tags.iter().any(|x| x == t) || m.default_tag() == t || m.type_tag() == t);
            named && tagged
        };
        match self.folders.get(i).map(|f| f.list) {
            Some(FolderList::Favourites) => {
                self.favourites.iter().filter_map(|id| self.item(*id)).filter(|m| matches(m)).collect()
            }
            Some(FolderList::Recent) => {
                self.recent.iter().filter_map(|id| self.item(*id)).filter(|m| matches(m)).collect()
            }
            Some(FolderList::Plain) => self
                .items
                .iter()
                .filter(|m| if deep { self.within(m.folder, i) } else { m.folder == i })
                .filter(|m| matches(m))
                .collect(),
            None => Vec::new(),
        }
    }

    /// Every tag the tag list offers, by its part (read): Type, Default tag, User tag.
    pub fn tags(&self) -> [Vec<String>; 3] {
        let mut kinds = Vec::new();
        let mut defaults = Vec::new();
        let mut users: Vec<String> = Vec::new();
        for m in &self.items {
            let (t, d) = (m.type_tag().to_owned(), m.default_tag().to_owned());
            if !kinds.contains(&t) {
                kinds.push(t);
            }
            if !defaults.contains(&d) {
                defaults.push(d);
            }
            for u in &m.tags {
                if !users.contains(u) {
                    users.push(u.clone());
                }
            }
        }
        users.sort();
        [kinds, defaults, users]
    }

    /// Adds material `name` of `kind` in folder `folder` (users': not ours); its id. None when there are
    /// too many already or the folder isn't one that holds materials.
    pub fn add(&mut self, name: &str, folder: usize, kind: Kind, tags: Vec<String>) -> Option<u64> {
        if self.items.iter().filter(|m| !m.ours).count() >= MOST
            || self.folders.get(folder).is_none_or(|f| f.list != FolderList::Plain)
        {
            return None;
        }
        let name: String = name.chars().filter(|c| !c.is_control()).take(256).collect();
        let id = USER_IDS + self.next;
        self.next += 1;
        let added = self.items.len() as u64;
        self.items.push(Material { id, name, folder, kind, tags, ours: false, added });
        Some(id)
    }

    /// Takes material `id` away (users' alone; ours stay). False when nothing went.
    pub fn delete(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|m| m.id != id || m.ours);
        self.favourites.retain(|f| *f != id || self.items.iter().any(|m| m.id == id));
        self.recent.retain(|f| *f != id || self.items.iter().any(|m| m.id == id));
        self.items.len() != before
    }

    /// Material `id` added to Favorites, or taken off them (their menu's line and heart button).
    pub fn toggle_favourite(&mut self, id: u64) {
        if self.favourites.contains(&id) {
            self.favourites.retain(|f| *f != id);
        } else if self.item(id).is_some() {
            self.favourites.push(id);
        }
    }

    /// Material `id` was pasted: first in Recently used.
    pub fn used(&mut self, id: u64) {
        self.recent.retain(|r| *r != id);
        self.recent.insert(0, id);
        self.recent.truncate(RECENT_KEPT);
    }

    /// A new folder called `name` (made unique) in folder `parent` (one that holds materials); its place.
    pub fn new_folder(&mut self, parent: usize, name: &str) -> Option<usize> {
        if self.folders.get(parent).is_none_or(|f| f.list != FolderList::Plain) {
            return None;
        }
        let taken =
            |n: &str| self.children(Some(parent)).iter().any(|k| self.folders.get(*k).is_some_and(|f| f.name == n));
        let mut n = name.to_owned();
        let mut k = 2;
        while taken(&n) {
            n = format!("{name} {k}");
            k += 1;
        }
        self.folders.push(Folder { name: n, parent: Some(parent), stock: false, list: FolderList::Plain });
        Some(self.folders.len() - 1)
    }

    /// Takes users' folder `i` away, what it holds going to its parent (stock folders stay). False when
    /// nothing went.
    pub fn delete_folder(&mut self, i: usize) -> bool {
        let Some(f) = self.folders.get(i).cloned() else { return false };
        let Some(parent) = f.parent.filter(|_| !f.stock) else { return false };
        for m in &mut self.items {
            if m.folder == i {
                m.folder = parent;
            }
        }
        for g in &mut self.folders {
            if g.parent == Some(i) {
                g.parent = Some(parent);
            }
        }
        self.folders.remove(i);
        let shift = |k: usize| if k > i { k - 1 } else { k };
        for m in &mut self.items {
            m.folder = shift(m.folder);
        }
        for g in &mut self.folders {
            g.parent = g.parent.map(shift);
        }
        true
    }

    /// The tool materials (the tool group palette's) listed in their folder, as named.
    pub fn set_tools(&mut self, names: &[String]) {
        self.items.retain(|m| !matches!(m.kind, Kind::Tool { .. }));
        let Some(folder) = self.folder(&format!("All materials/{TOOL_FOLDER}")) else { return };
        for (index, name) in names.iter().enumerate() {
            let id = our_id("tool", &format!("{index} {name}"));
            let added = self.items.len() as u64;
            self.items.push(Material {
                id,
                name: name.clone(),
                folder,
                kind: Kind::Tool { index },
                tags: Vec::new(),
                ours: false,
                added,
            });
        }
    }

    fn ours(&mut self, path: &str, name: &str, kind: Kind) {
        let Some(folder) = self.folder(path) else { return };
        let added = self.items.len() as u64;
        self.items.push(Material {
            id: our_id(path, name),
            name: name.to_owned(),
            folder,
            kind,
            tags: Vec::new(),
            ours: true,
            added,
        });
    }

    /// Our starter set: dot and line tones at each measured frequency and our densities, sand tones,
    /// colour patterns, textures and pictures drawn here.
    fn add_starter_set(&mut self) {
        let basic = "All materials/Monochromatic pattern/Basic";
        for (shape, folder, word) in [(ToneShape::Circle, "Dot", "Dot"), (ToneShape::Line, "Parallel line", "Line")] {
            for f in FREQUENCIES {
                for d in DENSITIES {
                    let tone = Tone { frequency: f, shape, ..Tone::default() };
                    let name = format!("{word} {f:.1} lpi {d} %");
                    self.ours(&format!("{basic}/{folder}"), &name, Kind::Tone { tone, density: f32::from(d) / 100.0 });
                }
            }
        }
        for d in DENSITIES {
            let tone = Tone { shape: ToneShape::Noise, noise: Noise::default(), ..Tone::default() };
            let name = format!("Sand {d} %");
            self.ours(&format!("{basic}/Sand pattern"), &name, Kind::Tone { tone, density: f32::from(d) / 100.0 });
        }
        let pattern = "All materials/Color pattern/Pattern/Other";
        for (name, which) in
            [("Checks", 0), ("Stripes", 1), ("Polka dots", 2), ("Gingham", 3), ("Diagonal stripes", 4), ("Diamonds", 5)]
        {
            let picture = Arc::new(drawn::pattern(which));
            self.ours(pattern, name, Kind::Picture { picture, tiling: true });
        }
        for (path, name, seed, dark) in [
            ("All materials/Color pattern/Texture", "Paper grain", 1, false),
            ("All materials/Color pattern/Texture", "Speckles", 2, false),
            ("All materials/Monochromatic pattern/Texture", "Fine grain", 3, true),
            ("All materials/Monochromatic pattern/Texture", "Coarse grain", 4, true),
        ] {
            let picture = Arc::new(drawn::grain(seed, dark));
            self.ours(path, name, Kind::Picture { picture, tiling: true });
        }
        let decoration = "All materials/Image material/Illustration/Decoration";
        for (name, which) in [("Star", 0), ("Heart", 1), ("Sparkle", 2), ("Flower", 3)] {
            let picture = Arc::new(drawn::shape(which));
            self.ours(decoration, name, Kind::Picture { picture, tiling: false });
        }
    }

    /// The users' materials and folders, the favourites and the ones used lately as kept (pictures by
    /// their keys: the session writes each to its own file).
    pub fn to_json(&self) -> Value {
        let users: Vec<Value> = self
            .items
            .iter()
            .filter(|m| !m.ours)
            .filter_map(|m| {
                let Kind::Picture { tiling, .. } = m.kind else { return None };
                Some(json!({
                    "id": m.id, "name": m.name, "folder": self.path(m.folder), "tags": m.tags, "tiling": tiling,
                    "added": m.added,
                }))
            })
            .collect();
        let folders: Vec<Value> = (0..self.folders.len())
            .filter(|i| self.folders.get(*i).is_some_and(|f| !f.stock))
            .map(|i| json!(self.path(i)))
            .collect();
        json!({ "materials": users, "folders": folders, "favourites": self.favourites, "recent": self.recent, "next": self.next })
    }

    /// Puts kept materials back over the stock set: their folders first (made where missing), then each
    /// material with its picture as `picture` reads it by id (one that can't be read is left out).
    pub fn apply_json(&mut self, v: &Value, picture: &dyn Fn(u64) -> Option<Raster>) {
        for p in v.get("folders").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
            self.make_path(p);
        }
        let mut most = self.next;
        for m in v.get("materials").and_then(Value::as_array).into_iter().flatten() {
            let Some(id) = m.get("id").and_then(Value::as_u64).filter(|id| *id >= USER_IDS) else { continue };
            let Some(pic) = picture(id) else { continue };
            let name = m.get("name").and_then(Value::as_str).unwrap_or("Material");
            let folder = m.get("folder").and_then(Value::as_str).and_then(|p| self.make_path(p)).unwrap_or(0);
            let tags = m
                .get("tags")
                .and_then(Value::as_array)
                .map(|t| t.iter().filter_map(Value::as_str).map(str::to_owned).take(64).collect())
                .unwrap_or_default();
            let tiling = m.get("tiling").and_then(Value::as_bool).unwrap_or(false);
            if self.items.iter().any(|x| x.id == id) || self.items.iter().filter(|x| !x.ours).count() >= MOST {
                continue;
            }
            let added = m.get("added").and_then(Value::as_u64).unwrap_or(self.items.len() as u64);
            let name: String = name.chars().filter(|c| !c.is_control()).take(256).collect();
            self.items.push(Material {
                id,
                name,
                folder,
                kind: Kind::Picture { picture: Arc::new(pic), tiling },
                tags,
                ours: false,
                added,
            });
            most = most.max(id - USER_IDS + 1);
        }
        self.next = most.max(v.get("next").and_then(Value::as_u64).unwrap_or(0));
        let ids = |k: &str| -> Vec<u64> {
            v.get(k).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default()
        };
        self.favourites = ids("favourites").into_iter().filter(|id| self.item(*id).is_some()).collect();
        self.recent = ids("recent").into_iter().filter(|id| self.item(*id).is_some()).take(RECENT_KEPT).collect();
    }

    /// The folder at `path`, made (as users' folders) where it is missing under a stock one.
    fn make_path(&mut self, path: &str) -> Option<usize> {
        if let Some(i) = self.folder(path) {
            return Some(i);
        }
        let (parent, name) = path.rsplit_once('/')?;
        let parent = self.make_path(parent)?;
        if name.is_empty() || self.folders.get(parent).is_none_or(|f| f.list != FolderList::Plain) {
            return None;
        }
        self.folders.push(Folder {
            name: name.to_owned(),
            parent: Some(parent),
            stock: false,
            list: FolderList::Plain,
        });
        Some(self.folders.len() - 1)
    }

    /// The users' pictures to keep, each with its id.
    pub fn user_pictures(&self) -> Vec<(u64, Arc<Raster>)> {
        self.items
            .iter()
            .filter(|m| !m.ours)
            .filter_map(|m| match &m.kind {
                Kind::Picture { picture, .. } => Some((m.id, picture.clone())),
                _ => None,
            })
            .collect()
    }
}

/// Material `m`'s thumbnail `side` pixels square, straight RGBA: a tone as it prints (black dots on
/// white, at 350 dots an inch: ours), a picture fitted on the thumbnails' light grey (measured
/// `#EBEBEB`), a tool material its brush mark.
pub fn thumbnail(m: &Material, side: u32) -> Vec<u8> {
    let side = side.clamp(1, 1024);
    let mut out = vec![0u8; side as usize * side as usize * 4];
    let put = |out: &mut Vec<u8>, x: u32, y: u32, rgb: [u8; 3]| {
        let i = (y as usize * side as usize + x as usize) * 4;
        if let Some(p) = out.get_mut(i..i + 4) {
            p.copy_from_slice(&[rgb[0], rgb[1], rgb[2], 255]);
        }
    };
    match &m.kind {
        Kind::Tone { tone, density } => {
            let g = 1.0 - density.clamp(0.0, 1.0);
            for y in 0..side {
                for x in 0..side {
                    let ink = tone.apply([g, g, g, 1.0], x, y, 350);
                    let v = if ink[3] > 0.5 { 0 } else { 255 };
                    put(&mut out, x, y, [v, v, v]);
                }
            }
        }
        Kind::Picture { picture, .. } => {
            let (pw, ph) = (picture.width().max(1), picture.height().max(1));
            let k = (side as f32 / pw.max(ph) as f32).min(4.0);
            let (dw, dh) = ((pw as f32 * k).max(1.0), (ph as f32 * k).max(1.0));
            let (ox, oy) = ((side as f32 - dw) / 2.0, (side as f32 - dh) / 2.0);
            for y in 0..side {
                for x in 0..side {
                    let (fx, fy) = ((x as f32 + 0.5 - ox) / k, (y as f32 + 0.5 - oy) / k);
                    let bg = 235.0;
                    let rgb = if fx >= 0.0 && fy >= 0.0 && fx < pw as f32 && fy < ph as f32 {
                        let p = picture.pixel(fx as u32, fy as u32);
                        let a = f32::from(p[3]) / 255.0;
                        [p[0], p[1], p[2]].map(|c| (f32::from(c) + bg * (1.0 - a)).round().clamp(0.0, 255.0) as u8)
                    } else {
                        [235, 235, 235]
                    };
                    put(&mut out, x, y, rgb);
                }
            }
        }
        Kind::Tool { .. } => {
            for y in 0..side {
                for x in 0..side {
                    let (u, v) = (x as f32 / side as f32, y as f32 / side as f32);
                    let curve = 0.5 + 0.18 * (u * std::f32::consts::TAU).sin();
                    let on =
                        (v - curve).abs() < 0.04 * (1.0 - (2.0 * u - 1.0).abs()) + 0.005 && (0.1..0.9).contains(&u);
                    let c = if on { 40 } else { 235 };
                    put(&mut out, x, y, [c, c, c]);
                }
            }
        }
    }
    out
}

/// Pictures of our own for the starter set, drawn here.
mod drawn {
    use craftstudiopaint_engine::raster::Raster;

    /// A tile `n` pixels square drawn by `f` (straight RGBA of each pixel's middle, 4 x 4 samples).
    fn draw(n: u32, f: impl Fn(f32, f32) -> [f32; 4]) -> Raster {
        let mut r = Raster::new(n, n);
        for y in 0..n {
            for x in 0..n {
                let mut acc = [0.0f32; 4];
                for sy in 0..4 {
                    for sx in 0..4 {
                        let c = f(x as f32 + (sx as f32 + 0.5) / 4.0, y as f32 + (sy as f32 + 0.5) / 4.0);
                        let a = c[3].clamp(0.0, 1.0);
                        for (sum, v) in acc.iter_mut().zip(c).take(3) {
                            *sum += v.clamp(0.0, 1.0) * a;
                        }
                        acc[3] += a;
                    }
                }
                let px = acc.map(|v| (v / 16.0 * 255.0).round().clamp(0.0, 255.0) as u8);
                if px[3] > 0 {
                    r.set_pixel(x, y, px);
                }
            }
        }
        r
    }

    fn rgb(hex: u32) -> [f32; 4] {
        [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, 1.0]
    }

    /// Colour pattern tile `which`, 128 px (our colours).
    pub fn pattern(which: u8) -> Raster {
        let n = 128u32;
        let s = n as f32;
        match which {
            0 => draw(n, |x, y| {
                if ((x / (s / 4.0)) as i32 + (y / (s / 4.0)) as i32) % 2 == 0 { rgb(0xE8D5B0) } else { rgb(0x8C5A3C) }
            }),
            1 => draw(n, |x, _| if (x / (s / 8.0)) as i32 % 2 == 0 { rgb(0x3D6E9E) } else { rgb(0xF2EEE4) }),
            2 => draw(n, |x, y| {
                let c = s / 4.0;
                let (dx, dy) = ((x % c) - c / 2.0, (y % c) - c / 2.0);
                if dx.hypot(dy) < c * 0.22 { rgb(0xFAF3E0) } else { rgb(0xC8423B) }
            }),
            3 => draw(n, |x, y| {
                let c = s / 8.0;
                let (a, b) = ((x / c) as i32 % 2 == 0, (y / c) as i32 % 2 == 0);
                match (a, b) {
                    (true, true) => rgb(0x2F6B4A),
                    (false, false) => rgb(0xF4F1EA),
                    _ => rgb(0x91B5A0),
                }
            }),
            4 => draw(n, |x, y| if ((x + y) / (s / 8.0)) as i32 % 2 == 0 { rgb(0xE3A23B) } else { rgb(0x2B2B2B) }),
            _ => draw(n, |x, y| {
                let c = s / 2.0;
                let (dx, dy) = (((x % c) - c / 2.0).abs(), ((y % c) - c / 2.0).abs());
                if dx + dy < c / 2.0 { rgb(0x6B4FA0) } else { rgb(0xD9CDEB) }
            }),
        }
    }

    /// A grain texture tile, 256 px: light paper or (`dark`) black grains on clear.
    pub fn grain(seed: u32, dark: bool) -> Raster {
        let n = 256u32;
        let hash = |x: i64, y: i64| {
            let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F)
                ^ u64::from(seed).wrapping_mul(0x1656_67B1_9E37_79F9);
            h ^= h >> 31;
            h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
            h ^= h >> 29;
            (h >> 40) as f32 / (1u64 << 24) as f32
        };
        let cell = if seed.is_multiple_of(2) { 3.0 } else { 6.0 };
        draw(n, |x, y| {
            // wrapped so the tile repeats without a seam
            let (gx, gy) = ((x / cell) as i64 % (n as f32 / cell) as i64, (y / cell) as i64 % (n as f32 / cell) as i64);
            let v = hash(gx, gy);
            if dark {
                [0.0, 0.0, 0.0, if v > 0.7 { (v - 0.7) / 0.3 } else { 0.0 }]
            } else {
                let g = 0.88 + 0.12 * v;
                [g, g * 0.98, g * 0.94, 1.0]
            }
        })
    }

    /// Picture `which` (a star, a heart, a four-pointed sparkle, a five-petal flower), 256 px: a black
    /// outline round a white fill on clear.
    pub fn shape(which: u8) -> Raster {
        let n = 256u32;
        let c = n as f32 / 2.0;
        // a shape's signed size at a point: under 1 inside
        let inside = move |x: f32, y: f32| -> f32 {
            let (dx, dy) = ((x - c) / (c * 0.9), (y - c) / (c * 0.9));
            let r = dx.hypot(dy);
            let a = dy.atan2(dx);
            match which {
                0 => {
                    let k = (a * 5.0 / 2.0 + std::f32::consts::FRAC_PI_2 * 5.0 / 2.0).cos().abs();
                    r / (0.45 + 0.55 * k.powf(6.0))
                }
                1 => {
                    // the heart curve (x² + y² - 1)³ = x² y³, y up: inside it scaled by 0.9 the fill, by 1
                    // the outline
                    let heart = |s: f32| {
                        let (hx, hy) = (dx * 1.25 / s, (-dy * 1.25 + 0.15) / s);
                        let q = hx * hx + hy * hy - 1.0;
                        q * q * q - hx * hx * hy * hy * hy <= 0.0
                    };
                    if heart(0.9) {
                        0.0
                    } else if heart(1.0) {
                        0.95
                    } else {
                        2.0
                    }
                }
                2 => {
                    let k = (a * 2.0).cos().abs();
                    r / (0.18 + 0.82 * k.powf(10.0))
                }
                _ => {
                    let k = (a * 5.0 / 2.0).cos().abs();
                    r / (0.55 + 0.45 * k)
                }
            }
        };
        draw(n, move |x, y| {
            let v = inside(x, y);
            if v < 0.9 {
                [1.0, 1.0, 1.0, 1.0]
            } else if v < 1.0 {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 0.0, 0.0, 0.0]
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stock_tree_holds_the_read_folders() {
        let lib = Library::stock();
        for p in [
            "All materials/Color pattern/Pattern",
            "All materials/Color pattern/Effect and feeling",
            "All materials/Color pattern/Background",
            "All materials/Color pattern/Texture",
            "All materials/Monochromatic pattern/Basic/Dot",
            "All materials/Manga material/Effect line/Speed line",
            "All materials/Image material/Illustration/Decoration",
            "All materials/3D/Pose/Hand",
            "All materials/Download",
            FAVOURITES,
            RECENT,
        ] {
            assert!(lib.folder(p).is_some(), "{p}");
        }
        // the tree's top: All materials, then the two lists (measured)
        let tops: Vec<&str> = lib.children(None).iter().map(|i| lib.folders[*i].name.as_str()).collect();
        assert_eq!(tops, vec!["All materials", FAVOURITES, RECENT]);
    }

    #[test]
    fn the_starter_tones_take_the_measured_frequencies() {
        let lib = Library::stock();
        let dots = lib.folder("All materials/Monochromatic pattern/Basic/Dot").unwrap();
        let listed = lib.listed(dots, true, "", None);
        assert_eq!(listed.len(), FREQUENCIES.len() * DENSITIES.len());
        for f in FREQUENCIES {
            assert!(listed.iter().any(|m| matches!(m.kind, Kind::Tone { tone, .. } if tone.frequency == f)));
        }
        // a parent lists its folders' materials too (as shipped), not with its own alone
        let basic = lib.folder("All materials/Monochromatic pattern/Basic").unwrap();
        assert_eq!(lib.listed(basic, false, "", None).len(), 0);
        assert!(lib.listed(basic, true, "", None).len() > listed.len());
        // the ids stay the same between launches
        assert_eq!(
            Library::stock().items.iter().map(|m| m.id).collect::<Vec<_>>(),
            lib.items.iter().map(|m| m.id).collect::<Vec<_>>()
        );
    }

    #[test]
    fn search_tags_favourites_and_recent() {
        let mut lib = Library::stock();
        let root = lib.folder("All materials").unwrap();
        assert!(lib.listed(root, true, "polka", None).iter().all(|m| m.name == "Polka dots"));
        let star = lib.listed(root, true, "star", None)[0].id;
        assert!(lib.listed(root, true, "", Some("Tone")).iter().all(|m| matches!(m.kind, Kind::Tone { .. })));
        lib.toggle_favourite(star);
        let fav = lib.folder(FAVOURITES).unwrap();
        assert_eq!(lib.listed(fav, false, "", None).len(), 1);
        lib.toggle_favourite(star);
        assert!(lib.listed(fav, false, "", None).is_empty());
        for m in lib.items.iter().take(50).map(|m| m.id).collect::<Vec<_>>() {
            lib.used(m);
        }
        let recent = lib.folder(RECENT).unwrap();
        assert_eq!(lib.listed(recent, false, "", None).len(), RECENT_KEPT);
        assert_eq!(lib.recent[0], lib.items[49].id);
    }

    #[test]
    fn users_materials_round_trip_and_ours_stay() {
        let mut lib = Library::stock();
        let root = lib.folder("All materials").unwrap();
        let mine = lib.new_folder(root, "Mine").unwrap();
        let mut pic = Raster::new(3, 2);
        pic.set_pixel(1, 1, [10, 20, 30, 255]);
        let id = lib
            .add("Logo", mine, Kind::Picture { picture: Arc::new(pic.clone()), tiling: false }, vec!["sign".into()])
            .unwrap();
        lib.toggle_favourite(id);
        let kept = lib.to_json();
        let mut back = Library::stock();
        back.apply_json(&kept, &|i| (i == id).then(|| pic.clone()));
        let m = back.item(id).unwrap();
        assert_eq!(
            (m.name.as_str(), back.path(m.folder).as_str(), m.tags.clone()),
            ("Logo", "All materials/Mine", vec!["sign".to_owned()])
        );
        assert_eq!(back.favourites, vec![id]);
        // a picture that can't be read is left out
        let mut lost = Library::stock();
        lost.apply_json(&kept, &|_| None);
        assert!(lost.item(id).is_none() && lost.favourites.is_empty());
        // ours can't be deleted, users' can
        let ours = lib.items[0].id;
        assert!(!lib.delete(ours) && lib.delete(id) && lib.item(id).is_none());
    }

    #[test]
    fn thumbnails_are_their_size_and_tones_are_their_density() {
        let lib = Library::stock();
        for m in lib.items.iter().filter(|m| m.name == "Dot 60.0 lpi 30 %" || m.name == "Star") {
            let t = thumbnail(m, 96);
            assert_eq!(t.len(), 96 * 96 * 4);
            if matches!(m.kind, Kind::Tone { .. }) {
                let black = t.chunks(4).filter(|p| p[0] == 0).count() as f32 / (96.0 * 96.0);
                assert!((black - 0.3).abs() < 0.08, "{black}");
            }
        }
    }
}
