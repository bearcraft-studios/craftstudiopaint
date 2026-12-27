//! Checks of the layer kinds kept as what they are: text, balloon and frame layers, effects, gray
//! and black-and-white pictures, and saving back over a file read.

use super::*;
use craftstudiopaint_engine::comic::{self, Balloon, BalloonShape, CurvePoint};
use craftstudiopaint_engine::fills::{Border, Tone};
use craftstudiopaint_engine::frames::FrameBorder;
use craftstudiopaint_engine::text::{CharStyle, TextAlign, TextBox, TextCircle};

fn text_doc() -> (Document, Vec<LayerId>) {
    let mut doc = Document::new(400, 300, 72);
    let mut ids = Vec::new();
    // a plain text
    let plain = TextBox::new("Hi there", 40.0, 30.0, 30.0, Rgba::new(0.2, 0.4, 0.6, 1.0));
    ids.push(doc.add_text(None, plain));
    // its last two characters bold, black and bigger; underlined in the middle
    let mut styled = TextBox::new("AbCd", 60.0, 120.0, 30.0, Rgba::from_rgb_hex(0xFF3264));
    let base = styled.base_style();
    let big = CharStyle { bold: true, size: 40.0, colour: Rgba::BLACK, ..base };
    styled.styles = vec![base, CharStyle { underline: true, ..base }, big, big];
    ids.push(doc.add_text(None, styled));
    // down the page, bold
    let mut down = TextBox::new("Cd", 300.0, 40.0, 30.0, Rgba::BLACK);
    down.vertical = true;
    down.bold = true;
    ids.push(doc.add_text(None, down));
    // a box, centred, underlined, its lines further apart
    let mut boxed = TextBox::new("One two three four five", 20.0, 200.0, 24.0, Rgba::BLACK);
    boxed.frame = Some((180.0, 80.0));
    boxed.align = TextAlign::Centre;
    boxed.underline = true;
    boxed.line_space = 150.0;
    ids.push(doc.add_text(None, boxed));
    // turned
    let mut turned = TextBox::new("Turn", 250.0, 200.0, 30.0, Rgba::BLACK);
    turned.angle = 29.5f32.to_radians();
    ids.push(doc.add_text(None, turned));
    // round a circle
    let mut round = TextBox::new("Round", 200.0, 150.0, 20.0, Rgba::BLACK);
    round.circle = Some(TextCircle { radius: 60.0, clockwise: true, start: 270.0, end: 240.0, even: false });
    ids.push(doc.add_text(None, round));
    // round a circle the other way, spaced evenly
    let mut back = TextBox::new("Ccw", 120.0, 220.0, 20.0, Rgba::BLACK);
    back.circle = Some(TextCircle { radius: 45.5, clockwise: false, start: 240.0, end: 270.0, even: true });
    ids.push(doc.add_text(None, back));
    (doc, ids)
}

fn text_of(doc: &Document, k: usize) -> &TextBox {
    let texts: Vec<&Layer> = doc.all().into_iter().filter(|l| l.kind == LayerKind::Text).collect();
    texts.get(k).and_then(|l| l.text.as_ref()).expect("a text layer")
}

#[test]
fn text_layers_are_written_as_text_and_come_back_as_text() {
    let (doc, ids) = text_doc();
    let bytes = write(&doc, ids[0]);
    let (back, _, whole) = read(&bytes).unwrap();
    // saving goes elsewhere still: a text can hold more than this app reads (readings and such),
    // lost if a resized work were saved over it
    assert!(!whole);
    let kinds: Vec<LayerKind> = back.all().iter().map(|l| l.kind).collect();
    assert_eq!(kinds.iter().filter(|k| **k == LayerKind::Text).count(), 7, "{kinds:?}");
    for k in 0..7 {
        let (a, b) = (text_of(&doc, k), text_of(&back, k));
        assert_eq!(a.text, b.text);
        assert!((a.size - b.size).abs() < 0.01, "{k}: size {} {}", a.size, b.size);
        assert_eq!(a.colour.rgb_hex(), b.colour.rgb_hex(), "{k}: colour");
        assert_eq!(
            (a.bold, a.italic, a.underline, a.strike, a.vertical),
            (b.bold, b.italic, b.underline, b.strike, b.vertical),
            "{k}"
        );
        assert_eq!(a.align, b.align, "{k}");
        assert!((a.line_space - b.line_space).abs() < 0.01, "{k}");
        assert!((a.angle - b.angle).abs() < 0.002, "{k}: angle {} {}", a.angle, b.angle);
        assert_eq!(a.frame.is_some(), b.frame.is_some(), "{k}: box");
        if let (Some(f), Some(g)) = (a.frame, b.frame) {
            assert!((f.0 - g.0).abs() <= 1.0 && (f.1 - g.1).abs() <= 1.0, "{k}: box {f:?} {g:?}");
        }
        // where it stands: within a pixel (the file keeps whole pixels)
        assert!((a.x - b.x).abs() <= 1.0 && (a.y - b.y).abs() <= 1.0, "{k}: at {},{} back {},{}", a.x, a.y, b.x, b.y);
        assert_eq!(a.circle.is_some(), b.circle.is_some(), "{k}: circle");
        if let (Some(c), Some(d)) = (a.circle, b.circle) {
            assert!((c.start - d.start).abs() < 0.01 && (c.end - d.end).abs() < 0.01, "{k}: stretch");
            assert!((c.radius - d.radius).abs() < 0.01, "{k}: radius {} {}", c.radius, d.radius);
            assert_eq!((c.clockwise, c.even), (d.clockwise, d.even), "{k}: direction and spacing");
        }
    }
    // the characters' own looks
    let styled = text_of(&back, 1);
    assert_eq!(styled.styles.len(), 4);
    assert!(!styled.styles[0].bold && !styled.styles[0].underline);
    assert!(styled.styles[1].underline);
    assert!(styled.styles[2].bold && styled.styles[3].bold);
    assert!((styled.styles[2].size - 40.0).abs() < 0.01);
    assert_eq!(styled.styles[2].colour.rgb_hex(), 0x000000);
    assert_eq!(styled.styles[0].colour.rgb_hex(), 0xFF3264);
    // their pictures drawn from the text
    for l in back.all().iter().filter(|l| l.kind == LayerKind::Text) {
        assert!(!l.pixels.painted_bounds().is_empty(), "{} drawn", l.name);
    }
}

#[test]
fn a_texts_records_are_laid_out_as_the_app_lays_them() {
    let (doc, _) = text_doc();
    // the order the app writes a plain text's records in (read from a file it saved)
    let order = [
        11, 26, 17, 12, 13, 14, 27, 28, 29, 65, 30, 15, 19, 16, 20, 18, 21, 22, 31, 32, 33, 34, 35, 37, 44, 38, 43, 39,
        40, 41, 42, 45, 46, 47, 48, 53, 55, 52, 54, 56, 49, 50, 51, 57, 58, 59, 60, 61, 62, 63, 64, 66, 67, 68, 69, 70,
        71, 72, 73, 74,
    ];
    let (b, added) = text::block_of(text_of(&doc, 0), 72, None);
    assert_eq!(text::ids(&b), order);
    let r = text::by_id(&b);
    // size in hundredths of a point, the colour's channels twice in 16 bits, the caret at the end
    assert_eq!(r[&32], 3000u32.to_le_bytes());
    assert_eq!(&r[&34][..4], &0x3333_3333u32.to_le_bytes());
    assert_eq!(r[&39], [8u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
    // upright: 180 degrees in tenths; drawn again by the app (no picture of its own)
    assert_eq!(r[&58], 1800u32.to_le_bytes());
    assert_eq!(r[&50], 0u32.to_le_bytes());
    // the box's corner at the text's point, the corners about the point in hundredths
    let rect: Vec<i32> = r[&42].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
    assert_eq!(&rect[..2], &[40, 30]);
    assert_eq!(r[&72], [0i32.to_le_bytes(), 0i32.to_le_bytes()].concat());
    let corners: Vec<i32> = r[&64].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
    assert_eq!(&corners[..2], &[0, 0]);
    // the added records: their length first, the faces' list empty there
    let added_len = u32::from_le_bytes(added[..4].try_into().unwrap()) as usize;
    assert_eq!(added_len, added.len() - 4);
    let added_records = text::records(&added[4..]);
    assert_eq!(added_records.iter().map(|(i, _)| *i).collect::<Vec<_>>(), order);
    assert!(added_records.iter().find(|(i, _)| *i == 57).unwrap().1.is_empty());
    // the styles' bits: bold 1, underline 4, down the page 16; the alignment stored centre 2
    let down = text::by_id(&text::block_of(text_of(&doc, 2), 72, None).0);
    assert_eq!(down[&33], 0x11u32.to_le_bytes());
    let boxed = text::by_id(&text::block_of(text_of(&doc, 3), 72, None).0);
    assert_eq!(boxed[&33], 4u32.to_le_bytes());
    assert_eq!(boxed[&35], 2u32.to_le_bytes());
    assert_eq!(boxed[&53], 1u32.to_le_bytes());
    // turned 29.5 degrees clockwise: 2095
    let turned = text::by_id(&text::block_of(text_of(&doc, 4), 72, None).0);
    assert_eq!(turned[&58], 2095u32.to_le_bytes());
    // round a circle: on, its stretch's start and end as big-endian doubles
    let round = text::by_id(&text::block_of(text_of(&doc, 5), 72, None).0);
    assert_eq!(round[&66], 1u32.to_le_bytes());
    assert_eq!(round[&70], 270f64.to_be_bytes());
    assert_eq!(round[&71], 240f64.to_be_bytes());
    // its radius in tenths; the other way round and spaced evenly (read: both 1 then)
    assert_eq!(round[&67], 600u32.to_le_bytes());
    assert_eq!(round[&68], [0u8; 4]);
    assert_eq!(round[&69], [0u8; 4]);
    let back = text::by_id(&text::block_of(text_of(&doc, 6), 72, None).0);
    assert_eq!(back[&68], 1u32.to_le_bytes());
    assert_eq!(back[&69], 1u32.to_le_bytes());
    assert_eq!(back[&67], 455u32.to_le_bytes());
}

/// A text block the app saved: "AbCd" at 30 pt in (255, 50, 100), "Cd" bold, black and 40 pt
/// (the style runs, the base colour, the caret's selection, the box, the corners and the point).
#[test]
fn a_text_down_the_pages_box_holds_the_characters_standing_out_of_its_column() {
    // two letters set upright side by side in a column narrower than they are (the app cut the
    // second off when the box kept was the column's)
    let (doc, _) = text_doc();
    let down = text_of(&doc, 2);
    assert!(down.vertical);
    let chars = down.char_boxes(0, 2, 72);
    let (left, right) = chars.iter().fold((f32::MAX, f32::MIN), |(a, b), c| (a.min(c[0]), b.max(c[2])));
    let [x0, _, x1, _] = down.bounds(72);
    assert!(right - left > x1 - x0 + 2.0, "the letters stand out of the column: {left}..{right} in {x0}..{x1}");
    let (b, _) = text::block_of(down, 72, None);
    let r = text::by_id(&b);
    let rect: Vec<i32> = r[&42].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
    assert!(rect[0] as f32 <= left && rect[2] as f32 >= right, "{rect:?} holds {left}..{right}");
    let extent: Vec<i32> = r[&63].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
    assert_eq!(extent[0], rect[2] - rect[0]);
    // and it comes back where it was
    let (back, _, _) = read(&write(&doc, 1)).unwrap();
    let again = text_of(&back, 2);
    assert!((again.x - down.x).abs() <= 1.0 && (again.y - down.y).abs() <= 1.0);
}

#[test]
fn a_circles_box_reaches_a_line_out_clockwise_and_the_descent_counter_clockwise() {
    // read: radius 100 at 30 px kept as a box 260 across clockwise and 214 counter-clockwise (the
    // app finds the circle's middle from the box's corner by it)
    let extent = |clockwise: bool| {
        let mut t = TextBox::new("Ccw", 400.0, 300.0, 30.0, Rgba::BLACK);
        t.circle = Some(TextCircle { radius: 100.0, clockwise, start: 240.0, end: 270.0, even: false });
        let (b, _) = text::block_of(&t, 72, None);
        let r = text::by_id(&b);
        let e: Vec<i32> = r[&63].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
        let rect: Vec<i32> = r[&42].as_chunks::<4>().0.iter().map(|c| i32::from_le_bytes(*c)).collect();
        // its middle the circle's
        assert_eq!((rect[0] + rect[2], rect[1] + rect[3]), (800, 600));
        e[0]
    };
    assert_eq!(extent(true), 260);
    let ccw = extent(false);
    assert!((210..=220).contains(&ccw), "counter-clockwise box {ccw} (the app's 214 for its face)");
}

#[test]
fn a_face_this_device_hasnt_keeps_its_name() {
    let mut t = TextBox::new("Hi", 10.0, 10.0, 30.0, Rgba::BLACK);
    t.font = "Madeupface-Bold".into();
    let (b, _) = text::block_of(&t, 72, None);
    let r = text::by_id(&b);
    assert_eq!(r[&31], b"Madeupface Bold");
    let list = String::from_utf8_lossy(&r[&57]).into_owned();
    assert!(list.contains("Madeupface Bold") && list.contains("Madeupface-Bold"), "{list}");
    t.font = "Madeupface".into();
    let (b, _) = text::block_of(&t, 72, None);
    assert_eq!(text::by_id(&b)[&31], b"Madeupface Regular");
}

#[test]
fn a_layer_keyed_after_the_file_was_read_is_written_keyed() {
    use crate::editor::Editor;
    use crate::editor::animating::AnimationWork;
    let mut doc = AnimationWork::default().document();
    let layer = doc.add_above(None, LayerKind::Raster);
    doc.layer_mut(layer).unwrap().pixels.set_pixel(100, 60, [0, 0, 0, 255]);
    let (read_doc, _, _) = read(&write(&doc, layer)).unwrap();
    assert!(read_doc.kept.is_some());
    let id = read_doc.all().into_iter().find(|l| l.pixels.pixel(100, 60) == [0, 0, 0, 255]).map(|l| l.id).unwrap();
    let mut e = Editor::new(read_doc);
    e.select_layer(id);
    e.toggle_keyframes();
    e.go_to_frame(1);
    e.set_layer_opacity(0.4);
    e.go_to_frame(9);
    e.set_layer_opacity(1.0);
    let bytes = write(e.document(), e.layer());
    // its row as a keyed layer's (the kept one was not)
    let (tables, _) = keep::tests_parse(&bytes);
    let layers = tables.iter().find(|(n, _)| n == "Layer").map(|(_, t)| t).unwrap();
    let at = |c: &str| layers.columns.iter().position(|(n, _)| n == c).unwrap();
    let keyed: Vec<&Vec<Value>> =
        layers.rows.iter().filter(|r| r[at("TimeLineLayerKeyFrameEnabled")] == Value::Int(1)).collect();
    assert_eq!(keyed.len(), 1);
    assert_eq!(keyed[0][at("LayerType")].as_int().map(|t| t & 1), Some(0), "a keyed layer's type has no raster bit");
    let (back, _, _) = read(&bytes).unwrap();
    let t = back.animation.as_ref().unwrap().timeline().unwrap();
    assert_eq!(t.keyed.len(), 1);
    assert_eq!(back.layer(t.keyed[0].layer).unwrap().pixels.pixel(100, 60), [0, 0, 0, 255]);
}

#[test]
fn a_saved_texts_runs_read_as_its_characters_looks() {
    let hex = |s: &str| -> Vec<u8> {
        (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect()
    };
    let rec = |id: u32, body: Vec<u8>| -> Vec<u8> {
        let mut out = id.to_le_bytes().to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    };
    let mut attrs = Vec::new();
    attrs.extend(rec(
        11,
        hex("0200000000000000020000001a00000000000000000000000000000000000000000002000000020000001a0000000103000000000000abaaaaaaaaaa60400000"),
    ));
    attrs.extend(rec(12, hex("010000000000000004000000020000000000")));
    attrs.extend(rec(13, hex("01000000000000000400000012000000010000000000000000000000000000005e40")));
    attrs.extend(rec(31, b"Tahoma Regular".to_vec()));
    attrs.extend(rec(32, hex("b80b0000")));
    attrs.extend(rec(33, hex("00000000")));
    attrs.extend(rec(34, hex("ffffffff3232323264646464")));
    attrs.extend(rec(35, hex("00000000")));
    attrs.extend(rec(42, hex("20000000380000007700000068000000")));
    attrs.extend(rec(58, hex("08070000")));
    attrs.extend(rec(63, hex("5700000030000000")));
    attrs.extend(rec(64, hex("9cffffff00000000982100000000000098210000c01200009cffffffc0120000")));
    attrs.extend(rec(72, hex("0100000000000000")));
    let blocks = text::blocks(b"AbCd", &attrs, &[], &[]);
    let t = text::text_of(&blocks[0], Vec2::ZERO, 72, &[]);
    assert_eq!(t.text, "AbCd");
    assert!((t.size - 30.0).abs() < 1e-3);
    assert_eq!(t.colour.rgb_hex(), 0xFF3264);
    assert_eq!(t.styles.len(), 4);
    assert!(!t.styles[0].bold && t.styles[2].bold && t.styles[3].bold);
    assert!((t.styles[2].size - 40.0).abs() < 1e-3);
    assert_eq!(t.styles[2].colour.rgb_hex(), 0);
    assert_eq!(t.styles[1].colour.rgb_hex(), 0xFF3264);
    // the point: the box's corner less the first corner's place from it (1 px left of it)
    assert!((t.x - 33.0).abs() < 1e-3 && (t.y - 56.0).abs() < 1e-3, "{} {}", t.x, t.y);
}

fn balloon_doc() -> (Document, LayerId) {
    let mut doc = Document::new(500, 400, 72);
    let rounded = Balloon::new(
        BalloonShape::Rounded {
            on: [Vec2::new(200.0, 50.0), Vec2::new(300.0, 120.0), Vec2::new(200.0, 190.0), Vec2::new(100.0, 120.0)],
            corners: [Vec2::new(300.0, 50.0), Vec2::new(300.0, 190.0), Vec2::new(100.0, 190.0), Vec2::new(100.0, 50.0)],
        },
        5.0,
        Rgba::BLACK,
        Rgba::WHITE,
    );
    let mut rounded = rounded;
    rounded.tails.push(craftstudiopaint_engine::comic::Tail {
        points: vec![Vec2::new(200.0, 160.0), Vec2::new(330.0, 230.0)],
        bend: craftstudiopaint_engine::comic::TailBend::Straight,
        width: 20.0,
        thought: false,
    });
    let id = doc.add_balloon(None, rounded);
    if let Some(l) = doc.layer_mut(id) {
        l.balloons.push(Balloon::new(
            BalloonShape::Box { from: Vec2::new(300.0, 250.0), to: Vec2::new(450.0, 350.0), round: 1.0, ellipse: true },
            3.0,
            Rgba::from_rgb_hex(0x3355AA),
            Rgba::from_rgb_hex(0xFFEEDD),
        ));
        l.texts.push(TextBox::new("Hey", 170.0, 100.0, 30.0, Rgba::BLACK));
        l.text = Some(TextBox::new("Yo", 350.0, 280.0, 24.0, Rgba::BLACK));
    }
    doc.redraw(id);
    (doc, id)
}

#[test]
fn balloon_layers_keep_their_balloons_and_the_texts_in_them() {
    let (doc, id) = balloon_doc();
    let bytes = write(&doc, id);
    let (back, _, _) = read(&bytes).unwrap();
    let l = back.all().into_iter().find(|l| l.kind == LayerKind::Balloon).expect("a balloon layer");
    assert_eq!(l.balloons.len(), 2);
    let src = doc.layer(id).unwrap();
    match (&src.balloons[0].shape, &l.balloons[0].shape) {
        (BalloonShape::Rounded { on: a, corners: c }, BalloonShape::Rounded { on: b, corners: d }) => {
            for k in 0..4 {
                assert!(a[k].distance(b[k]) < 0.01 && c[k].distance(d[k]) < 0.01);
            }
        }
        other => panic!("{other:?}"),
    }
    assert!((l.balloons[0].line - 5.0).abs() < 0.01);
    // its tail: from the press to the tip, as wide at the press
    let t = l.balloons[0].tails.first().expect("a tail");
    assert_eq!(t.points.len(), 2);
    assert!(
        t.points[0].distance(Vec2::new(200.0, 160.0)) < 0.01 && t.points[1].distance(Vec2::new(330.0, 230.0)) < 0.01
    );
    assert!((t.width - 20.0).abs() < 0.01);
    assert!(l.balloons[1].tails.is_empty());
    // the ellipse: a curve through its control points, its colours kept
    assert!(matches!(&l.balloons[1].shape, BalloonShape::Curve(p) if p.len() == 20));
    assert_eq!(l.balloons[1].line_colour.rgb_hex(), 0x3355AA);
    assert_eq!(l.balloons[1].fill_colour.rgb_hex(), 0xFFEEDD);
    // each text where it was, in its balloon
    let mut texts: Vec<&TextBox> = l.texts.iter().collect();
    texts.extend(l.text.as_ref());
    assert_eq!(texts.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["Hey", "Yo"]);
    assert!((texts[0].x - 170.0).abs() <= 1.0 && (texts[0].y - 100.0).abs() <= 1.0, "{} {}", texts[0].x, texts[0].y);
    assert!((texts[1].x - 350.0).abs() <= 1.0 && (texts[1].y - 280.0).abs() <= 1.0);
    // the outlines drawn like the original's
    let (a, b) = (src.pixels.painted_bounds(), l.pixels.painted_bounds());
    assert!(!a.is_empty() && !b.is_empty());
    // the records name the balloons: the first text in balloon 1, the second in balloon 2
    let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
    let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
    let layers = Rows::of(&db, "Layer");
    let row = layers.rows.iter().find(|r| set(&layers, r, "TextLayerString")).unwrap();
    assert_eq!(layers.int(row, "TextLayerType"), 1);
    let first = text::records(layers.get(row, "TextLayerAttributes").unwrap().as_bytes().unwrap());
    let in_balloon = first.iter().find(|(i, _)| *i == 45).map(|(_, b)| u32::from_le_bytes(b[..4].try_into().unwrap()));
    assert_eq!(in_balloon, Some(1));
}

/// Balloons laid as curves with a corner, as quadratic and as cubic curves.
pub(crate) fn curved_balloons() -> Vec<Balloon> {
    use craftstudiopaint_engine::vector::CurveKind;
    let v = Vec2::new;
    let at = [v(100.0, 60.0), v(220.0, 80.0), v(200.0, 200.0), v(80.0, 190.0)];
    let spline = at.iter().enumerate().map(|(k, p)| CurvePoint::new(*p, k == 1)).collect();
    let to = [v(170.0, 40.0), v(260.0, 150.0), v(140.0, 240.0), v(50.0, 120.0)];
    let quadratic =
        at.iter().zip(to).map(|(p, h)| CurvePoint { handles: [Some(h), None], ..CurvePoint::new(*p, false) });
    let cubic = at
        .iter()
        .zip(to)
        .map(|(p, h)| CurvePoint { handles: [Some(h), Some(h + v(10.0, 5.0))], ..CurvePoint::new(*p, false) });
    let shapes = [
        (CurveKind::Spline, spline),
        (CurveKind::Quadratic, quadratic.collect()),
        (CurveKind::Cubic, cubic.collect::<Vec<_>>()),
    ];
    let whole = |(k, (kind, points)): (usize, (CurveKind, Vec<CurvePoint>))| {
        let b = Balloon::new(BalloonShape::Curved { kind, points }, 4.0, Rgba::BLACK, Rgba::WHITE);
        b.moved(v(k as f32 * 20.0, k as f32 * 15.0))
    };
    shapes.into_iter().enumerate().map(whole).collect()
}

#[test]
fn a_balloons_curve_keeps_its_kind_and_its_corners() {
    for (k, b) in curved_balloons().into_iter().enumerate() {
        let mut doc = Document::new(500, 400, 72);
        let id = doc.add_balloon(None, b.clone());
        let (back, _, _) = read(&write(&doc, id)).unwrap();
        let l = back.all().into_iter().find(|l| l.kind == LayerKind::Balloon).expect("a balloon layer");
        let got = &l.balloons[0].shape;
        match (&b.shape, got) {
            // (a cubic one goes out as short straight pieces)
            (BalloonShape::Curved { .. }, BalloonShape::Path(_)) if k == 2 => {}
            (BalloonShape::Curved { kind: a, points: p }, BalloonShape::Curved { kind: b, points: q }) if k < 2 => {
                assert_eq!((a, p.len()), (b, q.len()));
                for (p, q) in p.iter().zip(q) {
                    assert!(p.at.distance(q.at) < 0.01 && p.corner == q.corner, "{p:?} {q:?}");
                    let off = p.handles[0].zip(q.handles[0]).map(|(a, b)| a.distance(b));
                    assert!(p.handles[0].is_some() == off.is_some() && off.unwrap_or(0.0) < 0.01, "{p:?} {q:?}");
                }
            }
            other => panic!("{k}: {other:?}"),
        }
        // the line runs where it did
        let line = comic::outline(got);
        let away = |p: &Vec2| line.iter().map(|q| q.distance(*p)).fold(f32::INFINITY, f32::min);
        assert!(comic::outline(&b.shape).iter().all(|p| away(p) < 4.0), "{k}");
    }
}

#[test]
fn frame_folders_keep_their_frames_and_their_mask_and_lines_are_drawn_again() {
    let mut doc = Document::new(400, 300, 72);
    let mut border = FrameBorder::whole_canvas(400, 300, 5.0);
    border.frames.push(vec![
        Vec2::new(30.0, 30.0),
        Vec2::new(180.0, 30.0),
        Vec2::new(180.0, 140.0),
        Vec2::new(30.0, 140.0),
    ]);
    let (folder, inner) = doc.add_frame_folder(None, border.clone(), true, false);
    let bytes = write(&doc, inner.unwrap_or(folder));
    let (back, _, _) = read(&bytes).unwrap();
    let f = back.all().into_iter().find(|l| l.frame.is_some()).expect("a frame folder");
    let got = f.frame.as_ref().unwrap();
    assert_eq!(got.frames.len(), 2);
    for (a, b) in border.frames.iter().zip(&got.frames) {
        assert_eq!(a.len(), b.len());
        for (p, q) in a.iter().zip(b) {
            assert!(p.distance(*q) < 0.01);
        }
    }
    assert!((got.width - 5.0).abs() < 0.01);
    assert_eq!(f.children.len(), 1);
    // its mask and lines as the original's
    let src = doc.layer(folder).unwrap();
    assert_eq!(src.mask.as_ref().unwrap().hidden, f.mask.as_ref().unwrap().hidden);
    assert_eq!(src.pixels, f.pixels);
    // the folder's row: a mask without the type's mask bit, its lines' level, as the app's
    let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
    let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
    let layers = Rows::of(&db, "Layer");
    let row = layers.rows.iter().find(|r| set(&layers, r, "ComicFrameLineMipmap")).unwrap();
    assert_eq!(layers.int(row, "LayerType"), 0);
    assert_eq!(layers.int(row, "LayerMasking"), 114);
    assert_eq!(layers.int(row, "LayerVisibility") & 2, 2);
    assert!(layers.int(row, "LayerLayerMaskMipmap") != 0);
}

#[test]
fn a_layers_border_tone_and_colour_come_back() {
    let mut doc = Document::new(200, 100, 72);
    let id = doc.layers[0].id;
    if let Some(l) = doc.layer_mut(id) {
        l.pixels.set_pixel(10, 10, [0, 0, 0, 255]);
        l.border = Border { on: true, thickness: 7.0, colour: Rgba::from_rgb_hex(0x2040C0) };
        l.tone = Some(Tone { frequency: 45.0, angle: 30.0, ..Tone::default() });
        l.colour.on = true;
        l.colour.main = Rgba::from_rgb_hex(0x804020);
        l.colour.sub = Rgba::from_rgb_hex(0xF0F0E0);
    }
    let (back, _, _) = read(&write(&doc, id)).unwrap();
    let l = &back.layers[0];
    assert!(l.border.on);
    assert!((l.border.thickness - 7.0).abs() < 1e-6);
    assert_eq!(l.border.colour.rgb_hex(), 0x2040C0);
    let t = l.tone.as_ref().unwrap();
    assert!((t.frequency - 45.0).abs() < 1e-6 && (t.angle - 30.0).abs() < 1e-6);
    assert!(l.colour.on);
    assert_eq!((l.colour.main.rgb_hex(), l.colour.sub.rgb_hex()), (0x804020, 0xF0F0E0));
    // no effect: none written
    let plain = Document::new(64, 64, 72);
    let bytes = write(&plain, plain.layers[0].id);
    let (back, _, _) = read(&bytes).unwrap();
    assert!(!back.layers[0].border.on && back.layers[0].tone.is_none() && !back.layers[0].colour.on);
}

#[test]
fn gray_and_black_and_white_layers_keep_their_own_planes() {
    for (expr, planes_word) in [(Expression::Grey, 2u32), (Expression::from_index(2), 1u32)] {
        let mut doc = Document::expressed(300, 200, 72, expr);
        let id = doc.layers[0].id;
        if let Some(l) = doc.layer_mut(id) {
            for x in 20..120 {
                l.pixels.set_pixel(x, 50, [255, 50, 100, 255]);
                l.pixels.set_pixel(x, 60, [255, 255, 255, 255]);
            }
        }
        let bytes = write(&doc, id);
        // the layer's full-size level: channel order 17, the bytes a pixel 2 (gray) or 1 (one bit)
        let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
        let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
        let (mip, info, off) = (Rows::of(&db, "Mipmap"), Rows::of(&db, "MipmapInfo"), Rows::of(&db, "Offscreen"));
        let layers = Rows::of(&db, "Layer");
        let row = layers.rows.iter().find(|r| layers.int(r, "LayerType") == 1).unwrap();
        let m = mip.main(layers.int(row, "LayerRenderMipmap")).unwrap();
        let i = info.main(mip.int(m, "BaseMipmapInfo")).unwrap();
        let o = off.main(info.int(i, "Offscreen")).unwrap();
        let attr = off.get(o, "Attribute").unwrap().as_bytes().unwrap();
        let p_len = u32_at(attr, 4).unwrap() as usize;
        let param = &attr[16..16 + p_len];
        let vals = 4 + u32_at(param, 0).unwrap() as usize * 2;
        assert_eq!(u32_at(param, vals + 16), Some(17));
        assert_eq!(u32_at(param, vals + 28), Some(planes_word));
        let (back, _, _) = read(&bytes).unwrap();
        let l = &back.layers[0];
        assert_eq!(l.expression.index(), expr.index());
        let shown = |px: [u8; 4]| {
            let f = |v: u8| f32::from(v) / 255.0;
            let s = expr.apply([f(px[0]), f(px[1]), f(px[2]), f(px[3])]);
            (s[0] * 255.0).round() as i32
        };
        let (a, b) = (l.pixels.pixel(50, 50), l.pixels.pixel(50, 60));
        assert_eq!(a[3], 255);
        assert!((i32::from(a[0]) - shown([255, 50, 100, 255])).abs() <= 1, "{expr:?} {a:?}");
        assert_eq!(b, [255, 255, 255, 255]);
        assert_eq!(l.pixels.pixel(5, 5)[3], 0);
    }
}

/// Grey paint of every level at every opacity is written and read back as it was, however often:
/// half clear greys came out a level darker at each save.
#[test]
fn a_gray_layer_saved_over_and_over_keeps_every_level_at_every_opacity() {
    let mut r = Raster::new(256, 256);
    for a in 1..=255u8 {
        for v in 0..=a {
            r.set_pixel(u32::from(v), u32::from(a), [v, v, v, a]);
        }
    }
    let mut now = r.clone();
    for save in 1..=3 {
        let blocks = super::planes::gray_blocks(&now, Expression::Grey);
        now = Raster::new(256, 256);
        super::planes::put_gray(&mut now, &blocks, 256u32.div_ceil(super::BLOCK), 0, 0);
        let off = (0..256 * 256).map(|i| (i % 256, i / 256)).find(|&(x, y)| now.pixel(x, y) != r.pixel(x, y));
        assert_eq!(off.map(|(x, y)| (r.pixel(x, y), now.pixel(x, y))), None, "after save {save}");
    }
}

/// A file of ours with what this app doesn't write added to it: a table of its own naming a data
/// chunk, a column of its own on every layer row.
fn with_unknowns(bytes: &[u8]) -> Vec<u8> {
    let (mut tables, mut chunks) = keep::tests_parse(bytes);
    tables.push((
        "OddTable".to_owned(),
        keep::Table {
            columns: vec![
                ("_PW_ID".into(), "INTEGER".into()),
                ("MainId".into(), "INTEGER".into()),
                ("Note".into(), "TEXT".into()),
                ("Data".into(), "BLOB".into()),
            ],
            rows: vec![vec![
                Value::Int(1),
                Value::Int(1),
                Value::Text("kept".into()),
                Value::Blob(b"extrnlidODDODDODDODDODDODDODDODDODDODD00".to_vec()),
            ]],
        },
    ));
    chunks.insert(b"extrnlidODDODDODDODDODDODDODDODDODDODD00".to_vec(), b"odd payload".to_vec());
    if let Some((_, t)) = tables.iter_mut().find(|(n, _)| n == "Layer") {
        t.columns.push(("OddSetting".into(), "INTEGER".into()));
        for (k, r) in t.rows.iter_mut().enumerate() {
            r.push(Value::Int(1000 + k as i64));
        }
    }
    keep::tests_build(&tables, &chunks)
}

#[test]
fn saving_back_over_a_file_read_keeps_what_this_app_doesnt_write() {
    let (mut doc, first) = {
        let mut d = Document::new(300, 200, 72);
        let a = d.layers[0].id;
        if let Some(l) = d.layer_mut(a) {
            l.pixels.set_pixel(5, 5, [255, 0, 0, 255]);
            l.name = "Kept".into();
        }
        let b = d.add_above(Some(a), LayerKind::Raster);
        if let Some(l) = d.layer_mut(b) {
            l.name = "Painted".into();
        }
        let c = d.add_above(Some(b), LayerKind::Raster);
        if let Some(l) = d.layer_mut(c) {
            l.name = "Hidden later".into();
        }
        d.add_text(None, TextBox::new("Words", 20.0, 20.0, 30.0, Rgba::BLACK));
        (d, a)
    };
    doc.paper.present = true;
    let source = with_unknowns(&write(&doc, first));
    let (mut read_doc, chosen, whole) = read(&source).unwrap();
    // (a text in it isn't read whole as a raster layer is; saving keeps the rest all the same)
    assert!(!whole && read_doc.kept.is_some());
    // one layer painted on, one hidden, one added
    let ids: Vec<LayerId> = read_doc.layers.iter().map(|l| l.id).collect();
    if let Some(l) = read_doc.layer_mut(ids[1]) {
        l.pixels.set_pixel(100, 100, [0, 0, 255, 255]);
    }
    if let Some(l) = read_doc.layer_mut(ids[2]) {
        l.visible = false;
    }
    let added = read_doc.add_layer();
    if let Some(l) = read_doc.layer_mut(added) {
        l.name = "New".into();
    }
    let again = write(&read_doc, chosen);
    let (tables, chunks) = keep::tests_parse(&again);
    let table = |n: &str| tables.iter().find(|(t, _)| t == n).map(|(_, t)| t).unwrap();
    // the table of its own, whole, with the chunk it names
    let odd = table("OddTable");
    assert_eq!(odd.rows.len(), 1);
    assert!(odd.rows[0].contains(&Value::Text("kept".into())));
    assert_eq!(
        chunks.get(b"extrnlidODDODDODDODDODDODDODDODDODDODD00".as_slice()).map(Vec::as_slice),
        Some(&b"odd payload"[..])
    );
    // every layer keeps its own column and its number, the changed one too; the new one none of the
    // file's
    let layers = table("Layer");
    let value =
        |row: &Vec<Value>, c: &str| layers.columns.iter().position(|(n, _)| n == c).and_then(|k| row.get(k)).cloned();
    let by_name =
        |name: &str| layers.rows.iter().find(|r| value(r, "LayerName") == Some(Value::Text(name.into()))).unwrap();
    let source_tables = keep::tests_parse(&source).0;
    let src_layers = &source_tables.iter().find(|(t, _)| t == "Layer").unwrap().1;
    let src_value = |name: &str, c: &str| {
        let at = |c: &str| src_layers.columns.iter().position(|(n, _)| n == c).unwrap();
        src_layers.rows.iter().find(|r| r[at("LayerName")] == Value::Text(name.into())).map(|r| r[at(c)].clone())
    };
    for name in ["Kept", "Painted", "Hidden later", "Words"] {
        assert_eq!(value(by_name(name), "OddSetting"), src_value(name, "OddSetting"), "{name} kept its column");
        assert_eq!(value(by_name(name), "MainId"), src_value(name, "MainId"), "{name} kept its number");
    }
    assert_eq!(value(by_name("Hidden later"), "LayerVisibility").and_then(|v| v.as_int()).map(|v| v & 1), Some(0));
    assert_eq!(value(by_name("Painted"), "MainId"), src_value("Painted", "MainId"));
    assert_eq!(value(by_name("New"), "OddSetting"), Some(Value::Null));
    assert_eq!(value(by_name("Painted"), "LayerUuid"), src_value("Painted", "LayerUuid"));
    let top = src_layers.rows.iter().filter_map(|r| r[1].as_int()).max().unwrap();
    assert!(value(by_name("New"), "MainId").and_then(|v| v.as_int()).unwrap() > top);
    // and it reads back as edited
    let (back, _, _) = read(&again).unwrap();
    let names: Vec<&str> = back.layers.iter().map(|l| l.name.as_str()).collect();
    assert_eq!(names, ["Kept", "Painted", "Hidden later", "Words", "New"]);
    assert_eq!(back.layers[0].pixels.pixel(5, 5), [255, 0, 0, 255]);
    assert_eq!(back.layers[1].pixels.pixel(100, 100), [0, 0, 255, 255]);
    assert!(!back.layers[2].visible);
    assert_eq!(back.layers[3].text.as_ref().map(|t| t.text.as_str()), Some("Words"));
    // a document resized since keeps none of it
    let mut resized = read(&source).unwrap().0;
    resized.width += 10;
    assert!(keep::carry(&resized).is_none());
}

/// Writes our files of each kind for opening in the app we match (by hand: `CLIP_OUT=<folder>
/// cargo test -p craftstudiopaint-core --lib clip::kinds_tests::write_kind_samples -- --ignored`);
/// with `CLIP_IN` naming a file the app saved, also that file read and saved back with one
/// layer's name changed.
#[test]
#[ignore]
fn write_kind_samples() {
    let Some(dir) = std::env::var_os("CLIP_OUT") else { return };
    let dir = std::path::PathBuf::from(dir);
    let (doc, ids) = text_doc();
    std::fs::write(dir.join("ours_text.clip"), write(&doc, ids[0])).unwrap();
    let (doc, id) = balloon_doc();
    std::fs::write(dir.join("ours_balloon.clip"), write(&doc, id)).unwrap();
    let mut doc = Document::new(600, 400, 72);
    let mut border = FrameBorder::whole_canvas(600, 400, 5.0);
    border.frames = vec![
        vec![Vec2::new(20.0, 20.0), Vec2::new(290.0, 20.0), Vec2::new(290.0, 380.0), Vec2::new(20.0, 380.0)],
        vec![Vec2::new(310.0, 20.0), Vec2::new(580.0, 20.0), Vec2::new(580.0, 380.0), Vec2::new(310.0, 380.0)],
    ];
    let (_, inner) = doc.add_frame_folder(None, border, true, false);
    if let Some(l) = inner.and_then(|i| doc.layer_mut(i)) {
        for x in 0..600 {
            for y in 190..210 {
                l.pixels.set_pixel(x, y, [200, 0, 0, 255]);
            }
        }
    }
    std::fs::write(dir.join("ours_frame.clip"), write(&doc, inner.unwrap_or(0))).unwrap();
    let mut doc = Document::new(300, 200, 72);
    let id = doc.layers[0].id;
    if let Some(l) = doc.layer_mut(id) {
        for x in 50..250 {
            for y in 80..120 {
                l.pixels.set_pixel(x, y, [60, 60, 60, 255]);
            }
        }
        l.border = Border { on: true, thickness: 7.0, colour: Rgba::from_rgb_hex(0x2040C0) };
        l.tone = Some(Tone { frequency: 45.0, ..Tone::default() });
    }
    std::fs::write(dir.join("ours_effects.clip"), write(&doc, id)).unwrap();
    for (name, expr) in [("ours_gray.clip", Expression::Grey), ("ours_mono.clip", Expression::from_index(2))] {
        let mut doc = Document::expressed(300, 200, 72, expr);
        let id = doc.layers[0].id;
        if let Some(l) = doc.layer_mut(id) {
            for x in 30..270 {
                for y in 60..80 {
                    l.pixels.set_pixel(x, y, [255, 50, 100, 255]);
                }
            }
        }
        std::fs::write(dir.join(name), write(&doc, id)).unwrap();
    }
    // each of the app's files in `CLIP_IN` saved back (what isn't changed kept as it was, the first
    // layer renamed) and written afresh by ours alone
    if let Some(src) = std::env::var_os("CLIP_IN") {
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_owned();
            if !stem.starts_with("ref_") || path.extension().and_then(|e| e.to_str()) != Some("clip") {
                continue;
            }
            let (mut doc, chosen, _) = read(&std::fs::read(&path).unwrap()).unwrap();
            let mut fresh = doc.clone();
            fresh.kept = None;
            std::fs::write(dir.join(format!("{stem}_fresh.clip")), write(&fresh, chosen)).unwrap();
            if let Some(l) = doc.layers.first_mut() {
                l.name = format!("{} back", l.name);
            }
            std::fs::write(dir.join(format!("{stem}_back.clip")), write(&doc, chosen)).unwrap();
        }
    }
}

/// Reads the app's own files named in `CLIP_REF` (a folder; by hand) and checks what they hold
/// (files made for this: texts, balloons, frames, effects, gray and black and white).
#[test]
#[ignore]
fn read_the_apps_kind_samples() {
    let Some(dir) = std::env::var_os("CLIP_REF") else { return };
    let dir = std::path::PathBuf::from(dir);
    let load = |n: &str| read(&std::fs::read(dir.join(n)).unwrap()).unwrap().0;
    let doc = load("ref_text1.clip");
    let texts: Vec<&Layer> = doc.all().into_iter().filter(|l| l.kind == LayerKind::Text).collect();
    assert_eq!(texts.len(), 4);
    for l in &texts {
        let t = l.text.as_ref().unwrap();
        eprintln!(
            "{}: at {:.1},{:.1} size {} vertical {} bold {} box {:?} align {:?}",
            t.text, t.x, t.y, t.size, t.vertical, t.bold, t.frame, t.align
        );
        eprintln!("   bounds {:?} drawn {:?}", t.bounds(doc.dpi), l.pixels.painted_bounds());
    }
    let t = |k: usize| texts[k].text.as_ref().unwrap();
    assert_eq!((t(0).x, t(0).y), (101.0, 99.0));
    assert!(t(1).vertical && t(1).bold);
    assert!(t(2).frame.is_some() && t(3).frame.is_some());
    assert_eq!(t(3).align, TextAlign::Centre);
    assert!(t(3).underline);
    let doc = load("ref_kinds1.clip");
    let balloon = doc.all().into_iter().find(|l| l.kind == LayerKind::Balloon).expect("a balloon layer");
    assert_eq!(balloon.balloons.len(), 1);
    assert!(matches!(balloon.balloons[0].shape, BalloonShape::Rounded { .. }));
    let mut words: Vec<&str> = balloon.texts.iter().map(|t| t.text.as_str()).collect();
    words.extend(balloon.text.as_ref().map(|t| t.text.as_str()));
    eprintln!("balloon texts {words:?}");
    assert!(words.contains(&"Hey"));
    let frame = doc.all().into_iter().find(|l| l.frame.is_some()).expect("a frame folder");
    assert_eq!(frame.frame.as_ref().unwrap().frames.len(), 1);
    let lines = doc.all().into_iter().find(|l| l.kind == LayerKind::Vector).expect("a vector layer");
    assert_eq!(lines.strokes.len(), 2);
    assert!(lines.border.on && (lines.border.thickness - 7.0).abs() < 1e-6);
    assert!((lines.tone.as_ref().unwrap().frequency - 45.0).abs() < 1e-6);
    let doc = load("ref_gradient2.clip");
    let grad = doc.all().into_iter().find(|l| l.kind == LayerKind::Gradient).expect("a gradient layer");
    assert_eq!(grad.gradient.as_ref().unwrap().stops.len(), 6);
    let doc = load("ref_fills.clip");
    assert!(doc.all().iter().any(|l| l.kind == LayerKind::Fill && l.fill.rgb_hex() == 0x3366CC));
    assert!(doc.all().iter().any(|l| l.kind == LayerKind::Gradient));
    let doc = load("ref_material.clip");
    let mat = doc.all().into_iter().find(|l| l.kind == LayerKind::Image).expect("an image material");
    let m = mat.material.as_ref().unwrap();
    eprintln!("material: centre {:?} scale {} {} angle {}", m.centre, m.scale_x, m.scale_y, m.angle);
    assert_eq!((m.picture.width(), m.picture.height()), (64, 48));
    assert!((m.angle - 29.0231).abs() < 0.01 && (m.scale_x - 151.93).abs() < 0.05);
    assert!(m.centre.distance(Vec2::new(814.532, 608.063)) < 0.01);
    assert!(!mat.pixels.painted_bounds().is_empty());
    for (name, gray) in [("ref_gray.clip", true), ("ref_mono.clip", false)] {
        let doc = load(name);
        let l = &doc.layers[0];
        let b = l.pixels.painted_bounds();
        assert!(!b.is_empty(), "{name} painted");
        eprintln!("{name}: painted {b:?}");
        let mid = l.pixels.pixel(((b.x0 + b.x1) / 2) as u32, ((b.y0 + b.y1) / 2) as u32);
        eprintln!("   middle {mid:?}");
        if gray {
            assert!(mid[3] > 0);
        }
    }
}

#[test]
fn an_image_materials_placing_is_read_from_where_its_corners_stand() {
    // a 20 x 10 picture doubled across, half again down, turned 30 degrees, its middle at (100, 80)
    let (w, h) = (20.0f32, 10.0f32);
    let (s, c) = 30f32.to_radians().sin_cos();
    let place = |x: f32, y: f32| {
        let (u, v) = ((x - w / 2.0) * 2.0, (y - h / 2.0) * 1.5);
        Vec2::new(100.0 + u * c - v * s, 80.0 + u * s + v * c)
    };
    let mut blob = [0u8; 184];
    blob[32..36].copy_from_slice(&20u32.to_be_bytes());
    blob[36..40].copy_from_slice(&10u32.to_be_bytes());
    for (k, (x, y)) in [(0.0, 0.0), (w, 0.0), (0.0, h), (w, h)].into_iter().enumerate() {
        let p = place(x, y);
        blob[120 + 16 * k..128 + 16 * k].copy_from_slice(&f64::from(p.x).to_be_bytes());
        blob[128 + 16 * k..136 + 16 * k].copy_from_slice(&f64::from(p.y).to_be_bytes());
    }
    let m = kinds::read_material(&blob, Raster::new(20, 10), Vec2::ZERO).unwrap();
    assert!(m.centre.distance(Vec2::new(100.0, 80.0)) < 1e-3);
    assert!((m.scale_x - 200.0).abs() < 1e-3 && (m.scale_y - 150.0).abs() < 1e-3);
    assert!((m.angle - 30.0).abs() < 1e-3 && !m.flip_y);
    // a blob of another picture's size isn't one
    assert!(kinds::read_material(&blob, Raster::new(21, 10), Vec2::ZERO).is_none());
}

#[test]
fn image_material_layers_keep_their_picture_and_placing() {
    use craftstudiopaint_engine::image_layer::ImageMaterial;
    let mut doc = Document::new(300, 200, 72);
    let mut picture = Raster::new(40, 30);
    for y in 0..30 {
        for x in 0..40 {
            picture.set_pixel(x, y, [x as u8 * 6, y as u8 * 8, 200, 255]);
        }
    }
    let mut m = ImageMaterial::new(picture.clone(), 50.0, 40.0);
    m.scale_x = 150.0;
    m.scale_y = 120.0;
    m.angle = 29.0;
    let id = doc.add_above(None, LayerKind::Image);
    if let Some(l) = doc.layer_mut(id) {
        l.material = Some(m.clone());
    }
    doc.redraw(id);
    let bytes = write(&doc, id);
    // the blob as the app lays one out: its words, the picture's size, its corners at byte 120
    let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
    let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
    let layers = Rows::of(&db, "Layer");
    let row = layers.rows.iter().find(|r| set(&layers, r, "ResizableImageInfo")).unwrap();
    let blob = layers.get(row, "ResizableImageInfo").unwrap().as_bytes().unwrap();
    assert_eq!(blob.len(), 184);
    assert_eq!(u32_at(blob, 0), Some(120));
    assert_eq!((u32_at(blob, 32), u32_at(blob, 36)), (Some(40), Some(30)));
    assert_eq!(layers.int(row, "LayerType"), 0);
    assert_eq!(layers.int(row, "DrawToRenderOffscreenType"), 20);
    let (back, _, _) = read(&bytes).unwrap();
    let l = back.all().into_iter().find(|l| l.kind == LayerKind::Image).expect("an image material");
    let got = l.material.as_ref().unwrap();
    assert_eq!(got.picture, picture);
    assert!(got.centre.distance(m.centre) < 1e-3);
    assert!((got.scale_x - 150.0).abs() < 1e-3 && (got.scale_y - 120.0).abs() < 1e-3);
    assert!((got.angle - 29.0).abs() < 1e-3);
    // drawn as the original (within a pixel at its edges)
    let (a, b) = (l.pixels.painted_bounds(), doc.layer(id).unwrap().pixels.painted_bounds());
    assert!(
        (a.x0 - b.x0).abs() <= 1 && (a.y0 - b.y0).abs() <= 1 && (a.x1 - b.x1).abs() <= 1 && (a.y1 - b.y1).abs() <= 1
    );
}

#[test]
fn fill_layers_keep_their_colour_as_a_fill() {
    let mut doc = Document::new(200, 100, 72);
    let id = doc.add_fill(None, Rgba::from_rgb_hex(0x3366CC));
    if let Some(m) = doc.layer_mut(id).and_then(|l| l.mask.as_mut()) {
        m.hidden.set_pixel(10, 10, [0, 0, 0, 255]);
    }
    let bytes = write(&doc, id);
    let sqli = u64::from_be_bytes(bytes[48..56].try_into().unwrap()) as usize;
    let db = sqlite::open(&bytes[sqli + 16..]).unwrap();
    let layers = Rows::of(&db, "Layer");
    let row = layers.rows.iter().find(|r| set(&layers, r, "GradationFillInfo")).unwrap();
    // masked: the type's mask bit alone (no raster bit), drawn from its settings
    assert_eq!(layers.int(row, "LayerType"), 2);
    assert_eq!(layers.int(row, "DrawToRenderOffscreenType"), 60);
    let (back, _, _) = read(&bytes).unwrap();
    let l = back.all().into_iter().find(|l| l.kind == LayerKind::Fill).expect("a fill layer");
    assert_eq!(l.fill.rgb_hex(), 0x3366CC);
    assert_eq!(l.mask.as_ref().unwrap().hidden.pixel(10, 10)[3], 255);
}

#[test]
fn gradient_layers_keep_their_stops_and_line() {
    use craftstudiopaint_engine::fills::{Gradient, GradientStop};
    let mut doc = Document::new(400, 300, 72);
    let id = doc.add_above(None, LayerKind::Gradient);
    let mut g = Gradient::new_layer(Rgba::from_rgb_hex(0x204080), Rgba::WHITE, 400, 300);
    g.stops.insert(1, GradientStop::new(0.25, Rgba::new(1.0, 0.0, 0.0, 0.5)));
    g.start = (30.0, 40.0);
    g.end = (350.0, 260.0);
    if let Some(l) = doc.layer_mut(id) {
        l.gradient = Some(g.clone());
    }
    let (back, _, _) = read(&write(&doc, id)).unwrap();
    let l = back.all().into_iter().find(|l| l.kind == LayerKind::Gradient).expect("a gradient layer");
    let got = l.gradient.as_ref().unwrap();
    assert_eq!(got.stops.len(), 3);
    for (a, b) in g.stops.iter().zip(&got.stops) {
        assert!((a.at - b.at).abs() < 1e-4);
        assert_eq!(a.colour.rgb_hex(), b.colour.rgb_hex());
        assert!((a.colour.a - b.colour.a).abs() < 0.01);
    }
    assert_eq!((got.start, got.end), (g.start, g.end));
}

#[test]
fn an_animation_work_with_text_and_balloon_layers_goes_out_and_comes_back_and_saves_back() {
    use crate::editor::animating::AnimationWork;
    let mut doc = AnimationWork::default().document();
    doc.add_text(None, TextBox::new("Title", 20.0, 20.0, 30.0, Rgba::BLACK));
    let (balloons, _) = balloon_doc();
    if let Some(b) = balloons.all().into_iter().find(|l| l.kind == LayerKind::Balloon) {
        let id = doc.add_balloon(None, b.balloons[0].clone());
        if let Some(l) = doc.layer_mut(id) {
            l.texts = b.texts.clone();
        }
        doc.redraw(id);
    }
    let timelines = doc.animation.as_ref().map(|a| a.timelines.len());
    assert!(timelines.is_some_and(|n| n > 0));
    let chosen = doc.layers[0].id;
    let check = |d: &Document| {
        assert_eq!(d.animation.as_ref().map(|a| a.timelines.len()), timelines, "the timelines come back");
        assert!(d.all().iter().any(|l| l.anim_folder), "the animation folder comes back");
        assert!(
            d.all().iter().any(|l| l.kind == LayerKind::Text && l.text.as_ref().is_some_and(|t| t.text == "Title"))
        );
        assert!(
            d.all()
                .iter()
                .any(|l| l.kind == LayerKind::Balloon && l.text.iter().chain(&l.texts).any(|t| t.text == "Hey"))
        );
    };
    let first = write(&doc, chosen);
    let (back, _, _) = read(&first).unwrap();
    check(&back);
    // saved back over the file read: kept layers and the timelines both come back, the file's own
    // timelines not carried beside the ones written anew (no more chunks than before)
    assert!(back.kept.is_some());
    let chosen = back.layers[0].id;
    let second = write(&back, chosen);
    let (again, _, _) = read(&second).unwrap();
    check(&again);
    let chunks = |b: &[u8]| b.windows(8).filter(|w| *w == b"CHNKExta").count();
    assert_eq!(chunks(&second), chunks(&first));
    let folder = |d: &Document| d.all().into_iter().find(|l| l.anim_folder).map(|l| l.id).unwrap();
    let keys = |d: &Document| {
        d.animation.as_ref().and_then(|a| a.timelines.first()).and_then(|t| t.track(folder(d))).map(|t| t.keys.clone())
    };
    assert!(keys(&back).is_some_and(|k| !k.is_empty()));
    assert_eq!(keys(&again), keys(&back), "the cel track still names its folder");
}
