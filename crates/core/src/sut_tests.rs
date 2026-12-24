//! What a sub tool file holds beside a drawing tool's plain settings: its pictures' size, tones and
//! colours, its look, the sub tools that lay no strokes; and that it goes out as it came in. The files
//! are made here; a folder of others named by `SUT_SAMPLES` is gone through when there is one.

use super::*;
use craftstudiopaint_engine::flood::ScaleMode;
use craftstudiopaint_engine::optools::{EdgeProcess, FillKind, GradientForm, NodeColour, SelectShape};
use craftstudiopaint_engine::selection::SelectMode;

/// `bytes` with its tables changed by `edit`.
fn remade(bytes: &[u8], edit: impl Fn(&str, &mut Table)) -> Vec<u8> {
    let db = sqlite::open(bytes).unwrap();
    let mut tables: Vec<(&str, String, Table)> = Vec::new();
    for name in ["Manager", "Node", "Variant", "MaterialFile", OWN_TABLE] {
        let known = db.table(name);
        if known.is_none() && name != "MaterialFile" {
            continue;
        }
        let mut t = known.unwrap_or_else(|| Table {
            columns: ["_PW_ID", "OriginalPath", "FileData"].map(str::to_owned).to_vec(),
            rows: Vec::new(),
        });
        edit(name, &mut t);
        let columns: Vec<(&str, &str)> = t.columns.iter().skip(1).map(|c| (c.as_str(), "")).collect();
        let sql = create(name, &columns);
        tables.push((name, sql, t));
    }
    let new: Vec<NewTable> = tables
        .iter()
        .map(|(n, sql, t)| NewTable { sql: Some(sql), rowid: Some(0), ..NewTable::new(n, &[], &[], t.rows.clone()) })
        .collect();
    sqlitewrite::write(&new)
}

/// Column `name` of every row of `t` as `v` (a new column when there is none).
fn put(t: &mut Table, name: &str, v: &Value) {
    let at = t.columns.iter().position(|c| c == name).unwrap_or_else(|| {
        t.columns.push(name.to_owned());
        t.columns.len() - 1
    });
    for r in &mut t.rows {
        r.resize(t.columns.len().max(at + 1), Value::Null);
        r[at] = v.clone();
    }
}

fn tar(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, data) in files {
        let mut head = [0u8; 512];
        head[..name.len()].copy_from_slice(name.as_bytes());
        head[124..135].copy_from_slice(format!("{:011o}", data.len()).as_bytes());
        out.extend_from_slice(&head);
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(512), 0);
    }
    out
}

fn list_of(paths: &[&str]) -> Vec<u8> {
    let wide = |s: &str| s.encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>();
    let mut out = [8u32, paths.len() as u32].iter().flat_map(|v| v.to_be_bytes()).collect::<Vec<u8>>();
    for p in paths {
        let (path, name) = (wide(p), wide(p));
        let mut item = (path.len() as u32).to_be_bytes().to_vec();
        item.extend_from_slice(&path);
        item.extend_from_slice(&2u32.to_be_bytes());
        item.extend_from_slice(&(name.len() as u32).to_be_bytes());
        item.extend_from_slice(&name);
        out.extend_from_slice(&(item.len() as u32 + 4).to_be_bytes());
        out.extend_from_slice(&item);
    }
    out
}

/// A pen's file with materials: each one's path, its thumbnail's size and pixels, how many bytes its
/// picture proper takes; the lists by their columns.
fn with_materials(materials: &[(&str, usize, usize, Vec<u8>, usize)], lists: &[(&str, &[&str])]) -> Vec<u8> {
    let plain = write("Pen", ToolKind::Pen, 101, &BrushSettings::round(20.0), None);
    remade(&plain, |name, t| match name {
        "Variant" => {
            for (c, paths) in lists {
                put(t, c, &blob(list_of(paths)));
                if c.ends_with("ImageArray") {
                    put(t, if c.starts_with("Dual") { "DualUsePatternImage" } else { "BrushUsePatternImage" }, &int(1));
                }
            }
        }
        "MaterialFile" => {
            for (path, w, h, px, stored) in materials {
                let png = png_of(*w, *h, png::ColorType::Rgba, px).unwrap();
                let folder = tar(&[("m/data/1.layer", &vec![7; *stored]), ("m/thumbnail/thumbnail.png", &png)]);
                t.rows.push(vec![int(t.rows.len() as i64 + 1), Value::Text((*path).to_owned()), blob(folder)]);
            }
        }
        _ => {}
    })
}

#[test]
fn a_files_tips_keep_their_size_tones_and_colours_and_its_paper_its_own_size() {
    let picture = |w: usize, h: usize, f: fn(usize, usize) -> [u8; 4]| -> Vec<u8> {
        (0..w * h).flat_map(|i| f(i % w, i / w)).collect()
    };
    let fine = picture(300, 200, |x, _| [0, 0, 0, if x % 2 == 0 { 255 } else { 0 }]);
    let light = picture(150, 150, |_, _| [255, 255, 255, 255]);
    let red = picture(140, 140, |_, _| [220, 10, 20, 255]);
    let dots = picture(5, 3, |x, y| [0, 0, 0, if (x + y) % 2 == 0 { 255 } else { 0 }]);
    let file = with_materials(
        &[
            ("fine", 300, 200, fine, 0),
            ("light", 150, 150, light, 0),
            ("red", 140, 140, red, 0),
            ("dots", 5, 3, dots, 0),
        ],
        &[("BrushPatternImageArray", &["red", "fine", "light"]), ("TextureImage", &["dots"])],
    );
    let got = read("Own.sut", &file).unwrap();
    // in the order the file has them
    let tips: Vec<_> = got.settings.tip.pictures.iter().map(|i| materials::tip_image(*i).unwrap()).collect();
    assert_eq!(tips.iter().map(|t| t.side()).collect::<Vec<_>>(), [140, 300, 150]);
    let names: Vec<_> = got.settings.tip.pictures.iter().map(|i| materials::tip_name(*i)).collect();
    assert_eq!(names, ["red", "fine", "light"]);
    // (it came in as nothing: a tip drawn light paints in the sub colour)
    assert!(tips[2].sample(0.5, 0.5, 0.0) > 0.99 && tips[2].tone(0.5, 0.5) == Some(1.0));
    assert!(tips[0].colour(0.5, 0.5).is_some_and(|c| c[0] > 0.8 && c[1] < 0.1));
    assert_eq!((tips[1].pixels()[150 * 300], tips[1].pixels()[150 * 300 + 1]), (255, 0));
    let paper = materials::paper_image(got.settings.texture.paper.unwrap()).unwrap();
    assert_eq!((paper.size(), paper.across()), ((5, 3), 5.0));
    // out and in again: the file's own materials, the same pictures
    let again = write("Own", got.kind, 101, &got.settings, Some(&file));
    assert_eq!(read("Own.sut", &again).unwrap().settings, got.settings);
    // our own pictures of any make come back too, without the file they came from
    let ours = write("Own", got.kind, 101, &got.settings, None);
    assert_eq!(read("Own.sut", &ours).unwrap().settings, got.settings);
}

#[test]
fn a_large_papers_grain_is_as_large_as_the_paper_and_not_as_its_thumbnail() {
    let noise: Vec<u8> =
        (0..300 * 300u32).flat_map(|i| [0, 0, 0, (i.wrapping_mul(2_654_435_761) >> 24) as u8]).collect();
    let alpha: Vec<u8> = noise.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(&alpha, 6).len() as f32;
    // a picture of nine times the thumbnail's pixels, packed as such ones are
    let stored = 107_000 + (9.0 * 0.56 * packed) as usize;
    let across = |stored: usize| {
        let file = with_materials(&[("p", 300, 300, noise.clone(), stored)], &[("TextureImage", &["p"])]);
        materials::paper_image(read("P.sut", &file).unwrap().settings.texture.paper.unwrap()).unwrap().across()
    };
    assert!((across(stored) - 900.0).abs() < 9.0, "{}", across(stored));
    assert_eq!(across(50_000), 300.0, "never smaller than what there is of it");
}

#[test]
fn a_sub_tools_look_and_what_we_dont_know_of_it_go_out_as_they_came_in() {
    let icon = png_of(2, 2, png::ColorType::Rgba, &[9; 16]).unwrap();
    let mut s = BrushSettings::round(20.0);
    s.overflow = AntiOverflow {
        on: true,
        vector_path: true,
        tolerance: 35.0,
        scaling_on: true,
        scaling: Length::tens(1.5),
        scale_mode: ScaleMode::Round,
    };
    let file = remade(&write("Pen", ToolKind::Pen, 101, &s, None), |name, t| match name {
        "Node" => {
            for (c, v) in [("NodeIconColor", 0x01FF_8040), ("NodeLock", 1), ("NodeIcon", 10_003), ("NodeInputOp", 14)] {
                put(t, c, &int(v));
            }
            put(t, "NodeOutputOp", &int(14));
            put(t, "NodeCustomIcon", &blob(icon.clone()));
        }
        "Variant" => put(t, "VariantShowSeparator", &int(1)),
        _ => {}
    });
    let got = read("Pen.sut", &file).unwrap();
    assert_eq!((got.icon_colour, got.locked, got.icon), (Some(0xFF_8040), true, 10_003));
    assert_eq!(got.icon_picture.as_deref(), Some(&icon));
    assert_eq!(got.settings.overflow, s.overflow);
    let files = HashMap::from([("k".to_owned(), Arc::new(file))]);
    let sub = sub_tool_of(got.clone(), "k".to_owned());
    assert!(sub.is_locked() && sub.icon_colour == Some(0xFF_8040) && sub.icon_picture.is_some());
    let out = write_one(&GroupItem::of(&sub, "Pen", ("Pen", "Pen"), &files));
    assert_eq!(read("Pen.sut", &out).unwrap(), got);
    let db = sqlite::open(&out).unwrap();
    let cell = |table: &str, c: &str| {
        let t = db.table(table).unwrap();
        t.rows[0][t.columns.iter().position(|x| x == c).unwrap()].clone()
    };
    assert_eq!([cell("Node", "NodeOutputOp"), cell("Node", "NodeIconColor")], [int(14), int(0x01FF_8040)]);
    assert_eq!(cell("Variant", "VariantShowSeparator"), int(1));
}

#[test]
fn each_sub_tool_of_a_group_file_keeps_its_own_materials_when_it_goes_out() {
    let tip = |v: u8| -> Vec<u8> { (0..130 * 130).flat_map(|i| [0, 0, 0, if i % 7 < 3 { v } else { 0 }]).collect() };
    let one = with_materials(&[("a", 130, 130, tip(255), 0)], &[("BrushPatternImageArray", &["a"])]);
    let two = with_materials(&[("b", 130, 130, tip(90), 0)], &[("BrushPatternImageArray", &["b"])]);
    let (a, b) = (read("A.sut", &one).unwrap(), read("B.sut", &two).unwrap());
    let look = Look::default;
    let item = |name: &'static str, f: &'static SubToolFile, bytes: &'static [u8]| GroupItem {
        name,
        kind: f.kind,
        icon: 101,
        settings: &f.settings,
        original: Some(Original { bytes, item: 0 }),
        look: look(),
    };
    let (a, b): (&'static SubToolFile, &'static SubToolFile) = (Box::leak(Box::new(a)), Box::leak(Box::new(b)));
    let group = write_group(&[item("A", a, one.leak()), item("B", b, two.leak())]);
    let read_back = read_group("Set.sutg", &group).unwrap();
    assert_eq!(
        (read_back.sub_tools[0].settings.clone(), read_back.sub_tools[1].settings.clone()),
        (a.settings.clone(), b.settings.clone())
    );
    // the second one of the group out on its own: with its material, not the first one's
    let files = HashMap::from([("g".to_owned(), Arc::new(group))]);
    let second = group_sub_tool(read_back.sub_tools[1].clone(), "g");
    assert_eq!(second.kept.as_deref(), Some("g#1"));
    let alone = write_one(&GroupItem::of(&second, "B", ("Pen", "Pen"), &files));
    let db = sqlite::open(&alone).unwrap();
    let t = db.table("MaterialFile").expect("its material");
    let path = t.columns.iter().position(|c| c == "OriginalPath").unwrap();
    assert_eq!(t.rows.iter().map(|r| r[path].clone()).collect::<Vec<_>>(), [Value::Text("b".into())]);
    assert_eq!(read("B.sut", &alone).unwrap().settings, b.settings);
}

/// A pen's file made a sub tool of the kinds `input`, `output` and `range`, with the settings `with`.
fn op_file(input: i64, output: i64, range: i64, with: &[(&str, Value)]) -> Vec<u8> {
    remade(&write("Op", ToolKind::Pen, 101, &BrushSettings::round(20.0), None), |name, t| match name {
        "Node" => {
            for (c, v) in [("NodeInputOp", input), ("NodeOutputOp", output), ("NodeRangeOp", range)] {
                put(t, c, &int(v));
            }
        }
        "Variant" => with.iter().for_each(|(c, v)| put(t, c, v)),
        _ => {}
    })
}

#[test]
fn fills_selections_and_gradients_come_in_with_their_settings() {
    let op = |file: Vec<u8>| read("Op.sut", &file).unwrap().op.unwrap();
    let fill = [
        ("FillUseCloseGap", int(1)),
        ("FillCloseGap", real(7.0)),
        ("FillColorMargin", real(42.0)),
        ("FillUseExpand", int(1)),
        ("FillExpandLength", real(3.0)),
        ("FillExpandType", int(1)),
        ("FillReferMultiLayer", int(1)),
        ("FillReferLayerType", int(1)),
        ("Opacity", int(55)),
    ];
    for (input, range, kind, out) in [
        (50, 0, FillKind::Press, 50),
        (31, 51, FillKind::Enclose, 51),
        (10, 51, FillKind::Leftover, 51),
        (50, 0, FillKind::Select, 20),
    ] {
        let OpSettings::Fill(f) = op(op_file(input, out, range, &fill)) else { panic!("{kind:?}") };
        assert_eq!((f.kind, f.close_gap_on, f.close_gap, f.tolerance), (kind, true, 7.0, 42.0));
        assert_eq!((f.scaling_on, f.scaling, f.scale_mode, f.opacity), (true, 3.0, ScaleMode::Round, 55.0));
        assert!(f.refer_multiple && f.refer == craftstudiopaint_engine::optools::Refer::Reference);
    }
    let OpSettings::Select(s) = op(op_file(30, 20, 0, &[("FixedShapeKind", int(1)), ("SelectCreateType", int(2))]))
    else {
        panic!()
    };
    assert_eq!((s.shape, s.mode), (SelectShape::Ellipse, SelectMode::Remove));
    // a bar of three nodes: the main colour with a curve, one of its own half clear, the sub colour
    let full = |v: u8| u32::from_be_bytes([v; 4]);
    let mut bar: Vec<u8> = [24, 28, 3, 16, 1, 3].iter().flat_map(|v: &u32| v.to_be_bytes()).collect();
    for node in [
        [0, 0, 0, full(255), 17, 0, 2],
        [full(255), full(16), full(32), full(128), 0, 16_384, 0],
        [0, 0, 0, full(255), 2, 32_768, 0],
    ] {
        bar.extend(node.iter().flat_map(|v: &u32| v.to_be_bytes()));
    }
    bar.extend([0.0f64, 0.0, 1.0, 0.0].iter().flat_map(|v| v.to_be_bytes()));
    let with = [("GradationData", blob(bar)), ("GradationShapeKind", int(1)), ("GradationRepeatType", int(2))];
    let OpSettings::Gradient(g) = op(op_file(52, 52, 0, &with)) else { panic!() };
    assert_eq!((g.form, g.edge, g.nodes.len()), (GradientForm::Circle, EdgeProcess::Reverse, 3));
    assert!(g.nodes[0].colour == NodeColour::Main && g.nodes[0].curve.is_some());
    assert!((g.nodes[1].at - 0.5).abs() < 1e-4 && (g.nodes[1].opacity - 128.0 / 255.0).abs() < 1e-4);
    assert!(matches!(g.nodes[1].colour, NodeColour::Own(_)) && g.nodes[2].colour == NodeColour::Sub);
    // each goes to a tool of its sort, whatever is in hand
    let mut set = craftstudiopaint_engine::tools::ToolSet::defaults();
    for (file, tool) in [(op_file(50, 50, 0, &fill), "Fill"), (op_file(52, 52, 0, &with), "Gradient")] {
        let sub = sub_tool_of(read("Mine.sut", &file).unwrap(), "k".into());
        assert!(set.add_sub_tool(sub));
        assert_eq!((set.tool().unwrap().name.as_str(), set.sub_tool().name.as_str()), (tool, "Mine"));
        assert!(set.sub_tool().op.is_some());
    }
    // a kind the app hasn't is said to be one
    assert!(read("Op.sut", &op_file(70, 70, 0, &[])).unwrap_err().contains("no such kind"));
}

#[test]
fn a_damaged_file_says_what_it_is() {
    let whole = write("Pen", ToolKind::Pen, 101, &BrushSettings::round(20.0), None);
    let why = |b: &[u8]| read("x.sut", b).unwrap_err();
    assert!(why(whole.get(..whole.len() / 3).unwrap()).contains("damaged"), "{}", why(&whole[..whole.len() / 3]));
    assert!(why(b"").contains("empty") && why(b"Rar!\x1a\x07").contains("archive"));
    assert!(why(b"<!DOCTYPE html>").contains("web page") && why(b"text").contains("isn't a sub tool"));
}

/// The columns of `after`'s first settings row that differ from `before`'s where that one says
/// something: dropped, or changed in meaning.
fn lost(before: &Opened, after: &Opened, k: usize) -> Vec<String> {
    let (Some(a), Some(b)) = (before.node(k), after.node(k)) else { return vec!["the sub tool".to_owned()] };
    let mut out: Vec<String> = Vec::new();
    for c in [
        "NodeName",
        "NodeShortCutKey",
        "NodeLock",
        "NodeInputOp",
        "NodeOutputOp",
        "NodeRangeOp",
        "NodeIcon",
        "NodeIconColor",
        "NodeCustomIcon",
    ] {
        if a.get(c).is_some() && a.get(c) != b.get(c) {
            out.push(c.to_owned());
        }
    }
    let (Some(ra), Some(rb)) = (before.settings(&a), after.settings(&b)) else {
        return vec!["the settings".to_owned()];
    };
    let near = |x: f64, y: f64| (x - y).abs() <= 1e-3 * x.abs().max(1.0);
    for c in before.variants.columns.iter().filter(|c| !matches!(c.as_str(), "VariantID" | "_PW_ID")) {
        let Some(x) = ra.get(c) else { continue };
        let number = |v: &Value| match v {
            Value::Int(n) => Some(*n as f64),
            Value::Real(n) => Some(*n),
            _ => None,
        };
        let same = match (x, rb.get(c)) {
            (Value::Blob(p), Some(Value::Blob(q))) => {
                p == q
                    || effector_of(p).is_some_and(|e| Some(e) == effector_of(q))
                    || shown_of(p).is_some_and(|e| Some(e) == shown_of(q))
                    || targets_of(p).is_some_and(|e| Some(e) == targets_of(q))
            }
            (x, Some(y)) => x == y || matches!((number(x), number(y)), (Some(x), Some(y)) if near(x, y)),
            // (an empty list, or a column nobody sets)
            (Value::Blob(p), None) => p.len() <= 12,
            (x, None) => number(x) == Some(0.0),
        };
        if !same {
            out.push(c.clone());
        }
    }
    out
}

/// Every file of the folder `SUT_SAMPLES` names (none named: nothing to do) read, written with its
/// original and compared column by column: what is lost is listed, in `SUT_OUT` when that is named.
#[test]
fn files_of_others_go_out_as_they_came_in() {
    let Some(dir) = std::env::var_os("SUT_SAMPLES") else { return };
    let (mut n, mut whole) = (0, 0);
    let mut table: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let mut paths: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).collect();
    paths.sort();
    for p in paths {
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if ![EXTENSION, GROUP_EXTENSION].iter().any(|e| name.ends_with(&format!(".{e}"))) {
            continue;
        }
        n += 1;
        let bytes = Arc::new(std::fs::read(&p).unwrap());
        let mut missing: Vec<String> = Vec::new();
        let files = HashMap::from([("k".to_owned(), bytes.clone())]);
        let subs = if is_group(&bytes) {
            let g = read_group(&name, &bytes).unwrap();
            missing.extend(g.left.iter().map(|(_, why)| format!("sub tool: {why}")));
            g.sub_tools
        } else {
            match read(&name, &bytes) {
                Ok(s) => vec![s],
                Err(e) => {
                    missing.push(format!("file: {e}"));
                    Vec::new()
                }
            }
        };
        let original = Opened::of(&bytes).unwrap();
        for f in subs {
            if f.op.is_some() {
                continue;
            }
            let (k, node_name) = (f.item, original.node(f.item).and_then(|n| n.get("NodeName").cloned()));
            let node_name = node_name.as_ref().and_then(Value::as_text).unwrap_or("").to_owned();
            let sub = group_sub_tool(f.clone(), "k");
            let out = write_one(&GroupItem::of(&sub, &node_name, ("", ""), &files));
            let mut back = read("", &out).unwrap();
            (back.item, back.name) = (f.item, f.name.clone());
            if back != f {
                missing.push("comes back otherwise".to_owned());
            }
            let row = original
                .node(k)
                .and_then(|n| original.settings(&n).map(|r| (r.refs(LISTS[0]).len(), r.refs(LISTS[2]).len())));
            if row.is_some_and(|(t, p)| {
                (f.settings.tip.pictures.len() < t && original.node(k).is_some())
                    || (p > 0 && f.settings.texture.paper.is_none())
            }) {
                missing.push("pictures".to_owned());
            }
            // (compared as the only sub tool of its file)
            let written = Opened::of(&out).unwrap();
            let one = Opened {
                order: vec![original.order[k]],
                db: sqlite::open(&bytes).unwrap(),
                nodes: original.nodes.clone(),
                variants: original.variants.clone(),
                group: original.group,
            };
            missing.extend(lost(&one, &written, 0));
        }
        missing.sort();
        missing.dedup();
        whole += usize::from(missing.is_empty());
        for m in missing {
            table.entry(m).or_default().push(name.clone());
        }
    }
    let mut said = format!("{whole} of {n} files whole\n");
    for (what, names) in &table {
        said +=
            &format!("{:4} {what}  ({})\n", names.len(), names.iter().take(3).cloned().collect::<Vec<_>>().join(", "));
    }
    println!("{said}");
    if let Some(out) = std::env::var_os("SUT_OUT") {
        std::fs::write(std::path::Path::new(&out).join("columns.txt"), &said).unwrap();
    }
    assert!(whole * 10 >= n * 9, "{said}");
}
