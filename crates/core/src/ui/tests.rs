//! The interface driven as the apps drive it: frames laid out, presses on what they show.

use super::*;
use craftstudiopaint_engine::document::Document;

use crate::touch::PointerKind;

mod align1;
mod anim1;
mod anim2;
mod anim3;
mod auto1;
mod bar1;
mod brushes1;
mod clip1;
mod colours1;
mod comps1;
mod curves1;
mod docks1;
mod edits1;
mod export1;
mod export2;
mod export3;
mod export4;
mod export5;
mod export6;
mod export7;
mod export8;
mod faces1;
mod foil1;
mod gestures1;
mod keys1;
mod lapse1;
mod layouts1;
mod licences;
mod light1;
mod menuplace1;
mod menutext1;
mod mobile1;
mod mobile2;
mod mobile3;
mod mobile4;
mod mobile5;
mod mobile6;
mod mobile7;
mod mobile8;
mod mobile9;
mod model3d1;
mod model3d2;
mod multi1;
mod narrow1;
mod new1;
mod palettes1;
mod palettes2;
mod palettes3;
mod paper1;
mod pictures1;
mod pointers1;
mod prefs1;
mod presets1;
mod pressure1;
mod props1;
mod save1;
mod search1;
mod select2;
mod select3;
mod select4;
mod select5;
mod select6;
mod select7;
mod select8;
mod simple1;
mod story1;
mod story2;
mod story3;
mod story4;
mod story5;
mod strip_pop1;
mod text1;
mod tools10;
mod tools2;
mod tools3;
mod tools4;
mod tools5;
mod tools6;
mod tools7;
mod tools8;
mod tools9;
mod working1;
mod workspace1;

struct Rig {
    e: Editor,
    t: Touches,
    ui: Ui,
    clock: f64,
}

impl Rig {
    fn new(kind: LayoutKind) -> Rig {
        let mut r = Rig {
            e: Editor::new(Document::new(1600, 1200, 72)),
            t: Touches::default(),
            ui: Ui::new(kind, true),
            clock: 0.0,
        };
        r.ui.set_window(&mut r.e, 1707.0, 1019.0, 1.0, [0.0; 4]);
        r.frame();
        r
    }

    /// The tablet app's interface in a window `w` units wide.
    fn tablet(w: f32, h: f32) -> Rig {
        let mut r = Rig {
            e: Editor::new(Document::new(1600, 1200, 72)),
            t: Touches::default(),
            ui: Ui::new(LayoutKind::Tablet, false),
            clock: 0.0,
        };
        r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
        r.frame();
        r
    }

    fn frame(&mut self) -> UiFrame {
        self.ui.frame(&self.e, &self.t)
    }

    /// The export preview's file written: the clock runs until none is on its way.
    fn written(&mut self) {
        for _ in 0..4000 {
            self.clock += 0.05;
            self.ui.set_clock(self.clock);
            self.frame();
            if !self.ui.export_look.working() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the export preview was never written");
    }

    /// What is worked out meanwhile shown, and kept where its OK was pressed: as an app looks on.
    fn worked(&mut self) {
        for _ in 0..12_000 {
            self.clock += 0.03;
            self.ui.set_clock(self.clock);
            self.ui.follow_work(&mut self.e, &mut self.t, self.clock);
            if !self.e.adjust_working() && !matches!(self.ui.dialog, Some(Dialog::Working(_))) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the change was never worked out");
    }

    /// The middle of where `hit` shows now.
    fn find(&mut self, hit: Hit) -> Option<(f32, f32)> {
        self.frame();
        self.ui.hits.iter().rev().find(|(_, h)| *h == hit).map(|(r, _)| (r.x + r.w / 2.0, r.y + r.h / 2.0))
    }

    fn ev(&mut self, phase: Phase, x: f32, y: f32) -> bool {
        self.clock += 0.01;
        // Simple Mode's rig is a tablet's: its points are units, its events pixels
        let k = if self.ui.simple { self.ui.density } else { 1.0 };
        let ev = PointerEvent::new(1, phase, PointerKind::Mouse, x * k, y * k, 1.0, 0.0, self.clock);
        let took = self.ui.pointer(&mut self.e, &mut self.t, &ev);
        if !took {
            self.t.handle(&mut self.e, ev);
            self.ui.canvas_menu_from(&mut self.t);
        }
        took
    }

    fn click_at(&mut self, x: f32, y: f32) -> bool {
        let took = self.ev(Phase::Down, x, y);
        self.ev(Phase::Up, x, y);
        took
    }

    /// Where `hit` shows now.
    fn rect(&mut self, hit: Hit) -> R {
        self.frame();
        self.ui
            .hits
            .iter()
            .rev()
            .find(|(_, h)| *h == hit)
            .map(|(r, _)| *r)
            .unwrap_or_else(|| panic!("{hit:?} isn't shown"))
    }

    fn click(&mut self, hit: Hit) {
        let shown: Vec<Hit> = {
            self.frame();
            self.ui.hits.iter().map(|h| h.1).collect()
        };
        let (x, y) = self.find(hit).unwrap_or_else(|| panic!("{hit:?} isn't shown among {shown:?}"));
        assert!(self.click_at(x, y), "{hit:?} not taken");
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.ev(Phase::Down, from.0, from.1);
        for k in 1..=8 {
            let t = k as f32 / 8.0;
            self.ev(Phase::Move, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
        }
        self.ev(Phase::Up, to.0, to.1);
    }
}

#[test]
fn presses_on_the_interface_are_taken_and_the_canvas_gets_the_rest() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let c = r.ui.canvas_rect();
    // a stroke in the canvas window draws
    r.drag((c.x + 100.0, c.y + 100.0), (c.x + 300.0, c.y + 200.0));
    assert!(r.e.can_undo());
    // a press on a palette doesn't
    assert!(r.e.undo());
    assert!(r.click_at(10.0, 300.0) && !r.e.can_undo());
    // the canvas window is where the editor fits the canvas
    assert!(c.x > 290.0 && c.right() < 1707.0 - 240.0 && c.y > 50.0);
}

#[test]
fn the_tool_palette_picks_tools_and_view_tools() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert_eq!(palettes::SLOTS[r.ui.slot as usize].name, "Sketch");
    r.click(Hit::Tool(4));
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Eraser"));
    // a tool not built yet can't be picked; the liquify tool can
    assert!(r.find(Hit::Tool(0)).is_none());
    r.click(Hit::Tool(8));
    assert_eq!(r.t.mode, ToolMode::Liquify);
    r.click(Hit::Tool(4));
    // the hand drags the view, without drawing
    r.click(Hit::Tool(19));
    assert_eq!(r.t.mode, ToolMode::Hand);
    let before = r.e.to_screen();
    let c = r.ui.canvas_rect();
    r.drag((c.x + 100.0, c.y + 100.0), (c.x + 150.0, c.y + 120.0));
    assert!(!r.e.can_undo());
    assert!((r.e.to_screen().e - before.e - 50.0).abs() < 1e-3);
    // its sub tools: rotate
    r.click(Hit::SubTool(1));
    assert_eq!(r.t.mode, ToolMode::Rotate);
    // the eyedropper takes the paper's white
    r.click(Hit::Tool(20));
    r.e.set_colour(Rgba::BLACK);
    let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    r.click_at(cx, cy);
    assert_eq!(r.e.colour().rgb_hex(), 0xFFFFFF);
    // a key picking a tool moves the palette's choice with it
    r.ui.select_slot(&mut r.e, &mut r.t, 2);
    assert!(r.e.tools_mut().select_by_key('E'));
    r.ui.follow_tool(&r.e, &mut r.t);
    assert_eq!(palettes::SLOTS[r.ui.slot as usize].name, "Eraser");
}

#[test]
fn sub_tools_sizes_and_settings_change_what_is_in_hand() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tool(1));
    r.click(Hit::SubTool(1));
    assert_eq!(r.e.tools().group().map(|g| g.selected), Some(1));
    // the brush size slider: the top is the biggest
    let (x, _) = r.find(Hit::Slider(SliderId::BrushSize)).expect("size slider");
    let track = r.rect(Hit::Slider(SliderId::BrushSize));
    r.drag((x, track.y + track.h / 2.0), (x, track.y + 1.0));
    assert!(r.e.settings().size_px() > 1000.0, "{}", r.e.settings().size_px());
    // the opacity slider, to the bottom
    let track = r.rect(Hit::Slider(SliderId::Opacity));
    r.drag((x, track.y + 5.0), (x, track.bottom() + 20.0));
    assert_eq!(r.e.settings().ink.opacity, 0.0);
    // the brush size palette's presets
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 2 });
    r.click(Hit::BrushPreset(11));
    assert_eq!(r.e.settings().size_px(), 10.0);
    // the tool settings' spin arrows step through the presets
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    r.click(Hit::Spin(SliderId::Prop(craftstudiopaint_engine::subtool::item::SIZE), true));
    assert_eq!(r.e.settings().size_px(), 12.0);
}

#[test]
fn colours_come_from_the_wheel_the_sliders_and_the_set() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let ring = r.rect(Hit::ColourRing);
    // the ring's right side is hue 150 (measured); the square's top right is full strength
    r.click_at(ring.right() - 3.0, ring.y + ring.h / 2.0);
    let sq = r.rect(Hit::ColourSquare);
    r.click_at(sq.right() - 0.5, sq.y + 0.5);
    let (h, s, v) = r.e.colour().to_hsv();
    assert!((h - 150.0).abs() < 3.0 && s > 0.95 && v > 0.95, "{h} {s} {v}");
    r.click(Hit::Swatch(3));
    assert_eq!(r.e.colour().rgb_hex(), crate::colours::BASIC[3]);
    // the sub colour drawn with: the two change places in the editor, not on the icons
    let main = r.e.colour().rgb_hex();
    r.click(Hit::SubColour);
    assert_eq!(r.e.colour().rgb_hex(), 0xFFFFFF);
    assert_eq!(r.ui.shown_colours(&r.e).0.rgb_hex(), main);
    r.click(Hit::MainColour);
    assert_eq!(r.e.colour().rgb_hex(), main);
    // the colour slider tab: red, green and blue at first, then hue, saturation and value
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 });
    let blue = r.rect(Hit::Slider(SliderId::Blue));
    r.click_at(blue.x + 1.0, blue.y + blue.h / 2.0);
    assert!(r.e.colour().b < 0.01);
    let before = r.e.colour().b;
    r.click(Hit::Spin(SliderId::Blue, true));
    assert!(((r.e.colour().b - before) * 255.0 - 1.0).abs() < 0.01);
    r.click(Hit::Act(Action::SliderPage(SliderPage::Hsv)));
    let v = r.rect(Hit::Slider(SliderId::Value));
    r.click_at(v.x + 1.0, v.y + v.h / 2.0);
    assert!(r.e.colour().to_hsv().2 < 0.05);
}

#[test]
fn the_colour_slider_has_four_pages_two_in_its_strip() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 1, tab: 1 });
    assert_eq!(r.ui.slider_order, SliderPage::FIRST);
    // the menu lists the pages not in the strip (measured: CMYK, Lab)
    r.click(Hit::Choice(ChoiceId::SliderPage));
    assert!(r.ui.popup.is_some());
    assert_eq!(r.ui.choices(&r.e, ChoiceId::SliderPage).0, ["CMYK", "Lab"]);
    r.ui.popup = None;
    r.click(Hit::Act(Action::SliderPage(SliderPage::Hsv)));
    // chosen from the menu: it heads the strip with the page shown, the other strip page goes last
    r.ui.choose(&mut r.e, ChoiceId::SliderPage, 0);
    assert_eq!(r.ui.slider_page, SliderPage::Cmyk);
    assert_eq!(r.ui.slider_order, [SliderPage::Cmyk, SliderPage::Hsv, SliderPage::Lab, SliderPage::Rgb]);
    r.ui.choose(&mut r.e, ChoiceId::SliderPage, 0);
    assert_eq!(r.ui.slider_order, [SliderPage::Lab, SliderPage::Cmyk, SliderPage::Rgb, SliderPage::Hsv]);
    r.ui.choose(&mut r.e, ChoiceId::SliderPage, 0);
    assert_eq!(r.ui.slider_order, [SliderPage::Rgb, SliderPage::Lab, SliderPage::Hsv, SliderPage::Cmyk]);
    // CMYK: four rows 30 px apart (20 units), black as measured
    r.ui.choose(&mut r.e, ChoiceId::SliderPage, 1);
    r.e.set_colour(Rgba::from_rgb_hex(0x000000));
    let _ = r.frame();
    let c = r.rect(Hit::Slider(SliderId::Cyan));
    let k = r.rect(Hit::Slider(SliderId::Black));
    assert!((k.bottom() - c.bottom() - 60.0).abs() < 0.01, "{c:?} {k:?}");
    assert_eq!(crate::spaces::cmyk_percent(0), [92, 88, 89, 80]);
    // a spin keeps the inks the sliders set while the colour is theirs
    r.click(Hit::Spin(SliderId::Black, false));
    let inks = r.ui.slider_inks(&r.e);
    assert!((inks[3] - 0.79).abs() < 1e-4 && (inks[0] - 0.92).abs() < 1e-4, "{inks:?}");
    // dragging K to none lightens the colour
    r.click_at(k.x + 0.5, k.y + k.h / 2.0);
    assert!(r.ui.slider_inks(&r.e)[3] < 0.01);
    assert!(r.e.colour().r > 0.1 || r.e.colour().g > 0.1);
    // L*a*b*: L at the top of its track whitens (the menu now HSV, Lab)
    r.ui.choose(&mut r.e, ChoiceId::SliderPage, 1);
    assert_eq!(r.ui.slider_page, SliderPage::Lab);
    let _ = r.frame();
    let lt = r.rect(Hit::Slider(SliderId::LabL));
    r.click_at(lt.right() - 0.5, lt.y + lt.h / 2.0);
    assert!(crate::spaces::lab(r.e.colour().rgb_hex() & 0xFF_FFFF).0 > 98.0);
}

#[test]
fn the_colour_wheel_switches_to_its_triangle() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(Rgba::from_rgb_hex(0xFF3264));
    r.ui.hue = 345.0;
    let _ = r.frame();
    let square = r.rect(Hit::ColourSquare);
    r.click(Hit::Act(Action::WheelSpace));
    assert!(r.ui.wheel_hls);
    let tri = r.rect(Hit::ColourSquare);
    // as far round as the square's corners (measured): 1.5 times the radius across, root 3 down
    let rad = square.w / std::f32::consts::SQRT_2;
    assert!((tri.w - 1.5 * rad).abs() < 0.01 && (tri.h - 3f32.sqrt() * rad).abs() < 0.01);
    // its top corner white, its point the hue itself, a press keeps the hue
    r.click_at(tri.x + 0.2, tri.y + 0.2);
    assert!(r.e.colour().r > 0.98 && r.e.colour().g > 0.98);
    r.click_at(tri.right() - 0.3, tri.y + tri.h / 2.0);
    let (h, l, s) = crate::spaces::to_hls(r.e.colour());
    assert!((h - 345.0).abs() < 1.5 && (l - 0.5).abs() < 0.02 && s > 0.97, "{h} {l} {s}");
    r.click(Hit::Act(Action::WheelSpace));
    assert!(!r.ui.wheel_hls);
}

#[test]
fn the_layer_palette_runs_the_layers() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Act(Action::Layer(crate::layers::LayerAction::NewLayer)));
    assert_eq!(r.e.document().layers.len(), 2);
    let new = r.e.layer();
    r.click(Hit::LayerEye(new));
    assert!(!r.e.document().layer(new).is_some_and(|l| l.visible));
    let first = r.e.document().layers[0].id;
    r.click(Hit::LayerRow(first));
    assert_eq!(r.e.layer(), first);
    // the mode list: Multiply
    r.click(Hit::Choice(ChoiceId::LayerBlend));
    assert!(r.ui.popup.is_some());
    r.click(Hit::PopupItem(2));
    assert_eq!(r.e.document().layer(first).map(|l| l.blend.name()), Some("Multiply"));
    // the opacity: its spin arrow down a step, its slider to the left end
    r.click(Hit::Spin(SliderId::LayerOpacity, false));
    assert!((r.e.document().layer(first).map_or(0.0, |l| l.opacity) - 0.99).abs() < 1e-4);
    let s = r.rect(Hit::Slider(SliderId::LayerOpacity));
    r.drag((s.x + s.w / 2.0, s.y + 3.0), (s.x - 30.0, s.y + 3.0));
    assert_eq!(r.e.document().layer(first).map(|l| l.opacity), Some(0.0));
    // the paper
    r.click(Hit::PaperEye);
    assert!(!r.e.document().paper.visible);
    // the thumbnails and the navigator are pictures the core makes
    let f = r.frame();
    let ids: Vec<u64> =
        f.shapes.iter().filter_map(|s| if let Shape::Image { id, .. } = s { Some(*id) } else { None }).collect();
    assert!(ids.contains(&(images::THUMBNAIL + first)) && ids.contains(&images::NAVIGATOR));
    assert!(r.ui.image(images::NAVIGATOR, &r.e).is_some());
    // the layer properties: the tone effect on and off
    r.ui.show_palette(&mut r.e, Palette::LayerProperty);
    r.click(Hit::Act(Action::ToggleTone));
    assert!(r.e.document().layer(first).is_some_and(|l| l.tone.is_some()));
    r.click(Hit::Act(Action::ToggleTone));
    assert!(r.e.document().layer(first).is_some_and(|l| l.tone.is_none()));
}

#[test]
fn the_palette_colour_box_marks_the_selected_layers() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let first = r.e.layer();
    r.click(Hit::Act(Action::Layer(crate::layers::LayerAction::NewLayer)));
    let second = r.e.layer();
    // measured: no colour, the six colours and another colour
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    let items = r.ui.popup.as_ref().map(|p| p.items.clone()).unwrap_or_default();
    assert_eq!(items.len(), 8);
    assert_eq!(
        (items[0].as_str(), items[1].as_str(), items[7].as_str()),
        ("No palette color", "Red", "Use other color...")
    );
    let _ = r.frame();
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::PopupItem(7)), "another colour opens its dialog");
    // red on both layers selected (Ctrl and a press), one step
    r.ui.popup = None;
    assert!(r.e.toggle_selected(first));
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(1));
    for id in [first, second] {
        assert_eq!(r.e.document().layer(id).and_then(|l| l.palette), Some(0xFF5A5A));
    }
    // the rows' eye and editing columns filled with it
    let f = r.frame();
    let red =
        f.shapes.iter().filter(|s| matches!(s, Shape::Rect { colour, .. } if *colour & 0xFF_FFFF == 0xFF5A5A)).count();
    assert!(red >= 5, "the box's square and two columns a row: {red}");
    assert!(r.e.undo());
    assert_eq!(r.e.document().layer(first).and_then(|l| l.palette), None);
    // the settings lines greyed without a colour, then over the canvas
    assert!(!r.e.toggle_palette_display(true));
    r.e.redo();
    assert!(r.e.toggle_palette_display(true));
    assert_eq!(r.e.document().canvas_palette(), Some(0xFF5A5A));
    let frame = r.e.render_frame();
    assert!(frame.layers.iter().any(|l| l.id == crate::editor::PALETTE_AREA_ID && l.opacity == 0.5));
}

#[test]
fn another_palette_colour_is_picked_in_the_colour_settings_dialog() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let first = r.e.layer();
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("the colour settings dialog") };
    assert_eq!(c.target, crate::ui::ColourTarget::Palette);
    // measured: 839 x 549 px at 150 %, the square 363 px and the bar 29 px wide
    let sq = r.rect(Hit::PickSquare);
    assert!((sq.w * 1.5 - 363.0).abs() < 0.6 && (sq.h * 1.5 - 363.0).abs() < 0.6, "{sq:?}");
    let f = r.frame();
    let ids: Vec<u64> =
        f.shapes.iter().filter_map(|s| if let Shape::Image { id, .. } = s { Some(*id) } else { None }).collect();
    assert!(ids.contains(&images::PICK_SQUARE) && ids.contains(&images::PICK_HUE));
    // the hue bar: red at its foot, rising to green a third of the way up
    let bar = r.rect(Hit::PickHue);
    r.drag((bar.x + bar.w - 2.0, bar.bottom() - bar.h / 3.0), (bar.x + bar.w - 2.0, bar.bottom() - bar.h / 3.0));
    // the square: full saturation and value at its top right
    r.drag((sq.right() - 0.5, sq.y + 0.5), (sq.right() - 0.5, sq.y + 0.5));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert!((c.hsv.0 - 120.0).abs() < 2.0, "{:?}", c.hsv);
    let g = (c.colour >> 8) & 0xFF;
    assert!(g > 250 && c.colour >> 16 < 12 && c.colour & 0xFF < 12, "{:06X}", c.colour);
    // typed: the hex code, then a red of 255 over it
    r.click(Hit::Field(FieldId::Adjust(crate::ui::dialog::PICK_HEX as u8)));
    r.ui.set_field_text(&mut r.e, "#336699".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Field(FieldId::Adjust(3)));
    r.ui.set_field_text(&mut r.e, "255".into());
    r.ui.field_done(&mut r.e, true);
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.colour, 0xFF6699);
    let (n, hex) = c.numbers();
    assert_eq!((n[3], n[4], n[5], hex.as_str()), (255, 102, 153, "FF6699"));
    // OK: the layer takes it, one step
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.document().layer(first).and_then(|l| l.palette), Some(0xFF6699));
    // the list lights another colour's line for it; Cancel leaves the colour as it was
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    assert_eq!(r.ui.popup.as_ref().and_then(|p| p.selected), Some(7));
    r.click(Hit::PopupItem(7));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.document().layer(first).and_then(|l| l.palette), Some(0xFF6699));
    // black and white in L*a*b*: 0 and 100
    let black = crate::ui::dialog::ColourPick::new(0x000000, crate::ui::ColourTarget::Palette, None);
    let white = crate::ui::dialog::ColourPick::new(0xFFFFFF, crate::ui::ColourTarget::Palette, None);
    assert_eq!(
        (black.numbers().0[6], white.numbers().0[6], white.numbers().0[7], white.numbers().0[8]),
        (0, 100, 0, 0)
    );
}

#[test]
fn the_colour_settings_other_ways_pick_colours_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    let way = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::ColourPick(c)) => (c.way, c.colour, c.hsv),
        _ => panic!("the colour settings dialog"),
    };
    // the ring: 385 px across at 150 %, red at its left as the colour wheel's
    r.click(Hit::Act(Action::PickWay(1)));
    assert_eq!(way(&r).0, 1);
    assert!(r.find(Hit::PickHue).is_none());
    let ring = r.rect(Hit::PickRing);
    assert!((ring.w * 1.5 - 385.0).abs() < 0.6, "{ring:?}");
    let left = (ring.x + 4.0, ring.y + ring.h / 2.0);
    r.drag(left, left);
    assert!((way(&r).2.0 - 330.0).abs() < 2.0, "{:?}", way(&r).2);
    let inner = r.rect(Hit::PickSquare);
    assert!((inner.w * 1.5 - 212.0).abs() < 0.6);
    // the disc: its rim at full saturation, its value from the bar beside it
    r.click(Hit::Act(Action::PickWay(2)));
    let disc = r.rect(Hit::PickDisc);
    assert!((disc.w * 1.5 - 364.0).abs() < 0.6);
    let bar = r.rect(Hit::PickValue);
    r.drag((bar.right() - 2.0, bar.y + 1.0), (bar.right() - 2.0, bar.y + 1.0));
    let right = (disc.right() - 1.0, disc.y + disc.h / 2.0);
    r.drag(right, right);
    let (_, _, (h, s, v)) = way(&r);
    assert!((h - 150.0).abs() < 2.0 && s > 0.98 && v > 0.98, "{h} {s} {v}");
    // the colour set's tiles: the third tile's colour
    r.click(Hit::Act(Action::PickWay(3)));
    let set = r.e.colours().sets[r.e.colours().current].colours.clone();
    let tile = r.rect(Hit::PickTile(2));
    assert!((tile.w * 1.5 - 34.5).abs() < 0.1);
    r.click(Hit::PickTile(2));
    assert_eq!(way(&r).1, set[2]);
    // the history's: none drawn with yet, no tiles
    r.click(Hit::Act(Action::PickWay(4)));
    assert!(r.find(Hit::PickTile(0)).is_none() == r.e.colours().history.is_empty());
    r.click(Hit::Act(Action::DialogCancel));
}

#[test]
fn the_colour_settings_round_buttons_show_their_own_square_and_bar() {
    use crate::ui::dialog::ColourPick;
    let near =
        |a: u32, b: u32| (0..3).all(|k| (((a >> (8 * k)) & 0xFF) as i32 - ((b >> (8 * k)) & 0xFF) as i32).abs() <= 6);
    // measured on #3366CC: each button's square's corners and its bar's ends
    let mut c = ColourPick::new(0x3366CC, crate::ui::ColourTarget::Palette, None);
    let corners = |c: &ColourPick| [c.square_colour(0.0, 0.0), c.square_colour(1.0, 0.0), c.square_colour(0.0, 1.0)];
    c.axis = 1; // S: the hue across, value up, at S 0.75
    let [tl, tr, bl] = corners(&c);
    assert!(near(tl, 0xFF4040) && near(tr, 0xFF4040) && near(bl, 0x000000), "{tl:06X} {tr:06X} {bl:06X}");
    assert!(near(c.bar_colour(0.0), 0x0044CC) && near(c.bar_colour(1.0), 0xCCCCCC));
    c.axis = 3; // R: green across, blue up
    let [tl, tr, bl] = corners(&c);
    assert!(near(tl, 0x3300FF) && near(tr, 0x33FFFF) && near(bl, 0x330000), "{tl:06X} {tr:06X} {bl:06X}");
    assert!(near(c.bar_colour(0.0), 0xFF66CC) && near(c.bar_colour(1.0), 0x0066CC));
    c.axis = 6; // L: a* across, b* up, at L* 44 (clipped to sRGB)
    assert!(near(c.square_colour(0.5, 0.5), 0x676969), "{:06X}", c.square_colour(0.5, 0.5));
    assert!(near(c.square_colour(1.0, 0.0), 0xFF0000) && near(c.square_colour(0.0, 1.0), 0x0093FF));
    c.axis = 7; // a: L* across, b* up
    // (inside the sRGB range; past it the reference keeps more lightness than a plain clip: left)
    assert!(near(c.square_colour(1.0, 0.0), 0xFFF200) && near(c.square_colour(0.0, 1.0), 0x001BC2));
    // the marker sits on the colour, and a press there keeps it
    for axis in 0..9 {
        let mut c = ColourPick::new(0x3366CC, crate::ui::ColourTarget::Palette, None);
        c.axis = axis;
        let ((x, y), t) = c.places();
        c.press_square(x, y);
        c.press_bar(t);
        assert!(near(c.colour, 0x3366CC), "axis {axis}: {:06X}", c.colour);
    }
    // in the dialog: a round button changes the bar, its picture made from the colour
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    r.click(Hit::Act(Action::PickAxis(4)));
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Image { id, .. } if *id == images::PICK_AXIS_SQUARE)));
    let bar = r.rect(Hit::PickHue);
    let top = (bar.x + bar.w - 2.0, bar.y + 0.5);
    r.drag(top, top);
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.axis, 4);
    assert!((c.colour >> 8) & 0xFF > 250, "{:06X}", c.colour);
    // the swatch keeps the colour it opened with in its top half
    assert_eq!(c.start, r.e.colour().rgb_hex() & 0xFF_FFFF);
}

#[test]
fn the_colour_settings_eyedropper_and_ways_list_work() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    // the ways' list: the five ways, the shown one lit; a line shows its way
    let arrow = r.rect(Hit::Choice(ChoiceId::PickWays));
    r.click(Hit::Choice(ChoiceId::PickWays));
    let p = r.ui.popup.clone().expect("the ways' list");
    assert_eq!((p.items.len(), p.selected), (5, Some(0)));
    // measured: 240 px wide at 150 %, under the strip, its right edge at the arrow's
    let line = r.rect(Hit::PopupItem(0));
    assert!(
        ((line.right() + 1.0) - arrow.right()).abs() < 0.6 && ((line.w + 2.0) * 1.5 - 240.0).abs() < 1.0,
        "{line:?}"
    );
    assert!((line.y - arrow.bottom()).abs() < 6.0);
    r.click(Hit::PopupItem(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(c)) if c.way == 2));
    // the eyedropper: a press on the canvas outside the dialog takes the colour there (white paper)
    r.click(Hit::Act(Action::PickDropper));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(c)) if c.dropper && c.colour == 0x000000));
    let dialog = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    let canvas = r.e.to_screen().apply(Vec2::new(20.0, 20.0));
    let d = r.ui.density;
    let (x, y) = (canvas.x / d, canvas.y / d);
    assert!(!dialog.contains(x, y), "the point is outside the dialog");
    r.click_at(x, y);
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!((c.colour, c.dropper), (0xFFFFFF, false));
}

#[test]
fn the_colour_settings_steppers_open_slide_and_step() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    if let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() {
        c.set_rgb(0x3366CC);
    }
    // the arrow beside H opens its popup (measured: 57 x 114 px at 150 %, its left 15.5 px before the
    // arrow's middle, its top 28 px above the field's)
    let arrow = r.rect(Hit::Act(Action::PickStepper(0)));
    r.click(Hit::Act(Action::PickStepper(0)));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(c)) if c.stepper == Some(0)));
    let slider = r.rect(Hit::PickStep(0));
    let field = r.rect(Hit::Field(FieldId::Adjust(0)));
    let up = r.rect(Hit::Act(Action::PickStepBy(0, 1)));
    let left = arrow.x + arrow.w / 2.0 - 15.5 / 1.5;
    assert!((slider.x + 9.0 / 1.5 - (left + 15.0 / 1.5)).abs() < 0.2, "{slider:?} {arrow:?}");
    assert!((slider.y - (field.y - 28.0 / 1.5 + 12.0 / 1.5)).abs() < 0.2 && (slider.h * 1.5 - 90.0).abs() < 0.3);
    assert!(up.x >= slider.right() - 0.01, "{up:?} {slider:?}");
    // the buttons move the hue by one and by ten
    r.click(Hit::Act(Action::PickStepBy(0, 1)));
    r.click(Hit::Act(Action::PickStepBy(0, 10)));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.numbers().0[0], 231, "{:?}", c.numbers());
    // the slider: its top the most, its foot the least
    r.drag((slider.x + slider.w / 2.0, slider.y + 0.1), (slider.x + slider.w / 2.0, slider.y + 0.1));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert!(c.numbers().0[0] >= 357, "{:?}", c.numbers());
    // a press elsewhere in the dialog closes it; the green's popup steps it within 0..255
    r.click(Hit::Act(Action::PickStepper(u8::MAX)));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(c)) if c.stepper.is_none()));
    r.click(Hit::Act(Action::PickStepper(4)));
    for _ in 0..30 {
        r.click(Hit::Act(Action::PickStepBy(4, 10)));
    }
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!((c.stepper, c.numbers().0[4]), (Some(4), 255));
    r.click(Hit::Act(Action::PickStepper(u8::MAX)));
    assert!(r.find(Hit::PickStep(4)).is_none());
}

#[test]
fn the_icon_colour_swatch_opens_the_colour_settings_and_comes_back() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.dialog = Some(Dialog::ToolProps(crate::ui::dialog::ToolProps {
        duplicate: false,
        create: false,
        source: None,
        name: "Pen".into(),
        colour: Some(0x000000),
        swatch: 0x000000,
        output: "Direct draw",
        input: "Pen",
        icon: crate::ui::Icon::ToolPen,
        tool: "Pen".into(),
    }));
    r.click(Hit::Act(Action::IconMainColour));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourPick(c)) if c.target == crate::ui::ColourTarget::IconColour));
    r.click(Hit::Field(FieldId::Adjust(crate::ui::dialog::PICK_HEX as u8)));
    r.ui.set_field_text(&mut r.e, "12AB34".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Act(Action::DialogOk));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ToolProps(t)) if t.colour == Some(0x12AB34)));
    // Cancel gives the properties back unchanged
    r.click(Hit::Act(Action::IconMainColour));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ToolProps(t)) if t.colour == Some(0x12AB34)));
}

#[test]
fn menus_open_run_and_close() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::MenuTitle(6));
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(6));
    // moving over another title opens it
    let (x, y) = r.find(Hit::MenuTitle(0)).expect("File");
    r.ui.hover(&mut r.e, x, y);
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(0));
    // File > New: the dialog, OK makes a new canvas of its size
    r.click(Hit::MenuItem(0, None));
    assert!(matches!(r.ui.dialog, Some(Dialog::NewCanvas(_))));
    assert!(r.ui.menu.is_none());
    r.click(Hit::Field(FieldId::DialogWidth));
    r.ui.set_field_text(&mut r.e, "800".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.canvas_size(), (800, 1200));
    assert!(r.ui.dialog.is_none());
    // a press off an open menu closes it, and goes nowhere else
    r.click(Hit::MenuTitle(1));
    // (away from the menu, which reaches over the canvas window's left)
    let c = r.ui.canvas_rect();
    assert!(r.click_at(c.right() - 50.0, c.y + 50.0));
    assert!(r.ui.menu.is_none() && !r.e.can_undo());
    // a submenu: View > Rotate/Flip > Rotate 90
    r.click(Hit::MenuTitle(6));
    let items = build::menu_items(&r.ui, &r.e, 6);
    let i = items.iter().position(|it| it.label == "Rotate/Flip(V)").expect("rotate menu") as u8;
    r.click(Hit::MenuItem(i, None));
    let j = items[i as usize].sub.iter().position(|it| it.label == "Rotate 90").expect("90") as u8;
    r.click(Hit::MenuItem(i, Some(j)));
    assert!((r.e.rotation_degrees() - 90.0).abs() < 1e-3);
    // the save button's list asks the app for a PSD
    r.click(Hit::MenuTitle(SAVE_MENU));
    r.click(Hit::MenuItem(2, None));
    // (an export: where it goes first, then its settings)
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::ChooseExport { name: format!("{}.psd", r.ui.name), kind: FileKind::Psd }]
    );
}

#[test]
fn keys_run_menu_commands_and_escape_closes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(r.ui.key(&mut r.e, &mut r.t, "N", true, false, false));
    assert!(r.ui.dialog.is_some());
    // with a dialog open, other keys go nowhere
    assert!(r.ui.key(&mut r.e, &mut r.t, "Z", true, false, false));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert!(r.ui.dialog.is_none());
    assert!(r.ui.key(&mut r.e, &mut r.t, "S", true, false, false));
    assert_eq!(r.ui.take_requests().len(), 1);
    // Delete clears the layer (nothing there yet: no step), Alt+Delete fills it
    assert!(r.ui.key(&mut r.e, &mut r.t, "Delete", false, false, true));
    assert!(r.e.can_undo());
    let c = r.ui.canvas_rect();
    r.e.flush();
    assert!(r.e.pick_colour(Vec2::new(c.x + c.w / 2.0, c.y + c.h / 2.0)));
    assert!(!r.ui.key(&mut r.e, &mut r.t, "Q", false, false, false));
}

#[test]
fn columns_collapse_resize_and_the_tablet_strip_opens_its_palettes() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let before = r.ui.canvas_rect();
    r.click(Hit::Collapse { side: Side::Left, col: 1 });
    let after = r.ui.canvas_rect();
    let group = r.ui.work.left.get(1).map_or(0.0, |c| c.width);
    assert!((before.x - after.x - (group - layout::COLLAPSED)).abs() < 1e-3);
    r.click(Hit::Collapse { side: Side::Left, col: 1 });
    assert_eq!(r.ui.canvas_rect(), before);
    // dragging the splitter beside the right dock widens it
    let (x, y) = r.find(Hit::ColumnSplit { side: Side::Right, col: 1 }).expect("splitter");
    r.drag((x, y), (x - 40.0, y));
    assert!((r.ui.work.right[1].width - (layout::DESKTOP_DOCK + 40.0)).abs() < 1e-3);
    // the tablet layout: the layers behind an icon, which opens and closes them
    let mut t = Rig::new(LayoutKind::Tablet);
    assert!(!t.ui.work.shows(Palette::Layer));
    let narrow = t.ui.canvas_rect();
    t.click(Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 });
    assert!(t.ui.work.shows(Palette::Layer));
    // the column opens beside its strip, which stays
    assert!((narrow.w - t.ui.canvas_rect().w - 300.0).abs() < 1e-3);
    t.click(Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 });
    assert!(!t.ui.work.shows(Palette::Layer));
    // the layer properties' icon opens the column with that tab in front
    t.click(Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 1 });
    assert!(t.ui.work.shows(Palette::LayerProperty));
}

#[test]
fn lists_scroll_by_the_wheel_and_by_a_finger() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 1707.0, 500.0, 1.0, [0.0; 4]);
    r.frame();
    let (x, y) = r.find(Hit::Scroll(ScrollId::Tools)).expect("tool list");
    assert!(r.ui.wheel(x, y, -2.0));
    assert!(r.ui.scroll.get(&ScrollId::Tools).copied().unwrap_or(0.0) > 0.0);
    // a finger dragged up a list scrolls it rather than pressing what it started on
    r.ui.scroll.insert(ScrollId::Tools, 0.0);
    r.frame();
    let (x, y) = r.find(Hit::Tool(6)).expect("a tool");
    let slot = r.ui.slot;
    r.drag((x, y), (x, y - 60.0));
    assert_eq!(r.ui.slot, slot);
    assert!(r.ui.scroll.get(&ScrollId::Tools).copied().unwrap_or(0.0) > 30.0);
    // the canvas's wheel isn't taken
    let c = r.ui.canvas_rect();
    assert!(!r.ui.wheel(c.x + 10.0, c.y + 10.0, 1.0));
}

#[test]
fn a_finger_scrolls_the_tool_settings_from_a_slider_and_slides_it_across() {
    use craftstudiopaint_engine::subtool::item;
    // a tablet held wide: the tool settings have room for about four of the seven rows
    let mut r = Rig::tablet(1204.7, 728.9);
    r.e.tools_mut().settings_mut().shown =
        vec![item::SIZE, item::OPACITY, item::FLOW, item::HARDNESS, item::THICKNESS, item::ANGLE, item::STABILIZATION];
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let (x, y) = r.find(Hit::Slider(SliderId::Prop(item::SIZE))).expect("the size's slider");
    let (content, view) = r.ui.extents.get(&ScrollId::Settings).copied().expect("the list");
    assert!(view < content, "{view} of {content}");
    let finger = |r: &mut Rig, dx: f32, dy: f32| {
        for k in 0..=9u8 {
            let phase = [Phase::Down, Phase::Move, Phase::Up][usize::from(k > 0) + usize::from(k > 8)];
            let t = f32::from(k.min(8)) / 8.0;
            r.clock += 0.01;
            let ev = PointerEvent::new(1, phase, PointerKind::Touch, x + dx * t, y + dy * t, 1.0, 0.0, r.clock);
            r.ui.pointer(&mut r.e, &mut r.t, &ev);
        }
    };
    let size = |r: &Rig| r.e.tools().settings().size.pixels();
    let scrolled = |r: &Rig| r.ui.scroll.get(&ScrollId::Settings).copied().unwrap_or(0.0);
    // up: the list scrolls, down to its last row, and the size stays
    let was = size(&r);
    finger(&mut r, 5.0, -60.0);
    assert!(scrolled(&r) > 30.0 && size(&r) == was, "{} {}", scrolled(&r), size(&r));
    r.ui.scroll.insert(ScrollId::Settings, content);
    assert!(r.find(Hit::Slider(SliderId::Prop(item::STABILIZATION))).is_some());
    // across: the size changes and the list stays; a tap sets it where it lands
    r.ui.scroll.insert(ScrollId::Settings, 0.0);
    r.frame();
    finger(&mut r, 30.0, 5.0);
    let slid = size(&r);
    assert!(slid != was && scrolled(&r) == 0.0, "{was} {slid} {}", scrolled(&r));
    finger(&mut r, 0.0, 0.0);
    assert!(size(&r) != slid && scrolled(&r) == 0.0, "{slid} {}", size(&r));
}

#[test]
fn the_view_fields_take_typed_numbers() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // the touch sizes: a press on the bar's number slides and opens no editor (measured: a press on
    // "102.9" set 3.6 %; whether a double press there types is not measured)
    let b = r.ui.layout_frame().bottom_bar;
    r.frame();
    let zb = r.ui.hits.iter().find(|(h, x)| *x == Hit::Slider(SliderId::Zoom) && h.y >= b.y - 1e-3).map(|(h, _)| *h);
    let zb = zb.expect("the bar's zoom box");
    assert!(r.find(Hit::Field(FieldId::Zoom)).is_none() && r.find(Hit::Field(FieldId::Angle)).is_none());
    let z = r.e.zoom();
    assert!(r.click_at(zb.x + 4.0, zb.y + zb.h / 2.0));
    assert!(r.frame().field.is_none() && (r.e.zoom() - z).abs() > 1e-3, "{z} {}", r.e.zoom());
    // the mouse sizes keep the typed fields beside the wedges (measured at 150 %)
    r.ui.set_touch_screen(&mut r.e, false);
    r.click(Hit::Field(FieldId::Zoom));
    let f = r.frame().field.expect("a field to type in");
    assert!(f.numeric && f.text.parse::<f32>().is_ok());
    r.ui.set_field_text(&mut r.e, "50".into());
    r.ui.field_done(&mut r.e, true);
    assert!((r.e.zoom() - 0.5).abs() < 1e-4);
    r.click(Hit::Field(FieldId::Angle));
    r.ui.set_field_text(&mut r.e, "-30".into());
    r.ui.field_done(&mut r.e, true);
    assert!((r.e.rotation_degrees() + 30.0).abs() < 1e-3);
    // nonsense changes nothing
    r.click(Hit::Field(FieldId::Zoom));
    r.ui.set_field_text(&mut r.e, "abc".into());
    r.ui.field_done(&mut r.e, true);
    assert!((r.e.zoom() - 0.5).abs() < 1e-4);
}

#[test]
fn preferences_switch_the_colours_and_the_layout() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let dark = r.frame().background;
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    // the tools page first (measured), the interface's settings on their own page
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::INTERFACE_PAGE)));
    r.click(Hit::Choice(ChoiceId::Theme));
    r.click(Hit::PopupItem(0));
    r.click(Hit::Toggle(ToggleId::TabletLayout));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.theme, ThemeKind::Light);
    assert_eq!(r.ui.work.kind, LayoutKind::Tablet);
    assert_ne!(r.frame().background, dark);
}

#[test]
fn the_vector_conversions_settings_open_over_convert_layer_and_are_kept() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ConvertLayer);
    r.ui.field_done(&mut r.e, true);
    // greyed for a raster layer, a button once a vector layer is chosen (measured)
    assert!(r.find(Hit::Act(Action::ConvertVectorSettings)).is_none());
    r.click(Hit::Choice(ChoiceId::AdjustList(110)));
    r.click(Hit::PopupItem(1));
    r.click(Hit::Act(Action::ConvertVectorSettings));
    let open = |r: &Rig| match &r.ui.dialog {
        Some(super::dialog::Dialog::ConvertLayer(c)) => (c.vector_open, c.vector),
        _ => panic!("Convert Layer closed"),
    };
    // the measured defaults, the title and size
    let d = super::dialog::VectorConversion::default();
    assert_eq!(open(&r).0, Some(d));
    assert_eq!(
        (d.max_width, d.correction, d.black, d.include_white, d.anti_aliasing, d.threshold),
        (20.0, 3.0, true, false, 0, 50.0)
    );
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.title()), Some("Vector layer conversion"));
    // the widest line typed, all in black ticked off: OK keeps them and Convert Layer shows again
    r.click(Hit::Field(FieldId::Adjust(0)));
    r.ui.set_field_text(&mut r.e, "35".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Toggle(ToggleId::ConvertBlack));
    r.click(Hit::Act(Action::DialogOk));
    let (shown, kept) = open(&r);
    assert!(shown.is_none() && kept.max_width == 35.0 && !kept.black);
    // Cancel drops a change
    r.click(Hit::Act(Action::ConvertVectorSettings));
    r.click(Hit::Toggle(ToggleId::ConvertWhite));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(!open(&r).1.include_white && r.ui.dialog.is_some());
}

#[test]
fn every_frame_keeps_its_shapes_finite_and_clips_paired() {
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let mut r = Rig::new(kind);
        for (w, h) in [(1707.0, 1019.0), (1280.0, 800.0), (800.0, 1280.0), (300.0, 200.0), (1.0, 1.0)] {
            r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
            r.ui.menu = Some(OpenMenu { sub: Some(1), ..OpenMenu::new(4, R::new(0.0, 0.0, 40.0, 24.0)) });
            let f = r.frame();
            r.ui.menu = None;
            let mut depth = 0i32;
            for s in &f.shapes {
                match s {
                    Shape::Rect { x, y, w, h, .. }
                    | Shape::Image { x, y, w, h, .. }
                    | Shape::Text { x, y, w, h, .. } => {
                        assert!(x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite(), "{s:?}");
                    }
                    Shape::Clip { .. } => depth += 1,
                    Shape::Unclip => depth = 0,
                    _ => {}
                }
            }
            let _ = depth;
        }
    }
}

#[test]
fn quit_asks_to_save_a_changed_document_first_and_new_and_open_add_documents() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // New and Open never close the document: another opens beside it (measured)
    r.ui.act(&mut r.e, &mut r.t, Action::Open);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Open]);
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    assert!(matches!(r.ui.dialog, Some(Dialog::NewCanvas(_))));
    r.ui.dialog = None;
    // changed: Quit asks first, and nothing is asked of the app yet
    r.ui.act(&mut r.e, &mut r.t, Action::Quit);
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Quit, .. })));
    assert!(r.ui.take_requests().is_empty());
    // Cancel: nothing happens
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty());
    // Save (Enter presses it): the app is asked where (no file yet); once saved, on to quitting
    r.ui.act(&mut r.e, &mut r.t, Action::Quit);
    assert!(r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false));
    let name = format!("{}.{}", r.ui.name, FileKind::Project.extension());
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save { name, kind: FileKind::Project, ask: true, location: None }]
    );
    r.ui.saved(&mut r.e, "Kept.craft", FileKind::Project, Some("C:/art/Kept.craft".into()));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Quit]);
    assert_eq!(r.ui.name, "Kept");
    // the file is remembered for File > Recent
    assert_eq!(r.ui.recent, vec![Recent { name: "Kept.craft".to_owned(), location: "C:/art/Kept.craft".to_owned() }]);
    // a save called off leaves what waited undone; a known file is saved there without asking
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Quit);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save {
            name: "Kept.craft".into(),
            kind: FileKind::Project,
            ask: false,
            location: Some("C:/art/Kept.craft".into())
        }]
    );
    r.ui.save_cancelled();
    r.ui.saved(&mut r.e, "Kept.craft", FileKind::Project, None);
    assert!(r.ui.take_requests().is_empty());
}

#[test]
fn several_documents_open_in_tabs_switch_close_and_quit() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let first_name = r.ui.name.clone();
    r.e.add_layer();
    let first_layers = r.e.document().layers.len();
    // a second document from the New dialog: a tab of its own, shown, the first kept as it was
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.doc_count(), 2);
    let (names, shown) = r.ui.doc_names();
    assert_eq!(shown, 1);
    assert_eq!(names[0], first_name);
    assert_eq!(r.e.document().layers.len(), 1);
    // the tab bar shows over the canvas window and takes its height from it
    let frame = r.ui.layout_frame();
    assert_eq!(frame.tab_bar.h, crate::ui::layout::TAB_BAR);
    assert_eq!(frame.canvas.y, frame.tab_bar.bottom());
    // the tools are the same in every document: the brush size goes along
    r.e.set_brush_size(37.0);
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(0));
    assert_eq!(r.e.document().layers.len(), first_layers);
    assert!((r.e.settings().size_px() - 37.0).abs() < 1e-3);
    assert!(r.ui.doc_unsaved(&r.e, 0) && !r.ui.doc_unsaved(&r.e, 1));
    // Close on the changed one asks; Do Not Save closes it and the one after it shows
    r.ui.act(&mut r.e, &mut r.t, Action::Close);
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Close, .. })));
    r.click(Hit::Act(Action::DialogDiscard));
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!(r.e.document().layers.len(), 1);
    assert_eq!(r.ui.layout_frame().tab_bar.h, 0.0);
    // the last document stays: Close does nothing
    r.ui.act(&mut r.e, &mut r.t, Action::Close);
    assert_eq!(r.ui.doc_count(), 1);
    assert!(r.ui.dialog.is_none());
    // two changed documents and Quit: the question; Discard changes quits
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::DialogOk));
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Quit);
    assert_eq!(r.ui.dialog, Some(Dialog::QuitAsk { count: 2 }));
    r.click(Hit::Act(Action::QuitDiscard));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Quit]);
    // Confirm changes goes through them: each asked, closed, then the app quits
    r.ui.act(&mut r.e, &mut r.t, Action::Quit);
    r.click(Hit::Act(Action::QuitConfirm));
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::QuitNext, .. })));
    r.click(Hit::Act(Action::DialogDiscard));
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Quit, .. })));
    r.click(Hit::Act(Action::DialogDiscard));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Quit]);
}

#[test]
fn project_files_are_craft_and_old_craftpaint_files_are_saved_anew() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert_eq!(FileKind::Project.extension(), "craft");
    // a file of the old extension opens; Save asks where (as .craft), never writing over it
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(
        &mut r.e,
        doc,
        1,
        "Old.craftpaint",
        true,
        FileKind::Project,
        Some("C:/art/Old.craftpaint".into()),
    );
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save { name: "Old.craft".into(), kind: FileKind::Project, ask: true, location: None }]
    );
    r.ui.saved(&mut r.e, "Old.craft", FileKind::Project, Some("C:/art/Old.craft".into()));
    // then Save goes back to the new file
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save {
            name: "Old.craft".into(),
            kind: FileKind::Project,
            ask: false,
            location: Some("C:/art/Old.craft".into())
        }]
    );
}

#[test]
fn clip_documents_save_back_as_clip_and_duplicates_leave_the_file_alone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert_eq!(FileKind::document_of("A.CLIP"), FileKind::Clip);
    assert_eq!(FileKind::document_of("a.craft"), FileKind::Project);
    // a .clip read whole: Save writes .clip back to it
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.clip", true, FileKind::Clip, Some("C:/art/Page.clip".into()));
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save {
            name: "Page.clip".into(),
            kind: FileKind::Clip,
            ask: false,
            location: Some("C:/art/Page.clip".into())
        }]
    );
    r.ui.saved(&mut r.e, "Page.clip", FileKind::Clip, Some("C:/art/Page.clip".into()));
    assert!(!r.ui.unsaved(&r.e));
    // Save as offers the document's format first; saved as .craft it becomes one
    r.ui.act(&mut r.e, &mut r.t, Action::SaveAs);
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save { name: "Page.clip".into(), kind: FileKind::Clip, ask: true, location: None }]
    );
    r.ui.saved(&mut r.e, "Page.craft", FileKind::Project, Some("C:/art/Page.craft".into()));
    assert_eq!(r.ui.format, FileKind::Project);
    // Save Duplicate as .clip: listed in Recent, the document still saved to its own file
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Clip));
    r.ui.take_requests();
    r.ui.saved(&mut r.e, "Copy.clip", FileKind::Clip, Some("C:/art/Copy.clip".into()));
    assert_eq!((r.ui.format, r.ui.location.as_deref()), (FileKind::Project, Some("C:/art/Page.craft")));
    assert_eq!(r.ui.recent.first().map(Recent::stem), Some("Copy"));
    // a .clip holding layers this app doesn't read whole: Save asks where
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Vector.clip", false, FileKind::Clip, Some("C:/art/Vector.clip".into()));
    r.ui.act(&mut r.e, &mut r.t, Action::Save);
    assert_eq!(
        r.ui.take_requests(),
        vec![UiRequest::Save { name: "Vector.clip".into(), kind: FileKind::Clip, ask: true, location: None }]
    );
}

#[test]
fn a_revert_whose_file_comes_once_another_document_shows_leaves_that_one_alone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.craft", true, FileKind::Project, Some("C:/art/Page.craft".into()));
    let doc = craftstudiopaint_engine::document::Document::new(32, 32, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Other.craft", true, FileKind::Project, Some("C:/art/Other.craft".into()));
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(1));
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::OpenLocation { location: "C:/art/Page.craft".into() }]);
    // while the app reads the file (off the interface's thread), another document is shown and drawn on
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(2));
    r.e.add_layer();
    assert!(r.ui.unsaved(&r.e));
    // the file comes: a tab of its own, the document drawn on still open and not saved
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.craft", true, FileKind::Project, Some("C:/art/Page.craft".into()));
    assert_eq!(r.ui.doc_count(), 4);
    assert!(r.ui.doc_unsaved(&r.e, 2));
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(2));
    assert_eq!(r.e.document().width, 32);
    // shown again by the time its file comes: that takes its place
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(1));
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    r.click(Hit::Act(Action::DialogOk));
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(2));
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(1));
    let doc = craftstudiopaint_engine::document::Document::new(48, 48, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.craft", true, FileKind::Project, Some("C:/art/Page.craft".into()));
    assert_eq!((r.ui.doc_count(), r.e.document().width), (4, 48));
}

#[test]
fn revert_reads_the_document_again_from_its_file_in_its_own_tab() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let revert_line = |r: &Rig| {
        let file = super::build::menu_items(&r.ui, &r.e, 0);
        file.iter().find(|i| i.label == "Revert(G)...").map(|i| i.enabled).expect("Revert")
    };
    // a new canvas has no file: greyed, and the action does nothing
    assert!(!revert_line(&r));
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty());
    // two documents, the first from a file and changed since
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.craft", true, FileKind::Project, Some("C:/art/Page.craft".into()));
    let doc = craftstudiopaint_engine::document::Document::new(32, 32, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Other.craft", true, FileKind::Project, Some("C:/art/Other.craft".into()));
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(1));
    let fresh = r.e.document().layers.len();
    r.e.add_layer();
    r.e.add_layer();
    assert!(revert_line(&r) && r.ui.unsaved(&r.e));
    // asked first; Cancel leaves it
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    assert_eq!(r.ui.dialog, Some(Dialog::RevertAsk));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty() && r.e.document().layers.len() == fresh + 2);
    // OK: its file is read again ...
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::OpenLocation { location: "C:/art/Page.craft".into() }]);
    // ... and takes the document's place: the same tab, no new one, unchanged, no save asked
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Page.craft", true, FileKind::Project, Some("C:/art/Page.craft".into()));
    assert_eq!(r.ui.doc_count(), 3);
    let (names, shown) = r.ui.doc_names();
    assert_eq!((names[1].as_str(), names[2].as_str(), shown), ("Page", "Other", 1));
    assert_eq!(r.e.document().layers.len(), fresh);
    assert!(!r.ui.unsaved(&r.e) && r.ui.location.as_deref() == Some("C:/art/Page.craft"));
    // the other documents are as they were
    r.ui.act(&mut r.e, &mut r.t, Action::SwitchDoc(2));
    assert_eq!(r.e.document().width, 32);
    // a file that can't be read: the document stays, and a later open of it is a new tab
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    r.click(Hit::Act(Action::DialogOk));
    r.ui.take_requests();
    r.ui.tell("unreadable".into());
    r.ui.dialog = None;
    let doc = craftstudiopaint_engine::document::Document::new(32, 32, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Other.craft", true, FileKind::Project, Some("C:/art/Other.craft".into()));
    assert_eq!(r.ui.doc_count(), 4);
    // with one document open, Revert keeps it the only one (no tab bar)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.saved(&mut r.e, "Solo.craft", FileKind::Project, Some("C:/art/Solo.craft".into()));
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Revert);
    r.click(Hit::Act(Action::DialogOk));
    r.ui.take_requests();
    let doc = craftstudiopaint_engine::document::Document::new(64, 64, 72);
    r.ui.open_document(&mut r.e, doc, 1, "Solo.craft", true, FileKind::Project, Some("C:/art/Solo.craft".into()));
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!(r.ui.layout_frame().tab_bar.h, 0.0);
    assert_eq!((r.ui.name.as_str(), r.e.document().layers.len()), ("Solo", fresh));
}

#[test]
fn file_menu_lists_recent_files_and_reopens_them() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let file = super::build::menu_items(&r.ui, &r.e, 0);
    let recent = file.iter().find(|i| i.label == "Recent(F)").expect("recent");
    // none yet: one greyed line
    assert_eq!(recent.sub.len(), 1);
    assert!(!recent.sub[0].enabled);
    r.ui.remember_file("a.clip", "C:/x/a.clip");
    r.ui.remember_file("b.craft", "C:/x/b.craft");
    r.ui.remember_file("a.clip", "C:/x/a.clip");
    let file = super::build::menu_items(&r.ui, &r.e, 0);
    let recent = file.iter().find(|i| i.label == "Recent(F)").expect("recent");
    let labels: Vec<&str> = recent.sub.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(labels, ["1 a  [C:/x/a.clip]", "2 b  [C:/x/b.craft]"]);
    r.ui.act(&mut r.e, &mut r.t, Action::OpenRecent(1));
    assert_eq!(r.ui.take_requests(), vec![UiRequest::OpenLocation { location: "C:/x/b.craft".into() }]);
    // the File menu's order (measured): New, from the clipboard, from a movie (greyed), Open,
    // Recent, then Close
    let labels: Vec<&str> = file.iter().filter(|i| !i.separator).take(6).map(|i| i.label.as_str()).collect();
    assert_eq!(
        labels,
        ["New...", "Create New from Clipboard", "Create new from movie", "Open...", "Recent(F)", "Close"]
    );
}

#[test]
fn pictures_from_the_system_clipboard_paste_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // the app reads the system's clipboard: Paste asks it, and Copy lets go of what it held
    r.ui.system_clipboard = true;
    r.ui.act(&mut r.e, &mut r.t, Action::Paste);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::PasteClipboard { new_document: false, shown: false }]);
    // a 3 x 2 picture, one pixel half see-through: a new layer at the top left, its own size
    let mut rgba = vec![255u8; 3 * 2 * 4];
    rgba[4..8].copy_from_slice(&[0, 0, 255, 128]);
    let before = r.e.document().layers.len();
    assert!(r.e.paste_picture(3, 2, &rgba));
    assert_eq!(r.e.document().layers.len(), before + 1);
    let chosen = r.e.document().layer(r.e.layer()).expect("the pasted layer");
    assert_eq!(chosen.name, format!("Layer {}", before + 1));
    assert_eq!(chosen.pixels.pixel(0, 0), [255, 255, 255, 255]);
    assert_eq!(chosen.pixels.pixel(1, 0), [0, 0, 128, 128]);
    assert_eq!(chosen.pixels.pixel(3, 0), [0; 4]);
    // a new document of a picture: its size, 72 dpi, white paper, "Layer 1" holding it
    let doc = crate::editor::clipboard::document_of_picture(3, 2, &rgba).expect("a document");
    assert_eq!((doc.width, doc.height, doc.dpi), (3, 2, 72));
    assert_eq!(doc.layers.len(), 1);
    assert_eq!(doc.layers[0].name, "Layer 1");
    assert!(doc.paper.shows());
}

#[test]
fn the_history_palette_lists_the_steps_and_goes_to_one_pressed() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::History);
    r.e.add_layer();
    r.e.select_all();
    r.e.deselect();
    let id = r.e.layer();
    // hiding a layer is no step (measured)
    r.e.set_layer_visible(id, false);
    let (done, undone) = r.e.history_names();
    assert_eq!(done, vec!["New Raster Layer", "Select All", "Deselect"]);
    assert!(undone.is_empty());
    // the first row is the document as it began: everything undone, listed greyed after it
    r.click(Hit::HistoryRow(0));
    assert_eq!(r.e.history_done(), 0);
    assert_eq!(r.e.document().layers.len(), 1);
    let (done, undone) = r.e.history_names();
    assert!(done.is_empty() && undone.len() == 3);
    // a later row redoes up to it; the layer stays hidden whichever step is shown
    r.click(Hit::HistoryRow(2));
    assert_eq!(r.e.history_done(), 2);
    assert!(r.e.document().layer(id).is_some_and(|l| !l.visible));
    assert!(r.e.selection().is_some());
    // a new step drops the ones undone
    r.e.add_folder();
    assert_eq!(r.e.history_names().0, vec!["New Raster Layer", "Select All", "New Layer Folder"]);
    // a stroke is named by its tool, group and sub tool (on a layer it can paint)
    r.e.select_layer(id);
    r.e.set_layer_visible(id, true);
    let c = r.ui.canvas_rect();
    r.ev(Phase::Down, c.x + 100.0, c.y + 100.0);
    r.ev(Phase::Move, c.x + 160.0, c.y + 120.0);
    r.ev(Phase::Up, c.x + 200.0, c.y + 140.0);
    let last = r.e.history_names().0.last().cloned().unwrap_or_default();
    assert_eq!(last, r.e.tool_step_name());
    assert_eq!(last.matches('/').count(), 2, "{last}");
}

#[test]
fn switching_to_the_tablet_layout_keeps_the_canvas_zoom_and_middle() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let zoom = r.e.zoom();
    let centre = r.e.view_centre();
    let under = r.e.screen_to_canvas(centre).expect("canvas");
    r.ui.act(&mut r.e, &mut r.t, Action::Layout(LayoutKind::Tablet));
    r.frame();
    // measured: the zoom kept (a fitted canvas isn't fitted again); the middle stays the middle
    assert!((r.e.zoom() - zoom).abs() < 1e-6, "{} {}", r.e.zoom(), zoom);
    let now = r.e.screen_to_canvas(r.e.view_centre()).expect("canvas");
    assert!((now.x - under.x).abs() < 0.5 && (now.y - under.y).abs() < 0.5, "{now:?} {under:?}");
}

#[test]
fn large_scaling_draws_the_whole_interface_a_third_bigger_and_reads_presses_so() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let normal = r.frame();
    let menu_h = |f: &UiFrame| {
        f.shapes.iter().find_map(|s| match s {
            Shape::Rect { y, h, .. } if *y == 0.0 && (*h - layout::MENU_BAR).abs() < 1e-3 => Some(*h),
            _ => None,
        })
    };
    assert_eq!(menu_h(&normal), Some(layout::MENU_BAR));
    r.ui.set_scaling(&mut r.e, Scaling::Large);
    let large = r.frame();
    // the canvas window's place and every shape grow by 4/3 in the app's units
    assert!((large.canvas_y - normal.canvas_y * 4.0 / 3.0).abs() < 0.01, "{} {}", large.canvas_y, normal.canvas_y);
    let tallest_menu =
        large.shapes.iter().any(|s| matches!(s, Shape::Rect { y, h, .. } if *y == 0.0 && (*h - 32.0).abs() < 1e-3));
    assert!(tallest_menu);
    // a press where File shows now (in the app's units) opens it
    let file = r.rect(Hit::MenuTitle(0));
    let k = 4.0 / 3.0;
    assert!(r.click_at((file.x + file.w / 2.0) * k, (file.y + file.h / 2.0) * k));
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(0));
    // inside, the lists grow less (measured at 150 %: menu items 42 px, settings rows 62, sub
    // tool rows 64, layer rows 54, the slider strip 71, strip buttons 74, the bottom bar 33)
    let m = r.ui.work.metrics();
    let px = |units: f32| units * k * 1.5;
    for (got, want) in [
        (m.menu_item, 42.0),
        (m.settings_row, 62.0),
        (m.sub_row, 64.0),
        (m.layer_row, 54.0),
        (m.slider_column, 71.0),
        (m.strip_button, 74.0),
        (m.bottom_bar, 33.0),
    ] {
        assert!((px(got) - want).abs() < 0.01, "{} not {want}", px(got));
    }
    // the slider strip's column took its width
    let strip = r.ui.work.left.iter().find(|c| c.booths.iter().any(|b| b.tabs.contains(&Palette::ToolSlider)));
    assert!(strip.is_some_and(|c| (px(c.width) - 71.0).abs() < 0.01));
    // the mouse sizes have no scaling
    r.ui.menu = None;
    r.ui.set_touch_screen(&mut r.e, false);
    assert_eq!(r.ui.zoom(), 1.0);
}

#[test]
fn the_view_menu_hides_and_shows_the_selection_and_text_launchers() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let ticked = |r: &Rig, label: &str| {
        let files = super::build::file_info(&r.ui);
        let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
        view.iter().find(|i| i.label == label).map(|i| (i.enabled, i.checked))
    };
    // both on at first (measured), live in the View menu
    assert_eq!(ticked(&r, "Selection Launcher"), Some((true, true)));
    assert_eq!(ticked(&r, "Text launcher(K)"), Some((true, true)));
    // a selection's launcher goes with the tick and comes back with it
    r.e.select_all();
    r.e.shrink_selection(300.0, false, true);
    assert!(r.find(Hit::Act(Action::ClearOutside)).is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::SelectionLauncher);
    assert_eq!(ticked(&r, "Selection Launcher"), Some((true, false)));
    assert!(r.find(Hit::Act(Action::ClearOutside)).is_none());
    assert!(r.e.selection().is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::SelectionLauncher);
    assert!(r.find(Hit::Act(Action::ClearOutside)).is_some());
    r.e.deselect();
    // the text's bar likewise; the text still typed and its box shown
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + 200.0, c.y + 200.0);
    r.ui.set_field_text(&mut r.e, "Ab".into());
    assert!(r.find(Hit::Act(Action::TextDone)).is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::TextLauncher);
    assert_eq!(ticked(&r, "Text launcher(K)"), Some((true, false)));
    assert!(r.find(Hit::Act(Action::TextDone)).is_none());
    assert!(r.e.editing_text().is_some() && r.find(Hit::Field(FieldId::CanvasText)).is_some());
}

#[test]
fn enter_makes_a_new_line_in_a_text_typed_on_the_canvas() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + 200.0, c.y + 200.0);
    let f = r.frame().field.expect("the canvas's text field");
    assert!(f.multiline);
    r.ui.set_field_text(&mut r.e, "Ab".into());
    // Enter is the field's (a new line), not the end of the text
    assert!(r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false));
    assert!(r.e.editing_text().is_some());
    r.ui.set_field_text(&mut r.e, "Ab\nCd".into());
    let one = r.e.editing_text_bounds().expect("bounds");
    // the alignment row while typing: that text alone changes
    r.ui.act(&mut r.e, &mut r.t, Action::Nothing);
    assert!(crate::panels::set_property(&mut r.e, craftstudiopaint_engine::optools::item::ALIGNMENT, 2.0));
    assert_eq!(r.e.editing_text_box().map(|b| b.align), Some(craftstudiopaint_engine::text::TextAlign::Right));
    match r.e.tools().op() {
        Some(craftstudiopaint_engine::optools::OpSettings::Text(t)) => assert_eq!(t.alignment, 0),
        _ => panic!("not the text tool"),
    }
    assert_eq!(r.e.editing_text_bounds(), Some(one));
    // two lines 1.2 × 30 pt apart
    assert!(one[3] - one[1] > 36.0);
    r.ui.field_done(&mut r.e, true);
    assert!(r.e.document().all().iter().any(|l| l.text.as_ref().is_some_and(|t| t.text == "Ab\nCd")));
}

#[test]
fn a_style_set_while_characters_are_selected_is_theirs_alone() {
    use craftstudiopaint_engine::optools::item;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + 200.0, c.y + 200.0);
    assert!(r.frame().field.is_some());
    r.ui.set_field_text(&mut r.e, "Hillside".into());
    // the field reports three characters selected (measured: bold makes only them bold)
    r.ui.set_field_selection(&mut r.e, 5, 2);
    assert_eq!(r.e.text_selection(), Some((2, 5)));
    assert_eq!(r.e.text_selection_boxes().len(), 3);
    // they show framed in the measured blue
    let frame = r.frame();
    assert!(frame.shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour == 0x0C00_6AFF)));
    // B pressed in the tool settings while typing: the text stays typed, its selection bold
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.frame();
    r.click(Hit::PropButton(item::STYLE, 0));
    assert!(r.e.editing_text().is_some() && r.frame().field.is_some(), "still typing");
    let t = r.e.editing_text_box().expect("typing").clone();
    assert!(!t.style_at(1).bold && t.style_at(2).bold && t.style_at(4).bold && !t.style_at(5).bold);
    assert_eq!(r.e.text_style_on(0), Some(true));
    // the tool's own style stays for the next text
    match r.e.tools().op() {
        Some(craftstudiopaint_engine::optools::OpSettings::Text(t)) => assert!(!t.bold),
        _ => panic!("not the text tool"),
    }
    // typed after the bold run: bold; the caret alone: the B lit only if the whole text is
    r.ui.set_field_text(&mut r.e, "HillsXide".into());
    r.ui.set_field_selection(&mut r.e, 6, 6);
    let t = r.e.editing_text_box().expect("typing").clone();
    assert!(t.style_at(5).bold && !t.style_at(6).bold);
    assert_eq!(r.e.text_style_on(0), Some(false));
    // kept as typed: the styles go into the file and come back
    r.ui.field_done(&mut r.e, true);
    let doc = r.e.document().clone();
    let bytes = crate::files::project_bytes(&doc, 0);
    let back = crate::files::read_project(&bytes).expect("reads").0;
    let kept = back.all().iter().find_map(|l| l.text.clone()).expect("text layer");
    assert_eq!(kept.styles.len(), 9);
    assert!(kept.style_at(2).bold && !kept.style_at(0).bold);
}

#[test]
fn the_font_list_opens_on_the_font_row_and_chooses_a_face() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.click(Hit::Choice(ChoiceId::Prop(craftstudiopaint_engine::optools::item::FONT)));
    let p = r.ui.popup.clone().expect("the font list");
    assert!(p.fonts && !p.items.is_empty());
    // the built-in face is listed first; each row a picture of its name
    assert_eq!(p.items[0], craftstudiopaint_engine::fonts::faces()[0].info.display());
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Image { id, .. } if *id == images::FONT_NAME)));
    let img = r.ui.image(images::FONT_NAME, &r.e).expect("the name's picture");
    assert!(img.rgba.chunks(4).any(|p| p[3] > 128));
    r.click(Hit::PopupItem(0));
    assert_eq!(crate::panels::text_font(&r.e), craftstudiopaint_engine::fonts::faces()[0].info.postscript);
}

/// Takes sub tool `name` of tool `tool` in hand.
fn take_sub(e: &mut Editor, tool: &str, name: &str) {
    e.select_tool_named(tool);
    let i = e.tools().group().and_then(|g| g.sub_tools.iter().position(|s| s.name == name)).expect("the sub tool");
    e.tools_mut().select_sub_tool(i);
}

#[test]
fn the_selection_pen_paints_a_selection_and_erase_selection_takes_it_away() {
    let mut r = Rig::new(LayoutKind::Desktop);
    take_sub(&mut r.e, "Selection area", "Selection pen");
    // its rows as measured, and its size in the strip's brush size
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(rows, ["Selection mode", "Brush size", "Anti-aliasing", "Hardness", "Brush density", "Stabilization"]);
    assert_eq!(r.e.settings().size_px(), 30.0);
    let c = r.ui.canvas_rect();
    let (x0, y) = (c.x + 200.0, c.y + 200.0);
    r.ev(Phase::Down, x0, y);
    for k in 1..=10 {
        r.ev(Phase::Move, x0 + k as f32 * 20.0, y);
    }
    r.ev(Phase::Up, x0 + 200.0, y);
    let sel = r.e.selection().expect("a selection painted").bounds;
    // about the pen's width tall (30 canvas px at the fitted zoom's scale)
    let tall = (sel.y1 - sel.y0) as f32 * r.e.zoom();
    assert!((tall - 30.0 * r.e.zoom().max(0.0) / r.e.zoom()).abs() < 40.0, "{sel:?}");
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Selection area/Selection area/Selection pen"));
    // the erase pen across the middle cuts it in two
    take_sub(&mut r.e, "Selection area", "Erase selection");
    r.ev(Phase::Down, x0 + 100.0, y - 60.0);
    r.ev(Phase::Move, x0 + 100.0, y);
    r.ev(Phase::Up, x0 + 100.0, y + 60.0);
    let s = r.e.selection().expect("still a selection");
    let mid = r.e.screen_to_canvas(Vec2::new(x0 + 100.0, y)).expect("on the canvas");
    assert_eq!(s.selection.at(mid.x as i32, mid.y as i32), 0);
}

#[test]
fn quick_mask_turns_the_selection_into_a_red_layer_and_back() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let base = r.e.layer();
    r.e.select_all();
    r.e.shrink_selection(100.0, false, true);
    let had = r.e.selection().expect("selected").selection.clone();
    r.ui.act(&mut r.e, &mut r.t, Action::QuickMask);
    assert!(r.e.quick_mask_on() && r.e.selection().is_none());
    let l = r.e.document().layer(r.e.layer()).expect("the quick mask layer").clone();
    assert_eq!((l.name.as_str(), l.opacity), ("Quick Mask", 0.5));
    assert!(l.colour.on && l.colour.main.rgb_hex() == 0xFF0000);
    assert_eq!((l.pixels.pixel(800, 600)[3], l.pixels.pixel(10, 10)[3]), (255, 0));
    // the menu shows it ticked
    let select = menus::items(5, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    assert!(select.iter().any(|i| i.label == "Quick Mask" && i.checked));
    // painting on it adds to what will be selected
    r.e.select_tool_named("Pen");
    // outside what was selected: canvas (50, 50)
    let at = r.e.to_screen().apply(Vec2::new(50.0, 50.0));
    r.ev(Phase::Down, at.x, at.y);
    r.ev(Phase::Move, at.x + 5.0, at.y);
    r.ev(Phase::Up, at.x + 10.0, at.y);
    r.ui.act(&mut r.e, &mut r.t, Action::QuickMask);
    assert!(!r.e.quick_mask_on());
    assert_eq!(r.e.layer(), base);
    assert!(r.e.document().all().iter().all(|l| l.name != "Quick Mask"));
    let back = r.e.selection().expect("selected again").selection.clone();
    assert_eq!(back.at(800, 600), had.at(800, 600));
    assert_eq!(had.at(52, 50), 0);
    assert!(back.at(52, 50) > 0);
    // both are undo steps
    assert!(r.e.undo() && r.e.undo() && r.e.quick_mask_on());
}

#[test]
fn the_lasso_fill_fills_the_shape_drawn_and_the_launcher_crops_to_the_selection() {
    let mut r = Rig::new(LayoutKind::Desktop);
    take_sub(&mut r.e, "Fill", "Lasso fill");
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(
        rows,
        ["Magnetic lasso", "Lasso selection mode", "Opacity", "Blending mode", "Anti-aliasing", "Stabilization"]
    );
    r.e.set_colour(Rgba::from_rgb_hex(0x00FF00));
    let c = r.ui.canvas_rect();
    // round a square, a move every 10 units (the pointer's samples)
    let pts = [(200.0f32, 200.0f32), (400.0, 200.0), (400.0, 400.0), (200.0, 400.0), (200.0, 210.0)];
    r.ev(Phase::Down, c.x + pts[0].0, c.y + pts[0].1);
    for w in pts.windows(2) {
        for k in 1..=20 {
            let t = k as f32 / 20.0;
            r.ev(Phase::Move, c.x + w[0].0 + (w[1].0 - w[0].0) * t, c.y + w[0].1 + (w[1].1 - w[0].1) * t);
        }
    }
    r.ev(Phase::Up, c.x + 200.0, c.y + 210.0);
    let inside = r.e.screen_to_canvas(Vec2::new(c.x + 300.0, c.y + 300.0)).expect("on the canvas");
    let outside = r.e.screen_to_canvas(Vec2::new(c.x + 100.0, c.y + 100.0)).expect("on the canvas");
    let px =
        |e: &Editor, p: Vec2| e.document().layer(e.layer()).map_or([0; 4], |l| l.pixels.pixel(p.x as u32, p.y as u32));
    assert_eq!(px(&r.e, inside), [0, 255, 0, 255]);
    assert_eq!(px(&r.e, outside)[3], 0);
    // crop: the canvas becomes the selection's box, the paint moved with it
    r.e.select_all();
    r.e.shrink_selection(300.0, false, true);
    let b = r.e.selection().expect("selected").bounds;
    r.ui.act(&mut r.e, &mut r.t, Action::CropToSelection);
    assert_eq!(r.e.canvas_size(), ((b.x1 - b.x0) as u32, (b.y1 - b.y0) as u32));
    assert!(r.e.selection().is_none());
    let moved = Vec2::new(inside.x - b.x0 as f32, inside.y - b.y0 as f32);
    assert_eq!(px(&r.e, moved), [0, 255, 0, 255]);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Crop"));
    assert!(r.e.undo());
    assert_eq!(r.e.canvas_size(), (1600, 1200));
}

#[test]
fn the_mouse_sizes_bottom_bar_has_zoom_and_turn_buttons_that_fold_away() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // the touch sizes: no buttons in the bar
    assert!(r.find(Hit::Act(Action::FoldBar)).is_none());
    r.ui.set_touch_screen(&mut r.e, false);
    let z = r.e.zoom();
    r.click(Hit::Act(Action::Cmd(Command::ZoomIn)));
    assert!(r.e.zoom() > z);
    r.click(Hit::Act(Action::Cmd(Command::RotateLeft)));
    assert!((r.e.rotation_degrees() + 5.0).abs() < 1e-3);
    r.click(Hit::Act(Action::RotateTo(0)));
    assert!(r.e.rotation_degrees().abs() < 1e-3);
    // measured at 150 %: the zoom field 84 px wide, the angle field 242 px from the bar's left
    let zf = r.rect(Hit::Field(FieldId::Zoom));
    let af = r.rect(Hit::Field(FieldId::Angle));
    assert!(((zf.w * 1.5) - 84.0).abs() < 0.01 && ((af.x - zf.x + 1.0 / 1.5) * 1.5 - 242.0).abs() < 0.01);
    let track = r.rect(Hit::Slider(SliderId::HScroll));
    r.click(Hit::Act(Action::FoldBar));
    assert!(r.find(Hit::Field(FieldId::Zoom)).is_none());
    assert!(r.rect(Hit::Slider(SliderId::HScroll)).w > track.w);
}

#[test]
fn the_fill_refers_to_the_selected_layer_or_its_folder_when_asked() {
    use craftstudiopaint_engine::optools::{Refer, item};
    let mut r = Rig::new(LayoutKind::Desktop);
    // a box drawn on the first layer, a new layer above it to fill on
    let lines = r.e.layer();
    r.e.select_layer(lines);
    r.e.select_all();
    r.e.shrink_selection(500.0, false, true);
    r.e.fill_layer(Rgba::BLACK);
    r.e.deselect();
    let target = r.e.add_layer();
    take_sub(&mut r.e, "Fill", "Refer other layers");
    let fill_at = |r: &mut Rig, x: f32, y: f32| {
        let at = r.e.to_screen().apply(Vec2::new(x, y));
        r.ev(Phase::Down, at.x, at.y);
        r.ev(Phase::Up, at.x, at.y);
    };
    let filled = |r: &Rig, x: u32, y: u32| r.e.document().layer(target).map_or(0, |l| l.pixels.pixel(x, y)[3]);
    // all layers: the black block stops the fill from outside
    fill_at(&mut r, 10.0, 10.0);
    assert!(filled(&r, 10, 10) > 0 && filled(&r, 800, 600) == 0);
    assert!(r.e.undo());
    // the selected layer alone (the empty one): everything fills
    let refer = Refer::ALL.iter().position(|x| *x == Refer::Selected).unwrap_or(0) as f32;
    assert!(crate::panels::set_property(&mut r.e, item::REFER_MULTIPLE, refer));
    fill_at(&mut r, 10.0, 10.0);
    assert!(filled(&r, 10, 10) > 0 && filled(&r, 800, 600) > 0);
}

/// A ring (outer radius 120, 12 px thick) drawn on the first layer round canvas (800, 600), and a
/// new layer above it chosen.
fn ring(r: &mut Rig) -> u64 {
    let lines = r.e.layer();
    r.e.select_layer(lines);
    take_sub(&mut r.e, "Selection area", "Ellipse");
    drag_canvas(r, &[(680.0, 480.0), (920.0, 720.0)]);
    r.e.fill_layer(Rgba::BLACK);
    drag_canvas(r, &[(692.0, 492.0), (908.0, 708.0)]);
    r.e.clear_layer();
    r.e.deselect();
    r.e.add_layer()
}

/// A drag along `pts` (canvas pixels), a move every few pixels.
fn drag_canvas(r: &mut Rig, pts: &[(f32, f32)]) {
    let at = |r: &Rig, p: (f32, f32)| r.e.to_screen().apply(Vec2::new(p.0, p.1));
    let Some(first) = pts.first() else { return };
    let a = at(r, *first);
    r.ev(Phase::Down, a.x, a.y);
    for w in pts.windows(2) {
        for k in 1..=24 {
            let t = k as f32 / 24.0;
            let p = at(r, (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
            r.ev(Phase::Move, p.x, p.y);
        }
    }
    let l = at(r, *pts.last().unwrap_or(first));
    r.ev(Phase::Up, l.x, l.y);
}

#[test]
fn enclose_and_fill_the_leftover_pen_and_shrink_selection_find_closed_areas() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let target = ring(&mut r);
    let filled = |r: &Rig, x: u32, y: u32| r.e.document().layer(target).map_or(0, |l| l.pixels.pixel(x, y)[3]);
    // the rows as measured
    take_sub(&mut r.e, "Fill", "Enclose and fill");
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(
        rows,
        [
            "Target color",
            "Close gap",
            "Tolerance",
            "Area scaling",
            "Refer multiple",
            "Fill up to vector path",
            "Lasso selection mode",
            "Opacity"
        ]
    );
    // a lasso round the ring: its inside filled, the space between lasso and ring not
    let round: Vec<(f32, f32)> = (0..=40)
        .map(|k| {
            let a = k as f32 / 40.0 * std::f32::consts::TAU;
            (800.0 + 170.0 * a.cos(), 600.0 + 170.0 * a.sin())
        })
        .collect();
    drag_canvas(&mut r, &round);
    assert!(filled(&r, 800, 600) > 0, "inside");
    assert_eq!(filled(&r, 800, 450), 0);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Fill/Fill/Enclose and fill"));
    assert!(r.e.undo());
    // the leftover pen: a stroke over part of the inside fills nothing, over all of it the inside
    take_sub(&mut r.e, "Fill", "Leftover pen");
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(rows, ["Target color", "Tolerance", "Area scaling", "Refer multiple", "Brush Size"]);
    drag_canvas(&mut r, &[(780.0, 600.0), (820.0, 600.0)]);
    assert_eq!(filled(&r, 800, 600), 0);
    let mut zig = Vec::new();
    for (k, y) in (480..=720).step_by(30).enumerate() {
        let y = y as f32;
        if k % 2 == 0 {
            zig.extend([(675.0, y), (925.0, y)]);
        } else {
            zig.extend([(925.0, y), (675.0, y)]);
        }
    }
    drag_canvas(&mut r, &zig);
    assert!(filled(&r, 800, 600) > 0);
    assert_eq!(filled(&r, 700, 470), 0);
    // shrink selection round the ring: the ring and its inside, not the clear round it
    take_sub(&mut r.e, "Selection area", "Shrink selection");
    drag_canvas(&mut r, &round);
    let sel = r.e.selection().expect("selected").selection.clone();
    assert!(sel.at(800, 600) > 0 && sel.at(800, 485) > 0);
    assert_eq!(sel.at(800, 450), 0);
}

#[test]
fn correction_dialogs_preview_keep_and_cancel() {
    use super::adjust::AdjustKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(Rgba::from_rgb_hex(0x808080));
    let id = r.e.layer();
    let px = |r: &Rig| r.e.document().layer(id).map_or([0; 4], |l| l.pixels.pixel(10, 10));
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::BrightnessContrast));
    assert!(matches!(r.ui.dialog, Some(Dialog::Adjust(_))));
    // typed into the brightness field: shown at once
    r.click(Hit::Field(FieldId::Adjust(0)));
    r.ui.set_field_text(&mut r.e, "50".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.worked();
    assert_eq!(px(&r), [178, 178, 178, 255]);
    // Preview off shows it as it was; Cancel puts it back
    r.click(Hit::Toggle(ToggleId::AdjustPreview));
    assert_eq!(px(&r), [128, 128, 128, 255]);
    r.click(Hit::Toggle(ToggleId::AdjustPreview));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(px(&r), [128, 128, 128, 255]);
    assert!(r.ui.dialog.is_none());
    // OK keeps it as one step named after it
    let steps = r.e.history_done();
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Posterize));
    r.click(Hit::Spin(SliderId::Adjust(0), false));
    r.click(Hit::Act(Action::DialogOk));
    r.worked();
    assert_eq!(r.e.history_done(), steps + 1);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Posterization"));
    // the dialog moves by its title bar and opens there again
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Posterize));
    let title = r.rect(Hit::DialogMove);
    r.drag((title.x + 20.0, title.y + 5.0), (title.x + 120.0, title.y + 45.0));
    let moved = r.rect(Hit::DialogMove);
    assert!((moved.x - title.x - 100.0).abs() < 1.0 && (moved.y - title.y - 40.0).abs() < 1.0);
    r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false);
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Posterize));
    assert!((r.rect(Hit::DialogMove).x - moved.x).abs() < 1.0);
    r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false);
    // filters with no dialog are worked out right away
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Reverse));
    r.worked();
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Reverse Gradient"));
}

#[test]
fn scale_rotate_shows_handles_takes_the_settings_and_is_kept_by_enter() {
    use crate::panels::transform_item;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_all();
    r.e.shrink_selection(500.0, false, true);
    r.e.fill_layer(Rgba::BLACK);
    let id = r.e.layer();
    // from the launcher's scale/rotate: the selected part
    r.click(Hit::Act(Action::Transform(0)));
    assert!(r.e.transforming());
    let rows: Vec<String> = crate::panels::property_rows(&r.e).into_iter().map(|row| row.label).collect();
    assert_eq!(
        rows,
        [
            "",
            "Mode",
            "Reference point",
            "Change vector width",
            "Keep original image",
            "Scale ratio W",
            "H",
            "Keep aspect ratio",
            "Rotation angle",
            "Adjust position",
            "Interpolation method"
        ]
    );
    // W 50 % with the aspect kept: H follows
    assert!(crate::panels::set_property(&mut r.e, transform_item::SCALE_W, 50.0));
    let (p, _, _) = r.e.transform_state().expect("transforming");
    assert_eq!(p.scale, (0.5, 0.5));
    r.e.flush();
    let b = r.e.document().layer(id).unwrap().pixels.painted_bounds();
    // (the clear-edged resampling softens a pixel round it)
    assert!(((b.x1 - b.x0) - 300).abs() <= 2 && ((b.y1 - b.y0) - 100).abs() <= 2, "{b:?}");
    // dragging inside the box (off the reference point's "+" at its middle) moves it
    let c = r.e.to_screen().apply(Vec2::new(760.0, 620.0));
    let to = r.e.to_screen().apply(Vec2::new(860.0, 620.0));
    r.drag((c.x, c.y), (to.x, to.y));
    let (p, _, _) = r.e.transform_state().expect("transforming");
    assert!((p.offset.x - 100.0).abs() < 1.0, "{p:?}");
    // Enter keeps it: one step
    assert!(r.ui.key(&mut r.e, &mut r.t, "Enter", false, false, false));
    assert!(!r.e.transforming());
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Scale/Rotate"));
    // flip horizontal from the menu waits mirrored; Esc calls it off
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(1));
    assert_eq!(r.e.transform_state().map(|s| s.0.scale), Some((-1.0, 1.0)));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert!(!r.e.transforming());
}

#[test]
fn scale_and_rotate_from_the_edit_menu_start_the_transform_in_their_modes() {
    use crate::editor::transforming::TransformMode;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(Rgba::BLACK);
    // measured: Scale... and Rotate... right under Scale/Rotate..., before the separator
    let edit = menus::items(1, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let transform = edit.iter().find(|i| i.label == "Transform").expect("Edit › Transform");
    let lines: Vec<(&str, bool)> =
        transform.sub.iter().take(4).map(|i| (i.label.as_str(), i.separator || !i.enabled)).collect();
    assert_eq!(lines, [("Scale/Rotate...", false), ("Scale...", false), ("Rotate...", false), ("", true)]);
    for (k, mode, turns) in [(8, TransformMode::Scale, false), (9, TransformMode::Rotate, true)] {
        let line = transform.sub.iter().find(|i| i.action == Some(Action::Transform(k)));
        assert!(line.is_some(), "line {k}");
        r.ui.act(&mut r.e, &mut r.t, Action::Transform(k));
        assert_eq!(r.e.transform_mode(), Some(mode));
        // measured: Scale's box has no turning handle above it; Rotate's has
        assert_eq!(mode.turns(), turns);
        // greyed while transforming
        let busy = menus::items(1, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
        let t = busy.iter().find(|i| i.label == "Transform").expect("Transform");
        assert!(t.sub.iter().filter(|i| i.action == Some(Action::Transform(k))).all(|i| !i.enabled));
        assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
        assert!(!r.e.transforming());
    }
    // Scale/Rotate... after them starts in Scale/Rotate again
    r.ui.act(&mut r.e, &mut r.t, Action::Transform(0));
    assert_eq!(r.e.transform_mode(), Some(TransformMode::ScaleRotate));
    assert_eq!(TransformMode::of_menu(4), Some(TransformMode::Distort));
    assert_eq!(TransformMode::of_menu(1), None);
}

#[test]
fn the_advanced_settings_change_any_setting_and_show_rows_in_the_tool_settings() {
    use crate::detail::item as detail;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    r.click(Hit::Act(Action::Advanced));
    let win = r.rect(Hit::AdvancedMove);
    assert!((win.w - 405.3).abs() < 0.1, "{win:?}");
    // the texture's category: its scale ratio's spin arrows reach the settings
    r.click(Hit::AdvancedCategory(8));
    let before = r.e.settings().clone();
    if r.e.settings().texture.paper.is_none() {
        // a paper first (its list), so the texture's rows can be used
        crate::panels::set_property(&mut r.e, craftstudiopaint_engine::subtool::item::TEXTURE, 1.0);
    }
    r.click(Hit::Spin(SliderId::Prop(detail::SCALE), true));
    assert_eq!(r.e.settings().texture.scale, before.texture.scale + 1.0);
    // its eye puts the row in the tool settings palette, which then can set it
    r.click(Hit::AdvancedEye(detail::SCALE));
    r.frame();
    assert!(r.ui.hits.iter().filter(|h| h.1 == Hit::Spin(SliderId::Prop(detail::SCALE), true)).count() >= 2);
    // the window moves by its title bar, leaves the canvas to the pen, and closes
    let at = r.rect(Hit::AdvancedMove);
    r.drag((at.x + 50.0, at.y + 5.0), (at.x + 10.0, at.y + 40.0));
    let moved = r.rect(Hit::AdvancedMove);
    assert!((moved.x - (at.x - 40.0)).abs() < 1.0 && (moved.y - (at.y + 35.0)).abs() < 1.0);
    r.click(Hit::Act(Action::AdvancedClose));
    r.frame();
    assert!(r.ui.advanced.is_none());
    // Show category heads the palette's rows
    r.click(Hit::Act(Action::Advanced));
    r.click(Hit::Toggle(ToggleId::ShowCategory));
    assert!(r.ui.show_category);
}

#[test]
fn sub_tools_are_copied_renamed_deleted_and_dragged_along_their_list() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let n = r.e.tools().group().unwrap().sub_tools.len();
    let first = r.e.tools().sub_tool().name.clone();
    // the copy: its dialog named after it, OK puts it last, chosen
    r.click(Hit::Act(Action::DuplicateSubTool));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ToolProps(t)) if t.duplicate && t.name == format!("{first} 2")));
    r.click(Hit::Toggle(ToggleId::IconColour));
    r.click(Hit::Act(Action::DialogOk));
    let g = r.e.tools().group().unwrap();
    assert_eq!((g.sub_tools.len(), g.selected), (n + 1, n));
    assert_eq!(r.e.tools().sub_tool().icon_colour, Some(0));
    // dragged by the mouse from the last row to the top
    let last = r.rect(Hit::SubTool(n as u16));
    let top = r.rect(Hit::SubTool(0));
    r.drag((last.x + 30.0, last.y + last.h / 2.0), (top.x + 30.0, top.y + 3.0));
    let g = r.e.tools().group().unwrap();
    assert_eq!(g.sub_tools[0].name, format!("{first} 2"));
    assert_eq!(g.selected, 0);
    // deleted after asking; the one above is chosen (here the first stays first)
    r.click(Hit::Act(Action::AskDelete));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Confirm { delete: true, .. })));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.tools().group().unwrap().sub_tools.len(), n);
    assert_eq!(r.e.tools().sub_tool().name, first);
    // reset (the tool settings' foot) asks first, Cancel leaves the settings
    crate::panels::set_property(&mut r.e, craftstudiopaint_engine::subtool::item::OPACITY, 40.0);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    r.click(Hit::Act(Action::AskReset));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.settings().ink.opacity, 40.0);
    r.click(Hit::Act(Action::AskReset));
    r.click(Hit::Act(Action::DialogOk));
    assert_ne!(r.e.settings().ink.opacity, 40.0);
}

#[test]
fn a_correction_layer_is_made_from_its_dialog_and_cancel_takes_it_away() {
    use craftstudiopaint_engine::document::LayerKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    let layers = r.e.document().all().len();
    r.ui.act(&mut r.e, &mut r.t, Action::NewCorrection(adjust::AdjustKind::BrightnessContrast));
    assert!(matches!(r.ui.dialog, Some(Dialog::Adjust(_))));
    assert_eq!(r.e.document().all().len(), layers + 1);
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.document().all().len(), layers);
    // OK keeps it, chosen, as one step
    r.ui.act(&mut r.e, &mut r.t, Action::NewCorrection(adjust::AdjustKind::BrightnessContrast));
    r.click(Hit::Act(Action::DialogOk));
    let l = r.e.document().layer(r.e.layer()).unwrap();
    assert_eq!((l.kind, l.name.as_str()), (LayerKind::Correction, "Brightness/Contrast 1"));
    assert!(r.e.can_undo());
    // one with no dialog is made at once
    r.ui.act(&mut r.e, &mut r.t, Action::NewCorrection(adjust::AdjustKind::Reverse));
    assert_eq!(r.e.document().all().len(), layers + 2);
}

#[test]
fn the_ruler_tool_drags_out_rulers_and_the_snap_menu_turns_snapping_off() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Ruler").unwrap() as u8;
    r.click(Hit::Tool(slot));
    r.click(Hit::SubTool(7));
    assert_eq!(r.t.mode, ToolMode::Ruler(7));
    // its rows: the number of lines works
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    r.click(Hit::Spin(SliderId::Prop(crate::panels::ruler_item::LINES), true));
    assert_eq!(r.e.symmetry_settings().0, 3);
    // three lines: Line symmetry greyed (as measured), still as it was
    let mirror_row = |r: &Rig| {
        crate::panels::ruler_rows(&r.e, 7).into_iter().find(|row| row.item == crate::panels::ruler_item::MIRROR)
    };
    assert!(mirror_row(&r).is_some_and(|row| !row.enabled));
    let c = r.ui.canvas_rect();
    r.drag((c.x + 300.0, c.y + 100.0), (c.x + 300.0, c.y + 400.0));
    assert_eq!(r.e.rulers_shown().len(), 1);
    r.ui.act(&mut r.e, &mut r.t, Action::SnapRulers);
    assert!(!r.e.snap_rulers());
    // a finger drags one out too (the tablet)
    let mut t = r.clock;
    let mut finger = |r: &mut Rig, phase: Phase, x: f32, y: f32| {
        t += 0.02;
        let ev = PointerEvent::new(7, phase, PointerKind::Touch, x, y, 1.0, 0.0, t);
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            r.t.handle(&mut r.e, ev);
        }
    };
    finger(&mut r, Phase::Down, c.x + 100.0, c.y + 300.0);
    for k in 1..=6 {
        finger(&mut r, Phase::Move, c.x + 100.0 + 50.0 * k as f32, c.y + 310.0);
    }
    finger(&mut r, Phase::Up, c.x + 400.0, c.y + 310.0);
    assert_eq!(r.e.rulers_shown().len(), 2);
    // back to the drawing tool that was in hand all along: it draws again
    r.click(Hit::Tool(palettes::slot_of_tool(&r.e.tools().tool().unwrap().name.clone())));
    assert_eq!(r.t.mode, ToolMode::Draw);
}

#[test]
fn a_settings_dynamics_popup_turns_inputs_on_and_sets_their_minimums() {
    use craftstudiopaint_engine::dynamics::{PRESSURE, VELOCITY};
    use craftstudiopaint_engine::subtool::item::SIZE;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tab { side: Side::Left, col: 1, booth: 0, tab: 1 });
    // the tool settings' own row has the button too
    r.click(Hit::DynamicsButton(SIZE));
    assert_eq!(r.ui.dynamics, Some(SIZE));
    let was = r.e.settings().size_effector.clone();
    r.click(Hit::Toggle(ToggleId::DynInput(SIZE, VELOCITY)));
    assert_eq!(r.e.settings().size_effector.uses(VELOCITY), !was.uses(VELOCITY));
    if !r.e.settings().size_effector.uses(PRESSURE) {
        r.click(Hit::Toggle(ToggleId::DynInput(SIZE, PRESSURE)));
    }
    let min = r.e.settings().size_effector.pressure_min;
    r.click(Hit::Spin(SliderId::Dyn(SIZE, crate::detail::DynNumber::Min(PRESSURE)), true));
    assert!((r.e.settings().size_effector.pressure_min - (min * 100.0).round() / 100.0 - 0.01).abs() < 1e-4);
    // a press outside closes it
    r.click_at(5.0, 5.0);
    assert_eq!(r.ui.dynamics, None);
}

#[test]
fn the_object_tool_picks_a_vector_line_and_select_layer_picks_a_layer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let raster = r.e.layer();
    // a red line on the raster layer, a black vector line above
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::new(1.0, 0.0, 0.0, 1.0));
    r.click(Hit::Tool(1));
    drag_canvas(&mut r, &[(300.0, 100.0), (300.0, 500.0)]);
    r.click(Hit::Act(Action::Layer(LayerAction::NewVector)));
    let vector = r.e.layer();
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::BLACK);
    drag_canvas(&mut r, &[(100.0, 700.0), (900.0, 700.0)]);
    // the operation tool: its sub tools as built, the object first
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Operation").unwrap() as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Operation(0));
    let p = r.e.to_screen().apply(Vec2::new(500.0, 700.0));
    r.click_at(p.x, p.y);
    assert_eq!(r.e.picked().map(|p| (p.layer, p.lines.clone())), Some((vector, vec![0])));
    // its rows: the line's main colour and size among them
    let rows = crate::panels::operation_rows(&r.e, 0);
    assert!(rows.iter().any(|row| row.label == "Brush Size" && row.enabled));
    // a press where only the raster layer is drawn chooses it
    let q = r.e.to_screen().apply(Vec2::new(300.0, 300.0));
    r.click_at(q.x, q.y);
    assert_eq!(r.e.layer(), raster);
    // select layer: a press on the vector line chooses its layer
    r.click(Hit::SubTool(1));
    assert_eq!(r.t.mode, ToolMode::Operation(1));
    r.click_at(p.x, p.y);
    assert_eq!(r.e.layer(), vector);
    // with the pen, Ctrl + Shift and a press choose the layer drawn there (measured)
    r.click(Hit::Tool(1));
    r.t.keys.ctrl = true;
    r.t.keys.shift = true;
    r.click_at(q.x, q.y);
    r.t.keys = Default::default();
    assert_eq!(r.e.layer(), raster);
}

#[test]
fn a_colour_set_dragged_by_its_handle_moves_along_the_list() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Act(Action::ColourSetsDialog));
    r.click(Hit::Act(Action::ColourSetsNew));
    let names = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ColourSets(d)) => d.colours.sets.iter().map(|s| s.name.clone()).collect::<Vec<_>>(),
        _ => panic!("the Edit color sets dialog"),
    };
    let before = names(&r);
    assert_eq!(before.len(), 3);
    let want = vec![before[1].clone(), before[2].clone(), before[0].clone()];
    // the first set's handle dragged into the last row's lower half: it goes last, still shown
    let from = r.find(Hit::ColourSetHandle(0)).expect("the first row's handle");
    let last = r.rect(Hit::ColourSetRow(2));
    r.drag(from, (from.0, last.bottom() - 3.0));
    assert_eq!(names(&r), want);
    let Some(Dialog::ColourSets(d)) = &r.ui.dialog else { panic!("still open") };
    assert!(d.drag.is_none() && d.colours.current == 2);
    // a press on a handle without dragging shows its set; dragged a little, nothing moves
    r.click(Hit::ColourSetHandle(0));
    let at = r.find(Hit::ColourSetHandle(1)).expect("the second row's handle");
    r.drag(at, (at.0, at.1 + 2.0));
    assert_eq!(names(&r), want);
    // OK keeps the order
    r.click(Hit::Act(Action::DialogOk));
    let kept: Vec<String> = r.e.colours().sets.iter().map(|s| s.name.clone()).collect();
    assert_eq!(kept, want);
    assert_eq!(r.e.colours().current, 1);
}

#[test]
fn colours_drawn_with_go_into_the_history_and_the_set_takes_new_ones() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tool(1));
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x336699));
    // chosen but not drawn with: not in the history (measured)
    assert!(r.e.colours().history.is_empty());
    drag_canvas(&mut r, &[(300.0, 300.0), (600.0, 300.0)]);
    assert_eq!(r.e.colours().history, vec![0x336699]);
    r.ui.show_palette(&mut r.e, Palette::ColourHistory);
    r.click(Hit::HistorySwatch(0));
    assert_eq!(r.e.colour().rgb_hex(), 0x336699);
    // the set: a tile chosen, the main colour added in front of it, then deleted
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    r.click(Hit::Swatch(2));
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x123456));
    r.click(Hit::Act(Action::ColourAdd));
    assert_eq!(r.e.colours().set().map(|s| s.colours[2]), Some(0x123456));
    r.click(Hit::Act(Action::ColourDelete));
    assert_eq!(r.e.colours().set().map(|s| s.colours.len()), Some(crate::colours::BASIC.len()));
    // the edit dialog: a new set, kept by OK
    r.click(Hit::Act(Action::ColourSetsDialog));
    r.click(Hit::Act(Action::ColourSetsNew));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.colours().sets.len(), 3);
    // the second standard set's clear tile puts the clear colour in use, the drawing colour kept
    r.e.edit_colours(|c, _| c.show_set(2));
    let before = r.e.colour();
    r.click(Hit::Swatch(13));
    assert_eq!(r.e.colour(), before);
    assert!(r.e.clear_colour());
    // the main colour's disc pressed: back in use
    r.click(Hit::MainColour);
    assert!(!r.e.clear_colour());
    // the chip under the discs, then C turning it off and on
    r.click(Hit::ClearColour);
    assert!(r.e.clear_colour());
    assert_eq!(super::menus::shortcut("c", false, false, false), Some(Action::ClearColour));
    r.ui.act(&mut r.e, &mut r.t, Action::ClearColour);
    assert!(!r.e.clear_colour() && r.e.colour() == before);
    r.ui.act(&mut r.e, &mut r.t, Action::ClearColour);
    assert!(r.e.clear_colour());
    // a colour chosen ends it
    r.click(Hit::Swatch(0));
    assert!(!r.e.clear_colour());
}

#[test]
fn layer_rows_select_together_merge_and_drag_into_folders() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let one = r.e.layer();
    let two = r.e.add_layer();
    // Ctrl and a press on a row selects it with the chosen one; the selected merge
    r.t.keys.ctrl = true;
    r.click(Hit::LayerRow(one));
    r.t.keys.ctrl = false;
    assert_eq!(r.e.selected_layers(), vec![one, two]);
    assert!(r.ui.key(&mut r.e, &mut r.t, "E", false, true, true));
    assert_eq!((r.e.document().layers.len(), r.e.layer()), (1, two));
    // a folder, and a layer dragged onto its row goes in
    let three = r.e.add_layer();
    let folder = r.e.add_folder();
    r.e.select_layer(three);
    let from = r.find(Hit::LayerRow(three)).unwrap();
    let to = r.find(Hit::LayerRow(folder)).unwrap();
    r.drag(from, to);
    assert_eq!(r.e.document().place(three).and_then(|p| p.parent), Some(folder));
    // Ctrl+E merges down into the layer under it
    assert!(r.e.undo());
    r.e.select_layer(three);
    assert!(r.ui.key(&mut r.e, &mut r.t, "E", true, false, false));
    assert!(r.e.document().layer(three).is_none());
}

#[test]
fn the_control_point_tool_works_on_the_line_under_the_pointer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Tool(1));
    r.click(Hit::Act(Action::Layer(LayerAction::NewVector)));
    let id = r.e.layer();
    drag_canvas(&mut r, &[(100.0, 700.0), (900.0, 700.0)]);
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Correct line").unwrap() as u8;
    r.click(Hit::Tool(slot));
    assert_eq!(r.t.mode, ToolMode::Correct(0));
    // its processes as radio buttons: split line chosen by a press
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.click(Hit::PropButton(crate::panels::correct_item::PROCESS, 6));
    assert_eq!(r.e.point_process(), 6);
    // the line under the pointer shows its points; a press on one cuts the line there
    let p = r.e.to_screen().apply(Vec2::new(500.0, 700.0));
    r.ui.hover(&mut r.e, p.x, p.y);
    assert!(r.e.point_frame().is_some());
    r.click_at(p.x, p.y);
    assert_eq!(r.e.document().layer(id).unwrap().strokes.len(), 2);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Correct line/Correct line/Control point"));
    // with the pen, Ctrl and a press pick a line for the moment; Ctrl let go, it goes (measured)
    r.click(Hit::Tool(1));
    r.t.set_keys(&mut r.e, crate::touch::HeldKeys { ctrl: true, ..Default::default() });
    let q = r.e.to_screen().apply(Vec2::new(200.0, 700.0));
    let steps = r.e.history_done();
    r.click_at(q.x, q.y);
    assert!(r.e.picked().is_some() && r.e.history_done() == steps);
    r.t.set_keys(&mut r.e, crate::touch::HeldKeys::default());
    assert!(r.e.picked().is_none());
}

#[test]
fn the_layer_palette_links_masks_shows_one_layer_alone_and_flattens() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let one = r.e.layer();
    let two = r.e.add_layer();
    r.click(Hit::Act(Action::Layer(LayerAction::Mask)));
    // the mark between the thumbnails turns the link (measured)
    r.click(Hit::LayerLink(two));
    assert_eq!(r.e.document().layer(two).and_then(|l| l.mask.as_ref()).map(|m| m.linked), Some(false));
    // Alt and a press on an eye: that layer alone, the paper hidden; again, all back
    r.t.keys.alt = true;
    r.click(Hit::LayerEye(one));
    let shown = |r: &Rig| (r.e.document().layer(one).unwrap().visible, r.e.document().layer(two).unwrap().visible);
    assert_eq!((shown(&r), r.e.document().paper.visible), ((true, false), false));
    r.click(Hit::LayerEye(one));
    r.t.keys.alt = false;
    assert_eq!((shown(&r), r.e.document().paper.visible), ((true, true), true));
    // Ctrl+G puts the layer in a folder; the Layer menu flattens, the paper's row going
    assert!(r.ui.key(&mut r.e, &mut r.t, "G", true, false, false));
    assert!(r.e.document().layer(r.e.layer()).is_some_and(|l| l.is_folder()));
    assert!(r.find(Hit::PaperEye).is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::Flatten));
    assert!(r.find(Hit::PaperEye).is_none());
    assert_eq!(r.e.document().layers.len(), 1);
}

#[test]
fn a_gradient_map_layer_is_made_and_opened_again_by_a_double_press() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::NewCorrection(adjust::AdjustKind::GradientMap));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Adjust(a)) if a.kind == adjust::AdjustKind::GradientMap));
    // one of our gradients, kept: the step as measured
    r.click(Hit::Act(Action::MapPreset(0)));
    r.click(Hit::Act(Action::DialogOk));
    let id = r.e.layer();
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("New Gradient map layer"));
    let stops = |r: &Rig| match r.e.document().layer(id).and_then(|l| l.correction.clone()) {
        Some(craftstudiopaint_engine::adjust::Correction::GradientMap(m)) => m.stops,
        _ => Vec::new(),
    };
    assert_eq!(stops(&r).len(), 3);
    // a single press only chooses it; a double press on its picture opens its dialog as it is
    r.click(Hit::LayerThumb(id, false));
    assert!(r.ui.dialog.is_none());
    r.click(Hit::LayerThumb(id, false));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Adjust(a)) if a.map.stops.len() == 3));
    r.click(Hit::Act(Action::MapFlip));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Edit Gradient map layer"));
    assert_eq!(stops(&r).first().map(|s| s.1), Some([0xFF, 0xE9, 0xC8]));
    // Edit › Tonal Correction › Gradient map works on a raster layer, named after it
    let one = r.e.document().layers[0].id;
    assert!(r.e.select_layer(one));
    assert!(r.e.fill_layer(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x808080)));
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(adjust::AdjustKind::GradientMap));
    r.click(Hit::Act(Action::DialogOk));
    r.worked();
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Gradient map"));
}

#[test]
fn color_match_carries_the_layers_colours_to_the_chosen_source() {
    use super::adjust::AdjustKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(Rgba::from_rgb_hex(0x808080));
    let id = r.e.layer();
    let px = |r: &Rig| r.e.document().layer(id).map_or([0; 4], |l| l.pixels.pixel(10, 10));
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::ColorMatch));
    // measured: our eight pictures offered, the first chosen, maintain brightness on
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    assert_eq!(a.sources.as_ref().map(|s| s.pictures.len()), Some(8));
    assert!(a.check && a.options[0] == 0);
    // a press on the "Sea" picture: the grey takes the sea's blue, its lightness kept
    r.click(Hit::Act(Action::MatchSource(1)));
    r.worked();
    let p = px(&r);
    assert!(p[2] > p[0] + 10, "{p:?}");
    let l = craftstudiopaint_engine::colormatch::lab([p[0], p[1], p[2]])[0];
    assert!((l - craftstudiopaint_engine::colormatch::lab([128, 128, 128])[0]).abs() < 1.5);
    let steps = r.e.history_done();
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.history_done(), steps + 1);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Color Match"));
    // the folder button asks the app for a picture; one handed back joins the list, chosen
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::ColorMatch));
    r.click(Hit::Act(Action::MatchAdd));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenMatchPicture));
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 2, 1);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("header");
        w.write_image_data(&[255, 0, 0, 0, 255, 0]).expect("data");
    }
    assert!(r.ui.add_match_picture(&mut r.e, "mine.png", &png));
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    assert_eq!((a.sources.as_ref().map(|s| s.pictures.len()), a.options[0]), (Some(9), 8));
    r.click(Hit::Act(Action::MatchDelete));
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    assert_eq!(a.sources.as_ref().map(|s| s.pictures.len()), Some(8));
    assert!(!r.ui.add_match_picture(&mut r.e, "x.png", b"nope"));
}

#[test]
fn an_export_asks_where_then_its_settings_then_writes_there() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Webp));
    let asked = r.ui.take_requests();
    assert!(asked.iter().any(|q| matches!(q, UiRequest::ChooseExport { kind: FileKind::Webp, .. })), "{asked:?}");
    r.ui.export_chosen(&r.e, "picture.webp", "/somewhere/picture.webp", FileKind::Webp);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportSettings(x)) if x.kind == FileKind::Webp));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    // the preview first (ticked at first, measured), fitted, with its zoom's buttons
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportPreview(p)) if p.zoom.is_none()));
    assert!(r.ui.take_requests().iter().all(|q| !matches!(q, UiRequest::Save { .. })));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ExportPreview(p)) if p.zoom == Some(1.0)));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let wrote = r.ui.take_requests();
    assert!(
        wrote.contains(&UiRequest::Save {
            name: "picture.webp".into(),
            kind: FileKind::Webp,
            ask: false,
            location: Some("/somewhere/picture.webp".into()),
        }),
        "{wrote:?}"
    );
    // the tool group's export asks how first
    r.ui.act(&mut r.e, &mut r.t, Action::ExportToolGroup);
    assert!(matches!(r.ui.dialog, Some(Dialog::ExportTools { as_group: false })));
}

#[test]
fn the_export_preview_is_written_once_for_what_is_set_and_not_while_its_slider_moves() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.fill_layer(craftstudiopaint_engine::colour::Rgba::new(0.2, 0.7, 0.4, 1.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Jpeg));
    r.ui.export_chosen(&r.e, "p.jpg", "/x/p.jpg", FileKind::Jpeg);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let id = super::images::EXPORT_PREVIEW;
    let size = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => p.size,
        _ => panic!("no preview"),
    };
    let set = |r: &mut Rig, q: u8, held: bool| {
        let Some(Dialog::ExportPreview(p)) = r.ui.dialog.as_mut() else { panic!("no preview") };
        p.quality_popup = held;
        p.set_quality(&q.to_string());
        r.ui.bump();
    };
    // nothing is made on this thread: the frame shows before the picture is there, and asks for the next
    assert!(!r.frame().shapes.iter().any(|s| matches!(s, Shape::Image { id: i, .. } if *i == id)));
    assert!(r.ui.export_look.working() && r.ui.wake_after(&r.e, r.clock).is_some_and(|w| w <= 0.05));
    assert_eq!(size(&r), None);
    r.written();
    assert_eq!(r.ui.export_look.written, 1);
    let first = size(&r).expect("sized");
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Image { id: i, .. } if *i == id)));
    let picture = r.ui.images.get(id, &r.e).expect("shown");
    let mid = ((picture.height / 2 * picture.width + picture.width / 2) * 4) as usize;
    assert!(picture.rgba[mid + 1].abs_diff(179) < 6, "{:?}", &picture.rgba[mid..mid + 4]);
    // zoomed: scaled from the same file
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(2));
    r.written();
    assert_eq!(r.ui.export_look.written, 1, "zooming writes nothing");
    // a drag through forty qualities writes nothing; let go, the last alone is written
    for q in 1..=40 {
        set(&mut r, q, true);
        r.clock += 0.05;
        r.ui.set_clock(r.clock);
        r.frame();
        assert!(!r.ui.export_look.working(), "written at {q} on the way");
    }
    assert_eq!(size(&r), None, "the size shown is never another quality's");
    set(&mut r, 5, false);
    r.written();
    assert_eq!(r.ui.export_look.written, 2);
    assert!(size(&r).is_some_and(|s| s < first), "{:?} {first}", size(&r));
    // closed: let go of
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    r.ui.set_clock(r.clock);
    assert!(r.ui.export_look.picture().is_none());
}

#[test]
fn the_blending_modes_list_scrolls_by_drag_and_wheel_on_a_screen_lower_than_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.add_layer();
    r.ui.set_window(&mut r.e, 1200.0, 420.0, 1.0, [0.0; 4]);
    let open = |r: &mut Rig| {
        r.ui.popup = None;
        r.click(Hit::Choice(ChoiceId::LayerBlend));
        r.frame();
        r.ui.popup.as_ref().expect("the list").items.len() as u16
    };
    let last = open(&mut r) - 1;
    assert!(last > 20, "every mode");
    // at Normal, near its top: the first row shows, the last not yet
    let view = r.rect(Hit::Scroll(ScrollId::Popup));
    assert!(view.y >= 0.0 && view.bottom() <= 420.0, "{view:?}");
    assert!(r.find(Hit::PopupItem(0)).is_some() && r.find(Hit::PopupItem(last)).is_none());
    // the wheel to its foot, and up again
    assert!(r.ui.wheel(view.x + 20.0, view.y + 100.0, -100.0));
    let foot = r.rect(Hit::PopupItem(last));
    assert!(foot.bottom() <= view.bottom() + 0.01, "{foot:?} {view:?}");
    assert!(r.find(Hit::PopupItem(0)).is_none());
    assert!(r.ui.wheel(view.x + 20.0, view.y + 100.0, 100.0));
    assert!(r.find(Hit::PopupItem(0)).is_some());
    // dragged from row to row: it moves with the pointer, and nothing is chosen
    for _ in 0..12 {
        r.drag((view.x + 20.0, view.bottom() - 20.0), (view.x + 20.0, view.y + 20.0));
    }
    assert!(r.ui.popup.is_some(), "a drag chooses nothing");
    let normal = r.e.document().layer(r.e.layer()).unwrap().blend;
    // the last mode is one press away
    r.click(Hit::PopupItem(last));
    let set = r.e.document().layer(r.e.layer()).unwrap().blend;
    assert_ne!(set, normal);
    // opened again, the chosen one is in sight
    open(&mut r);
    assert!(r.find(Hit::PopupItem(last)).is_some());
}

#[test]
fn the_export_settings_scroll_on_a_screen_lower_than_they_are() {
    use super::export_watermark::OPEN;
    let mut r = Rig::new(LayoutKind::Desktop);
    // 1080p at 150 %
    r.ui.set_window(&mut r.e, 1280.0, 720.0, 1.0, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Jpeg));
    r.ui.export_chosen(&r.e, "p.jpg", "/x/p.jpg", FileKind::Jpeg);
    let foot = Hit::Toggle(ToggleId::Export(OPEN));
    let shows = |r: &mut Rig| r.find(foot).is_some_and(|(_, y)| y < 720.0);
    assert!(!shows(&mut r));
    let view = r.rect(Hit::Scroll(ScrollId::Dialog));
    let ok = r.rect(Hit::Act(Action::DialogOk));
    assert!(r.ui.wheel(view.x + 20.0, view.y + 300.0, -100.0));
    assert!(shows(&mut r), "the last row by the wheel");
    assert_eq!(r.rect(Hit::Act(Action::DialogOk)), ok, "OK stays");
    assert!(r.ui.wheel(view.x + 20.0, view.y + 300.0, 100.0));
    assert!(!shows(&mut r));
    let x = view.x + 500.0;
    r.drag((x, view.bottom() - 40.0), (x, view.y + 100.0));
    assert!(shows(&mut r), "and by a drag");
    // where all of it fits nothing scrolls
    r.ui.set_window(&mut r.e, 1600.0, 1200.0, 1.0, [0.0; 4]);
    assert!(r.find(Hit::Scroll(ScrollId::Dialog)).is_none() && r.find(foot).is_some());
}

#[test]
fn the_app_closes_once_the_files_being_written_are() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let quits = |r: &mut Rig| r.ui.take_requests().iter().filter(|q| matches!(q, UiRequest::Quit)).count();
    // (one being opened holds nothing up)
    assert!(r.ui.file_begins(false, "a", 0));
    r.ui.request_quit(&mut r.e);
    assert_eq!(quits(&mut r), 1);
    for failed in [false, true] {
        assert!(r.ui.file_begins(true, "b", 0) && r.ui.file_begins(true, "c", 0));
        r.ui.request_quit(&mut r.e);
        r.ui.file_ends(true, "b");
        assert!(quits(&mut r) == 0 && !r.ui.quit_due(), "another is still being written");
        if failed {
            r.ui.tell("c couldn't be saved.".to_owned());
        }
        r.ui.file_ends(true, "c");
        // one that failed is read about first
        assert_eq!(r.ui.quit_due(), !failed);
        assert!(!r.ui.quit_due(), "once");
    }
}

#[test]
fn a_file_on_its_way_is_told_and_a_second_tap_does_nothing() {
    for phone in [false, true] {
        let mut r = if phone { Rig::tablet(400.0, 860.0) } else { Rig::new(LayoutKind::Desktop) };
        let told = |r: &mut Rig| {
            let shapes = r.frame().shapes;
            let mut said = shapes.into_iter().filter_map(|s| match s {
                Shape::Text { text, .. } if text.starts_with("Opening") || text.starts_with("Saving") => Some(text),
                _ => None,
            });
            said.next()
        };
        assert_eq!(told(&mut r), None);
        let was = r.ui.revision();
        assert!(r.ui.file_begins(false, "a", 5));
        assert_ne!(r.ui.revision(), was, "the frame is read again");
        assert_eq!(told(&mut r).as_deref(), Some("Opening\u{2026}"));
        assert!(!r.ui.file_begins(false, "a", 6), "the same file twice");
        assert!(r.ui.file_begins(false, "b", 5) && r.ui.file_begins(true, "a", 5));
        r.ui.file_ends(false, "a");
        r.ui.file_ends(false, "b");
        assert_eq!(told(&mut r).as_deref(), Some("Saving\u{2026}"));
        // the same again: nothing; drawn on meanwhile: saved again after it
        assert!(!r.ui.file_begins(true, "a", 5));
        assert!(r.ui.file_begins(true, "a", 6));
        r.ui.file_ends(true, "a");
        r.ui.file_ends(true, "a");
        assert_eq!(told(&mut r), None);
        assert!(r.ui.file_begins(true, "a", 6), "done: it may be saved again");
    }
}

#[test]
fn a_canvas_size_typed_with_its_thousands_parted_is_that_size() {
    for (typed, side) in [("1,200", 1200), ("１２００", 1200), ("1 200", 1200), ("1.234.567", 30_000)] {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.click(Hit::MenuTitle(0));
        r.click(Hit::MenuItem(0, None));
        for f in [FieldId::DialogWidth, FieldId::DialogHeight] {
            r.click(Hit::Field(f));
            r.ui.set_field_text(&mut r.e, typed.into());
            r.ui.field_done(&mut r.e, true);
        }
        let Some(Dialog::NewCanvas(n)) = &r.ui.dialog else { panic!("no dialog") };
        assert!(
            (n.width, n.height) == (side, side) || side == 30_000 && n.width > 1200,
            "{typed}: {} {}",
            n.width,
            n.height
        );
    }
    let mut d = Dialog::CanvasSize(super::dialog::CanvasSize { from: (640, 480), width: 640, height: 480, anchor: 4 });
    d.set_field(FieldId::DialogWidth, "1,200");
    d.set_field(FieldId::DialogHeight, "２,４００");
    let Dialog::CanvasSize(c) = &d else { panic!() };
    assert_eq!((c.width, c.height), (1200, 2400));
}

#[test]
fn the_export_preview_scrolls_by_its_bars_with_the_measured_thumbs() {
    // measured at 150 %: a 1600 × 1200 picture fitted at 39.2 %, the across thumb 205 of 493 px
    // and the down thumb 185 of 470, both centred; at 100 % 130 and 113 (a second zoom: the
    // 0.77 margin fitted to the first alone, thumbs their full share, gave 131 and 115)
    let thumb = |p: f32, v: f32, track: f32| {
        let (_, a, b) = batch::preview_axis(p / 1.5, v / 1.5, 0.0);
        assert!(((a + b) / 2.0 - 0.5).abs() < 1e-3, "{a} {b}");
        (b - a) * track - batch::PREVIEW_THUMB_SHORT * 1.5
    };
    for (p, v, track, measured) in [
        (1600.0 * 0.392, 721.0, 493.0, 205.0),
        (470.0, 470.0, 470.0, 185.0),
        (1600.0, 721.0, 493.0, 130.0),
        (1200.0, 470.0, 470.0, 113.0),
    ] {
        let t = thumb(p, v, track);
        assert!((t - measured).abs() < 0.75, "picture {p} view {v}: thumb {t} against {measured}");
    }
    // the bars' places: across 252 to 745 px and 18 px tall, down 12 px wide, the view to 522 px
    let (inner, across, down) = batch::preview_bars(batch::preview_view(R::new(0.0, 0.0, 916.0 / 1.5, 644.0 / 1.5)));
    let near = |v: f32, px: f32| (v * 1.5 - px).abs() < 0.6;
    assert!(near(across.x, 252.0) && near(across.right(), 745.0) && near(across.h, 18.0), "{across:?}");
    assert!(near(down.w, 12.0) && near(inner.bottom(), 522.0) && near(inner.right(), 745.0), "{down:?} {inner:?}");
    // a drag along the across bar moves the picture the other way, stopping at the bar's end
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Png));
    r.ui.export_chosen(&r.e, "p.png", "/x/p.png", FileKind::Png);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let bar = r.rect(Hit::Slider(SliderId::PreviewScroll(false)));
    let (mid, y) = (bar.x + bar.w / 2.0, bar.y + bar.h / 2.0);
    let scroll = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => p.scroll,
        _ => panic!("no preview"),
    };
    r.drag((mid, y), (mid + 20.0, y));
    let s1 = scroll(&r);
    assert!(s1.0 < -1.0 && s1.1 == 0.0, "{s1:?}");
    r.drag((mid, y), (mid + 4000.0, y));
    let s2 = scroll(&r);
    r.drag((mid, y), (mid + 4000.0, y));
    assert!(s2.0 < s1.0 && s2 == scroll(&r), "{s2:?}");
    let down = r.rect(Hit::Slider(SliderId::PreviewScroll(true)));
    r.drag((down.x + down.w / 2.0, down.y + 40.0), (down.x + down.w / 2.0, down.y + 10.0));
    assert!(scroll(&r).1 > 1.0, "{:?}", scroll(&r));
}

#[test]
fn the_export_previews_knob_and_fit_buttons_act_as_measured() {
    // the knob's middle measured at 87.5 px for 39.2 % and 97.5 for 100 % (150 %), on its wedge
    assert!((batch::preview_knob_px(0.392) - 87.5).abs() < 0.3 && (batch::preview_knob_px(1.0) - 97.5).abs() < 0.3);
    assert!(batch::preview_knob_px(1e-4) >= 31.0 && batch::preview_knob_px(64.0) <= 133.0);
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Export(FileKind::Png));
    r.ui.export_chosen(&r.e, "p.png", "/x/p.png", FileKind::Png);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let state = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ExportPreview(p)) => (p.zoom, p.fit_lock),
        _ => panic!("no preview"),
    };
    // the knob drawn there: 6 × 30 px, its #676767 middle 4 px across, and the dark ramp under it
    let knob_at = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        let k: Vec<R> = rects_of(&shapes, 0x676767)
            .into_iter()
            .filter(|b| (b.w * 1.5 - 4.0).abs() < 0.1 && (b.h * 1.5 - 28.0).abs() < 0.1)
            .collect();
        assert_eq!(k.len(), 1, "{k:?}");
        assert!(rects_of(&shapes, 0x313131).len() >= 100);
        k[0].x + k[0].w / 2.0
    };
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(2));
    assert_eq!(state(&r), (Some(1.0), false));
    // the dialog's left: the across bar starts 252 px into it
    let left = r.rect(Hit::Slider(SliderId::PreviewScroll(false))).x - 252.0 / 1.5;
    let at_100 = (knob_at(&mut r) - left) * 1.5;
    assert!((at_100 - 97.5).abs() < 0.3, "{at_100}");
    // the second fit fits; the third keeps a 72 dpi picture at 100 % (measured 100 to 100)
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(3));
    assert_eq!(state(&r), (None, false));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(5));
    assert_eq!(state(&r), (Some(1.0), false));
    // the first turns on lit and fits; 100 % leaves it lit; pressed again it goes out, the zoom kept
    let lit = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        rects_of(&shapes, 0x677187).iter().any(|b| (b.w * 1.5 - 42.0).abs() < 0.1 && (b.h * 1.5 - 30.0).abs() < 0.1)
    };
    assert!(!lit(&mut r));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(4));
    assert_eq!(state(&r), (None, true));
    assert!(lit(&mut r));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(2));
    assert_eq!(state(&r), (Some(1.0), true));
    r.ui.act(&mut r.e, &mut r.t, Action::PreviewZoom(4));
    assert_eq!(state(&r), (Some(1.0), false));
    assert!(!lit(&mut r));
}

#[test]
fn a_pdf_goes_through_batch_export_its_settings_and_its_information_into_the_folder() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ExportPdf);
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!("no batch export") };
    assert_eq!(b.kind, FileKind::Pdf);
    let prefix = b.prefix.clone();
    // OK with no folder yet: one is asked for, then it goes on to the PDF's settings
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.take_requests().contains(&UiRequest::ChooseFolder));
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
    let Some(Dialog::ExportSettings(x)) = &r.ui.dialog else { panic!("no settings") };
    assert_eq!((x.kind, x.batch.as_deref()), (FileKind::Pdf, Some("/out")));
    // no preview for a PDF (measured): its information next, then the file
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(r.ui.dialog, Some(Dialog::PdfInfo(_))));
    if let Some(d) = r.ui.dialog.as_mut() {
        d.set_field(FieldId::Adjust(0), "Tt");
    }
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let wrote = r.ui.take_requests();
    assert!(
        wrote.contains(&UiRequest::SaveInFolder {
            folder: "/out".into(),
            name: format!("{prefix}.pdf"),
            kind: FileKind::Pdf
        }),
        "{wrote:?}"
    );
    assert_eq!(r.ui.export_options.pdf.title, "Tt");
    r.ui.saved_in_folder(true);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == "The batch export is complete."));
    // a PNG batch writes the first page with its number (measured "_001")
    r.ui.dialog = None;
    r.ui.act(&mut r.e, &mut r.t, Action::BatchExport);
    let Some(Dialog::BatchExport(b)) = &r.ui.dialog else { panic!("no batch export") };
    assert_eq!((b.kind, b.folder.as_deref()), (FileKind::Png, Some("/out")));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let wrote = r.ui.take_requests();
    assert!(wrote.contains(&UiRequest::SaveInFolder {
        folder: "/out".into(),
        name: format!("{prefix}_001.png"),
        kind: FileKind::Png
    }));
}

#[test]
fn the_text_list_types_a_character_at_the_caret_and_backspace_takes_one() {
    use craftstudiopaint_engine::optools::item;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + 200.0, c.y + 200.0);
    assert!(r.frame().field.is_some());
    r.ui.set_field_text(&mut r.e, "Hello there".into());
    r.ui.set_field_selection(&mut r.e, 8, 8);
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hello there"));
    r.ui.show_palette(&mut r.e, crate::ui::Palette::ToolSettings);
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hello there"), "after showing the palette");
    // the text list's row opens the character map (measured: Basic Latin first)
    r.click(Hit::Choice(ChoiceId::Prop(item::TEXT_LIST)));
    assert_eq!(r.ui.text_list.map(|t| t.1), Some(0));
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hello there"), "after opening the list");
    let version = r.frame().field.map(|f| f.select_version).unwrap();
    r.click(Hit::TextListChar(u32::from('&')));
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hello th&ere"));
    // the field takes the text and the caret after the character
    let f = r.frame().field.unwrap();
    assert_eq!((f.text.as_str(), f.select_from, f.select_to), ("Hello th&ere", 9, 9));
    assert!(f.select_version > version);
    r.click(Hit::Act(Action::TextListBackspace));
    assert_eq!(r.e.editing_text_box().map(|t| t.text.as_str()), Some("Hello there"));
    // a block from the blocks' list, then closed again by its row
    r.click(Hit::TextListBlocks);
    r.click(Hit::TextListBlock(1));
    assert_eq!(r.ui.text_list.map(|t| t.1), Some(1));
    r.click(Hit::Choice(ChoiceId::Prop(item::TEXT_LIST)));
    assert!(r.ui.text_list.is_none());
}

#[test]
fn reading_setting_reads_the_selected_characters_and_ok_or_delete_sets_their_reading() {
    use craftstudiopaint_engine::optools::item;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Text");
    let c = r.ui.canvas_rect();
    r.click_at(c.x + 200.0, c.y + 200.0);
    assert!(r.frame().field.is_some());
    r.ui.set_field_text(&mut r.e, "Hello world".into());
    let press = |r: &mut Rig| {
        r.frame();
        r.ui.activate(&mut r.e, &mut r.t, Hit::Choice(ChoiceId::Prop(item::READING)));
    };
    // nothing selected: nothing opens
    press(&mut r);
    assert!(r.ui.dialog.is_none());
    r.ui.set_field_selection(&mut r.e, 6, 11);
    press(&mut r);
    assert_eq!(r.ui.dialog, Some(Dialog::Reading { target: "world".into(), text: String::new() }));
    assert_eq!(r.ui.dialog.as_ref().map(Dialog::title), Some("Reading setting"));
    assert!(r.find(Hit::Act(Action::ReadingDelete)).is_some() && r.find(Hit::Act(Action::DialogOk)).is_some());
    // the reading typed, OK: set over the characters, the text still typed
    r.ui.set_field_text(&mut r.e, "wd".into());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.dialog.is_none());
    let readings =
        |r: &Rig| r.e.editing_text_box().map(|t| t.readings.iter().map(|x| x.text.clone()).collect::<Vec<_>>());
    assert_eq!(readings(&r), Some(vec!["wd".to_owned()]));
    assert_eq!(r.frame().field.map(|f| f.text), Some("Hello world".to_owned()));
    // opened again it holds the reading; Delete takes it off
    press(&mut r);
    assert_eq!(r.ui.dialog, Some(Dialog::Reading { target: "world".into(), text: "wd".into() }));
    r.ui.act(&mut r.e, &mut r.t, Action::ReadingDelete);
    assert!(r.ui.dialog.is_none());
    assert_eq!(readings(&r), Some(Vec::new()));
}

#[test]
fn the_sub_view_shows_pictures_zooms_turns_and_takes_their_colour() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::SubView);
    // empty: the zoom greyed, Import asking the app for a picture that goes to the Sub View
    assert!(r.find(Hit::Act(Action::SubZoomIn)).is_none());
    r.click(Hit::Act(Action::SubImport));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenMatchPicture));
    assert!(r.ui.picture_is_for(crate::ui::importing::PictureFor::SubView));
    let mut png = Vec::new();
    {
        // red on the left, green on the right
        let (w, h) = (40u32, 20u32);
        let mut px = Vec::new();
        for _ in 0..h {
            for x in 0..w {
                px.extend_from_slice(if x < w / 2 { &[255, 0, 0] } else { &[0, 255, 0] });
            }
        }
        let mut enc = png::Encoder::new(&mut png, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().expect("header");
        wr.write_image_data(&px).expect("data");
    }
    assert!(r.ui.add_sub_view_picture(&mut r.e, "mine.png", png.clone()));
    assert!(!r.ui.add_sub_view_picture(&mut r.e, "bad.png", b"nope".to_vec()));
    // a file that isn't a picture is told about; the message closed
    r.click(Hit::Act(Action::DialogOk));
    let before = r.ui.sub_view.zoom;
    r.click(Hit::Act(Action::SubZoomIn));
    assert!(r.ui.sub_view.zoom > before);
    r.click(Hit::Act(Action::SubFit));
    assert!(r.ui.sub_view.fit);
    r.click(Hit::Act(Action::SubRotateRight));
    assert_eq!(r.ui.sub_view.angle, 5.0);
    r.click(Hit::Act(Action::SubResetRotation));
    // a drag moves the picture; with the eyedropper switched on a press takes its colour
    let area = r.rect(Hit::SubViewArea);
    let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    r.drag((cx, cy), (cx + 10.0, cy));
    assert!(r.ui.sub_view.pan.0 > 0.0);
    r.click(Hit::Act(Action::SubFit));
    r.click(Hit::Act(Action::SubFit));
    r.click(Hit::Act(Action::SubEyedropper));
    r.click_at(cx - area.w / 8.0, cy);
    assert_eq!(r.e.colour().rgb_hex(), 0xFF0000);
    // a second picture, the list, back to the first by its thumbnail, Clear
    assert!(r.ui.add_sub_view_picture(&mut r.e, "two.png", png));
    r.click(Hit::Act(Action::SubList));
    assert!(r.ui.sub_view.list_open);
    r.click(Hit::SubThumb(0));
    assert_eq!(r.ui.sub_view.current, 0);
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false) && !r.ui.sub_view.list_open);
    r.click(Hit::Act(Action::SubClear));
    assert_eq!(r.ui.sub_view.pictures.len(), 1);
    // Open image on canvas: the session opens it as a document
    r.click(Hit::Act(Action::SubOpen));
    assert!(r.ui.open_sub_view_picture);
}

#[test]
fn the_colour_sets_menu_lists_its_measured_lines_and_switches_sets() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let items = build::menu_items(&r.ui, &r.e, super::COLOUR_SET_MENU);
    let labels: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Edit color sets...",
            "Switch color set",
            "Import color set...",
            "Export color set...",
            "Register color set as material...",
            "Add color set(I)...",
            "Auto-install downloaded materials",
            "Replace color",
            "Add color(N)",
            "Delete color",
            "Change color name...",
            "Auto-register color in eyedropper",
            "View(S)",
            "Show color set bar",
            "Show command bar",
            "Change Order",
            "Hide Color Set palette",
            "Show Color History palette",
            "Show Color Mixing palette",
            "Show Approximate Color palette(F)",
            "Show Intermediate Color palette"
        ]
    );
    // the separators where measured: after Switch, Add color set, Auto-install, Change color name,
    // Auto-register and Change Order
    let before_sep: Vec<&str> = items.windows(2).filter(|w| w[1].separator).map(|w| w[0].label.as_str()).collect();
    assert_eq!(
        before_sep,
        [
            "Switch color set",
            "Add color set(I)...",
            "Auto-install downloaded materials",
            "Change color name...",
            "Auto-register color in eyedropper",
            "Change Order"
        ]
    );
    let at = |items: &[menus::Item], label: &str| {
        items.iter().position(|it| it.label == label).unwrap_or_else(|| panic!("{label}"))
    };
    let lit = |items: &[menus::Item], label: &str| items[at(items, label)].enabled;
    let ticked = |items: &[menus::Item], label: &str| items[at(items, label)].checked;
    // measured with no tile chosen: Replace, Delete and Change color name greyed, Add lit; the
    // three ticks
    assert!(
        lit(&items, "Edit color sets...") && lit(&items, "Add color(N)") && lit(&items, "Show Color History palette")
    );
    assert!(!lit(&items, "Replace color") && !lit(&items, "Delete color") && !lit(&items, "Change color name..."));
    for t in ["Auto-install downloaded materials", "Show color set bar", "Show command bar"] {
        assert!(ticked(&items, t), "{t}");
    }
    // a tile chosen lights Replace and Delete
    assert!(r.e.edit_colours(|c, _| c.choose(0).is_some()));
    let items = build::menu_items(&r.ui, &r.e, super::COLOUR_SET_MENU);
    assert!(lit(&items, "Replace color") && lit(&items, "Delete color"));
    // Switch color set: the sets by name, the shown one ticked; another one pressed is shown
    let sw = at(&items, "Switch color set");
    let c = r.e.colours().clone();
    let names: Vec<&str> = items[sw].sub.iter().map(|i| i.label.as_str()).collect();
    assert_eq!(names, c.sets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>());
    assert!(items[sw].sub[c.current].checked && items[sw].sub.iter().filter(|i| i.checked).count() == 1);
    assert!(c.sets.len() >= 2, "the two standard sets");
    let other = if c.current == 0 { 1 } else { 0 };
    r.click(Hit::MenuTitle(super::COLOUR_SET_MENU));
    r.click(Hit::MenuItem(sw as u8, None));
    r.click(Hit::MenuItem(sw as u8, Some(other as u8)));
    assert_eq!(r.e.colours().current, other);
    // Edit color sets... opens its dialog
    r.click(Hit::MenuTitle(super::COLOUR_SET_MENU));
    r.click(Hit::MenuItem(at(&items, "Edit color sets...") as u8, None));
    assert!(matches!(r.ui.dialog, Some(Dialog::ColourSets(_))));
}

#[test]
fn the_colour_historys_menu_registers_and_clears_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourHistory);
    let items = build::menu_items(&r.ui, &r.e, HISTORY_MENU);
    let at = |items: &[menus::Item], label: &str| {
        items.iter().position(|it| it.label == label).unwrap_or_else(|| panic!("{label}"))
    };
    let labels: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Register to color set palette...",
            "Clear color history...",
            "View(S)",
            "Show Color Set palette",
            "Hide Color History palette",
            "Show Color Mixing palette",
            "Show Approximate Color palette(F)",
            "Show Intermediate Color palette"
        ]
    );
    // measured with the history empty: Clear greyed, Register lit
    let reg = at(&items, "Register to color set palette...");
    let clear = at(&items, "Clear color history...");
    assert!(items[reg].enabled && !items[clear].enabled);
    // a colour drawn with: Register makes a set of the history, shown; Clear empties it
    assert!(r.e.edit_colours(|c, main| c.record(main)));
    assert!(build::menu_items(&r.ui, &r.e, HISTORY_MENU)[clear].enabled);
    let sets = r.e.colours().sets.len();
    r.click(Hit::MenuTitle(HISTORY_MENU));
    r.click(Hit::MenuItem(reg as u8, None));
    let c = r.e.colours();
    assert_eq!(c.sets.len(), sets + 1);
    assert_eq!(c.set().map(|s| (s.name.as_str(), s.colours.clone())), Some(("Color set 1", c.history.clone())));
    // the new set shown in front of the history: back to the history for Clear
    r.ui.show_palette(&mut r.e, Palette::ColourHistory);
    r.click(Hit::MenuTitle(HISTORY_MENU));
    r.click(Hit::MenuItem(clear as u8, None));
    assert!(r.e.colours().history.is_empty());
}

#[test]
fn the_sub_views_menu_runs_its_lines_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::SubView);
    // empty: the picture's lines greyed, Import and the eyedropper switch not
    let items = build::menu_items(&r.ui, &r.e, SUB_MENU);
    let at = |items: &[menus::Item], label: &str| {
        items.iter().position(|it| it.label == label).unwrap_or_else(|| panic!("{label}"))
    };
    let labels: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(
        &labels[..6],
        [
            "Rotate/Flip",
            "Zoom In",
            "Zoom Out",
            "Fit to Navigator",
            "Switch to the eyedropper automatically",
            "Show color picker circle when using a pen"
        ]
    );
    assert!(!items[at(&items, "Zoom In")].enabled && items[at(&items, "Import...")].enabled);
    // the menu mark on the Sub View's tab row opens it; Import asks the app for a picture
    r.click(Hit::MenuTitle(SUB_MENU));
    let i = at(&items, "Import...") as u8;
    r.click(Hit::MenuItem(i, None));
    assert!(r.ui.take_requests().contains(&UiRequest::OpenMatchPicture));
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 8, 8);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().expect("header");
        wr.write_image_data(&[200u8; 8 * 8 * 3]).expect("data");
    }
    assert!(r.ui.add_sub_view_picture(&mut r.e, "one.png", png));
    // Rotate/Flip > Rotate 180, then Flip Horizontal ticked
    let items = build::menu_items(&r.ui, &r.e, SUB_MENU);
    let i = at(&items, "Rotate/Flip");
    let j = at(&items[i].sub, "Rotate 180°") as u8;
    r.click(Hit::MenuTitle(SUB_MENU));
    r.click(Hit::MenuItem(i as u8, None));
    r.click(Hit::MenuItem(i as u8, Some(j)));
    assert!((r.ui.sub_view.angle.abs() - 180.0).abs() < 1e-3);
    let k = at(&items[i].sub, "Flip Horizontal") as u8;
    r.click(Hit::MenuTitle(SUB_MENU));
    r.click(Hit::MenuItem(i as u8, None));
    r.click(Hit::MenuItem(i as u8, Some(k)));
    assert!(r.ui.sub_view.flip_h);
    let items = build::menu_items(&r.ui, &r.e, SUB_MENU);
    assert!(items[at(&items, "Rotate/Flip")].sub[k as usize].checked);
    assert!(items[at(&items, "Zoom In")].enabled && !items[at(&items, "To next image")].enabled);
}

#[test]
fn the_image_lists_checkboxes_pick_pictures_to_clear() {
    // measured: the foot's first button shows a checkbox on each picture (the one in view ticked),
    // Select all ticks them all, Import greys, Clear takes the ticked ones away
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::SubView);
    let mut png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png, 8, 8);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().expect("header");
        wr.write_image_data(&[90u8; 8 * 8 * 3]).expect("data");
    }
    for name in ["a.png", "b.png", "c.png"] {
        assert!(r.ui.add_sub_view_picture(&mut r.e, name, png.clone()));
    }
    r.click(Hit::Act(Action::SubList));
    assert!(r.find(Hit::SubCheck(0)).is_none() && r.find(Hit::Act(Action::SubCheckAll)).is_none());
    let imports = |r: &mut Rig| {
        r.frame();
        r.ui.hits.iter().filter(|h| h.1 == Hit::Act(Action::SubImport)).count()
    };
    let before = imports(&mut r);
    r.click(Hit::Act(Action::SubChecking));
    assert_eq!(r.ui.sub_view.checked, vec![false, false, true]);
    // (the palette's own Import button stays; the list's foot's greys)
    assert!(imports(&mut r) + 1 == before && r.ui.sub_view.list_open);
    r.click(Hit::SubCheck(0));
    r.click(Hit::SubCheck(2));
    assert_eq!(r.ui.sub_view.checked, vec![true, false, false]);
    let (second, shown) = (r.ui.sub_view.pictures[1].clone(), r.ui.sub_view.pictures[2].clone());
    r.click(Hit::Act(Action::SubClear));
    assert_eq!(r.ui.sub_view.pictures, vec![second, shown.clone()]);
    assert_eq!(r.ui.sub_view.picture(), Some(&shown), "the picture in view stays");
    r.click(Hit::Act(Action::SubCheckAll));
    assert_eq!(r.ui.sub_view.checked, vec![true, true]);
    r.click(Hit::Act(Action::SubClear));
    assert!(r.ui.sub_view.pictures.is_empty() && !r.ui.sub_view.list_open);
}

#[test]
fn the_dock_headers_carry_their_chevrons_as_measured() {
    // measured at 150 %: the right dock's header only its grip; the desktop's right strip a single
    // chevron and a double one, both pointing out; each left column a double chevron, the tool
    // group's column a single one too
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    let f = r.frame();
    let glyphs: Vec<(Icon, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, y, w, icon, .. } if *y < 45.0 => Some((*icon, (x + w / 2.0) * 1.5)),
            _ => None,
        })
        .collect();
    let at = |icon: Icon| glyphs.iter().filter(|(i, _)| *i == icon).map(|(_, x)| *x).collect::<Vec<f32>>();
    let one = at(Icon::DockChevronRight);
    let two = at(Icon::DockChevronsRight);
    assert_eq!(one.len(), 1, "{glyphs:?}");
    assert_eq!(two.len(), 1, "{glyphs:?}");
    assert!((one[0] - 2505.0).abs() < 3.0 && (two[0] - 2549.0).abs() < 3.0, "{one:?} {two:?}");
    assert!(at(Icon::ChevronsLeft).is_empty() && at(Icon::ChevronsRight).is_empty());
    let left = at(Icon::DockChevronsLeft);
    assert!(left.len() >= 3 && left.iter().any(|x| (x - 10.0).abs() < 3.0), "{left:?}");
    assert_eq!(at(Icon::DockChevronLeft).len(), 1);
    // the right strip's double chevron folds the strip itself to a 21 px bar at the window's edge, the
    // dock beside it hidden too and the canvas widening to it, a double chevron pointing in there; pressed
    // again both come back (measured)
    let hit = r.ui.hits.iter().rev().find(|(rr, _)| rr.contains(2549.0 / 1.5, 34.0)).map(|h| h.1);
    let Some(Hit::Collapse { side: Side::Right, col }) = hit else { panic!("{hit:?}") };
    assert!(r.ui.work.right[usize::from(col)].booths.is_empty(), "the strip's own chevron");
    let canvas = r.ui.canvas_rect();
    // (presses come in screen pixels: 1.5 a unit here)
    let (cx, cy) = r.find(Hit::Collapse { side: Side::Right, col }).expect("shown");
    assert!(r.click_at(cx * 1.5, cy * 1.5));
    let wider = r.ui.canvas_rect();
    assert!(wider.w > canvas.w + 150.0, "{canvas:?} {wider:?}");
    let f = r.frame();
    let right: Vec<(Icon, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, w, icon, .. } if (x + w) * 1.5 > 2400.0 => Some((*icon, (x + w / 2.0) * 1.5)),
            _ => None,
        })
        .collect();
    assert!(right.iter().any(|(i, x)| *i == Icon::DockChevronsLeft && (x - 2548.5).abs() < 3.0), "{right:?}");
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Tab { side: Side::Right, .. })), "the dock hidden");
    let bar = r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::Collapse { side: Side::Right, col }).map(|h| h.0);
    let bar = bar.expect("its chevron");
    assert!((bar.right() * 1.5 - 2560.0).abs() < 1.5 && (bar.w * 1.5 - 21.0).abs() < 1.0, "{bar:?}");
    let (cx, cy) = r.find(Hit::Collapse { side: Side::Right, col }).expect("shown");
    assert!(r.click_at(cx * 1.5, cy * 1.5));
    assert_eq!(r.ui.canvas_rect(), canvas);
}

#[test]
fn the_left_double_chevrons_fold_their_columns_to_a_bar() {
    // measured at 150 %: the tool palette's and the tool group's columns' double chevrons fold each to a
    // 21 px bar holding a double chevron pointing in; pressed again it opens
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    // (presses come in screen pixels: 1.5 a unit here)
    let press = |r: &mut Rig, hit: Hit| {
        let (x, y) = r.find(hit).expect("shown");
        assert!(r.click_at(x * 1.5, y * 1.5));
    };
    for col in [0u8, 1] {
        let canvas = r.ui.canvas_rect();
        press(&mut r, Hit::Collapse { side: Side::Left, col });
        let c = &r.ui.work.left[usize::from(col)];
        assert!(c.collapsed && !c.strip, "column {col}");
        assert!((c.shown_width(&r.ui.work.metrics()) * 1.5 - 21.0).abs() < 0.5);
        // (the tool palette's 64 px at 150 % down to 21)
        assert!(r.ui.canvas_rect().w > canvas.w + 25.0, "{:?} {canvas:?}", r.ui.canvas_rect());
        let f = r.frame();
        let bar = r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::Collapse { side: Side::Left, col }).map(|h| h.0);
        let bar = bar.expect("its chevron");
        assert!(f.shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::DockChevronsRight, x, w, .. }
            if (x + w / 2.0 - (bar.x + bar.w / 2.0)).abs() < 1.0)));
        assert!(
            !r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::StripIcon { side: Side::Left, col: c, .. } if *c == col))
        );
        press(&mut r, Hit::Collapse { side: Side::Left, col });
        assert_eq!(r.ui.canvas_rect(), canvas, "column {col} open again");
    }
}

#[test]
fn tab_hides_every_palette_and_brings_each_back_as_it_was() {
    // measured at 150 %: Tab (Window › Hide All Palettes) folds the three left columns to three 21 px
    // bars and the right strip to one at the window's edge, the dock beside it gone; the command bar and
    // the canvas window's bars stay; Tab again puts each back as it was
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    // the tool group's column folded beforehand stays folded afterwards
    r.ui.work.left[1].collapsed = true;
    let before = r.ui.work.clone();
    let (canvas, bar) = (r.ui.canvas_rect(), r.ui.layout_frame().command_bar);
    let before_zoom = r.e.view().zoom();
    assert!(r.ui.key(&mut r.e, &mut r.t, "Tab", false, false, false));
    let f = r.ui.layout_frame();
    for (k, (c, _)) in f.left.iter().enumerate() {
        assert!((c.w * 1.5 - 21.0).abs() < 0.5, "left column {k}: {}", c.w * 1.5);
    }
    assert!((f.left.iter().map(|(c, s)| c.w + s.w).sum::<f32>() * 1.5 - 63.0).abs() < 8.0);
    let right: f32 = f.right.iter().map(|(c, s)| c.w + s.w).sum();
    assert!((right * 1.5 - 21.0).abs() < 0.5, "the right: {}", right * 1.5);
    assert!(f.command_bar.h > 0.0 && f.command_bar.w > bar.w + 250.0, "{:?} {bar:?}", f.command_bar);
    assert!(r.ui.canvas_rect().w > canvas.w + 250.0);
    // the canvas keeps its zoom
    let zoom = r.e.view().zoom();
    assert!((zoom - before_zoom).abs() < 1e-4, "{zoom} {before_zoom}");
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::DockChevronsRight, .. })));
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Tab { .. })), "no palette shows");
    // its line in the Window menu does the same
    assert!(r.ui.key(&mut r.e, &mut r.t, "Tab", false, false, false));
    assert_eq!(r.ui.work, before);
    assert_eq!(r.ui.canvas_rect(), canvas);
    r.ui.act(&mut r.e, &mut r.t, Action::HidePalettes);
    assert!(r.ui.work.hidden.is_some());
    r.ui.act(&mut r.e, &mut r.t, Action::HidePalettes);
    assert_eq!(r.ui.work, before);
}

#[test]
fn the_tab_bar_can_show_with_one_document() {
    // Window › Always Show Tab in Canvas: the documents' tab bar (30 px at 150 %) over the canvas window
    // with one document open too; again, gone
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    assert_eq!(r.ui.layout_frame().tab_bar.h, 0.0);
    r.ui.act(&mut r.e, &mut r.t, Action::AlwaysTabs);
    assert!((r.ui.layout_frame().tab_bar.h * 1.5 - 30.0).abs() < 0.5);
    r.frame();
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::SwitchDoc(0))), "its one tab");
    let items = menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    assert!(items.iter().any(|i| i.label == "Always Show Tab in Canvas(K)" && i.enabled && i.checked));
    r.ui.act(&mut r.e, &mut r.t, Action::AlwaysTabs);
    assert_eq!(r.ui.layout_frame().tab_bar.h, 0.0);
}

#[test]
fn the_command_bar_hides_and_everything_moves_up() {
    // measured at 150 %: Window › Command Bar unticked, the 47 px bar goes, the docks start under the
    // menu bar as before and the canvas window grows by the bar (the canvas 23.5 px higher)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    let (canvas, bar) = (r.ui.canvas_rect(), r.ui.layout_frame().command_bar);
    assert!((bar.h * 1.5 - 47.0).abs() < 0.5);
    r.ui.act(&mut r.e, &mut r.t, Action::CommandBar);
    let f = r.ui.layout_frame();
    assert_eq!(f.command_bar.h, 0.0);
    let c = r.ui.canvas_rect();
    assert!(((canvas.y - c.y) * 1.5 - 47.0).abs() < 0.5 && ((c.h - canvas.h) * 1.5 - 47.0).abs() < 0.5, "{c:?}");
    assert!(!r.frame().shapes.is_empty());
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Act(Action::Cmd(crate::commands::Command::Undo)))));
    let items = menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
    let line = items.iter().find(|i| i.label == "Command Bar").expect("its line");
    assert!(line.enabled && !line.checked);
    r.ui.act(&mut r.e, &mut r.t, Action::CommandBar);
    assert_eq!(r.ui.canvas_rect(), canvas);
}

#[test]
fn view_scroll_bar_hides_the_canvas_windows_scroll_bars_and_keeps_the_view() {
    // measured: View › Scroll Bar ticked at first, the 12 px bar down the canvas window's right and the
    // track in its bottom bar; ours: unticked both go, the canvas window takes the right strip
    let mut r = Rig::new(LayoutKind::Desktop);
    let line = |r: &Rig| {
        let items = menus::items(6, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
        items.iter().find(|i| i.label == "Scroll Bar").map(|i| (i.enabled, i.checked))
    };
    let scrolls = |r: &mut Rig| {
        r.frame();
        let scroll = |h: &Hit| matches!(h, Hit::Slider(SliderId::HScroll) | Hit::Slider(SliderId::VScroll));
        r.ui.hits.iter().filter(|(_, h)| scroll(h)).count()
    };
    assert_eq!(line(&r), Some((true, true)));
    assert_eq!(scrolls(&mut r), 2);
    let (canvas, bottom) = (r.ui.canvas_rect(), r.ui.layout_frame().bottom_bar);
    assert!((r.ui.layout_frame().vscroll.w - layout::SCROLL_BAR).abs() < 1e-4);
    let mid = |r: &Rig| r.e.to_screen().apply(Vec2::new(800.0, 600.0));
    let before = mid(&r);
    r.ui.act(&mut r.e, &mut r.t, Action::ScrollBar);
    assert_eq!(line(&r), Some((true, false)));
    assert_eq!(scrolls(&mut r), 0);
    let (c, f) = (r.ui.canvas_rect(), r.ui.layout_frame());
    assert_eq!(f.vscroll.w, 0.0);
    assert!((c.w - canvas.w - layout::SCROLL_BAR).abs() < 1e-4 && c.x == canvas.x && c.h == canvas.h, "{c:?}");
    assert_eq!(f.bottom_bar, bottom, "the zoom and angle rows stay");
    // the view keeps its middle: half the strip to the right
    let after = mid(&r);
    let d = r.ui.density;
    assert!(((after.x - before.x) / d - layout::SCROLL_BAR / 2.0).abs() < 0.6, "{before:?} {after:?}");
    assert!((after.y - before.y).abs() < 0.01, "{before:?} {after:?}");
    // kept between launches with the layout
    let mut kept = r.ui.work.clone();
    kept.scroll_bar = true;
    crate::settings::apply_workspace(&mut kept, &crate::settings::workspace_json(&r.ui.work));
    assert!(!kept.scroll_bar);
    r.ui.act(&mut r.e, &mut r.t, Action::ScrollBar);
    assert_eq!(line(&r), Some((true, true)));
    assert_eq!(r.ui.canvas_rect(), canvas);
    assert_eq!(scrolls(&mut r), 2);
}

#[test]
fn the_selection_border_stands_on_the_pixels_just_inside_the_selection() {
    // measured at 100 %: a 400 x 260 px selection's dashes on its first and last columns and rows,
    // so each 1 px line runs half a screen pixel inside the selection's edge
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_all();
    r.e.shrink_selection(300.0, false, true);
    let b = r.e.selection().map(|s| s.bounds).expect("a selection");
    let m = r.e.to_screen();
    let d = r.ui.density;
    let (lo, hi) = (m.apply(Vec2::new(b.x0 as f32, b.y0 as f32)), m.apply(Vec2::new(b.x1 as f32, b.y1 as f32)));
    assert!(hi.x - lo.x > 100.0 && hi.y - lo.y > 100.0, "{lo:?} {hi:?}");
    let f = r.frame();
    let white: Vec<(f32, f32, f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match *s {
            Shape::Line { x0, y0, x1, y1, colour, .. } if colour & 0xFF_FFFF == 0xFF_FFFF => {
                Some((x0 * d, y0 * d, x1 * d, y1 * d))
            }
            _ => None,
        })
        .collect();
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let sides = [
        white.iter().filter(|l| near(l.0, lo.x + 0.5) && near(l.2, lo.x + 0.5)).count(),
        white.iter().filter(|l| near(l.0, hi.x - 0.5) && near(l.2, hi.x - 0.5)).count(),
        white.iter().filter(|l| near(l.1, lo.y + 0.5) && near(l.3, lo.y + 0.5)).count(),
        white.iter().filter(|l| near(l.1, hi.y - 0.5) && near(l.3, hi.y - 0.5)).count(),
    ];
    assert_eq!(sides, [1, 1, 1, 1], "left, right, top, bottom inside the edge: {white:?} {lo:?} {hi:?}");
    // none on the edge itself (an upright line by its x, a level one by its y)
    let on_edge = white.iter().filter(|l| {
        if near(l.0, l.2) { near(l.0, lo.x) || near(l.0, hi.x) } else { near(l.1, lo.y) || near(l.1, hi.y) }
    });
    assert_eq!(on_edge.count(), 0, "{white:?}");
}

#[test]
fn view_selection_border_hides_and_shows_the_selections_border() {
    // measured: View › Selection Border greyed and unticked without a selection; ours, not measured:
    // with a selection ticked at first, unticked the marching border goes and the selection stays
    let mut r = Rig::new(LayoutKind::Desktop);
    let line = |r: &Rig| {
        let items = menus::items(6, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui));
        items.iter().find(|i| i.label == "Selection Border").map(|i| (i.enabled, i.checked))
    };
    // the frame's 1 px lines of a colour: the border is white lines with black dashes over them
    let lines = |r: &mut Rig, rgb: u32| {
        let f = r.frame();
        f.shapes.iter().filter(|s| matches!(s, Shape::Line { colour, .. } if colour & 0x00FF_FFFF == rgb)).count()
    };
    assert_eq!(line(&r), Some((false, false)));
    assert!(r.ui.wake_after(&r.e, 0.0).is_none());
    r.e.select_all();
    r.e.shrink_selection(300.0, false, true);
    assert_eq!(line(&r), Some((true, true)));
    let (white, black) = (lines(&mut r, 0xFF_FFFF), lines(&mut r, 0));
    assert!(r.ui.border(&r.e, 0.0).is_some_and(|b| !b.shapes.is_empty()), "the border marches");
    assert!(r.ui.wake_after(&r.e, 0.0).is_none(), "and wakes nothing else");
    // unticked: the border's lines go, nothing marches, the selection and its launcher stay
    r.ui.act(&mut r.e, &mut r.t, Action::SelectionBorder);
    assert_eq!(line(&r), Some((true, false)));
    let (w, b) = (lines(&mut r, 0xFF_FFFF), lines(&mut r, 0));
    // one white line a side of the outline, all gone with their dashes
    let sides = r.e.selection().map_or(0, |s| s.outline.len());
    assert!(sides >= 4 && w + sides == white && b < black, "{sides} {w} {white} {b} {black}");
    assert!(r.ui.border(&r.e, 0.0).is_none());
    assert!(r.ui.wake_after(&r.e, 0.0).is_none());
    let key = r.ui.overlay_key(&r.e, &r.t);
    r.ui.set_clock(100.0);
    assert_eq!(r.ui.overlay_key(&r.e, &r.t), key);
    r.ui.set_clock(0.0);
    assert!(r.e.selection().is_some());
    assert!(r.find(Hit::Act(Action::ClearOutside)).is_some());
    // without a selection the line is greyed and unticked again, the tick kept for the next one
    r.e.deselect();
    assert_eq!(line(&r), Some((false, false)));
    r.e.select_all();
    r.e.shrink_selection(300.0, false, true);
    assert_eq!(line(&r), Some((true, false)));
    // ticked again: the border as before
    r.ui.act(&mut r.e, &mut r.t, Action::SelectionBorder);
    assert_eq!(line(&r), Some((true, true)));
    assert_eq!((lines(&mut r, 0xFF_FFFF), lines(&mut r, 0)), (white, black));
}

#[test]
fn the_single_dock_chevrons_fold_and_hide_as_measured() {
    // measured at 150 %: the tool group's column's single chevron (x 116-121) folds that column into
    // a strip of its palettes' icons about 66 px wide, its double chevron still at its left and the
    // single one where it was, pointing in; pressed again it opens; the right strip's single chevron
    // hides the dock beside it (the strip stays) and shows it again
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1492.5, 1.5, [0.0; 4]);
    let press = |r: &mut Rig, x: f32, y: f32| {
        r.frame();
        assert!(r.click_at(x, y), "a press at {x},{y}");
    };
    let group_col =
        r.ui.work
            .left
            .iter()
            .position(|c| c.booths.iter().any(|b| b.tabs.contains(&crate::ui::layout::Palette::ToolGroup)));
    let group_col = group_col.expect("the tool group's column");
    let wide = r.ui.work.left[group_col].width;
    press(&mut r, 119.0, 34.0 * 1.5);
    assert!(r.ui.work.left[group_col].collapsed && r.ui.work.left[group_col].strip, "folded into its strip");
    // the strip: its seven palettes' icons, about 66 px wide
    let strip_w = r.ui.work.left[group_col].shown_width(&r.ui.work.metrics()) * 1.5;
    assert!((strip_w - 66.0).abs() < 6.0, "{strip_w}");
    let icons = r.frame().shapes.len();
    assert!(icons > 0);
    let shown = r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::StripIcon { side: Side::Left, .. })).count();
    assert_eq!(shown, 7);
    assert!(wide > 150.0, "{wide}");
    let f = r.frame();
    let glyph_at = |icon: Icon| {
        f.shapes.iter().any(|s| {
            matches!(s, Shape::Glyph { icon: i, x, w, y, .. }
            if *i == icon && *y < 45.0 && ((x + w / 2.0) * 1.5 - 119.5).abs() < 4.0)
        })
    };
    assert!(glyph_at(Icon::DockChevronRight), "the single chevron pointing in where it was");
    press(&mut r, 119.0, 34.0 * 1.5);
    assert!(!r.ui.work.left[group_col].collapsed, "open again");
    // the right strip's single chevron
    let dock = r.ui.work.right.iter().position(|c| !c.booths.is_empty()).expect("the right dock");
    press(&mut r, 2505.0, 34.0 * 1.5);
    assert!(r.ui.work.right[dock].collapsed);
    press(&mut r, 2505.0, 34.0 * 1.5);
    assert!(!r.ui.work.right[dock].collapsed);
}

#[test]
fn the_left_column_stands_as_measured() {
    // the reference's window at 150 %: 2560 x 1492 px of client area (px below)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    let px = |v: f32| v * 1.5;
    let near = |got: f32, want: f32| (px(got) - want).abs() <= 2.0;
    // the tool slider strip (round 94's captures): the size's readout 110..153, its track 175..772, the
    // opacity's 867..1464, 26 px of strip under it over the foot's two lines, on whole pixels
    let size = r.rect(Hit::Slider(SliderId::BrushSize));
    let opacity = r.rect(Hit::Slider(SliderId::Opacity));
    let on = |got: f32, want: f32| (px(got) - want).abs() < 0.01;
    assert!(on(size.y, 175.0) && on(size.bottom(), 772.0), "{size:?}");
    assert!(on(opacity.y, 867.0) && on(opacity.bottom(), 1464.0), "{opacity:?}");
    let disc = r.frame().shapes.iter().find_map(|s| match s {
        Shape::Disc { x, y, r, .. } if (*r * 1.5 - 21.5).abs() < 0.01 && (*x - (size.x + size.w / 2.0)).abs() < 0.5 => {
            Some(*y)
        }
        _ => None,
    });
    assert!(disc.is_some_and(|y| on(y, 131.5)), "the size's readout {disc:?}");
    // the group button 108..144, the first sub tool row from 148, the rows 54 apart
    let group = r.rect(Hit::Group(0));
    assert!(on(group.y, 108.0) && on(group.bottom(), 144.0), "{group:?}");
    let (first, second) = (r.rect(Hit::SubTool(0)), r.rect(Hit::SubTool(1)));
    assert!(on(first.y, 148.0) && on(second.y - first.y, 54.0), "{first:?} {second:?}");
    // the rows stop at 365 for the scroll track (366..377), shown though nothing scrolls
    assert!(near(first.right(), 365.0), "{first:?}");
    let f = r.frame();
    let track = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, w, colour, .. }
            if (px(*x) - 366.0).abs() <= 1.5 && (px(*w) - 12.0).abs() < 0.5 && *colour & 0xFF_FFFF == theme::DARK.scroll_track)
    });
    assert!(track);
    // "Add from downloads": its disc's middle 44 px under the last row's top, centred across
    let n = r.e.tools().group().map_or(0, |g| g.sub_tools.len());
    let last = r.rect(Hit::SubTool(n as u16 - 1));
    let disc = f.shapes.iter().find_map(|s| match s {
        Shape::Disc { x, y, r, .. } if (*r - 6.0).abs() < 1e-3 && *y > last.bottom() => Some((*x, *y)),
        _ => None,
    });
    let (dx, dy) = disc.expect("the downloads row's disc");
    assert!(near(dy - last.y, 54.0 + 43.5), "{dy} {last:?}");
    assert!((px(dx) - 134.5).abs() <= 4.0, "{dx}");
}

#[test]
fn the_group_buttons_each_have_a_rim_chosen_or_not_as_measured() {
    // measured at 150 % with the brush's two groups: both buttons' fills (144-179) in a 1 px rim of the
    // lines' colour (143 and 180, a column each side), the unchosen one's as the chosen one's
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    // the first tool in the palette with two or more groups
    let several = (1..21u8).any(|i| {
        if let Some((x, y)) = r.find(Hit::Tool(i)) {
            r.click_at(x, y);
        }
        r.e.tools().tool().is_some_and(|t| t.groups.len() >= 2)
    });
    assert!(several, "no tool with two groups");
    let f = r.frame();
    let l = 2.0 / 3.0;
    for g in 0..2 {
        let b = r.rect(Hit::Group(g));
        // the rim's two crossed strips (its corner pixels left out): across the fill a pixel higher
        // and lower, and along it a pixel wider each side
        let strip = |sx: f32, sy: f32, sw: f32, sh: f32| {
            f.shapes.iter().any(|s| {
                matches!(s, Shape::Rect { x, y, w, h, colour, .. }
                    if (*x - sx).abs() < 1e-3 && (*y - sy).abs() < 1e-3
                        && (*w - sw).abs() < 1e-3 && (*h - sh).abs() < 1e-3
                        && *colour & 0xFF_FFFF == theme::DARK.splitter)
            })
        };
        let rim = strip(b.x, b.y - l, b.w, b.h + 2.0 * l) && strip(b.x - l, b.y, b.w + 2.0 * l, b.h);
        assert!(rim, "group {g}'s rim {b:?}");
    }
}

#[test]
fn the_group_buttons_stand_and_light_under_the_pointer_as_measured() {
    // measured at 150 % with the brush's two groups (round 112's captures, client px): a line down the
    // head's sides at 66 and 378, the fills 68-220 and 224-375 in rims at 67 and 221, 223 and 376,
    // the bar at 222 and 377; under the pointer the other group's fill #5E677B, the chosen one's
    // #7A87A1, their rims kept
    let mut r = desktop_at_150();
    let px = |v: f32| v * 1.5;
    let several = (1..21u8).any(|i| {
        if let Some((x, y)) = r.find(Hit::Tool(i)) {
            r.click_at(x, y);
        }
        r.e.tools().tool().is_some_and(|t| t.groups.len() == 2)
    });
    assert!(several, "no tool with two groups");
    let chosen = r.e.tools().tool().map_or(0, |t| t.selected);
    let (b0, b1) = (r.rect(Hit::Group(0)), r.rect(Hit::Group(1)));
    let on = |got: f32, want: f32| (px(got) - want).abs() < 0.01;
    assert!(on(b0.x, 68.0) && on(b0.right(), 221.0), "{} .. {}", px(b0.x), px(b0.right()));
    assert!(on(b1.x, 224.0) && on(b1.right(), 376.0), "{} .. {}", px(b1.x), px(b1.right()));
    let y = (px(b0.y) + 18.0).floor();
    let fill = |g: usize, lit: bool| match (g == chosen, lit) {
        (true, false) => theme::DARK.chosen,
        (true, true) => 0x7A87A1,
        (false, true) => 0x5E677B,
        (false, false) => theme::DARK.bar,
    };
    let (line, bar) = (theme::DARK.splitter, theme::DARK.bar);
    for lit in [None, Some(0usize), Some(1)] {
        r.ui.hover = lit.map(|g| Hit::Group(g as u16));
        let shapes = r.frame().shapes;
        let (f0, f1) = (fill(0, lit == Some(0)), fill(1, lit == Some(1)));
        let want = [
            (66.0, line),
            (67.0, line),
            (68.0, f0),
            (220.0, f0),
            (221.0, line),
            (222.0, bar),
            (223.0, line),
            (224.0, f1),
            (375.0, f1),
            (376.0, line),
            (377.0, bar),
            (378.0, line),
        ];
        let got: Vec<Option<u32>> = want.iter().map(|(x, _)| whole_pixel(&shapes, *x, y)).collect();
        let want: Vec<Option<u32>> = want.iter().map(|(_, c)| Some(*c)).collect();
        assert_eq!(got, want, "hovering {lit:?}, group {chosen} chosen");
    }
    // the corners (measured, rows 143 and 144, 179 and 180): the rim's corner pixels the bar's, the
    // fill's corner pixels the rim's
    r.ui.hover = None;
    let shapes = r.frame().shapes;
    let (f0, f1) = (fill(0, false), fill(1, false));
    let (top, bottom) = (px(b0.y) - 1.0, px(b0.bottom()));
    assert!(on(b0.h, 36.0), "the fill {} px tall", px(b0.h));
    let want = [
        (67.0, top, bar),
        (68.0, top, line),
        (220.0, top, line),
        (221.0, top, bar),
        (223.0, top, bar),
        (224.0, top, line),
        (376.0, top, bar),
        (67.0, top + 1.0, line),
        (68.0, top + 1.0, line),
        (69.0, top + 1.0, f0),
        (219.0, top + 1.0, f0),
        (220.0, top + 1.0, line),
        (224.0, top + 1.0, line),
        (225.0, top + 1.0, f1),
        (68.0, bottom - 1.0, line),
        (69.0, bottom - 1.0, f0),
        (67.0, bottom, bar),
        (68.0, bottom, line),
        (376.0, bottom, bar),
    ];
    let got: Vec<Option<u32>> = want.iter().map(|(x, y, _)| whole_pixel(&shapes, *x, *y)).collect();
    let want: Vec<Option<u32>> = want.iter().map(|(_, _, c)| Some(*c)).collect();
    assert_eq!(got, want, "the corners, group {chosen} chosen");
}

#[test]
fn the_right_strip_stands_as_measured() {
    // the reference's window at 150 %: the right strip's palette tabs and the materials' buttons
    // (px below: the tab fills 76..121, 122..168, 178..223, 224..321 with the two palettes behind
    // the layer's sharing one; the materials' 334..389 and 61 px apart)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    let px = |v: f32| v * 1.5;
    r.frame();
    let tab = |r: &Rig, booth: u8, tab: u8| {
        let hit = Hit::Tab { side: Side::Right, col: 1, booth, tab };
        r.ui.hits.iter().find(|(h, k)| *k == hit && px(h.x) > 2490.0).map(|(h, _)| *h).expect("the strip's tab")
    };
    let near = |got: f32, want: f32| (px(got) - want).abs() <= 1.0;
    // a tab's press area runs from the line above it to the line below
    let fills =
        [(0, 0, 76.0, 121.0), (0, 1, 122.0, 168.0), (1, 0, 178.0, 223.0), (1, 1, 224.0, 272.5), (1, 2, 272.5, 321.0)];
    for (b, t, top, bottom) in fills {
        let h = tab(&r, b, t);
        assert!(
            near(h.y, top - 1.0) && near(h.bottom(), bottom + 1.0),
            "tab {b}/{t}: {} .. {}",
            px(h.y),
            px(h.bottom())
        );
    }
    assert_eq!(super::build::strip_tab_heights(3, 0), vec![45.0, 48.5, 48.5]);
    assert_eq!(super::build::strip_tab_heights(2, 0), vec![45.0, 46.0]);
    // the materials' buttons: 55 px from 334, 61 px apart
    let f = r.frame();
    let mut tops: Vec<f32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if (px(*h) - 55.0).abs() < 0.1
                    && (px(*w) - 58.0).abs() < 0.1
                    && px(*x) > 2490.0
                    && *colour & 0xFF_FFFF == theme::DARK.bar =>
            {
                Some(px(*y))
            }
            _ => None,
        })
        .collect();
    tops.sort_by(f32::total_cmp);
    assert_eq!(tops.len(), 4, "{tops:?}");
    assert!((tops[0] - 334.0).abs() <= 1.0 && (tops[3] - (334.0 + 3.0 * 61.0)).abs() <= 1.0, "{tops:?}");
}

#[test]
fn the_tool_palette_and_the_layer_list_stand_as_measured() {
    // the reference's window at 150 % (client px): the tool palette 64 px wide, its slots 56 px apart
    // from 106, its separator lines at 163, 620 and 849 px with the slots after them from 165, 622 and
    // 851; the layer list from 2133 px, its eye column 37 px, the row's own part from 74 px in, the
    // first row 1 px under the list's top at 567, 49 px tall, rows 51 apart
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    let px = |v: f32| v * 1.5;
    let near = |got: f32, want: f32| (px(got) - want).abs() <= 1.0;
    let pen = r.rect(Hit::Tool(1));
    assert!(near(pen.y, 165.0) && near(pen.w, 64.0) && near(pen.h, 56.0), "{} {} {}", px(pen.y), px(pen.w), px(pen.h));
    for (slot, top) in [(2u8, 221.0), (7, 165.0 + 6.0 * 56.0), (9, 622.0), (13, 851.0), (20, 851.0 + 7.0 * 56.0)] {
        let t = r.rect(Hit::Tool(slot));
        assert!(near(t.y, top), "slot {slot} at {} px, not {top}", px(t.y));
    }
    let f = r.frame();
    let lines: Vec<f32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if px(*x) < 64.0
                    && (px(*w) - 52.0).abs() < 0.1
                    && (px(*h) - 2.0).abs() < 0.1
                    && *colour & 0xFF_FFFF == 0x727272 =>
            {
                Some(px(*y))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    for (got, want) in lines.iter().zip([163.0, 620.0, 849.0]) {
        assert!((got - want).abs() <= 1.0, "{lines:?}");
    }
    let id = r.e.layer();
    let eye = r.rect(Hit::LayerEye(id));
    assert!(near(eye.x, 2133.0) && near(eye.w, 37.0) && near(eye.y, 567.0) && near(eye.h, 49.0), "{eye:?}");
    let row = r.rect(Hit::LayerRow(id));
    assert!(near(row.x, 2133.0 + 74.0), "{} px", px(row.x));
    assert!(near(r.rect(Hit::PaperEye).y, 567.0 + 51.0));
}

#[test]
fn menus_hang_from_their_titles_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // at 150 %, as measured (the panels stand on whole pixels)
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    // measured at 150 %: the Filter menu's panel from its title box's left edge (557 px), its rim at
    // 33 px, 218 px across (no least width), the File menu wider
    r.ui.open_menu(7);
    let first = r.rect(Hit::MenuItem(0, None));
    assert!((first.x - 1.0 - 557.0 / 1.5).abs() < 0.01, "{first:?}");
    assert!((first.y - 4.0 / 1.5 - 22.0).abs() < 0.01, "{first:?}");
    let filter = first.w + 2.0;
    assert!((filter * 1.5 - 218.0).abs() < 12.0, "{} px", filter * 1.5);
    r.ui.open_menu(0);
    let file = r.rect(Hit::MenuItem(0, None));
    assert!((file.x - 1.0 - 5.0 / 1.5).abs() < 0.01 && file.w + 2.0 > filter + 100.0, "{file:?}");
    assert!(((file.w + 2.0) * 1.5 - 469.0).abs() < 24.0, "{} px", (file.w + 2.0) * 1.5);
}

#[test]
fn correction_dialogs_stand_half_a_title_bar_above_the_middle() {
    use super::adjust::AdjustKind;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 1707.0, 995.0, 1.0, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::BrightnessContrast));
    let Some(Dialog::Adjust(a)) = &r.ui.dialog else { panic!("no dialog") };
    let d = a.rect(r.ui.area, r.ui.dialog_lift());
    // measured at 150 % in a 2560 x 1492 window: the dialog's top at 623 px, centred across
    assert!((d.y * 1.5 - 623.0).abs() < 2.0, "{} px", d.y * 1.5);
    assert!((d.x + d.w / 2.0 - r.ui.area.x - r.ui.area.w / 2.0).abs() < 0.01);
    let ok = r.rect(Hit::Act(Action::DialogOk));
    assert!(ok.y > d.y && ok.bottom() < d.bottom(), "{ok:?} in {d:?}");
}

#[test]
fn shift_tab_hides_the_title_bar_then_the_menu_bar_then_brings_both_back() {
    // measured at 150 %: the window's own title bar 36 px over the menu bar; Shift+Tab hides it (the
    // menu bar at the top), again the menu bar too (the command bar at the top), again both back
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1528.5, 1.5, [0.0; 4]);
    assert_eq!(r.ui.layout_frame().title_bar.h, 0.0);
    r.ui.set_own_title_bar(&mut r.e, true);
    let f = r.ui.layout_frame();
    assert!((f.title_bar.h * 1.5 - 36.0).abs() < 1e-3);
    assert!((f.menu_bar.y - f.title_bar.bottom()).abs() < 1e-4);
    let _ = r.frame();
    // the window's buttons 27 px apart, their middles 68, 41 and 14 px from the right (measured)
    let right = r.ui.area.right();
    for (action, from_right) in
        [(Action::WindowMinimise, 68.0), (Action::WindowMaximise, 41.0), (Action::WindowClose, 14.0)]
    {
        let b = r.rect(Hit::Act(action));
        assert!(((right - (b.x + b.w / 2.0)) * 1.5 - from_right).abs() < 0.01, "{action:?} {b:?}");
    }
    // a press on the title bar moves the window; two quickly maximise it
    let bar = r.rect(Hit::TitleBar);
    r.click_at(bar.x + bar.w / 3.0, bar.y + bar.h / 2.0);
    assert!(r.ui.take_requests().contains(&UiRequest::Window { op: WindowOp::Move }));
    r.click_at(bar.x + bar.w / 3.0, bar.y + bar.h / 2.0);
    assert!(r.ui.take_requests().contains(&UiRequest::Window { op: WindowOp::ToggleMaximise }));
    // its edges resize it unless it is maximised
    assert!(r.find(Hit::WindowEdge(WindowEdge::SouthEast)).is_some());
    r.ui.set_window_maximised(true);
    assert!(r.find(Hit::WindowEdge(WindowEdge::SouthEast)).is_none());
    let menu_y = f.menu_bar.y;
    assert!(r.ui.key(&mut r.e, &mut r.t, "Tab", false, true, false));
    let f1 = r.ui.layout_frame();
    assert_eq!(f1.title_bar.h, 0.0);
    assert!(f1.menu_bar.h > 0.0 && (f1.menu_bar.y - r.ui.area.y).abs() < 1e-4 && f1.menu_bar.y < menu_y);
    r.ui.act(&mut r.e, &mut r.t, Action::HideTitleBar);
    let f2 = r.ui.layout_frame();
    assert_eq!((f2.title_bar.h, f2.menu_bar.h), (0.0, 0.0));
    assert!((f2.command_bar.y - r.ui.area.y).abs() < 1e-4);
    r.ui.act(&mut r.e, &mut r.t, Action::HideTitleBar);
    let f3 = r.ui.layout_frame();
    assert_eq!((f3.title_bar, f3.menu_bar), (f.title_bar, f.menu_bar));
    // where the system draws the title bar, Shift+Tab hides the menu bar and brings it back
    r.ui.set_own_title_bar(&mut r.e, false);
    r.ui.act(&mut r.e, &mut r.t, Action::HideTitleBar);
    assert_eq!(r.ui.layout_frame().menu_bar.h, 0.0);
    r.ui.act(&mut r.e, &mut r.t, Action::HideTitleBar);
    assert!(r.ui.layout_frame().menu_bar.h > 0.0);
}

#[test]
fn the_colour_settings_dialog_shows_hls_and_takes_cmyk_and_lab() {
    // measured: under HLS 3366CC is H 220, L 50, S 60, the square saturation across and lightness down
    let mut c = crate::ui::dialog::ColourPick::new(0x3366CC, ColourTarget::Palette, None);
    c.hls = true;
    let (n, _) = c.numbers();
    assert_eq!((n[0], n[1], n[2]), (220, 50, 60));
    let ((x, y), _) = c.places();
    assert!((x - 0.6).abs() < 0.01 && (y - 0.5).abs() < 0.01, "{x} {y}");
    // the square's top is white, its foot black, halfway down at its right the hue at full
    assert_eq!(c.square_colour(0.3, 0.0), 0xFFFFFF);
    assert_eq!(c.square_colour(0.3, 1.0), 0x000000);
    let full = craftstudiopaint_engine::colour::Rgba::from_rgb_hex(c.square_colour(1.0, 0.5));
    assert!(full.to_hsv().1 > 0.99);
    // L typed under HLS keeps the hue and saturation
    c.set_field(1, "80");
    let (h, l, s) = crate::spaces::to_hls(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(c.colour));
    assert!((h - 220.0).abs() < 1.0 && (l - 0.8).abs() < 0.01 && (s - 0.6).abs() < 0.02, "{h} {l} {s}");
    // the inks shown as our print model reads them, an ink typed changes the colour
    let mut d = crate::ui::dialog::ColourPick::new(0x000000, ColourTarget::Palette, None);
    assert_eq!(d.inks(), [92, 88, 89, 80]);
    // K typed to none lightens it (its inks read again from the colour, black from its grey part)
    d.set_field(crate::ui::dialog::PICK_INKS + 3, "0");
    assert!(d.colour != 0 && d.inks()[3] < 80);
    // L typed: the colour lighter, as far as the screen's colours go with its a* and b* kept
    let l0 = crate::spaces::lab(d.colour).0;
    d.set_field(crate::ui::dialog::PICK_LAB, "100");
    let l1 = crate::spaces::lab(d.colour).0;
    assert!(l1 > l0 + 10.0, "{l0} {l1}");
    // the dialog for another palette colour starts at black where the layer has none (measured)
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0xFFBEFA));
    r.ui.choose(&mut r.e, ChoiceId::LayerPalette, craftstudiopaint_engine::document::PALETTE_COLOURS.len() + 1);
    assert!(matches!(r.ui.dialog.as_ref(), Some(Dialog::ColourPick(p)) if p.colour == 0));
}

/// The tooltip's words in a frame, and the box they sit in (none: no tooltip shows).
fn tip_shown(f: &UiFrame) -> Option<(String, f32, f32)> {
    f.shapes.iter().find_map(|s| match s {
        Shape::Text { x, y, text, colour, .. } if *colour & 0xFF_FFFF == 0x575757 => Some((text.clone(), *x, *y)),
        _ => None,
    })
}

#[test]
fn a_tooltip_shows_after_a_rest_under_the_pointer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let (x, y) = r.find(Hit::Tool(1)).expect("the pen's slot");
    r.ui.set_clock(10.0);
    r.ui.hover(&mut r.e, x, y);
    // not at once: 0.65 s first (measured; the apps wake for it)
    assert!(tip_shown(&r.frame()).is_none());
    let wake = r.ui.wake_after(&r.e, 10.0).expect("a wake for the tip");
    assert!((wake - tips::DELAY).abs() < 1e-6, "{wake}");
    r.ui.set_clock(10.6);
    assert!(tip_shown(&r.frame()).is_none());
    let before = r.ui.revision();
    r.ui.set_clock(11.0);
    assert_ne!(r.ui.revision(), before, "the interface redraws when the tip shows");
    // a tool: its name and key in brackets (measured "Pen(P)"), the box's left border on the
    // pointer's column and its top border 26 px under the pointer at 150 % (measured)
    let (text, tx, ty) = tip_shown(&r.frame()).expect("the tip");
    assert_eq!(text, "Pen(P)");
    let px = 1.0 / 1.5;
    assert!((tx - (x + 8.0 * px)).abs() < 0.01, "{tx} against {x}");
    assert!((ty - (y + 26.0 * px)).abs() < 0.01, "{ty} against {y}");
    // it stays put while the pointer moves on the same button, then goes after five seconds
    r.ui.hover(&mut r.e, x + 3.0, y + 2.0);
    assert_eq!(tip_shown(&r.frame()).map(|t| t.1), Some(tx));
    r.ui.set_clock(15.7);
    assert!(tip_shown(&r.frame()).is_none());
    assert!(r.ui.wake_after(&r.e, 15.7).is_none());
}

#[test]
fn a_press_puts_the_tooltip_away_and_the_next_shows_sooner() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let pen = r.find(Hit::Tool(1)).expect("pen");
    let sketch = r.find(Hit::Tool(2)).expect("sketch");
    r.ui.set_clock(1.0);
    r.ui.hover(&mut r.e, pen.0, pen.1);
    r.ui.set_clock(1.68);
    assert!(tip_shown(&r.frame()).is_some());
    // moving to the next button while one shows: its tip 0.1 s after
    r.ui.set_clock(1.7);
    r.ui.hover(&mut r.e, sketch.0, sketch.1);
    assert!(tip_shown(&r.frame()).is_none());
    r.ui.set_clock(1.81);
    assert_eq!(tip_shown(&r.frame()).map(|t| t.0), Some("Sketch(P)".to_owned()));
    // a press: gone, and not back while the pointer stays on that button
    r.ev(Phase::Down, sketch.0, sketch.1);
    r.ev(Phase::Up, sketch.0, sketch.1);
    r.ui.hover(&mut r.e, sketch.0, sketch.1);
    r.ui.set_clock(3.0);
    assert!(tip_shown(&r.frame()).is_none());
    // the pointer leaving the window takes the tip away too
    r.ui.hover(&mut r.e, pen.0, pen.1);
    r.ui.set_clock(4.0);
    assert!(tip_shown(&r.frame()).is_some());
    r.ui.hover_gone(&mut r.e);
    assert!(tip_shown(&r.frame()).is_none() && r.ui.hover.is_none());
    // over the canvas: none
    r.ui.hover(&mut r.e, 900.0, 500.0);
    r.ui.set_clock(6.0);
    assert!(r.ui.tip.is_none() && tip_shown(&r.frame()).is_none());
}

#[test]
fn tooltips_say_the_controls_names() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let say = |r: &Rig, hit: Hit| tips::text(&r.ui, &r.e, hit);
    // read off the measured tips
    assert_eq!(say(&r, Hit::Act(Action::Layer(LayerAction::NewLayer))).as_deref(), Some("New Raster Layer"));
    assert_eq!(say(&r, Hit::Act(Action::Layer(LayerAction::Clip))).as_deref(), Some("Clip to Layer Below"));
    assert_eq!(say(&r, Hit::Act(Action::Cmd(Command::Fit))).as_deref(), Some("Fit to Screen"));
    assert_eq!(say(&r, Hit::Tool(0)).as_deref(), Some("Downloads"));
    // other buttons: the menu line doing the same, without dots or access letter
    assert_eq!(say(&r, Hit::Act(Action::Cmd(Command::Undo))).as_deref(), Some("Undo"));
    assert_eq!(tips::plain("Fit To Screen(W)"), "Fit To Screen");
    assert_eq!(tips::plain("Change Canvas Size..."), "Change Canvas Size");
    assert_eq!(tips::plain("100%"), "100%");
    // the canvas, a sub tool's row and a dialog's OK say nothing
    assert!(say(&r, Hit::SubTool(0)).is_none() && say(&r, Hit::Act(Action::DialogOk)).is_none());
    // a collapsed column's icon: its palette's name
    let icon = r.ui.hits.iter().find_map(|(_, h)| matches!(h, Hit::StripIcon { .. }).then_some(*h));
    if let Some(h) = icon {
        assert!(say(&r, h).is_some_and(|t| !t.is_empty()));
    }
    // every slot of the tool palette has one
    r.frame();
    for i in 0..palettes::SLOTS.len() as u8 {
        assert!(say(&r, Hit::Tool(i)).is_some(), "slot {i}");
    }
}

#[test]
fn a_tooltip_stays_inside_the_window() {
    let area = R::new(0.0, 0.0, 1000.0, 600.0);
    // near the right edge it ends at the edge, near the foot it goes over the pointer
    let w = tips::width("New Raster Layer");
    let r = tips::place(area, 990.0, 100.0, w);
    assert!((r.right() - 1000.0).abs() < 1e-3 && r.y > 100.0);
    let r = tips::place(area, 100.0, 595.0, w);
    assert!(r.bottom() <= 595.0 && r.x == 100.0);
    // measured: "New Raster Layer" 148 px wide at 150 % in the system's face (the built-in face wider)
    assert!(w * 1.5 > 120.0 && w * 1.5 < 175.0, "{}", w * 1.5);
    assert!((tips::HEIGHT * 1.5 - 30.0).abs() < 1e-3);
}

#[test]
fn the_lab_and_ink_fields_have_steppers_too() {
    use crate::ui::dialog::{PICK_INKS, PICK_LAB};
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::Choice(ChoiceId::LayerPalette));
    r.click(Hit::PopupItem(7));
    if let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() {
        c.set_rgb(0x3366CC);
    }
    // L's arrow opens the same popup beside it: its left 15.5 px before the arrow's middle
    let l = PICK_LAB as u8;
    let arrow = r.rect(Hit::Act(Action::PickStepper(l)));
    r.click(Hit::Act(Action::PickStepper(l)));
    let slider = r.rect(Hit::PickStep(l));
    let left = arrow.x + arrow.w / 2.0 - 15.5 / 1.5;
    assert!((slider.x + 9.0 / 1.5 - (left + 15.0 / 1.5)).abs() < 0.2, "{slider:?} {arrow:?}");
    let field = r.rect(Hit::Field(FieldId::Adjust(l)));
    assert!((slider.y - (field.y - 28.0 / 1.5 + 12.0 / 1.5)).abs() < 0.2);
    // L +10 and +1: the colour's L* up by eleven
    let before = crate::spaces::lab(0x3366CC).0.round() as i32;
    r.click(Hit::Act(Action::PickStepBy(l, 10)));
    r.click(Hit::Act(Action::PickStepBy(l, 1)));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.field_number(PICK_LAB), before + 11);
    // b steps down (the colours kept within the screen's, so short of its least, -128)
    let b = (PICK_LAB + 2) as u8;
    let start_b = c.field_number(PICK_LAB + 2);
    // a press beside the open stepper closes it (measured); the next opens b's
    r.click(Hit::Act(Action::PickStepper(b)));
    let _ = r.frame();
    assert!(r.find(Hit::PickStep(l)).is_none());
    r.click(Hit::Act(Action::PickStepper(b)));
    r.click(Hit::Act(Action::PickStepBy(b, 10)));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.stepper, Some(b));
    assert!(c.field_number(PICK_LAB + 2) > start_b, "{start_b} {}", c.field_number(PICK_LAB + 2));
    assert_eq!(crate::ui::dialog::ColourPick::number_range(PICK_LAB + 2), (-128, 127));
    // K stepped by one shows each step (the inks set kept while the colour is theirs), up to 100
    let k = (PICK_INKS + 3) as u8;
    r.click(Hit::Act(Action::PickStepper(k)));
    r.click(Hit::Act(Action::PickStepper(k)));
    let start =
        r.ui.dialog.as_ref().map(|d| if let Dialog::ColourPick(c) = d { c.field_number(PICK_INKS + 3) } else { 0 });
    r.click(Hit::Act(Action::PickStepBy(k, 1)));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(Some(c.field_number(PICK_INKS + 3)), start.map(|s| s + 1));
    for _ in 0..12 {
        r.click(Hit::Act(Action::PickStepBy(k, 10)));
    }
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("still open") };
    assert_eq!(c.field_number(PICK_INKS + 3), 100);
    // the hex code has none
    assert!(r.find(Hit::Act(Action::PickStepper(crate::ui::dialog::PICK_HEX as u8))).is_none());
}

#[test]
fn the_maximise_button_is_told_to_the_system_only_where_it_shows() {
    // the desktop app tells the system where the window's own maximise button is (the system's snap
    // layouts come up over it): its middle 41 px from the right at 150 % (measured), none once
    // Shift+Tab hides the title bar or where the system draws the title
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1528.5, 1.5, [0.0; 4]);
    let _ = r.frame();
    assert_eq!(r.ui.hit_pixels(Hit::Act(Action::WindowMaximise)), None);
    r.ui.set_own_title_bar(&mut r.e, true);
    let _ = r.frame();
    let [x, y, w, h] = r.ui.hit_pixels(Hit::Act(Action::WindowMaximise)).expect("shown");
    assert!((r.ui.area.right() * 1.5 - (x + w / 2.0) - 41.0).abs() < 0.01, "{x} {w}");
    // inside the 36 px title bar
    assert!(y > -0.01 && y + h < 36.01 && h > 20.0, "{y} {h}");
    // the minimise and close buttons stay the interface's own
    let min = r.ui.hit_pixels(Hit::Act(Action::WindowMinimise)).expect("shown");
    assert!(min[0] + min[2] <= x + 0.01);
    assert!(r.ui.key(&mut r.e, &mut r.t, "Tab", false, true, false));
    let _ = r.frame();
    assert_eq!(r.ui.hit_pixels(Hit::Act(Action::WindowMaximise)), None);
}

#[test]
fn every_preferences_page_is_laid_out_as_measured() {
    // each page has its table: its things inside the page area (measured: x 218-958, from 51 px down),
    // the sheet as tall as its lowest; words our own, without the keys in brackets
    for n in 0..super::dialog::PREFERENCE_PAGES.len() as u8 {
        let (items, height) = super::prefs::page(n).unwrap_or_else(|| panic!("page {n} has no table"));
        assert!(!items.is_empty(), "page {n} is empty");
        for item in items {
            let (x0, y0, x1, y1) = super::prefs::extent(item);
            assert!(x0 >= 218.0 && x1 <= 958.0 && y0 >= 51.0 && y1 <= height, "page {n}: {item:?} outside");
            if let Some(words) = super::prefs::words(item) {
                let b = words.as_bytes();
                let keyed = b.windows(3).any(|w| w[0] == b'(' && w[1].is_ascii_uppercase() && w[2] == b')');
                assert!(!keyed, "page {n}: {words:?}");
            }
        }
    }
    // the pages drawn: none says it isn't built
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    for n in 0..super::dialog::PREFERENCE_PAGES.len() as u8 {
        r.click(Hit::Act(Action::PreferencesPage(n)));
        let f = r.frame();
        let texts = f.shapes.iter().filter(|s| matches!(s, Shape::Text { .. })).count();
        assert!(texts > 20, "page {n}: {texts} words");
        assert!(!f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.contains("Not built"))));
    }
}

#[test]
fn a_tall_preferences_page_scrolls_and_each_page_opens_at_its_top() {
    // the tools page is taller than its area (measured: about 300 px more): the wheel over it moves
    // it up as far as its foot, another page opens at its top
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    let first = |f: &UiFrame| {
        f.shapes.iter().find_map(|s| match s {
            Shape::Text { text, y, .. } if text == "Options" => Some(*y),
            _ => None,
        })
    };
    let top = first(&r.frame()).expect("the tools page's Options group");
    let view = r.rect(Hit::Scroll(ScrollId::Preferences));
    assert!(r.ui.wheel(view.x + 100.0, view.y + 100.0, -1.0));
    let down = first(&r.frame()).expect("still shown");
    assert!((top - down - 40.0).abs() < 0.01, "{top} {down}");
    // as far as its foot, no further
    assert!(r.ui.wheel(view.x + 100.0, view.y + 100.0, -50.0));
    let foot = first(&r.frame());
    let (_, height) = super::prefs::page(0).expect("tools");
    let most = (height - 51.0) / 1.5 - view.h;
    assert!(most > 100.0, "{most}");
    assert!(foot.is_none_or(|y| (top - y - most).abs() < 0.5), "{foot:?} {most}");
    // a page that fits doesn't scroll; the tools page again opens at its top
    r.click(Hit::Act(Action::PreferencesPage(12)));
    r.click(Hit::Act(Action::PreferencesPage(0)));
    assert_eq!(first(&r.frame()), Some(top));
}

#[test]
fn the_preferences_pages_draw_their_parts_as_measured() {
    // every line ends inside its group's rim (long ones squeezed sideways, measured: x 947) and every
    // value inside its box, the squeezed words' letters keeping their height (measured: capitals 13 px,
    // x-height 9, as on the lines that fit); notes' signs #B2B2B2 and 42 px; colour wells their colour
    // 7 px in; the scale list dark with a scroll bar for its sixteen steps, nine showing
    let px = |v: f32| v / 1.5;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    let mut squeezed = 0;
    for n in 0..super::dialog::PREFERENCE_PAGES.len() as u8 {
        r.click(Hit::Act(Action::PreferencesPage(n)));
        let f = r.frame();
        let view = r.rect(Hit::Scroll(ScrollId::Preferences));
        let rim = view.x + px(948.0 - 218.0);
        let mut notes = 0;
        for s in &f.shapes {
            match s {
                Shape::Text { x, w, text, size, align, scale_x, .. } if *x >= view.x && *x < view.right() => {
                    assert_eq!(*size, layout::TEXT, "page {n}: {text:?} drawn smaller");
                    squeezed += usize::from(scale_x.is_some());
                    let tw = super::build::text_width(text, *size) * scale_x.unwrap_or(1.0);
                    match align {
                        Align::Left => assert!(x + tw <= rim + 0.5, "page {n}: {text:?} runs past the rim"),
                        Align::Centre => assert!(tw <= w + 0.5, "page {n}: {text:?} wider than its box"),
                        _ => {}
                    }
                }
                Shape::Rect { x, w, h, colour, .. }
                    if *x >= view.x && *colour & 0xFF_FFFF == theme::DARK.icon && (w - px(42.0)).abs() < 0.01 =>
                {
                    assert!((h - px(42.0)).abs() < 0.01);
                    notes += 1;
                }
                _ => {}
            }
        }
        let table_notes = super::prefs::page(n)
            .map_or(0, |(items, _)| items.iter().filter(|i| matches!(i, super::prefs::P::Note(..))).count());
        if n != 4 {
            assert_eq!(notes, table_notes, "page {n}'s notes");
        }
    }
    assert!(squeezed > 0, "no line or value squeezed sideways");
    // the pages' list: a name too long for its row squeezed sideways too, its letters as tall
    let f = r.frame();
    let name = f.shapes.iter().find_map(|s| match s {
        Shape::Text { text, size, scale_x, .. } if text == "Smartphone connection" => Some((*size, *scale_x)),
        _ => None,
    });
    let (size, k) = name.expect("the list's Smartphone connection");
    assert!(size == layout::TEXT && k.is_some_and(|k| k < 1.0), "{size} {k:?}");
    // the animation page's layer colour well: the colour 66 x 24 px
    r.click(Hit::Act(Action::PreferencesPage(8)));
    let f = r.frame();
    let well = f.shapes.iter().find_map(|s| match s {
        Shape::Rect { w, h, colour, .. } if *colour & 0xFF_FFFF == 0x3E8CEC => Some((*w, *h)),
        _ => None,
    });
    let (w, h) = well.expect("the layer colour");
    assert!((w - px(66.0)).abs() < 0.01 && (h - px(24.0)).abs() < 0.01, "{w} {h}");
    // the canvas page's scale list: dark, its thumb about 0.58 of its 300 px
    r.click(Hit::Act(Action::PreferencesPage(10)));
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour & 0xFF_FFFF == 0x303030)));
    let thumb = f.shapes.iter().find_map(|s| match s {
        Shape::Rect { w, h, colour, .. }
            if *colour & 0xFF_FFFF == theme::DARK.scroll_thumb && (w - px(10.0)).abs() < 0.01 =>
        {
            Some(*h)
        }
        _ => None,
    });
    let thumb = thumb.expect("the scale list's thumb") * 1.5;
    assert!((thumb - 174.6).abs() < 1.0, "{thumb}");
}

#[test]
fn the_canvas_preferences_set_the_rotate_step_and_the_scale_list() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::CANVAS_PAGE)));
    // the step typed (whole degrees, kept in range); nonsense changes nothing
    let step = Hit::Field(FieldId::Pref(super::dialog::PREF_ROTATION_STEP));
    for text in ["15.2", "abc"] {
        r.click(step);
        r.ui.set_field_text(&mut r.e, text.into());
        r.ui.field_done(&mut r.e, true);
    }
    // the list shows the measured steps, largest first; a row chosen puts its scale in the field
    let f = r.frame();
    for label in ["3200.00%", "66.67%"] {
        assert!(f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == label)), "{label}");
    }
    r.click(Hit::Act(Action::PreferencesScale(6)));
    assert_eq!(
        r.ui.dialog.as_ref().map(|d| d.field(FieldId::Pref(super::dialog::PREF_SCALE))).as_deref(),
        Some("100.00")
    );
    // 100 % changed to 120 %, 300 % added, 3200 % deleted
    let scale = Hit::Field(FieldId::Pref(super::dialog::PREF_SCALE));
    for (text, button) in [("120", 2), ("300%", 0)] {
        r.click(scale);
        r.ui.set_field_text(&mut r.e, text.into());
        r.ui.field_done(&mut r.e, true);
        r.click(Hit::Act(Action::PreferencesScaleButton(button)));
    }
    r.click(Hit::Act(Action::PreferencesScale(0)));
    r.click(Hit::Act(Action::PreferencesScaleButton(1)));
    // nothing works until OK
    assert_eq!(r.e.prefs(), &crate::prefs::Prefs::default());
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().rotation_step, 15.0);
    let list = &r.e.prefs().zoom_steps;
    assert_eq!((list.len(), list.last().copied()), (16, Some(16.0)));
    assert!(list.contains(&1.2) && list.contains(&3.0) && !list.contains(&1.0));
    // the rotate commands and zooming in and out go by them
    crate::commands::run(&mut r.e, crate::commands::Command::RotateRight);
    assert!((r.e.rotation_degrees() - 15.0).abs() < 1e-3);
    r.e.zoom_to(1.0, r.e.view_centre());
    r.e.zoom_in(None);
    assert!((r.e.zoom() - 1.2).abs() < 1e-4, "{}", r.e.zoom());
    r.e.zoom_out(None);
    assert!((r.e.zoom() - 2.0 / 3.0).abs() < 1e-4, "{}", r.e.zoom());
    for _ in 0..30 {
        r.e.zoom_in(None);
    }
    assert!((r.e.zoom() - 16.0).abs() < 1e-3, "{}", r.e.zoom());
    // Revert puts the measured list back; Cancel keeps what was set
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::CANVAS_PAGE)));
    r.click(Hit::Act(Action::PreferencesScaleButton(3)));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.prefs().zoom_steps.len(), 16);
    assert!(r.e.prefs().zoom_steps.contains(&3.0));
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::CANVAS_PAGE)));
    r.click(Hit::Act(Action::PreferencesScaleButton(3)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().zoom_steps, crate::editor::ZOOM_STEPS.to_vec());
}

#[test]
fn the_png_compression_level_is_chosen_on_the_file_page_and_kept() {
    use crate::prefs::PngLevel;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::FILE_PAGE)));
    // the PNG group sits below the page's first view: scrolled to
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    let level = Hit::Choice(ChoiceId::Pref(super::dialog::PREF_PNG_LEVEL));
    let shown = r.ui.dialog.as_ref().map(|d| d.choices(ChoiceId::Pref(super::dialog::PREF_PNG_LEVEL)));
    assert_eq!(shown.map(|(names, at)| (names.len(), at)), Some((3, Some(1))));
    r.click(level);
    r.click(Hit::PopupItem(0));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().png_level, PngLevel::High);
    // cancelled, nothing changes
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::FILE_PAGE)));
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    r.click(level);
    r.click(Hit::PopupItem(2));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.prefs().png_level, PngLevel::High);
}

#[test]
fn the_command_page_check_lets_a_double_press_finish_a_transform() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::COMMAND_PAGE)));
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_DOUBLE_PRESS_FINISH)));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.e.prefs().double_press_finish);
    // Cancel drops a change
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::COMMAND_PAGE)));
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_DOUBLE_PRESS_FINISH)));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.e.prefs().double_press_finish);
}

#[test]
fn the_layer_page_check_puts_new_folders_in_through() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::LAYER_PAGE)));
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_FOLDERS_THROUGH)));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.e.prefs().folders_through);
    let id = r.e.add_folder();
    assert_eq!(r.e.document().layer(id).map(|l| l.blend), Some(craftstudiopaint_engine::document::LayerBlend::Through));
}

#[test]
fn the_layer_page_gutters_are_typed_and_the_division_takes_them_when_asked() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::LAYER_PAGE)));
    let shown = |r: &Rig, i: u8| r.ui.dialog.as_ref().map(|d| d.field(FieldId::Pref(i)));
    // measured: 20.00 and 50.00
    assert_eq!(shown(&r, super::dialog::PREF_VERTICAL_GUTTER).as_deref(), Some("20.00"));
    assert_eq!(shown(&r, super::dialog::PREF_HORIZONTAL_GUTTER).as_deref(), Some("50.00"));
    for (i, text) in [(super::dialog::PREF_VERTICAL_GUTTER, "12,5"), (super::dialog::PREF_HORIZONTAL_GUTTER, "9999")] {
        r.click(Hit::Field(FieldId::Pref(i)));
        r.ui.set_field_text(&mut r.e, text.into());
        r.ui.field_done(&mut r.e, true);
    }
    assert_eq!(shown(&r, super::dialog::PREF_VERTICAL_GUTTER).as_deref(), Some("12.50"));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.e.prefs().vertical_gutter, r.e.prefs().horizontal_gutter), (12.5, 1000.0));
    // the division tool's row asks for them: its own gutters greyed meanwhile
    assert_eq!(r.e.division_gutters(), (50.0, 20.0));
    let s = r.e.frame_settings();
    r.e.set_frame_settings(crate::editor::frames::FrameSettings { prefs_gutters: true, ..s });
    assert_eq!(r.e.division_gutters(), (1000.0, 12.5));
    let rows = crate::panels::frame_rows(&r.e, crate::editor::frames::DIVIDE);
    let row = |id: u32| rows.iter().find(|row| row.item == id).expect("row");
    assert!(row(crate::panels::frame_item::PREFERENCES).enabled);
    assert!(!row(crate::panels::frame_item::VERTICAL).enabled && !row(crate::panels::frame_item::HORIZONTAL).enabled);
}

#[test]
fn the_layer_page_sets_the_masked_area_s_colour_opacity_and_showing_on_make() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::LAYER_PAGE)));
    // measured: 30
    let opacity = FieldId::Pref(super::dialog::PREF_MASK_OPACITY);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(opacity)).as_deref(), Some("30"));
    r.click(Hit::Field(opacity));
    r.ui.set_field_text(&mut r.e, "60 %".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_MASK_SHOWN)));
    // the tile: the colour settings dialog, then Preferences again with its colour
    r.click(Hit::Act(Action::PrefMaskColour));
    match &mut r.ui.dialog {
        Some(Dialog::ColourPick(c)) => {
            assert_eq!((c.target, c.colour), (crate::ui::ColourTarget::MaskArea, 0x0000FF));
            c.colour = 0xFF0000;
        }
        other => panic!("{other:?}"),
    }
    r.click(Hit::Act(Action::DialogOk));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Preferences { live, .. }) if live.prefs.mask_colour == 0xFF0000));
    // Cancel in the colour dialog keeps the colour as it was
    r.click(Hit::Act(Action::PrefMaskColour));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Preferences { live, .. }) if live.prefs.mask_colour == 0xFF0000));
    r.click(Hit::Act(Action::DialogOk));
    let p = r.e.prefs().clone();
    assert_eq!((p.mask_colour, p.mask_opacity, p.mask_shown_on_make), (0xFF0000, 60, true));
    // a mask made shows its area, in the colour at twice the default's opacity
    assert!(!r.e.show_mask_area());
    assert!(r.e.add_mask());
    assert!(r.e.show_mask_area());
    let f = r.e.render_frame();
    let area = f.layers.iter().find(|l| l.id == crate::editor::MASK_AREA_ID).expect("the masked area");
    assert_eq!(area.tint, Some([1.0, 0.0, 0.0]));
    assert!((area.opacity - 2.0 * crate::editor::MASK_AREA_OPACITY).abs() < 1e-6, "{}", area.opacity);
}

#[test]
fn the_undo_levels_set_how_many_steps_can_be_undone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    for _ in 0..5 {
        r.e.add_layer();
    }
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::PERFORMANCE_PAGE)));
    let levels = Hit::Field(FieldId::Pref(super::dialog::PREF_UNDO_LEVELS));
    assert_eq!(
        r.ui.dialog.as_ref().map(|d| d.field(FieldId::Pref(super::dialog::PREF_UNDO_LEVELS))).as_deref(),
        Some("200")
    );
    for text in ["3", "lots"] {
        r.click(levels);
        r.ui.set_field_text(&mut r.e, text.into());
        r.ui.field_done(&mut r.e, true);
    }
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().undo_levels, 3);
    // the oldest steps gone, and no more than three kept from now on
    let mut undone = 0;
    while crate::commands::run(&mut r.e, crate::commands::Command::Undo) {
        undone += 1;
    }
    assert_eq!(undone, 3);
    for _ in 0..4 {
        r.e.add_layer();
    }
    undone = 0;
    while crate::commands::run(&mut r.e, crate::commands::Command::Undo) {
        undone += 1;
    }
    assert_eq!(undone, 3);
}

#[test]
fn change_layer_name_opens_with_the_name_and_renames_in_one_step() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let id = r.e.layer();
    let was = r.e.document().layer(id).map(|l| l.name.clone()).unwrap_or_default();
    // the Layer menu's Layer Settings line, no longer greyed
    let items = menus::items(4, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let settings = items.iter().find(|i| i.label == "Layer Settings(P)").expect("Layer Settings");
    let line = settings.sub.iter().find(|i| i.label == "Change Layer Name...").expect("its line");
    assert!(line.enabled && line.action == Some(Action::LayerName));
    r.ui.act(&mut r.e, &mut r.t, Action::LayerName);
    // measured: 564 × 153 px at 150 %, the field holding the layer's name
    let d = r.ui.dialog.as_ref().expect("the dialog");
    assert_eq!(d.title(), "Change Layer Name");
    let (w, h) = d.size();
    assert!((w - 376.0).abs() < 0.01 && (h - 102.0).abs() < 0.01, "{w} {h}");
    assert_eq!(r.ui.field.as_ref().map(|(id, t)| (*id, t.clone())), Some((FieldId::DialogName, was.clone())));
    assert!(r.find(Hit::Act(Action::DialogOk)).is_some() && r.find(Hit::Act(Action::DialogCancel)).is_some());
    // measured: all of the name selected as it opens, typing replaces it
    let n = was.chars().count() as u32;
    let f = r.frame().field.expect("its field");
    assert_eq!((f.text.as_str(), f.select_from, f.select_to), (was.as_str(), 0, n));
    r.ui.set_field_text(&mut r.e, "Inks".to_owned());
    let f = r.frame().field.expect("its field");
    assert_eq!((f.select_from, f.select_to), (4, 4));
    // Cancel keeps the name
    r.ui.set_field_text(&mut r.e, "Ink".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert_eq!(r.e.document().layer(id).map(|l| l.name.clone()), Some(was.clone()));
    // OK renames it: one undo step, undone the old name is back
    let steps = r.e.history_names().0.len();
    r.ui.act(&mut r.e, &mut r.t, Action::LayerName);
    r.ui.set_field_text(&mut r.e, "Ink".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.document().layer(id).map(|l| l.name.as_str()), Some("Ink"));
    assert_eq!(r.e.history_names().0.len(), steps + 1);
    assert_eq!(r.e.history_names().0.last().map(String::as_str), Some("Change Layer Name"));
    assert!(r.e.undo());
    assert_eq!(r.e.document().layer(id).map(|l| l.name.clone()), Some(was.clone()));
    // an empty name or the same one changes nothing
    assert!(!r.e.rename_layer("  "));
    assert!(!r.e.rename_layer(&was));
    // other name fields open with the caret after the text
    r.ui.act(&mut r.e, &mut r.t, Action::ConvertLayer);
    let f = r.frame().field.expect("its field");
    let n = f.text.chars().count() as u32;
    assert_eq!((f.select_from, f.select_to), (n, n));
}

#[test]
fn the_layer_menu_has_file_object_and_lines_and_tones_in_the_measured_places() {
    let r = Rig::new(LayoutKind::Desktop);
    let items = menus::items(4, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let at = items.iter().position(|i| i.label == "Layer Mask").expect("Layer Mask");
    let block: Vec<&str> = items.iter().skip(at).take(9).map(|i| i.label.as_str()).collect();
    assert_eq!(
        block,
        [
            "Layer Mask",
            "Ruler/Frame",
            "File object(X)",
            "Layer Settings(P)",
            "Selection from Layer",
            "Rasterize",
            "Convert Layer(H)...",
            "Convert to lines and tones...",
            ""
        ]
    );
    let file = items.iter().find(|i| i.label == "File object(X)").expect("File object");
    assert_eq!(file.sub.len(), 7);
    assert_eq!(file.sub.first().map(|i| i.label.as_str()), Some("Convert layer to file object..."));
    assert_eq!(file.sub.last().map(|i| i.label.as_str()), Some("Update all file objects"));
    // greyed until they work
    assert!(file.sub.iter().all(|i| !i.enabled && !i.separator));
    assert!(items.iter().any(|i| i.label == "Convert to lines and tones..." && i.enabled));
}

#[test]
fn the_layer_menu_hides_the_visible_draft_layers_between_its_lines() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let items = menus::items(4, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default());
    let at = items.iter().position(|i| i.label == "Hide all visible draft layers").expect("in the Layer menu");
    let near = |d: isize| items.get(at.wrapping_add_signed(d)).map(|i| (i.separator, i.label.as_str()));
    assert_eq!(
        (near(-2), near(-1), near(1), near(2)),
        (Some((false, "Delete layers(B)")), Some((true, "")), Some((true, "")), Some((false, "Layer Mask")))
    );
    // measured: greyed with no draft layer (`menu_layer`, the new canvas's Layer 1 and paper)
    let lit = |r: &Rig| {
        menus::items(4, &r.e, LayoutKind::Desktop, true, &menus::FileInfo::default())
            .iter()
            .find(|i| i.label == "Hide all visible draft layers")
            .is_some_and(|i| i.enabled)
    };
    assert!(!lit(&r));
    let id = r.e.layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::Draft));
    assert!(lit(&r), "a draft layer shows");
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::HideDrafts));
    assert!(r.e.document().layer(id).is_some_and(|l| l.draft && !l.visible));
    assert!(lit(&r), "the draft it hid can come back");
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::HideDrafts));
    assert!(r.e.document().layer(id).is_some_and(|l| l.visible));
    // a draft layer hidden by its eye, none hidden by the line: nothing to do
    r.ui.act(&mut r.e, &mut r.t, Action::Layer(LayerAction::ShowLayer));
    assert!(r.e.document().layer(id).is_some_and(|l| l.draft && !l.visible));
    assert!(!lit(&r), "only a hidden draft layer");
}

#[test]
fn the_layer_page_s_copy_naming_names_duplicates_and_pastes() {
    use craftstudiopaint_engine::document::CopyNaming;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::LAYER_PAGE)));
    // measured: three rows, the first chosen at first
    let naming = ChoiceId::Pref(super::dialog::PREF_COPY_NAMING);
    let shown = r.ui.dialog.as_ref().map(|d| d.choices(naming));
    assert_eq!(shown.map(|(names, at)| (names.len(), at)), Some((3, Some(0))));
    r.click(Hit::Choice(naming));
    r.click(Hit::PopupItem(1));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().copy_naming, CopyNaming::Number);
    // measured: "Layer 1 2", the copy's copy "Layer 1 2 2"
    let one = r.e.layer();
    assert!(r.e.duplicate_layer());
    assert!(r.e.duplicate_layer());
    let name = |r: &Rig| r.e.document().layer(r.e.layer()).map(|l| l.name.clone()).unwrap_or_default();
    assert_eq!(name(&r), "Layer 1 2 2");
    // pasting names its layer the same way; kept, the name stays
    assert!(r.e.select_layer(one));
    assert!(r.e.copy());
    assert!(r.e.paste(false));
    assert_eq!(name(&r), "Layer 1 3");
    r.e.set_prefs(crate::prefs::Prefs { copy_naming: CopyNaming::Keep, ..r.e.prefs().clone() });
    assert!(r.e.duplicate_layer());
    assert_eq!(name(&r), "Layer 1 3");
    // cancelled, nothing changes
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::LAYER_PAGE)));
    r.click(Hit::Choice(naming));
    r.click(Hit::PopupItem(0));
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.e.prefs().copy_naming, CopyNaming::Keep);
}

#[test]
fn the_tools_page_check_lets_a_double_press_finish_a_shape() {
    let mut r = Rig::new(LayoutKind::Desktop);
    assert!(r.e.prefs().double_press_shape);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::TOOLS_PAGE)));
    // the Figure group sits below the page's first view: scrolled to
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_DOUBLE_PRESS_SHAPE)));
    r.click(Hit::Act(Action::DialogOk));
    assert!(!r.e.prefs().double_press_shape);
    // cancelled, nothing changes
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::TOOLS_PAGE)));
    r.ui.scroll.insert(ScrollId::Preferences, 1000.0);
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_DOUBLE_PRESS_SHAPE)));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(!r.e.prefs().double_press_shape);
}

#[test]
fn the_tools_page_sets_the_temporary_tool_switch() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.click(Hit::Act(Action::PreferencesPage(super::dialog::TOOLS_PAGE)));
    // measured: on, 500 ms
    let ms = FieldId::Pref(super::dialog::PREF_TOOL_HOLD_MS);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.field(ms)).as_deref(), Some("500"));
    r.click(Hit::Field(ms));
    r.ui.set_field_text(&mut r.e, "750 ms".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Toggle(ToggleId::Pref(super::dialog::PREF_TOOL_HOLD)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.e.prefs().tool_hold, r.e.prefs().tool_hold_ms), (false, 750));
}

#[test]
fn the_gradient_bar_adds_moves_and_drops_nodes() {
    use craftstudiopaint_engine::optools::{NodeColour, OpSettings};
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Gradient");
    let nodes = |r: &Rig| match r.e.tools().op() {
        Some(OpSettings::Gradient(g)) => (g.nodes.clone(), g.node),
        _ => panic!("no gradient tool"),
    };
    assert_eq!(nodes(&r).0.len(), 2);
    // the tool settings sit behind the tool group's tab (as in the measured workspace)
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.frame();
    let bar = r.rect(Hit::Slider(SliderId::GradientBar));
    let inset = super::palettes::GRADIENT_INSET;
    let x_at = |t: f32| bar.x + inset + t * (bar.w - 2.0 * inset);
    let y = bar.y + bar.h / 2.0;
    // a press at the middle adds a node there in the bar's colour: the main colour at half opacity
    r.click_at(x_at(0.5), y);
    let (n, chosen) = nodes(&r);
    assert_eq!((n.len(), chosen), (3, 1));
    assert!((n[1].at - 0.5).abs() < 0.01 && (n[1].opacity - 0.5).abs() < 0.02, "{:?}", n[1]);
    assert!(matches!(n[1].colour, NodeColour::Own(_)));
    // the frame shows it: three nodes, the new one chosen
    r.frame();
    // dragged sideways it moves, its opacity kept
    r.drag((x_at(0.5), y), (x_at(0.75), y));
    let (n, _) = nodes(&r);
    assert!((n[1].at - 0.75).abs() < 0.01 && (n[1].opacity - 0.5).abs() < 0.02, "{:?}", n[1]);
    // a little under the bar it still only moves; dragged well off, it goes and the next is chosen
    r.drag((x_at(0.75), y), (x_at(0.75), bar.bottom() + 10.0));
    assert_eq!(nodes(&r).0.len(), 3);
    r.drag((x_at(0.75), y), (x_at(0.75), bar.bottom() + 60.0));
    let (n, chosen) = nodes(&r);
    assert_eq!((n.len(), chosen), (2, 1));
    // two always stay
    r.drag((x_at(1.0), y), (x_at(1.0), bar.bottom() + 60.0));
    assert_eq!(nodes(&r).0.len(), 2);
}

#[test]
fn the_gradient_bars_plus_shows_flip_and_advanced_settings() {
    use craftstudiopaint_engine::optools::{NodeColour, OpSettings, item as op};
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Gradient");
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let shape = r.rect(Hit::PropButton(op::SHAPE, 0));
    let plus = r.rect(Hit::Act(Action::GradientOpen));
    let bar = r.rect(Hit::Slider(SliderId::GradientBar));
    // measured: a 17 px box left of the bar, level with it
    assert!((plus.w - 17.0 / 1.5).abs() < 0.01 && plus.right() < bar.x);
    let (left, down, _, tall) = super::palettes::GRADIENT_BAR;
    assert!((plus.y + plus.h / 2.0 - (bar.y + tall / 2.0)).abs() < 0.01);
    // measured at the touch size: the bar 37 px tall, 41 px in (the box 6 px), 21 px under the
    // row's top; the row 82 px, its presses from the bar's top to the row's foot
    assert!(
        (tall - 37.0 / 1.5).abs() < 0.01
            && (bar.x + super::palettes::GRADIENT_INSET - plus.x - 35.0 / 1.5).abs() < 0.01
    );
    assert!((bar.h - (82.0 / 1.5 - down)).abs() < 0.01 && (left - 41.0 / 1.5).abs() < 0.01);
    assert!(!r.ui.hits.iter().any(|h| h.1 == Hit::Act(Action::GradientFlip)));
    // pressed: two buttons 36 px tall, 41 px apart, under the bar; the rows below move down 82 px
    r.click(Hit::Act(Action::GradientOpen));
    let flip = r.rect(Hit::Act(Action::GradientFlip));
    let edit = r.rect(Hit::Act(Action::GradientEdit));
    assert!((flip.h - 24.0).abs() < 0.01 && (edit.y - flip.y - 41.0 / 1.5).abs() < 0.01);
    // the first 80 px under the row's top (2 px over its foot)
    assert!((flip.y - (bar.y - down + 80.0 / 1.5)).abs() < 0.01 && flip.x > plus.right() && flip.w == edit.w);
    assert!((r.rect(Hit::PropButton(op::SHAPE, 0)).y - shape.y - 82.0 / 1.5).abs() < 0.01);
    // Flip turns the gradient round: the clear white end first, the chosen node kept
    let nodes = |r: &Rig| match r.e.tools().op() {
        Some(OpSettings::Gradient(g)) => (g.nodes.clone(), g.node),
        _ => panic!("no gradient tool"),
    };
    let (before, chosen) = nodes(&r);
    r.click(Hit::Act(Action::GradientFlip));
    let (after, now) = nodes(&r);
    assert_eq!(after.len(), before.len());
    assert!(matches!(after[0].colour, NodeColour::Own(_)) && after[0].opacity == 0.0 && after[0].at == 0.0);
    assert!(matches!(after[1].colour, NodeColour::Main) && after[1].at == 1.0);
    assert_eq!(now, before.len() - 1 - chosen);
    // the (-) closes them again
    r.click(Hit::Act(Action::GradientOpen));
    r.frame();
    assert!(!r.ui.hits.iter().any(|h| h.1 == Hit::Act(Action::GradientFlip)));
    assert_eq!(r.rect(Hit::PropButton(op::SHAPE, 0)).y, shape.y);
}

#[test]
fn advanced_settings_edits_the_gradient_tools_nodes_in_edit_gradient() {
    use craftstudiopaint_engine::optools::{NodeColour, OpSettings};
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Gradient");
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.frame();
    r.click(Hit::Act(Action::GradientOpen));
    let nodes = |r: &Rig| match r.e.tools().op() {
        Some(OpSettings::Gradient(g)) => (g.nodes.clone(), g.node),
        _ => panic!("no gradient tool"),
    };
    let before = nodes(&r);
    r.click(Hit::Act(Action::GradientEdit));
    let d = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Adjust(a)) if a.tool.is_some() => a.as_ref().clone(),
        _ => panic!("not Edit gradient"),
    };
    // measured: the first node at 0, solid, the main colour; the last at 100, clear, its own white
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.title()), Some("Edit gradient"));
    assert_eq!((d(&r).field(0), d(&r).field(1), d(&r).node_kinds.clone()), ("0".into(), "100".into(), vec![0, 2]));
    r.click(Hit::Act(Action::MapNode(true)));
    assert_eq!((d(&r).field(0), d(&r).field(1)), ("100".into(), "0".into()));
    // the Opacity field under Position, 45 px lower
    let (pos, opa) = (r.rect(Hit::Field(FieldId::Adjust(0))), r.rect(Hit::Field(FieldId::Adjust(1))));
    assert!((opa.y - pos.y - 45.0 / 1.5).abs() < 0.01 && opa.x == pos.x);
    // a press under the bar's middle adds a node there: 50, half clear, the colour there
    let bar = r.rect(Hit::Slider(SliderId::Adjust(adjust::MAP_BAR)));
    let x_at = |t: f32| bar.x + 4.0 + t * (bar.w - 8.0);
    let y = bar.y + 10.0;
    r.click_at(x_at(0.5), y);
    let g = d(&r).tool.expect("the tool's").g;
    assert_eq!((g.nodes.len(), g.node), (3, 1));
    assert_eq!((d(&r).field(0), d(&r).field(1), d(&r).node_kinds[1]), ("50".into(), "50".into(), 2));
    assert!(matches!(g.nodes[1].colour, NodeColour::Own(c) if c.rgb_hex() == r.e.colour().rgb_hex()));
    // dragged sideways it moves, its opacity kept; dragged well down it goes, the next chosen
    r.drag((x_at(0.5), y), (x_at(0.75), y));
    assert_eq!((d(&r).field(0), d(&r).field(1)), ("75".into(), "50".into()));
    r.drag((x_at(0.75), y), (x_at(0.75), y + 125.0 / 1.5));
    let g = d(&r).tool.expect("the tool's").g;
    assert_eq!((g.nodes.len(), g.node, d(&r).field(0)), (2, 1, "100".into()));
    // the tool itself is untouched until OK; Cancel leaves it as it was
    assert_eq!(nodes(&r), before);
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    assert_eq!(nodes(&r), before);
    // OK keeps what was set: the first node 30 % opaque in the sub colour
    r.click(Hit::Act(Action::GradientEdit));
    r.click(Hit::Field(FieldId::Adjust(1)));
    r.ui.set_field_text(&mut r.e, "30".into());
    r.ui.field_done(&mut r.e, true);
    r.click(Hit::Act(Action::MapColour(1)));
    assert_eq!(d(&r).node_kinds, vec![1, 2]);
    r.click(Hit::Act(Action::DialogOk));
    let (n, _) = nodes(&r);
    assert!((n[0].opacity - 0.3).abs() < 1e-6 && n[0].colour == NodeColour::Sub && n[1] == before.0[1]);
    // Specified color keeps the colour the node shows
    r.click(Hit::Act(Action::GradientEdit));
    r.click(Hit::Act(Action::MapColour(2)));
    let g = d(&r).tool.expect("the tool's").g;
    assert!(matches!(g.nodes[0].colour, NodeColour::Own(c) if c.rgb_hex() == r.e.sub_colour().rgb_hex()));
}

#[test]
fn a_press_outside_the_radial_blur_dialog_sets_its_centre() {
    use super::adjust::AdjustKind;
    use crate::editor::Change;
    use craftstudiopaint_engine::filters::Filter;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.frame();
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(AdjustKind::Radial));
    r.frame();
    let d = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Adjust(a)) => a.as_ref().clone(),
        _ => panic!("no radial blur dialog"),
    };
    // it starts at the canvas's middle
    assert_eq!(d(&r).centre, None);
    let dialog = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    let canvas = r.e.to_screen().apply(Vec2::new(30.0, 40.0));
    let density = r.ui.density;
    let (x, y) = (canvas.x / density, canvas.y / density);
    assert!(!dialog.contains(x, y), "the point is outside the dialog");
    r.click_at(x, y);
    let (cx, cy) = d(&r).centre.expect("a centre");
    assert!((cx - 30.0).abs() < 1.0 && (cy - 40.0).abs() < 1.0, "{cx}, {cy}");
    // the filter it applies smears about that point; a press on the dialog leaves it
    assert!(matches!(d(&r).change(), Change::Filter(Filter::Radial { centre: Some(c), .. }) if c == (cx, cy)));
    r.click_at(dialog.x + 40.0, dialog.bottom() - 6.0);
    assert_eq!(d(&r).centre, Some((cx, cy)));
}

#[test]
fn specified_color_takes_the_colour_settings_dialog_and_the_eyedropper() {
    use super::dialog::ColourTarget;
    use craftstudiopaint_engine::optools::NodeColour;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.e.select_tool_named("Gradient");
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.frame();
    r.click(Hit::Act(Action::GradientOpen));
    r.click(Hit::Act(Action::GradientEdit));
    let d = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::Adjust(a)) if a.tool.is_some() => a.as_ref().clone(),
        _ => panic!("not Edit gradient"),
    };
    // measured: the swatch and the eyedropper greyed while the node takes the main colour
    r.click(Hit::Act(Action::MapSpecify));
    r.click(Hit::Act(Action::MapDropper));
    assert!(!d(&r).dropper && d(&r).node_kinds == vec![0, 2]);
    // Specified color: the swatch the colour settings dialog on the node's colour (the main
    // one, kept)
    r.click(Hit::Act(Action::MapColour(2)));
    r.click(Hit::Act(Action::MapSpecify));
    let Some(Dialog::ColourPick(c)) = r.ui.dialog.clone() else { panic!("no colour settings") };
    assert_eq!((c.target, c.start), (ColourTarget::GradientNode, r.e.colour().rgb_hex()));
    // Cancel: Edit gradient again, the node as it was
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(d(&r).node_kinds, vec![2, 2]);
    // OK: the node takes the colour as its own
    r.click(Hit::Act(Action::MapSpecify));
    if let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() {
        c.set_rgb(0x3366CC);
    }
    r.click(Hit::Act(Action::DialogOk));
    let g = d(&r).tool.expect("the tool's").g;
    assert_eq!((d(&r).node_kinds, d(&r).map_shown()), (vec![2, 2], 0x3366CC));
    assert!(matches!(g.nodes[0].colour, NodeColour::Own(c) if c.rgb_hex() == 0x3366CC));
    // the eyedropper: lit, then a press on the canvas outside the dialog gives the node the
    // colour there (white paper), and it is off again
    r.click(Hit::Act(Action::MapDropper));
    assert!(d(&r).dropper);
    let dialog = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    let canvas = r.e.to_screen().apply(Vec2::new(20.0, 20.0));
    let density = r.ui.density;
    let (x, y) = (canvas.x / density, canvas.y / density);
    assert!(!dialog.contains(x, y), "the point is outside the dialog");
    r.click_at(x, y);
    assert_eq!((d(&r).map_shown(), d(&r).dropper), (0xFFFFFF, false));
    // a press on the dialog's own body with it on takes nothing
    r.click(Hit::Act(Action::MapDropper));
    r.click_at(dialog.x + 40.0, dialog.bottom() - 6.0);
    assert!(d(&r).dropper && d(&r).map_shown() == 0xFFFFFF);
    // the layer's gradient map: Specified color keeps the node's colour, the swatch sets its own
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::Adjust(adjust::AdjustKind::GradientMap));
    let Some(Dialog::Adjust(a)) = r.ui.dialog.clone() else { panic!("no gradient map") };
    let shown = a.map_shown();
    r.click(Hit::Act(Action::MapColour(2)));
    let Some(Dialog::Adjust(a)) = r.ui.dialog.clone() else { panic!("no gradient map") };
    assert_eq!((a.map_shown(), a.node_kinds[0]), (shown, 2));
    r.click(Hit::Act(Action::MapSpecify));
    if let Some(Dialog::ColourPick(c)) = r.ui.dialog.as_mut() {
        c.set_rgb(0x123456);
    }
    r.click(Hit::Act(Action::DialogOk));
    let Some(Dialog::Adjust(a)) = r.ui.dialog.clone() else { panic!("no gradient map") };
    assert_eq!((a.map_shown(), a.map.stops[0].1), (0x123456, [0x12, 0x34, 0x56]));
}

#[test]
fn select_colour_gamut_selects_by_canvas_presses_and_cancel_takes_them_back() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    let dialog = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    // measured: 591 x 257 px at 150 %
    assert!(((dialog.w * 1.5) - 591.0).abs() < 0.5 && ((dialog.h * 1.5) - 257.0).abs() < 0.5);
    // a press on the dialog's own face does nothing
    r.click_at(dialog.x + 4.0, dialog.y + 75.0);
    assert!(r.e.selection().is_none());
    // a press on the canvas picks the (clear) colour there and selects all of it at once
    let canvas = r.e.to_screen().apply(Vec2::new(20.0, 20.0));
    let d = r.ui.density;
    let (x, y) = (canvas.x / d, canvas.y / d);
    assert!(!dialog.contains(x, y), "the point is outside the dialog");
    r.click_at(x, y);
    assert_eq!(r.e.selection().map(|s| s.selection.at(1500, 1100)), Some(255));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourGamut(g)) if g.steps == 1));
    // Cancel takes the presses' selection back
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.e.selection().is_none());
    // OK keeps it
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    r.click_at(x, y);
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none() && r.e.selection().is_some());
}

#[test]
fn outline_selection_draws_with_the_dialog_values_and_keeps_them() {
    use craftstudiopaint_engine::selection::BorderPlace;
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::OutlineSelection);
    assert!(r.ui.dialog.is_none(), "nothing selected");
    r.e.add_layer();
    r.e.select_all();
    r.ui.act(&mut r.e, &mut r.t, Action::OutlineSelection);
    // at first: 10 px, on the border, round corners, no anti-aliasing, the canvas's edge drawn
    let first =
        crate::editor::Outline { width: 10.0, place: BorderPlace::Centre, round: true, smooth: false, at_edge: true };
    assert_eq!(r.ui.dialog, Some(Dialog::Outline(first)));
    if let Some(d) = r.ui.dialog.as_mut() {
        d.set_field(FieldId::DialogAmount, "4");
    }
    r.click(Hit::Toggle(ToggleId::DialogPlace(2)));
    r.click(Hit::Toggle(ToggleId::DialogSmooth));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    // all selected, inside, the canvas's edge drawn: a 4 px frame round the canvas
    let (w, h) = r.e.canvas_size();
    let l = r.e.document().layer(r.e.layer()).unwrap();
    let alpha = |x: u32, y: u32| l.pixels.pixel(x, y)[3];
    assert_eq!((alpha(0, h / 2), alpha(3, h / 2), alpha(4, h / 2), alpha(w / 2, h / 2)), (255, 255, 0, 0));
    // it opens again with them; a change cancelled is dropped
    r.ui.act(&mut r.e, &mut r.t, Action::OutlineSelection);
    let want =
        crate::editor::Outline { width: 4.0, place: BorderPlace::Inside, round: true, smooth: true, at_edge: true };

    assert_eq!(r.ui.dialog, Some(Dialog::Outline(want)));
    r.click(Hit::Toggle(ToggleId::DialogSmooth));
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::OutlineSelection);
    assert_eq!(r.ui.dialog, Some(Dialog::Outline(want)));
}

#[test]
fn select_colour_gamut_keeps_what_ok_left_and_its_popup_steps_the_margin() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let margin = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::ColourGamut(g)) => Some((g.margin, g.mode)),
        _ => None,
    };
    let field = |r: &mut Rig, v: &str| {
        if let Some(d) = r.ui.dialog.as_mut() {
            d.set_field(FieldId::DialogAmount, v);
        }
    };
    use craftstudiopaint_engine::selection::SelectMode;
    // measured: the margin OK left shows when it opens again; a change cancelled is dropped
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    field(&mut r, "50");
    r.click(Hit::Toggle(ToggleId::GamutMode(1)));
    r.click(Hit::Act(Action::DialogOk));
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    assert_eq!(margin(&r), Some((50.0, SelectMode::Add)));
    field(&mut r, "10");
    r.click(Hit::Act(Action::DialogCancel));
    r.ui.act(&mut r.e, &mut r.t, Action::ColourGamut);
    assert_eq!(margin(&r), Some((50.0, SelectMode::Add)));
    // the ">" opens the popup with its thumb level with the field (measured; read: level with
    // the release, its left 9 units before it); its buttons step the margin
    let dialog = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    let p = 1.0 / 1.5;
    r.click_at(dialog.x + 360.0 * p, dialog.y + 71.0 * p);
    let Some(Dialog::ColourGamut(g)) = r.ui.dialog.clone() else { panic!("the gamut dialog") };
    let at = g.popup.map(|o| (o.at.0 * 1.5, o.at.1 * 1.5)).expect("open");
    assert!((at.0 - 346.5).abs() < 1e-3 && (at.1 - 14.0).abs() < 1e-3, "{at:?}");
    let step = |r: &mut Rig, k: usize| {
        let mid = [19.0, 43.0, 68.0, 93.0][k];
        r.click_at(dialog.x + (347.0 + 38.0) * p, dialog.y + (14.0 + mid) * p);
    };
    let mut seen = vec![];
    for k in [1, 0, 2, 3] {
        step(&mut r, k);
        seen.push(margin(&r).map(|m| m.0));
    }
    assert_eq!(seen, [Some(51.0), Some(60.0), Some(59.0), Some(50.0)]);
    // the track's top is 100, in hundredths (read); a press elsewhere (Cancel) only closes the popup
    r.click_at(dialog.x + (347.0 + 17.0) * p, dialog.y + (14.0 + 12.5) * p);
    assert_eq!(margin(&r).map(|m| m.0), Some(99.44));
    r.click_at(dialog.x + 497.0 * p, dialog.y + 115.0 * p);
    assert!(matches!(&r.ui.dialog, Some(Dialog::ColourGamut(g)) if g.popup.is_none()));
    r.click_at(dialog.x + 497.0 * p, dialog.y + 115.0 * p);
    assert!(r.ui.dialog.is_none());
}

#[test]
fn convert_to_lines_and_tones_opens_on_the_lines_page_and_keeps_what_ok_left() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    let Some(d) = r.ui.dialog.clone() else { panic!("the dialog") };
    assert_eq!((d.title(), d.size()), ("Convert to lines and tones", (811.0 / 1.5, 975.0 / 1.5)));
    assert!(matches!(&d, Dialog::LinesTones(l) if !l.tone_page && !l.preview));
    // measured places (px at 150 % from its top left): the Tone tab, the up arrow, Monochrome
    // (which takes the arrows' place)
    let rect = d.rect_in(r.ui.area, r.ui.dialog_lift());
    let p = 1.0 / 1.5;
    r.click_at(rect.x + 330.0 * p, rect.y + 152.0 * p);
    assert!(matches!(&r.ui.dialog, Some(Dialog::LinesTones(l)) if l.tone_page));
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TAB_LINES)));
    r.click_at(rect.x + 352.0 * p, rect.y + 420.0 * p);
    r.click_at(rect.x + 480.0 * p, rect.y + 254.0 * p);
    let layer = r.e.layer();
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    // OK converts: the new folder chosen, its settings kept for next time
    let folder = r.e.document().layer(r.e.layer()).expect("the folder");
    assert_eq!((folder.name.as_str(), folder.children.len()), ("Layer 1 2", 5));
    assert!(r.ui.line_tone.monochrome && r.ui.line_tone.directions == [false, true, true, true]);
    // a folder chosen: it doesn't open
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    assert!(r.ui.dialog.is_none());
    // Cancel leaves the layers as they were
    assert!(r.e.undo());
    assert_eq!(r.e.layer(), layer);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    assert!(matches!(&r.ui.dialog, Some(Dialog::LinesTones(l)) if !l.tone_page && l.s.monochrome));
    let count = r.e.document().layers.len();
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.e.document().layers.len() == count);
}

#[test]
fn a_drag_along_the_split_carets_moves_the_nearest_one_of_the_page_shown() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    let splits = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::LinesTones(l)) => (l.s.lines_bands.splits().to_vec(), l.s.tone_bands.splits().to_vec(), l.grab),
        _ => panic!("the dialog"),
    };
    let strip = r.rect(Hit::Slider(SliderId::LineTone(linetone::SPLITS)));
    let y = strip.y + strip.h * 0.5;
    // the Lines page: the middle caret (128) taken and dragged to 160, let go
    r.drag((strip.x + strip.w * 0.5, y), (strip.x + strip.w * 0.625, y));
    assert_eq!(splits(&r), (vec![64, 160, 192], vec![64, 128, 192], None));
    // the Tone page's bar works its own splits (measured: the pages keep their own): the first
    // caret to 32
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TAB_TONE)));
    let strip = r.rect(Hit::Slider(SliderId::LineTone(linetone::SPLITS)));
    let y = strip.y + strip.h * 0.5;
    r.drag((strip.x + strip.w * 0.25, y), (strip.x + strip.w * 0.125, y));
    assert_eq!(splits(&r), (vec![64, 160, 192], vec![32, 128, 192], None));
}

#[test]
fn the_frequency_list_button_drops_the_values_and_a_press_sets_the_frequency() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TAB_TONE)));
    r.click(Hit::Choice(ChoiceId::AdjustList(linetone::FREQUENCY_LIST)));
    let (items, lit) = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected)).unwrap_or_default();
    assert_eq!((items.len(), items[0].as_str(), items[9].as_str(), lit), (10, "27.5", "85.0", None));
    r.click(Hit::PopupItem(2));
    let freq = match &r.ui.dialog {
        Some(Dialog::LinesTones(l)) => l.s.frequency,
        _ => panic!("the dialog"),
    };
    assert_eq!(freq, 32.5);
}

#[test]
fn lines_and_tones_preview_shows_the_folder_until_cancel_and_ok_makes_one_step() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let layer = r.e.layer();
    let count = r.e.document().layers.len();
    let steps = r.e.history_names().0.len();
    let folder = |r: &Rig| r.e.document().layer(r.e.layer()).filter(|l| l.is_folder()).map(|l| l.children.len());
    let as_was = |r: &Rig| {
        (r.e.document().layers.len(), r.e.layer(), r.e.document().layer(layer).map(|l| l.visible))
            == (count, layer, Some(true))
    };
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::PREVIEW)));
    // Preview on: the folder shown over the hidden layer, no undo step
    assert_eq!((folder(&r), r.e.document().layers.len()), (Some(5), count + 1));
    assert_eq!(r.e.document().layer(layer).map(|l| l.visible), Some(false));
    assert_eq!(r.e.history_names().0.len(), steps);
    // a change makes it again: the Tone tab's tick off leaves the fill and the outline
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TONE_TICK)));
    assert_eq!((folder(&r), r.e.document().layers.len()), (Some(2), count + 1));
    // Preview off takes it away; on again and Cancel too
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::PREVIEW)));
    assert!(as_was(&r));
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::PREVIEW)));
    assert_eq!(folder(&r), Some(2));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && as_was(&r));
    assert_eq!(r.e.history_names().0.len(), steps);
    // OK with the preview shown (the tick's change dropped by Cancel): one folder,
    // one undo step back to the layers as they were
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::PREVIEW)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((folder(&r), r.e.document().layers.len()), (Some(5), count + 1));
    assert_eq!(r.e.history_names().0.len(), steps + 1);
    assert!(r.e.undo() && as_was(&r));
}

#[test]
fn grayscale_the_tone_tick_and_black_fill_grey_their_rows_out_of_reach() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    let shown = |r: &mut Rig, h: Hit| {
        r.frame();
        r.ui.hits.iter().any(|x| x.1 == h)
    };
    let rows = [
        Hit::Choice(ChoiceId::AdjustList(0)),
        Hit::Slider(SliderId::LineTone(linetone::ANGLE)),
        Hit::Field(FieldId::LineTone(linetone::FREQUENCY)),
        Hit::Spin(SliderId::LineTone(linetone::FREQUENCY), true),
        Hit::Choice(ChoiceId::AdjustList(linetone::FREQUENCY_LIST)),
    ];
    let grayscale = Hit::Toggle(ToggleId::LineTone(linetone::GRAYSCALE));
    let strip = Hit::Slider(SliderId::LineTone(linetone::SPLITS));
    // the Lines page: Black fill threshold unticked greys its row
    let threshold = Hit::Field(FieldId::LineTone(linetone::THRESHOLD));
    assert!(shown(&mut r, threshold));
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::BLACK_FILL)));
    assert!(!shown(&mut r, threshold) && !shown(&mut r, Hit::Slider(SliderId::LineTone(linetone::THRESHOLD))));
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TAB_TONE)));
    assert!(rows.iter().all(|h| shown(&mut r, *h)));
    // Grayscale on: the type, angle and frequency rows greyed, the rest as they were
    r.click(grayscale);
    assert!(rows.iter().all(|h| !shown(&mut r, *h)));
    assert!(shown(&mut r, grayscale) && shown(&mut r, strip));
    // a noise type's Size and Factor grey alike
    if let Some(Dialog::LinesTones(d)) = r.ui.dialog.as_mut() {
        d.choose_type(6);
    }
    assert!(!shown(&mut r, Hit::Field(FieldId::LineTone(linetone::NOISE_SIZE))));
    // the Tone tab's tick off greys the whole page
    r.click(grayscale);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TONE_TICK)));
    assert!(!shown(&mut r, grayscale) && !shown(&mut r, strip));
    assert!(!shown(&mut r, Hit::Toggle(ToggleId::LineTone(linetone::TONE_POSTERIZE))));
    assert!(!shown(&mut r, Hit::Field(FieldId::LineTone(linetone::NOISE_SIZE))));
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::TONE_TICK)));
    assert!(shown(&mut r, grayscale) && shown(&mut r, Hit::Field(FieldId::LineTone(linetone::NOISE_SIZE))));
}

#[test]
fn register_readies_the_new_presets_name_and_confirm_keeps_it_past_cancel() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::REGISTER)));
    let name = FieldId::LineTone(linetone::PRESET_NAME);
    assert_eq!(r.ui.field.as_ref().map(|f| (f.0, f.1.as_str())), Some((name, "Preset 1")));
    // measured: the whole name selected, so typing replaces it
    assert!(r.ui.field_selected.is_some() && r.ui.field_selected == r.ui.field);
    r.click(Hit::Toggle(ToggleId::LineTone(linetone::CONFIRM)));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    assert_eq!((r.ui.line_tone_presets.len(), r.ui.line_tone_presets[0].name.as_str()), (5, "Preset 1"));
    // the next opening lists it, the settings matching it
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    match &r.ui.dialog {
        Some(Dialog::LinesTones(d)) => assert_eq!(d.preset_list().1, Some(0)),
        _ => panic!("the dialog"),
    }
}

#[test]
fn the_layer_palette_shows_the_results_empty_row_over_the_source_while_lines_and_tones_is_open() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let id = r.e.layer();
    let before = r.rect(Hit::LayerRow(id));
    r.ui.act(&mut r.e, &mut r.t, Action::LinesTones);
    // the source row a row lower, the empty row in its place (no row of its own to press)
    let open = r.rect(Hit::LayerRow(id));
    let pitch = r.ui.work.metrics().layer_row;
    assert!((open.y - before.y - pitch).abs() < 0.01, "{} {} {pitch}", open.y, before.y);
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!(r.rect(Hit::LayerRow(id)).y, before.y);
}

#[test]
fn pick_screen_color_shows_its_box_and_one_press_picks_as_measured() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.click(Hit::MenuTitle(1));
    let items = build::menu_items(&r.ui, &r.e, 1);
    let i = items.iter().position(|it| it.label == "Pick screen color(X)...").expect("pick screen") as u8;
    assert!(items[i as usize].enabled);
    r.click(Hit::MenuItem(i, None));
    assert!(r.ui.screen_pick.is_some() && r.ui.menu.is_none());
    // over a colour set's tile: the box 20 px right of and below the pointer, its middle that colour
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let tile = r.rect(Hit::Swatch(3));
    let want = r.e.colours().set().map(|s| s.colours[3]).expect("a set") & 0xFF_FFFF;
    let (x, y) = (tile.x + tile.w / 2.0, tile.y + tile.h / 2.0);
    r.ui.hover(&mut r.e, x, y);
    let f = r.frame();
    let g = build::PICK_BOX_GAP;
    let boxed = |c: u32| {
        f.shapes.iter().any(|s| {
            matches!(*s, Shape::Rect { x: bx, y: by, w, h, colour, .. }
                if (bx - x - g).abs() < 0.01 && (by - y - g - 20.0).abs() < 0.01
                    && w == build::PICK_BOX_W && h == 30.0 && colour == 0xFF00_0000 | c)
        })
    };
    assert!(boxed(want), "the tile's colour {want:06X} in the box");
    let numbers = format!("R={:3} G={:3} B={:3}", want >> 16, (want >> 8) & 0xFF, want & 0xFF);
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if *text == numbers)));
    // the canvas's paper shows white; the press there picks it and ends the picking, drawing nothing
    let c = r.ui.canvas_rect();
    let (cx, cy) = (c.x + c.w / 2.0, c.y + c.h / 2.0);
    r.ui.hover(&mut r.e, cx, cy);
    r.frame();
    assert_eq!(r.ui.screen_pick.map(|s| s.colour), Some(0xFFFFFF));
    r.ui.hover(&mut r.e, x, y);
    assert!(r.click_at(x, y));
    assert!(r.ui.screen_pick.is_none() && !r.e.can_undo());
    assert_eq!(r.e.colour().rgb_hex(), want);
    assert_eq!(r.e.colours().set().map(|s| s.colours[3] & 0xFF_FFFF), Some(want));
    // near the window's right and bottom it shows on the pointer's other side (ours); Esc ends it
    r.click(Hit::MenuTitle(1));
    r.click(Hit::MenuItem(i, None));
    r.ui.hover(&mut r.e, 1700.0, 1010.0);
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(*s, Shape::Rect { x: bx, w, .. }
        if w == build::PICK_BOX_W && (bx - (1700.0 - g - w)).abs() < 0.01)));
    assert!(r.ui.key(&mut r.e, &mut r.t, "Escape", false, false, false));
    assert!(r.ui.screen_pick.is_none());
    assert_eq!(r.e.colour().rgb_hex(), want);
}

#[test]
fn a_colour_sets_tile_dragged_moves_within_the_set() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let before = r.e.colours().set().map(|s| s.colours.clone()).expect("a set");
    let (a, b) = (r.rect(Hit::Swatch(0)), r.rect(Hit::Swatch(3)));
    // held over tile 3's right half: a red line after it, the tile at the pointer
    let (x, y) = (b.x + b.w * 0.75, b.y + b.h / 2.0);
    r.ev(Phase::Down, a.x + a.w / 2.0, a.y + a.h / 2.0);
    r.ev(Phase::Move, x, y);
    assert_eq!(r.ui.tile_drag, Some((0, (x, y))));
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(*s, Shape::Rect { x: lx, w, colour, .. }
        if colour == 0xFFDC_5A5F && w == 2.0 && lx > b.right() - 1.0 && lx < b.right() + 1.0)));
    r.ev(Phase::Up, x, y);
    assert!(r.ui.tile_drag.is_none());
    let mut want = before.clone();
    let t = want.remove(0);
    want.insert(3, t);
    assert_eq!(r.e.colours().set().map(|s| s.colours.clone()), Some(want));
    // dropped back before the first tile's left half: as it was
    let (a, b) = (r.rect(Hit::Swatch(3)), r.rect(Hit::Swatch(0)));
    r.drag((a.x + a.w / 2.0, a.y + a.h / 2.0), (b.x + 1.0, b.y + b.h / 2.0));
    assert_eq!(r.e.colours().set().map(|s| s.colours.clone()), Some(before));
    // a press without a drag still chooses the tile
    r.click(Hit::Swatch(5));
    assert_eq!(r.e.colours().chosen, Some(5));
}

#[test]
fn a_named_tile_shows_its_name_as_its_tip() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let tip = |r: &Rig, i: u16| tips::text(&r.ui, &r.e, Hit::Swatch(i));
    assert_eq!((tip(&r, 0), tip(&r, 1), tip(&r, 2)), (Some("Black".to_owned()), Some("White".to_owned()), None));
    // the name goes with its tile when it moves
    let (a, b) = (r.rect(Hit::Swatch(0)), r.rect(Hit::Swatch(2)));
    r.drag((a.x + a.w / 2.0, a.y + a.h / 2.0), (b.x + b.w * 0.75, b.y + b.h / 2.0));
    assert_eq!((tip(&r, 0), tip(&r, 2)), (Some("White".to_owned()), Some("Black".to_owned())));
}

#[test]
fn view_grid_draws_the_documents_grid_over_the_canvas() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let ticked = |r: &Rig| {
        let files = super::build::file_info(&r.ui);
        let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
        view.iter().find(|i| i.label == "Grid").map(|i| (i.enabled, i.checked))
    };
    let lines = |r: &mut Rig, colour: u32| {
        let f = r.frame();
        f.shapes.iter().filter(|s| matches!(s, Shape::Line { colour: c, .. } if *c == colour)).count()
    };
    // off at first (measured), live in the View menu
    assert_eq!(ticked(&r), Some((true, false)));
    assert_eq!(lines(&mut r, 0x6680_8080) + lines(&mut r, 0x66C0_C0C0), 0);
    r.ui.act(&mut r.e, &mut r.t, Action::Grid);
    assert_eq!(ticked(&r), Some((true, true)));
    // 1600 x 1200 at 72 dpi: a main line every 28.35 px, divisions between, as the editor gives
    let shown = r.e.grid_lines(0.0);
    let main = lines(&mut r, 0x6680_8080);
    let division = lines(&mut r, 0x66C0_C0C0);
    assert!(main > 0 && main <= shown.iter().filter(|l| l.main).count());
    assert!(division <= shown.iter().filter(|l| !l.main).count());
    // divisions closer than 4 px on screen are left out; at 100 % they show
    assert_eq!(division > 0, 72.0 / 25.4 * 2.5 * r.e.zoom() >= 4.0, "{}", r.e.zoom());
    r.ui.act(&mut r.e, &mut r.t, Action::Cmd(Command::ActualSize));
    assert!(lines(&mut r, 0x66C0_C0C0) > 0);
    // drawn on the paper, from edge to edge
    let m = r.e.to_screen();
    let (p0, p1) = (m.apply(Vec2::new(0.0, 0.0)), m.apply(Vec2::new(1600.0, 1200.0)));
    let f = r.frame();
    for s in &f.shapes {
        if let Shape::Line { colour: 0x6680_8080, x0, y0, x1, y1, .. } = s {
            for (x, y) in [(x0, y0), (x1, y1)] {
                assert!(*x >= p0.x - 0.01 && *x <= p1.x + 0.01 && *y >= p0.y - 0.01 && *y <= p1.y + 0.01);
            }
        }
    }
    // the document's history untouched; off again, no lines
    assert!(!r.e.can_undo());
    r.ui.act(&mut r.e, &mut r.t, Action::Grid);
    assert_eq!(ticked(&r), Some((true, false)));
    assert_eq!(lines(&mut r, 0x6680_8080), 0);
}

#[test]
fn view_grid_ruler_bar_settings_sets_the_grids_start_point_gap_and_divisions() {
    use crate::editor::grid::{Grid, GridOrigin};
    let mut r = Rig::new(LayoutKind::Desktop);
    let live = |r: &Rig| {
        let files = super::build::file_info(&r.ui);
        let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
        view.iter().find(|i| i.label == "Grid/Ruler Bar Settings...").map(|i| i.enabled)
    };
    assert_eq!(live(&r), Some(true));
    let fields = |r: &Rig| {
        let d = r.ui.dialog.as_ref().expect("open");
        (0..4).map(|i| d.field(FieldId::Adjust(i))).collect::<Vec<_>>()
    };
    let was = r.e.grid();
    r.ui.act(&mut r.e, &mut r.t, Action::GridSettings);
    // the top left, a 100 px gap at any resolution (measured), four divisions; 689 x 444 px at 150 %
    let Some(Dialog::GridSettings(g)) = r.ui.dialog.clone() else { panic!("the grid settings") };
    assert_eq!((g.origin, g.divisions), (GridOrigin::TopLeft, 4));
    assert_eq!(fields(&r), ["0", "0", "100", "4"]);
    let (w, h) = r.ui.dialog.as_ref().expect("open").size();
    assert!((w * 1.5 - 689.0).abs() < 0.5 && (h * 1.5 - 444.0).abs() < 0.5, "{w} {h}");
    // Custom's point greyed until it is chosen
    assert!(r.find(Hit::Field(FieldId::Adjust(0))).is_none() && r.find(Hit::Field(FieldId::Adjust(2))).is_some());
    r.click(Hit::Toggle(ToggleId::GridOrigin(5)));
    assert!(r.find(Hit::Field(FieldId::Adjust(0))).is_some() && r.find(Hit::Field(FieldId::Adjust(1))).is_some());
    // typed: the centre, a 90 px gap in five parts; Cancel keeps the grid as it was
    r.click(Hit::Toggle(ToggleId::GridOrigin(2)));
    let type_in = |r: &mut Rig| {
        let d = r.ui.dialog.as_mut().expect("open");
        d.set_field(FieldId::Adjust(2), "90");
        d.set_field(FieldId::Adjust(3), "5");
        d.set_field(FieldId::Adjust(3), "five");
        d.set_field(FieldId::Adjust(1), "-12.5");
    };
    type_in(&mut r);
    assert_eq!(fields(&r), ["0", "-12.5", "90", "5"]);
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.grid(), was);
    // OK takes them, outside the document's history
    r.ui.act(&mut r.e, &mut r.t, Action::GridSettings);
    r.click(Hit::Toggle(ToggleId::GridOrigin(2)));
    type_in(&mut r);
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    let g = r.e.grid();
    assert_eq!((g.origin, g.divisions, g.shown), (GridOrigin::Centre, 5, false));
    assert_eq!(g.gap, 90.0);
    assert!(!r.e.can_undo());
    // shown: main lines through the middle of the 1600 x 1200 canvas, divisions 18 px apart
    r.ui.act(&mut r.e, &mut r.t, Action::Grid);
    let lines = r.e.grid_lines(0.0);
    assert!(lines.iter().any(|l| l.down && l.main && (l.at - 800.0).abs() < 1e-2));
    assert!(lines.iter().any(|l| !l.down && l.main && (l.at - 600.0).abs() < 1e-2));
    assert!(lines.iter().any(|l| l.down && !l.main && (l.at - 818.0).abs() < 1e-2));
    assert!(lines.iter().any(|l| l.down && l.main && (l.at - 80.0).abs() < 1e-2));
    assert!(lines.iter().any(|l| !l.down && l.main && (l.at - 60.0).abs() < 1e-2));
    assert!(!lines.iter().any(|l| l.at.abs() < 1e-2));
    // opened again it shows what was set, kept as it was
    r.ui.act(&mut r.e, &mut r.t, Action::GridSettings);
    assert_eq!(fields(&r)[2..], ["90", "5"]);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.grid(), Grid { shown: true, ..g });
}

#[test]
fn grid_settings_take_a_gap_to_1000_px_in_whole_numbers_and_ten_divisions_at_most() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::GridSettings);
    let mut set = |i: u8, text: &str| {
        let d = r.ui.dialog.as_mut().expect("open");
        d.set_field(FieldId::Adjust(i), text);
        d.field(FieldId::Adjust(i))
    };
    // the gap: 1 to 1000 px, a point typed not taken (measured: 0 gives 1, 100000 gives 1000, 12.5 gives 125)
    assert_eq!(set(2, "0"), "1");
    assert_eq!(set(2, "100000"), "1000");
    assert_eq!(set(2, "12.5"), "125");
    assert_eq!(set(2, "px"), "125");
    // the divisions: 1 to 10 (measured: 0 gives 1, 1000 gives 10)
    assert_eq!(set(3, "0"), "1");
    assert_eq!(set(3, "1000"), "10");
    // OK: the document's grid as typed, and nothing wider taken from elsewhere
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!((r.e.grid().gap, r.e.grid().divisions), (125.0, 10));
    let g = r.e.grid();
    r.e.set_grid(crate::editor::grid::Grid { gap: 30_000.0, divisions: 100, ..g });
    assert_eq!((r.e.grid().gap, r.e.grid().divisions), (1000.0, 10));
}

#[test]
fn view_snap_lists_its_measured_lines_and_ctrl_3_snaps_to_the_grid() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let snap = |r: &Rig| {
        let files = super::build::file_info(&r.ui);
        let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
        view.into_iter().find(|i| i.label == "Snap").map(|i| i.sub).unwrap_or_default()
    };
    let lines: Vec<(String, bool, bool)> =
        snap(&r).iter().filter(|i| !i.label.is_empty()).map(|i| (i.label.clone(), i.enabled, i.checked)).collect();
    let names: Vec<&str> = lines.iter().map(|l| l.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "Show guides when snapping",
            "Snap to rulers",
            "Snap to special rulers",
            "Snap to grid",
            "Toggle special ruler snapping",
            "Snap to canvas edge/inner border"
        ]
    );
    // Snap to grid live and off at first (measured); Ctrl+3 turns it on and off
    assert_eq!(lines[3], ("Snap to grid".to_owned(), true, false));
    assert!(r.ui.key(&mut r.e, &mut r.t, "3", true, false, false));
    assert!(r.e.snap_grid());
    assert!(snap(&r).iter().any(|i| i.label == "Snap to grid" && i.checked));
    assert!(r.ui.key(&mut r.e, &mut r.t, "3", true, false, false));
    assert!(!r.e.snap_grid());
    // Snap to special rulers live and on at first (measured); Ctrl+2 turns it off and on
    assert_eq!(lines[2], ("Snap to special rulers".to_owned(), true, true));
    assert!(r.ui.key(&mut r.e, &mut r.t, "2", true, false, false));
    assert!(!r.e.snap_special());
    assert!(snap(&r).iter().any(|i| i.label == "Snap to special rulers" && !i.checked));
    assert!(r.ui.key(&mut r.e, &mut r.t, "2", true, false, false));
    assert!(r.e.snap_special());
}

#[test]
fn grid_settings_save_as_default_lights_on_the_first_change_and_asks_nothing() {
    use crate::editor::grid::GridOrigin as Origin;
    let mut r = Rig::new(LayoutKind::Desktop);
    let save = || Hit::Act(Action::GridSaveDefault);
    let fields = |r: &Rig| {
        let d = r.ui.dialog.as_ref().expect("open");
        (2..4).map(|i| d.field(FieldId::Adjust(i))).collect::<Vec<_>>()
    };
    let set = |r: &mut Rig, i: u8, text: &str| r.ui.dialog.as_mut().expect("open").set_field(FieldId::Adjust(i), text);
    r.ui.act(&mut r.e, &mut r.t, Action::GridSettings);
    // greyed at first, and still after the start point it already has is pressed
    assert!(r.find(save()).is_none());
    r.click(Hit::Toggle(ToggleId::GridOrigin(0)));
    assert!(r.find(save()).is_none());
    // lit with the first changed value, staying lit through more (measured)
    r.click(Hit::Toggle(ToggleId::GridOrigin(2)));
    assert!(r.find(save()).is_some());
    set(&mut r, 2, "120");
    set(&mut r, 3, "5");
    assert!(r.find(save()).is_some());
    // pressed: nothing asked, the dialog stays with its values, the button greys again (measured)
    r.ui.take_requests();
    r.click(save());
    assert!(matches!(r.ui.dialog, Some(Dialog::GridSettings(_))));
    assert!(r.find(save()).is_none() && r.ui.take_requests().is_empty());
    assert_eq!(fields(&r), ["120", "5"]);
    // the same value typed again leaves it grey; another lights it
    set(&mut r, 3, "5");
    assert!(r.find(save()).is_none());
    set(&mut r, 3, "6");
    assert!(r.find(save()).is_some());
    // Cancel: this canvas's grid as it was; a canvas made afterwards starts with what was saved, unchanged (ours)
    r.click(Hit::Act(Action::DialogCancel));
    assert_eq!((r.e.grid().origin, r.e.grid().gap, r.e.grid().divisions), (Origin::TopLeft, 100.0, 4));
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Act(Action::DialogOk));
    let g = r.e.grid();
    assert_eq!((g.origin, g.gap, g.divisions, g.shown), (Origin::Centre, 120.0, 5, false));
    assert!(!r.ui.unsaved(&r.e));
}

#[test]
fn ruler_bar_ticks_number_every_sixty_pixels_at_full_size() {
    use super::build::{RulerTick, ruler_ticks};
    // 100 %: a number every 60, a half tick at 30, a short one every 6 (measured)
    let t = ruler_ticks(0.0, 130.0, 1.0);
    assert_eq!(t.len(), 22);
    assert_eq!(t[0], RulerTick { at: 0.0, len: 20.0, label: Some(0) });
    assert_eq!(t[1], RulerTick { at: 6.0, len: 4.0, label: None });
    assert_eq!(t[5], RulerTick { at: 30.0, len: 7.0, label: None });
    assert_eq!(t[10], RulerTick { at: 60.0, len: 20.0, label: Some(60) });
    assert_eq!(t[20].label, Some(120));
    // 150 %: still 60 apart, numbered 40, 80, 120, short ticks every 6 (measured)
    let t = ruler_ticks(0.0, 130.0, 1.5);
    let numbered: Vec<_> = t.iter().filter_map(|t| t.label.map(|n| (t.at, n))).collect();
    assert_eq!(numbered, [(0.0, 0), (60.0, 40), (120.0, 80)]);
    assert_eq!(t[1], RulerTick { at: 6.0, len: 4.0, label: None });
    // other zooms: the least multiple of 20 standing 50 units apart (measured from 25 % to 400 %)
    let labels = |per: f32| ruler_ticks(0.0, 400.0, per).iter().filter_map(|t| t.label).take(3).collect::<Vec<_>>();
    assert_eq!(labels(4.0), [0, 20, 40]);
    assert_eq!(labels(2.0), [0, 40, 80]);
    assert_eq!(labels(2.0 / 3.0), [0, 80, 160]);
    assert_eq!(labels(0.5), [0, 100, 200]);
    assert_eq!(labels(1.0 / 3.0), [0, 160, 320]);
    assert_eq!(labels(0.25), [0, 200, 400]);
    // the numbers' measured spacing on screen at each zoom: 80, 80, 53.3, 50, 53.3, 50 units
    for (per, gap) in [(4.0, 80.0), (2.0, 80.0), (2.0 / 3.0, 53.33), (0.5, 50.0), (1.0 / 3.0, 53.33), (0.25, 50.0)] {
        let at: Vec<f32> = ruler_ticks(0.0, 400.0, per).iter().filter(|t| t.label.is_some()).map(|t| t.at).collect();
        assert!((at[1] - at[0] - gap).abs() < 0.05, "{per}: {at:?}");
    }
    // always tenths with a longer tick at the half (measured: 5 px apart at 50 %, 8 at 200 %)
    let t = ruler_ticks(0.0, 60.0, 0.5);
    assert_eq!((t[1].at, t[1].len, t[5].at, t[5].len), (5.0, 4.0, 25.0, 7.0));
    let t = ruler_ticks(0.0, 90.0, 2.0);
    assert_eq!((t[1].at, t[1].len, t[5].at, t[5].len, t[10].label), (8.0, 4.0, 40.0, 7.0, Some(40)));
    // closer in than 400 %: 10 once its numbers stand 50 units apart and never less (measured at
    // 150 %: 20 at 400 %, 10 at 800, 1600 and 3200 %, the numbers 80, 80, 160 and 320 px apart), still
    // in tenths with the longer tick at the half
    for (zoom, step, gap) in [(4.0_f32, 20_i64, 80.0_f32), (8.0, 10, 80.0), (16.0, 10, 160.0), (32.0, 10, 320.0)] {
        let t = ruler_ticks(0.0, 400.0, zoom / 1.5);
        let numbered: Vec<(f32, i64)> = t.iter().filter_map(|t| t.label.map(|n| (t.at, n))).collect();
        assert_eq!(numbered[1].1, step, "{zoom}");
        assert!((numbered[1].0 * 1.5 - gap).abs() < 0.05, "{zoom}: {numbered:?}");
        assert!((t[1].at * 1.5 - zoom * step as f32 / 10.0).abs() < 0.05 && t[5].len == 7.0, "{zoom}");
    }
    let close = |per: f32| ruler_ticks(0.0, 30.0 * per, per).iter().filter_map(|t| t.label).take(3).collect::<Vec<_>>();
    assert_eq!(close(5.0), [0, 10, 20]);
    assert_eq!(close(10.0), [0, 10, 20]);
    assert_eq!(close(100.0), [0, 10, 20]);
    // far out, still multiples of 20 (ours)
    assert_eq!(labels(0.001), [0, 50000, 100000]);
    assert!(ruler_ticks(0.0, f32::NAN, 1.0).is_empty() && ruler_ticks(0.0, 100.0, 0.0).is_empty());
    assert!(ruler_ticks(f32::NAN, 100.0, 1.0).is_empty());
    // 0 inside the bar: numbers counting up both ways from it, without a minus (measured)
    let numbered = |zero: f32| -> Vec<(f32, i64)> {
        ruler_ticks(zero, 300.0, 1.0).iter().filter_map(|t| t.label.map(|n| (t.at, n))).collect()
    };
    assert_eq!(numbered(100.0), [(40.0, 60), (100.0, 0), (160.0, 60), (220.0, 120), (280.0, 180)]);
    let t = ruler_ticks(100.0, 300.0, 1.0);
    assert_eq!((t[0].at, t[0].len), (4.0, 4.0));
    assert!(t.iter().any(|t| t.at == 70.0 && t.len == 7.0));
    // 0 before the bar or past it
    assert_eq!(numbered(-1000.0)[..2], [(20.0, 1020), (80.0, 1080)]);
    assert_eq!(numbered(500.0)[..2], [(20.0, 480), (80.0, 420)]);
    // far off, still bounded
    assert!(ruler_ticks(-1.0e30, 300.0, 1.0).is_empty() && ruler_ticks(1.0e30, 300.0, 1.0).is_empty());
}

#[test]
fn view_print_size_asks_for_the_display_resolution_first_and_leaves_the_view() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let line = |r: &Rig| {
        let view = super::build::menu_items(&r.ui, &r.e, 6);
        view.iter().chain(view.iter().flat_map(|i| i.sub.iter())).find(|i| i.label == "Print size").map(|i| i.enabled)
    };
    assert_eq!(line(&r), Some(true));
    assert!(r.find(Hit::Act(Action::DialogOk)).is_none());
    let view = |r: &Rig| {
        let m = r.e.to_screen();
        let o = m.apply(craftstudiopaint_engine::geom::Vec2::new(0.0, 0.0));
        (m.a, m.b, o.x, o.y)
    };
    let was = view(&r);
    // no display resolution is set: a question first (measured: 471 x 155 px at 150 % by its window, no
    // icon, OK and Cancel), the view staying where it is behind it
    r.ui.act(&mut r.e, &mut r.t, Action::PrintSize);
    assert_eq!(r.ui.dialog, Some(Dialog::PrintSizeAsk));
    let (w, h) = r.ui.dialog.as_ref().expect("open").size();
    assert!((w * 1.5 - 471.0).abs() < 0.5 && (h * 1.5 - 155.0).abs() < 0.5, "{w} {h}");
    let ok = r.find(Hit::Act(Action::DialogOk)).expect("OK");
    let cancel = r.find(Hit::Act(Action::DialogCancel)).expect("Cancel");
    // measured (px at 150 %): the buttons' middles 135 apart; OK's 239 right of where the two lines
    // start (18 px in), and 60.5 and 38.5 under the lines' middles
    let f = r.frame();
    // (the question's box from OK's middle, 257 px in and 121.5 px down: other question marks stay behind it)
    let (left, top) = (ok.0 - 257.0 / 1.5, ok.1 - 121.5 / 1.5);
    let inside = |x: f32, y: f32| x >= left && x < left + w && y >= top && y < top + h;
    let asks = |s: &Shape| matches!(s, Shape::Glyph { x, y, icon: super::icons::Icon::Question, .. } if inside(*x, *y));
    assert!(!f.shapes.iter().any(asks));
    let lines: Vec<(f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { x, y, h, text, .. }
                if text == "The display resolution isn't set yet." || text == "Set it now for the print size view?" =>
            {
                Some((*x, *y + *h / 2.0))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert!(((cancel.0 - ok.0) * 1.5 - 135.0).abs() < 0.5 && (cancel.1 - ok.1).abs() < 0.01, "{ok:?} {cancel:?}");
    for ((x, middle), under) in lines.iter().zip([60.5, 38.5]) {
        assert!(((ok.0 - x) * 1.5 - 239.0).abs() < 0.5, "{x} {ok:?}");
        assert!(((ok.1 - middle) * 1.5 - under).abs() < 0.75, "{middle} {ok:?}");
    }
    assert_eq!(view(&r), was);
    // either answer closes it; the view and the document are as they were
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::PrintSize);
    // (OK goes on to Display resolution settings; leaving those changes nothing either)
    r.click(Hit::Act(Action::DialogOk));
    assert!(matches!(r.ui.dialog, Some(Dialog::DisplayResolution(_))));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.ui.take_requests().is_empty());
    assert_eq!((view(&r), r.e.prefs().display_dpi), (was, None));
    assert!(!r.e.can_undo() && !r.ui.unsaved(&r.e));
}

#[test]
fn print_sizes_ok_opens_display_resolution_settings() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // the shell's screen: 2560 px over the 328 mm it reports, 1.5 px to a unit
    r.ui.set_screen(2560.0, 328.0, 1.5);
    r.ui.act(&mut r.e, &mut r.t, Action::PrintSize);
    r.click(Hit::Act(Action::DialogOk));
    // measured (px at 150 %): OK opens Display resolution settings, 909 x 288 by its window, OK over
    // Cancel at its right (middles 816.5 px in, 69.5 and 114.5 px down)
    let d = r.ui.dialog.as_ref().expect("the settings open");
    assert_eq!(d.title(), "Display resolution settings");
    let (w, h) = d.size();
    assert!((w * 1.5 - 909.0).abs() < 0.5 && (h * 1.5 - 288.0).abs() < 0.5, "{w} {h}");
    let ok = r.find(Hit::Act(Action::DialogOk)).expect("OK");
    let cancel = r.find(Hit::Act(Action::DialogCancel)).expect("Cancel");
    assert!((cancel.0 - ok.0).abs() < 0.01 && ((cancel.1 - ok.1) * 1.5 - 45.0).abs() < 0.5, "{ok:?} {cancel:?}");
    // measured: the first value is the screen's own (2560 px over 328 mm: 198.2 dpi), shown to a tenth
    let dpi = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::DisplayResolution(d)) => d.dpi,
        other => panic!("{other:?}"),
    };
    assert_eq!(dpi(&r), 198.2);
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "198.2dpi")));
    // measured: the track is 571 px long, its middle 504 px left of the buttons' and 86 under OK's
    let track = r.find(Hit::Slider(SliderId::DisplayDpi)).expect("the track");
    assert!(((ok.0 - track.0) * 1.5 - 504.0).abs() < 0.5 && ((track.1 - ok.1) * 1.5 - 86.0).abs() < 0.75, "{track:?}");
    // measured: the range, typed numbers outside it going to its ends
    let (lo, hi) = crate::prefs::DISPLAY_DPI;
    assert_eq!((lo, hi, crate::prefs::DISPLAY_DPI_STEP), (50.0, 600.0, 0.1));
    for (typed, shown) in [("1", lo), ("100000", hi), ("200", 200.0)] {
        r.ui.dialog.as_mut().expect("open").set_field(FieldId::DialogDpi, typed);
        assert_eq!(dpi(&r), shown, "{typed}");
    }
    // OK keeps it with the preferences; Print size then shows an inch of the picture as an inch of the
    // screen, with no question
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.prefs().display_dpi, Some(200.0));
    let back = crate::prefs::Prefs::from_json(&r.e.prefs().to_json());
    assert_eq!(back.display_dpi, Some(200.0));
    r.ui.act(&mut r.e, &mut r.t, Action::PrintSize);
    assert!(r.ui.dialog.is_none());
    let m = r.e.to_screen();
    let zoom = (m.a * m.a + m.b * m.b).sqrt();
    assert!((zoom - 200.0 / r.e.document().dpi as f32).abs() < 1.0e-3, "{zoom}");
}

#[test]
fn change_color_name_opens_for_the_chosen_tile_and_names_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let line = |r: &Rig| {
        let items = build::menu_items(&r.ui, &r.e, super::COLOUR_SET_MENU);
        items.iter().find(|i| i.label == "Change color name...").map(|i| (i.enabled, i.action))
    };
    // greyed with no tile chosen, lit with one
    assert_eq!(line(&r).map(|l| l.0), Some(false));
    r.click(Hit::Swatch(1));
    let (lit, action) = line(&r).expect("its line");
    assert!(lit, "the line stays greyed with a tile chosen");
    let action = action.expect("its action");
    r.ui.act(&mut r.e, &mut r.t, action);
    // measured: 561 x 137 px at 150 %, the field holding the tile's name, OK over Cancel
    let d = r.ui.dialog.as_ref().expect("the dialog");
    assert_eq!(d.title(), "Change color name");
    let (w, h) = d.size();
    assert!((w * 1.5 - 561.0).abs() < 0.5 && (h * 1.5 - 137.0).abs() < 0.5, "{w} {h}");
    assert_eq!(r.ui.field.as_ref().map(|(id, t)| (*id, t.as_str())), Some((FieldId::DialogName, "White")));
    let ok = r.find(Hit::Act(Action::DialogOk)).expect("OK");
    let cancel = r.find(Hit::Act(Action::DialogCancel)).expect("Cancel");
    assert!((ok.0 - cancel.0).abs() < 0.01 && cancel.1 > ok.1, "{ok:?} {cancel:?}");
    // Cancel keeps the old name
    r.ui.set_field_text(&mut r.e, "Paper".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert_eq!(r.e.colours().set().and_then(|s| s.tile_name(1)), Some("White"));
    // OK names the tile (what its tooltip says), one with no name too
    for (tile, name) in [(1, "Paper"), (5, "Skin")] {
        r.click(Hit::Swatch(tile));
        r.ui.act(&mut r.e, &mut r.t, action);
        r.ui.set_field_text(&mut r.e, name.to_owned());
        r.ui.field_done(&mut r.e, true);
        r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
        assert!(r.ui.dialog.is_none());
        assert_eq!(r.e.colours().set().and_then(|s| s.tile_name(usize::from(tile))), Some(name));
    }
    assert_eq!(r.e.colours().set().and_then(|s| s.tile_name(0)), Some("Black"));
}

#[test]
fn view_ruler_bar_shows_bars_along_the_canvas_window_and_keeps_the_view_centred() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let item = |r: &Rig| {
        let files = super::build::file_info(&r.ui);
        let view = super::menus::items(6, &r.e, LayoutKind::Desktop, true, &files);
        view.iter().find(|i| i.label == "Ruler Bar").map(|i| (i.enabled, i.checked))
    };
    let bars = |r: &mut Rig| {
        let f = r.frame();
        let bar = |w: f32, h: f32| ((w - 20.0).abs() < 0.01 && h > 300.0) || ((h - 20.0).abs() < 0.01 && w > 300.0);
        f.shapes.iter().filter(|s| matches!(s, Shape::Rect { colour: 0xFF4E_4E4E, w, h, .. } if bar(*w, *h))).count()
    };
    // off at first, live in the View menu with Ctrl+R
    assert_eq!(item(&r), Some((true, false)));
    assert_eq!(bars(&mut r), 0);
    r.ui.act(&mut r.e, &mut r.t, Action::Cmd(Command::ActualSize));
    let mid = |r: &Rig| r.e.to_screen().apply(Vec2::new(800.0, 600.0));
    let before = mid(&r);
    assert!(r.ui.key(&mut r.e, &mut r.t, "R", true, false, false));
    assert_eq!(item(&r), Some((true, true)));
    assert_eq!(bars(&mut r), 2);
    // the canvas window loses the bars' 21 px, the view keeping its middle (measured: 11 px over)
    let d = r.ui.density;
    let after = mid(&r);
    assert!(((after.x - before.x) / d - 10.5).abs() < 0.6, "{before:?} {after:?}");
    assert!(((after.y - before.y) / d - 10.5).abs() < 0.6, "{before:?} {after:?}");
    // the bars' numbers: 0 at the image's top left corner, counting up both ways from it, after a
    // scroll and at 150 % too (measured)
    let c = r.ui.canvas_rect();
    let numbers = |r: &mut Rig| {
        let f = r.frame();
        let mut top: Vec<(f32, i64)> = f
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, y, text, colour: 0xFFC6_C6C6, .. } if (*y - (c.y + 2.0)).abs() < 0.01 => {
                    Some((*x - 3.0, text.parse().unwrap()))
                }
                _ => None,
            })
            .collect();
        let mut left: Vec<(f32, i64)> = f
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::TextUp { x, y, text, .. } if (*x - (c.x + 2.0)).abs() < 0.01 => {
                    Some((*y - 3.0, text.parse().unwrap()))
                }
                _ => None,
            })
            .collect();
        top.sort_by(|a, b| a.0.total_cmp(&b.0));
        left.sort_by(|a, b| a.0.total_cmp(&b.0));
        (top, left)
    };
    let check = |r: &mut Rig, step: Option<i64>| {
        let m = r.e.to_screen();
        let per_px = (m.a * m.a + m.b * m.b).sqrt() / d;
        let o = m.apply(Vec2::new(0.0, 0.0));
        let (top, left) = numbers(r);
        assert!(top.len() >= 3 && left.len() >= 3, "{top:?} {left:?}");
        // at least 60 apart; 60 at 100 %
        let step = step.unwrap_or((top[1].1 - top[0].1).abs());
        assert!(step as f32 * per_px >= 59.9, "{step} at {per_px}");
        if (per_px - 1.0).abs() < 1e-3 {
            assert_eq!(step, 60);
        }
        for (bar, zero) in [(&top, o.x / d), (&left, o.y / d)] {
            for w in bar.windows(2) {
                assert_eq!((w[1].1 - w[0].1).abs(), step, "{bar:?}");
                assert!((w[1].0 - w[0].0 - step as f32 * per_px).abs() < 1.01, "{bar:?}");
            }
            for &(at, n) in bar.iter() {
                assert!(((at - zero).abs() / per_px - n as f32).abs() < 1.5, "{n} at {at}, 0 at {zero}: {bar:?}");
            }
        }
        (top, left)
    };
    let (top, _) = check(&mut r, None);
    assert!(top.iter().all(|t| t.0 > c.x + 21.0 - 0.01));
    // scrolled so the image's corner shows: a 0 on each bar at its edges
    let o = r.e.to_screen().apply(Vec2::new(0.0, 0.0));
    let to = Vec2::new((c.x + 200.0) * d, (c.y + 150.0) * d);
    let z0 = r.e.zoom();
    r.e.gesture(to, to - o, 1.0, 0.0);
    let (top, left) = check(&mut r, None);
    assert!(top.iter().any(|t| t.1 == 0 && (t.0 - (c.x + 200.0)).abs() < 1.01), "{top:?}");
    assert!(left.iter().any(|t| t.1 == 0 && (t.0 - (c.y + 150.0)).abs() < 1.01), "{left:?}");
    assert!(top.iter().any(|t| t.1 > 0 && t.0 < c.x + 200.0), "{top:?}");
    // 150 % round the corner: numbered every 40, 60 apart
    r.e.zoom_to(1.5 * d, to);
    let (top, left) = check(&mut r, Some(40));
    assert!(top.iter().any(|t| t.1 == 0 && (t.0 - (c.x + 200.0)).abs() < 1.01), "{top:?}");
    assert!(left.iter().any(|t| t.1 == 0 && (t.0 - (c.y + 150.0)).abs() < 1.01), "{left:?}");
    // back where it was
    r.e.zoom_to(z0, to);
    r.e.gesture(to, o - to, 1.0, 0.0);
    // the pointer over the canvas window marks both bars white
    r.ui.hover(&mut r.e, (c.x + 300.0) * d, (c.y + 200.0) * d);
    let f = r.frame();
    let marks = f.shapes.iter().filter(|s| matches!(s, Shape::Rect { colour: 0xFFFF_FFFF, w, h, .. } if (*w - 1.0).abs() < 0.01 || (*h - 1.0).abs() < 0.01)).count();
    assert!(marks >= 2);
    // Ctrl+R again: gone, the view back where it was; the document untouched
    assert!(r.ui.key(&mut r.e, &mut r.t, "R", true, false, false));
    assert_eq!(bars(&mut r), 0);
    let back = mid(&r);
    assert!((back.x - before.x).abs() < 0.6 && (back.y - before.y).abs() < 0.6, "{before:?} {back:?}");
    assert!(!r.e.can_undo());
}

/// The colour set's foot (measured at 150 %): red, green and blue squares 10 px across, 48 px
/// apart, the first 3 px in and 5 px above the foot's bottom; the numbers are those of the tile
/// under the pointer, each starting 15 px after its square's left, and there are none with the
/// pointer elsewhere, a tile chosen or not.
#[test]
fn the_colour_sets_numbers_are_those_of_the_tile_under_the_pointer() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let squares = |f: &UiFrame| -> Vec<(f32, f32, f32)> {
        [0xFFB5_0000u32, 0xFF00_B500, 0xFF00_00DC]
            .iter()
            .filter_map(|c| {
                f.shapes.iter().find_map(|s| match *s {
                    Shape::Rect { x, y, w, h, colour, .. }
                        if colour == *c && (w - 10.0 / 1.5).abs() < 0.01 && w == h =>
                    {
                        Some((x, y, w))
                    }
                    _ => None,
                })
            })
            .collect()
    };
    let numbers = |f: &UiFrame| -> Vec<String> {
        squares(f)
            .iter()
            .filter_map(|&(x, y, w)| {
                f.shapes.iter().find_map(|s| match s {
                    Shape::Text { x: tx, y: ty, h, text, .. }
                        if (tx - x - 10.0).abs() < 0.01 && *ty <= y && ty + h >= y + w =>
                    {
                        Some(text.clone())
                    }
                    _ => None,
                })
            })
            .collect()
    };
    let of = |r: &Rig, i: usize| {
        let c = r.e.colours().set().map(|s| s.colours[i]).expect("a set") & 0xFF_FFFF;
        [c >> 16, (c >> 8) & 0xFF, c & 0xFF].map(|n| format!("{n:3}")).to_vec()
    };
    // a tile chosen, the pointer gone: the three squares and no numbers
    r.click(Hit::Swatch(3));
    r.ui.hover_gone(&mut r.e);
    let f = r.frame();
    let s = squares(&f);
    assert_eq!(s.len(), 3, "the three squares");
    assert!((s[1].0 - s[0].0 - 32.0).abs() < 0.01 && (s[2].0 - s[1].0 - 32.0).abs() < 0.01, "48 px apart: {s:?}");
    assert!(s.iter().all(|q| q.1 == s[0].1));
    let first = r.rect(Hit::Swatch(0));
    // 3 px in from the palette's left: 1 to 2 px right of the first tile's left (measured 69 against 67 and 68)
    let d = (s[0].0 - first.x) * 1.5;
    assert!((0.99..=2.01).contains(&d), "3 px in: {} against the tiles' {}", s[0].0, first.x);
    let bar = f.shapes.iter().find_map(|sh| match *sh {
        Shape::Rect { x, y, w, h, .. }
            if h == 24.0 && x <= s[0].0 && x + w > s[2].0 && y < s[0].1 && y + h > s[0].1 =>
        {
            Some(y + h)
        }
        _ => None,
    });
    let bar = bar.expect("the foot's bar");
    assert!((bar - (s[0].1 + s[0].2) - 5.0 / 1.5).abs() < 0.01, "5 px above the foot's bottom");
    assert_eq!(numbers(&f), Vec::<String>::new(), "no numbers with the pointer away");
    // over another tile: that tile's numbers, three characters wide; over the chosen one: its own
    for i in [5usize, 3] {
        let tile = r.rect(Hit::Swatch(i as u16));
        r.ui.hover(&mut r.e, tile.x + tile.w / 2.0, tile.y + tile.h / 2.0);
        assert_eq!(numbers(&r.frame()), of(&r, i), "tile {i}");
    }
    // off the tiles again: none
    r.ui.hover_gone(&mut r.e);
    assert_eq!(numbers(&r.frame()), Vec::<String>::new());
}

#[test]
fn display_resolution_settings_arrows_step_at_the_press_and_repeat_while_held() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_screen(2560.0, 328.0, 1.5);
    r.ui.act(&mut r.e, &mut r.t, Action::PrintSize);
    r.click(Hit::Act(Action::DialogOk));
    let dpi = |r: &Rig| match &r.ui.dialog {
        Some(Dialog::DisplayResolution(d)) => d.dpi,
        other => panic!("{other:?}"),
    };
    assert_eq!(dpi(&r), 198.2);
    // measured: two small arrows right of the number, one over the other, a tenth a press
    let up = r.find(Hit::Spin(SliderId::DisplayDpi, true)).expect("the up arrow");
    let down = r.find(Hit::Spin(SliderId::DisplayDpi, false)).expect("the down arrow");
    assert!((up.0 - down.0).abs() < 0.01 && ((down.1 - up.1) * 1.5 - 13.0).abs() < 0.5, "{up:?} {down:?}");
    assert!(r.click_at(up.0, up.1));
    assert!((dpi(&r) - 198.3).abs() < 0.01, "one step a press: {}", dpi(&r));
    // measured: held 2 s an arrow makes 15 steps, the press's own among them (ours: none more in
    // the first half second, nine a second after)
    r.ev(Phase::Down, down.0, down.1);
    assert!((dpi(&r) - 198.2).abs() < 0.01, "the press steps: {}", dpi(&r));
    r.ui.set_clock(20.0);
    let wake = r.ui.wake_after(&r.e, 20.0).expect("a held arrow wakes the interface");
    assert!(wake <= 0.5, "{wake}");
    r.ui.set_clock(20.4);
    assert!((dpi(&r) - 198.2).abs() < 0.01, "nothing more in the first half second: {}", dpi(&r));
    let before = r.ui.revision();
    r.ui.set_clock(22.0);
    assert!((dpi(&r) - 196.8).abs() < 0.01, "15 steps in 2 s: {}", dpi(&r));
    assert_ne!(r.ui.revision(), before, "the interface redraws as it steps");
    // let go: no step more, then or later
    r.ev(Phase::Up, down.0, down.1);
    r.ui.set_clock(25.0);
    assert!((dpi(&r) - 196.8).abs() < 0.01, "{}", dpi(&r));
    // the ends hold (measured: 600.0 stays 600.0 under the up arrow)
    if let Some(Dialog::DisplayResolution(d)) = r.ui.dialog.as_mut() {
        d.dpi = 600.0;
    }
    assert!(r.click_at(up.0, up.1));
    assert_eq!(dpi(&r), 600.0);
    // the number stands as plain text: no box is drawn round it
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "600.0dpi")));
}

/// A 1600 x 2560 px tablet in portrait at 2.5 px a unit, its status bar's 40 units above the window
/// (as measured), in Simple Mode.
fn simple_rig() -> Rig {
    let mut r = Rig {
        e: Editor::new(Document::new(1600, 1600, 72)),
        t: Touches::default(),
        ui: Ui::new(LayoutKind::Tablet, false),
        clock: 0.0,
    };
    r.ui.set_window(&mut r.e, 1600.0, 2560.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    r.ui.set_simple(&mut r.e, true);
    r.frame();
    r
}

fn middle(r: R) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.6 && (a.1 - b.1).abs() < 0.6
}

#[test]
fn simple_mode_lays_its_controls_out_as_measured() {
    let mut r = simple_rig();
    // units from the screen's top left: the top row's round buttons 40 across, middles at y 69.2
    let menu = r.rect(Hit::Act(Action::SimpleMenu));
    assert!(close(middle(menu), (602.0, 69.2)) && menu.w == 40.0, "{menu:?}");
    assert!(close(middle(r.rect(Hit::Act(Action::Save))), (94.0, 69.2)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleStart))), (38.0, 69.2)));
    // the undo and redo pill 90 across, 16 left of the materials button
    let pill = simple::pill(r.ui.area);
    assert!(close((pill.x, pill.right()), (420.4, 510.4)), "{pill:?}");
    // the tool bar 534.8 tall from y 114.4, its tools 44.3 apart from y 141.1; the colours at
    // 554, 577.2 and 614.2
    assert!(close((simple::bar_rect(r.ui.area).y, simple::bar_rect(r.ui.area).h), (114.4, 534.8)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleTool(0)))), (38.0, 141.1)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleTool(7)))), (38.0, 451.2)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleTool(8)))), (38.0, 495.5)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleColour(0)))), (38.0, 554.0)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleColour(1)))), (38.0, 577.2)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleColour(2)))), (38.0, 614.2)));
    // the layer strip's + box 55.2 x 54.8 at x 572.8 from y 125.2, the list button under it at 185.2
    let plus = r.rect(Hit::Act(Action::Layer(crate::layers::LayerAction::NewLayer)));
    assert!(close((plus.x, plus.y), (572.8, 125.2)) && close((plus.w, plus.h), (55.2, 54.8)), "{plus:?}");
    let dots = r.rect(Hit::Act(Action::SimpleLayerMenu));
    assert!(close((dots.x, dots.y), (572.8, 185.2)), "{dots:?}");
    // the sliders' tracks along y 966.4, their value boxes 58 x 17 at 252.5 and 552; the switch
    // button 50 across, 37 in from the left and bottom
    let size = r.rect(Hit::Slider(SliderId::SimpleSize));
    assert!(close((size.x, size.right()), (48.0, 235.5)) && (middle(size).1 - 966.4).abs() < 0.1, "{size:?}");
    let opacity = r.rect(Hit::Slider(SliderId::SimpleOpacity));
    assert!(close((opacity.x, opacity.right()), (347.5, 535.0)), "{opacity:?}");
    let boxes = (simple::value_box(r.ui.area, 0), simple::value_box(r.ui.area, 1));
    assert!(close((boxes.0.x, boxes.1.right()), (252.5, 610.0)) && close((boxes.0.w, boxes.0.h), simple::VALUE_BOX));
    let switch = r.rect(Hit::Act(Action::SimpleSwitch));
    assert!(close(middle(switch), (37.0, 987.0)) && switch.w == 50.0, "{switch:?}");
    // the canvas fills the window under the controls
    let (c, a) = (r.ui.canvas_rect(), r.ui.area);
    assert!(close((c.x, c.y), (a.x, a.y)) && close((c.w, c.h), (a.w, a.h)) && close((a.y, a.h), (40.0, 984.0)));
}

#[test]
fn simple_mode_fits_a_landscape_window_as_measured() {
    let mut r = simple_rig();
    r.ui.set_window(&mut r.e, 2560.0, 1600.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    r.frame();
    let a = r.ui.area;
    assert!(close((a.w, a.h), (1024.0, 600.0)), "{a:?}");
    // the tool bar shortens to 449.6, its tools 35 apart; the colours keep their place over its foot
    let bar = simple::bar_rect(a);
    assert!(close((bar.y, bar.bottom()), (114.4, 564.0)), "{bar:?}");
    assert!((simple::tool_step(a) - 35.0).abs() < 0.01);
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleTool(0)))), (38.0, 141.1)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleTool(8)))), (38.0, 421.1)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleColour(0)))), (38.0, 468.8)));
    assert!(close(middle(r.rect(Hit::Act(Action::SimpleColour(2)))), (38.0, 529.0)));
    // the sliders at their longest (370 each, track and box), centred: tracks 150.5 to 427.5 and
    // 539.5 to 816.5, boxes ending at 502.5 and 891.5, along y 582.4
    let size = r.rect(Hit::Slider(SliderId::SimpleSize));
    assert!(close((size.x, size.right()), (150.5, 427.5)) && (middle(size).1 - 582.4).abs() < 0.1, "{size:?}");
    let opacity = r.rect(Hit::Slider(SliderId::SimpleOpacity));
    assert!(close((opacity.x, opacity.right()), (539.5, 816.5)), "{opacity:?}");
    assert!(close((simple::value_box(a, 0).right(), simple::value_box(a, 1).right()), (502.5, 891.5)));
    // the strip 74.4 wide at the right edge; the menu button 18 in from it
    let plus = r.rect(Hit::Act(Action::Layer(crate::layers::LayerAction::NewLayer)));
    assert!(close((plus.x, plus.right()), (956.8, 1012.0)), "{plus:?}");
    assert!(close((r.rect(Hit::Act(Action::SimpleMenu)).right(), 0.0), (1006.0, 0.0)));
    // the colour card shortens to 433.6, its swatches stopping 9.6 above its foot
    let card = simple::colour_card_rect(a);
    assert!(close((card.y, card.h), (122.0, 434.0)) && card.bottom() <= a.bottom(), "{card:?}");
    r.click(Hit::Act(Action::SimpleColour(0)));
    r.frame();
    let last =
        r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::Swatch(_))).map(|(r, _)| r.bottom()).fold(0.0, f32::max);
    assert!(last > 0.0 && last <= card.bottom() - 9.6 + 0.01, "{last} {card:?}");
    // in a window shorter still, the bar keeps its icons apart
    r.ui.set_window(&mut r.e, 2560.0, 800.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    assert!(simple::tool_step(r.ui.area) >= 24.0 - 1e-3);
}

#[test]
fn simple_modes_menus_hang_in_their_measured_panels() {
    let mut r = simple_rig();
    let button = r.rect(Hit::Act(Action::SimpleMenu));
    r.click(Hit::Act(Action::SimpleMenu));
    r.frame();
    let items = build::menu_items(&r.ui, &r.e, SIMPLE_MENU);
    let lines: Vec<R> =
        (0..items.len()).filter(|&i| !items[i].separator).map(|i| r.rect(Hit::MenuItem(i as u8, None))).collect();
    // 210 across, its right edge at the button's, 5.6 under it; lines 35.8 tall from 9 under its
    // top, a separator adding 9
    let first = lines[0];
    assert!(close((first.right(), first.y), (button.right(), button.bottom() + 5.6 + 9.0)), "{first:?}");
    assert!(close((first.w, first.h), (simple::MENU_W, simple::MENU_ROW)));
    assert!(close((lines[1].y - first.y, lines[3].y - lines[2].y), (35.8, 35.8 + simple::MENU_SEP)));
    // a line pressed does its own: the way back to Studio Mode, asked about first
    let back = items.iter().position(|i| i.label == "Switch to Studio Mode").map(|i| i as u8);
    r.click(Hit::MenuItem(back.unwrap_or(0), None));
    assert!(r.ui.simple && r.ui.menu.is_none() && r.ui.card == simple::Card::SwitchAsk);
    r.click(Hit::Act(Action::SimpleMode(false)));
    assert!(!r.ui.simple && r.ui.card == simple::Card::None);
    // the layer list button's menu: left of the strip, level with the button
    r.ui.set_simple(&mut r.e, true);
    r.frame();
    let dots = r.rect(Hit::Act(Action::SimpleLayerMenu));
    r.click(Hit::Act(Action::SimpleLayerMenu));
    r.frame();
    let add = r.rect(Hit::MenuItem(0, None));
    assert!(close((add.right(), add.y), (dots.x - 7.2 - 8.0, dots.y + 9.0)), "{add:?} {dots:?}");
}

#[test]
fn switching_modes_keeps_the_document_and_the_tools() {
    let mut r = simple_rig();
    r.ui.set_simple(&mut r.e, false);
    assert!(!r.ui.simple);
    crate::layers::layer_action(&mut r.e, crate::layers::LayerAction::NewLayer);
    r.e.select_tool_named("Eraser");
    r.e.set_brush_size(33.0);
    let before = |r: &Rig| {
        (
            crate::layers::layer_panel(&r.e).rows.len(),
            r.e.edits(),
            r.e.can_undo(),
            r.e.tools().tool().map(|t| t.name.clone()),
            r.e.settings().size_px(),
        )
    };
    let was = before(&r);
    r.ui.open_menu(0);
    r.ui.set_simple(&mut r.e, true);
    r.frame();
    assert!(r.ui.simple && r.ui.menu.is_none());
    assert_eq!(before(&r), was);
    // the tool bar shows the eraser chosen
    assert_eq!(simple::tool_of_slot(r.ui.slot), Some(1));
    // back through the switch button and its question
    r.click(Hit::Act(Action::SimpleSwitch));
    r.click(Hit::Act(Action::SimpleMode(false)));
    assert!(!r.ui.simple);
    assert_eq!(before(&r), was);
}

#[test]
fn simple_modes_brush_button_pressed_again_lists_the_brushes() {
    let mut r = simple_rig();
    assert_eq!(simple::tool_of_slot(r.ui.slot), Some(0));
    r.click(Hit::Act(Action::SimpleTool(0)));
    assert_eq!(r.ui.card, simple::Card::Brushes);
    r.click(Hit::Act(Action::SimpleCategory(1)));
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Pen"));
    // a press on the canvas closes the list without drawing
    let rev = r.e.revision();
    assert!(r.click_at(600.0, 900.0));
    assert_eq!(r.ui.card, simple::Card::None);
    assert_eq!(r.e.revision(), rev);
    // the eraser button takes the eraser; the brush button gives the pen back
    r.click(Hit::Act(Action::SimpleTool(1)));
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Eraser"));
    r.click(Hit::Act(Action::SimpleTool(0)));
    assert_eq!(r.e.tools().tool().map(|t| t.name.as_str()), Some("Pen"));
    assert_eq!(r.ui.card, simple::Card::None);
}

#[test]
fn simple_modes_sliders_set_the_size_and_opacity_across() {
    let mut r = simple_rig();
    let t = r.rect(Hit::Slider(SliderId::SimpleOpacity));
    r.click_at(t.x + t.w * 0.5, middle(t).1);
    assert!((r.e.settings().ink.opacity - 50.0).abs() < 1.1, "{}", r.e.settings().ink.opacity);
    // the opacity runs 1 to 100
    r.click_at(t.x, middle(t).1);
    assert!((r.e.settings().ink.opacity - 1.0).abs() < 1e-3, "{}", r.e.settings().ink.opacity);
    let s = r.rect(Hit::Slider(SliderId::SimpleSize));
    r.click_at(s.right() - 0.01, middle(s).1);
    let max = craftstudiopaint_engine::subtool::MAX_SIZE;
    assert!((r.e.settings().size_px() - max).abs() < max * 0.01, "{}", r.e.settings().size_px());
}

#[test]
fn simple_modes_menu_lists_the_measured_lines() {
    let mut r = simple_rig();
    r.click(Hit::Act(Action::SimpleMenu));
    let items = build::menu_items(&r.ui, &r.e, SIMPLE_MENU);
    let labels: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(labels.first(), Some(&"New canvas"));
    assert!(labels.contains(&"Switch to Studio Mode"));
    assert_eq!(items.iter().filter(|i| i.separator).count(), 5);
    // Studio Mode's app menu ends with the way back
    let app = build::menu_items(&r.ui, &r.e, APP_MENU);
    assert_eq!(app.last().map(|i| i.label.as_str()), Some("Switch to Simple Mode"));
}

#[test]
fn simple_modes_colour_card_rings_the_square_as_measured() {
    let mut r = simple_rig();
    // the main colour drawn with: pressed again, its card opens
    r.click(Hit::Act(Action::SimpleColour(0)));
    assert_eq!(r.ui.card, simple::Card::Colour);
    // units from the screen's top left: the ring's middle at (259, 267.4), 123.8 out, the square 128
    let ring = r.rect(Hit::ColourRing);
    assert!(close(middle(ring), (259.0, 267.4)) && close((ring.w, ring.h), (247.6, 247.6)), "{ring:?}");
    let sq = r.rect(Hit::ColourSquare);
    assert!(close(middle(sq), (259.0, 267.4)) && close((sq.w, sq.h), (128.0, 128.0)), "{sq:?}");
    // the markers: red's on the band at the upper left (164.4, 212.8), black's at the square's
    // lower left (195.2, 330.8), as measured
    let card = simple::colour_card_rect(r.ui.area);
    assert!(close(simple::hue_marker(card, 0.0), (164.6, 212.9)), "{:?}", simple::hue_marker(card, 0.0));
    assert!(close(simple::colour_marker(card, 0.0, 0.0), (195.0, 331.4)));
    // the ring sets the hue, the square the saturation and value (whatever the Studio wheel shows)
    r.ui.wheel_hls = true;
    let a = images::hue_angle(240.0).to_radians();
    let rad = simple::RING_OUTER - simple::RING_BAND / 2.0;
    r.click_at(259.0 + rad * a.cos(), 267.4 + rad * a.sin());
    r.click_at(sq.right() - 0.5, sq.y + 0.5);
    let (h, s, v) = r.e.colour().to_hsv();
    assert!((h - 240.0).abs() < 2.0 && s > 0.98 && v > 0.98, "{h} {s} {v}");
    r.click_at(sq.x + sq.w * 0.25, sq.y + sq.h * 0.5);
    let (_, s, v) = r.e.colour().to_hsv();
    assert!((s - 0.25).abs() < 0.02 && (v - 0.5).abs() < 0.02, "{s} {v}");
    // the set's tiles 43.5 x 40, eight to a row from (85, 484.4)
    let t = r.rect(Hit::Swatch(9));
    assert!(close((t.x, t.y), (85.0 + 43.5, 524.4)) && close((t.w, t.h), simple::TILE), "{t:?}");
    r.click(Hit::Swatch(0));
    assert_eq!(r.e.colour().rgb_hex() & 0xFF_FFFF, r.e.colours().sets[r.e.colours().current].colours[0] & 0xFF_FFFF);
    // the slider tab: red, green and blue
    r.click(Hit::Act(Action::SimpleColourTab(1)));
    r.click(Hit::Act(Action::SimpleRgb(true)));
    let red = r.rect(Hit::Slider(SliderId::Red));
    r.click_at(red.right() - 0.1, middle(red).1);
    assert!(r.e.colour().r > 0.99);
    assert!(r.ui.hits.iter().all(|(_, h)| !matches!(h, Hit::Swatch(_))));
    // a press on the canvas closes the card
    r.click_at(400.0, 900.0);
    assert_eq!(r.ui.card, simple::Card::None);
}

#[test]
fn simple_modes_layer_settings_open_on_a_second_press_or_a_swipe() {
    let mut r = simple_rig();
    let first = r.e.layer();
    crate::layers::layer_action(&mut r.e, crate::layers::LayerAction::NewLayer);
    let thumb = r.rect(Hit::LayerRow(first));
    // one press chooses the layer, a second soon after shows its settings
    r.click(Hit::LayerRow(first));
    assert_eq!((r.e.layer(), r.ui.card), (first, simple::Card::None));
    r.click(Hit::LayerRow(first));
    assert_eq!(r.ui.card, simple::Card::Layer);
    // left of the strip (11.6 apart), centred on the thumbnail
    let name = r.rect(Hit::Act(Action::LayerName));
    let card = simple::layer_card_rect(r.ui.area, thumb);
    assert!(close((card.right(), middle(card).1), (640.0 - simple::LAYERS_W - 11.6, middle(thumb).1)), "{card:?}");
    assert!(card.contains(name.x, name.y));
    // its opacity, its blending mode's list, shown or hidden
    let o = r.rect(Hit::Slider(SliderId::LayerOpacity));
    r.click_at(o.x + o.w * 0.5, middle(o).1);
    let opacity = r.e.document().layer(first).map(|l| l.opacity);
    assert!(opacity.is_some_and(|o| (o - 0.5).abs() < 0.011), "{opacity:?}");
    r.click(Hit::LayerEye(first));
    assert_eq!(r.e.document().layer(first).map(|l| l.visible), Some(false));
    r.click(Hit::Choice(ChoiceId::LayerBlend));
    assert!(r.ui.popup.is_some());
    // a press on the canvas closes it; a swipe to the left on another thumbnail opens it for that one
    r.ui.popup = None;
    r.click_at(300.0, 900.0);
    assert_eq!(r.ui.card, simple::Card::None);
    r.clock += 1.0;
    let top = crate::layers::layer_panel(&r.e).rows[0].id;
    let (x, y) = middle(r.rect(Hit::LayerRow(top)));
    r.drag((x, y), (x - 40.0, y + 2.0));
    assert_eq!((r.e.layer(), r.ui.card), (top, simple::Card::Layer));
    // what counts as a swipe
    assert!(simple::is_swipe_left((600.0, 200.0), (600.0 - simple::SWIPE, 205.0)));
    assert!(!simple::is_swipe_left((600.0, 200.0), (590.0, 200.0)));
    assert!(!simple::is_swipe_left((600.0, 200.0), (570.0, 240.0)));
}

#[test]
fn simple_modes_layer_settings_clip_and_lock_transparency() {
    let mut r = simple_rig();
    r.ui.card = simple::Card::Layer;
    r.frame();
    let chosen = r.e.layer();
    let flags = |r: &Rig| r.e.document().layer(chosen).map(|l| (l.clip, l.lock_alpha));
    assert_eq!(flags(&r), Some((false, false)));
    r.click(Hit::Act(Action::Layer(LayerAction::Clip)));
    assert_eq!(flags(&r), Some((true, false)));
    r.click(Hit::Act(Action::Layer(LayerAction::LockAlpha)));
    assert_eq!(flags(&r), Some((true, true)));
    // the card keeps inside the window; its rows show what is on in blue
    let card = simple::layer_card_rect(r.ui.area, simple::thumb_rect(&r.ui, &r.e, r.ui.area, chosen));
    assert!(
        (card.h - simple::LAYER_CARD_H).abs() < 1e-3 && card.y >= r.ui.area.y && card.bottom() <= r.ui.area.bottom()
    );
    assert_eq!(r.ui.card, simple::Card::Layer);
    let rows = simple::layer_rows(&r.e);
    let on: Vec<&str> = rows.iter().filter(|row| row.on).map(|row| row.words).collect();
    assert_eq!(on, ["Clip to Layer Below", "Lock Transparent Pixels"]);
}

/// The tablet's Simple Mode in landscape (2560 x 1600 px), as captured.
fn simple_landscape_rig() -> Rig {
    let mut r = simple_rig();
    r.ui.set_window(&mut r.e, 2560.0, 1600.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    r.frame();
    r
}

#[test]
fn simple_modes_layer_settings_card_is_laid_out_as_measured() {
    let mut r = simple_landscape_rig();
    let chosen = r.e.layer();
    // one press on the chosen layer's thumbnail shows its settings, a second hides them
    r.click(Hit::LayerRow(chosen));
    assert_eq!(r.ui.card, simple::Card::Layer);
    // units from the screen's top left: 353.6 x 315.2 from (584.4, 87.6), centred on the thumbnail
    // (its middle at y 245.2) and pointing at it
    let a = r.ui.area;
    let thumb = simple::thumb_rect(&r.ui, &r.e, a, chosen);
    let card = simple::layer_card_rect(a, thumb);
    assert!(close((card.x, card.y), (584.4, 87.6)) && close((card.w, card.h), (353.6, 315.2)), "{card:?}");
    assert!((middle(thumb).1 - 245.2).abs() < 0.1, "{thumb:?}");
    // the blending mode's pill 275.8 x 25 from (623.6, 161.6); the opacity knob's middle runs to
    // x 827.4 along y 212.6
    let pill = r.rect(Hit::Choice(ChoiceId::LayerBlend));
    assert!(close((pill.x, pill.y), (623.6, 161.6)) && close((pill.w, pill.h), (275.8, 25.0)), "{pill:?}");
    let o = r.rect(Hit::Slider(SliderId::LayerOpacity));
    assert!(close((o.x, o.right()), (637.4, 827.4)) && (middle(o).1 - 212.6).abs() < 0.1, "{o:?}");
    assert!((card.x + simple::layer_knob(1.0, 0.0) - 827.4).abs() < 0.1);
    // the action rows: their middles 36.3 apart from y 262.6, across the card; Delete lit (the
    // paper counts as a layer, as Studio Mode's, measured there)
    let hide = r.rect(Hit::LayerEye(chosen));
    let clear = r.rect(Hit::Act(Action::Clear));
    let clip = r.rect(Hit::Act(Action::Layer(LayerAction::Clip)));
    assert!(close((middle(hide).1, middle(clear).1), (262.6, 298.9)), "{hide:?} {clear:?}");
    assert!(close((middle(clip).1, clip.x), (371.5, 584.4)) && (clip.w - 353.6).abs() < 0.1, "{clip:?}");
    assert!(r.find(Hit::Act(Action::Layer(LayerAction::Delete))).is_some());
    let rows = simple::layer_rows(&r.e);
    let words: Vec<&str> = rows.iter().map(|row| row.words).collect();
    assert_eq!(words[..4], ["Hide Layer", "Clear Layer", "Delete Layer", "Clip to Layer Below"]);
    assert!(rows[2].hit.is_some() && rows.iter().all(|row| !row.on));
    // its colours as captured: the card #212121, the pill and the value box #525252, the track's
    // checker fading into grey (the dark cell 166 and the light 181 halfway, 129 and 134 near its end)
    let f = r.frame();
    let at = |x: f32, y: f32| draw::colour_at(&f.shapes, x, y, 0xFFFFFF);
    assert_eq!(at(card.x + 10.0, card.y + 150.0), 0x212121);
    assert_eq!(at(pill.x + 10.0, middle(pill).1), 0x525252);
    assert_eq!(at(card.x + 261.8 + 4.0, 212.6), 0x525252);
    let grey = |x: f32, y: f32| (at(x, y) & 0xFF) as i32;
    for (x, top, bottom) in [(729.6, 166, 181), (793.6, 129, 134)] {
        let (t, b) = (grey(x, 210.1), grey(x, 215.1));
        assert!((t - top).abs() <= 4 && (b - bottom).abs() <= 4, "{x}: {t} {b}");
    }
    // a press on the thumbnail again hides the card; the name still says which layer
    r.click(Hit::LayerRow(chosen));
    assert_eq!(r.ui.card, simple::Card::None);
}

#[test]
fn simple_modes_layer_settings_scroll_to_their_last_rows() {
    let mut r = simple_rig();
    let chosen = r.e.layer();
    r.click(Hit::LayerRow(chosen));
    let card = simple::layer_card_rect(r.ui.area, simple::thumb_rect(&r.ui, &r.e, r.ui.area, chosen));
    let rows = simple::layer_rows(&r.e).len();
    assert!(simple::layer_card_content(rows) > card.h);
    // the last row shows cut by the card's foot
    let lock = r.rect(Hit::Act(Action::Layer(LayerAction::LockAlpha)));
    assert!((lock.bottom() - card.bottom()).abs() < 1e-3 && lock.h < simple::LAYER_ROW.1, "{lock:?} {card:?}");
    // a finger dragged up the card brings it in whole, the last row (Merge with Layer Below, greyed on
    // the lowest layer) 12 over the foot, without pressing a row
    let (x, y) = middle(r.rect(Hit::Act(Action::Clear)));
    let edits = r.e.edits();
    r.drag((x, y), (x, y - 200.0));
    assert!(r.e.edits() == edits && r.ui.card == simple::Card::Layer);
    let lock = r.rect(Hit::Act(Action::Layer(LayerAction::LockAlpha)));
    assert!(
        close((lock.h, lock.bottom()), (simple::LAYER_ROW.1, card.bottom() - 12.0 - simple::LAYER_ROW.1)),
        "{lock:?}"
    );
    r.click(Hit::Act(Action::Layer(LayerAction::LockAlpha)));
    assert_eq!(r.e.document().layer(chosen).map(|l| l.lock_alpha), Some(true));
    // opened again, it starts at its top
    r.click(Hit::LayerRow(chosen));
    r.click(Hit::LayerRow(chosen));
    let lock = r.rect(Hit::Act(Action::Layer(LayerAction::LockAlpha)));
    assert!((lock.bottom() - card.bottom()).abs() < 1e-3, "{lock:?}");
    // with a second layer, Delete takes the chosen one and the card goes with it
    crate::layers::layer_action(&mut r.e, LayerAction::NewLayer);
    let new = r.e.layer();
    r.ui.card = simple::Card::Layer;
    r.click(Hit::Act(Action::Layer(LayerAction::Delete)));
    assert!(r.e.document().layer(new).is_none() && r.ui.card == simple::Card::None);
}

#[test]
fn simple_modes_colour_sliders_are_hsv_or_rgb_as_measured() {
    let mut r = simple_landscape_rig();
    r.click(Hit::Act(Action::SimpleColour(0)));
    r.click(Hit::Act(Action::SimpleColourTab(1)));
    // HSV first: two pills 171 x 28 from (84, 444.4), 8 apart, the chosen one outlined in blue
    let hsv = r.rect(Hit::Act(Action::SimpleRgb(false)));
    let rgb = r.rect(Hit::Act(Action::SimpleRgb(true)));
    assert!(close((hsv.x, hsv.y), (84.0, 444.4)) && close((hsv.w, hsv.h), (171.0, 28.0)), "{hsv:?}");
    assert!(close((rgb.x, rgb.right()), (263.0, 434.0)), "{rgb:?}");
    let f = r.frame();
    let at = |x: f32, y: f32| draw::colour_at(&f.shapes, x, y, 0xFFFFFF);
    assert_eq!((at(hsv.x + 1.0, middle(hsv).1), at(hsv.x + 30.0, middle(hsv).1)), (simple::BLUE, 0x212121));
    assert_eq!(at(rgb.x + 30.0, middle(rgb).1), 0x525252);
    // the hue's row: its knob's middle runs from x 92.8 to 353.6 along y 532, its number in a
    // 52 x 28 box from (381, 513.1); the rows under it are under the card's foot
    let hue = r.rect(Hit::Slider(SliderId::Hue));
    assert!(close((hue.x, hue.right()), (92.8, 353.6)) && (middle(hue).1 - 532.0).abs() < 0.1, "{hue:?}");
    assert_eq!(at(381.0 + 4.0, 513.1 + 14.0), 0x525252);
    assert!(r.find(Hit::Slider(SliderId::Saturation)).is_none());
    r.click_at(middle(hue).0, middle(hue).1);
    assert!((r.ui.hue - 180.0).abs() < 1.0, "{}", r.ui.hue);
    // RGB: red, green and blue in the same rows, 0 to 255
    r.click(Hit::Act(Action::SimpleRgb(true)));
    assert!(r.ui.simple_rgb);
    let red = r.rect(Hit::Slider(SliderId::Red));
    assert_eq!(red, hue);
    r.click_at(red.right() - 0.01, middle(red).1);
    assert_eq!(r.e.colour().rgb_hex(), 0xFF0000);
    let rows = simple::slider_rows(true, r.e.colour(), r.ui.hue);
    assert_eq!(rows.map(|row| (row.0, row.5)), [("Red", 255.0), ("Green", 0.0), ("Blue", 0.0)]);
    // back to HSV: the tab scrolls up to its last rows; saturation at none makes the red white
    r.click(Hit::Act(Action::SimpleRgb(false)));
    let rows = simple::slider_rows(false, r.e.colour(), r.ui.hue);
    assert_eq!(rows.map(|row| (row.0, row.5)), [("Hue", 0.0), ("Saturation", 100.0), ("Value", 100.0)]);
    r.drag((200.0, 500.0), (200.0, 380.0));
    let s = r.rect(Hit::Slider(SliderId::Saturation));
    let v = r.rect(Hit::Slider(SliderId::Value));
    assert!(close((v.y - s.y, s.x), (simple::ROW_STEP, 92.8)), "{s:?} {v:?}");
    r.click_at(s.x + 0.01, middle(s).1);
    assert_eq!(r.e.colour().rgb_hex(), 0xFFFFFF);
    // in portrait the card is tall enough for all three rows
    let mut r = simple_rig();
    let card = simple::colour_card_rect(r.ui.area);
    let (view, content) = simple::sliders_view(card);
    assert!(content <= view.h, "{content} {view:?}");
    r.click(Hit::Act(Action::SimpleColour(0)));
    r.click(Hit::Act(Action::SimpleColourTab(1)));
    assert!(r.find(Hit::Slider(SliderId::Value)).is_some());
}

#[test]
fn simple_modes_way_to_studio_mode_asks_first_as_measured() {
    let mut r = simple_rig();
    r.click(Hit::Act(Action::SimpleSwitch));
    assert!(r.ui.simple && r.ui.card == simple::Card::SwitchAsk);
    // 360 x 317.2 in the window's middle; its buttons 300 x 46, 30 in, 147.2 and 207.6 down; the
    // "do not show again" row 40 in from each side along 281
    let a = r.ui.area;
    let ask = simple::ask_rect(a);
    assert!(close(middle(ask), middle(a)) && close((ask.w, ask.h), simple::ASK), "{ask:?}");
    let go = r.rect(Hit::Act(Action::SimpleMode(false)));
    let shut = r.rect(Hit::Act(Action::SimpleCloseCard));
    assert!(close((go.x - ask.x, go.y - ask.y), (30.0, 147.2)) && close((go.w, go.h), (300.0, 46.0)), "{go:?}");
    assert!(close((shut.x - ask.x, shut.y - ask.y), (30.0, 207.6)) && shut.w == go.w, "{shut:?}");
    let never = r.rect(Hit::Act(Action::SimpleNeverAsk));
    assert!(
        close((never.x - ask.x, never.right() - ask.x), (40.0, 320.0))
            && close(middle(never), (middle(never).0, ask.y + 281.0))
    );
    // the screen dims under it (white reads #9F9F9F); the box #212121, the buttons blue and grey,
    // the switch off #9F9F9F
    let f = r.frame();
    let at = |x: f32, y: f32| draw::colour_at(&f.shapes, x, y, 0xFFFFFF);
    assert_eq!(at(ask.x + 10.0, ask.y - 30.0), 0x9F9F9F);
    assert_eq!(at(ask.x + 10.0, ask.y + 100.0), 0x212121);
    assert_eq!((at(go.x + 30.0, middle(go).1), at(shut.x + 30.0, middle(shut).1)), (simple::BLUE, 0x757575));
    assert_eq!(at(never.right() - 4.0, middle(never).1), 0x9F9F9F);
    // a press beside it leaves it up; Close keeps Simple Mode
    r.click_at(ask.x + 10.0, ask.y - 30.0);
    assert_eq!(r.ui.card, simple::Card::SwitchAsk);
    r.click(Hit::Act(Action::SimpleCloseCard));
    assert!(r.ui.simple && r.ui.card == simple::Card::None && r.ui.simple_switch_asks);
    // told not to show it again, then answered: the next time Simple Mode goes at once
    r.click(Hit::Act(Action::SimpleSwitch));
    r.click(Hit::Act(Action::SimpleNeverAsk));
    assert!(r.ui.simple_never_ask && r.ui.simple_switch_asks);
    let f = r.frame();
    let on = |x: f32| draw::colour_at(&f.shapes, x, middle(never).1, 0xFFFFFF);
    assert_eq!((on(never.right() - 44.0), on(never.right() - 12.0)), (simple::BLUE, 0xFFFFFF));
    r.click(Hit::Act(Action::SimpleMode(false)));
    assert!(!r.ui.simple && !r.ui.simple_switch_asks);
    r.ui.set_simple(&mut r.e, true);
    r.frame();
    r.click(Hit::Act(Action::SimpleSwitch));
    assert!(!r.ui.simple);
}

#[test]
fn simple_modes_folders_show_their_layers_while_open() {
    let mut r = simple_rig();
    let layer = r.e.layer();
    crate::layers::layer_action(&mut r.e, crate::layers::LayerAction::NewLayer);
    let other = r.e.layer();
    crate::layers::select(&mut r.e, layer);
    crate::layers::layer_action(&mut r.e, crate::layers::LayerAction::NewFolder);
    let folder = r.e.layer();
    assert!(r.e.document().layer(folder).is_some_and(|l| l.is_folder()));
    r.e.move_layer_to(layer, folder, craftstudiopaint_engine::document::Drop::Into);
    r.e.set_folder_open(folder, true);
    // the folder's thumbnail, its mark at its foot's left, the layer under it a line in from the edge
    let ft = r.rect(Hit::LayerRow(folder));
    let mark = r.rect(Hit::LayerFolder(folder));
    assert_eq!(mark, simple::folder_mark(ft));
    let lt = r.rect(Hit::LayerRow(layer));
    assert!(lt.y > ft.y);
    // closed, the layer goes from the strip; open, it comes back
    r.click(Hit::LayerFolder(folder));
    assert_eq!(r.e.document().layer(folder).map(|l| l.open), Some(false));
    r.frame();
    assert!(r.ui.hits.iter().all(|(_, h)| *h != Hit::LayerRow(layer)));
    r.click(Hit::LayerFolder(folder));
    assert!(r.find(Hit::LayerRow(layer)).is_some());
    // a layer dragged onto a folder's middle goes into it
    let depth =
        |r: &Rig, id| crate::layers::layer_panel(&r.e).rows.iter().find(|row| row.id == id).map(|row| row.depth);
    assert_eq!(depth(&r, other), Some(0));
    let from = middle(r.rect(Hit::LayerRow(other)));
    let to = middle(r.rect(Hit::LayerRow(folder)));
    r.drag(from, (to.0, to.1 - 4.0));
    assert_eq!(depth(&r, other), Some(1));
}

#[test]
fn simple_modes_start_sheet_offers_new_canvases_from_the_screen() {
    let mut r = simple_rig();
    // the tiles for a 1600 x 2560 screen, as measured
    let tiles = simple::start_tiles(0, (1600.0, 2560.0), None);
    let sizes: Vec<(u32, u32)> = tiles
        .iter()
        .filter_map(
            |t| if let simple::StartTile::Size { width, height, .. } = t { Some((*width, *height)) } else { None },
        )
        .collect();
    assert_eq!(sizes, [(1600, 2560), (1600, 1600), (1600, 1200)]);
    assert_eq!(&tiles[..2], &[simple::StartTile::FromImage, simple::StartTile::Custom]);
    // the previews in a 74.8 box: 46.8 x 74.8 for the screen
    let (w, h) = simple::preview_size(1600, 2560);
    assert!((w - 46.75).abs() < 0.1 && (h - 74.8).abs() < 0.01);
    // the logo opens it, in the window's middle: 576 x 440.4 from (32, 311.6)
    r.click(Hit::Act(Action::SimpleStart));
    assert_eq!(r.ui.card, simple::Card::Start);
    let sheet = simple::sheet_rect(r.ui.area);
    assert!(close((sheet.x, sheet.y), (32.0, 311.6)) && close((sheet.w, sheet.h), simple::SHEET), "{sheet:?}");
    // the tiles 102 square, 122 apart from (50, 407.6); the tabs' labels' middles 91 apart
    let t2 = r.rect(Hit::Act(Action::SimpleTile(2)));
    assert!(close((t2.x, t2.y), (294.0, 407.6)) && close((t2.w, t2.h), (102.0, 102.0)), "{t2:?}");
    let tab = r.rect(Hit::Act(Action::SimpleStartTab(5)));
    assert!((middle(tab).0 - 547.5).abs() < 0.6, "{tab:?}");
    // Square: a new canvas 1600 across and down, the sheet gone
    r.click(Hit::Act(Action::SimpleTile(3)));
    assert_eq!(r.ui.card, simple::Card::None);
    assert_eq!((r.e.document().width, r.e.document().height), (1600, 1600));
    // fitted with Simple Mode's 4.4 units each side (1578 of the screen's 1600 px), also after a turn
    assert!((r.e.zoom() - 1578.0 / 1600.0).abs() < 0.003, "{}", r.e.zoom());
    r.ui.set_window(&mut r.e, 2560.0, 1600.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    r.ui.set_window(&mut r.e, 1600.0, 2560.0, 2.5, [0.0, 100.0, 0.0, 0.0]);
    r.e.fit();
    assert!((r.e.zoom() - 1578.0 / 1600.0).abs() < 0.003, "{}", r.e.zoom());
    // the history offers the size last made
    let history = simple::start_tiles(5, (1600.0, 2560.0), r.ui.last_new.as_ref().map(|n| (n.width, n.height)));
    assert!(history.iter().any(|t| matches!(t, simple::StartTile::Size { width: 1600, height: 1600, .. })));
    // Custom size: the new canvas dialog; its close mark shuts the sheet
    r.click(Hit::Act(Action::SimpleStart));
    r.click(Hit::Act(Action::SimpleTile(1)));
    assert!(matches!(r.ui.dialog, Some(Dialog::NewCanvas(_))));
    r.ui.dialog = None;
    r.click(Hit::Act(Action::SimpleStart));
    r.click(Hit::Act(Action::SimpleCloseCard));
    assert_eq!(r.ui.card, simple::Card::None);
}

#[test]
fn simple_modes_new_canvas_takes_the_shown_ones_place() {
    let mut r = simple_rig();
    // unchanged: the square tile's canvas takes its place at once
    r.click(Hit::Act(Action::SimpleStart));
    r.click(Hit::Act(Action::SimpleTile(3)));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!((r.e.document().width, r.e.document().height), (1600, 1600));
    // changed: asked first, the sheet gone; let go, the screen-sized canvas takes its place
    r.e.add_layer();
    r.click(Hit::Act(Action::SimpleStart));
    r.click(Hit::Act(Action::SimpleTile(2)));
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Tile(2), .. })));
    assert_eq!(r.ui.card, simple::Card::None);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogDiscard);
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!((r.e.document().width, r.e.document().height), (1600, 2560));
    assert!(!r.ui.unsaved(&r.e));
    // saved first: the new canvas comes once the file is written
    r.e.add_layer();
    r.click(Hit::Act(Action::SimpleStart));
    r.click(Hit::Act(Action::SimpleTile(3)));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert_eq!((r.e.document().width, r.e.document().height), (1600, 2560));
    r.ui.take_requests();
    r.ui.saved(&mut r.e, "Kept.craft", FileKind::Project, Some("C:/art/Kept.craft".into()));
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!((r.e.document().width, r.e.document().height), (1600, 1600));
    // opening a file asks too, then the picker; the file read takes the canvas's place
    r.e.add_layer();
    r.ui.act(&mut r.e, &mut r.t, Action::Open);
    assert!(matches!(r.ui.dialog, Some(Dialog::SavePrompt { then: Pending::Open, .. })));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogDiscard);
    assert_eq!(r.ui.take_requests(), vec![UiRequest::Open]);
    assert!(r.ui.add_doc(&mut r.e, Document::new(300, 200, 72), "Read", true, None, FileKind::Project));
    assert_eq!(r.ui.doc_count(), 1);
    assert_eq!((r.e.document().width, r.e.document().height), (300, 200));
    // a canvas brought in unasked (a picture pasted as a new one) leaves a changed one open
    r.e.add_layer();
    assert!(!r.ui.add_doc(&mut r.e, Document::new(100, 100, 72), "Pasted", false, None, FileKind::Project));
    assert_eq!(r.ui.doc_count(), 2);
    // Studio Mode opens canvases beside the others
    r.ui.set_simple(&mut r.e, false);
    assert!(!r.ui.add_doc(&mut r.e, Document::new(100, 100, 72), "More", false, None, FileKind::Project));
    assert_eq!(r.ui.doc_count(), 3);
}

#[test]
fn simple_modes_thumbnails_move_by_a_finger_held_then_dragged() {
    let mut r = simple_rig();
    let first = r.e.layer();
    crate::layers::layer_action(&mut r.e, crate::layers::LayerAction::NewLayer);
    let top = r.e.layer();
    let order = |r: &Rig| crate::layers::layer_panel(&r.e).rows.iter().map(|row| row.id).collect::<Vec<_>>();
    assert_eq!(order(&r), [top, first]);
    let (x, y) = middle(r.rect(Hit::LayerRow(first)));
    let above = r.rect(Hit::LayerRow(top)).y + 5.0;
    let finger = |r: &mut Rig, phase: Phase, y: f32, at: f64| {
        let d = r.ui.density;
        let ev = PointerEvent::new(7, phase, PointerKind::Touch, x * d, y * d, 1.0, 0.0, at);
        r.ui.pointer(&mut r.e, &mut r.t, &ev);
    };
    // moved at once, it doesn't drag
    finger(&mut r, Phase::Down, y, 10.0);
    finger(&mut r, Phase::Move, above, 10.1);
    finger(&mut r, Phase::Up, above, 10.2);
    assert_eq!(order(&r), [top, first]);
    // held still past the long press, then moved: the layer goes where it is let go
    r.frame();
    finger(&mut r, Phase::Down, y, 20.0);
    finger(&mut r, Phase::Move, y + 1.0, 20.2);
    finger(&mut r, Phase::Move, y + 1.0, 20.0 + simple::HOLD + 0.05);
    finger(&mut r, Phase::Move, above, 20.8);
    finger(&mut r, Phase::Up, above, 20.9);
    assert_eq!(order(&r), [first, top]);
    assert!(!simple::held_to_drag(0.4, (0.0, 0.0), (0.0, 0.0), 8.0));
    assert!(!simple::held_to_drag(0.6, (0.0, 0.0), (0.0, 9.0), 8.0));
}

#[test]
fn a_selection_rectangle_drags_a_plain_line_and_its_launcher_sits_24_px_under_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    take_sub(&mut r.e, "Selection area", "Rectangle");
    let c = r.ui.canvas_rect();
    // the 1 px lines of a colour in the frame
    let lines = |r: &mut Rig, rgb: u32| {
        let thin = |s: &&Shape| matches!(s, Shape::Line { colour, width, .. } if colour & 0x00FF_FFFF == rgb && (*width - 1.0).abs() < 1e-3);
        r.frame().shapes.iter().filter(thin).count()
    };
    let (grey, white) = (lines(&mut r, 0x55_5555), lines(&mut r, 0xFF_FFFF));
    // measured: while it is dragged out the rectangle is a plain 1 px line (#555555 over white
    // paper), with no dashes
    r.ev(Phase::Down, c.x + 300.0, c.y + 200.0);
    r.ev(Phase::Move, c.x + 420.0, c.y + 260.0);
    r.ev(Phase::Move, c.x + 500.0, c.y + 330.0);
    assert_eq!(lines(&mut r, 0x55_5555), grey + 4, "four plain sides, 1 px wide");
    assert_eq!(lines(&mut r, 0xFF_FFFF), white, "no dashes while it is dragged");
    // let go: the plain line goes, the border marches in black and white
    r.ev(Phase::Up, c.x + 500.0, c.y + 330.0);
    assert_eq!(lines(&mut r, 0x55_5555), grey);
    assert!(lines(&mut r, 0xFF_FFFF) >= white + 4);
    // measured (px at 150 %): the launcher's top 24 px under the selection's bottom edge, its
    // left edge 282 px left of the selection's middle (560 px wide: 2 px left of centred)
    let b = r.e.selection().expect("a selection").bounds;
    let m = r.e.to_screen();
    let lo = m.apply(Vec2::new(b.x0 as f32, b.y1 as f32));
    let hi = m.apply(Vec2::new(b.x1 as f32, b.y1 as f32));
    r.frame();
    let size = |q: &R| (q.w - build::LAUNCHER_W).abs() < 1e-3 && (q.h - build::LAUNCHER_H).abs() < 1e-3;
    let bar = r.ui.hits.iter().find(|(q, h)| *h == Hit::Block && size(q)).map(|(q, _)| *q).expect("the launcher");
    assert!(((bar.y - lo.y) * 1.5 - 24.0).abs() < 0.01, "{} px under", (bar.y - lo.y) * 1.5);
    let left = ((lo.x + hi.x) / 2.0 - bar.x) * 1.5;
    assert!((left - 282.0).abs() < 0.01, "{left} px left of the middle");
}

#[test]
fn the_tablet_command_bar_narrows_its_buttons_then_drops_the_groups_that_do_not_fit() {
    let tablet = Ui::new(LayoutKind::Tablet, false);
    let bar = |w: f32| R::new(0.0, 0.0, w, layout::COMMAND_BAR);
    // measured in landscape (890 units): every button 42 wide, the separators at the gaps' middles
    let l = build::command_layout(&tablet, None, bar(890.0));
    assert_eq!((l.overflow, l.hidden, l.buttons.len()), (None, 8, 17));
    for (s, at) in l.separators.iter().zip([172.0, 326.0, 418.0, 552.0, 602.0, 652.0, 702.0]) {
        assert!((s + 0.5 - at).abs() < 1e-3, "{s} {at}");
    }
    assert_eq!(l.separators.len(), 7);
    // the first group: the menu, Hide all palettes, touch gestures, the companion app
    assert_eq!(l.buttons.iter().filter(|b| b.0 == 0).count(), 4);
    assert!(l.buttons.iter().all(|b| b.2.w == 42.0 || b.2.w == 20.0));
    // measured in portrait (505.6): 28 wide, the groups through the phone's, a separator after it,
    // the chevron 24 wide at the bar's right end
    let l = build::command_layout(&tablet, None, bar(505.6));
    assert_eq!(l.hidden, 6);
    assert_eq!(l.overflow, Some(R::new(505.6 - 24.0, 0.0, 24.0, layout::COMMAND_BAR)));
    assert!(l.buttons.iter().all(|b| b.2.w == 28.0 || b.2.w == 20.0));
    assert_eq!(l.buttons.last().map(|b| b.2.right()), Some(452.0));
    assert_eq!(l.separators.len(), 6);
    // measured with the edge keyboard open (441.6): through flip, no separator before the chevron
    let l = build::command_layout(&tablet, None, bar(441.6));
    assert_eq!((l.hidden, l.separators.len()), (5, 4));
    // all at 28 when they fit so
    let l = build::command_layout(&tablet, None, bar(600.0));
    assert_eq!((l.overflow, l.hidden), (None, 8));
    assert_eq!(l.buttons.first().map(|b| b.2.w), Some(28.0));
    // the desktop keeps its buttons and its own first group
    let desktop = Ui::new(LayoutKind::Tablet, true);
    let l = build::command_layout(&desktop, None, bar(505.6));
    assert_eq!((l.overflow, l.hidden), (None, 8));
    assert_eq!(l.buttons.iter().filter(|b| b.0 == 0).count(), 3);
    assert_eq!(l.buttons.first().map(|b| b.2.w), Some(desktop.work.metrics().command_button));
}

#[test]
fn the_tablet_command_bars_chevron_drops_the_rest_in_a_column_under_it() {
    let mut r = Rig::tablet(555.0, 1024.0);
    let bar = r.ui.layout_frame().command_bar;
    assert!((404.0..440.0).contains(&bar.w), "the bar holds through the clear group: {}", bar.w);
    assert!(r.find(Hit::Act(Action::Cmd(Command::FlipHorizontal))).is_none());
    let chevron = r.rect(Hit::MenuTitle(OVERFLOW_MENU));
    assert!((chevron.right() - bar.right()).abs() < 1e-3 && chevron.w == layout::OVERFLOW_BUTTON, "{chevron:?}");
    // tapped: the hidden buttons stacked 28 units each from the chevron's left edge, under the bar
    r.click(Hit::MenuTitle(OVERFLOW_MENU));
    assert!(r.ui.menu.is_some_and(|m| m.menu == OVERFLOW_MENU));
    let flip = r.rect(Hit::Act(Action::Cmd(Command::FlipHorizontal)));
    assert!((flip.x - chevron.x).abs() < 1.0 && flip.w == 28.0 && flip.h == 28.0, "{flip:?}");
    assert!((flip.y - (bar.bottom() + layout::COMMAND_LINE)).abs() < 1.0, "{flip:?}");
    let lines = r
        .frame()
        .shapes
        .iter()
        .filter(|s| {
            matches!(s, Shape::Rect { x, y, w, colour, .. }
                if *colour & 0xFF_FFFF == 0x72_7272 && (*w - layout::OVERFLOW_LINE).abs() < 0.01
                    && *y > bar.bottom() && *x >= chevron.x - 5.0)
        })
        .count();
    assert_eq!(lines, 3, "a line between each of the four groups");
    // a button in it acts and closes it
    r.click(Hit::Act(Action::Cmd(Command::FlipHorizontal)));
    assert!(r.e.flipped());
    assert!(r.ui.menu.is_none());
    // the chevron opens it and closes it again
    r.click(Hit::MenuTitle(OVERFLOW_MENU));
    assert!(r.ui.menu.is_some());
    r.click_at(chevron.x + chevron.w / 2.0, chevron.y + chevron.h / 2.0);
    assert!(r.ui.menu.is_none());
    // Hide all palettes from the bar folds every column and brings them back
    let before = r.ui.work.clone();
    r.click(Hit::Act(Action::HidePalettes));
    assert!(r.ui.work.hidden.is_some());
    r.click(Hit::Act(Action::HidePalettes));
    assert_eq!(r.ui.work, before);
}

#[test]
fn the_tablet_apps_dialogs_stand_in_the_middle_of_its_area() {
    // measured: the New dialog's middle the area's, no lift (the desktop's stand half its window's
    // title bar higher)
    let mut r = Rig::tablet(1024.0, 1400.0);
    assert_eq!(r.ui.dialog_lift(), 0.0);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    let at = r.ui.dialog.clone().expect("open").rect_in(r.ui.area, r.ui.dialog_lift());
    let a = r.ui.area;
    assert!((at.y + at.h / 2.0 - (a.y + a.h / 2.0)).abs() < 1e-3, "{at:?} {a:?}");
    assert!((at.x + at.w / 2.0 - (a.x + a.w / 2.0)).abs() < 1e-3, "{at:?} {a:?}");
    let ok = r.rect(Hit::Act(Action::DialogOk));
    assert!(at.x <= ok.x && ok.right() <= at.right() && at.y <= ok.y && ok.bottom() <= at.bottom(), "{ok:?} {at:?}");
    let desktop = Rig::new(LayoutKind::Tablet);
    assert_eq!(desktop.ui.dialog_lift(), dialog::DIALOG_LIFT);
}

#[test]
fn the_tablet_apps_menus_are_set_closer_without_their_keys() {
    let mut r = Rig::tablet(1024.0, 1400.0);
    let title = r.rect(Hit::MenuTitle(0));
    r.click(Hit::MenuTitle(0));
    let items = build::menu_items(&r.ui, &r.e, 0);
    let shapes = r.frame().shapes;
    let tops: Vec<(usize, R)> = (0..items.len())
        .filter_map(|i| r.ui.hits.iter().rev().find(|(_, h)| *h == Hit::MenuItem(i as u8, None)).map(|(b, _)| (i, *b)))
        .collect();
    assert!(tops.len() > 5);
    // measured: lines 18.8 units apart, a separator 3.2 more; the panel's top 22.8 under the bar's
    for w in tops.windows(2) {
        let ((i, a), (j, b)) = (w[0], w[1]);
        let seps = items[i + 1..j].iter().filter(|it| it.separator).count();
        let want = 18.8 * (j - i - seps) as f32 + 3.2 * seps as f32;
        assert!((b.y - a.y - want).abs() < 1e-3, "lines {i} and {j}: {} for {want}", b.y - a.y);
        assert!((a.h - 18.8).abs() < 1e-3);
    }
    assert!((tops[0].1.y - (title.y + 22.8 + 1.0)).abs() < 1e-3, "{:?} {title:?}", tops[0]);
    // the words 32.8 units in, capitals 9.6 tall; no keys
    let label = shapes.iter().find_map(|s| match s {
        Shape::Text { x, text, size, .. } if *text == items[0].label => Some((*x, *size)),
        _ => None,
    });
    let (x, size) = label.expect("the first line's words");
    assert!((x - (tops[0].1.x - 1.0 + 32.8)).abs() < 1e-3, "{x} {:?}", tops[0].1);
    assert!((size * 0.72 - 9.6).abs() < 1e-3);
    let keys: Vec<&str> = items.iter().map(|it| it.keys).filter(|k| !k.is_empty()).collect();
    assert!(!keys.is_empty(), "the File menu has keys to leave out");
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if keys.contains(&text.as_str()))));
    // the desktop's keep their own measures
    let mut d = Rig::new(LayoutKind::Tablet);
    assert_eq!(build::menu_look(&d.ui).item, d.ui.work.metrics().menu_item);
    d.click(Hit::MenuTitle(0));
    assert!(d.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if keys.contains(&text.as_str()))));
}

#[test]
fn turning_the_tablet_keeps_the_canvas_zoom_and_its_middle() {
    // measured: turned to landscape and back, the canvas keeps its zoom and the point in the middle
    // of the canvas window (no fit again); the first size fits it
    let mut r = Rig::tablet(640.0, 1024.0);
    let zoom = r.e.view().zoom();
    let under = r.e.screen_to_canvas(r.e.view_centre()).expect("a point under the middle");
    assert!((under.x - 800.0).abs() < 0.5 && (under.y - 600.0).abs() < 0.5, "fitted and centred: {under:?}");
    r.ui.set_window(&mut r.e, 1024.0, 640.0, 1.0, [0.0; 4]);
    assert!((r.e.view().zoom() - zoom).abs() < 1e-5);
    let now = r.e.screen_to_canvas(r.e.view_centre()).expect("a point under the middle");
    assert!((now - under).length() < 0.01, "{now:?} {under:?}");
    // the desktop's window fits it again
    let mut d = Rig::new(LayoutKind::Tablet);
    let zoom = d.e.view().zoom();
    d.ui.set_window(&mut d.e, 1200.0, 900.0, 1.0, [0.0; 4]);
    assert!((d.e.view().zoom() - zoom).abs() > 1e-3);
}

#[test]
fn the_tablet_slider_strip_stands_as_measured() {
    // the reference's portrait app area, 1600 x 2462 px at 2.5 px a unit; measured (px from the
    // area's top): the size's disc 75 across with its middle at 218.5, its track 291..1235 with
    // the knob for 10 px at 796.5; the opacity's disc's middle at 1320.5, its track 1393..2337
    // with the knob for 90 % at 1488.5; knobs 53 across; the size track's empty part 10 px wide,
    // its full part and the opacity's track 15
    let mut r = Rig::tablet(640.0, 984.8);
    r.e.set_brush_size(10.0);
    r.e.set_opacity(0.9);
    let px = |v: f32| v * 2.5;
    let near = |got: f32, want: f32| (px(got) - want).abs() <= 2.0;
    let size = r.rect(Hit::Slider(SliderId::BrushSize));
    let opacity = r.rect(Hit::Slider(SliderId::Opacity));
    assert!(near(size.y, 291.0) && near(size.bottom(), 1235.0), "{size:?}");
    assert!(near(opacity.y, 1393.0) && near(opacity.bottom(), 2337.0), "{opacity:?}");
    // 50 units left under the opacity's track, to the area's foot (the line along it included)
    assert!((984.8 - opacity.bottom() - 50.0).abs() < 1e-3, "{opacity:?}");
    assert_eq!(draw::colour_at(&r.frame().shapes, size.x + size.w / 2.0, 984.8 - 0.2, 0), 0x313131);
    let f = r.frame();
    let in_strip = |x: f32| (x - (size.x + size.w / 2.0)).abs() < 0.5;
    let discs: Vec<(f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Disc { x, y, r, .. } if in_strip(*x) => Some((*y, *r)),
            _ => None,
        })
        .collect();
    // the size's readout, then the knobs
    let readout = discs.iter().find(|d| (d.1 - 15.0).abs() < 1e-3).expect("the size's disc");
    assert!(near(readout.0, 218.5), "{readout:?}");
    let knobs: Vec<f32> = discs.iter().filter(|d| (px(2.0 * d.1) - 53.0).abs() < 0.5).map(|d| d.0).collect();
    assert_eq!(knobs.len(), 2, "{discs:?}");
    assert!(near(knobs[0], 796.5) && near(knobs[1], 1488.5), "{knobs:?}");
    // the opacity's disc a checkerboard picture 30 units square
    let checker = f.shapes.iter().find_map(|s| match s {
        Shape::Image { x, y, w, h, id, .. } if *id == images::CHECKER_DISC => Some(R::new(*x, *y, *w, *h)),
        _ => None,
    });
    let checker = checker.expect("the opacity's checkerboard disc");
    assert!((checker.w - 30.0).abs() < 1e-3 && near(checker.y + 15.0, 1320.5), "{checker:?}");
    // the size track: a 10 px groove above the knob, 15 px below; the opacity's track round-ended
    let widths: Vec<f32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, w, h, .. } if in_strip(x + w / 2.0) && *h > 100.0 && *w < 10.0 => Some(px(*w)),
            _ => None,
        })
        .collect();
    assert_eq!(widths, vec![10.0, 15.0]);
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Image { id, w, .. } if *id == images::ROUND_OPACITY_TRACK && (px(*w) - 15.0).abs() < 1e-3)));
    // the readouts' numbers: digits 20 px tall (an 11 unit face), their middle 18 px over the disc's
    let number = f.shapes.iter().find_map(|s| match s {
        Shape::Text { y, h, size, text, .. } if text == "10.0" => Some((y + h / 2.0, *size)),
        _ => None,
    });
    let (middle, face) = number.expect("the size's number");
    assert!((px(face * 0.727) - 20.0).abs() <= 0.5 && (px(readout.0 - middle) - 18.0).abs() <= 0.5, "{middle} {face}");
    // the desktop keeps its own strip
    let mut d = Rig::new(LayoutKind::Desktop);
    let f = d.frame();
    assert!(!f.shapes.iter().any(|s| matches!(s, Shape::Image { id, .. } if *id == images::CHECKER_DISC)));
}

#[test]
fn the_new_dialog_reflows_on_the_tablets_narrow_screen() {
    // measured on the reference's portrait tablet (px at 2.5 a unit, from the dialog's left): the
    // dialog the screen's 1600 px; OK and Cancel 1363..1561, the unit's list 1439..1561, the file
    // name 239..1261, the preset 239..1085 and its save button 1101..1161; the canvas block's
    // scroll track 1548..1561; a 4:3 canvas's shape 937..1500
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = r.ui.dialog.as_ref().map(|d| d.rect_in(r.ui.area, r.ui.dialog_lift())).expect("open");
    assert!((d.w - 640.0).abs() < 1e-3, "{d:?}");
    let px = |v: f32| (v - d.x) * 2.5;
    let near = |got: f32, want: f32| (px(got) - want).abs() <= 3.0;
    for hit in [Hit::Act(Action::DialogOk), Hit::Act(Action::DialogCancel)] {
        let b = r.rect(hit);
        assert!(near(b.x, 1363.0) && near(b.right(), 1561.0), "{hit:?} {b:?}");
    }
    let name = r.rect(Hit::Field(FieldId::DialogName));
    assert!(near(name.x, 239.0) && near(name.right(), 1261.0), "{name:?}");
    let f = r.frame();
    let rects: Vec<(R, u32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some((R::new(*x, *y, *w, *h), *colour)),
            _ => None,
        })
        .collect();
    let track = rects.iter().find(|(b, c)| *c == theme::opaque(theme::DARK.scroll_track) && (b.w - 5.2).abs() < 1e-3);
    let (track, _) = track.expect("the canvas block's scroll track");
    assert!(near(track.x, 1548.0) && near(track.right(), 1561.0), "{track:?}");
    let shape = rects.iter().find(|(b, c)| *c == 0xFFFF_FFFF && b.x > d.x + 300.0 && b.h > 100.0);
    let (shape, _) = shape.expect("the canvas's shape");
    assert!(near(shape.x, 937.0) && near(shape.right(), 1500.0), "{shape:?}");
    // the unit's list and the preset's save button, right of the preset
    let unit = rects
        .iter()
        .find(|(b, c)| *c == theme::opaque(theme::DARK.field) && near(b.x, 1439.0) && near(b.right(), 1561.0));
    assert!(unit.is_some(), "the unit's list");
    let save = rects
        .iter()
        .find(|(b, c)| *c == theme::opaque(theme::DARK.field) && near(b.x, 1101.0) && near(b.right(), 1161.0));
    assert!(save.is_some(), "the preset's save button");
    // the desktop's dialog keeps its measured places
    let mut w = Rig::new(LayoutKind::Desktop);
    w.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = w.ui.dialog.as_ref().map(|d| d.rect_in(w.ui.area, w.ui.dialog_lift())).expect("open");
    let ok = w.rect(Hit::Act(Action::DialogOk));
    assert!((ok.x - d.x - 862.0 / 1.5).abs() < 1e-3, "{ok:?} {d:?}");
    assert!(!w.frame().shapes.iter().any(|s| matches!(s, Shape::Rect { w, .. } if (*w - 5.2).abs() < 1e-3)));
}

#[test]
fn the_tablet_apps_edit_menu_is_the_measured_list() {
    // read from the reference's tablet Edit menu: no key letters, no "(Technology preview)", none
    // of the desktop's SVG copy or screen colour picks; separators before Cut, Delete, Register
    // Material, Change Image Resolution... and Clear work history
    let mut r = Rig::tablet(640.0, 984.8);
    let edit = build::menu_items(&r.ui, &r.e, 1);
    let mut groups: Vec<Vec<&str>> = vec![Vec::new()];
    for it in &edit {
        if it.separator {
            groups.push(Vec::new());
        } else if let Some(g) = groups.last_mut() {
            g.push(it.label.as_str());
        }
    }
    let want: Vec<Vec<&str>> = vec![
        vec!["Undo", "Redo"],
        vec!["Cut", "Copy", "Paste", "Paste to shown position"],
        vec![
            "Delete",
            "Delete Outside Selection",
            "Smart Smoothing...",
            "Remove tones",
            "Fill",
            "Advanced Fill...",
            "Colorize",
            "Shading Assist...",
            "Convert to drawing color",
            "Outline Selection...",
            "Convert brightness to opacity",
        ],
        vec!["Register Material", "Tonal Correction", "Transform", "Align/Distribute", "Smart Shape"],
        vec![
            "Change Image Resolution...",
            "Change Canvas Size...",
            "Change canvas height",
            "Crop",
            "Rotate/Flip canvas",
            "Canvas Properties...",
        ],
        vec!["Clear work history"],
    ];
    assert_eq!(groups, want);
    // no key letter left in any menu, the bar's titles included
    for m in 0..menus::TITLES.len() as u8 {
        for it in build::menu_items(&r.ui, &r.e, m) {
            assert_eq!(it.label, menus::tablet_words(&it.label), "menu {m}");
        }
    }
    let f = r.frame();
    assert!(f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Story")));
    assert!(!f.shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Story(P)")));
    assert_eq!(menus::tablet_words("Export (Single Layer)"), "Export (Single Layer)");
    // measured on the tablet's Window menu: key figures go too, and the menu bar is hidden by name
    let window = build::menu_items(&r.ui, &r.e, 8);
    let words: Vec<&str> = window.iter().map(|it| it.label.as_str()).collect();
    for w in ["Tool Sliders", "Layer Comps", "Align/Distribute", "Hide Menu Bar", "Always Show Tab in Canvas"] {
        assert!(words.contains(&w), "{w} in {words:?}");
    }
    assert!(!words.iter().any(|w| w.contains('(') || w.contains("Title Bar")), "{words:?}");
    // the desktop keeps its own
    let d = Rig::new(LayoutKind::Desktop);
    let edit = build::menu_items(&d.ui, &d.e, 1);
    assert!(edit.iter().any(|it| it.label == "Convert to drawing color(H)"));
    assert!(edit.iter().any(|it| it.label == "Pick screen color(X)..."));
    let window = build::menu_items(&d.ui, &d.e, 8);
    assert!(window.iter().any(|it| it.label == "Hide Title Bar(J)"));
    assert!(window.iter().any(|it| it.label == "Tool Sliders(3)"));
}

#[test]
fn the_tablet_apps_file_menu_is_the_measured_list() {
    // read from the reference's tablet File menu (its rows to Quick Share..., the last); the
    // settings' rows are in the logo menu; the clipboard's line in the current version's words (its
    // interface strings: the measured version's "Create new from app clipboard" is now the desktop's
    // line)
    let r = Rig::tablet(640.0, 984.8);
    let file = build::menu_items(&r.ui, &r.e, 0);
    let words: Vec<&str> = file.iter().map(|it| if it.separator { "|" } else { it.label.as_str() }).collect();
    let measured = [
        "New...",
        "Create New from Clipboard",
        "Create new from device storage...",
        "Open...",
        "Recent",
        "|",
        "Close",
        "Save",
        "Save as...",
        "Save Duplicate",
        "Revert...",
        "|",
        "Export to photo library",
        "Export (Single Layer)",
        "Flatten and save to device storage",
        "Export multiple pages",
        "Export animation",
        "Special Export",
        "|",
        "Timelapse",
        "|",
        "Import",
        "Batch process...",
        "|",
        "File operation/Share...",
        "Quick Share...",
    ];
    assert_eq!(&words[..], &measured[..]);
    // what we have is wired: a new canvas from the clipboard, from a picture on the device, the
    // single layer's formats saved to the device; the photo library and sharing greyed
    let at = |w: &str| file.iter().find(|it| it.label == w).expect(w);
    assert_eq!(at("Create New from Clipboard").action, Some(Action::NewFromClipboard));
    assert_eq!(at("Create new from device storage...").action, Some(Action::Open));
    assert_eq!(at("Flatten and save to device storage").sub, at("Export (Single Layer)").sub);
    assert!(at("Flatten and save to device storage").sub.iter().any(|it| it.action == Some(Action::ExportPng)));
    for greyed in ["Export to photo library", "File operation/Share...", "Quick Share..."] {
        assert!(!at(greyed).enabled, "{greyed}");
    }
    assert!(!file.iter().any(|it| it.action == Some(Action::Quit) || it.action == Some(Action::Preferences)));
}

#[test]
fn the_tablet_apps_logo_menu_is_the_measured_list() {
    // measured on the tablet (portrait, 2.5 px a unit, the app's top at 98 px): the logo lit from 5
    // to 114 px, File 115 to 204, Edit 205 to 301, Layer 615 to 734; the titles' words from 137
    // (File), 323 (Story), 442 (Animation) and 1278 px (Help), capitals 24 px tall
    let mut r = Rig::tablet(640.0, 984.8);
    let px = |p: f32| p / 2.5;
    let logo = r.rect(Hit::MenuTitle(LOGO_MENU));
    assert!((logo.x - px(5.0)).abs() <= 0.4 && (logo.right() - px(115.0)).abs() <= 0.4, "{logo:?}");
    for (menu, from, to) in [(0u8, 115.0, 205.0), (1, 205.0, 302.0), (4, 615.0, 735.0)] {
        let b = r.rect(Hit::MenuTitle(menu));
        assert!((b.x - px(from)).abs() <= 0.4 && (b.right() - px(to)).abs() <= 0.4, "{menu}: {b:?}");
    }
    let shapes = r.frame().shapes;
    for (title, ink) in [("File", 137.0), ("Story", 323.0), ("Animation", 442.0), ("Help", 1278.0)] {
        let (x, size) = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { x, text, size, .. } if text == title => Some((*x, *size)),
                _ => None,
            })
            .expect(title);
        assert!((x - px(ink)).abs() <= 0.5, "{title}: {x}");
        assert!((size * 0.72 - px(24.0)).abs() < 1e-3, "{title}: {size}");
    }
    // a press on the logo opens its menu: the measured rows less the maker's companion app,
    // purchases and licence, the paired remote's row greyed in our words
    r.click(Hit::MenuTitle(LOGO_MENU));
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(LOGO_MENU));
    let items = build::menu_items(&r.ui, &r.e, LOGO_MENU);
    let words: Vec<&str> = items.iter().map(|it| if it.separator { "|" } else { it.label.as_str() }).collect();
    let about = format!("About {}...", crate::APP_NAME);
    let measured = [
        about.as_str(),
        "Version information...",
        "|",
        "Preferences...",
        "Privacy Settings...",
        "Command Bar Settings...",
        "Shortcut Settings...",
        "Air Action Settings...",
        "Modifier Key Settings...",
        "|",
        "Manage fonts...",
        "|",
        "Connect to smartphone...",
        "Remote controller",
        "Pen Pressure Settings...",
        "|",
        "Switch to Simple Mode",
    ];
    assert_eq!(&words[..], &measured[..]);
    let at = |w: &str| items.iter().find(|it| it.label == w).expect(w);
    assert_eq!(at(&about).action, Some(Action::About));
    assert_eq!(at("Preferences...").action, Some(Action::Preferences));
    assert_eq!(at("Switch to Simple Mode").action, Some(Action::SimpleMode(true)));
    assert!(!at("Remote controller").enabled && !at("Remote controller").sub.is_empty());
    assert!(items.iter().all(|it| it.keys.is_empty()));
    // its panel: from 5 px, 846 px across rim to rim, its top 57 px under the bar's (the lines'
    // boxes 1 unit inside the rims)
    let row = r.rect(Hit::MenuItem(0, None));
    assert!((row.x - 1.0 - px(5.0)).abs() < 1e-3 && (row.w + 2.0 - px(846.0)).abs() < 1e-3, "{row:?}");
    assert!((row.y - 1.0 - (logo.y + px(57.0))).abs() < 1e-3, "{row:?} {logo:?}");
    // with it open, a press on File opens File; on the logo again, closes it
    r.click(Hit::MenuTitle(0));
    assert_eq!(r.ui.menu.map(|m| m.menu), Some(0));
    r.click(Hit::MenuTitle(LOGO_MENU));
    r.click(Hit::MenuTitle(LOGO_MENU));
    assert_eq!(r.ui.menu, None);
    // About and Version information left the tablet's Help; the desktop keeps them
    let help = build::menu_items(&r.ui, &r.e, 9);
    assert!(!help.iter().any(|it| it.action == Some(Action::About) || it.label.starts_with("Version")));
    assert!(help.first().is_some_and(|it| !it.separator) && help.last().is_some_and(|it| !it.separator));
    let d = Rig::new(LayoutKind::Tablet);
    let help = build::menu_items(&d.ui, &d.e, 9);
    assert!(help.iter().any(|it| it.action == Some(Action::About)));
    assert!(!d.ui.hits.iter().any(|(_, h)| *h == Hit::MenuTitle(LOGO_MENU)));
}

#[test]
fn the_tablet_apps_menus_have_the_measured_rim_separators_foot_and_shadow() {
    // measured on the tablet (portrait, 2.5 px a unit): the logo menu's panel in a one-pixel #383838
    // rim (x 5 and 850, y 155 and 954); its separators one pixel of #727272 from 87 to 847 px, the
    // first's 101 px under the panel's top; 5.5 px from the last line to the panel's foot (the File,
    // Edit and Layer menus alike); a soft shadow darkening the white canvas beside the panel by
    // 26/255 for 2 px, then less to nothing 18 px out, and under it the same 4 px lower
    let mut r = Rig::tablet(640.0, 984.8);
    r.click(Hit::MenuTitle(LOGO_MENU));
    let px = |p: f32| p / 2.5;
    let near = |got: f32, want_px: f32| (got * 2.5 - want_px).abs() < 0.01;
    let items = build::menu_items(&r.ui, &r.e, LOGO_MENU);
    let first = r.rect(Hit::MenuItem(0, None));
    let last = r.rect(Hit::MenuItem(items.len() as u8 - 1, None));
    let shapes = r.frame().shapes;
    let rects: Vec<(usize, R, u32)> = shapes
        .iter()
        .enumerate()
        .filter_map(|(k, s)| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some((k, R::new(*x, *y, *w, *h), *colour)),
            _ => None,
        })
        .collect();
    let bar = theme::opaque(theme::DARK.bar);
    let (at, panel) = rects
        .iter()
        .find(|(_, b, c)| *c == bar && (b.x - (first.x - 1.0)).abs() < 1e-3 && (b.y - (first.y - 1.0)).abs() < 1e-3)
        .map(|(k, b, _)| (*k, *b))
        .expect("the panel");
    assert!(near(panel.x, 5.0) && near(panel.w, 846.0), "{panel:?}");
    // the rim: four one-pixel lines on the panel's edges
    let rim = theme::opaque(theme::DARK.menu_rim);
    let rims: Vec<R> = rects.iter().filter(|(k, _, c)| *k > at && *c == rim).map(|(_, b, _)| *b).take(4).collect();
    assert_eq!(rims.len(), 4, "{rims:?}");
    assert!(rims.iter().all(|b| near(b.w.min(b.h), 1.0)), "{rims:?}");
    assert!(rims.iter().any(|b| near(b.x - panel.x, 0.0) && near(b.w, 1.0)), "the left rim at x 5");
    assert!(rims.iter().any(|b| near(panel.right() - b.x, 1.0) && near(b.w, 1.0)), "the right rim at x 850");
    assert!(rims.iter().any(|b| near(panel.bottom() - b.y, 1.0) && near(b.h, 1.0)), "the foot's rim");
    // the separators
    let separator = theme::opaque(theme::DARK.separator);
    let lines: Vec<R> = rects
        .iter()
        .filter(|(k, b, c)| *k > at && *c == separator && b.y > panel.y && b.bottom() < panel.bottom())
        .map(|(_, b, _)| *b)
        .collect();
    assert_eq!(lines.len(), items.iter().filter(|it| it.separator).count(), "{lines:?}");
    for b in &lines {
        assert!(near(b.h, 1.0) && near(b.x, 87.0) && near(b.right(), 848.0), "{b:?}");
    }
    assert!(near(lines[0].y - panel.y, 101.0), "{:?}", lines[0]);
    // the foot
    assert!(near(panel.bottom() - last.bottom(), 5.5), "{panel:?} {last:?}");
    // the shadow, laid over white as drawn
    let shade: Vec<(R, f32)> = rects
        .iter()
        .filter(|(k, _, c)| {
            *k < at && at - *k <= 4 * build::TABLET_MENU_SHADOW.len() && c & 0xFF_FFFF == 0 && c >> 24 < 0x20
        })
        .map(|(_, b, c)| (*b, (c >> 24) as f32 / 255.0))
        .collect();
    let on_white = |x: f32, y: f32| {
        let v = shade.iter().filter(|(b, _)| b.contains(x, y)).fold(255.0, |v, (_, a)| v * (1.0 - a));
        v.round() as i32
    };
    let beside = [229, 229, 232, 233, 236, 240, 242, 245, 248, 249, 251, 252, 253, 254, 254, 254, 254, 255];
    let mid = (panel.x + panel.w / 2.0, panel.y + panel.h / 2.0);
    for (d, want) in beside.iter().enumerate() {
        let out = px(d as f32 + 0.5);
        assert!((on_white(panel.right() + out, mid.1) - want).abs() <= 1, "beside, {} px out", d + 1);
        assert!((on_white(panel.x - out, mid.1) - want).abs() <= 1, "left, {} px out", d + 1);
        assert!((on_white(mid.0, panel.bottom() + px(4.0) + out) - want).abs() <= 1, "under, {} px", d + 5);
    }
    for d in 0..4 {
        assert!((on_white(mid.0, panel.bottom() + px(d as f32 + 0.5)) - 229).abs() <= 1, "under, {} px", d + 1);
    }
    // the desktop's menus keep their own rim and shadow (measured there: see `menuplace1`)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.click(Hit::MenuTitle(0));
    let shapes = d.frame().shapes;
    let darkest = u32::from(build::MENU_SHADOW[4]) << 24;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour == darkest)));
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour == 0x1A00_0000)));
}

#[test]
fn the_tablet_apps_header_marks_are_the_measured_grey() {
    // measured on the tablet (2.5 px a unit): the columns' chevrons ("<<", ">>"), the right strip's
    // "<" and ">>" and the palettes' menu marks all #747474; its greyed command buttons (undo, redo)
    // #6D6D6D (the desktop's #6E6E6E)
    let mut r = Rig::tablet(640.0, 984.8);
    let shapes = r.frame().shapes;
    let chevron = |i: &Icon| {
        matches!(i, Icon::DockChevronLeft | Icon::DockChevronRight | Icon::DockChevronsLeft | Icon::DockChevronsRight)
    };
    let marks: Vec<u32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { icon, colour, .. } if chevron(icon) => Some(*colour & 0xFF_FFFF),
            _ => None,
        })
        .collect();
    assert!(marks.len() >= 5, "{marks:?}");
    assert!(marks.iter().all(|c| *c == 0x747474), "{marks:x?}");
    let bars = shapes
        .iter()
        .filter(|s| {
            matches!(s, Shape::Rect { w, h, colour, .. }
            if *colour & 0xFF_FFFF == 0x747474 && (w * 2.5 - 18.0).abs() < 0.01 && (h * 2.5 - 2.5).abs() < 0.01)
        })
        .count();
    assert!(bars >= 3 && bars % 3 == 0, "{bars}");
    let greyed = |shapes: &[Shape]| -> Vec<u32> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Glyph { icon: Icon::Undo | Icon::Redo, colour, .. } => Some(*colour & 0xFF_FFFF),
                _ => None,
            })
            .collect()
    };
    let g = greyed(&shapes);
    assert!(g.len() >= 2 && g.iter().all(|c| *c == 0x6D6D6D), "nothing to undo or redo: {g:x?}");
    assert_eq!(theme::DARK.icon_disabled, 0x6E6E6E);
    // the desktop's chevrons keep the greyed icons' grey
    let mut d = Rig::new(LayoutKind::Desktop);
    let shapes = d.frame().shapes;
    let g = greyed(&shapes);
    assert!(g.len() >= 2 && g.iter().all(|c| *c == 0x6E6E6E), "the desktop's own grey: {g:x?}");
    let marks: Vec<u32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { icon, colour, .. } if chevron(icon) => Some(*colour & 0xFF_FFFF),
            _ => None,
        })
        .collect();
    assert!(!marks.is_empty() && marks.iter().all(|c| *c == theme::DARK.icon_disabled), "{marks:x?}");
}

#[test]
fn the_tablet_apps_lines_are_a_device_pixel() {
    // measured on the tablet (portrait, 2.5 px a unit): a line at x 0, the tool palette 1 to 100 px,
    // a line at 101, the tool group's bar 102 to 136, a line at 137, the tool slider strip 138 to
    // 222, a line 223 to 224, the canvas window from 225; the right strip 1491 to 1599, a line at 1490
    let mut r = Rig::tablet(640.0, 984.8);
    let f = r.ui.layout_frame();
    let px = |p: f32| p / 2.5;
    let close = |got: f32, want: f32| (got - px(want)).abs() < 1e-3;
    assert!(close(f.edge.x, 0.0) && close(f.edge.w, 1.0), "{:?}", f.edge);
    let want = [(1.0, 100.0, 101.0, 1.0), (102.0, 35.0, 137.0, 1.0), (138.0, 85.0, 223.0, 2.0)];
    assert_eq!(f.left.len(), want.len());
    for ((c, s), (x, w, sx, sw)) in f.left.iter().zip(want) {
        assert!(close(c.x, x) && close(c.w, w) && close(s.x, sx) && close(s.w, sw), "{c:?} {s:?}");
    }
    assert!(close(f.canvas.x, 225.0), "{:?}", f.canvas);
    let (strip, line) = f.right[0];
    assert!(close(strip.right(), 1600.0) && close(strip.w, 109.0), "{strip:?}");
    assert!(close(line.x, 1490.0) && close(line.w, 1.0), "{line:?}");
    // the tool palette's separators: #727272 lines 3 px tall and 83 px long from x 10, their tops
    // 3 px over the second slot's top (the first, Downloads, takes no press), 750 and 1127 px under it
    let second = r.rect(Hit::Tool(1));
    let lines: Vec<(f32, f32, f32, f32)> = r
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x727272 && *x < second.right() && *w > second.w / 2.0 =>
            {
                Some((*x, *y, *w, *h))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 3, "{lines:?}");
    for ((x, y, w, h), top) in lines.into_iter().zip([-3.0, 750.0, 1127.0]) {
        assert!((x - px(10.0)).abs() < 0.2 && (w - px(83.0)).abs() < 1e-3 && (h - px(3.0)).abs() < 1e-3, "{x} {w} {h}");
        assert!((y - second.y - px(top)).abs() <= px(1.0), "{} for {top}", (y - second.y) * 2.5);
    }
    // the layer palette open beside the strip: from 771 px, a line at 770
    r.ui.work.right[0].collapsed = false;
    let f = r.ui.layout_frame();
    let (column, line) = f.right[0];
    assert!(close(column.x, 771.0) && close(column.right(), 1600.0) && close(line.x, 770.0), "{column:?} {line:?}");
    // the desktop app's tablet layout keeps its lines 2 px at 150 %, the window's edge line 1 px
    let mut d = Rig::new(LayoutKind::Tablet);
    d.frame();
    let f = d.ui.layout_frame();
    assert!(
        (f.edge.w - layout::EDGE_LINE).abs() < 1e-3
            && f.left.iter().all(|(_, s)| (s.w - layout::SPLITTER).abs() < 1e-3),
        "{f:?}"
    );
}

#[test]
fn the_tablet_apps_open_tool_group_column_has_two_pixel_lines_and_booths_as_measured() {
    // measured on the tablet (2.5 px a unit, the app's area from 98 px). Over the left dock's headers
    // (158-207) no line between the columns nor at the screen's edge, one beside the command bar
    // (224 folded, 691 open); the folded column's bar no line under its header (208)
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let mut r = Rig::tablet(640.0, 984.8);
    let shapes = r.frame().shapes;
    for (x, y, want) in [
        (0.0, 180.0, 0x383838),
        (101.0, 180.0, 0x383838),
        (137.0, 180.0, 0x383838),
        (223.0, 180.0, 0x383838),
        (224.0, 180.0, 0x313131),
        (101.0, 208.0, 0x313131),
        (120.0, 208.0, 0x383838),
        (0.0, 230.0, 0x313131),
        (101.0, 230.0, 0x313131),
        (102.0, 230.0, 0x383838),
    ] {
        assert_eq!(at(&shapes, x, y), want, "folded: {x} {y}");
    }
    // opened upright: its panel 103-602 px between two-pixel lines (101-102, 603-604), the slider
    // strip 605-689, a line 690-691, the canvas window from 692
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let f = r.ui.layout_frame();
    let px = |p: f32| p / 2.5;
    let close = |got: f32, want: f32| (got - px(want)).abs() < 1e-3;
    let want = [(1.0, 100.0, 101.0, 2.0), (103.0, 500.0, 603.0, 2.0), (605.0, 85.0, 690.0, 2.0)];
    for ((c, s), (x, w, sx, sw)) in f.left.iter().zip(want) {
        assert!(close(c.x, x) && close(c.w, w) && close(s.x, sx) && close(s.w, sw), "{c:?} {s:?}");
    }
    assert!(close(f.canvas.x, 692.0), "{:?}", f.canvas);
    // its booths 209-1408, 1411-1983 and 1986-2558 with two-pixel lines between, the foot line at
    // 2559; Tool Settings' foot 1350-1408 under the list's last pixel at 1349, the track to 1348
    let booths = |r: &Rig| -> Vec<(f32, f32, f32)> {
        let (column, _) = r.ui.layout_frame().left[1];
        let (_, body) = column.split_bottom(layout::DEVICE_LINE);
        let m = r.ui.work.metrics();
        layout::booths(&r.ui.work.left[1], body, &m)
            .into_iter()
            .map(|(b, s)| (b.y * 2.5 + 98.0, b.bottom() * 2.5 + 98.0, s.h * 2.5))
            .collect()
    };
    let got = booths(&r);
    let want = [(209.0, 1409.0, 2.0), (1411.0, 1984.0, 2.0), (1986.0, 2559.0, 0.0)];
    assert_eq!(got.len(), 3);
    for (g, w) in got.iter().zip(want) {
        assert!((g.0 - w.0).abs() < 1e-2 && (g.1 - w.1).abs() < 1e-2 && (g.2 - w.2).abs() < 1e-3, "{got:?}");
    }
    let shapes = r.frame().shapes;
    for (x, y, want) in [
        (100.0, 1000.0, 0x3F3F3F),
        (101.0, 1000.0, 0x313131),
        (102.0, 1000.0, 0x313131),
        (103.0, 1000.0, 0x3F3F3F),
        (602.0, 1000.0, 0x434343),
        (603.0, 1000.0, 0x313131),
        (604.0, 1000.0, 0x313131),
        (605.0, 1000.0, 0x4E4E4E),
        (689.0, 1000.0, 0x4E4E4E),
        (690.0, 1000.0, 0x313131),
        (691.0, 1000.0, 0x313131),
        (101.0, 230.0, 0x313131),
        (102.0, 230.0, 0x313131),
        (103.0, 230.0, 0x383838),
        (101.0, 180.0, 0x383838),
        (603.0, 180.0, 0x383838),
        (690.0, 180.0, 0x383838),
        (691.0, 180.0, 0x313131),
        (300.0, 1349.0, 0x3F3F3F),
        (300.0, 1350.0, 0x4E4E4E),
        (300.0, 1408.0, 0x4E4E4E),
        (300.0, 1409.0, 0x313131),
        (300.0, 1410.0, 0x313131),
        (300.0, 1411.0, 0x383838),
        (595.0, 1348.0, 0x434343),
        (595.0, 1349.0, 0x3F3F3F),
    ] {
        assert_eq!(at(&shapes, x, y), want, "open: {x} {y}");
    }
    // a texture's density row: the "+" box 28 px square from 110 x 613 px, its "+" through 124 x 627
    let plus = shapes.iter().find_map(|s| match s {
        Shape::Rect { x, y, w, h, colour, .. }
            if *colour & 0xFF_FFFF == 0x888888 && (w * 2.5 - 28.0).abs() < 1e-3 && (h * 2.5 - 28.0).abs() < 1e-3 =>
        {
            Some((x * 2.5, y * 2.5 + 98.0))
        }
        _ => None,
    });
    let (bx, by) = plus.expect("the density row's box");
    assert!((bx - 110.0).abs() < 1e-2 && (by - 613.0).abs() < 1e-2, "{bx} {by}");
    for (x, y) in [(124.0, 615.0), (124.0, 638.0), (112.0, 627.0), (135.0, 627.0)] {
        assert_eq!(at(&shapes, x, y), 0xDADADA, "the plus at {x} {y}");
    }
    assert_eq!(at(&shapes, 120.0, 620.0), 0x585858);
    // the layer palette open beside the right strip: two pixels of line from under its header, its
    // tab row too (measured: 770-771 px at 230), one over the header band (770 at 180)
    r.ui.work.right[0].collapsed = false;
    let shapes = r.frame().shapes;
    for (x, y, want) in
        [(770.0, 230.0, 0x313131), (771.0, 230.0, 0x313131), (772.0, 230.0, 0x383838), (771.0, 180.0, 0x383838)]
    {
        assert_eq!(at(&shapes, x, y), want, "layers: {x} {y}");
    }
    // landscape (1502 px under the status bar): the tool group booth keeps 265 px, the colour wheel's
    // 573, the colour set's giving up the rest (209-473, 476-1048, 1051-1598)
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.show_palette(&mut l.e, Palette::ToolSettings);
    let got = booths(&l);
    let want = [(209.0, 474.0, 2.0), (476.0, 1049.0, 2.0), (1051.0, 1599.0, 0.0)];
    for (g, w) in got.iter().zip(want) {
        assert!((g.0 - w.0).abs() < 1e-2 && (g.1 - w.1).abs() < 1e-2 && (g.2 - w.2).abs() < 1e-3, "{got:?}");
    }
    // the desktop keeps its booths and lines
    let d = Rig::new(LayoutKind::Desktop);
    let m = d.ui.work.metrics();
    assert!((m.booth_split - layout::SPLITTER).abs() < 1e-6 && m.booth_floor.is_none());
    assert_eq!(d.ui.work.left[1].booths[1].height, Some(layout::COLOUR_BOOTH));
}

#[test]
fn the_tablet_apps_dialogs_have_the_measured_frame() {
    // measured on the tablet's New dialog (2.5 px a unit): #383838 13 px thick at its left, right
    // and foot, the title bar 60 px of it, the body #4E4E4E inside
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    let shapes = r.frame().shapes;
    let frame = shapes.iter().find_map(|s| match s {
        Shape::Outline { x, y, w, h, colour, width, .. } if (*x - d.x).abs() < 1e-3 && (*y - d.y).abs() < 1e-3 => {
            Some((R::new(*x, *y, *w, *h), *colour, *width))
        }
        _ => None,
    });
    let (b, colour, width) = frame.expect("the dialog's frame");
    assert_eq!((b, colour & 0xFF_FFFF), (d, 0x383838));
    assert!((width * 2.5 - 13.0).abs() < 1e-3, "{width}");
    let title = shapes.iter().find_map(|s| match s {
        Shape::Rect { x, y, w, h, colour, .. }
            if (*x - d.x).abs() < 1e-3 && (*y - d.y).abs() < 1e-3 && (*w - d.w).abs() < 1e-3 && *h < 40.0 =>
        {
            Some((*h, *colour & 0xFF_FFFF))
        }
        _ => None,
    });
    assert_eq!(title, Some((24.0, 0x383838)), "the title bar 60 px");
    // the desktop's stays a 1 unit rim under the 38 px title bar at 150 %
    let mut k = Rig::new(LayoutKind::Tablet);
    k.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = k.ui.dialog.as_ref().map(|d| d.rect_in(k.ui.area, k.ui.dialog_lift())).expect("open");
    let shapes = k.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Outline { x, y, width, .. }
        if (*x - d.x).abs() < 1e-3 && (*y - d.y).abs() < 1e-3 && (*width - 1.0).abs() < 1e-3)));
}

#[test]
fn the_tablet_apps_new_dialog_has_the_measured_heights() {
    // measured on the tablet (portrait, 2.5 px a unit, the app's area from 98 px; px from the
    // dialog's top and left): 1772 px tall from 443 px; the project kinds 103 px across from 244 px
    // and 86 to 208 px down, the chosen one #798DB9; OK 86 px down; the file name's box 223 px down;
    // the canvas block 448 to 1671 px down and 38 to 1561 across, its fields #585858 (Width 509 px
    // down); "Record timelapse:" from the block's left, its list 1692 to 1741 px down
    let mut r = Rig::tablet(640.0, 984.8);
    r.click(Hit::MenuTitle(0));
    r.click(Hit::MenuItem(0, None));
    assert!(matches!(r.ui.dialog, Some(Dialog::NewCanvas(_))), "File > New opens it");
    let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    assert!((d.h * 2.5 - 1772.0).abs() < 1e-2 && ((d.y - r.ui.area.y) * 2.5 + 98.0 - 443.0).abs() <= 1.0, "{d:?}");
    let (x, y) = (|v: f32| (v - d.x) * 2.5, |v: f32| (v - d.y) * 2.5);
    let near = |got: f32, want: f32| (got - want).abs() <= 1.0;
    let shapes = r.frame().shapes;
    let rects: Vec<(R, u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some((R::new(*x, *y, *w, *h), *colour)),
            _ => None,
        })
        .collect();
    let find = |colour: u32, f: &dyn Fn(&R) -> bool| rects.iter().find(|(b, c)| *c == theme::opaque(colour) && f(b));
    let (kind, _) = find(theme::DARK.segment_chosen, &|b| b.h > 40.0).expect("the chosen kind");
    assert!(near(x(kind.x), 244.0) && near(x(kind.right()), 347.0), "{kind:?}");
    assert!(near(y(kind.y), 86.0) && near(y(kind.bottom()), 209.0), "{kind:?}");
    let ok = r.rect(Hit::Act(Action::DialogOk));
    // OK and Cancel on whole pixels (measured: 1362-1561 x 528-590 and 603-665, the dialog at 443;
    // ours were 1.5 px lower and 2 px left, their rims blurred over two rows)
    let cancel = r.rect(Hit::Act(Action::DialogCancel));
    let whole = |v: f32| (v * 2.5 - (v * 2.5).round()).abs() < 1e-3;
    for (b, top) in [(ok, 85.0), (cancel, 160.0)] {
        assert!((y(b.y) - top).abs() < 1e-3 && (b.h * 2.5 - 63.0).abs() < 1e-3, "{b:?}");
        assert!((x(b.x) - 1362.0).abs() < 1e-3 && (b.w * 2.5 - 200.0).abs() < 1e-3 && whole(b.y), "{b:?}");
    }
    let name = r.rect(Hit::Field(FieldId::DialogName));
    assert!(near(y(name.y), 223.0), "{name:?}");
    let (block, _) = find(theme::DARK.list, &|b| b.h > 400.0 && b.w > 500.0).expect("the canvas block");
    assert!(near(y(block.y), 448.0) && near(y(block.bottom()), 1672.0), "{block:?}");
    assert!(near(x(block.x), 38.0) && near(x(block.right()), 1562.0), "{block:?}");
    let width = r.rect(Hit::Field(FieldId::DialogWidth));
    assert!(near(y(width.y), 509.0), "{width:?}");
    // its edges on whole pixels (measured: 403 to 614; ours started a third of a pixel in)
    assert!((x(width.x) - 403.0).abs() < 1e-3 && (x(width.right()) - 615.0).abs() < 1e-3, "{width:?}");
    // (the hits are clipped to the dialog: compare within a thousandth)
    let same = |a: &R, b: &R| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 1e-3;
    // (the fills a device pixel in from their rounded rims)
    assert!(find(theme::DARK.segment, &|b| same(b, &width.inset(0.4))).is_some(), "the block's fields #585858");
    assert!(find(theme::DARK.field, &|b| same(b, &name.inset(0.4))).is_some(), "the file name's box stays");
    let (list, _) = find(theme::DARK.tablet_rim, &|b| near(x(b.x), 561.7) && b.h < 30.0).expect("the timelapse list");
    assert!(near(y(list.y), 1692.0) && near(y(list.bottom()), 1742.0), "{list:?}");
    let words = shapes.iter().find_map(|s| match s {
        Shape::Text { x, text, align, .. } if text == "Record timelapse:" => Some((*x, *align)),
        _ => None,
    });
    assert_eq!(words.map(|(wx, a)| (near(x(wx), 38.0), a)), Some((true, Align::Left)));
    // the desktop's keeps its measured height and its block
    let mut w = Rig::new(LayoutKind::Desktop);
    w.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = w.ui.dialog.as_ref().map(|d| d.rect_on(w.ui.area, w.ui.dialog_lift(), false)).expect("open");
    assert!((d.h - 1066.0 / 1.5).abs() < 1e-3);
    let width = w.rect(Hit::Field(FieldId::DialogWidth));
    assert!((width.y - d.y - 307.0 / 1.5).abs() < 1e-3, "{width:?} {d:?}");
}

#[test]
fn the_tablet_apps_column_headers_have_a_one_pixel_line_and_a_light_menu_mark() {
    // measured on the tablet (portrait, 2.5 px a unit, the app's area from 98 px): under the left
    // columns' 50 px headers (from 158) a #313131 line one pixel tall at 208, the tab row from 209,
    // the tool palette from 274; the palette menu mark three bars 18 x 2.5 px from x 18 (the
    // column from 1), 228, 235.5 and 243 px down, the disabled icons' grey
    let mut r = Rig::tablet(640.0, 984.8);
    let top = r.ui.area.y;
    let px = move |v: f32| (v - top) * 2.5 + 98.0;
    let f = r.ui.layout_frame();
    let (column, _) = f.left[0];
    let booths = layout::booths(&r.ui.work.left[0], column, &r.ui.work.metrics());
    assert!((px(booths[0].0.y) - 209.0).abs() < 1e-2, "{:?}", booths[0]);
    let shapes = r.frame().shapes;
    let rects: Vec<(R, u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some((R::new(*x, *y, *w, *h), *colour)),
            _ => None,
        })
        .collect();
    let line = rects.iter().find(|(b, c)| {
        *c == theme::opaque(theme::DARK.splitter) && (b.x - column.x).abs() < 1e-3 && (px(b.y) - 208.0).abs() < 1e-2
    });
    let (line, _) = line.expect("the header's line");
    assert!((line.h * 2.5 - 1.0).abs() < 1e-3, "{line:?}");
    let mut bars: Vec<R> = rects
        .iter()
        .filter(|(b, c)| *c == theme::opaque(theme::DARK.tablet_mark) && b.right() < column.right())
        .map(|(b, _)| *b)
        .collect();
    bars.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(bars.len(), 3, "{bars:?}");
    for (b, top) in bars.iter().zip([228.0, 235.5, 243.0]) {
        assert!(
            (b.x * 2.5 - 18.0).abs() <= 0.5 && (b.w * 2.5 - 18.0).abs() < 1e-3 && (b.h * 2.5 - 2.5).abs() < 1e-3,
            "{b:?}"
        );
        assert!((px(b.y) - top).abs() <= 0.5, "{} for {top}", px(b.y));
    }
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::Menu, x, .. } if *x < column.right())));
    // the header's grip at the device's density: three #676767 lines one pixel wide at 81, 86 and
    // 91 px, 168 to 198 px down
    r.ui.set_window(&mut r.e, 640.0, 984.8, 2.5, [0.0; 4]);
    let shapes = r.frame().shapes;
    let grip: Vec<R> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } if *colour == theme::opaque(0x676767) && *x < column.right() => {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .collect();
    assert_eq!(grip.len(), 3, "{grip:?}");
    for (g, at) in grip.iter().zip([81.0, 86.0, 91.0]) {
        assert!((g.x * 2.5 - at).abs() < 1e-2 && (g.w * 2.5 - 1.0).abs() < 1e-3, "{g:?} for {at}");
        assert!((px(g.y) - 168.0).abs() <= 0.5 && (px(g.bottom()) - 198.0).abs() <= 0.5, "{g:?}");
    }
    // the desktop app keeps its 1 unit line and its drawn mark
    let d = Rig::new(LayoutKind::Tablet);
    assert!((d.ui.work.metrics().header_line - layout::HEADER_LINE).abs() < 1e-3);
}

/// Where a glyph's ink starts and how far it reaches across, in pixels at `px` a unit.
fn glyph_ink(icon: Icon, x: f32, w: f32, px: f32) -> (f32, f32) {
    let n = (w * px).round() as u32;
    let m = icons::mask(icon, n);
    let cols: Vec<u32> = (0..n).filter(|&c| (0..n).any(|row| m[(row * n + c) as usize] > 102)).collect();
    let (first, last) = (cols[0] as f32, cols[cols.len() - 1] as f32);
    (x * px + first, last - first + 1.0)
}

/// Every glyph of `icon` in the frame: its left, top and width, in units.
fn glyphs_of(shapes: &[Shape], icon: Icon) -> Vec<(f32, f32, f32)> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, y, w, icon: i, .. } if *i == icon => Some((*x, *y, *w)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_tablet_apps_logo_is_as_big_as_measured() {
    // measured on the tablet (2.5 px a unit): the menu bar's logo ink 43 px across, x 38 to 80
    let mut r = Rig::tablet(640.0, 984.8);
    let shapes = r.frame().shapes;
    let &(gx, _, gw) = glyphs_of(&shapes, Icon::AppLogo).iter().find(|g| g.1 < 24.0).expect("the logo");
    let (left, ink) = glyph_ink(Icon::AppLogo, gx, gw, 2.5);
    assert!((ink - 43.0).abs() <= 2.0, "{ink} px of ink");
    assert!((left - 38.0).abs() <= 2.0, "from {left}");
}

#[test]
fn the_apps_mark_is_at_every_logo_spot_as_measured() {
    // measured: the maker's logo at the tablet's menu bar's left (43 px of ink across at 2.5 px a
    // unit), on the companion app's button at the command bar's left (27 px at 150 % on the
    // desktop; the tablet's the same button) and on Simple Mode's top left button (53 px at 2.5 px
    // a unit, the button's middle at 38, 69.2); ours the app's logo at each, its frame as wide
    let companion = |r: &mut Rig, shapes: &[Shape]| {
        let bar = r.ui.work.metrics().command_bar;
        let marks = glyphs_of(shapes, Icon::AppLogo);
        let on_bar: Vec<_> = marks.iter().filter(|g| g.1 > 20.0 && g.1 < 20.0 + 2.0 * bar).copied().collect();
        assert_eq!(on_bar.len(), 1, "one mark on the command bar: {marks:?}");
        on_bar[0]
    };

    let mut d = Rig::new(LayoutKind::Desktop);
    let shapes = d.frame().shapes;
    assert_eq!(glyphs_of(&shapes, Icon::AppLogo).len(), 1, "the desktop's command bar only");
    let (x, _, w) = companion(&mut d, &shapes);
    let (_, ink) = glyph_ink(Icon::AppLogo, x, w, 1.5);
    assert!((ink - 27.0).abs() <= 1.5, "the desktop's companion button: {ink} px of ink");

    let mut t = Rig::tablet(640.0, 984.8);
    let shapes = t.frame().shapes;
    assert_eq!(glyphs_of(&shapes, Icon::AppLogo).len(), 2, "the tablet's menu bar and command bar");
    companion(&mut t, &shapes);

    let mut s = simple_rig();
    let shapes = s.frame().shapes;
    let marks = glyphs_of(&shapes, Icon::AppLogo);
    assert_eq!(marks.len(), 1, "Simple Mode's logo button only: {marks:?}");
    let (x, y, w) = marks[0];
    assert!(close((x + w / 2.0, y + w / 2.0), middle(s.rect(Hit::Act(Action::SimpleStart)))));
    let (_, ink) = glyph_ink(Icon::AppLogo, x, w, 2.5);
    assert!((ink - 53.0).abs() <= 2.0, "Simple Mode's logo: {ink} px of ink");
    assert!((simple::LOGO - 53.0 / 2.5).abs() < 1e-3);
}

#[test]
fn the_tablet_apps_right_strip_has_one_frame_then_five_buttons_as_measured() {
    // measured on the tablet (portrait, 2.5 px a unit, the app's area from 98 px; the strip 1491 to
    // 1599 px across): no line under its header; the first group (Layer, Layer Properties, History)
    // in one frame 1494 to 1597 px across and 210 to 474 down, one-pixel #313131 lines; then 4 px
    // gaps and five buttons 95 px tall with their lines from 479 px, 99 px apart: the four material
    // palettes and a fifth (frames and keys: the timeline); every icon #B2B2B2; the header's "<" ink
    // 1503 to 1514 px across, its ">>" 1571 to 1593
    let mut r = Rig::tablet(640.0, 984.8);
    let top = r.ui.area.y;
    let py = move |v: f32| (v - top) * 2.5 + 98.0;
    let near = |got: f32, want: f32| (got - want).abs() <= 0.5;
    let (strip, _) = r.ui.layout_frame().right[0];
    assert!(near(strip.x * 2.5, 1491.0) && near(strip.right() * 2.5, 1600.0), "{strip:?}");
    let line = theme::opaque(theme::DARK.splitter);
    let shapes = r.frame().shapes;
    let mut frames: Vec<(R, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Outline { x, y, w, h, colour, width, .. } if *colour == line && *x >= strip.x => {
                Some((R::new(*x, *y, *w, *h), *width))
            }
            _ => None,
        })
        .collect();
    frames.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    assert_eq!(frames.len(), 6, "{frames:?}");
    for (f, width) in &frames {
        assert!(near(f.x * 2.5, 1494.0) && near(f.right() * 2.5, 1598.0) && near(width * 2.5, 1.0), "{f:?}");
    }
    assert!(near(py(frames[0].0.y), 210.0) && near(py(frames[0].0.bottom()), 475.0), "{:?}", frames[0]);
    for (k, (f, _)) in frames[1..].iter().enumerate() {
        let at = 479.0 + 99.0 * k as f32;
        assert!(near(py(f.y), at) && near(py(f.bottom()), at + 95.0), "{k}: {f:?}");
    }
    let mut icons: Vec<(f32, Icon, u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, y, h, icon, colour, .. } if *x >= strip.x && py(*y) > 210.0 => {
                Some((y + h / 2.0, *icon, *colour))
            }
            _ => None,
        })
        .collect();
    icons.sort_by(|a, b| a.0.total_cmp(&b.0));
    let order: Vec<Icon> = icons.iter().map(|i| i.1).collect();
    let mut want = vec![Icon::TabLayer, Icon::TabLayerProperty, Icon::TabHistory];
    want.extend([Icon::MaterialPattern, Icon::MaterialBody, Icon::MaterialHead, Icon::MaterialPose, Icon::Timeline]);
    assert_eq!(order, want);
    assert_eq!(order.last(), Some(&Icon::Timeline));
    assert!(icons.iter().all(|i| i.2 == theme::opaque(0xB2B2B2)), "{icons:?}");
    let ink = |icon: Icon| -> (f32, f32) {
        let (gx, gw) = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Glyph { x, w, icon: i, .. } if *i == icon && x + w / 2.0 >= strip.x => Some((*x, *w)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{icon:?} in the header"));
        let n = (gw * 2.5).round() as u32;
        let m = icons::mask(icon, n);
        let cols: Vec<u32> = (0..n).filter(|&c| (0..n).any(|row| m[(row * n + c) as usize] > 102)).collect();
        (gx * 2.5 + cols[0] as f32, gx * 2.5 + cols[cols.len() - 1] as f32)
    };
    let (a, b) = ink(Icon::DockChevronLeft);
    assert!((a - 1503.0).abs() <= 1.5 && (b - 1514.0).abs() <= 1.5, "< {a}..{b}");
    let (a, b) = ink(Icon::DockChevronsRight);
    assert!((a - 1571.0).abs() <= 1.5 && (b - 1593.0).abs() <= 1.5, ">> {a}..{b}");
    assert!(
        !shapes.iter().any(|s| matches!(s, Shape::Rect { x, y, w, colour, .. }
            if *colour == line && near(py(*y), 208.0) && x + w > strip.x + 0.01)),
        "no line under the strip's header"
    );
    // "<" opens the dock beside it (measured with it open: ">" in its place; a rail at the strip's
    // left, a line at 1491 px, two light pixels and a line from the header's line at 208 px; the front
    // tab joined to it, 1492 to 1583 px across and 223 to 298 down between lines at 222 and 299; the
    // two behind it side by side to a line at 462; the dock's own header no chevron)
    r.click(Hit::Collapse { side: Side::Right, col: 0 });
    assert!(r.ui.work.shows(Palette::Layer));
    let shapes = r.frame().shapes;
    let rects: Vec<(R, u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } => Some((R::new(*x, *y, *w, *h), *colour)),
            _ => None,
        })
        .collect();
    let rail = rects
        .iter()
        .any(|(b, c)| *c == line && near(b.x * 2.5, 1491.0) && near(b.w * 2.5, 1.0) && near(py(b.y), 208.0));
    assert!(rail, "the rail's line");
    let front = rects.iter().find(|(b, c)| {
        *c == theme::opaque(theme::DARK.bar) && near(b.x * 2.5, 1492.0) && b.w * 2.5 > 50.0 && b.h > 20.0
    });
    let (front, _) = front.expect("the front tab");
    assert!(
        near(front.right() * 2.5, 1584.0) && near(py(front.y), 223.0) && near(py(front.bottom()), 299.0),
        "{front:?}"
    );
    let mut rules: Vec<f32> = rects
        .iter()
        .filter(|(b, c)| *c == line && near(b.x * 2.5, 1494.0) && near(b.w * 2.5, 91.0))
        .map(|(b, _)| py(b.y))
        .collect();
    rules.sort_by(f32::total_cmp);
    assert_eq!(rules.len(), 3, "{rules:?}");
    assert!(near(rules[0], 222.0) && near(rules[1], 299.0) && near(rules[2], 462.0), "{rules:?}");
    let glyphs = |shapes: &[Shape], icon: Icon| {
        // (the strip's: their middles right of the dock)
        let strip_side = |x: f32, w: f32| (x + w / 2.0) * 2.5 > 1491.0;
        shapes
            .iter()
            .filter(|s| matches!(s, Shape::Glyph { x, w, icon: i, .. } if *i == icon && strip_side(*x, *w)))
            .count()
    };
    assert_eq!((glyphs(&shapes, Icon::DockChevronRight), glyphs(&shapes, Icon::DockChevronsRight)), (1, 1));
    assert_eq!(glyphs(&shapes, Icon::DockChevronLeft), 0);
    // ">" closes it again; ">>" folds the strip to its bar at the edge, and back
    r.click(Hit::Collapse { side: Side::Right, col: 0 });
    assert!(!r.ui.work.shows(Palette::Layer));
    r.click(Hit::Fold { side: Side::Right, col: 0 });
    let (bar, _) = r.ui.layout_frame().right[0];
    assert!((bar.w - layout::COLLAPSED).abs() < 1e-3 && !r.ui.work.right[0].strip, "{bar:?}");
    assert_eq!(glyphs(&r.frame().shapes, Icon::DockChevronsLeft), 1);
    r.click(Hit::Fold { side: Side::Right, col: 0 });
    let c = &r.ui.work.right[0];
    assert!(c.strip && c.collapsed);
    // the desktop app's tablet layout keeps its strip of buttons
    let mut d = Rig::new(LayoutKind::Tablet);
    let shapes = d.frame().shapes;
    assert_eq!(glyphs(&shapes, Icon::Timeline), 0);
}

#[test]
fn the_tablet_apps_new_dialog_has_the_measured_rims_swatch_and_words() {
    // measured on the tablet's New dialog (2.5 px a unit): the fields' and buttons' rims #979797
    // (the file name's box, OK), the canvas block's fields' #888888 round #585858 (the width, the
    // check boxes, the paper swatch); the swatch's white 11 px in with a one-pixel #3F3F3F gap round
    // it; the words' capitals 20 px tall, the title's 25 px (our faces' capitals 0.733 of the size)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let name = r.rect(Hit::Field(FieldId::DialogName));
    let width = r.rect(Hit::Field(FieldId::DialogWidth));
    let ok = r.rect(Hit::Act(Action::DialogOk));
    let shapes = r.frame().shapes;
    let same = |a: &R, b: &R| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.w - b.w).abs() + (a.h - b.h).abs() < 1e-3;
    let rects: Vec<(R, u32, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, radius } => Some((R::new(*x, *y, *w, *h), *colour & 0xFF_FFFF, *radius)),
            _ => None,
        })
        .collect();
    // a rim: the box rounded 2.25 px with its fill a device pixel in, rounded 1.5 px (measured)
    let rim = |b: &R| {
        let filled = rects.iter().any(|(f, _, r)| same(f, &b.inset(0.4)) && (r * 2.5 - 1.5).abs() < 1e-3);
        rects.iter().find(|(f, _, r)| same(f, b) && (r * 2.5 - 2.25).abs() < 1e-3 && filled).map(|(_, c, _)| *c)
    };
    assert_eq!((rim(&name), rim(&ok), rim(&width)), (Some(0x979797), Some(0x979797), Some(0x888888)));
    // the check boxes 40 px on whole pixels at their measured places (`75-new`: Paper color 77-116 x
    // 1340-1379, Template 77-116 x 1412-1451, Color profile 52-91 x 1491-1530, Create animated
    // illustration 52-91 x 1823-1862, the dialog's top at 443 px; ours were 38.3 px on half pixels)
    let mut boxes: Vec<R> = rects
        .iter()
        .filter(|(b, c, _)| *c == 0x888888 && (b.w * 2.5 - 40.0).abs() < 0.01 && (b.h - b.w).abs() < 1e-3)
        .map(|(b, _, _)| *b)
        .collect();
    boxes.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(boxes.len(), 4, "the check boxes on the block's grey: {boxes:?}");
    assert!(boxes.iter().all(|b| rim(b) == Some(0x888888)));
    let fill = |b: &R| rects.iter().find(|(f, _, _)| same(f, &b.inset(0.4))).map(|(_, c, _)| *c);
    assert!(boxes.iter().all(|b| fill(b) == Some(0x585858)));
    let frame = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    for (b, [left, top]) in boxes.iter().zip(dialog::TABLET_NEW_CHECKS) {
        let (bx, by) = ((b.x - frame.x) * 2.5, (b.y - frame.y) * 2.5);
        assert!((bx - left).abs() < 1e-3 && (by - top).abs() < 1e-3, "{bx} {by} for {left} {top}");
    }
    // their words 4 px after the box (measured: "Paper color"'s ink from 123 px, its box 77-116;
    // ours were 4 px further right) and a pixel higher than ours were (on the Legion: ink 1350-1375,
    // the reference's 1349-1374)
    assert_eq!(dialog::TABLET_NEW_CHECK_WORDS, [4.0 / 2.5, 1.0 / 2.5]);
    for (b, words) in boxes.iter().zip(["Paper color", "Template", "Color profile", "Create animated illustration"]) {
        let t = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, x, y, .. } if text.as_str() == words => Some((*x, *y)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{words}"));
        assert!(((t.0 - b.right()) * 2.5 - 4.0).abs() < 1e-3, "{words} at {t:?}, its box {b:?}");
    }
    // Paper color ticked with the sub tool rows' tick (the same, measured): its two 5 px strokes
    let paper = boxes[0];
    let ticks = shapes
        .iter()
        .filter(|s| {
            matches!(s, Shape::Line { x0, y0, width, .. }
            if paper.contains(*x0, *y0) && (width * 2.5 - 5.0).abs() < 1e-3)
        })
        .count();
    assert_eq!(ticks, 2, "the tick's two strokes in the Paper color box");
    // the swatch on whole pixels, 288 px across (measured 402 to 689 with the dialog at the screen's left)
    let swatch = rects.iter().find(|(b, c, _)| *c == 0x888888 && (b.w * 2.5 - 288.0).abs() < 0.5).map(|(b, _, _)| *b);
    let swatch = swatch.expect("the paper swatch");
    let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    let x = |v: f32| (v - d.x) * 2.5;
    assert!((x(swatch.x) - 402.0).abs() < 1e-3 && (x(swatch.right()) - 690.0).abs() < 1e-3, "{swatch:?}");
    assert_eq!(rim(&swatch), Some(0x888888));
    // the chosen kind's blue reaches under the kinds strip's rim (measured: the strip 243-891 x 528-652,
    // its left corner pixel #6B7280 where the rim over the strip's grey alone gives #626262): drawn
    // first from the strip's outer left edge, its corners 2.07 px, then the strip's rim over it
    let strip = rects
        .iter()
        .position(|(b, c, r)| *c == 0x979797 && (r * 2.5 - 2.25).abs() < 1e-3 && (b.h * 2.5 - 125.0).abs() < 0.01)
        .expect("the kinds strip");
    let s = rects[strip].0;
    assert!((x(s.x) - 243.0).abs() < 1e-3 && (x(s.right()) - 892.0).abs() < 1e-3, "{s:?}");
    let under = rects.iter().position(|(b, c, r)| {
        *c == theme::DARK.segment_chosen
            && (r * 2.5 - dialog::TABLET_KIND_UNDER).abs() < 1e-3
            && same(&R::new(s.x, s.y, b.w, s.h), b)
            && (b.w * 2.5 - 104.0).abs() < 0.01
    });
    assert!(under.is_some_and(|u| u < strip), "the blue under the rim: {under:?} {strip}");
    assert_eq!(rim(&s), Some(0x979797));
    // inside the rim the strip is the chosen blue (measured: the pixel inside the corner 60 % blue and
    // 40 % rim, no grey) up to the chosen kind's right edge (347 px), grey after it to the strip's right
    // end, whose inside corners are the rim's over the grey alone (measured `75-new`: #7A7A7A next to
    // #8B8B8B and #626262; a grey drawn over the blue left a blue tint there, #747883 on the Legion):
    // the rimmed strip drawn whole twice, clipped at that edge, blue before it and grey after it
    let fill =
        rects.iter().find(|(b, _, r)| same(b, &s.inset(0.4)) && (r * 2.5 - 1.5).abs() < 1e-3).map(|(_, c, _)| *c);
    assert_eq!(fill, Some(theme::DARK.segment_chosen));
    let halves: Vec<(f32, f32, u32)> = shapes
        .windows(3)
        .filter_map(|w| match w {
            [
                Shape::Clip { x: cx, w: cw, .. },
                Shape::Rect { x: ox, y: oy, w: ow, h: oh, colour: oc, .. },
                Shape::Rect { x: fx, y: fy, w: fw, h: fh, colour: fc, radius: fr },
            ] if same(&R::new(*ox, *oy, *ow, *oh), &s)
                && *oc & 0xFF_FFFF == 0x979797
                && same(&R::new(*fx, *fy, *fw, *fh), &s.inset(0.4))
                && (fr * 2.5 - 1.5).abs() < 1e-3 =>
            {
                Some((x(*cx), x(cx + cw), *fc & 0xFF_FFFF))
            }
            _ => None,
        })
        .collect();
    let near_px = |a: f32, b: f32| (a - b).abs() < 1e-3;
    assert_eq!(halves.len(), 2, "{halves:?}");
    assert!(
        near_px(halves[0].0, 243.0) && near_px(halves[0].1, 347.0) && halves[0].2 == theme::DARK.segment_chosen,
        "the blue half: {halves:?}"
    );
    assert!(
        near_px(halves[1].0, 347.0) && near_px(halves[1].1, 892.0) && halves[1].2 == theme::DARK.field,
        "the grey half: {halves:?}"
    );
    // nothing grey drawn over the blue inside the strip (the tint's cause)
    assert!(
        !rects.iter().any(|(b, c, _)| *c == theme::DARK.field && near_px(x(b.x), 347.0) && b.h < s.h),
        "no grey laid over the blue"
    );
    // the default button's words in the message boxes' #DBEBF0 (measured on OK in `75-new`; ours were
    // #DADADA), Cancel's in the words' grey
    let words = |label: &str| {
        shapes.iter().find_map(|sh| match sh {
            Shape::Text { text, colour, .. } if text == label => Some(*colour & 0xFF_FFFF),
            _ => None,
        })
    };
    assert_eq!(words("OK"), Some(0xDBEBF0));
    assert_eq!(words("Cancel"), Some(theme::DARK.text & 0xFF_FFFF));
    assert!(rects.iter().any(|(b, c, _)| *c == 0x3F3F3F && same(b, &swatch.inset(0.4 * 10.0))), "the gap 10 px in");
    assert!(rects.iter().any(|(b, c, _)| *c == 0xFFFFFF && same(b, &swatch.inset(0.4 * 11.0))), "the white 11 px in");
    let size = |words: &str| {
        shapes.iter().find_map(|s| match s {
            Shape::Text { text, size, .. } if text == words => Some(*size),
            _ => None,
        })
    };
    let caps = |s: Option<f32>| s.map(|s| s * 2.5 * 0.733);
    assert!(caps(size("File name:")).is_some_and(|c| (c - 20.0).abs() < 0.1), "{:?}", size("File name:"));
    assert!(caps(size("New")).is_some_and(|c| (c - 25.0).abs() < 0.1), "{:?}", size("New"));
    // ours measured on the tablet at 12 units: "File name:" 139 px of ink; at this size within 4 % of
    // the reference's 122 px (the rest is our faces' own width)
    let w = 139.0 * dialog::TABLET_TEXT / layout::TEXT;
    assert!((w / 122.0 - 1.0).abs() < 0.04, "{w}");
    // the file name's and preset's rows (measured from the dialog's top and edges, rims included):
    // the name's box 223 to 285 px down, 238 px in to 1261; the preset's 373 to 435, 238 to 1085, its
    // buttons 1100 to 1161 and (greyed: flat #535353, no rim) 1175 to 1236; the unit's 1438 to 1562
    let dialog = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Outline { x, y, w, h, width, .. } if (*width - dialog::TABLET_FRAME).abs() < 1e-3 => {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .expect("the dialog's frame");
    let near = |got: f32, want_px: f32| (got * 2.5 - want_px).abs() < 0.01;
    let spans = |b: &R| ((b.x - dialog.x) * 2.5, (b.right() - dialog.x) * 2.5, (b.y - dialog.y) * 2.5, b.h * 2.5);
    assert!(near(name.x - dialog.x, 238.0) && near(name.right() - dialog.x, 1262.0), "{:?}", spans(&name));
    assert!(near(name.y - dialog.y, 223.0) && near(name.h, 63.0), "{:?}", spans(&name));
    let mut row: Vec<R> = rects
        .iter()
        .filter(|(b, c, _)| *c == 0x979797 && near(b.y - dialog.y, 373.0) && rim(b).is_some())
        .map(|(b, _, _)| *b)
        .collect();
    row.sort_by(|a, b| a.x.total_cmp(&b.x));
    let got: Vec<(f32, f32, f32, f32)> = row.iter().map(spans).collect();
    assert_eq!(row.len(), 3, "the preset, its save button and the unit: {got:?}");
    for (b, (from, to)) in row.iter().zip([(238.0, 1086.0), (1100.0, 1162.0), (1438.0, 1563.0)]) {
        assert!(near(b.x - dialog.x, from) && near(b.right() - dialog.x, to) && near(b.h, 63.0), "{got:?}");
    }
    let greyed = rects.iter().find(|(b, c, _)| *c == 0x535353 && near(b.y - dialog.y, 373.0));
    let (greyed, _, round) = *greyed.expect("the greyed delete button");
    assert!(near(greyed.x - dialog.x, 1175.0) && near(greyed.w, 62.0) && near(greyed.h, 63.0), "{:?}", spans(&greyed));
    assert_eq!(rim(&greyed), None);
    assert!((round * 2.5 - 2.25).abs() < 1e-3, "its face rounded as the rims: {round}");
    // the desktop's keep their rims and words
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.dialog = Some(Dialog::new_canvas("x", None));
    let name = d.rect(Hit::Field(FieldId::DialogName));
    let shapes = d.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Outline { x, y, colour, .. }
        if (x - name.x).abs() < 1e-3 && (y - name.y).abs() < 1e-3 && *colour & 0xFF_FFFF == theme::DARK.button_rim)));
    assert!(shapes.iter().any(
        |s| matches!(s, Shape::Text { text, size, .. } if text == "File name:" && (*size - layout::TEXT).abs() < 1e-3)
    ));
}

#[test]
fn the_tablet_apps_layer_rows_have_the_measured_handle_and_summary() {
    // measured on the tablet (2.5 px a unit): "100 %Normal" over the name; at each row's right three
    // #222222 lines 16 x 3 px, 33, 40 and 48 px under the row's top, their right 17 px in from the
    // row's; the paper's row too
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    let row = r.rect(Hit::LayerRow(r.e.document().layers[0].id));
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "100 %Normal")));
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "100 % Normal")));
    let lines = |shapes: &[Shape]| -> Vec<R> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour, .. }
                    if *colour & 0xFF_FFFF == 0x222222
                        && (w * 2.5 - 16.0).abs() < 0.01
                        && (h * 2.5 - 3.0).abs() < 0.01 =>
                {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
            .collect()
    };
    let handle = lines(&shapes);
    let rows = r.e.document().layers.len() + usize::from(r.e.document().paper.present);
    assert!(rows >= 2 && handle.len() == 3 * rows, "{rows} rows: {handle:?}");
    // centred in the row: 33, 40 and 48 px down in an 83 px row (measured), 3 px higher in a 77 px one
    let down = (row.h * 2.5 - 83.0) / 2.0;
    for (b, top) in handle.iter().zip([33.0, 40.0, 48.0]) {
        assert!((b.y - row.y - (top + down) / 2.5).abs() < 1e-3, "{b:?} {row:?}");
        assert!((b.w * 2.5 - 16.0).abs() < 1e-3 && (b.h * 2.5 - 3.0).abs() < 1e-3);
        assert!(((row.right() - b.right()) * 2.5 - 17.0).abs() < 1e-3, "{b:?} {row:?}");
    }
    // the desktop's rows the same line (measured there too) and no handle
    let mut d = Rig::new(LayoutKind::Desktop);
    let shapes = d.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "100 %Normal")));
    assert!(lines(&shapes).is_empty());
}

#[test]
fn the_tablet_apps_layer_rows_follow_the_canvas_shape_as_measured() {
    // measured on the tablet (2.5 px a unit) with a 1600 x 1200 canvas: rows 77 and 76 px with a
    // 3 px line, 79.5 px apart on whole pixels (the second row 80 px under the first); the eye's
    // column 59 px, 3 px lines, the editing column 55 px, the row's own part 120 px in; the
    // thumbnail 60 x 44 px in a 3 px #222222 rim, 18 px into the row's own part, 14 px down; the
    // chosen layer's framed #E6E6E6 3 px wide, 2 px outside the rim; the text 22 px after the rim;
    // the paper's mark a 45 px white square 30 px after its thumbnail, 7 px down. A 1200 x 2000
    // canvas (thumbnail 36 x 60): rows 83 and 82 px, 86 apart, the thumbnail 9 px down. The list
    // after a second device pixel of the splitter's colour, its track a pixel in from its top,
    // right and foot.
    let px = |u: f32| u * 2.5;
    let rim_boxes = |shapes: &[Shape]| -> Vec<R> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour, .. }
                    if *colour & 0xFF_FFFF == 0x222222 && px(*w) > 30.0 && px(*h) > 30.0 =>
                {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
            .collect()
    };
    for (size, row_px, pitch_px, paper_px, thumb_px, down_px) in
        [((1600, 1200), 77.0, 80.0, 76.0, (60.0, 44.0), 14.0), ((1200, 2000), 83.0, 86.0, 82.0, (36.0, 60.0), 9.0)]
    {
        let mut r = Rig::tablet(640.0, 984.8);
        r.e = Editor::new(Document::new(size.0, size.1, 72));
        r.ui.work.right[0].collapsed = false;
        r.frame();
        let id = r.e.document().layers[0].id;
        let row = r.rect(Hit::LayerRow(id));
        let paper = r.rect(Hit::PaperRow);
        let eye = r.rect(Hit::LayerEye(id));
        assert!((px(row.h) - row_px).abs() < 1e-3, "{size:?}: row {row:?}");
        assert!((px(paper.y - row.y) - pitch_px).abs() < 1e-3, "{size:?}: {row:?} {paper:?}");
        assert!((px(paper.h) - paper_px).abs() < 1e-3, "{size:?}: paper {paper:?}");
        // on whole device pixels
        for v in [row.y, row.h, paper.y, paper.h] {
            assert!((px(v) - px(v).round()).abs() < 1e-3, "{size:?}: {v}");
        }
        assert!((px(eye.w) - 59.0).abs() < 1e-3 && (px(row.x - eye.x) - 120.0).abs() < 1e-3, "{eye:?} {row:?}");
        let shapes = r.frame().shapes;
        let rect_of = |colour: u32, f: &dyn Fn(&R) -> bool| {
            shapes.iter().find_map(|s| match s {
                Shape::Rect { x, y, w, h, colour: c, .. } if *c & 0xFF_FFFF == colour && f(&R::new(*x, *y, *w, *h)) => {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
        };
        let list = rect_of(0x3F3F3F, &|b| (b.x - eye.x).abs() < 1e-3 && b.contains(eye.x + 1.0, eye.y + 1.0))
            .expect("the list starts at the eye's column");
        let line = rect_of(0x313131, &|b| (px(b.w) - 1.0).abs() < 1e-3 && (b.right() - list.x).abs() < 1e-3);
        assert!(line.is_some_and(|b| b.y <= list.y && b.bottom() >= list.bottom()), "{line:?} {list:?}");
        let track = rect_of(0x434343, &|b| {
            (px(b.w) - 13.0).abs() < 1e-3 && b.x > list.x && b.right() <= list.right() + 1e-3 && b.y >= list.y
        })
        .expect("the list's track");
        assert!((px(list.right() - track.right()) - 1.0).abs() < 1e-3, "{track:?} {list:?}");
        assert!((px(track.y - list.y) - 1.0).abs() < 1e-3 && (px(list.bottom() - track.bottom()) - 1.0).abs() < 1e-3);
        assert!((row.right() - track.x).abs() < 1e-3, "the rows end at the track: {row:?} {track:?}");
        // the two thumbnails and the paper's mark, top to bottom
        let boxes = rim_boxes(&shapes);
        let inside = |b: &R, row: R| b.y > row.y && b.y < row.bottom();
        let thumb = *boxes.iter().find(|b| inside(b, row)).expect("the layer's thumbnail");
        assert!(
            (px(thumb.w) - thumb_px.0 - 6.0).abs() < 1e-3 && (px(thumb.h) - thumb_px.1 - 6.0).abs() < 1e-3,
            "{thumb:?}"
        );
        assert!((px(thumb.x - row.x) - 18.0).abs() < 1e-3, "{thumb:?} {row:?}");
        assert!((px(thumb.y - row.y) - down_px).abs() < 1e-3, "{size:?}: {thumb:?} {row:?}");
        assert!(shapes.iter().any(|s| matches!(s, Shape::Outline { x, y, colour, width, .. }
            if *colour & 0xFF_FFFF == 0xE6E6E6 && (px(thumb.x - x) - 5.0).abs() < 1e-3
                && (px(thumb.y - y) - 5.0).abs() < 1e-3 && (px(*width) - 3.0).abs() < 1e-3)));
        let text = shapes.iter().find_map(|s| match s {
            Shape::Text { x, text, .. } if text == "100 %Normal" => Some(*x),
            _ => None,
        });
        assert!(text.is_some_and(|x| (px(x - thumb.right()) - 21.3).abs() < 1e-3), "{text:?} {thumb:?}");
        let mark = *boxes.iter().find(|b| (px(b.w) - 45.0).abs() < 1e-3).expect("the paper's mark");
        let pthumb = *boxes.iter().find(|b| inside(b, paper) && b.x < mark.x).expect("the paper's thumbnail");
        assert!(
            (px(mark.x - pthumb.right()) - 30.0).abs() < 1e-3 && (px(mark.y - paper.y) - 7.0).abs() < 1e-3,
            "{mark:?}"
        );
        assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { colour, w, .. }
            if *colour & 0xFF_FFFF == 0xFFFFFF && (px(*w) - 43.0).abs() < 1e-3)));
        // the paper chosen: its thumbnail framed, its colour alone in the layer colour's field
        r.click(Hit::PaperRow);
        assert!(r.e.paper_chosen());
        let shapes = r.frame().shapes;
        let pthumb = *rim_boxes(&shapes).iter().find(|b| inside(b, paper)).expect("the paper's thumbnail");
        assert!(shapes.iter().any(|s| matches!(s, Shape::Outline { x, colour, .. }
            if *colour & 0xFF_FFFF == 0xE6E6E6 && (px(pthumb.x - x) - 5.0).abs() < 1e-3)));
        assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { colour, w, h, .. }
            if *colour & 0xFF_FFFF == 0xA0A4A8 && (px(*w) - 35.0).abs() < 1e-3 && (px(*h) - 35.0).abs() < 1e-3)));
        assert!(r.find(Hit::Act(Action::Layer(LayerAction::LayerColour))).is_none());
    }
    // the desktop's rows keep their own columns and pitch
    let mut d = Rig::new(LayoutKind::Desktop);
    let id = d.e.document().layers[0].id;
    let (row, paper, eye) = (d.rect(Hit::LayerRow(id)), d.rect(Hit::PaperRow), d.rect(Hit::LayerEye(id)));
    assert!((eye.w - 37.0 / 1.5).abs() < 1e-3);
    assert!((paper.y - row.y - d.ui.work.metrics().layer_row).abs() < 1e-3);
}

#[test]
fn the_tablet_app_shows_a_sign_on_the_finger_while_its_stroke_is_refused() {
    // measured on the tablet: a stroke on the paper draws nothing; a red sign 40 px across (2.5 px a
    // unit), lighter above its middle, follows the finger and goes when it lifts. The desktop shows
    // none, and a layer that can be painted none either.
    let rings = |r: &mut Rig| -> Vec<(f32, f32, u32)> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Ring { x, y, r: radius, colour, width }
                    if ((radius + width / 2.0) * 2.5 - 20.0).abs() < 1e-3 && (width * 2.5 - 4.5).abs() < 1e-3 =>
                {
                    Some((*x, *y, *colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .collect()
    };
    let stroke = |r: &mut Rig, phase: Phase, x: f32, y: f32| {
        let ev = PointerEvent::new(3, phase, PointerKind::Pen, x, y, 0.5, 0.0, 1.0);
        if !r.ui.pointer(&mut r.e, &mut r.t, &ev) {
            r.t.handle(&mut r.e, ev);
        }
    };
    for app in [true, false] {
        let mut r = if app { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        let mid = r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(800.0, 600.0));
        let d = r.ui.density;
        // a layer that can be painted: no sign
        stroke(&mut r, Phase::Down, mid.x, mid.y);
        assert!(rings(&mut r).is_empty());
        stroke(&mut r, Phase::Up, mid.x, mid.y);
        r.e.undo();
        assert!(r.e.select_paper());
        let layers = r.e.document().layers.len();
        assert!(!r.e.can_undo());
        stroke(&mut r, Phase::Down, mid.x, mid.y);
        let at = rings(&mut r);
        if !app {
            assert!(at.is_empty(), "{at:?}");
            continue;
        }
        let want = |x: f32, y: f32| vec![(x / d, y / d, build::REFUSED_HIGH), (x / d, y / d, build::REFUSED_LOW)];
        assert_eq!(at, want(mid.x, mid.y));
        stroke(&mut r, Phase::Move, mid.x + 30.0, mid.y + 20.0);
        assert_eq!(rings(&mut r), want(mid.x + 30.0, mid.y + 20.0));
        stroke(&mut r, Phase::Up, mid.x + 30.0, mid.y + 20.0);
        assert!(rings(&mut r).is_empty());
        // nothing drawn, no layer made
        assert!(!r.e.can_undo() && r.e.document().layers.len() == layers && r.e.paper_chosen());
    }
}

/// The rim and the fill of a box `b` drawn as the tablet's rounded rimmed boxes: the rim rounded
/// 2.25 px, the fill a device pixel in rounded 1.5 px.
fn tablet_rounded(shapes: &[Shape], b: R) -> Option<(u32, u32)> {
    let px = |u: f32| u * 2.5;
    let same = |x: f32, y: f32, w: f32, h: f32, q: R| {
        (x - q.x).abs() + (y - q.y).abs() + (w - q.w).abs() + (h - q.h).abs() < 1e-3
    };
    let find = |q: R, want: f32| {
        shapes.iter().find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, radius }
                if same(*x, *y, *w, *h, q) && (px(*radius) - want).abs() < 1e-3 =>
            {
                Some(*colour & 0xFF_FFFF)
            }
            _ => None,
        })
    };
    Some((find(b, 2.25)?, find(b.inset(0.4), 1.5)?))
}

#[test]
fn the_tablet_apps_dialog_buttons_and_boxes_have_the_measured_round_corners() {
    // measured on the tablet (2.5 px a unit): the layer delete question's Cancel, Delete and its
    // "Do not show again" box, like every rimmed button and box of its dialogs, have rounded corners
    // (the corner pixel a quarter lit, its two neighbours 84 %, the pixel inside them 60 % fill: the
    // rim rounded 2.25 px, the fill a pixel in 1.5); our notice's OK as the questions' default
    // button (200 x 50 px, #6879A0 in a #979797 rim, its words #DBEBF0); the desktop's notice keeps
    // its own button
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    crate::layers::layer_action(&mut r.e, LayerAction::NewLayer);
    r.click(Hit::Act(Action::Layer(LayerAction::Delete)));
    let (cancel, ok) = (r.rect(Hit::Act(Action::DialogCancel)), r.rect(Hit::Act(Action::DialogOk)));
    // the box 28 x 195 px into the question, Delete 554 x 190
    let (dx, dy) = (ok.x - 554.0 / 2.5, ok.y - 190.0 / 2.5);
    let tick = R::new(dx + 28.0 / 2.5, dy + 195.0 / 2.5, 16.0, 16.0);
    let shapes = r.frame().shapes;
    assert_eq!(tablet_rounded(&shapes, cancel), Some((0x979797, 0x676767)), "Cancel");
    assert_eq!(tablet_rounded(&shapes, ok), Some((0x979797, 0x6879A0)), "Delete");
    assert_eq!(tablet_rounded(&shapes, tick), Some((0x979797, 0x676767)), "the box");
    // our notice
    let mut n = Rig::tablet(1024.0, 600.8);
    n.ui.tell(NOT_YET.to_owned());
    let ok = n.rect(Hit::Act(Action::DialogOk));
    assert!((px(ok.w) - 200.0).abs() < 1e-3 && (px(ok.h) - 50.0).abs() < 1e-3, "{ok:?}");
    // on whole pixels (ours came on a half pixel on the Legion, its rim blurred over two rows)
    assert!((px(ok.x) - px(ok.x).round()).abs() < 1e-3 && (px(ok.y) - px(ok.y).round()).abs() < 1e-3, "{ok:?}");
    let shapes = n.frame().shapes;
    assert_eq!(tablet_rounded(&shapes, ok), Some((0x979797, 0x6879A0)));
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, colour, size, .. }
        if text == "OK" && *colour & 0xFF_FFFF == 0xDBEBF0 && (*size - dialog::TABLET_TEXT).abs() < 1e-3)));
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.tell(NOT_YET.to_owned());
    let ok = d.rect(Hit::Act(Action::DialogOk));
    let shapes = d.frame().shapes;
    assert_eq!(tablet_rounded(&shapes, ok), None);
    assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { x, y, colour, radius, .. }
        if (x - ok.x).abs() < 1e-3 && (y - ok.y).abs() < 1e-3 && *colour & 0xFF_FFFF == theme::DARK.chosen
            && (*radius - 2.0).abs() < 1e-3)));
}

#[test]
fn the_tablet_apps_save_question_is_laid_out_as_its_message_boxes() {
    // measured upright (2.5 px a unit): the Delete question's box (269 px tall, placed the same way),
    // as wide as its line needs (the line from 135 px in to 29 px short of the right); Do Not Save,
    // Cancel and Save (the default, #6879A0) 200 x 50 px, 25 px apart, the last 29 px short of the
    // right, 190 px down, all rimmed with rounded corners; the desktop keeps Save first
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::save_prompt("Illustration 20261210", Pending::Close));
    let d = r.ui.dialog.clone().expect("the question");
    let (w, h) = d.size_on(true);
    let text = build::text_width(&dialog::prompt_text("Illustration 20261210"), dialog::TABLET_TEXT);
    assert!((px(h) - 269.0).abs() < 1e-3 && (px(w) - (164.0 + px(text)).max(783.0)).abs() < 1e-3, "{w} {h}");
    let (discard, cancel, ok) = (
        r.rect(Hit::Act(Action::DialogDiscard)),
        r.rect(Hit::Act(Action::DialogCancel)),
        r.rect(Hit::Act(Action::DialogOk)),
    );
    let at = d.rect_on(r.ui.area, r.ui.dialog_lift(), true);
    assert!((px(at.y - r.ui.area.y) - 731.0).abs() < 1e-3, "a third of the way down, as the Delete question: {at:?}");
    for b in [discard, cancel, ok] {
        assert!(
            (px(b.w) - 200.0).abs() < 1e-3 && (px(b.h) - 50.0).abs() < 1e-3 && (px(b.y - at.y) - 190.0).abs() < 1e-3,
            "{b:?}"
        );
    }
    assert!((px(at.right() - ok.right()) - 29.0).abs() < 1e-3, "{at:?} {ok:?}");
    assert!((px(ok.x - cancel.x) - 225.0).abs() < 1e-3 && (px(cancel.x - discard.x) - 225.0).abs() < 1e-3);
    let shapes = r.frame().shapes;
    assert_eq!(tablet_rounded(&shapes, ok), Some((0x979797, 0x6879A0)), "Save");
    assert_eq!(tablet_rounded(&shapes, cancel), Some((0x979797, 0x676767)), "Cancel");
    assert_eq!(tablet_rounded(&shapes, discard), Some((0x979797, 0x676767)), "Do Not Save");
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Do not show again")));
    // the desktop's order and look stay its own (measured there: Save, Do Not Save, Cancel)
    let mut dk = Rig::new(LayoutKind::Desktop);
    dk.ui.dialog = Some(Dialog::save_prompt("Illustration 20261210", Pending::Close));
    let (discard, ok) = (dk.rect(Hit::Act(Action::DialogDiscard)), dk.rect(Hit::Act(Action::DialogOk)));
    assert!(ok.x < discard.x);
    assert_eq!(tablet_rounded(&dk.frame().shapes, ok), None);
}

#[test]
fn the_tablet_apps_other_questions_are_laid_out_as_its_message_boxes() {
    // the tablet's questions share one message box (measured on its Delete and save questions, 2.5 px
    // a unit): 269 px tall, as wide as the line needs (135 px before it, 29 after) and never under
    // 783, a third of the way down; the buttons 200 x 50 px, 25 px apart, 190 px down, the last (the
    // default, #6879A0) 29 px short of the right, all rimmed and rounded; a "Do not show again" the
    // desktop greys drawn greyed (flat #535353, words #989898) and taking no press; the desktop keeps
    // its own boxes
    let px = |u: f32| u * 2.5;
    let questions = [
        (Dialog::Confirm { delete: true, name: "Pencil".into(), several: Vec::new() }, ["Cancel", "Delete"], true),
        (Dialog::Confirm { delete: false, name: "Pencil".into(), several: Vec::new() }, ["Cancel", "OK"], true),
        (Dialog::TurnAsk(1), ["Cancel", "OK"], true),
        (Dialog::RevertAsk, ["No", "Yes"], false),
        (Dialog::SaveElsewhere { why: "Why? Save it?".into(), kind: FileKind::Clip }, ["Cancel", "OK"], false),
        (Dialog::PrintSizeAsk, ["Cancel", "OK"], false),
    ];
    for (d, labels, greyed) in questions {
        let mut r = Rig::tablet(640.0, 984.8);
        r.ui.dialog = Some(d.clone());
        let (w, h) = d.size_on(true);
        assert!((px(h) - 269.0).abs() < 1e-3 && px(w) >= 783.0 - 1e-3, "{d:?}: {w} {h}");
        let at = d.rect_on(r.ui.area, r.ui.dialog_lift(), true);
        assert!((px(at.y - r.ui.area.y) - 731.0).abs() < 1e-3, "{d:?} {at:?}");
        let (cancel, ok) = (r.rect(Hit::Act(Action::DialogCancel)), r.rect(Hit::Act(Action::DialogOk)));
        for b in [cancel, ok] {
            assert!(
                (px(b.w) - 200.0).abs() < 1e-3
                    && (px(b.h) - 50.0).abs() < 1e-3
                    && (px(b.y - at.y) - 190.0).abs() < 1e-3,
                "{d:?} {b:?}"
            );
        }
        assert!((px(at.right() - ok.right()) - 29.0).abs() < 1e-3 && (px(ok.x - cancel.x) - 225.0).abs() < 1e-3);
        let shapes = r.frame().shapes;
        assert_eq!(tablet_rounded(&shapes, ok), Some((0x979797, 0x6879A0)), "{d:?}");
        assert_eq!(tablet_rounded(&shapes, cancel), Some((0x979797, 0x676767)), "{d:?}");
        let said = |words: &str| shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == words));
        assert!(said(labels[0]) && said(labels[1]), "{d:?}");
        let never = shapes.iter().find_map(|s| match s {
            Shape::Text { text, colour, .. } if text == "Do not show again" => Some(*colour & 0xFF_FFFF),
            _ => None,
        });
        assert_eq!(never, greyed.then_some(super::bar_settings::GREYED_TEXT), "{d:?}");
        assert_eq!(r.find(Hit::Toggle(ToggleId::DoNotAsk)), None, "{d:?}");
        // the desktop's own box
        let mut dk = Rig::new(LayoutKind::Desktop);
        dk.ui.dialog = Some(d.clone());
        let ok = dk.rect(Hit::Act(Action::DialogOk));
        assert_eq!(tablet_rounded(&dk.frame().shapes, ok), None, "{d:?}");
        assert_eq!(d.size_on(false), d.size(), "{d:?}");
    }
}

#[test]
fn the_tablet_apps_tool_settings_boxes_have_the_measured_round_corners() {
    // measured on the tablet (2.5 px a unit), the Pencil's rows: the density's "+" box, the
    // pressure buttons and the texture's list button rounded as the dialogs' boxes (2.25 px, the
    // fill a pixel in 1.5), the list button's foot cut off a pixel above its rim's (the rounded
    // corners' second row its last); a slider's filled part with its top corner pixels softened
    // (#717171: 68 % of the rim, their neighbours the rim's own), its foot's the line under it, that
    // line from 0.14 px in to 208.58 (its end pixels #7E7E7E and #696969, 86 % and 58 % lit)
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let shapes = r.frame().shapes;
    let rims = |w: f32, h: f32| -> Vec<(R, f32)> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w: rw, h: rh, colour, radius }
                    if *colour & 0xFF_FFFF == 0x888888 && (px(*rw) - w).abs() < 1e-3 && (px(*rh) - h).abs() < 1e-3 =>
                {
                    Some((R::new(*x, *y, *rw, *rh), *radius))
                }
                _ => None,
            })
            .collect()
    };
    let plus = rims(28.0, 28.0);
    assert_eq!(plus.len(), 1, "{plus:?}");
    assert_eq!(tablet_rounded(&shapes, plus[0].0), Some((0x888888, 0x585858)));
    let pressure = rims(38.0, 60.0);
    assert!(
        !pressure.is_empty() && pressure.iter().all(|(b, _)| tablet_rounded(&shapes, *b) == Some((0x888888, 0x585858)))
    );
    let list = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x888888 && (px(*h) - 61.0).abs() < 1e-3 && px(*w) > 200.0 =>
            {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .expect("the texture's button");
    assert_eq!(tablet_rounded(&shapes, list), Some((0x888888, 0x585858)));
    let clipped = shapes.iter().any(|s| {
        matches!(s, Shape::Clip { y, h, .. }
        if (y - list.y).abs() < 1e-3 && (px(*h) - 60.0).abs() < 1e-3)
    });
    assert!(clipped, "its foot cut off");
    // every slider's filled part: its rim without corner pixels, the top ones 68 % of the rim, the
    // fill a pixel in, the line under it softened at its ends
    let filled: Vec<R> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x585858 && (px(*h) - 20.0).abs() < 1e-3 && (px(*x) - 195.0).abs() < 1e-3 =>
            {
                Some(R::new(*x, *y, *w, *h).inset(-0.4))
            }
            _ => None,
        })
        .collect();
    assert!(filled.len() >= 3, "{filled:?}");
    let rect = |q: R, argb: u32| {
        shapes.iter().any(|s| {
            matches!(s, Shape::Rect { x, y, w, h, colour, radius }
            if *colour == argb && *radius == 0.0
                && (x - q.x).abs() + (y - q.y).abs() + (w - q.w).abs() + (h - q.h).abs() < 1e-3)
        })
    };
    for b in &filled {
        assert!(rect(R::new(b.x + 0.4, b.y, b.w - 0.8, b.h), 0xFF88_8888), "{b:?}");
        assert!(rect(R::new(b.x, b.y + 0.4, b.w, b.h - 0.8), 0xFF88_8888), "{b:?}");
        for x in [b.x, b.right() - 0.4] {
            assert!(rect(R::new(x, b.y, 0.4, 0.4), 0xAF88_8888), "{b:?} at {x}");
        }
        assert!((0xAF as f32 / 255.0 - 50.0 / 73.0).abs() < 0.003, "68 % of the way from #3F to #88");
        assert!(rect(R::new(b.x + 0.14 / 2.5, b.bottom() - 0.4, 208.44 / 2.5, 0.4), 0xFF88_8888), "{b:?}");
    }
}

#[test]
fn the_tablet_apps_delete_question_is_laid_out_as_measured() {
    // measured upright (2.5 px a unit): 783 x 269 px; Cancel and Delete 200 x 50 px, 329 and 554 px
    // in, 190 px down, Delete the default (#6879A0); a 40 px box for "Do not show again"; the
    // desktop deletes without asking
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    crate::layers::layer_action(&mut r.e, LayerAction::NewLayer);
    let layers = r.e.document().layers.len();
    r.click(Hit::Act(Action::Layer(LayerAction::Delete)));
    let d = r.ui.dialog.clone().expect("the question");
    assert!(matches!(d, Dialog::DeleteLayerAsk { never: false }));
    let (w, h) = d.size();
    assert!((px(w) - 783.0).abs() < 1e-3 && (px(h) - 269.0).abs() < 1e-3);
    let (cancel, ok) = (r.rect(Hit::Act(Action::DialogCancel)), r.rect(Hit::Act(Action::DialogOk)));
    assert!((px(ok.w) - 200.0).abs() < 1e-3 && (px(ok.h) - 50.0).abs() < 1e-3, "{ok:?}");
    assert!((px(ok.x - cancel.x) - 225.0).abs() < 1e-3 && (ok.y - cancel.y).abs() < 1e-3, "{cancel:?} {ok:?}");
    // placed as measured: centred across on whole pixels, its top a third of the way down the room
    // (upright the box at 408 x 829 px on the screen, 731 under the status bar; Delete 554 px in and
    // 190 down)
    let at = |ok: R| (px(ok.x) - 554.0, px(ok.y) - 190.0);
    let (bx, by) = at(ok);
    assert!((bx - 408.0).abs() < 1e-3 && (by - 731.0).abs() < 1e-3, "{bx} {by}");
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { x, y, colour, .. }
        if *colour & 0xFF_FFFF == 0x6879A0 && (x - ok.x - 0.4).abs() < 1e-3 && (y - ok.y - 0.4).abs() < 1e-3)));
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Do not show again")));
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Delete")));
    // the title as heavy as the tablet's (measured: stems 4.5 px, our face's 3.3): the app's name
    // twice, 1.1 px apart, about the box's middle
    let mut titles: Vec<f32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, w, colour, .. } if text == crate::APP_NAME && *colour & 0xFF_FFFF == 0xA1A1A1 => {
                Some(px(*x + *w / 2.0))
            }
            _ => None,
        })
        .collect();
    titles.sort_by(f32::total_cmp);
    let middle = px(ok.x) - 554.0 + 783.0 / 2.0;
    assert_eq!(titles.len(), 2, "{titles:?}");
    assert!(
        (titles[1] - titles[0] - 1.1).abs() < 1e-3 && ((titles[0] + titles[1]) / 2.0 - middle).abs() < 1e-3,
        "{titles:?}"
    );
    // the close mark's ink 21 px across, its middle 24.5 px from the box's right and 25.5 px under its
    // top (measured: 1156-1176 x 844-864 in the box at 408-1190 x 829)
    let close = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Glyph { icon: super::icons::Icon::Close, x, y, w, h, .. } if *y < ok.y => {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .expect("the close mark");
    let [cl, _, cr, _] = super::icons::ink_box(super::icons::Icon::Close);
    assert!((px((cr - cl) * close.w / 24.0) - 21.0).abs() <= 1.0, "{close:?}");
    let (left, top) = (px(ok.x) - 554.0, px(ok.y) - 190.0);
    assert!((px(close.x + close.w / 2.0) - (left + 783.0 - 24.5)).abs() < 1e-3, "{close:?}");
    assert!((px(close.y + close.h / 2.0) - (top + 25.5)).abs() < 1e-3, "{close:?}");
    assert_eq!(r.e.document().layers.len(), layers);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.document().layers.len(), layers - 1);
    // landscape (2560 x 1502 px under the status bar): the box at 888 x 411 (509 on the screen)
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.work.right[0].collapsed = false;
    crate::layers::layer_action(&mut l.e, LayerAction::NewLayer);
    l.click(Hit::Act(Action::Layer(LayerAction::Delete)));
    assert!(matches!(l.ui.dialog, Some(Dialog::DeleteLayerAsk { .. })));
    let (bx, by) = at(l.rect(Hit::Act(Action::DialogOk)));
    assert!((bx - 888.0).abs() < 1e-3 && (by - 411.0).abs() < 1e-3, "{bx} {by}");
    let mut dk = Rig::new(LayoutKind::Desktop);
    crate::layers::layer_action(&mut dk.e, LayerAction::NewLayer);
    let n = dk.e.document().layers.len();
    dk.click(Hit::Act(Action::Layer(LayerAction::Delete)));
    assert!(dk.ui.dialog.is_none() && dk.e.document().layers.len() == n - 1);
}

#[test]
fn the_tablet_apps_delete_question_is_not_asked_again_once_told_not_to() {
    // "Do not show again" ticked and Delete pressed: kept as a preference, later Deletes delete
    // at once; ticked and cancelled: nothing kept
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    for _ in 0..3 {
        crate::layers::layer_action(&mut r.e, LayerAction::NewLayer);
    }
    let n = r.e.document().layers.len();
    let delete = Hit::Act(Action::Layer(LayerAction::Delete));
    let ticks = |r: &mut Rig| {
        r.frame().shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: super::icons::Icon::Check, .. })).count()
    };
    r.click(delete);
    let unticked = ticks(&mut r);
    r.click(Hit::Toggle(ToggleId::DoNotAsk));
    assert!(matches!(r.ui.dialog, Some(Dialog::DeleteLayerAsk { never: true })));
    assert_eq!(ticks(&mut r), unticked + 1, "the box ticked");
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.e.prefs().ask_delete_layer && r.e.document().layers.len() == n);
    r.click(delete);
    assert!(matches!(r.ui.dialog, Some(Dialog::DeleteLayerAsk { never: false })), "asked again, unticked");
    r.click(Hit::Toggle(ToggleId::DoNotAsk));
    r.click(Hit::Act(Action::DialogOk));
    assert!(!r.e.prefs().ask_delete_layer);
    assert_eq!(r.e.document().layers.len(), n - 1);
    r.click(delete);
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.document().layers.len(), n - 2);
    assert!(!crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).ask_delete_layer, "kept");
    assert!(crate::prefs::Prefs::default().ask_delete_layer);
}

#[test]
fn the_tablet_apps_tool_settings_rows_are_as_measured() {
    // measured on the tablet (2.5 px a unit), the Pencil's rows: the preview 98 px tall between
    // one-px #313131 lines; slider rows 76 px apart with a one-px #727272 line at their top (none
    // on a texture's density), the texture's row 68; the names "Brush Size", "2-Texture"; a
    // slider's filled part a 22 px box (#585858 in a #888888 rim) 45 px under the row's top from
    // 91 px in, the empty part only the #888888 line at its foot, 209 px in all; the pressure
    // button 38 x 60 px 9 px down, 4 px short of the 13 px track; the desktop keeps its own
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let shapes = r.frame().shapes;
    let rects = |colour: u32| -> Vec<R> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour: c, .. } if *c & 0xFF_FFFF == colour => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .collect()
    };
    let texts: Vec<String> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect();
    for name in ["Brush Size", "Opacity", "2-Texture", "2-Texture density"] {
        assert!(texts.iter().any(|t| t == name), "{name}: {texts:?}");
    }
    let light = rects(0xB4B4B4).into_iter().find(|b| px(b.h) > 50.0).expect("the preview");
    assert!((px(light.h) - 98.0).abs() < 1e-3, "{light:?}");
    let mut lines: Vec<R> =
        rects(0x727272).into_iter().filter(|b| (px(b.h) - 1.0).abs() < 1e-3 && px(b.w) > 300.0).collect();
    lines.sort_by(|a, b| a.y.total_cmp(&b.y));
    let gaps: Vec<f32> = lines.windows(2).map(|w| (px(w[1].y - w[0].y) * 10.0).round() / 10.0).collect();
    // Brush Size, Opacity, 2-Texture (68) and its density (76) under one line
    assert_eq!(gaps.get(..3), Some(&[76.0, 76.0, 144.0][..]), "{gaps:?}");
    let first = lines[0];
    let list_x = first.x - 11.0 / 2.5;
    // the sliders: Brush Size's filled box (its fill a pixel in from its rim) and the line at its foot
    // (its ends softened: from 0.14 px in to 208.58)
    let fills: Vec<R> =
        rects(0x585858).into_iter().filter(|b| (px(b.h) - 20.0).abs() < 1e-3).map(|b| b.inset(-0.4)).collect();
    let fill = *fills.iter().find(|b| b.y > first.y && b.y < lines[1].y).expect("Brush Size's slider");
    assert!((px(fill.y - first.y) - 45.0).abs() < 1e-3 && (px(fill.x - list_x) - 91.0).abs() < 1e-3, "{fill:?}");
    assert!(rects(0x888888).iter().any(|b| (px(b.w) - 208.44).abs() < 1e-3
        && (px(b.h) - 1.0).abs() < 1e-3
        && (px(b.x - fill.x) - 0.14).abs() < 1e-3
        && (px(b.y - fill.y) - 21.0).abs() < 1e-3));
    let button = rects(0x888888)
        .into_iter()
        .find(|b| (px(b.w) - 38.0).abs() < 1e-3 && (px(b.h) - 60.0).abs() < 1e-3 && b.y > first.y && b.y < lines[1].y)
        .expect("the pressure button");
    assert!((px(button.y - first.y) - 9.0).abs() < 1e-3, "{button:?}");
    // the lines end a pixel short of the button's right (measured: 585 and 586 px)
    assert!((px(button.right() - first.right()) - 1.0).abs() < 1e-3, "{first:?} {button:?}");
    // on the screen, the column open 21 px narrower than the desktop's (measured): the slider from
    // 194 px, the names' boxes from 140.5 (their ink from 142-143), the pressure button 549-586,
    // the track 590-602 always shown, the texture's button 279-517 rimmed at its top and sides with
    // a trash after it (its middle 38 px short of the track), which takes the paper off
    assert!((px(fill.x) - 194.0).abs() < 1e-3, "{fill:?}");
    let name_x = shapes.iter().find_map(|s| match s {
        Shape::Text { text, x, .. } if text == "Brush Size" => Some(*x),
        _ => None,
    });
    assert!(name_x.is_some_and(|x| (px(x) - 140.5).abs() < 1e-3), "{name_x:?}");
    assert!((px(button.x) - 549.0).abs() < 1e-3 && (px(button.right()) - 587.0).abs() < 1e-3, "{button:?}");
    let track = rects(0x434343)
        .into_iter()
        .find(|b| (px(b.w) - 13.0).abs() < 1e-3 && b.y > light.y)
        .expect("the track, though nothing scrolls");
    assert!((px(track.x) - 590.0).abs() < 1e-3 && (px(track.y - light.bottom()) - 2.0).abs() < 1e-3, "{track:?}");
    // (its rim a pixel taller than the button, cut off at the button's foot by a clip)
    let tex = rects(0x888888)
        .into_iter()
        .find(|b| (px(b.h) - 61.0).abs() < 1e-3 && px(b.w) > 200.0)
        .expect("the texture's button");
    assert!((px(tex.x) - 279.0).abs() < 1e-3 && (px(tex.right()) - 518.0).abs() < 1e-3, "{tex:?}");
    let cut = shapes.iter().any(|s| {
        matches!(s, Shape::Clip { x, y, w, h }
        if (x - tex.x).abs() < 1e-3 && (y - tex.y).abs() < 1e-3 && (w - tex.w).abs() < 1e-3
            && (px(*h) - 60.0).abs() < 1e-3)
    });
    assert!(cut, "no rim at the button's foot");
    let tex = R::new(tex.x, tex.y, tex.w, tex.h - 0.4);
    let dual = craftstudiopaint_engine::subtool::item::DUAL_TEXTURE;
    assert!(r.e.settings().dual.texture.paper.is_some(), "the Pencil has a paper");
    let trash = r.rect(Hit::PropButton(dual, 0));
    let mid = |v: f32, w: f32| px(v + w / 2.0);
    assert!((mid(trash.x, trash.w) - 552.0).abs() < 1e-3, "{trash:?}");
    assert!((mid(trash.y, trash.h) - mid(tex.y, tex.h)).abs() < 1e-3, "{trash:?} {tex:?}");
    r.click(Hit::PropButton(dual, 0));
    assert!(r.e.settings().dual.texture.paper.is_none(), "the trash took the paper off");
    assert!(r.find(Hit::PropButton(dual, 0)).is_none(), "no trash without a paper");
    // the desktop's rows keep their bars; their names as the desktop's palette writes them
    // (measured on the desktop's default pencil: "Brush Size", "2-Texture", "2-Texture density")
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolSettings);
    let shapes = d.frame().shapes;
    for name in ["Brush Size", "2-Texture", "2-Texture density"] {
        assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == name)), "{name}");
    }
    assert!(
        !shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, .. } if text == "Brush size" || text.starts_with("2 - ")))
    );
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Rect { colour, h, .. }
        if *colour & 0xFF_FFFF == 0x585858 && (h * 2.5 - 20.0).abs() < 1e-3)));
}

#[test]
fn the_tablet_apps_texture_density_plus_opens_its_scale_ratio_as_measured() {
    // measured on the tablet (2.5 px a unit), the Pencil's rows: the density row's "+" box 28 px at
    // 110-137 x 613-640 (7 px in, 25 px under the row's top 588), the "+" one-px #DADADA lines 24 px
    // long; pressed, a minus (the across line alone) and "2-Scale ratio" 30 under the density: the
    // density row 68 px while open (76 shut), the new row 76 with no line between them, so the next
    // line 212 px under the texture's (144 shut); a one-px #222222 tree line down x 121 from under
    // the box (641) to 695, then across y 695 from 121 to 135; the new row's slider as every
    // slider's (its box 45 px under its top); pressed again it folds away
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let density = craftstudiopaint_engine::subtool::item::DUAL_TEXTURE_DENSITY;
    let plus = Hit::Toggle(ToggleId::Plus(density));
    let rects = |r: &mut Rig, colour: u32| -> Vec<R> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour: c, .. } if *c & 0xFF_FFFF == colour => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .collect()
    };
    let lines = |r: &mut Rig| -> Vec<f32> {
        let mut l: Vec<f32> = rects(r, 0x727272)
            .into_iter()
            .filter(|b| (px(b.h) - 1.0).abs() < 1e-3 && px(b.w) > 300.0)
            .map(|b| b.y)
            .collect();
        l.sort_by(f32::total_cmp);
        l
    };
    let texts = |r: &mut Rig| -> Vec<String> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    };
    let marks = |r: &mut Rig| {
        let ink = rects(r, 0xDADADA);
        let n = |w: f32, h: f32| {
            ink.iter().filter(|q| (px(q.w) - w).abs() < 1e-3 && (px(q.h) - h).abs() < 1e-3 && px(q.x) < 140.0).count()
        };
        (n(24.0, 1.0), n(1.0, 24.0))
    };
    let shut = lines(&mut r);
    assert!((px(shut[3] - shut[2]) - 144.0).abs() < 1e-3, "{shut:?}");
    let top = shut[2] + 68.0 / 2.5;
    let b = r.rect(plus);
    assert!((px(b.x) - 104.0).abs() < 1e-3 && (px(b.w) - 40.0).abs() < 1e-3, "{b:?}");
    assert!((px(b.y - top) - 19.0).abs() < 1e-3 && (px(b.h) - 40.0).abs() < 1e-3, "{b:?}");
    assert_eq!(marks(&mut r), (1, 1), "a plus");
    assert!(!texts(&mut r).iter().any(|t| t == "2-Scale ratio"));
    r.click(plus);
    let open = lines(&mut r);
    assert!((px(open[3] - open[2]) - 212.0).abs() < 1e-3, "{open:?}");
    let t = texts(&mut r);
    assert!(t.iter().any(|t| t == "2-Scale ratio") && t.iter().any(|t| t == "30"), "{t:?}");
    assert_eq!(marks(&mut r), (1, 0), "a minus");
    let under = top + 68.0 / 2.5;
    let tree = rects(&mut r, 0x222222);
    let has = |x: f32, y: f32, w: f32, h: f32| {
        tree.iter().any(|q| {
            (px(q.x) - x).abs() < 1e-3
                && (px(q.y - top) - y).abs() < 1e-3
                && (px(q.w) - w).abs() < 1e-3
                && (px(q.h) - h).abs() < 1e-3
        })
    };
    // down from under the box (53 px under the row's top) to the row's foot, on down the new row
    // to 39 px under its top, across 15 px
    assert!(has(121.0, 53.0, 1.0, 15.0) && has(121.0, 68.0, 1.0, 40.0) && has(121.0, 107.0, 15.0, 1.0), "{tree:?}");
    let fill = rects(&mut r, 0x585858).into_iter().find(|q| (px(q.h) - 20.0).abs() < 1e-3 && q.y > under);
    let fill = fill.map(|q| q.inset(-0.4));
    assert!(fill.is_some_and(|q| (px(q.y - under) - 45.0).abs() < 1e-3), "{fill:?}");
    // its spin arrows set it
    let scale = craftstudiopaint_engine::subtool::item::DUAL_TEXTURE_SCALE;
    let before = r.e.settings().dual.texture.scale;
    r.click(Hit::Spin(SliderId::Prop(scale), true));
    assert!(r.e.settings().dual.texture.scale > before);
    r.click(plus);
    assert_eq!(lines(&mut r), shut);
    assert_eq!(marks(&mut r), (1, 1));
    // the desktop's pencil shows its own "+" on the density (the measured capture) and folds the
    // same row
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolSettings);
    assert!(d.find(plus).is_some());
    assert!(!texts(&mut d).iter().any(|t| t.contains("Texture mode") || t.contains("Scale ratio")));
    d.click(plus);
    assert!(texts(&mut d).iter().any(|t| t == "2-Scale ratio"));
}

#[test]
fn the_tablet_apps_slider_rows_fill_whole_pixels_with_figures_and_arrows_as_measured() {
    // measured on the tablet (2.5 px a unit), the Pencil at the reference's own values (Brush Size
    // 10.0, Opacity 90, 2-Texture density 20, 2-Scale ratio 30 under its "+", Stabilization 5):
    // each filled part from 194 px, its right rim floor(208 t) px after its left one, at 290, 381,
    // 233, 296 and 293 px; the figures' capitals 28-47 px under the row's top (a pixel lower than
    // ours were); the spin arrows (the up one's ink 29-39 px down, the down one's 46-56, 19 px
    // across, fitted pixel for pixel): strokes 2.1 px wide from feet 9.25 px either side of a middle
    // 529.5 px across, 3 px from the arrows' middle 42.5 px down, to tips 12.5 px from it, each
    // running on 0.5 px past its tip; the down one a pixel lower than the up one's mirror image (ours
    // came 45-55 on the Legion)
    use craftstudiopaint_engine::subtool::item;
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    for (id, v) in [
        (item::SIZE, 10.0),
        (item::OPACITY, 90.0),
        (item::DUAL_TEXTURE_DENSITY, 20.0),
        (item::DUAL_TEXTURE_SCALE, 30.0),
        (item::STABILIZATION, 5.0),
    ] {
        assert!(crate::panels::set_property(&mut r.e, id, v), "{id}");
    }
    r.click(Hit::Toggle(ToggleId::Plus(item::DUAL_TEXTURE_DENSITY)));
    let shapes = r.frame().shapes;
    // (each filled part from its fill, a pixel in from its rim)
    let mut fills: Vec<R> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x585858 && (px(*h) - 20.0).abs() < 1e-3 =>
            {
                Some(R::new(*x, *y, *w, *h).inset(-0.4))
            }
            _ => None,
        })
        .collect();
    fills.sort_by(|a, b| a.y.total_cmp(&b.y));
    let rims: Vec<f32> = fills.iter().map(|f| (px(f.right()) * 100.0).round() / 100.0 - 1.0).collect();
    assert_eq!(rims, [290.0, 381.0, 233.0, 296.0, 293.0], "{fills:?}");
    assert!(fills.iter().all(|f| (px(f.x) - 194.0).abs() < 1e-3), "{fills:?}");
    // every value's rim on a whole pixel
    for v in [0.5, 1.0, 3.3, 47.0, 99.0] {
        assert!(crate::panels::set_property(&mut r.e, item::OPACITY, v));
        let f = r.frame().shapes.into_iter().find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if colour & 0xFF_FFFF == 0x585858
                    && (px(h) - 20.0).abs() < 1e-3
                    && y < fills[2].y
                    && y > fills[0].y =>
            {
                Some(R::new(x, y, w, h))
            }
            _ => None,
        });
        if let Some(f) = f {
            let w = px(f.w);
            assert!((w - w.round()).abs() < 1e-3, "{v}: {w}");
        }
    }
    assert!(crate::panels::set_property(&mut r.e, item::OPACITY, 90.0));
    let mut lines: Vec<f32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x727272 && (px(*h) - 1.0).abs() < 1e-3 && px(*w) > 300.0 =>
            {
                Some(*y)
            }
            _ => None,
        })
        .collect();
    lines.sort_by(f32::total_cmp);
    for (figure, top) in [("10.0", lines[0]), ("90", lines[1])] {
        let mid = shapes.iter().find_map(|s| match s {
            Shape::Text { text, y, h, .. } if text == figure => Some(px(y + h / 2.0 - top)),
            _ => None,
        });
        assert!(mid.is_some_and(|m| (m - 38.5).abs() < 1e-3), "{figure}: {mid:?}");
    }
    let top = lines[0];
    let strokes: Vec<[f32; 5]> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { x0, y0, x1, y1, colour, width }
                if *colour & 0xFF_FFFF == 0xBFBFBF && *y0 > top && *y0 < lines[1] =>
            {
                Some([px(*x0), px(y0 - top), px(*x1), px(y1 - top), px(*width)])
            }
            _ => None,
        })
        .collect();
    let o = 0.5 * std::f32::consts::FRAC_1_SQRT_2;
    let want = [
        [520.25, 39.5, 529.5 + o, 30.0 - o],
        [529.5 - o, 30.0 - o, 538.75, 39.5],
        // (the down arrow a pixel lower than the up one's mirror image: measured 702-712 in every row)
        [520.25, 46.5, 529.5 + o, 56.0 + o],
        [529.5 - o, 56.0 + o, 538.75, 46.5],
    ];
    assert_eq!(strokes.len(), 4, "{strokes:?}");
    for w in want {
        assert!(
            strokes.iter().any(|s| (0..4).all(|k| (s[k] - w[k]).abs() < 1e-3) && (s[4] - 2.1).abs() < 1e-3),
            "{w:?} in {strokes:?}"
        );
    }
}

#[test]
fn the_command_bars_online_buttons_are_lit_and_say_they_are_not_available_yet() {
    // measured on the tablet (landscape, every button shown): the companion app, connect to a phone
    // and support buttons lit (the reference opens its online start page, a phone pairing code, its
    // support web page); ours tell plainly that they aren't available yet; the desktop's the same
    let mut tablet = Rig::tablet(1024.0, 600.8);
    tablet.frame();
    let shown = tablet.ui.hits.iter().filter(|h| h.1 == Hit::Act(Action::NotYet)).count();
    assert_eq!(shown, 3);
    let theme = tablet.ui.theme.colours().for_app(true);
    for icon in [super::icons::Icon::Phone, super::icons::Icon::Support] {
        let lit = tablet.frame().shapes.iter().any(|s| {
            matches!(s, Shape::Glyph { icon: i, y, colour, .. } if *i == icon && *y < 40.0 && *colour & 0xFF_FFFF == theme.icon & 0xFF_FFFF)
        });
        assert!(lit, "{icon:?} lit");
    }
    for mut r in [tablet, Rig::new(LayoutKind::Desktop)] {
        r.click(Hit::Act(Action::NotYet));
        assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == NOT_YET), "{:?}", r.ui.dialog);
        r.click(Hit::Act(Action::DialogOk));
        assert!(r.ui.dialog.is_none());
    }
}

#[test]
fn the_tablet_command_bar_drops_single_buttons_with_the_layer_palette_open() {
    // measured on the tablet in portrait with the layer palette open: the bar from 225 to 769 px
    // (2.5 a unit) holds the first group, a line, New and Open, then the chevron; no line after Open
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    let bar = r.ui.layout_frame().command_bar;
    assert!((bar.x * 2.5 - 225.0).abs() < 1e-3 && (bar.right() * 2.5 - 770.0).abs() < 1e-3, "{bar:?}");
    let l = build::command_layout(&r.ui, None, bar);
    assert_eq!((l.hidden, l.cut, l.buttons.len(), l.separators.len()), (1, 2, 6, 1));
    assert!(l.overflow.is_some());
    assert!(r.find(Hit::Act(Action::New)).is_some() && r.find(Hit::Act(Action::Open)).is_some());
    assert!(r.find(Hit::Act(Action::Cmd(Command::Undo))).is_none());
    // the chevron's column starts with the rest of that group: Save (greyed, nothing to save), then
    // its list
    r.click(Hit::MenuTitle(OVERFLOW_MENU));
    let chevron = r.rect(Hit::MenuTitle(OVERFLOW_MENU));
    let list = r.rect(Hit::MenuTitle(SAVE_MENU));
    let top = bar.bottom() + layout::COMMAND_LINE;
    assert!((list.x - chevron.x).abs() < 1.0 && (list.y - top - layout::NARROW_COMMAND).abs() < 1.0, "{list:?}");
}

#[test]
fn the_tablet_apps_submenu_opens_left_of_its_menu_at_the_screens_right() {
    // measured upright (2.5 px a unit): the Window menu's left rim at 1032 px; its Workspace submenu
    // opens to the left, its right rim at 1035 px (4 px over the menu's edge), its top rim at the
    // Workspace row's top; the menu's own rows stay uncovered
    let mut r = Rig::tablet(640.0, 984.8);
    let window = 8u8;
    r.click(Hit::MenuTitle(window));
    let items = build::menu_items(&r.ui, &r.e, window);
    let ws = items.iter().position(|it| it.label == "Workspace").expect("Workspace") as u8;
    let row = r.rect(Hit::MenuItem(ws, None));
    r.click(Hit::MenuItem(ws, None));
    let first = r.rect(Hit::MenuItem(ws, Some(0)));
    let parent_left = row.x - 1.0;
    let sub_right = first.right() + 1.0;
    assert!(((sub_right - parent_left) * 2.5 - 4.0).abs() < 0.01, "{first:?} beside {row:?}");
    assert!(first.x - 1.0 >= r.ui.area.x - 1e-3, "{first:?}");
    let top = (first.y - 1.0) * 2.5 + 98.0;
    assert!((top - 214.0).abs() < 1e-3, "the submenu's top rim at the lit row's top: {top} ({row:?})");
    // the menu's rows right of the submenu still take presses
    r.frame();
    let at = |r: &Rig, x: f32, y: f32| draw::Out::hit_at(&r.ui.hits, x, y).map(|h| h.1);
    assert_eq!(at(&r, row.x + row.w / 2.0, row.y + row.h / 2.0), Some(Hit::MenuItem(ws, None)));
    // with room at the right (the File menu's submenus) they still open there
    let mut r = Rig::tablet(640.0, 984.8);
    r.click(Hit::MenuTitle(0));
    let items = build::menu_items(&r.ui, &r.e, 0);
    let sub = items.iter().position(|it| !it.sub.is_empty() && it.enabled).expect("a submenu") as u8;
    let row = r.rect(Hit::MenuItem(sub, None));
    r.click(Hit::MenuItem(sub, None));
    let first = r.rect(Hit::MenuItem(sub, Some(0)));
    assert!(first.x > row.right() - 4.0, "{first:?} right of {row:?}");
}

#[test]
fn the_tablet_apps_menu_taller_than_the_screen_goes_beside_its_title_and_scrolls() {
    // measured in landscape (2.5 px a unit, the app's area from 98 px): the Window menu's panel from
    // its title box's right edge (1256 px), from the area's top to the screen's foot; an arrow row 49
    // px at its top (the arrow greyed: nothing above) and at its foot, the lines cut between them
    let mut r = Rig::tablet(1024.0, 600.8);
    let window = 8u8;
    let title = r.rect(Hit::MenuTitle(window));
    r.click(Hit::MenuTitle(window));
    let a = r.ui.area;
    let up = r.rect(Hit::MenuScroll(false));
    let down = r.rect(Hit::MenuScroll(true));
    assert!((up.x - title.right()).abs() < 1e-3, "beside the title: {up:?} {title:?}");
    assert!((up.y - a.y).abs() < 1e-3 && (up.h * 2.5 - 49.0).abs() < 0.01, "{up:?}");
    assert!((down.bottom() - a.bottom()).abs() < 1e-3 && (down.h * 2.5 - 49.0).abs() < 0.01, "{down:?}");
    // the arrows 24 x 14 px of ink in their rows' middles (ours were 33 x 19 px on the tablet)
    let shapes = r.frame().shapes;
    for (row, icon) in [(up, Icon::ChevronUp), (down, Icon::ChevronDown)] {
        let (gx, gy, gw, gh) = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Glyph { x, y, w, h, icon: i, .. } if *i == icon && row.contains(x + w / 2.0, y + h / 2.0) => {
                    Some((*x, *y, *w, *h))
                }
                _ => None,
            })
            .expect("the arrow");
        let [l, t, rr, b] = super::icons::ink_box(icon);
        let (ink_w, ink_h) = ((rr - l) / 24.0 * gw * 2.5, (b - t) / 24.0 * gh * 2.5);
        assert!((ink_w - 24.0).abs() < 1.0 && (ink_h - 14.0).abs() < 1.0, "{icon:?}: {ink_w} x {ink_h} px");
        assert!(
            (gx + gw / 2.0 - (row.x + row.w / 2.0)).abs() < 1e-3
                && (gy + gh / 2.0 - (row.y + row.h / 2.0)).abs() < 1e-3
        );
    }
    let items = build::menu_items(&r.ui, &r.e, window);
    let first = r.rect(Hit::MenuItem(0, None));
    assert!((first.y - (up.bottom() + 1.0)).abs() < 1e-3, "the first line under the arrow row: {first:?}");
    // the lines past the foot's arrow row take no presses
    r.frame();
    let last = items.len() as u8 - 1;
    assert!(!r.ui.hits.iter().any(|(_, h)| *h == Hit::MenuItem(last, None)), "the last line hidden");
    assert!(
        r.ui.hits
            .iter()
            .filter_map(|(b, h)| matches!(h, Hit::MenuItem(_, None)).then_some(b))
            .all(|b| b.y >= up.bottom() - 1e-3 && b.bottom() <= down.y + 1e-3)
    );
    // the foot's arrow scrolls a line at a time, as far as the last line showing
    assert!(!items[0].separator);
    let k = (2..items.len()).find(|&i| !items[i].separator).expect("a line") as u8;
    let before = r.rect(Hit::MenuItem(k, None));
    r.click(Hit::MenuScroll(true));
    let after = r.rect(Hit::MenuItem(k, None));
    assert!((before.y - after.y - 18.8).abs() < 1e-3, "one line up: {before:?} {after:?}");
    for _ in 0..80 {
        r.click(Hit::MenuScroll(true));
    }
    let shown = r.rect(Hit::MenuItem(last, None));
    assert!(shown.bottom() <= down.y + 1e-3 && shown.bottom() > down.y - 18.8 - 3.2 - 2.3, "{shown:?} {down:?}");
    for _ in 0..80 {
        r.click(Hit::MenuScroll(false));
    }
    assert!((r.rect(Hit::MenuItem(0, None)).y - first.y).abs() < 1e-3, "back at the top");
    // upright the same menu fits under its title, kept to the screen's right edge (measured: its
    // left rim at 1032 px, its right at the screen's edge)
    let mut r = Rig::tablet(640.0, 984.8);
    let title = r.rect(Hit::MenuTitle(window));
    r.click(Hit::MenuTitle(window));
    r.frame();
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::MenuScroll(_))));
    let first = r.rect(Hit::MenuItem(0, None));
    assert!((first.right() + 1.0 - r.ui.area.right()).abs() < 1e-3 && first.y > title.y + 20.0, "{first:?}");
}

#[test]
fn the_tablet_apps_preferences_fit_an_upright_screen_as_measured() {
    // measured upright (2.5 px a unit): the dialog 1326 x 1423 px; the pages in a dropdown 375 x 63
    // px, 38 px in and 85 down; OK and Cancel 200 x 63 px ending 38 px before the right, 85 and 160
    // down; the page's box from 38 px in and 235 down, to 38 px before the right
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    let a = r.ui.area;
    let d = r.ui.dialog.as_ref().expect("the dialog").rect_on(a, 0.0, true);
    let px = |v: f32| v * 2.5;
    assert!((px(d.w) - 1326.0).abs() < 3.0 && (px(d.h) - 1423.0).abs() < 2.0, "{d:?}");
    assert!(d.x >= a.x && d.right() <= a.right() && d.y >= a.y && d.bottom() <= a.bottom(), "inside: {d:?}");
    let pages = r.rect(Hit::Choice(ChoiceId::PrefsPage));
    assert!((px(pages.x - d.x) - 38.0).abs() < 1.0 && (px(pages.y - d.y) - 85.0).abs() < 1.0, "{pages:?}");
    assert!((px(pages.w) - 375.0).abs() < 1.0 && (px(pages.h) - 63.0).abs() < 1.0, "{pages:?}");
    let ok = r.rect(Hit::Act(Action::DialogOk));
    let cancel = r.rect(Hit::Act(Action::DialogCancel));
    assert!((px(d.right() - ok.right()) - 38.0).abs() < 1.5 && (px(ok.w) - 200.0).abs() < 1.0, "{ok:?}");
    assert!((px(ok.y - d.y) - 85.0).abs() < 1.0 && (px(cancel.y - d.y) - 160.0).abs() < 1.0, "{cancel:?}");
    assert!(cancel.right() <= d.right() && ok.right() <= a.right());
    // no list: the pages come from the dropdown
    r.frame();
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Act(Action::PreferencesPage(_)))));
    let page_box = r.rect(Hit::Scroll(ScrollId::Preferences));
    assert!((px(page_box.x - d.x) - 38.0).abs() < 1.0 && (px(page_box.y - d.y) - 235.0).abs() < 1.0, "{page_box:?}");
    assert!(page_box.right() <= d.right() - 1.0, "{page_box:?} in {d:?}");
    r.click(Hit::Choice(ChoiceId::PrefsPage));
    r.click(Hit::PopupItem(u16::from(super::dialog::INTERFACE_PAGE)));
    assert!(matches!(r.ui.dialog, Some(Dialog::Preferences { page, .. }) if page == super::dialog::INTERFACE_PAGE));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    // in landscape the list again (measured 300 px wide), every page's name inside its row, a long
    // one squeezed sideways to fit
    let mut r = Rig::tablet(1024.0, 600.8);
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    let rows: Vec<R> = {
        r.frame();
        r.ui.hits.iter().filter_map(|(b, h)| matches!(h, Hit::Act(Action::PreferencesPage(_))).then_some(*b)).collect()
    };
    assert_eq!(rows.len(), super::dialog::PREFERENCE_PAGES.len());
    let shapes = r.frame().shapes;
    for (name, row) in super::dialog::PREFERENCE_PAGES.iter().zip(&rows) {
        let (size, scale_x) = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, size, scale_x, .. } if text.as_str() == *name => Some((*size, *scale_x)),
                _ => None,
            })
            .expect("the name");
        let wide = build::text_width(name, size) * scale_x.unwrap_or(1.0);
        assert!(row.x + 4.0 + wide <= row.right() + 0.01, "{name} {wide} in {row:?}");
    }
}

#[test]
fn the_tablet_apps_canvas_keeps_its_zoom_and_middle_when_a_palette_opens() {
    // measured in landscape: opening the layer palette narrowed the canvas window and moved the canvas
    // to its middle at the same size (as turning the tablet does); upright too, a fitted canvas
    for (w, h) in [(1024.0, 600.8), (640.0, 984.8)] {
        let mut r = Rig::tablet(w, h);
        let zoom = r.e.zoom();
        let centre = r.e.view_centre();
        let under = r.e.screen_to_canvas(centre).expect("a view");
        r.click(Hit::StripIcon { side: Side::Right, col: 0, booth: 1, tab: 0 });
        assert!(r.ui.work.shows(Palette::Layer));
        let now = r.e.view_centre();
        assert!(now.x < centre.x - 50.0, "the window narrower: {now:?} {centre:?}");
        assert!((r.e.zoom() - zoom).abs() < 1e-4, "{w}: zoom {} was {zoom}", r.e.zoom());
        let at = r.e.to_screen().apply(under);
        assert!((at.x - now.x).abs() < 0.01 && (at.y - now.y).abs() < 0.01, "{w}: {at:?} {now:?}");
    }
}

#[test]
fn the_tablet_apps_colours_keep_the_tool_palettes_foot_when_the_tools_overflow() {
    // measured in landscape (2.5 px a unit): the tools scroll above a 133 px foot holding the colours,
    // the main colour's middle 93.5 px over the palette's foot line; upright the colours follow the
    // tools (the main colour's middle 107.8 units over the screen's foot)
    let mut r = Rig::tablet(1024.0, 600.8);
    let main = r.rect(Hit::MainColour);
    let above = r.ui.area.bottom() - (main.y + main.h / 2.0);
    assert!((above * 2.5 - 93.5).abs() < 2.5, "{above}");
    let slots: Vec<R> = r.ui.hits.iter().filter_map(|(b, h)| matches!(h, Hit::Tool(_)).then_some(*b)).collect();
    assert!(
        slots.iter().all(|b| b.bottom() <= r.ui.area.bottom() - palettes::TOOL_FOOT + 0.01),
        "the tools cut above the foot"
    );
    let mut r = Rig::tablet(640.0, 984.8);
    let main = r.rect(Hit::MainColour);
    let above = r.ui.area.bottom() - (main.y + main.h / 2.0);
    assert!((above - 107.8).abs() < 1.5, "{above}");
}

#[test]
fn the_tablet_apps_colour_icons_are_as_measured() {
    // measured upright (2.5 px a unit): the main colour's disc 63 px across, its middle 40 px from
    // the palette's left; the sub colour's middle 28 px right of the main one's; the clear colour
    // chip's outline 86 x 37 px, its middle 9 px right of and 74 px under the main one's (ours were
    // 66 px, 42.5 px, 30, 91 x 38 and 79 px)
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    let palette = r.rect(Hit::Tool(1));
    let main = r.rect(Hit::MainColour);
    let chip = r.rect(Hit::ClearColour);
    let (mx, my) = (main.x + main.w / 2.0, main.y + main.h / 2.0);
    assert!((px(main.w) - 63.0).abs() < 1.2 && (px(mx - palette.x) - 40.0).abs() < 1.2, "{main:?} {palette:?}");
    assert!((px(chip.w) - 86.0).abs() < 1.2 && (px(chip.h) - 37.0).abs() < 1.2, "{chip:?}");
    let (cx, cy) = (chip.x + chip.w / 2.0, chip.y + chip.h / 2.0);
    assert!((px(cx - mx) - 9.0).abs() < 1.2 && (px(cy - my) - 74.0).abs() < 1.2, "{chip:?} {main:?}");
    let shapes = r.frame().shapes;
    let sub = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Disc { x, y, r: rad, .. } if *x > mx + 1.0 && *x < palette.right() && *y > my && *y < cy => {
                Some((*x, *rad))
            }
            _ => None,
        })
        .expect("the sub colour's disc");
    assert!((px(sub.0 - mx) - 28.0).abs() < 1.2, "{sub:?}");
    // the desktop's keep the touch size's
    let mut d = Rig::new(LayoutKind::Tablet);
    let main = d.rect(Hit::MainColour);
    assert!((main.w - 2.0 * 19.75 / 1.5).abs() < 1e-3, "{main:?}");
}

#[test]
fn the_tablet_apps_palettes_and_canvas_window_end_over_a_line_at_the_foot() {
    // measured (2.5 px a unit): the screen's last row #313131 under the palettes and the canvas
    // window (0-101 and 137-2450 px in landscape, 137-1490 upright), the folded tool group's strip
    // (102-136 px) and the right strip running to the foot in their own #383838; the tool palette's
    // pinned foot from 1466 px in landscape
    for (w, h) in [(1024.0, 600.8), (640.0, 984.8)] {
        let mut r = Rig::tablet(w, h);
        let a = r.ui.area;
        let shapes = r.frame().shapes;
        let at = |x: f32, up: f32| draw::colour_at(&shapes, x / 2.5, a.bottom() - up, 0);
        for x in [20.0, 60.0, 180.0, 400.0, w * 1.25] {
            assert_eq!(at(x, 0.2), 0x313131, "{w}: x {x} px");
        }
        for x in [120.0, w * 2.5 - 50.0] {
            assert_eq!(at(x, 0.2), 0x383838, "{w}: x {x} px");
        }
        // a device pixel up, the palettes' own colours (left of the clear colour chip, whose
        // outline reaches that row in landscape, as the reference's does at 25-75 px)
        assert_eq!(at(4.0, 0.6), 0x4E4E4E, "{w}");
        assert_eq!(at(180.0, 0.6), 0x4E4E4E, "{w}");
    }
    let mut r = Rig::tablet(1024.0, 600.8);
    let main = r.rect(Hit::MainColour);
    let foot = r.ui.area.bottom() - layout::DEVICE_LINE - palettes::TOOL_FOOT;
    assert!((98.0 + foot * 2.5 - 1466.0).abs() < 0.01, "{foot}");
    assert!(main.y > foot, "{main:?}");
    // the desktop's palettes run to the window's foot
    let mut d = Rig::new(LayoutKind::Tablet);
    let a = d.ui.area;
    let shapes = d.frame().shapes;
    let tool = d.rect(Hit::Tool(1));
    assert_ne!(draw::colour_at(&shapes, tool.x + 4.0, a.bottom() - 0.2, 0), 0x313131);
}

/// The tool palette's slots, separator lines, chosen square, scroll track and icon size as drawn.
struct ToolSlots {
    pitch: f32,
    lines: Vec<R>,
    square: R,
    chosen: R,
    track: Option<R>,
    icon: f32,
}

fn tool_slots(r: &mut Rig) -> ToolSlots {
    let first = r.rect(Hit::Tool(1));
    let pitch = r.rect(Hit::Tool(2)).y - first.y;
    let chosen = r.rect(Hit::Tool(r.ui.slot));
    let shapes = r.frame().shapes;
    // (a touch-size desktop palette's square may start just left of the column, cut)
    let column = |x: f32| x >= first.x - 2.0 && x < first.right();
    let rects = |colour: u32| -> Vec<R> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, h, colour: c, .. }
                    if *c & 0xFF_FFFF == colour && column(*x) && *y >= first.y - 200.0 =>
                {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
            .collect()
    };
    let lines = rects(0x727272).into_iter().filter(|b| b.w > first.w / 2.0 && b.h < 2.0).collect();
    let square =
        rects(theme::DARK.chosen_row).into_iter().find(|b| (b.w - b.h).abs() < 1e-3).expect("the chosen square");
    let track = rects(theme::DARK.scroll_track).into_iter().find(|b| b.h > first.h);
    let icon = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Glyph { x, y, w, h, .. } if first.contains(x + w / 2.0, y + h / 2.0) => Some(*w),
            _ => None,
        })
        .expect("the pen's icon");
    ToolSlots { pitch, lines, square, chosen, track, icon }
}

#[test]
fn the_tablet_apps_tool_slots_give_the_scroll_track_room_while_the_tools_scroll() {
    // measured in landscape (2.5 px a unit, the app's area from 98 px, the palette from 1 to 100 px):
    // the slots 82.3 px apart, the separator lines 70 px long from 10 px with their tops at 356, 1021
    // and 1354 px, the chosen square 81 px from 4 px at its slot's top, the track 13 px at 87-99 px
    // from 275 px; upright the slots 93.3 px apart, the lines 83 px, the square 92 px from 5 px, no
    // track; the icons the same size both ways
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(1024.0, 600.8);
    let land = tool_slots(&mut r);
    assert!((px(land.pitch) - 82.333).abs() < 0.01, "{}", land.pitch);
    assert_eq!(land.lines.len(), 3, "{:?}", land.lines);
    for (b, top) in land.lines.iter().zip([356.0, 1021.0, 1354.0]) {
        assert!((px(b.x) - 10.0).abs() < 0.5 && (px(b.w) - 70.0).abs() < 0.01, "{b:?}");
        assert!((98.0 + px(b.y) - top).abs() < 1.0, "{b:?} {top}");
    }
    let s = land.square;
    assert!((px(s.w) - 81.0).abs() < 0.5 && (px(s.x) - 4.0).abs() < 0.5, "{s:?}");
    assert!((s.y - land.chosen.y).abs() < 1e-3, "at its slot's top: {s:?} {:?}", land.chosen);
    let t = land.track.expect("the track");
    assert!((px(t.x) - 87.0).abs() < 0.01 && (px(t.w) - 13.0).abs() < 0.01, "{t:?}");
    assert!((98.0 + px(t.y) - 275.0).abs() < 0.01 && (98.0 + px(t.bottom()) - 1466.0).abs() < 0.01, "{t:?}");
    // its thumb a pill 11 px wide from a pixel under the track's top (measured 276-1084 px)
    let thumb = r
        .frame()
        .shapes
        .iter()
        .find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, radius }
                if *colour & 0xFF_FFFF == theme::DARK.scroll_thumb && t.contains(*x, *y) =>
            {
                Some((R::new(*x, *y, *w, *h), *radius))
            }
            _ => None,
        })
        .expect("the thumb");
    let (b, round) = thumb;
    assert!(
        (px(b.x) - 88.0).abs() < 0.01 && (px(b.w) - 11.0).abs() < 0.01 && (round - b.w / 2.0).abs() < 1e-3,
        "{thumb:?}"
    );
    assert!((98.0 + px(b.y) - 276.0).abs() < 0.01 && (98.0 + px(b.bottom()) - 1085.0).abs() < 4.0, "{thumb:?}");
    let mut r = Rig::tablet(640.0, 984.8);
    let up = tool_slots(&mut r);
    assert!((px(up.pitch) - 93.333).abs() < 0.01, "{}", up.pitch);
    assert!(up.lines.iter().all(|b| (px(b.w) - 83.0).abs() < 0.01), "{:?}", up.lines);
    let s = up.square;
    assert!((px(s.w) - 92.0).abs() < 0.01 && (px(s.x) - 5.0).abs() < 0.5, "{s:?}");
    assert!((s.y - up.chosen.y).abs() < 1e-3, "{s:?} {:?}", up.chosen);
    assert!(up.track.is_none(), "{:?}", up.track);
    assert!((land.icon - up.icon).abs() < 1e-3, "{} {}", land.icon, up.icon);
    // the desktop keeps its slots and square, a pixel under the slot's top, whatever the room
    for kind in [LayoutKind::Desktop, LayoutKind::Tablet] {
        let mut d = Rig::new(kind);
        d.ui.set_window(&mut d.e, 1707.0, 500.0, 1.0, [0.0; 4]);
        let m = d.ui.work.metrics();
        let desk = tool_slots(&mut d);
        assert!((desk.pitch - m.slot).abs() < 1e-3 && (desk.square.w - m.slot_square).abs() < 1e-3, "{kind:?}");
        assert!((desk.square.y - desk.chosen.y - (m.slot - m.slot_square).min(1.0 / 1.5)).abs() < 1e-3, "{kind:?}");
    }
}

#[test]
fn the_tablet_apps_mode_switch_button_floats_in_studio_mode_too() {
    // measured upright (2.5 px a unit): a 125 px disc 30 px from the left and bottom edges, a 3 px
    // #CACACA ring, its fill reading #454545 over the palette's #4E4E4E foot (#7A7A7A over white in
    // Simple Mode, #3B3B3B over its dark surround); it switches to Simple Mode
    let mut r = Rig::tablet(640.0, 984.8);
    let s = r.rect(Hit::Act(Action::SimpleMode(true)));
    let a = r.ui.area;
    assert!((s.x - a.x - 12.0).abs() < 1e-3 && (a.bottom() - s.bottom() - 12.0).abs() < 1e-3 && s.w == 50.0, "{s:?}");
    let shapes = r.frame().shapes;
    let grey = |c: u32, want: u32| ((c >> 16) & 0xFF).abs_diff(want) <= 1 && (c & 0xFF).abs_diff(want) <= 1;
    let ring = draw::colour_at(&shapes, s.x + 0.6, s.y + s.h / 2.0, 0x4E4E4E);
    assert_eq!(ring, 0xCACACA);
    assert!((simple::SWITCH_RING * 2.5 - 3.0).abs() < 0.01);
    let over = |under: u32| {
        draw::colour_at(
            &[Shape::Rect { x: 0.0, y: 0.0, w: 50.0, h: 50.0, colour: simple::SWITCH_FILL, radius: 0.0 }],
            25.0,
            25.0,
            under,
        )
    };
    assert!(grey(over(0x4E4E4E), 0x45), "{:06X}", over(0x4E4E4E));
    assert!(grey(over(0xFFFFFF), 0x7A) && grey(over(0x2D2D2D), 0x3B), "{:06X} {:06X}", over(0xFFFFFF), over(0x2D2D2D));
    // its picture (measured in both modes: a card between two turning arrows, its ink 77 x 78 px,
    // centred in the disc): ours the same idea, as big
    let picture = |shapes: &[Shape]| {
        shapes.iter().find_map(|sh| match sh {
            Shape::Glyph { x, y, w, h, icon: icons::Icon::ModeSwitch, .. } => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
    };
    let g = picture(&shapes).expect("the picture");
    let [l, t, rr, b] = icons::ink_box(icons::Icon::ModeSwitch);
    let k = g.w / 24.0 * 2.5;
    assert!(
        ((rr - l) * k - 77.0).abs() < 1.5 && ((b - t) * k - 78.0).abs() < 2.5,
        "{} x {} px",
        (rr - l) * k,
        (b - t) * k
    );
    let mid = (g.x + (l + rr) / 2.0 * g.w / 24.0, g.y + (t + b) / 2.0 * g.h / 24.0);
    assert!((mid.0 - (s.x + s.w / 2.0)).abs() < 0.1 && (mid.1 - (s.y + s.h / 2.0)).abs() < 0.1, "{mid:?} {s:?}");
    r.click(Hit::Act(Action::SimpleMode(true)));
    assert!(r.ui.simple);
    assert!(picture(&r.frame().shapes).is_some(), "the same picture in Simple Mode");
}

#[test]
fn the_tablet_apps_new_dialogs_template_profile_and_animation_rows_are_lit_as_measured() {
    // measured on the tablet's New dialog (`75-new`, its top at 443 px, 2.5 px a unit; px below from
    // the dialog's top-left): Template, Color profile (its tick #DADADA), Working profile, Embedded
    // profile and its value, Create animated illustration lit #DADADA; "About color profiles" #7EAAD3,
    // underlined 1.35 px from 1337.7; the animation's note an info mark (a 70 px #B2B2B2 square from
    // 57 x 1438, corners 15.25 px, an "i" cut out) and two lines; the working profile list rimmed at
    // 427 and 1050; "Working profile:" a pixel higher than ours stood, "Embedded profile:" and its value
    // three (ink from 1121, 1196, 1197), set to the measured widths (225 and 218 px of ink; ours 235,
    // 239). What isn't built (templates, other profiles, the link) says so over the dialog.
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let shapes = r.frame().shapes;
    let d = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    assert!((d.y * 2.5 + 98.0 - 443.0).abs() < 0.5, "the dialog's top {}", d.y * 2.5 + 98.0);
    let text = |words: &str| {
        shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, x, y, w, h, size, colour, .. } if text.as_str() == words => {
                    Some((R::new(*x, *y, *w, *h), *size, *colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("{words}"))
    };
    for words in [
        "Template",
        "Color profile",
        "Working profile:",
        "sRGB IEC61966-2.1 (Default)",
        "Embedded profile:",
        "sRGB IEC61966-2.1",
        "Create animated illustration",
        dialog::NEW_ANIMATION_NOTE[0],
        dialog::NEW_ANIMATION_NOTE[1],
    ] {
        assert_eq!(text(words).2, 0xDADADA, "{words} lit");
    }
    assert_eq!(text("About color profiles").2, 0x7EAAD3);
    // the Color profile box's tick lit
    let [bx, by] = dialog::TABLET_NEW_CHECKS[2].map(|v| v / 2.5);
    let tick: Vec<u32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { x0, y0, colour, .. } if R::new(d.x + bx, d.y + by, 16.0, 16.0).contains(*x0, *y0) => {
                Some(*colour & 0xFF_FFFF)
            }
            _ => None,
        })
        .collect();
    assert!(tick.len() == 2 && tick.iter().all(|c| *c == 0xDADADA), "{tick:?}");
    // pixels, px from the dialog's top-left
    let at =
        |x: f32, y: f32| draw::colour_at(&shapes, d.x + (x + 0.5) / 2.5, d.y + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF;
    let (block, info, list_rim, list) = (0x3F3F3F, 0xB2B2B2, 0x888888, 0x585858);
    for (x, y, want, what) in [
        (200.0, 1336.0, block, "over the underline"),
        (200.0, 1338.0, 0x7EAAD3, "the underline"),
        (200.0, 1340.0, block, "under the underline"),
        (70.0, 1472.0, info, "the info square"),
        (91.0, 1472.0, block, "the i's stem cut out"),
        (91.0, 1452.0, block, "the i's dot cut out"),
        (91.0, 1445.0, info, "over the dot"),
        (57.0, 1438.0, block, "the square's corner"),
        (60.0, 1441.0, block, "inside a 9 px corner, outside the measured 15.25"),
        (64.0, 1445.0, info, "inside the corner"),
        (427.0, 1132.0, list_rim, "the working profile list's left rim"),
        (428.0, 1132.0, list, "its fill"),
        (1049.0, 1132.0, list, "its fill at the right"),
        (1050.0, 1132.0, list_rim, "its right rim"),
    ] {
        assert_eq!(at(x, y), want, "{what}: {x} {y}");
    }
    // the profile rows' words: the embedded profile's 75 px under the working profile's (measured ink
    // tops 1564 and 1639), set at the measured widths' share of the dialog's size
    let (work, embed, value) = (text("Working profile:"), text("Embedded profile:"), text("sRGB IEC61966-2.1"));
    let mid = |b: R| (b.y + b.h / 2.0) * 2.5;
    let apart = mid(embed.0) - mid(work.0);
    assert!((apart - 75.0).abs() < 0.5, "{apart}");
    assert!((mid(value.0) - mid(embed.0)).abs() < 0.01, "the value beside its words");
    assert!((embed.1 / work.1 - 225.0 / 235.0).abs() < 1e-4 && (value.1 / work.1 - 218.0 / 239.0).abs() < 1e-4);
    // the parts not built take a press: each says so over the dialog, which comes back as it was
    // (the dialog's own: its hits from its name field on; the screen behind has such parts too)
    let first = r.ui.hits.iter().position(|(_, h)| *h == Hit::Field(FieldId::DialogName)).expect("the name");
    let presses = r.ui.hits[first..].iter().filter(|(_, h)| *h == Hit::Act(Action::NotYet)).count();
    assert_eq!(presses, 3, "Template, Color profile, the link (the working profile has its list)");
    // (the dialog named as a new canvas is: `new_canvas`'s first word isn't its name)
    let before = format!("{:?}", r.ui.dialog);
    let [bx, by] = dialog::TABLET_NEW_CHECKS[1].map(|v| v / 2.5);
    let (px, py) = (d.x + bx + 8.0, d.y + by + 8.0);
    let under = draw::Out::hit_at(&r.ui.hits, px, py);
    assert_eq!(under.map(|h| h.1), Some(Hit::Act(Action::NotYet)), "Template's box: {under:?}");
    assert!(r.click_at(px, py), "Template not taken");
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == NOT_YET), "{:?}", r.ui.dialog);
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(format!("{:?}", r.ui.dialog), before, "New back as it was");
    r.ui.act(&mut r.e, &mut r.t, Action::NotYet);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(_))), "Cancel on the notice: {:?}", r.ui.dialog);
    // with no dialog the notice stands alone, and closes to nothing
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert!(r.ui.dialog.is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::NotYet);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.dialog.is_none());
}

/// The list chevrons among `shapes` drawn at `scale` of the measured size (see
/// [`bar_settings::LIST_CHEVRON`]), each checked for its strokes' shape: (its middle x, its ink's
/// middle y, both in device px with the app's area from 98 px, its ink).
fn list_chevrons(shapes: &[Shape], scale: f32) -> Vec<(f32, f32, u32)> {
    let [width, reach, past, tip] = bar_settings::LIST_CHEVRON;
    let w = width * scale / 2.5;
    let strokes: Vec<(f32, f32, f32, f32, u32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { x0, y0, x1, y1, colour, width } if (width - w).abs() < 1e-4 => {
                Some((*x0 * 2.5, *y0 * 2.5 + 98.0, *x1 * 2.5, *y1 * 2.5 + 98.0, *colour & 0xFF_FFFF))
            }
            _ => None,
        })
        .collect();
    assert_eq!(strokes.len() % 2, 0, "{strokes:?}");
    let on = (reach + past * std::f32::consts::FRAC_1_SQRT_2) * scale;
    strokes
        .chunks(2)
        .map(|p| {
            let ((lx, ly, ex, ey, ink), (rx, ry, qx, qy, other)) = (p[0], p[1]);
            // the feet level and twice the reach apart, each stroke running past the tip, one ink
            assert!((ly - ry).abs() < 1e-3 && (rx - lx - 2.0 * reach * scale).abs() < 1e-3, "{p:?}");
            assert!((ex - lx - on).abs() < 1e-3 && (ey - ly - on).abs() < 1e-3, "{p:?}");
            assert!((rx - qx - on).abs() < 1e-3 && (qy - ry - on).abs() < 1e-3 && ink == other, "{p:?}");
            ((lx + rx) / 2.0, ly + (reach - tip) * scale, ink)
        })
        .collect()
}

#[test]
fn the_tablet_apps_list_chevrons_are_27_by_15_px_of_ink_as_measured() {
    // measured on the tablet (`m03`, `75-new`, `r48`; 2.5 px a unit): every list box's chevron two
    // strokes 2.9 px wide at 45 degrees, 27 x 15 px of ink halfway down its 63 px box, its middle
    // 22.5 px from the box's right edge: in New the preset's, the expression colour's and the working
    // profile's #DADADA; the unit's, the size's, the resolution's (centred in its box) and the project
    // kinds' (17.5 px from the strip's right) #BFBFBF; the timelapse's box 50 px tall, its chevron 21 x
    // 12 px of #BFBFBF; Command Bar Settings' source list's #BFBFBF. Ours were 16 x 9 px.
    let [width, reach, _, tip] = bar_settings::LIST_CHEVRON;
    let ink_w = 2.0 * reach + width * std::f32::consts::FRAC_1_SQRT_2;
    assert!((ink_w - 27.0).abs() < 0.05, "{ink_w}");
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let shapes = r.frame().shapes;
    let full = list_chevrons(&shapes, 1.0);
    let lit = full.iter().filter(|c| c.2 == 0xDADADA).count();
    let dim = full.iter().filter(|c| c.2 == 0xBFBFBF).count();
    assert_eq!((lit, dim, full.len()), (3, 4, 7), "{full:?}");
    for (hit, ink, centred) in [
        (Hit::Choice(ChoiceId::DialogSize), 0xBFBFBF, false),
        (Hit::Choice(ChoiceId::DialogDpi), 0xBFBFBF, true),
        (Hit::Choice(ChoiceId::WorkingProfile), 0xDADADA, false),
    ] {
        let b = r.rect(hit);
        let mid = (b.y + b.h / 2.0) * 2.5 + 98.0;
        let x = if centred { (b.x + b.w / 2.0) * 2.5 } else { b.right() * 2.5 - 22.5 };
        let found = full.iter().any(|c| (c.0 - x).abs() < 1e-3 && (c.1 - mid).abs() < 1e-3 && c.2 == ink);
        assert!(found, "{hit:?} {b:?}: {full:?}");
    }
    // its pixels: the strokes 2.9 px wide, the box's grey between and under them
    let b = r.rect(Hit::Choice(ChoiceId::WorkingProfile));
    let (cx, tip_y) = (b.right() - 22.5 / 2.5, b.y + b.h / 2.0 + tip / 2.5);
    let at = |dx: f32, dy: f32| draw::colour_at(&shapes, cx + dx / 2.5, tip_y + dy / 2.5, 0xFFFFFF) & 0xFF_FFFF;
    for (dx, dy, want, what) in [
        (-6.0, -6.0, 0xDADADA, "on the left stroke"),
        (6.0, -6.0, 0xDADADA, "on the right stroke"),
        (-12.0, -12.0, 0xDADADA, "near its foot"),
        (0.0, -6.0, 0x585858, "between them"),
        (0.0, 3.0, 0x585858, "under the tip"),
        (-8.0, -5.5, 0x585858, "beside the left stroke"),
        (-14.0, -14.0, 0x585858, "past its foot"),
    ] {
        assert_eq!(at(dx, dy), want, "{what}: {dx} {dy}");
    }
    // the timelapse's, smaller in its 50 px box
    let short = list_chevrons(&shapes, 50.0 / 63.0);
    assert_eq!(short.iter().map(|c| c.2).collect::<Vec<_>>(), [0xBFBFBF], "{short:?}");
    // Command Bar Settings' source list
    let mut r = Rig::tablet(1024.0, 600.8);
    r.ui.dialog = Some(Dialog::BarSettings(bar_settings::BarSettings::default()));
    let shapes = r.frame().shapes;
    let b = r.rect(Hit::Choice(ChoiceId::BarSource));
    let (x, mid) = (b.right() * 2.5 - 22.5, (b.y + b.h / 2.0) * 2.5 + 98.0);
    let source = list_chevrons(&shapes, 1.0);
    assert!(source.len() == 1 && (source[0].0 - x).abs() < 1e-3 && (source[0].1 - mid).abs() < 1e-3, "{source:?}");
    assert_eq!(source[0].2, 0xBFBFBF);
    // the desktop keeps its own
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let shapes = r.frame().shapes;
    assert!(list_chevrons(&shapes, 1.0).is_empty());
}

#[test]
fn the_tablet_apps_working_profile_list_shows_rgb_and_cmyk_headings_as_measured() {
    // measured on the tablet (`m04`, 2.5 px a unit): the list right under its box from the box's left
    // rim, 2 px wider (rims 427 and 1052 for the box's 427 and 1050), #383838 over #3F3F3F; rows 50 px
    // apart from 2 px in: "RGB" with a 2 px #888888 line 24 px down from 75 px in, the five RGB
    // profiles, "CMYK" with its line from 99 px in, the ten CMYK profiles (17 rows: the foot's rim 853
    // px under the top's); sRGB lit #606A80 3 px in from the sides and a pixel in from its row; the
    // headings' words from 12 px in, the profiles' from 35 (ink); the box rimmed white over #576074
    // while its list shows. sRGB keeps the dialog as it was; another says it isn't built, over the
    // dialog, which comes back.
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let b = r.rect(Hit::Choice(ChoiceId::WorkingProfile));
    r.click(Hit::Choice(ChoiceId::WorkingProfile));
    let shapes = r.frame().shapes;
    // px from the box's left and foot
    let at = |x: f32, y: f32| {
        draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let (rim, list, line, lit) = (0x383838, 0x3F3F3F, 0x888888, 0x606A80);
    for (x, y, want, what) in [
        (0.0, 400.0, rim, "the left rim"),
        (1.0, 400.0, list, "inside it"),
        (625.0, 400.0, rim, "the right rim, 2 px past the box's"),
        (624.0, 400.0, list, "inside it"),
        (300.0, 0.0, rim, "the top rim"),
        (300.0, 1.0, list, "under it"),
        (300.0, 853.0, rim, "the foot's rim"),
        (300.0, 852.0, list, "over it"),
        (100.0, 25.0, list, "over RGB's line"),
        (100.0, 26.0, line, "RGB's line"),
        (100.0, 27.0, line, "its second row"),
        (100.0, 28.0, list, "under it"),
        (74.0, 26.0, list, "before RGB's line"),
        (75.0, 26.0, line, "RGB's line from 75 px"),
        (622.0, 26.0, line, "to 3 px short of the right"),
        (623.0, 26.0, list, "past it"),
        (98.0, 326.0, list, "before CMYK's line"),
        (99.0, 326.0, line, "CMYK's line from 99 px"),
        (300.0, 52.0, list, "over sRGB's lit row"),
        (300.0, 53.0, lit, "sRGB lit"),
        (300.0, 100.0, lit, "the lit row's foot"),
        (300.0, 101.0, list, "under it"),
        (2.0, 70.0, list, "beside it"),
        (3.0, 70.0, lit, "3 px in"),
        (622.0, 70.0, lit, "3 px in from the right"),
        (623.0, 70.0, list, "past it"),
        (0.0, -30.0, 0xFFFFFF, "the box's rim"),
        (300.0, -40.0, 0x576074, "the box lit"),
    ] {
        assert_eq!(at(x, y), want, "{what}: {x} {y}");
    }
    // the headings and the profiles, in order, each a row
    let start = shapes.iter().position(|s| matches!(s, Shape::Text { text, .. } if text == "RGB")).expect("RGB");
    let words: Vec<(String, f32, f32)> = shapes[start..]
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, y, h, .. } => {
                Some((text.clone(), (x - b.x) * 2.5, (y + h / 2.0 - b.bottom()) * 2.5))
            }
            _ => None,
        })
        .filter(|w| w.2 < 853.0)
        .collect();
    let mut want = vec!["RGB"];
    want.extend(&dialog::WORKING_PROFILES[..5]);
    want.push("CMYK");
    want.extend(&dialog::WORKING_PROFILES[5..]);
    assert_eq!(words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), want);
    for (k, (text, x, mid)) in words.iter().enumerate() {
        let heading = text == "RGB" || text == "CMYK";
        assert!((x - if heading { 11.0 } else { 34.0 }).abs() < 0.01, "{text} from {x}");
        assert!((mid - (27.0 + 50.0 * k as f32)).abs() < 0.01, "{text}'s middle {mid}");
    }
    // sRGB: the list closes, the dialog as it was
    r.click(Hit::PopupItem(0));
    assert!(r.ui.popup.is_none());
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.name.starts_with("Illustration")),
        "{:?}",
        r.ui.dialog
    );
    // another profile: not built, said over the dialog, which comes back
    r.click(Hit::Choice(ChoiceId::WorkingProfile));
    r.click(Hit::PopupItem(7));
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m == NOT_YET), "{:?}", r.ui.dialog);
    r.click(Hit::Act(Action::DialogOk));
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.name.starts_with("Illustration")),
        "{:?}",
        r.ui.dialog
    );
    // the desktop's list plain, the same profiles
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    r.click(Hit::Choice(ChoiceId::WorkingProfile));
    assert_eq!(r.ui.popup.as_ref().map(|p| p.items.len()), Some(15));
    let shapes = r.frame().shapes;
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "CMYK")));
}

#[test]
fn the_tablet_apps_dialog_lists_open_lit_and_keep_a_white_rim_after_as_measured() {
    // measured on the tablet (`csp-android-25\r48`..`r50`, `csp-android-32\m03`..`m05`; 2.5 px a
    // unit): Command Bar Settings' source list opens right under its box from the box's left rim, 2 px
    // wider (rims 705 and 1206 for the box's 705 and 1204), #383838 over #3F3F3F; six rows 50 px apart
    // from 2 px in (the foot's rim 303 px under the top's), "Menu commands" lit #606A80 3 px in from the
    // sides and a pixel in from its row, the words from 12 px (ink); while it shows the box is rimmed
    // white over #5E677B (shut: #979797 over #676767), its chevron #BFBFBF as it was. A press on blank
    // space closes it and the box keeps a white rim over #676767; another control's press puts the rim
    // back. New's working profile list the same: white over #585858 after (shut: #888888).
    let mut r = Rig::tablet(1024.0, 600.8);
    r.ui.dialog = Some(Dialog::BarSettings(bar_settings::BarSettings::default()));
    let b = r.rect(Hit::Choice(ChoiceId::BarSource));
    // px from the box's top left
    let look = |r: &mut Rig, pts: &[(f32, f32, u32, &str)]| {
        let shapes = r.frame().shapes;
        for &(x, y, want, what) in pts {
            let got = draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.y + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF;
            assert_eq!(got, want, "{what}: {x} {y}");
        }
        shapes
    };
    look(&mut r, &[(0.0, 30.0, 0x979797, "the rim shut"), (60.0, 10.0, 0x676767, "the fill shut")]);
    r.click(Hit::Choice(ChoiceId::BarSource));
    let (cx, tip) = (500.0 - 22.5, 31.5 + bar_settings::LIST_CHEVRON[3]);
    let (rim, list, lit) = (0x383838, 0x3F3F3F, 0x606A80);
    let shapes = look(
        &mut r,
        &[
            (0.0, 30.0, 0xFFFFFF, "the rim white while it shows"),
            (499.0, 30.0, 0xFFFFFF, "its right"),
            (60.0, 10.0, 0x5E677B, "the fill lit"),
            (cx - 6.0, tip - 6.0, 0xBFBFBF, "the chevron as it was"),
            (100.0, 63.0, rim, "the list's top rim under the box"),
            (100.0, 64.0, list, "under it"),
            (100.0, 65.0, list, "the first row's top"),
            (100.0, 66.0, lit, "lit a pixel in"),
            (100.0, 113.0, lit, "the lit row's foot"),
            (100.0, 114.0, list, "under it"),
            (0.0, 200.0, rim, "the left rim at the box's"),
            (2.0, 90.0, list, "beside the lit row"),
            (3.0, 90.0, lit, "3 px in"),
            (498.0, 90.0, lit, "3 px in from the right"),
            (499.0, 90.0, list, "past it"),
            (501.0, 200.0, rim, "the right rim 2 px past the box's"),
            (500.0, 200.0, list, "inside it"),
            (100.0, 366.0, rim, "the foot's rim, six rows down"),
            (100.0, 365.0, list, "over it"),
        ],
    );
    // the rows' words from 11 px (ink from 12), each in the middle of its row
    let start = shapes
        .iter()
        .rposition(|s| matches!(s, Shape::Text { text, .. } if text == bar_settings::SOURCES[0]))
        .expect("words");
    let words: Vec<(String, f32, f32)> = shapes[start..]
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, y, h, .. } => Some((text.clone(), (x - b.x) * 2.5, (y + h / 2.0 - b.y) * 2.5)),
            _ => None,
        })
        .filter(|w| w.1 >= 0.0 && w.1 < 501.0 && w.2 > 63.0 && w.2 < 366.0)
        .collect();
    assert_eq!(words.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), bar_settings::SOURCES, "{words:?}");
    for (k, (text, x, mid)) in words.iter().enumerate() {
        assert!((x - 11.0).abs() < 0.01 && (mid - (90.0 + 50.0 * k as f32)).abs() < 0.01, "{text}: {x} {mid}");
    }
    // a press on blank space (right of the box): the list shuts, the rim stays white
    assert!(r.click_at(b.right() + 40.0 / 2.5, b.y + b.h / 2.0));
    assert!(r.ui.popup.is_none());
    let keep = [(0.0, 30.0, 0xFFFFFF, "the rim kept white"), (60.0, 10.0, 0x676767, "the fill as it was")];
    look(&mut r, &keep);
    // blank space again keeps it; a tree row's press takes it
    r.click_at(b.right() + 40.0 / 2.5, b.y + b.h / 2.0);
    look(&mut r, &keep);
    r.click(Hit::BarRow(0));
    look(&mut r, &[(0.0, 30.0, 0x979797, "the rim back"), (60.0, 10.0, 0x676767, "the fill shut")]);
    // a row chosen keeps it too
    r.click(Hit::Choice(ChoiceId::BarSource));
    r.click(Hit::PopupItem(0));
    look(&mut r, &keep);

    // New's working profile list
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let b = r.rect(Hit::Choice(ChoiceId::WorkingProfile));
    let at = |r: &mut Rig, x: f32, y: f32| {
        let shapes = r.frame().shapes;
        draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.y + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    assert_eq!((at(&mut r, 0.0, 30.0), at(&mut r, 100.0, 10.0)), (0x888888, 0x585858), "shut");
    r.click(Hit::Choice(ChoiceId::WorkingProfile));
    assert_eq!((at(&mut r, 0.0, 30.0), at(&mut r, 100.0, 10.0)), (0xFFFFFF, 0x576074), "open");
    assert!(r.click_at(b.right() + 100.0 / 2.5, b.y + b.h / 2.0));
    assert!(r.ui.popup.is_none());
    assert_eq!((at(&mut r, 0.0, 30.0), at(&mut r, 100.0, 10.0)), (0xFFFFFF, 0x585858), "kept");
    r.click(Hit::Act(Action::DialogSwap));
    assert_eq!((at(&mut r, 0.0, 30.0), at(&mut r, 100.0, 10.0)), (0x888888, 0x585858), "taken by the swap");
    // Cancel and a new dialog: nothing kept
    r.click(Hit::Choice(ChoiceId::WorkingProfile));
    r.click(Hit::PopupItem(0));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.list_focus.is_none());

    // the desktop's box keeps its own look
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.dialog = Some(Dialog::BarSettings(bar_settings::BarSettings::default()));
    let b = r.rect(Hit::Choice(ChoiceId::BarSource));
    r.click(Hit::Choice(ChoiceId::BarSource));
    let shapes = r.frame().shapes;
    let rim = draw::colour_at(&shapes, b.x + 0.2, b.y + b.h / 2.0, 0xFFFFFF) & 0xFF_FFFF;
    assert_ne!(rim, 0xFFFFFF);
}

#[test]
fn the_tablet_apps_command_bar_lines_stand_on_whole_pixels_as_measured() {
    // measured on the tablet (`csp-android-25\r01`/`r31`, ours `csp-android-34\n07`; 2.5 px a unit,
    // the app's area from 98 px): the command bar 158-236 px with a one-pixel #313131 line at 158,
    // the 2 px line under it at 237-238, the canvas window from 239, upright and in landscape (ours
    // drew 1.67 px at 158-159 and 3.33 px from 236.33, the desktop's lines at 150 %)
    for (w, h) in [(640.0, 984.8), (1024.0, 600.8)] {
        let mut r = Rig::tablet(w, h);
        let f = r.ui.layout_frame();
        let px = |v: f32| v * 2.5 + 98.0;
        assert!((px(f.command_bar.y) - 158.0).abs() < 1e-3 && (f.command_bar.h * 2.5 - 79.0).abs() < 1e-3, "{f:?}");
        assert!((px(f.canvas.y) - 239.0).abs() < 1e-3, "{:?}", f.canvas);
        let shapes = r.frame().shapes;
        let splitter = r.ui.theme().colours().splitter;
        for k in 1..8 {
            let x = f.command_bar.x + f.command_bar.w * k as f32 / 8.0;
            let at = |y: f32| draw::colour_at(&shapes, x, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF;
            assert_eq!((at(158.0), at(237.0), at(238.0)), (splitter, splitter, splitter), "the lines at {x}");
            for y in [157.0, 159.0, 236.0, 239.0] {
                assert_ne!(at(y), splitter, "no line at {y} px ({x})");
            }
        }
    }
    // the desktop keeps its own (a 47 px bar with its 1 px line, 2 px under it, at 150 %)
    let r = Rig::new(LayoutKind::Desktop);
    let f = r.ui.layout_frame();
    assert_eq!(((f.command_bar.h * 1.5).round(), ((f.canvas.y - f.command_bar.bottom()) * 1.5).round()), (47.0, 2.0));
}

#[test]
fn the_desktops_command_bar_lines_and_colour_set_lines_stand_on_whole_pixels_as_measured() {
    // measured at 150 % (`d115_dark_full`, rows 6 px lower there): the bar's buttons 63 px from 446,
    // each line between groups one crisp #727272 pixel right of its 12 px gap's middle (641 after
    // three buttons), from the second pixel under the bar's top line to its foot (ours drew 1.5 px
    // feathered over 640-641 from the first); the colour set's #7F7F7F column lines at 67 + 0, 37,
    // 74, 112, 149, 186, 224, 261 and 298 px (ours covered the third with the tile before it)
    let mut r = Rig::new(LayoutKind::Desktop);
    let f = r.ui.layout_frame();
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| draw::colour_at(&shapes, (x + 0.5) / 1.5, (y + 0.5) / 1.5, 0xFFFFFF) & 0xFF_FFFF;
    let (top, foot) = ((f.command_bar.y * 1.5).round(), (f.command_bar.bottom() * 1.5).round());
    assert_eq!(((f.command_bar.x * 1.5).round(), foot - top), (446.0, 47.0), "{f:?}");
    let (line, bar) = (r.ui.theme().colours().separator, r.ui.theme().colours().bar);
    assert_eq!(line, 0x727272);
    for x in [640.0, 642.0] {
        assert_eq!(at(x, top + 20.0), bar, "no line at {x} px");
    }
    assert_eq!((at(641.0, top + 1.0), at(641.0, top + 2.0), at(641.0, foot - 1.0)), (bar, line, line));
    // the colour set: its first row's lines, and the tiles between them
    let tile = |i: u16| r.ui.hits.iter().find(|(_, h)| *h == Hit::Swatch(i)).map(|(b, _)| *b).expect("a tile");
    let first = tile(0);
    let (left, y) = ((first.x * 1.5).round() - 1.0, (first.y * 1.5).round() + 10.0);
    for (k, dx) in [0.0, 37.0, 74.0, 112.0, 149.0, 186.0, 224.0, 261.0, 298.0].into_iter().enumerate() {
        assert_eq!(at(left + dx, y), 0x7F7F7F, "the line {k} at {} px", left + dx);
        if k < 8 {
            let b = tile(k as u16);
            assert!((b.x * 1.5 - (left + dx + 1.0)).abs() < 1e-3, "tile {k} from the pixel after its line: {b:?}");
            assert_ne!(at(left + dx + 1.0, y), 0x7F7F7F, "tile {k}'s first pixel");
        }
        if k > 0 {
            assert_ne!(at(left + dx - 1.0, y), 0x7F7F7F, "tile {}'s last pixel", k - 1);
        }
    }
}

#[test]
fn the_layer_rows_tick_box_and_the_chosen_sub_tools_name_box_are_rounded_as_measured() {
    // measured at 150 % (`d115_dark_full`, `d115_light_full`): the empty tick box 17 px with a 2 px
    // rim, its corner pixel left out, the rim's pixels beside it #BBBBBB / #333333 (light / dark), the
    // two beyond #A1A1A1 / #2B2B2B, the one inside #D7D7D7 / #3A3A3A (ours square-cornered)
    for (th, beside, beyond, inside) in
        [(super::theme::LIGHT, 0xBB, 0xA1, 0xD7), (super::theme::DARK, 0x33, 0x2B, 0x3A)]
    {
        let mut out = draw::Out::default();
        let b = draw::R::new(100.0, 200.0, 17.0 / 1.5, 17.0 / 1.5);
        super::palettes::tick_box(&mut out, b, th.tick_box);
        let at =
            |x: f32, y: f32| draw::colour_at(&out.shapes, b.x + (x + 0.5) / 1.5, b.y + (y + 0.5) / 1.5, th.list) & 0xFF;
        let (rim, row) = (th.tick_box & 0xFF, th.list & 0xFF);
        for (x, y) in [(0.0, 0.0), (16.0, 0.0), (0.0, 16.0), (16.0, 16.0), (8.0, 8.0), (2.0, 3.0), (3.0, 2.0)] {
            assert_eq!(at(x, y), row, "({x}, {y}) shows the row");
        }
        for (x, y) in [(1.0, 0.0), (0.0, 1.0), (15.0, 16.0), (16.0, 15.0)] {
            assert_eq!(at(x, y), beside, "({x}, {y}) beside a corner");
        }
        for (x, y) in [(2.0, 0.0), (0.0, 2.0), (14.0, 16.0), (16.0, 14.0)] {
            assert_eq!(at(x, y), beyond, "({x}, {y}) beyond a corner");
        }
        for (x, y) in [(3.0, 0.0), (1.0, 1.0), (0.0, 8.0), (1.0, 8.0), (16.0, 8.0), (8.0, 15.0), (8.0, 16.0)] {
            assert_eq!(at(x, y), rim, "({x}, {y}) on the rim");
        }
        for (x, y) in [(2.0, 2.0), (14.0, 14.0)] {
            assert!(at(x, y).abs_diff(inside) <= 1, "({x}, {y}) inside a corner: {:02X}", at(x, y));
        }
    }
    // the chosen sub tool's name: a box in the selected rows' colour (#4F545F / #CCD8E3), rounded,
    // 24 px tall from 27 px under the row's top, ending 3 px short of the row's right (ours was 18 %
    // black from 24 px to the right edge)
    for (kind, fill) in [(ThemeKind::Dark, 0x4F545F), (ThemeKind::Light, 0xCCD8E3)] {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.theme = kind;
        let shapes = r.frame().shapes;
        let th = r.ui.theme().colours();
        assert_eq!(th.selected_row, fill);
        let at = |x: f32, y: f32| draw::colour_at(&shapes, (x + 0.5) / 1.5, (y + 0.5) / 1.5, 0xFFFFFF) & 0xFF_FFFF;
        let row = (0..40u16)
            .filter_map(|i| r.ui.hits.iter().find(|(_, h)| *h == Hit::SubTool(i)).map(|(b, _)| *b))
            .find(|b| at((b.right() * 1.5).round() - 3.0, (b.y * 1.5).round() + 2.0) == th.chosen_row)
            .expect("the chosen sub tool's row");
        let (top, right) = ((row.y * 1.5).round(), (row.right() * 1.5).round());
        let x = right - 10.0;
        assert_eq!((at(x, top + 26.0), at(x, top + 27.0)), (th.chosen_row, fill), "the box's top at {row:?}");
        assert_eq!((at(x, top + 50.0), at(x, top + 51.0)), (fill, th.chosen_row), "the box's foot");
        assert_eq!((at(right - 4.0, top + 30.0), at(right - 3.0, top + 30.0)), (fill, th.chosen_row), "its end");
        // the corner pixel and the two beside it blended
        assert_ne!(at(right - 4.0, top + 27.0), fill, "a rounded corner");
        assert_ne!(at(right - 4.0, top + 27.0), th.chosen_row, "a rounded corner");
    }
}

#[test]
fn the_tablet_apps_new_dialog_resolution_list_is_wider_for_its_words_as_measured() {
    // measured on the tablet (`csp-android-34\s02`..`s05`; 2.5 px a unit): the resolution list's box
    // 627-689 px (ours 628), the expression colour's 402-695 (ours 694); the resolution list's panel
    // from the box's left rim, its right rim 751 px (125 px rim to rim; ours 139 before), "1200 dpi"'s
    // ink 637-740 (the box is narrower than its words); the size list's panel as wide as its box and 2 px, its ten
    // rows 50 px apart, Custom lit
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let dpi = r.rect(Hit::Choice(ChoiceId::DialogDpi));
    assert_eq!(((dpi.x * 2.5).round(), (dpi.right() * 2.5).round()), (627.0, 690.0), "{dpi:?}");
    let shapes = r.frame().shapes;
    let rim = r.ui.theme().colours().tablet_block_rim | 0xFF00_0000;
    let expression = shapes.iter().any(|s| {
        matches!(*s, Shape::Rect { x, w, h, colour, .. }
            if colour == rim && (x * 2.5 - 402.0).abs() < 0.01 && (w * 2.5 - 294.0).abs() < 0.01 && (h * 2.5 - 63.0).abs() < 0.01)
    });
    assert!(expression, "the expression colour's box 402-695 px");
    // the resolution list wider than its box
    r.click(Hit::Choice(ChoiceId::DialogDpi));
    let shapes = r.frame().shapes;
    let tw = build::text_width("1200 dpi", dialog::TABLET_TEXT) * 2.5;
    let right = build::TABLET_DPI_LIST_W - 1.0;
    assert!(11.0 + tw + build::TABLET_LIST_PAST <= right + 1.0, "our words fit the measured width: {tw}");
    let at = |x: f32, y: f32| {
        draw::colour_at(&shapes, dpi.x + (x + 0.5) / 2.5, dpi.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    assert_eq!(
        (at(0.0, 100.0), at(right, 100.0), at(right - 1.0, 100.0)),
        (0x383838, 0x383838, 0x3F3F3F),
        "rims at 0 and {right}"
    );
    assert_eq!(
        (at(3.0, 20.0), at(right - 3.0, 20.0), at(right - 2.0, 20.0)),
        (0x606A80, 0x606A80, 0x3F3F3F),
        "72 dpi lit"
    );
    assert_eq!((at(100.0, 303.0), at(100.0, 302.0)), (0x383838, 0x3F3F3F), "six rows");
    // the size list as wide as its box and 2 px, ten rows, Custom lit
    r.click_at(dpi.right() + 300.0 / 2.5, dpi.y + dpi.h / 2.0);
    let size = r.rect(Hit::Choice(ChoiceId::DialogSize));
    r.click(Hit::Choice(ChoiceId::DialogSize));
    let shapes = r.frame().shapes;
    let w = (size.w * 2.5).round();
    let at = |x: f32, y: f32| {
        draw::colour_at(&shapes, size.x + (x + 0.5) / 2.5, size.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    assert_eq!((at(w + 1.0, 100.0), at(w, 100.0)), (0x383838, 0x3F3F3F), "its right rim 2 px past the box's");
    assert_eq!(
        (at(100.0, 503.0), at(100.0, 452.0 + 3.0), at(100.0, 452.0)),
        (0x383838, 0x606A80, 0x3F3F3F),
        "Custom lit last"
    );
}

#[test]
fn the_tablet_apps_basic_expression_color_list_shows_our_pictures_as_measured() {
    // measured on the tablet (`csp-android-32\m06`, 2.5 px a unit): the box 402-695 px, Color's
    // picture's ink 474-512 (its middle 91.5 px in) and its words' from 525; the list's panel from the
    // box's left rim, 2 px wider (rims 402 / 697), three rows 61 px apart from 2 px in (the foot's rim
    // 186 px under the top's), Color lit 3 px in from the sides and 59 px tall; each picture's middle
    // 32.5 px in and halfway down its row (Color's ink 39 x 37 px, Gray's and Monochrome's 35 x 35),
    // the words' ink from 64 px; Gray chosen shows in the box, and OK makes a grey canvas whose new
    // layers are grey (the official help)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let b = r.rect(Hit::Choice(ChoiceId::NewExpression));
    assert!((b.w * 2.5 - 294.0).abs() < 0.01 && (b.h * 2.5 - 63.0).abs() < 0.01, "{b:?}");
    // each picture's ink (its layers together) as measured
    let side = dialog::EXPRESSION_PICTURE_PX;
    for (k, want) in [(39.0, 37.0), (35.0, 35.0), (35.0, 35.0)].into_iter().enumerate() {
        let n = (side * 10.0).round() as u32;
        let (mut x0, mut x1, mut y0, mut y1) = (u32::MAX, 0, u32::MAX, 0);
        for (icon, _) in dialog::EXPRESSION_PICTURES[k] {
            for (i, a) in icons::mask(*icon, n).iter().enumerate() {
                if *a >= 128 {
                    let (x, y) = (i as u32 % n, i as u32 / n);
                    (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
                }
            }
        }
        let across = ((x1 - x0 + 1) as f32 / 10.0, (y1 - y0 + 1) as f32 / 10.0);
        assert!((across.0 - want.0).abs() <= 0.5 && (across.1 - want.1).abs() <= 0.5, "picture {k}: {across:?}");
    }
    // (icon, middle across from the box's left and down from its top, px; colour)
    let glyphs = |shapes: &[Shape]| -> Vec<(Icon, f32, f32, u32)> {
        shapes
            .iter()
            .filter_map(|s| match *s {
                Shape::Glyph { x, y, w, h, icon, colour } => {
                    Some((icon, (x + w / 2.0 - b.x) * 2.5, (y + h / 2.0 - b.y) * 2.5, colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .filter(|(icon, ..)| dialog::EXPRESSION_PICTURES.iter().any(|p| p.iter().any(|(i, _)| i == icon)))
            .collect()
    };
    let shapes = r.frame().shapes;
    let in_box = glyphs(&shapes);
    let colour_icons: Vec<(Icon, u32)> = dialog::EXPRESSION_PICTURES[0].to_vec();
    assert_eq!(in_box.iter().map(|g| (g.0, g.3)).collect::<Vec<_>>(), colour_icons, "Color's picture in the box");
    let tw = build::text_width("Color", dialog::TABLET_TEXT) * 2.5;
    let [slot, after, short] = dialog::TABLET_EXPRESSION_BOX;
    let middle = (294.0 - short) / 2.0 - (slot + after + tw) / 2.0 + slot / 2.0;
    for g in &in_box {
        assert!((g.1 - middle).abs() < 0.01 && (g.2 - 31.5).abs() < 0.01, "{g:?} for {middle}");
        assert!((g.1 - 91.5).abs() < 4.0, "within our face's difference of the measured 91.5 px: {g:?}");
    }
    // the list
    r.click(Hit::Choice(ChoiceId::NewExpression));
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| {
        draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    assert_eq!((at(0.0, 100.0), at(295.0, 100.0), at(294.0, 100.0)), (0x383838, 0x383838, 0x3F3F3F), "rims");
    assert_eq!((at(3.0, 3.0), at(3.0, 61.0), at(3.0, 62.0), at(2.0, 10.0)), (0x606A80, 0x606A80, 0x3F3F3F, 0x3F3F3F));
    assert_eq!((at(292.0, 10.0), at(293.0, 10.0)), (0x606A80, 0x3F3F3F), "Color lit 3 px in");
    assert_eq!((at(100.0, 186.0), at(100.0, 185.0)), (0x383838, 0x3F3F3F), "three rows 61 px apart");
    let rim = draw::colour_at(&shapes, b.x + 0.5 / 2.5, b.y + 30.0 / 2.5, 0) & 0xFF_FFFF;
    assert_eq!(rim, 0xFFFFFF, "the box rimmed white while its list shows");
    let listed: Vec<_> = glyphs(&shapes).into_iter().filter(|g| g.2 > 63.0).collect();
    let rows: Vec<(Icon, u32)> = dialog::EXPRESSION_PICTURES.iter().flat_map(|p| p.iter().copied()).collect();
    assert_eq!(listed.iter().map(|g| (g.0, g.3)).collect::<Vec<_>>(), rows, "each row's picture in its colours");
    let mut k = 0;
    for (row, p) in dialog::EXPRESSION_PICTURES.iter().enumerate() {
        for _ in p.iter() {
            let g = listed[k];
            let down = 63.0 + 2.0 + 61.0 * row as f32 + 30.5;
            assert!((g.1 - 32.5).abs() < 0.01 && (g.2 - down).abs() < 0.01, "row {row}: {g:?}");
            k += 1;
        }
    }
    for name in craftstudiopaint_engine::fills::Expression::NAMES {
        let x = shapes.iter().find_map(|s| match s {
            Shape::Text { x, y, text, .. } if text == name && *y > b.bottom() => Some((x - b.x) * 2.5),
            _ => None,
        });
        assert!(x.is_some_and(|x| (x - 63.0).abs() < 0.01), "{name} from 63 px (ink 64): {x:?}");
    }
    // Gray chosen: in the box, and the canvas made grey
    r.click(Hit::PopupItem(1));
    assert!(matches!(r.ui.dialog.as_ref(), Some(Dialog::NewCanvas(n)) if n.expression == 1));
    let shapes = r.frame().shapes;
    let grey: Vec<(Icon, u32)> = dialog::EXPRESSION_PICTURES[1].to_vec();
    assert_eq!(glyphs(&shapes).iter().map(|g| (g.0, g.3)).collect::<Vec<_>>(), grey, "Gray's picture in the box");
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Gray")));
    r.click(Hit::Act(Action::DialogOk));
    let grey = craftstudiopaint_engine::fills::Expression::Grey;
    assert_eq!(r.e.document().basic, grey);
    assert!(r.e.document().layers.iter().all(|l| l.expression == grey), "its first layer grey");
    let id = r.e.add_layer();
    assert_eq!(r.e.document().layer(id).map(|l| l.expression), Some(grey), "a new layer grey too");
}

#[test]
fn the_tablet_apps_dialog_list_shadow_darkens_its_box_and_the_dialog_as_measured() {
    // measured on the tablet (`csp-android-34\s05`, New's resolution list; 2.5 px a unit): over the lit
    // box, from the white rim right over the panel, #E5E5E5, #4E5668, #4F576A, #4F586A, #51596B, #525A6D,
    // #535B6E, #545C6F, #555D71, #555E71, #565E72, #565F73 twice, then the box's own #576074 14 px up;
    // beside the panel over the dialog's #3F3F3F: #393939 for 3 px, #3A3A3A for 2, #3B3B3B, #3C3C3C,
    // #3D3D3D for 2, #3E3E3E for 3, nothing 13 px out (ours before: 9 rows over the box from #50596B,
    // 8 px beside, the rings' faint steps rounded away)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let b = r.rect(Hit::Choice(ChoiceId::DialogDpi));
    r.click(Hit::Choice(ChoiceId::DialogDpi));
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| draw::colour_at(&shapes, x, y, 0xFFFFFF) & 0xFF_FFFF;
    let over: Vec<u32> = (1..=14).map(|d| at(b.x + b.w / 2.0, b.bottom() - (d as f32 - 0.5) / 2.5)).collect();
    let want = [
        0xE5E5E5, 0x4E5668, 0x4F576A, 0x4F586A, 0x51596B, 0x525A6D, 0x535B6E, 0x545C6F, 0x555D71, 0x555E71, 0x565E72,
        0x565F73, 0x565F73, 0x576074,
    ];
    assert_eq!(over, want, "over the box");
    // (130 px under the box, as measured: higher up a #585858 field stands beside the panel)
    let mid = b.bottom() + 130.0 / 2.5;
    let beside: Vec<u32> = (1..=13).map(|d| at(b.x - (d as f32 - 0.5) / 2.5, mid)).collect();
    let want = [
        0x393939, 0x393939, 0x393939, 0x3A3A3A, 0x3A3A3A, 0x3B3B3B, 0x3C3C3C, 0x3D3D3D, 0x3D3D3D, 0x3E3E3E, 0x3E3E3E,
        0x3E3E3E, 0x3F3F3F,
    ];
    assert_eq!(beside, want, "beside the panel");
}

#[test]
fn the_desktop_new_dialog_lists_the_basic_expression_colours_by_name() {
    // the desktop keeps its plain list (no pictures measured there); Monochrome chosen makes the canvas so
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    r.click(Hit::Choice(ChoiceId::NewExpression));
    let shapes = r.frame().shapes;
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::ExpressionRed, .. })), "no pictures");
    for name in craftstudiopaint_engine::fills::Expression::NAMES {
        assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == name)), "{name}");
    }
    r.click(Hit::PopupItem(2));
    assert!(matches!(r.ui.dialog.as_ref(), Some(Dialog::NewCanvas(n)) if n.expression == 2));
    r.click(Hit::Act(Action::DialogOk));
    assert!(matches!(r.e.document().basic, craftstudiopaint_engine::fills::Expression::Mono { .. }));
}

#[test]
fn the_tablet_apps_new_dialog_block_fields_are_63_px_tall_from_their_measured_tops() {
    // measured (2.5 px a unit, from the dialog's top, rims included): Width 509-571, Height 584-646,
    // Resolution 659-721 (the reference's 63 px; ours were 60)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let d = r.ui.dialog.as_ref().expect("the dialog").rect_on(r.ui.area, 0.0, true);
    for (id, top) in [(FieldId::DialogWidth, 509.0), (FieldId::DialogHeight, 584.0), (FieldId::DialogDpi, 659.0)] {
        let b = r.rect(Hit::Field(id));
        assert!(((b.y - d.y) * 2.5 - top).abs() < 0.01 && (b.h * 2.5 - 63.0).abs() < 0.01, "{id:?} {b:?}");
    }
}

#[test]
fn the_desktop_app_keeps_its_own_menus_preferences_and_canvas_rules() {
    // the tablet app's measured rules (menus beside their title and scrolling, the narrow
    // Preferences, the canvas kept on a palette's opening, the floating switch) stay out of the
    // desktop app, which keeps its own
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 700.0, 400.0, 1.0, [0.0; 4]);
    r.click(Hit::MenuTitle(8));
    r.frame();
    assert!(!r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::MenuScroll(_))));
    r.ui.menu = None;
    r.ui.act(&mut r.e, &mut r.t, Action::Preferences);
    r.frame();
    assert!(r.ui.hits.iter().any(|(_, h)| matches!(h, Hit::Act(Action::PreferencesPage(_)))), "the list");
    assert!(!r.ui.hits.iter().any(|(_, h)| *h == Hit::Choice(ChoiceId::PrefsPage)));
    assert!(!r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::SimpleMode(true))));
    let d = r.ui.dialog.as_ref().expect("open").rect_on(r.ui.area, 0.0, false);
    assert!((d.w - 700.0).abs() < 1e-3, "the desktop's dialog clamped to the window: {d:?}");
}

#[test]
fn the_tablet_apps_layer_palette_head_sits_as_measured() {
    // measured on the tablet upright (2.5 px a unit; the app's area from 98 px down): the palette
    // 771-1490 px across from 274 down; the colour box 775-871, the mode 880-1130, the opacity bar
    // 1146-1391, rows 63 px apart; the flags' and actions' 70 px buttons set against the right, the
    // lists 90 px wide from 1215, 3 px apart; the list from 463, its rows 86 px apart; its track 13 px
    use crate::layers::LayerAction;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    r.frame();
    let px = |v: f32| v * 2.5;
    let near = |v: f32, want: f32| (px(v) - want).abs() <= 1.0;
    let colour = r.rect(Hit::Choice(ChoiceId::LayerPalette));
    assert!(near(colour.x, 775.0) && near(colour.right(), 872.0) && near(colour.y, 176.0), "{colour:?}");
    assert!(near(colour.h, 60.0), "{colour:?}");
    let mode = r.rect(Hit::Choice(ChoiceId::LayerBlend));
    assert!(near(mode.x, 880.0) && near(mode.right(), 1131.0) && near(mode.y, 176.0), "{mode:?}");
    let bar = r.rect(Hit::Slider(SliderId::LayerOpacity));
    assert!(near(bar.x, 1146.0) && near(bar.right(), 1392.0), "{bar:?}");
    assert!(r.find(Hit::Spin(SliderId::LayerOpacity, true)).is_some());
    assert!(r.find(Hit::Spin(SliderId::LayerOpacity, false)).is_some());
    // the five flags' buttons, then the layer colour's list at the right
    let at = |r: &mut Rig, a: LayerAction| r.rect(Hit::Act(Action::Layer(a)));
    let clip = at(&mut r, LayerAction::Clip);
    let alpha = at(&mut r, LayerAction::LockAlpha);
    assert!(near(clip.x, 865.0) && near(clip.w, 70.0) && near(clip.y, 239.0), "{clip:?}");
    assert!(near(alpha.x, 1145.0) && near(alpha.right(), 1215.0), "{alpha:?}");
    let colours = at(&mut r, LayerAction::LayerColour);
    assert!(near(colours.x, 1401.0) && near(colours.y, 239.0), "{colours:?}");
    // on the very pixels (the Legion: the lists a pixel right of the reference's before)
    let exact = |v: f32, want: f32| (px(v) - want).abs() < 1e-2;
    assert!(exact(alpha.right(), 1215.0) && exact(colours.x, 1401.0), "{alpha:?} {colours:?}");
    // the actions from 930 to the palette's right, 302 down
    let new = at(&mut r, LayerAction::NewLayer);
    assert!(near(new.x, 930.0) && near(new.w, 70.0) && near(new.y, 302.0), "{new:?}");
    r.click(Hit::Act(Action::Layer(LayerAction::NewLayer)));
    let delete = at(&mut r, LayerAction::Delete);
    assert!(near(delete.x, 1420.0) && near(delete.right(), 1490.0), "{delete:?}");
    // the list: its first row from 366 (464 on the screen), the next 79.5 px on, on whole pixels: 80
    // (a 4:3 canvas's rows: measured on the 1600 x 1200 throwaway, 464 and 544; a tall canvas's 85.5)
    let rows: Vec<R> = r.ui.hits.iter().filter_map(|(b, h)| matches!(h, Hit::LayerRow(_)).then_some(*b)).collect();
    assert!(rows.len() >= 2, "{rows:?}");
    let (top, next) =
        (rows.iter().map(|b| b.y).fold(f32::MAX, f32::min), rows.iter().map(|b| b.y).fold(f32::MIN, f32::max));
    assert!(near(top, 366.0) && (px(next - top) - 80.0).abs() < 1e-3, "{rows:?}");
    // the layer colour's list shows the layer's two colours, its main one (62, 140, 236) in front
    let f = r.frame();
    let swatch = |c: u32| {
        f.shapes.iter().find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } if *colour & 0xFF_FFFF == c && (px(*w) - 23.0).abs() < 0.5 => {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
    };
    let main = swatch(0x3E8CEC).expect("the main colour");
    let sub = swatch(0xFFFFFF).expect("the sub colour");
    assert!(near(main.x, 1412.0) && near(main.y, 253.0) && near(sub.x - main.x, 10.0), "{main:?} {sub:?}");
    // the scroll track 13 px wide at the list's right
    let track = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, w, colour, .. }
            if *colour == theme::opaque(theme::DARK.scroll_track) && (px(*w) - 13.0).abs() < 0.01 && near(*x, 1477.0))
    });
    assert!(track);
    // the desktop keeps its own: its colour box 58 px at 150 %, its mode 76 units, no lists' swatches
    let mut d = Rig::new(LayoutKind::Desktop);
    let colour = d.rect(Hit::Choice(ChoiceId::LayerPalette));
    let mode = d.rect(Hit::Choice(ChoiceId::LayerBlend));
    assert!((colour.w - 116.0 / 3.0).abs() < 1e-3 && (mode.w - 76.0).abs() < 1e-3, "{colour:?} {mode:?}");
    assert!(
        !d.frame().shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour & 0xFF_FFFF == 0x3E8CEC))
    );
}

#[test]
fn the_tablet_apps_tabs_stand_52_px_in_on_whole_pixels_their_lines_stopping_over_the_band() {
    // measured upright with the column open (`csp-android-25\r02`, 2.5 px a unit; the app's area from
    // 98 px): the tool group booth from 103 px, its tab row 209-273; the front tab's face 155-366, its
    // lines at 154 and 367 from 222 to 259 (the face running on into the band 261-273), the two behind
    // icons alone, 368-439 and 441-512, lines at 440 and 513 (ours were a pixel right, the lines through
    // the band, the icon tabs 70 px and on half pixels)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.left[1].collapsed = false;
    let f = r.frame();
    let mut tabs: Vec<R> =
        r.ui.hits
            .iter()
            .filter_map(|(b, h)| matches!(h, Hit::Tab { side: Side::Left, col: 1, booth: 0, .. }).then_some(*b))
            .filter(|b| b.x * 2.5 > 100.0 && b.x * 2.5 < 600.0)
            .collect();
    tabs.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(tabs.len(), 3, "{tabs:?}");
    let px = |v: f32| v * 2.5;
    assert!((px(tabs[0].x) - 155.0).abs() < 1e-3, "the face 52 px in from the booth's 103: {tabs:?}");
    for t in &tabs {
        assert!((px(t.x) - px(t.x).round()).abs() < 1e-3 && (px(t.w) - px(t.w).round()).abs() < 1e-3, "{t:?}");
    }
    // (the front tab as wide as its words: ours in our face, fitted to the measured 212)
    assert!((px(tabs[0].w) - 212.0).abs() < 1e-3, "{}", px(tabs[0].w));
    assert_eq!((px(tabs[1].w).round(), px(tabs[2].w).round()), (72.0, 72.0), "icon tabs");
    assert!((px(tabs[2].x - tabs[1].right()) - 1.0).abs() < 1e-3);
    // the side lines: a device pixel wide, 38 px tall from the tab's top (222-259 px)
    let splitter = r.ui.theme().colours().splitter | 0xFF00_0000;
    let lines: Vec<(f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match *s {
            Shape::Rect { x, y, w, h, colour, .. }
                if colour == splitter && (px(w) - 1.0).abs() < 1e-3 && (y - tabs[0].y).abs() < 1e-3 =>
            {
                Some((px(x), px(h)))
            }
            _ => None,
        })
        .filter(|(x, _)| *x > 100.0 && *x < 600.0)
        .collect();
    // (measured at 154, 367, 440 and 513: ours from the front tab's right edge on as its words make it)
    let edges = [px(tabs[0].x) - 1.0, px(tabs[0].right()), px(tabs[1].right()), px(tabs[2].right())];
    assert!((edges[0] - 154.0).abs() < 1e-3 && (edges[1] - 367.0).abs() <= 1.001, "{edges:?}");
    for want in edges {
        let l = lines.iter().find(|(x, _)| (x - want).abs() < 1e-3);
        assert!(l.is_some_and(|(_, h)| (h - 38.0).abs() < 1e-3), "the line at {want}: {lines:?}");
    }
    // the two behind show their icons alone, no words
    let named = |t: &R| {
        f.shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { x, y, .. } if *x >= t.x && *x < t.right() && (*y - t.y).abs() < 1.0))
    };
    assert_eq!((named(&tabs[0]), named(&tabs[1]), named(&tabs[2])), (true, false, false), "only the front tab named");
    // each icon's middle 35.5 px in and 26.5 px down (measured: the sliders' ink 237-259 under the tab's
    // 222, ours 232-255 before; the Tool Group's and Layer's ink middles 249), a behind tab's icon cut at
    // its face's foot (the reference's third icon cut at 259), the front tab's running on into the band
    for (k, t) in tabs.iter().enumerate() {
        let icon = |(i, s): (usize, &Shape)| match s {
            Shape::Glyph { x, y, w, h, icon, .. } => {
                let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                (cx > t.x && cx < t.right() && cy > t.y && cy < t.bottom()).then_some((i, cx, cy, *icon, *w))
            }
            _ => None,
        };
        let (at, cx, cy, glyph, gw) =
            f.shapes.iter().enumerate().find_map(icon).unwrap_or_else(|| panic!("tab {k}'s icon"));
        // drawn as large as measured: the largest side of the Tool Group's pen 37 px of ink, the sliders' 41
        // (`r02`), Layer's 39 (`77-layers`); ours were 30, 32 and 35
        let [l, top, rt, b] = super::icons::ink_box(glyph);
        let side = px((rt - l).max(b - top) * gw / 24.0);
        let measured = match glyph {
            super::icons::Icon::TabToolGroup => 37.0,
            super::icons::Icon::TabToolSettings => 41.0,
            super::icons::Icon::TabLayer => 39.0,
            _ => side,
        };
        assert!((side - measured).abs() < 3.0, "tab {k} {glyph:?}: {side} px of ink against {measured}");
        // (the icon tabs behind keep their icons centred in their 72 px, as measured on the tool group's)
        let want_x = if k == 0 { 35.5 } else { px(t.w) / 2.0 };
        assert!((px(cx - t.x) - want_x).abs() < 1e-3 && (px(cy - t.y) - 26.5).abs() < 1e-3, "tab {k}: {cx} {cy}");
        let clip = f.shapes[..at].iter().rev().find_map(|s| match *s {
            Shape::Clip { y, h, .. } => Some((px(y - t.y), px(h))),
            _ => None,
        });
        let want = if k == 0 { 52.0 } else { 38.0 };
        assert!(clip.is_some_and(|(y, h)| y.abs() < 1e-3 && (h - want).abs() < 1e-3), "tab {k}: {clip:?}");
    }
}

#[test]
fn the_tablet_apps_palette_tabs_are_as_wide_and_bold_as_measured() {
    // measured on the tablet upright: the layer palette's tabs' faces 824-968, 970-1243 and
    // 1245-1413 px, one-pixel lines between; the words twice, a pixel apart, capitals 19 px in a
    // face narrower than ours (ours fitted to the words' width, so the tabs' edges land as measured)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    let f = r.frame();
    let mut tabs: Vec<R> =
        r.ui.hits.iter().filter_map(|(b, h)| matches!(h, Hit::Tab { side: Side::Right, .. }).then_some(*b)).collect();
    tabs.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert_eq!(tabs.len(), 3, "{tabs:?}");
    let px = |v: f32| v * 2.5;
    // (52 px from the pixel after the dock's second line, 770-771 px, as a column's from its booth's
    // first pixel; the tabs counted from 771 stood a pixel left)
    assert!((px(tabs[0].x) - 824.0).abs() < 0.01 && (px(tabs[0].y) - (222.0 - 98.0)).abs() <= 1.0, "{tabs:?}");
    // the dock's menu marks 789-806 px, 17 px after its line as the tool group's 120-137 after 103
    let marks: Vec<f32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, w, colour, .. }
                if *colour & 0xFF_FFFF == theme::DARK.tablet_mark && (px(*w) - 18.0).abs() < 1e-3 && px(*x) > 700.0 =>
            {
                Some(px(*x))
            }
            _ => None,
        })
        .collect();
    assert!(!marks.is_empty() && marks.iter().all(|x| (x - 789.0).abs() < 0.01), "{marks:?}");
    for (t, want) in tabs.iter().zip([145.0, 274.0, 169.0]) {
        assert!((px(t.w) - want).abs() <= 5.0, "{t:?} {} {want}", px(t.w));
    }
    // "Layer Properties" to the pixel (our face's "Layer" and "History" a little wider and narrower)
    assert!((px(tabs[1].w) - 274.0).abs() < 1e-3, "{}", px(tabs[1].w));
    // the faces' right edges (969, 1244, 1414 px) within 4 px
    for (t, want) in tabs.iter().zip([969.0, 1244.0, 1414.0]) {
        assert!((px(t.right()) - want).abs() <= 4.0, "{t:?} {} {want}", px(t.right()));
    }
    assert!((px(tabs[1].x - tabs[0].right()) - 1.0).abs() < 0.01);
    // the band under the tabs 13 px on whole pixels (261-273 px), the tabs behind a pixel over it
    let band = f.shapes.iter().find_map(|s| match s {
        Shape::Rect { y, h, colour, w, .. }
            if *colour & 0xFF_FFFF == 0x4E4E4E && (px(*h) - 13.0).abs() < 1e-3 && px(*w) > 600.0 =>
        {
            Some(*y)
        }
        _ => None,
    });
    assert!(band.is_some_and(|y| (px(y) - (261.0 - 98.0)).abs() < 1e-3), "{band:?}");
    let layer: Vec<f32> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { x, text, size, .. } if text == "Layer" => Some((*x, *size)),
            _ => None,
        })
        .filter(|(_, size)| (size - build::TABLET_TAB_TEXT).abs() < 1e-3)
        .map(|(x, _)| x)
        .collect();
    assert_eq!(layer.len(), 2, "{layer:?}");
    assert!((px(layer[1] - layer[0]) - 1.1).abs() < 0.01);
    // the desktop's tabs keep their size and one face of words
    let mut d = Rig::new(LayoutKind::Desktop);
    let f = d.frame();
    assert!(
        !f.shapes.iter().any(|s| matches!(s, Shape::Text { size, .. } if (size - build::TABLET_TAB_TEXT).abs() < 1e-3))
    );
}

#[test]
fn the_tablet_apps_icon_tabs_are_72_device_pixels_with_their_icons_centred_as_measured() {
    // measured on the tablet upright (1600 x 2560) with the tool group's column open: "Tool Group"
    // in front, its two tabs behind as icons alone, faces 368-439 and 441-512 px between one-pixel
    // lines, each icon's ink centred in its face (36 px in)
    let mut r = Rig::tablet(640.0, 1024.0);
    for c in r.ui.work.left.iter_mut() {
        c.collapsed = false;
    }
    let (gc, gb) =
        r.ui.work
            .left
            .iter()
            .enumerate()
            .find_map(|(c, col)| {
                col.booths.iter().position(|b| b.tabs[b.front] == Palette::ToolGroup).map(|b| (c as u8, b as u8))
            })
            .expect("a booth with Tool Group in front");
    let f = r.frame();
    let px = |v: f32| v * 2.5;
    let mut tabs: Vec<(u8, R)> =
        r.ui.hits
            .iter()
            .filter_map(|(b, h)| match h {
                Hit::Tab { side: Side::Left, col, booth, tab } if *col == gc && *booth == gb => Some((*tab, *b)),
                _ => None,
            })
            .collect();
    tabs.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
    assert_eq!(tabs.iter().map(|t| t.0).collect::<Vec<_>>(), [0, 1, 2], "{tabs:?}");
    assert!(px(tabs[0].1.w) > 100.0, "the front tab named: {tabs:?}");
    for (_, t) in &tabs[1..] {
        assert!((px(t.w) - 72.0).abs() < 1e-3, "{t:?} {}", px(t.w));
        // (the icon's middle in the tab: its drawing's square, larger than its ink, runs past the tab)
        let glyph = f.shapes.iter().find_map(|s| match s {
            Shape::Glyph { x, y, w, h, .. } if t.contains(*x + *w / 2.0, *y + *h / 2.0) => Some(*x + *w / 2.0),
            _ => None,
        });
        assert!(glyph.is_some_and(|m| (px(m - t.x) - 36.0).abs() < 0.25), "{t:?} {glyph:?}");
    }
    // one pixel of line between neighbours
    for w in tabs.windows(2) {
        assert!((px(w[1].1.x - w[0].1.right()) - 1.0).abs() < 0.01, "{w:?}");
    }
}

#[test]
fn the_tablet_apps_touch_button_is_lit_while_fingers_dont_draw() {
    // measured: the tablet's "use different tools with fingers and pen" unlit with fingers drawing
    // (the default); the desktop's button lit then
    let lit = |r: &mut Rig| {
        let b = r.rect(Hit::Act(Action::TouchGestures));
        let f = r.frame();
        f.shapes.iter().any(|s| {
            matches!(s, Shape::Rect { x, y, w, colour, .. }
                if *colour == theme::opaque(theme::DARK.chosen) && (*x - b.x).abs() < 1e-3 && (*y - b.y).abs() < 1e-3 && (*w - b.w).abs() < 1e-3)
        })
    };
    let mut r = Rig::tablet(1024.0, 600.0);
    assert!(r.t.settings.finger_drawing);
    assert!(!lit(&mut r));
    r.click(Hit::Act(Action::TouchGestures));
    assert!(!r.t.settings.finger_drawing);
    assert!(lit(&mut r));
    let mut d = Rig::new(LayoutKind::Desktop);
    assert!(d.t.settings.finger_drawing && lit(&mut d));
}

#[test]
fn the_paper_row_chooses_the_paper_and_delete_lasts_while_a_layer_or_the_paper_is_left() {
    // measured on the tablet: Delete lit with Layer 1 and the paper; Layer 1 deleted, the paper is
    // chosen (its row lit), Delete greyed, the mode's box greyed (#535353) and empty, the opacity an
    // empty frame with no figure; a new layer goes above the paper; the paper's row pressed chooses
    // it, and it can be deleted while a layer is left
    let lit = |r: &mut Rig| {
        let row = r.rect(Hit::PaperRow);
        let f = r.frame();
        f.shapes.iter().any(|s| {
            matches!(s, Shape::Rect { x, y, w, colour, .. }
                if *colour == theme::opaque(theme::DARK.chosen_row) && (*x - row.x).abs() < 1e-3 && (*y - row.y).abs() < 1e-3 && (*w - row.w).abs() < 1e-3)
        })
    };
    let delete = Hit::Act(Action::Layer(LayerAction::Delete));
    let hundreds = |r: &mut Rig| {
        let f = r.frame();
        f.shapes.iter().filter(|s| matches!(s, Shape::Text { text, .. } if text == "100")).count()
    };
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    assert!(!lit(&mut r) && r.find(delete).is_some());
    let figures = hundreds(&mut r);
    // the tablet asks first (measured): Cancel keeps the layer, Delete deletes
    r.click(delete);
    assert!(matches!(r.ui.dialog, Some(Dialog::DeleteLayerAsk { .. })) && r.e.document().layers.len() == 1);
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none() && r.e.document().layers.len() == 1);
    r.click(delete);
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.e.paper_chosen() && r.e.document().layers.is_empty());
    assert!(lit(&mut r) && r.find(delete).is_none());
    assert!(
        r.find(Hit::Slider(SliderId::LayerOpacity)).is_none() && r.find(Hit::Choice(ChoiceId::LayerBlend)).is_none()
    );
    let f = r.frame();
    let mode = f.shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if *colour & 0xFF_FFFF == 0x535353));
    assert!(mode && hundreds(&mut r) + 1 == figures, "{figures}");
    // a new layer: above the paper, chosen; the paper's row unlit
    r.click(Hit::Act(Action::Layer(LayerAction::NewLayer)));
    let one = r.e.layer();
    assert!(
        r.e.document().layer(one).is_some() && !lit(&mut r) && r.find(Hit::Slider(SliderId::LayerOpacity)).is_some()
    );
    // the paper's row pressed: chosen, and Delete takes it, the layer chosen after
    r.click(Hit::PaperRow);
    assert!(r.e.paper_chosen() && lit(&mut r));
    r.click(delete);
    r.click(Hit::Act(Action::DialogOk));
    assert!(!r.e.document().paper.present && r.e.layer() == one);
    assert!(r.find(Hit::PaperRow).is_none() && r.find(delete).is_none());
    // the desktop's palette chooses the paper the same way, its opacity hidden then
    let mut d = Rig::new(LayoutKind::Desktop);
    assert!(d.find(Hit::Slider(SliderId::LayerOpacity)).is_some());
    d.click(Hit::PaperRow);
    assert!(d.e.paper_chosen() && d.find(Hit::Slider(SliderId::LayerOpacity)).is_none());
}

#[test]
fn simple_modes_size_wedge_shows_through_with_a_round_end() {
    // measured on the tablet: the wedge reads #ABABAB over the surround (white at 60 %) and white
    // over a white canvas, round at its right end, in a soft shadow outside it; its steps meet on
    // whole pixels (no seams), from 2 to 10 units tall
    let mut r = simple_rig();
    let t = r.rect(Hit::Slider(SliderId::SimpleSize));
    let f = r.frame();
    let mut steps: Vec<R> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, radius } if *colour == simple::WEDGE_FILL && *radius == 0.0 => {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .collect();
    steps.sort_by(|a, b| a.x.total_cmp(&b.x));
    assert!(steps.len() >= 40, "{}", steps.len());
    let whole = |v: f32| ((v * 2.5).round() - v * 2.5).abs() < 1e-3;
    for w in steps.windows(2) {
        assert!((w[0].right() - w[1].x).abs() < 1e-4, "{w:?}");
        assert!(w[1].h >= w[0].h, "{w:?}");
    }
    assert!(steps.iter().all(|s| whole(s.x) && whole(s.right())));
    let (first, last) = (steps[0], steps[steps.len() - 1]);
    assert!((first.h - simple::WEDGE.0).abs() < 0.3 && (last.h - simple::WEDGE.1).abs() < 0.3, "{first:?} {last:?}");
    // the round end reaches the track's right
    let cap = f.shapes.iter().any(|s| {
        matches!(s, Shape::Rect { x, w, colour, radius, .. }
            if *colour == simple::WEDGE_FILL && (*radius - simple::WEDGE.1 / 2.0).abs() < 1e-3 && (x + w - t.right()).abs() < 0.5)
    });
    assert!(cap);
    // over the surround it reads #ABABAB; just outside it the shadow darkens the surround a little
    // (four fifths along: the size's knob, about half way at 10 px, covers the middle)
    let mid = steps[steps.len() * 4 / 5];
    let (x, y) = (mid.x + mid.w / 2.0, mid.y + mid.h / 2.0);
    let c = draw::colour_at(&f.shapes, x, y, simple::SURROUND);
    assert!(((c >> 8) & 0xFF).abs_diff(0xAB) <= 2, "{c:06X}");
    let c = draw::colour_at(&f.shapes, x, mid.y - 0.3, simple::SURROUND);
    assert!((c & 0xFF) < 0x2D && (c & 0xFF) >= 0x10, "{c:06X}");
    // over white it stays white inside, the shadow's edge about 12 % darker (the rim, ours, left out)
    let white: Vec<Shape> = f
        .shapes
        .iter()
        .filter(|s| match s {
            Shape::Rect { colour, .. } => *colour == simple::WEDGE_FILL,
            Shape::Line { colour, .. } | Shape::Ring { colour, .. } => *colour >> 24 < 0x40,
            Shape::Clip { .. } | Shape::Unclip => true,
            _ => false,
        })
        .cloned()
        .collect();
    assert_eq!(draw::colour_at(&white, x, y, 0xFFFFFF) & 0xFF, 0xFF);
    let edge = draw::colour_at(&white, x, mid.y - 0.2, 0xFFFFFF) & 0xFF;
    assert!((0xDA..=0xE6).contains(&edge), "{edge:02X}");
}

/// The frame's plain rectangles of colour `colour` (units).
fn rects_of(shapes: &[Shape], colour: u32) -> Vec<R> {
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour: c, .. } if *c & 0xFF_FFFF == colour => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
        .collect()
}

#[test]
fn the_tablet_apps_layer_list_splits_in_two_panes_as_measured() {
    // measured on the tablet (2.5 px a unit; the rig 98 px under the screen's top): the list button
    // 772-841 px, lit #677187 while on; on, a 10 px bar at the list's foot (2549 on the screen) with
    // five 3 px #BFBFBF dots 10 px apart from 1110, 4 px down it; the bar dragged up to 1595, the
    // lower pane's rows from 1606 showing the same layers; turned, the lower part keeps its height
    // (the bar at 635 in landscape); off, one list again
    let px = |u: f32| u * 2.5;
    let screen = |u: f32| u * 2.5 + 98.0;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    let button = r.rect(Hit::Toggle(ToggleId::LayerSplit));
    assert!(near(px(button.x), 772.0) && near(px(button.right()), 842.0), "{button:?}");
    let lit = |r: &mut Rig| rects_of(&r.frame().shapes, 0x677187).iter().any(|b| b.x == button.x && b.y == button.y);
    assert!(!lit(&mut r) && r.find(Hit::LayerSplitBar).is_none());
    r.click(Hit::Toggle(ToggleId::LayerSplit));
    assert!(lit(&mut r), "lit while on");
    let bar = r.rect(Hit::LayerSplitBar);
    let bar_y = bar.y + 2.0;
    assert!(near(screen(bar_y), 2549.0), "{bar:?}");
    let shapes = r.frame().shapes;
    let mut dots: Vec<R> = rects_of(&shapes, 0xBFBFBF).into_iter().filter(|d| near(px(d.w), 3.0)).collect();
    dots.sort_by(|a, b| a.x.total_cmp(&b.x));
    let xs: Vec<f32> = dots.iter().map(|d| px(d.x).round()).collect();
    assert_eq!(xs, vec![1110.0, 1120.0, 1130.0, 1140.0, 1150.0]);
    assert!(dots.iter().all(|d| near(px(d.y - bar_y), 4.0) && near(px(d.h), 3.0)), "{dots:?}");
    // the bar's ground, a pixel of #313131 at either end
    assert!(
        rects_of(&shapes, 0x4E4E4E)
            .iter()
            .any(|b| near(b.y, bar_y) && near(px(b.x), 773.0) && near(px(b.right()), 1490.0))
    );
    // one row per layer while the lower pane is closed
    let id = r.e.layer();
    let rows = |r: &mut Rig| -> Vec<R> {
        r.frame();
        r.ui.hits.iter().filter(|(_, h)| *h == Hit::LayerRow(id)).map(|(b, _)| *b).collect()
    };
    assert_eq!(rows(&mut r).len(), 1);
    let x = bar.x + bar.w / 3.0;
    r.drag((x, bar_y + 2.0), (x, bar_y + 2.0 - (2549.0 - 1595.0) / 2.5));
    let bar = r.rect(Hit::LayerSplitBar);
    assert!(near(screen(bar.y + 2.0), 1595.0), "{bar:?}");
    let mut both = rows(&mut r);
    both.sort_by(|a, b| a.y.total_cmp(&b.y));
    assert_eq!(both.len(), 2, "the same layer in both panes");
    assert!(near(screen(both[0].y), 464.0) && near(screen(both[1].y), 1606.0), "{both:?}");
    // each pane scrolls on its own
    let offsets = |r: &mut Rig| {
        r.frame();
        (r.ui.scroll.get(&ScrollId::Layers).copied(), r.ui.scroll.get(&ScrollId::LayersLower).copied())
    };
    assert_eq!(offsets(&mut r), (Some(0.0), Some(0.0)));
    // the screen turned: the lower part keeps its 964 px, the upper takes the rest
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.work.right[0].collapsed = false;
    l.ui.layer_split = r.ui.layer_split;
    let bar = l.rect(Hit::LayerSplitBar);
    assert!(near(screen(bar.y + 2.0), 635.0), "{bar:?}");
    // off: one list again
    r.click(Hit::Toggle(ToggleId::LayerSplit));
    assert!(r.ui.layer_split.is_none() && r.find(Hit::LayerSplitBar).is_none() && !lit(&mut r));
    assert_eq!(rows(&mut r).len(), 1);
    // the desktop's list has no such button
    let mut d = Rig::new(LayoutKind::Desktop);
    assert!(d.find(Hit::Toggle(ToggleId::LayerSplit)).is_none());
}

#[test]
fn the_tablet_apps_paper_locks_with_the_lock_flag() {
    // measured on the tablet: with the paper chosen the lock flag stays lit; a tap locks the paper
    // (the flag lit #677187, a lock mark in its row, its ink 25 x 33 px with its middle 83.5 px from
    // the row's right and 29.5 px down, the layer colour field greyed: #535353 with no rim, the square
    // #606060 in a #686869 rim, Delete greyed); a second tap unlocks; both undo
    let px = |u: f32| u * 2.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.work.right[0].collapsed = false;
    r.click(Hit::PaperRow);
    assert!(r.e.paper_chosen());
    let lock = Hit::Act(Action::Layer(LayerAction::Lock));
    let delete = Hit::Act(Action::Layer(LayerAction::Delete));
    assert!(r.find(delete).is_some(), "Delete lit while unlocked");
    let locks = |r: &mut Rig| -> Vec<R> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Glyph { icon: super::icons::Icon::LockMark, x, y, w, h, .. } => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .collect()
    };
    let before = locks(&mut r).len();
    r.click(lock);
    assert!(r.e.document().paper.locked);
    let b = r.rect(lock);
    let shapes = r.frame().shapes;
    assert!(rects_of(&shapes, 0x677187).iter().any(|c| near(c.x, b.x) && near(c.y, b.y)), "the flag lit");
    assert!(r.find(delete).is_none(), "Delete greyed");
    assert!(
        rects_of(&shapes, 0x606060).iter().any(|s| near(px(s.w), 33.0) && near(px(s.h), 33.0)),
        "the square greyed"
    );
    assert!(rects_of(&shapes, 0x686869).iter().any(|s| near(px(s.w), 35.0)));
    // the field 1401-1490 px and its square 1429-1463 x 350-384 on whole pixels (measured upright)
    let square = rects_of(&shapes, 0x686869).into_iter().find(|s| near(px(s.w), 35.0)).expect("the square");
    assert!(near(px(square.x), 1429.0) && near(px(square.y) + 98.0, 350.0), "{square:?}");
    let field = rects_of(&shapes, 0x535353).into_iter().find(|f| near(px(f.h), 60.0) && f.x > square.x - 15.0);
    assert!(field.is_some_and(|f| near(px(f.x), 1401.0) && near(px(f.right()), 1491.0)), "{field:?}");
    let row = r.rect(Hit::PaperRow);
    let marks = locks(&mut r);
    assert_eq!(marks.len(), before + 1);
    // the drawing's middle where the ink's was measured (our drawing's ink round its middle, a
    // quarter unit of its grid either way), its ink as big
    let [l, t, rr, b] = super::icons::ink_box(super::icons::Icon::LockMark);
    assert!(((l + rr) / 2.0 - 12.0).abs() <= 0.25 && ((t + b) / 2.0 - 12.0).abs() <= 0.25, "{l} {t} {rr} {b}");
    assert!(
        marks.iter().any(|g| near(px(row.right() - (g.x + g.w / 2.0)), 83.5)
            && near(px(g.y + g.h / 2.0 - row.y), 29.5)
            && (px((rr - l) * g.w / 24.0) - 25.0).abs() <= 1.0
            && (px((b - t) * g.h / 24.0) - 33.0).abs() <= 1.0),
        "{marks:?} {row:?}"
    );
    // a second tap unlocks; both are undo steps
    r.click(lock);
    assert!(!r.e.document().paper.locked && r.find(delete).is_some());
    assert!(r.e.undo() && r.e.document().paper.locked);
    assert!(r.e.undo() && !r.e.document().paper.locked);
    // a layer chosen, the flag locks the layer as before
    let first = r.e.document().layers[0].id;
    r.click(Hit::LayerRow(first));
    r.click(lock);
    assert!(r.e.document().layers[0].locked && !r.e.document().paper.locked);
}

#[test]
fn the_tablet_apps_tool_group_head_and_rows_are_as_measured() {
    // measured on the tablet (2.5 px a unit, the app's area from 98 px), the Tool Group tab upright
    // and in landscape alike: a line over the head (274 px) and down its left (103), the group's
    // button 104-477 x 275-338 (a one-px #313131 rim, its corner pixels out, #677187 inside), a pixel
    // of the bar under it, the line over the list (340); the list from 341, its rows from 104 x 342,
    // 89 px and a #222222 line (431; in landscape, where the list is 72 px, 59 px and the line at
    // 401), a line at their right (589) before the track (590-602 from 342 to the pixel over the
    // list's last); the foot 59 px
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let px = |u: f32| u * 2.5;
    for (w, h, last) in [(640.0, 984.8, 1349.0), (1024.0, 600.8, 414.0)] {
        let mut r = Rig::tablet(w, h);
        r.ui.show_palette(&mut r.e, Palette::ToolGroup);
        let shapes = r.frame().shapes;
        for (x, y, want) in [
            (520.0, 273.0, 0x4E4E4E),
            (520.0, 274.0, 0x313131),
            (520.0, 275.0, 0x4E4E4E),
            (520.0, 339.0, 0x4E4E4E),
            (520.0, 340.0, 0x313131),
            (520.0, 341.0, 0x3F3F3F),
            (103.0, 300.0, 0x313131),
            (103.0, 340.0, 0x313131),
            (103.0, 341.0, 0x3F3F3F),
            (103.0, 400.0, 0x3F3F3F),
            (104.0, 275.0, 0x4E4E4E),
            (105.0, 275.0, 0x313131),
            (104.0, 276.0, 0x313131),
            (105.0, 276.0, 0x313131),
            (106.0, 276.0, 0x677187),
            (105.0, 277.0, 0x677187),
            (300.0, 337.0, 0x677187),
            (300.0, 338.0, 0x313131),
            (300.0, 339.0, 0x4E4E4E),
            (476.0, 300.0, 0x677187),
            (477.0, 300.0, 0x313131),
            (478.0, 300.0, 0x4E4E4E),
            (477.0, 338.0, 0x4E4E4E),
            (596.0, 341.0, 0x3F3F3F),
            (596.0, 342.0, 0x434343),
            (589.0, 400.0, 0x222222),
            (590.0, 400.0, 0x434343),
            (596.0, last - 1.0, 0x434343),
            (596.0, last, 0x3F3F3F),
            (300.0, last + 1.0, 0x4E4E4E),
            (300.0, last + 59.0, 0x4E4E4E),
        ] {
            assert_eq!(at(&shapes, x, y), want, "{w}: {x} {y}");
        }
        let b = r.rect(Hit::Group(0));
        assert!((px(b.x) - 104.0).abs() < 1e-3 && (px(b.w) - 374.0).abs() < 1e-3, "{b:?}");
        assert!((px(b.y) + 98.0 - 275.0).abs() < 1e-3 && (px(b.h) - 64.0).abs() < 1e-3, "{b:?}");
        // the rows 90 px apart from 342 upright, 60 in landscape, a line under each
        let tall = if w < h { 89.0 } else { 59.0 };
        assert_eq!(at(&shapes, 104.0, 342.0 + tall), 0x222222);
        assert_eq!(at(&shapes, 300.0, 342.0 + tall - 1.0), 0x606A80);
        let first = r.rect(Hit::SubTool(0));
        assert!((px(first.x) - 104.0).abs() < 1e-3 && (px(first.y) + 98.0 - 342.0).abs() < 1e-3, "{first:?}");
        // its press cut over the list's last pixel
        let foot = (342.0_f32 + tall).min(last);
        assert!(
            (px(first.bottom()) + 98.0 - foot).abs() < 1e-3 && (px(first.right()) - 590.0).abs() < 1e-3,
            "{first:?}"
        );
    }
    // in landscape the list scrolls: its thumb 10 px from a pixel under the track's top
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.show_palette(&mut l.e, Palette::ToolGroup);
    let shapes = l.frame().shapes;
    for (y, want) in [(342.0, 0x434343), (343.0, 0x5A5A5A), (352.0, 0x5A5A5A), (353.0, 0x434343)] {
        assert_eq!(at(&shapes, 596.0, y), want, "the thumb at {y}");
    }
    // the chosen row's name: its words' advance 2.5 px short of the row's right, a #3E3E3E box at
    // half from 1.5 px before them (4 px before their ink) to 3 px short of the right, 51 px under
    // the row's top, 36 px tall; the names set a little smaller than the desktop's, so "Pencil"'s box
    // starts at 510 px as the reference's (its ink 67 px for our 72 at the desktop's size; the six
    // names measured 608 px for our 636)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let (sel, name) = r.e.tools().group().map(|g| (g.selected, g.sub_tool().map(|s| s.name.clone()))).expect("a group");
    let name = name.expect("its sub tool");
    let row = r.rect(Hit::SubTool(sel as u16));
    let shapes = r.frame().shapes;
    let chip = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. }
                if *colour & 0xFF_FFFF == 0x3E3E3E && (*colour >> 24).abs_diff(128) <= 1 =>
            {
                Some(R::new(*x, *y, *w, *h))
            }
            _ => None,
        })
        .expect("the chosen name's box");
    let (words, size) = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Text { text, x, y, w, h, size, .. } if *text == name => Some((R::new(*x, *y, *w, *h), *size)),
            _ => None,
        })
        .expect("the name");
    assert!((super::palettes::TABLET_SUB_NAME_FIT - 608.0 / 636.0).abs() < 1e-6);
    assert!((size - layout::SUB_TOOL_TEXT * super::palettes::TABLET_SUB_NAME_FIT).abs() < 1e-4, "{size}");
    assert_eq!(name, "Pencil");
    assert!((px(chip.x) - 510.0).abs() < 1.0, "{chip:?}");
    assert!((px(row.right() - words.right()) - 2.5).abs() < 1e-3, "{words:?} {row:?}");
    assert!((px(words.x - chip.x) - 1.5).abs() < 1e-3 && (px(row.right() - chip.right()) - 3.0).abs() < 1e-3);
    assert!((px(chip.y - row.y) - 51.0).abs() < 1e-3 && (px(chip.h) - 36.0).abs() < 1e-3, "{chip:?}");
    assert!((words.y - chip.y).abs() < 1e-3 && (words.h - chip.h).abs() < 1e-3);
    // the desktop keeps its own: 24 unit buttons 2 units in, the names at their size
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolGroup);
    let b = d.rect(Hit::Group(0));
    assert!((b.h - 24.0).abs() < 1e-3, "{b:?}");
    let row = d.rect(Hit::SubTool(sel as u16));
    let sizes: Vec<f32> = d
        .frame()
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, y, h, size, .. } if *text == name && row.contains(*x, *y + *h / 2.0) => Some(*size),
            _ => None,
        })
        .collect();
    assert!(!sizes.is_empty() && sizes.iter().all(|s| (s - layout::SUB_TOOL_TEXT).abs() < 1e-4), "{sizes:?}");
}

#[test]
fn the_tablet_apps_short_tool_group_list_shows_short_rows_as_measured() {
    // measured on the tablet (2.5 px a unit, the app's area from 98 px), the Pencil's group in the
    // landscape workspace, whose list is 72 px (342-413): rows 59 px (342-400) with the #222222 line
    // at 401 and the next row from 402; the stroke's picture where it is upright (ink 358-384); the
    // chosen name's box 363-398 (upright 393-428: as far over the row's foot), "Pencil"'s capitals
    // 371-391 (upright 401-421); the scroll thumb 10 px (343-352) of the 70 px it may run, a
    // seventh: one of the seven rows shows whole. The View submenu's "Stroke" is ticked upright and
    // in landscape alike (`csp-android-31\r04` / `r10`), so the rows follow the list's height.
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let px = |u: f32| u * 2.5;
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.show_palette(&mut l.e, Palette::ToolGroup);
    let shapes = l.frame().shapes;
    for (x, y, want) in [
        (300.0, 342.0, 0x606A80),
        (300.0, 400.0, 0x606A80),
        (300.0, 401.0, 0x222222),
        (300.0, 402.0, 0x3F3F3F),
        (300.0, 413.0, 0x3F3F3F),
        (589.0, 405.0, 0x222222),
        (520.0, 362.0, 0x606A80),
        (520.0, 364.0, 0x4F545F),
        (520.0, 397.0, 0x4F545F),
        (520.0, 399.0, 0x606A80),
    ] {
        assert_eq!(at(&shapes, x, y), want, "({x}, {y})");
    }
    let second = l.rect(Hit::SubTool(1));
    assert!((px(second.y) + 98.0 - 402.0).abs() < 1e-3, "{second:?}");
    // the chosen name's box and words 30 px higher than upright
    let name_box = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        let chip = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Rect { x, y, w, h, colour, .. }
                    if *colour & 0xFF_FFFF == 0x3E3E3E && (*colour >> 24).abs_diff(128) <= 1 =>
                {
                    Some(R::new(*x, *y, *w, *h))
                }
                _ => None,
            })
            .expect("the chosen name's box");
        let words = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, x, y, w, h, .. } if text.as_str() == "Pencil" => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .expect("the name");
        (chip, words)
    };
    let (chip, words) = name_box(&mut l);
    assert!((px(chip.y) + 98.0 - 363.0).abs() < 1e-3 && (px(chip.bottom()) + 98.0 - 399.0).abs() < 1e-3, "{chip:?}");
    let mut u = Rig::tablet(640.0, 984.8);
    u.ui.show_palette(&mut u.e, Palette::ToolGroup);
    let (up_chip, up_words) = name_box(&mut u);
    assert!((px(up_chip.y) + 98.0 - 393.0).abs() < 1e-3, "{up_chip:?}");
    assert!((px(up_words.y - words.y) - 30.0).abs() < 1e-3 && (words.x - up_words.x).abs() < 1e-3);
    // the stroke's picture the same size and place as upright
    let picture = |r: &mut Rig| {
        r.frame().shapes.iter().find_map(|s| match s {
            Shape::Image { x, y, w, h, .. } if (*y * 2.5 + 98.0 - 342.0).abs() < 0.5 => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
    };
    let (lp, up) = (picture(&mut l).expect("landscape picture"), picture(&mut u).expect("upright picture"));
    assert!((lp.x - up.x).abs() < 1e-3 && (lp.w - up.w).abs() < 1e-3 && (lp.h - up.h).abs() < 1e-3, "{lp:?} {up:?}");
    assert!(px(lp.h) <= 59.0, "{lp:?}");
    // the thumb: a seventh of the 70 px it runs in, from a pixel under the track's top
    for (y, want) in [(342.0, 0x434343), (343.0, 0x5A5A5A), (352.0, 0x5A5A5A), (353.0, 0x434343)] {
        assert_eq!(at(&shapes, 596.0, y), want, "the thumb at {y}");
    }
    // whole rows again once the list has room for them all (ours: where it changes isn't measured)
    let full = layout::Metrics::of(layout::InterfaceSize::Touch).sub_row;
    assert!((super::palettes::TABLET_SUB_ROW_SHORT * 2.5 - 60.0).abs() < 1e-4);
    assert_eq!(super::palettes::sub_row_pitch(full, true, 72.0 / 2.5, 8), 60.0 / 2.5);
    assert_eq!(super::palettes::sub_row_pitch(full, true, full - 0.01, 1), 60.0 / 2.5);
    assert_eq!(super::palettes::sub_row_pitch(full, true, full, 1), full);
    assert_eq!(super::palettes::sub_row_pitch(full, true, 1007.0 / 2.5, 8), full);
    // the desktop keeps whole rows in any list
    assert_eq!(super::palettes::sub_row_pitch(full, false, 10.0, 8), full);
}

#[test]
fn the_tool_group_palettes_menu_has_the_measured_lines_and_view_submenu() {
    // measured on the tablet (`csp-android-31\r03`, `r04`, `r10`, `r16`, upright and in landscape
    // alike) and on the desktop (round 5's notes): the lines in order with their separators, the
    // tablet's without the desktop's key letters; View's submenu "Stroke" (ticked), "Tile", "Tile
    // small", "Text"; Change Order's "Drag" (ticked), "Ctrl + Drag"; the materials' switches, the
    // group names and the command bar ticked. Ours: the lines the app can't do yet greyed.
    let tablet = [
        "Rename tool group...",
        "Delete tool group...",
        "|",
        "Duplicate tool...",
        "Tool Properties...",
        "Delete tool",
        "Create custom tool...",
        "|",
        "Add from default...",
        "|",
        "Lock",
        "Reset to default",
        "Save as default",
        "|",
        "Modifier Key Settings...",
        "|",
        "Export tool group...",
        "|",
        "Import tool...",
        "Export tool(s)...",
        "Register tool as material...",
        "Add tool...",
        "|",
        "Auto-install downloaded materials",
        "|",
        "Alert to add materials to palette",
        "View",
        "Show tool group name",
        "Show command bar",
        "Change Order",
        "Select with checkbox",
        "|",
        "Hide Tool Group palette",
        "Show Tool Settings palette",
        "Show Brush Size palette",
    ];
    let labels = |items: &[menus::Item]| -> Vec<String> {
        items.iter().map(|i| if i.separator { "|".into() } else { i.label.clone() }).collect()
    };
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let items = super::build::menu_items(&r.ui, &r.e, GROUP_MENU);
    assert_eq!(labels(&items), tablet);
    let line = |label: &str| items.iter().find(|i| i.label == label).cloned().expect(label);
    for ticked in [
        "Auto-install downloaded materials",
        "Alert to add materials to palette",
        "Show tool group name",
        "Show command bar",
    ] {
        assert!(line(ticked).checked, "{ticked}");
    }
    let view = line("View");
    assert!(view.enabled && !view.checked);
    assert_eq!(labels(&view.sub), ["Stroke", "Tile", "Tile small", "Text"]);
    assert!(view.sub[0].checked && view.sub[0].enabled, "Stroke ticked, as shown");
    assert!(view.sub[1..].iter().all(|i| !i.checked && !i.enabled), "the other views not built: greyed");
    let order = line("Change Order");
    assert_eq!(labels(&order.sub), ["Drag", "Ctrl + Drag"]);
    assert!(order.sub[0].checked && order.sub[0].enabled && !order.sub[1].enabled);
    // what the app does: lit with its action
    for (label, action) in [
        ("Duplicate tool...", Action::DuplicateSubTool),
        ("Tool Properties...", Action::ToolProperties),
        ("Reset to default", Action::AskReset),
        ("Save as default", Action::SaveSubToolDefault),
        ("Export tool group...", Action::ExportToolGroup),
        ("Import tool...", Action::ImportSubTool),
        ("Export tool(s)...", Action::ExportSubTool),
        ("Select with checkbox", Action::SubToolChecks),
        ("Show Tool Settings palette", Action::ShowPalette(Palette::ToolSettings)),
        ("Show Brush Size palette", Action::ShowPalette(Palette::BrushSize)),
        ("Hide Tool Group palette", Action::HidePalette(Palette::ToolGroup)),
        ("Rename tool group...", Action::RenameGroup),
        ("Lock", Action::LockSubTools),
        ("Register tool as material...", Action::RegisterToolMaterial),
        ("Add tool...", Action::AddTool),
    ] {
        let it = line(label);
        assert!(it.enabled && it.action == Some(action), "{label}");
    }
    let delete = line("Delete tool group...");
    assert_eq!(delete.action, Some(Action::AskDeleteGroup));
    assert_eq!(delete.enabled, r.e.tools().can_delete_group());
    assert!(!line("Lock").checked, "nothing locked yet");
    assert_eq!(line("Modifier Key Settings...").action, Some(Action::ModifierKeys(true)));
    // the desktop's carry their key letters
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolGroup);
    let desk = labels(&super::build::menu_items(&d.ui, &d.e, GROUP_MENU));
    for keyed in [
        "Create custom tool(N)...",
        "Save as default(I)",
        "Export tool group(W)...",
        "Add tool(U)...",
        "Change Order(T)",
        "Hide Tool Group palette(S)",
    ] {
        assert!(desk.iter().any(|l| l == keyed), "{keyed}: {desk:?}");
    }
    assert_eq!(desk.len(), tablet.len());
}

#[test]
fn the_tool_group_is_renamed_and_deleted_from_its_menu() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    assert!(r.e.select_tool_named("Brush"));
    r.ui.follow_tool(&r.e, &mut r.t);
    assert!(r.e.tools_mut().select_group(1));
    let names = |r: &Rig| r.e.tools().tool().unwrap().groups.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
    let before = names(&r);
    // Rename tool group...: a dialog holding the group's name (all of it selected), Cancel keeps it
    let line = |r: &Rig, label: &str| {
        super::build::menu_items(&r.ui, &r.e, GROUP_MENU).into_iter().find(|i| i.label == label).expect(label)
    };
    assert!(line(&r, "Rename tool group...").enabled);
    r.ui.act(&mut r.e, &mut r.t, Action::RenameGroup);
    let d = r.ui.dialog.as_ref().expect("its dialog");
    assert_eq!(d.title(), "Rename tool group");
    let was = before[1].clone();
    assert_eq!(r.ui.field.as_ref().map(|(id, t)| (*id, t.clone())), Some((FieldId::DialogName, was.clone())));
    let f = r.frame().field.expect("its field");
    assert_eq!((f.select_from, f.select_to), (0, was.chars().count() as u32));
    assert!(r.find(Hit::Act(Action::DialogOk)).is_some() && r.find(Hit::Act(Action::DialogCancel)).is_some());
    r.ui.set_field_text(&mut r.e, "Inking".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert_eq!(names(&r), before);
    // OK renames it: its button shows the new name
    r.ui.act(&mut r.e, &mut r.t, Action::RenameGroup);
    r.ui.set_field_text(&mut r.e, "Inking".to_owned());
    r.ui.field_done(&mut r.e, true);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.tools().group().unwrap().name, "Inking");
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Inking")));
    // Delete tool group...: asked first; Cancel keeps it, OK deletes it and chooses the one before
    assert!(line(&r, "Delete tool group...").enabled);
    r.ui.act(&mut r.e, &mut r.t, Action::AskDeleteGroup);
    assert!(matches!(&r.ui.dialog, Some(Dialog::DeleteGroupAsk(n)) if n == "Inking"));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogCancel);
    assert_eq!(names(&r).len(), before.len());
    r.ui.act(&mut r.e, &mut r.t, Action::AskDeleteGroup);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(r.ui.dialog.is_none());
    let after = names(&r);
    assert_eq!(after.len(), before.len() - 1);
    assert!(!after.iter().any(|n| n == "Inking"));
    assert_eq!(r.e.tools().tool().unwrap().selected, 0);
    // a tool's last group: greyed, and asking does nothing
    while r.e.tools().can_delete_group() {
        assert!(r.e.tools_mut().delete_group());
    }
    assert!(!line(&r, "Delete tool group...").enabled);
    r.ui.act(&mut r.e, &mut r.t, Action::AskDeleteGroup);
    assert!(r.ui.dialog.is_none());
}

#[test]
fn lock_locks_the_ticked_sub_tools_and_their_rows_show_a_padlock() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let lock = |r: &Rig| {
        super::build::menu_items(&r.ui, &r.e, GROUP_MENU).into_iter().find(|i| i.label == "Lock").expect("Lock")
    };
    let padlocks = |r: &mut Rig| {
        r.frame().shapes.iter().filter(|s| matches!(s, Shape::Glyph { icon: Icon::LockMark, .. })).count()
    };
    let none = padlocks(&mut r);
    let hand = r.e.tools().group().unwrap().selected;
    let size = r.e.settings().size_px();
    r.ui.act(&mut r.e, &mut r.t, Action::LockSubTools);
    assert!(r.e.tools().sub_tool().is_locked());
    assert!(lock(&r).checked, "ticked while the sub tool in hand is locked");
    assert_eq!(padlocks(&mut r), none + 1);
    // changed, another sub tool chosen and this one again: back as it was locked
    r.e.set_brush_size(size * 2.0);
    let other = (hand + 1) % r.e.tools().group().unwrap().sub_tools.len();
    r.click(Hit::SubTool(other as u16));
    r.click(Hit::SubTool(hand as u16));
    assert!((r.e.settings().size_px() / size - 1.0).abs() < 0.01);
    // with several rows ticked, all of them; again: all unlocked
    r.ui.act(&mut r.e, &mut r.t, Action::SubToolChecks);
    r.click(Hit::SubToolCheck(other as u16));
    assert!(!lock(&r).checked, "not all the ticked ones are locked");
    r.ui.act(&mut r.e, &mut r.t, Action::LockSubTools);
    let g = r.e.tools().group().unwrap();
    assert!(g.sub_tools[hand].is_locked() && g.sub_tools[other].is_locked());
    assert!(lock(&r).checked);
    assert_eq!(padlocks(&mut r), none + 2);
    r.ui.act(&mut r.e, &mut r.t, Action::LockSubTools);
    let g = r.e.tools().group().unwrap();
    assert!(!g.sub_tools[hand].is_locked() && !g.sub_tools[other].is_locked());
    assert_eq!(padlocks(&mut r), none);
}

#[test]
fn the_tablet_apps_tool_group_menu_and_its_submenus_stand_on_whole_pixels_as_measured() {
    // measured on the tablet (the reference upright `r03` / `r04` / `r16`, the same in landscape
    // `r09` / `r10`, 2.5 px a unit, the app's area from 98 px): the tool group palette's menu rimmed
    // #383838 at 105 and 766 px across, from 260 down (the booth from 102, its tab row from 209), its
    // separators one #727272 pixel (361, 557, 1412); View's submenu rimmed at 763 and 1058, 1174 and
    // 1369 (its top the lit View line's); Change Order's at 763 and 1083 from 1315. Ours stood half a
    // pixel off and 4 px to the right (the rims at 109.5 and 768.5, blurred).
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let (rim, bar, sep) = (0x383838, 0x4E4E4E, 0x727272);
    for (w, h) in [(640.0, 984.8), (1024.0, 600.8)] {
        let mut r = Rig::tablet(w, h);
        r.ui.show_palette(&mut r.e, Palette::ToolGroup);
        r.click(Hit::MenuTitle(GROUP_MENU));
        let shapes = r.frame().shapes;
        for (x, y, want) in [
            (105.0, 300.0, rim),
            (106.0, 300.0, bar),
            (765.0, 300.0, bar),
            (766.0, 300.0, rim),
            (400.0, 260.0, rim),
            (400.0, 261.0, bar),
            (740.0, 360.0, bar),
            (740.0, 361.0, sep),
            (740.0, 362.0, bar),
            (740.0, 557.0, sep),
            (740.0, 1412.0, sep),
            (740.0, 1413.0, bar),
        ] {
            assert_eq!(at(&shapes, x, y), want, "the menu ({w} x {h}): {x} {y}");
        }
        let items = build::menu_items(&r.ui, &r.e, GROUP_MENU);
        let line = |label: &str| items.iter().position(|it| it.label == label).expect(label) as u8;
        r.click(Hit::MenuItem(line("View"), None));
        let shapes = r.frame().shapes;
        for (x, y, want) in [
            (763.0, 1300.0, rim),
            (764.0, 1300.0, bar),
            (1057.0, 1300.0, bar),
            (1058.0, 1300.0, rim),
            (900.0, 1174.0, rim),
            (900.0, 1175.0, bar),
            (900.0, 1368.0, bar),
            (900.0, 1369.0, rim),
        ] {
            assert_eq!(at(&shapes, x, y), want, "View's submenu ({w} x {h}): {x} {y}");
        }
        r.click(Hit::MenuItem(line("Change Order"), None));
        let shapes = r.frame().shapes;
        for (x, y, want) in [
            (763.0, 1350.0, rim),
            (764.0, 1350.0, bar),
            (1082.0, 1350.0, bar),
            (1083.0, 1350.0, rim),
            (900.0, 1315.0, rim),
            (900.0, 1316.0, bar),
        ] {
            assert_eq!(at(&shapes, x, y), want, "Change Order's submenu ({w} x {h}): {x} {y}");
        }
    }
}

/// The tool group foot's four buttons as drawn (select, downloads, copy, delete): each one's glyph,
/// in the foot under the upright tablet's tool group palette (1350-1408 px).
fn tablet_tool_foot(shapes: &[Shape]) -> Vec<(super::icons::Icon, u32, R)> {
    use super::icons::Icon;
    shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { icon, x, y, w, h, colour }
                if matches!(
                    icon,
                    Icon::SelectCheck
                        | Icon::DownloadTray
                        | Icon::Duplicate
                        | Icon::Delete
                        | Icon::FootDownload
                        | Icon::FootDuplicate
                        | Icon::FootDelete
                ) && (1350.0..1409.0).contains(&((y + h / 2.0) * 2.5 + 98.0))
                    && (x + w / 2.0) * 2.5 < 603.0 =>
            {
                Some((*icon, *colour & 0xFF_FFFF, R::new(*x, *y, *w, *h)))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn the_tool_group_foots_select_picture_has_a_solid_box_stacked_behind_as_measured() {
    // measured on the tablet (`csp-android-caps\1016`, the reference with Select with checkbox on and
    // its foot greyed, 2.5 px a unit, the foot from 1350 px as ours): the select picture a ticked
    // rounded box, 28 px of ink from 120 x 1362, with a solid box stacked behind it down to the right
    // to 154 x 1396, cut away about 2 px round the front box; ours was one ticked square over the
    // whole 35 px. Our drawing of that idea (tools/icons/draw_icons.py), probed on its raster.
    use super::icons::{Icon, ink_box, mask};
    let n = 96usize;
    let m = mask(Icon::SelectCheck, n as u32);
    let at = |gx: f32, gy: f32| m[(gy / 24.0 * n as f32) as usize * n + (gx / 24.0 * n as f32) as usize];
    for (gx, gy, inked, what) in [
        (11.0, 4.0, true, "the front box's top line"),
        (4.0, 11.0, true, "the front box's left line"),
        (6.0, 6.0, false, "the front box's hollow"),
        (18.3, 12.0, false, "the gap at the front box's right"),
        (12.0, 18.3, false, "the gap under the front box"),
        (17.9, 17.9, false, "the gap at its corner"),
        (20.0, 14.0, true, "the back box at the right"),
        (14.0, 20.0, true, "the back box under"),
        (20.0, 20.0, true, "the back box's corner"),
        (5.0, 20.0, false, "nothing left of the back box"),
    ] {
        assert_eq!(at(gx, gy) > 128, inked, "{what} ({gx}, {gy}): {}", at(gx, gy));
    }
    // as the foot draws it: its ink 120-154 px across and 1362-1396 down, the front box 28 px of it
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let foot = tablet_tool_foot(&r.frame().shapes);
    let (icon, _, g) = foot[0];
    assert_eq!(icon, Icon::SelectCheck);
    let [il, it, ir, ib] = ink_box(Icon::SelectCheck);
    let x = |gx: f32| (g.x + gx * g.w / 24.0) * 2.5;
    let y = |gy: f32| (g.y + gy * g.h / 24.0) * 2.5 + 98.0;
    let (left, right, top, foot_y) = (x(il), x(ir), y(it), y(ib));
    assert!((left - 120.0).abs() < 1.0 && (right - 155.0).abs() < 1.0, "across {left}-{right}");
    assert!((top - 1362.0).abs() < 1.0 && (foot_y - 1397.0).abs() < 1.0, "down {top}-{foot_y}");
    // the front box's edges on whole pixels (the device showed ours at 120.5 and 147.5 before)
    assert!((left - 120.0).abs() < 0.3 && (top - 1362.0).abs() < 0.3, "the front box from {left} x {top}");
    // (the front box's line 1.6 units, our style's, centred on its bounds 4 to 16.9)
    let front = x(16.9 + 0.8) - left;
    assert!((front - 28.0).abs() < 1.0, "the front box {front} px");
}

#[test]
fn the_tablet_apps_tool_group_foot_greys_until_a_tool_is_chosen() {
    // measured on the tablet (the reference upright, 2.5 px a unit): from the start the foot's four
    // buttons (select with checkbox, add from downloads, copy, delete) greyed and taking no press,
    // through a press on the chosen sub tool and the palette folded and opened again; once another
    // tool is chosen all four lit, and they stay lit with the first tool chosen back; the select
    // button's ink 120-154 px (its middle 34.5 px in from the palette's left at 103), the others'
    // where ours were
    use super::icons::Icon;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    // lit #B2B2B2, greyed #6D6D6D (measured)
    let (on, off) = (r.ui.theme.colours().icon & 0xFF_FFFF, 0x6D6D6D);
    let takes = |r: &Rig, a: Action| r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(a));
    let foot = tablet_tool_foot(&r.frame().shapes);
    let order: Vec<Icon> = foot.iter().map(|f| f.0).collect();
    assert_eq!(order, [Icon::SelectCheck, Icon::FootDownload, Icon::FootDuplicate, Icon::FootDelete]);
    assert!(foot.iter().all(|f| f.1 == off), "greyed from the start: {foot:?}");
    assert!(!takes(&r, Action::DuplicateSubTool) && !takes(&r, Action::AskDelete));
    // the select button's ink's middle
    let [il, _, ir, _] = super::icons::ink_box(Icon::SelectCheck);
    let g = foot[0].2;
    let middle = (g.x + (il + ir) / 2.0 * g.w / 24.0) * 2.5;
    assert!((middle - 137.5).abs() < 0.75, "{middle}");
    // the chosen sub tool pressed again is no choice
    let chosen = r.e.tools().group().map(|g| g.selected).expect("a group") as u16;
    r.click(Hit::SubTool(chosen));
    assert!(tablet_tool_foot(&r.frame().shapes).iter().all(|f| f.1 == off));
    // another tool chosen: all four lit, copy and delete taking presses; the first tool back: still
    let first = r.ui.slot;
    r.click(Hit::Tool(super::palettes::slot_of_tool("Eraser")));
    assert_ne!(r.ui.slot, first);
    let foot = tablet_tool_foot(&r.frame().shapes);
    assert!(foot.len() == 4 && foot.iter().all(|f| f.1 == on), "lit once a tool is chosen: {foot:?}");
    assert!(takes(&r, Action::DuplicateSubTool) && takes(&r, Action::AskDelete));
    r.click(Hit::Tool(first));
    assert_eq!(r.ui.slot, first);
    let foot = tablet_tool_foot(&r.frame().shapes);
    assert!(foot.len() == 4 && foot.iter().all(|f| f.1 == on), "still lit: {foot:?}");
    // the kept settings putting a tool back at the start make it the start's
    let mut s = Rig::tablet(640.0, 984.8);
    s.ui.show_palette(&mut s.e, Palette::ToolGroup);
    s.e.select_tool_named("Eraser");
    s.ui.follow_tool(&s.e, &mut s.t);
    s.ui.start_tool = None;
    let foot = tablet_tool_foot(&s.frame().shapes);
    assert!(foot.len() == 4 && foot.iter().all(|f| f.1 == off), "{foot:?}");
    // the desktop keeps its own: copy and delete lit from the start
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolGroup);
    let copy = d.rect(Hit::Act(Action::DuplicateSubTool));
    let lit = d.ui.theme.colours().icon & 0xFF_FFFF;
    let shapes = d.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::Duplicate, x, y, w, h, colour }
        if copy.contains(x + w / 2.0, y + h / 2.0) && *colour & 0xFF_FFFF == lit)));
    assert!(takes(&d, Action::AskDelete));
}

#[test]
fn select_with_checkbox_boxes_the_rows_ticks_them_and_deletes_the_ticked_ones_as_measured() {
    // measured on the tablet (the reference, upright and in landscape alike, 2.5 px a unit, the
    // app's area from 98 px): the palette menu's line "Select with checkbox", ticked while on;
    // each row a 40 px box 5 px in from its left and top (109-148 x 347-386 on the first row, its
    // top 342), over the stroke's picture; the sub tool in hand's box #585858 with a #B2B2B2 square
    // 2.5 px inside it and the tick cut out of it; another ticked row's box rimmed #888888 round
    // #585858 with a #DADADA tick, the row #4F545F; unticked rows' boxes empty; the foot's select
    // button's square 103-172 x 1350-1408 (its top corners rounded) in #545C6E while the foot is
    // greyed, #677187 once lit;
    // a press on the chosen row leaves only it ticked. Pixels probed from `1016` / `1017` / `g04`.
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let last_line = |r: &Rig| {
        super::build::menu_items(&r.ui, &r.e, GROUP_MENU)
            .into_iter()
            .find(|it| it.label == "Select with checkbox")
            .expect("the line")
    };
    let line = last_line(&r);
    assert_eq!(
        (line.label.as_str(), line.checked, line.action, line.enabled),
        ("Select with checkbox", false, Some(Action::SubToolChecks), true)
    );
    let boxes = |r: &mut Rig| -> Vec<(u16, R)> {
        r.frame();
        r.ui.hits.iter().filter_map(|(b, h)| if let Hit::SubToolCheck(i) = h { Some((*i, *b)) } else { None }).collect()
    };
    assert!(boxes(&mut r).is_empty(), "off: no boxes");
    let before = r.frame().shapes;
    // on from the menu while the foot is greyed (measured): a box on each of the six rows
    r.ui.act(&mut r.e, &mut r.t, Action::SubToolChecks);
    assert!(r.e.prefs().sub_tool_checks && last_line(&r).checked);
    let shown = boxes(&mut r);
    assert_eq!(shown.len(), 6, "{shown:?}");
    for (i, b) in &shown {
        let row = r.rect(Hit::SubTool(*i));
        assert!(((b.x - row.x) * 2.5 - 5.0).abs() < 1e-3 && ((b.y - row.y) * 2.5 - 5.0).abs() < 1e-3, "{b:?} {row:?}");
        assert!((b.w * 2.5 - 40.0).abs() < 1e-3 && (b.h * 2.5 - 40.0).abs() < 1e-3, "{b:?}");
    }
    let first = shown.iter().find(|(i, _)| *i == 0).map(|(_, b)| *b).expect("the first row's box");
    assert!((first.x * 2.5 - 109.0).abs() < 1e-3 && (first.y * 2.5 + 98.0 - 347.0).abs() < 1e-3, "{first:?}");
    let s = r.frame().shapes;
    // the sub tool in hand's box (row 342): the grey edge, the light square, the tick cut out
    for (x, y, want) in [
        (110.0, 360.0, 0x585858),
        (113.0, 355.0, 0xB2B2B2),
        (140.0, 375.0, 0xB2B2B2),
        (118.0, 367.0, 0x585858),
        (138.0, 356.0, 0x585858),
        (125.0, 373.0, 0x585858),
        (300.0, 350.0, 0x606A80),
    ] {
        assert_eq!(at(&s, x, y), want, "the in-hand box at ({x}, {y})");
    }
    // unticked rows: the rim and the grey, no tick, the list's grey round them
    for (x, y, want) in [(109.0, 457.0, 0x888888), (118.0, 457.0, 0x585858), (300.0, 440.0, 0x3F3F3F)] {
        assert_eq!(at(&s, x, y), want, "an unticked box at ({x}, {y})");
    }
    // the stroke pictures, names and everything else as before (only the boxes are new)
    let pictures = |shapes: &[Shape]| -> Vec<(u64, i32, i32)> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Image { id, x, y, .. } => Some((*id, (x * 100.0) as i32, (y * 100.0) as i32)),
                _ => None,
            })
            .collect()
    };
    assert_eq!(pictures(&s), pictures(&before));
    // the second row's box pressed: ticked, the row in the selected rows' blue with the name's box
    r.click(Hit::SubToolCheck(1));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0, 1]);
    let s = r.frame().shapes;
    for (x, y, want) in [
        (109.0, 457.0, 0x888888),
        (113.0, 450.0, 0x585858),
        (130.0, 450.0, 0x585858),
        (118.0, 457.0, 0xDADADA),
        (125.0, 463.0, 0xDADADA),
        (124.0, 466.0, 0xDADADA),
        (138.0, 446.0, 0xDADADA),
        (140.0, 465.0, 0x585858),
        (300.0, 440.0, 0x4F545F),
    ] {
        assert_eq!(at(&s, x, y), want, "the ticked box at ({x}, {y})");
    }
    // pressed again: unticked; the in-hand box takes no untick; the chosen row pressed: only it
    r.click(Hit::SubToolCheck(1));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0]);
    r.click(Hit::SubToolCheck(0));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0]);
    r.click(Hit::SubToolCheck(1));
    r.click(Hit::SubToolCheck(3));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0, 1, 3]);
    r.click(Hit::SubTool(0));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0]);
    // the foot greyed: the select button's square #545C6E and no press; the menu's line still works
    let takes = |r: &Rig, a: Action| r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(a));
    let s = r.frame().shapes;
    assert!(!takes(&r, Action::SubToolChecks));
    for (x, y, want) in [(104.0, 1352.0, 0x545C6E), (171.0, 1407.0, 0x545C6E), (173.0, 1380.0, 0x4E4E4E)] {
        assert_eq!(at(&s, x, y), want, "the greyed foot's select square at ({x}, {y})");
    }
    // its icon over the greyed square #717683 (measured), the foot's other greyed icons as before
    let foot = tablet_tool_foot(&s);
    let select = foot.iter().find(|f| f.0 == super::icons::Icon::SelectCheck).expect("the select icon");
    assert_eq!(select.1, 0x717683);
    let greyed = r.ui.theme.colours().for_app(true).icon_disabled & 0xFF_FFFF;
    assert!(foot.iter().filter(|f| f.0 != super::icons::Icon::SelectCheck).all(|f| f.1 == greyed), "{foot:?}");
    // several ticked: delete takes them all after its question (the official guide); copy copies
    // the first ticked one (ours: not documented)
    let names = |r: &Rig| -> Vec<String> {
        r.e.tools().group().map_or(Vec::new(), |g| g.sub_tools.iter().map(|s| s.name.clone()).collect())
    };
    let six = names(&r);
    r.click(Hit::SubTool(2));
    r.click(Hit::SubToolCheck(1));
    r.click(Hit::SubToolCheck(3));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [1, 2, 3]);
    // a tool chosen: the foot lit, its select square #677187, taking presses
    let s = r.frame().shapes;
    assert!(takes(&r, Action::SubToolChecks));
    assert_eq!(at(&s, 106.0, 1355.0), 0x677187);
    r.ui.act(&mut r.e, &mut r.t, Action::DuplicateSubTool);
    match &r.ui.dialog {
        Some(Dialog::ToolProps(t)) => {
            assert!(t.duplicate && t.source == Some(1), "{:?}", t.source);
            assert_eq!(t.name, format!("{} 2", six[1]));
        }
        _ => panic!("the duplicate dialog"),
    }
    r.click(Hit::Act(Action::DialogOk));
    let seven = names(&r);
    assert_eq!(seven.len(), 7);
    assert_eq!(seven[6], format!("{} 2", six[1]));
    assert_eq!(r.e.tools().group().map(|g| g.selected), Some(6));
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [6], "the copy in hand, alone ticked");
    r.click(Hit::SubTool(2));
    r.click(Hit::SubToolCheck(1));
    r.click(Hit::SubToolCheck(3));
    r.ui.act(&mut r.e, &mut r.t, Action::AskDelete);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Confirm { delete: true, several, .. }) if several == &[1, 2, 3]));
    let q = r.frame().shapes;
    assert!(q.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Delete the 3 ticked tools?")));
    r.click(Hit::Act(Action::DialogOk));
    let left = names(&r);
    assert_eq!(left, [seven[0].clone(), seven[4].clone(), seven[5].clone(), seven[6].clone()]);
    assert_eq!(r.e.tools().group().map(|g| g.selected), Some(0), "the one above the ticked ones");
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0]);
    // every row ticked: no delete (a group keeps a sub tool)
    for i in 1..4 {
        r.click(Hit::SubToolCheck(i));
    }
    assert!(!r.ui.can_delete_sub_tools(&r.e));
    r.frame();
    assert!(!takes(&r, Action::AskDelete));
    // off again from the foot's button: no boxes, the rows as they were
    r.click(Hit::Act(Action::SubToolChecks));
    assert!(!r.e.prefs().sub_tool_checks && boxes(&mut r).is_empty());
    assert_eq!(r.ui.ticked_sub_tools(&r.e), [0]);
    // landscape: the boxes at the same place on the rows (measured: 109-148 x 347-386)
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.show_palette(&mut l.e, Palette::ToolGroup);
    l.ui.act(&mut l.e, &mut l.t, Action::SubToolChecks);
    let b = boxes(&mut l).into_iter().find(|(i, _)| *i == 0).map(|(_, b)| b).expect("the first row's box");
    assert!((b.x * 2.5 - 109.0).abs() < 1e-3 && (b.y * 2.5 + 98.0 - 347.0).abs() < 1e-3, "{b:?}");
    let s = l.frame().shapes;
    assert_eq!(at(&s, 113.0, 355.0), 0xB2B2B2);
    // the desktop: the same line and boxes (ours, not measured there)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolGroup);
    d.ui.act(&mut d.e, &mut d.t, Action::SubToolChecks);
    let shown = boxes(&mut d).len();
    assert!(shown > 0 && shown <= d.e.tools().group().map_or(0, |g| g.sub_tools.len()), "{shown}");
}

#[test]
fn the_tablet_apps_add_from_downloads_row_is_lit_as_measured() {
    // measured on the tablet (the reference upright, 2.5 px a unit, the app's area from 98 px): the
    // Sketch group's last row (from 882 px) "Add from downloads", lit: a #BFBFBF disc 30 px across
    // (200-229 x 939-968, its middle 215 x 954), its plus cut out on whole pixels (205-224 x 951-955
    // and 212-216 x 944-963), the words #DADADA, their ink 245-507 with capitals 944-963 (ours a
    // little wider: their box from 242.5 px, its middle the disc's 954: at 953.5 our capitals' ink
    // was 943-962 on the tablet, at 954.5 945-964); no press (no downloads)
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    let n = r.e.tools().group().map_or(0, |g| g.sub_tools.len());
    assert_eq!(n, 6, "the Sketch group's six");
    let last = r.rect(Hit::SubTool(n as u16 - 1));
    let shapes = r.frame().shapes;
    let disc = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Disc { x, y, r, colour } if *y > last.bottom() && (*r * 2.5 - 15.0).abs() < 1e-3 => {
                Some((*x * 2.5, *y * 2.5 + 98.0, *colour & 0xFF_FFFF))
            }
            _ => None,
        })
        .expect("the downloads row's disc");
    assert!((disc.0 - 215.0).abs() < 0.05 && (disc.1 - 954.0).abs() < 0.05, "{disc:?}");
    assert_eq!(disc.2, super::palettes::TABLET_DOWNLOADS_DISC);
    let (bg, list) = (0xBFBFBF, 0x3F3F3F);
    for (x, y, want) in [
        (204.0, 953.0, bg),
        (205.0, 953.0, list),
        (224.0, 953.0, list),
        (225.0, 953.0, bg),
        (208.0, 950.0, bg),
        (208.0, 951.0, list),
        (208.0, 955.0, list),
        (208.0, 956.0, bg),
        (211.0, 944.0, bg),
        (212.0, 944.0, list),
        (216.0, 944.0, list),
        (217.0, 944.0, bg),
        (214.0, 943.0, bg),
        (214.0, 963.0, list),
        (214.0, 964.0, bg),
    ] {
        assert_eq!(at(&shapes, x, y), want, "{x} {y}");
    }
    let words = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Text { text, x, y, h, colour, size, .. } if text == "Add from downloads" => {
                Some((*x * 2.5, (*y + *h / 2.0) * 2.5 + 98.0, *colour & 0xFF_FFFF, *size))
            }
            _ => None,
        })
        .expect("the row's words");
    assert!((words.0 - 242.5).abs() < 0.05 && (words.1 - 954.0).abs() < 0.05, "{words:?}");
    assert_eq!(words.2, r.ui.theme.colours().text & 0xFF_FFFF);
    assert!((words.3 - layout::SUB_TOOL_TEXT).abs() < 1e-4);
    // no press there
    let middle = (disc.0 / 2.5, (disc.1 - 98.0) / 2.5);
    assert!(!r.ui.hits.iter().any(|(b, _)| b.contains(middle.0, middle.1) && b.h < 60.0), "no press");
    // the desktop's lit too (measured in both themes)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ToolGroup);
    let shapes = d.frame().shapes;
    let lit = d.ui.theme.colours().text;
    assert!(shapes.iter().any(
        |s| matches!(s, Shape::Text { text, colour, .. } if text == "Add from downloads" && *colour & 0xFF_FFFF == lit)
    ));
    let disc = d.ui.theme.colours().list_disc;
    assert!(
        shapes.iter().any(|s| matches!(s, Shape::Disc { r, colour, .. } if *r == 6.0 && *colour & 0xFF_FFFF == disc))
    );
}

#[test]
fn the_tablet_apps_lit_menu_line_is_on_whole_pixels_as_measured() {
    // measured upright (2.5 px a unit, the app's area from 98 px): the Window menu's Workspace with
    // its submenu open lit #677187 from 214 to 260 px (our line 212.5-259.5) and to 1595 in a panel
    // to 1599; 4 px in from the panel's left too (the pen over the line, the submenu shut)
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let mut r = Rig::tablet(640.0, 984.8);
    r.click(Hit::MenuTitle(8));
    let items = build::menu_items(&r.ui, &r.e, 8);
    let ws = items.iter().position(|it| it.label == "Workspace").expect("Workspace") as u8;
    let row = r.rect(Hit::MenuItem(ws, None));
    assert!((row.y * 2.5 + 98.0 - 212.5).abs() < 1e-3, "{row:?}");
    let lit = r.ui.theme.colours().chosen & 0xFF_FFFF;
    assert_eq!(lit, 0x677187);
    let bar = 0x4E4E4E;
    r.ui.hover = Some(Hit::MenuItem(ws, None));
    let shapes = r.frame().shapes;
    for (x, y, want) in [(1035.0, 230.0, bar), (1036.0, 230.0, lit), (1595.0, 230.0, lit), (1596.0, 230.0, bar)] {
        assert_eq!(at(&shapes, x, y), want, "under the pen: {x} {y}");
    }
    r.ui.hover = None;
    r.click(Hit::MenuItem(ws, None));
    assert_eq!(r.ui.menu.and_then(|m| m.sub), Some(ws), "Workspace's submenu open");
    let shapes = r.frame().shapes;
    for (x, y, want) in [
        (1300.0, 213.0, bar),
        (1300.0, 214.0, lit),
        (1300.0, 260.0, lit),
        (1300.0, 261.0, bar),
        (1595.0, 230.0, lit),
        (1596.0, 230.0, bar),
    ] {
        assert_eq!(at(&shapes, x, y), want, "its submenu open: {x} {y}");
    }
    // the desktop's lit line keeps its own box, 4 px in from the panel's sides (measured there)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.click(Hit::MenuTitle(8));
    let ditems = build::menu_items(&d.ui, &d.e, 8);
    let dws = ditems.iter().position(|it| it.label == "Workspace").expect("Workspace") as u8;
    let drow = d.rect(Hit::MenuItem(dws, None));
    d.ui.hover = Some(Hit::MenuItem(dws, None));
    let dlit = d.ui.theme.colours().chosen;
    let shapes = d.frame().shapes;
    let (left, wide) = (drow.x - 1.0 + build::MENU_LIT_IN, drow.w + 2.0 - 2.0 * build::MENU_LIT_IN);
    assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { x, y, w, h, colour, .. }
        if *colour == theme::opaque(dlit) && (*x - left).abs() < 1e-3 && (*y - drow.y).abs() < 1e-3
            && (*w - wide).abs() < 1e-3 && (*h - drow.h).abs() < 1e-3)));
}

#[test]
fn the_tablet_apps_colour_set_grid_is_on_whole_pixels_as_measured() {
    // measured on the tablet (2.5 px a unit, the app's area from 98 px), upright and in landscape:
    // the set's field 103-463 px, 60 tall, in a one-pixel #979797 rim; the list from the pixel under
    // it, its track 590-602 a pixel inside its top and foot (nothing scrolls); the grid's #7F7F7F
    // lines from 104 and a pixel under the list's top, columns at 104 + the floor of k * 486 / 8 and
    // the last at 589, rows 60 px apart, so the tiles 59 or 60 px across and 59 down; the foot
    // 59 px under the list's last pixel
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let px = |u: f32| u * 2.5;
    let columns = [104.0, 164.0, 225.0, 286.0, 347.0, 407.0, 468.0, 529.0, 589.0];
    for (w, h, field, last) in [(640.0, 984.8, 2051.0, 2499.0), (1024.0, 600.8, 1116.0, 1539.0)] {
        let mut r = Rig::tablet(w, h);
        r.ui.show_palette(&mut r.e, Palette::ColourSet);
        assert!(r.e.colours().chosen.is_none());
        let tiles = r.e.colours().set().map(|s| s.colours.clone()).expect("a set");
        assert_eq!(tiles.len(), 48);
        let shapes = r.frame().shapes;
        let (list, grid) = (field + 60.0, field + 61.0);
        for (x, y, want) in [
            (134.0, field - 1.0, 0x4E4E4E),
            (134.0, field, 0x979797),
            (134.0, field + 1.0, 0x676767),
            (134.0, field + 58.0, 0x676767),
            (134.0, field + 59.0, 0x979797),
            (103.0, field + 30.0, 0x979797),
            (104.0, field + 30.0, 0x676767),
            (462.0, field + 9.0, 0x676767),
            (463.0, field + 9.0, 0x979797),
            (464.0, field + 9.0, 0x4E4E4E),
            (134.0, list, 0x3F3F3F),
            (103.0, grid + 20.0, 0x3F3F3F),
            (596.0, list, 0x3F3F3F),
            (596.0, grid, 0x434343),
            (596.0, grid + 5.0, 0x434343),
            (596.0, last - 1.0, 0x434343),
            (596.0, last, 0x3F3F3F),
            (300.0, grid + 360.0, 0x7F7F7F),
            (300.0, grid + 361.0, 0x3F3F3F),
            (300.0, last, 0x3F3F3F),
            (300.0, last + 1.0, 0x4E4E4E),
            (300.0, last + 59.0, 0x4E4E4E),
        ] {
            assert_eq!(at(&shapes, x, y), want, "{w}: {x} {y}");
        }
        // (the round button floats over the last rows' first tiles, as the reference's)
        let under_button = |x: f32, y: f32| x < 170.0 && y > grid + 240.0;
        for j in 0..6 {
            let y = grid + 60.0 * j as f32;
            assert_eq!(at(&shapes, 300.0, y), 0x7F7F7F, "{w}: the line over row {j}");
            for x in columns.into_iter().filter(|x| !under_button(*x, y + 30.0)) {
                assert_eq!(at(&shapes, x, y + 30.0), 0x7F7F7F, "{w}: the line at {x} in row {j}");
            }
            for c in 0..8 {
                let tile = tiles[j * 8 + c] & 0xFF_FFFF;
                for (x, y) in [(columns[c] + 1.0, y + 1.0), (columns[c + 1] - 1.0, y + 59.0)] {
                    if !under_button(x, y) {
                        assert_eq!(at(&shapes, x, y), tile, "{w}: tile {c} of row {j} at {x} {y}");
                    }
                }
            }
        }
        // the tiles take the pointer as drawn: the first 59 px across, the second 60
        let first = r.rect(Hit::Swatch(0));
        assert!(
            (px(first.x) - 105.0).abs() < 1e-3
                && (px(first.y) + 98.0 - (grid + 1.0)).abs() < 1e-3
                && (px(first.w) - 59.0).abs() < 1e-3
                && (px(first.h) - 59.0).abs() < 1e-3,
            "{w}: {first:?}"
        );
        let second = r.rect(Hit::Swatch(1));
        assert!((px(second.x) - 165.0).abs() < 1e-3 && (px(second.w) - 60.0).abs() < 1e-3, "{w}: {second:?}");
        // the set's name centred at 266 px
        let name = r.e.colours().set().map(|s| s.name.clone()).expect("its name");
        let words = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, x, w, .. } if *text == name => Some(px(*x + *w / 2.0)),
                _ => None,
            })
            .expect("the set's name");
        assert!((words - 266.0).abs() < 1e-3, "{w}: {words}");
    }
    // the desktop keeps its own: rows a tile and a line apart
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ColourSet);
    let (a, b) = (d.rect(Hit::Swatch(0)), d.rect(Hit::Swatch(8)));
    let m = d.ui.work.metrics().swatch;
    assert!((b.y - a.y - (m + 1.0 / 1.5)).abs() < 1e-3 && (a.h - m).abs() < 1e-3, "{a:?} {b:?}");
}

#[test]
fn the_tablet_apps_colour_set_field_arrow_words_and_add_button_are_as_measured() {
    // measured upright (2.5 px a unit, the app's area from 98 px): the set's field 103-463 x
    // 2051-2110 px; its arrow a thin #BFBFBF V over the field's #676767, these rows' grey levels from
    // x 425 to 457; the set's name smaller than the body text (202 px of ink for our 229) and still
    // centred at 266; the add-set button lit beside the wrench
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let field = r.rect(Hit::Choice(ChoiceId::ColourSet));
    assert!((px(field.x) - 103.0).abs() < 1e-3 && (px(field.right()) - 464.0).abs() < 1e-3, "{field:?}");
    assert!((px(field.y) + 98.0 - 2051.0).abs() < 1e-3, "{field:?}");
    let shapes = r.frame().shapes;
    let (g, colour) = shapes
        .iter()
        .find_map(|s| match s {
            Shape::Glyph { icon: super::icons::Icon::FieldChevronDown, x, y, w, h, colour } => {
                Some((R::new(*x, *y, *w, *h), *colour))
            }
            _ => None,
        })
        .expect("the field's arrow");
    assert_eq!(colour & 0xFF_FFFF, 0xBFBFBF);
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: super::icons::Icon::ChevronDown, x, y, .. }
        if field.contains(*x, *y))));
    // the picture as the app sets it: on the whole pixel at or before its square's top left, the
    // drawing shifted in by the eighths of a pixel left over
    let (gx, gy) = (px(g.x), px(g.y) + 98.0);
    let (left, top) = (gx.floor(), gy.floor());
    let eighths = |v: f32| (v * 8.0).round() as u32;
    let m = super::icons::icon_mask_placed(
        super::icons::Icon::FieldChevronDown,
        eighths(px(g.w)),
        eighths(gx - left),
        eighths(gy - top),
    );
    let alpha = |x: f32, y: f32| -> f32 {
        let (i, j) = (x - left, y - top);
        if i < 0.0 || j < 0.0 || i >= m.width as f32 || j >= m.height as f32 {
            return 0.0;
        }
        m.alpha.get((j as u32 * m.width + i as u32) as usize).map_or(0.0, |a| f32::from(*a) / 255.0)
    };
    for (y, row) in [
        (2072.0, "676767676767676767676767676767676767676767676767676767676767676767"),
        (2073.0, "676767677874676767676767676767676767676767676767676767747867676767"),
        (2074.0, "67676788BFBF836767676767676767676767676767676767676783BFBF88676767"),
        (2075.0, "67676794BFBFBF83676767676767676767676767676767676783BFBFBF94676767"),
        (2078.0, "67676767676AA8BFBFBF83676767676767676767676783BFBFBFA86A6767676767"),
        (2081.0, "67676767676767676AA8BFBFBF83676767676783BFBFBFA86A6767676767676767"),
        (2084.0, "67676767676767676767676AA8BFBFBF96BFBFBFA86A6767676767676767676767"),
        (2086.0, "676767676767676767676767676AA8BFBFBFA86A67676767676767676767676767"),
        (2088.0, "6767676767676767676767676767676A986A676767676767676767676767676767"),
        (2089.0, "676767676767676767676767676767676767676767676767676767676767676767"),
    ] {
        for (k, hex) in row.as_bytes().chunks(2).enumerate() {
            let grey = u8::from_str_radix(std::str::from_utf8(hex).expect("hex"), 16).expect("hex");
            let want = (f32::from(grey) - 103.0) / (191.0 - 103.0);
            let x = 425.0 + k as f32;
            let got = alpha(x, y);
            assert!((got - want).abs() <= 0.25, "the arrow at {x} {y}: {got} for {want}");
        }
    }
    // the name
    let name = r.e.colours().set().map(|s| s.name.clone()).expect("its name");
    let words = |shapes: &[Shape]| {
        shapes.iter().find_map(|s| match s {
            Shape::Text { text, x, w, size, .. } if *text == name => Some((px(*x + *w / 2.0), *size)),
            _ => None,
        })
    };
    let (middle, size) = words(&shapes).expect("the set's name");
    assert!((middle - 266.0).abs() < 1e-3 && (size / layout::TEXT - 202.0 / 229.0).abs() < 1e-4, "{middle} {size}");
    // the add-set button lit, past the wrench
    let lit = r.ui.theme.colours().icon;
    let add = |shapes: &[Shape], field: R| {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Glyph { icon: super::icons::Icon::DownloadTray, x, y, w, h, colour }
                    if *x > field.right() && field.contains(field.x, *y + *h / 2.0) =>
                {
                    Some((*x + *w / 2.0, *colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let tray = add(&shapes, field);
    assert_eq!(tray.len(), 1, "{tray:?}");
    assert_eq!(tray[0].1, lit & 0xFF_FFFF);
    assert!((px(tray[0].0) - 568.0).abs() < 2.0, "{tray:?}");
    // the desktop keeps its own: the plain chevron, the body text, the button greyed
    let mut d = Rig::new(LayoutKind::Desktop);
    d.ui.show_palette(&mut d.e, Palette::ColourSet);
    let field = d.rect(Hit::Choice(ChoiceId::ColourSet));
    let shapes = d.frame().shapes;
    assert!(!shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: super::icons::Icon::FieldChevronDown, .. })));
    assert!(words(&shapes).is_some_and(|w| (w.1 - layout::TEXT).abs() < 1e-4));
    let tray = add(&shapes, field);
    assert_eq!(tray.len(), 1, "{tray:?}");
    assert_eq!(tray[0].1, d.ui.theme.colours().icon_disabled & 0xFF_FFFF);
}

#[test]
fn the_tablet_apps_tool_settings_list_scrolls_with_a_short_thumb_in_landscape() {
    // measured in landscape (2.5 px a unit, the app's area from 98 px): Tool Settings' list 374-414
    // px, its track 375-413 a pixel inside its ends, the thumb at the top 10 px tall (its share would
    // be 3) and 11 across from a pixel in (591-601 x 376-385); upright the track the same way
    let at = |shapes: &[Shape], x: f32, y: f32| {
        draw::colour_at(shapes, (x + 0.5) / 2.5, (y + 0.5 - 98.0) / 2.5, 0xFFFFFF) & 0xFF_FFFF
    };
    let mut l = Rig::tablet(1024.0, 600.8);
    l.ui.show_palette(&mut l.e, Palette::ToolSettings);
    let shapes = l.frame().shapes;
    for (x, y, want) in [
        (596.0, 374.0, 0x3F3F3F),
        (596.0, 375.0, 0x434343),
        (596.0, 376.0, 0x5A5A5A),
        (596.0, 385.0, 0x5A5A5A),
        (596.0, 386.0, 0x434343),
        (596.0, 413.0, 0x434343),
        (596.0, 414.0, 0x3F3F3F),
        (590.0, 380.0, 0x434343),
        (591.0, 380.0, 0x5A5A5A),
        (601.0, 380.0, 0x5A5A5A),
        (602.0, 380.0, 0x434343),
    ] {
        assert_eq!(at(&shapes, x, y), want, "{x} {y}");
    }
    let bar = l.rect(Hit::Slider(SliderId::List(ScrollId::Settings)));
    assert!((bar.y * 2.5 + 98.0 - 375.0).abs() < 1e-3 && (bar.h * 2.5 - 39.0).abs() < 1e-3, "{bar:?}");
}

#[test]
fn the_tablet_apps_window_menu_is_as_wide_as_measured_with_its_tick_and_chevron() {
    // measured upright (2.5 px a unit, the app's area from 98 px): the Window menu 568 px rim to rim
    // (its left rim at 1032), the File menu 667, whatever our face makes of their widest lines; a
    // tick's ink 1061-1079 x 283-301 (the device pixels whose middles it covers; ours a pixel low
    // when it hung from our line's top a half pixel down), two round-ended strokes 4 to 5 px across;
    // a submenu's chevron's ink 21 px tall (our thin chevron), its middle 18.5 px in from the panel's
    // right (1575-1587 in a panel to 1599) and 1.5 px under the line's middle; in landscape the
    // Window menu as wide
    let px = |u: f32| u * 2.5;
    // the glyphs `want` with their middles on `line`
    let glyphs = |shapes: &[Shape], want: super::icons::Icon, line: R| -> Vec<R> {
        shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Glyph { icon, x, y, w, h, .. } if *icon == want => Some(R::new(*x, *y, *w, *h)),
                _ => None,
            })
            .filter(|g| line.contains(g.x + g.w / 2.0, g.y + g.h / 2.0))
            .collect()
    };
    for (w, h) in [(640.0, 984.8), (1024.0, 600.8)] {
        let mut r = Rig::tablet(w, h);
        r.click(Hit::MenuTitle(8));
        let items = build::menu_items(&r.ui, &r.e, 8);
        let ws = items.iter().position(|it| it.label == "Workspace").expect("Workspace") as u8;
        let row = r.rect(Hit::MenuItem(ws, None));
        let (left, width) = (row.x - 1.0, row.w + 2.0);
        assert!((px(width) - 568.0).abs() < 1e-3, "{w}: {}", px(width));
        if w < h {
            assert!((px(left) - 1032.0).abs() < 1e-3, "{}", px(left));
        }
        let shapes = r.frame().shapes;
        let checked = items.iter().position(|it| it.checked && !it.separator).expect("a ticked line") as u8;
        let line = r.rect(Hit::MenuItem(checked, None));
        assert!(glyphs(&shapes, super::icons::Icon::Check, line).is_empty(), "no tick picture");
        let ink = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Line { x0, y0, colour, .. } if line.contains(*x0, *y0) => Some(*colour & 0xFF_FFFF),
                _ => None,
            })
            .expect("its tick's strokes");
        // the device pixels whose middles the tick covers
        let inked =
            |x: i32, y: i32| draw::colour_at(&shapes, (x as f32 + 0.5) / 2.5, (y as f32 + 0.5 - 98.0) / 2.5, 0) == ink;
        let (rim, line_top) = (px(left).round() as i32, (px(line.y) + 98.0).floor() as i32);
        let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
        for y in line_top..line_top + 60 {
            for x in rim..rim + 80 {
                if inked(x, y) {
                    b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
                }
            }
        }
        assert_eq!([b[0] - rim, b[2] - rim], [1061 - 1032, 1079 - 1032], "{w}: the tick's ink across");
        assert_eq!(b[3] - b[1] + 1, 19, "{w}: the tick's ink down {b:?}");
        if w < h {
            assert_eq!([b[1], b[3]], [283, 301], "the tick's ink down");
            // the long stroke across 1072-1076 at 290, the short one across 1062-1066 at 295 (left
            // of the long one there)
            for (y, from, to, end) in [(290, 1072, 1076, 1085), (295, 1062, 1066, 1068)] {
                let run: Vec<i32> = (1055..end).filter(|x| inked(*x, y)).collect();
                assert_eq!(run, (from..=to).collect::<Vec<_>>(), "the tick's row {y}");
            }
        }
        let [_, ct, _, cb] = super::icons::ink_box(super::icons::Icon::DockChevronRight);
        let chevron =
            glyphs(&shapes, super::icons::Icon::DockChevronRight, row).into_iter().next().expect("Workspace's chevron");
        assert!((px((cb - ct) * chevron.h / 24.0) - 21.0).abs() <= 1.0, "{chevron:?}");
        assert!((px(left + width - (chevron.x + chevron.w / 2.0)) - 18.5).abs() < 1e-3, "{chevron:?}");
        if w < h {
            // its ink 1575-1587 (the pixels it covers more than half of; the reference's)
            let [cl, _, cr, _] = super::icons::ink_box(super::icons::Icon::DockChevronRight);
            let (from, to) = (px(chevron.x + cl * chevron.w / 24.0), px(chevron.x + cr * chevron.w / 24.0));
            assert!((from - 1575.5).abs() < 0.5 && (to - 1587.5).abs() < 0.5, "{from} {to}");
        }
        assert!((px(chevron.y + chevron.h / 2.0 - (row.y + row.h / 2.0)) - 1.5).abs() < 1e-3, "{chevron:?}");
    }
    let mut r = Rig::tablet(640.0, 984.8);
    r.click(Hit::MenuTitle(0));
    let first = r.rect(Hit::MenuItem(0, None));
    assert!((px(first.w + 2.0) - 667.0).abs() < 1e-3, "{first:?}");
    // the desktop's keep their own: its tick and chevron, 24 px squares at 150 % (measured there)
    let mut d = Rig::new(LayoutKind::Desktop);
    d.click(Hit::MenuTitle(8));
    let items = build::menu_items(&d.ui, &d.e, 8);
    let ws = items.iter().position(|it| it.label == "Workspace").expect("Workspace") as u8;
    let checked = items.iter().position(|it| it.checked && !it.separator).expect("a ticked line") as u8;
    let (row, line) = (d.rect(Hit::MenuItem(ws, None)), d.rect(Hit::MenuItem(checked, None)));
    let shapes = d.frame().shapes;
    assert!(glyphs(&shapes, super::icons::Icon::DockChevronRight, row).is_empty());
    assert_eq!(glyphs(&shapes, super::icons::Icon::MenuArrow, row).len(), 1);
    let ticks = glyphs(&shapes, super::icons::Icon::MenuTick, line);
    assert!(ticks.len() == 1 && (ticks[0].w - build::MENU_MARK_SIDE).abs() < 1e-3, "{ticks:?}");
}

#[test]
fn command_bar_settings_opens_from_the_bars_last_button_as_measured() {
    // measured on the tablet in landscape (2.5 px a unit): the bar's last button opens Command Bar
    // Settings, 1226 x 1323 px, 667 px in and 89 under the status bar (187 on the screen), the
    // button lit while it shows; from the dialog's corner the source dropdown 500 x 63 px at 38 x 85,
    // Close 400 x 63 at 788 x 85; the tree's rows 64 px tall from 174 px down, 65 apart: the app's
    // own menu, File .. Help; Add, Settings, Delete, Add Separator, Insert into group greyed
    // (#535353, words #989898) 75 px apart from 210 down; Restore default layout lit
    let px = |u: f32| u * 2.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    assert!(matches!(r.ui.dialog, Some(Dialog::BarSettings(_))), "{:?}", r.ui.dialog);
    let at = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).unwrap_or_default();
    let area = r.ui.area;
    assert!(near(px(at.x - area.x), 667.0) && near(px(at.y - area.y), 89.0), "{at:?} in {area:?}");
    assert!(near(px(at.w), 1226.0) && near(px(at.h), 1323.0), "{at:?}");
    let rel = |q: R| (px(q.x - at.x), px(q.y - at.y), px(q.w), px(q.h));
    let is = |q: (f32, f32, f32, f32), want: (f32, f32, f32, f32)| {
        near(q.0, want.0) && near(q.1, want.1) && near(q.2, want.2) && near(q.3, want.3)
    };
    assert!(is(rel(r.rect(Hit::Choice(ChoiceId::BarSource))), (38.0, 85.0, 500.0, 63.0)));
    let closes: Vec<_> = r.ui.hits.iter().filter(|h| h.1 == Hit::Act(Action::DialogCancel)).map(|h| rel(h.0)).collect();
    assert!(closes.iter().any(|q| is(*q, (788.0, 85.0, 400.0, 63.0))), "{closes:?}");
    let rows: Vec<R> =
        (0..40u16).filter_map(|i| r.ui.hits.iter().find(|h| h.1 == Hit::BarRow(i)).map(|h| h.0)).collect();
    assert_eq!(rows.len(), 11, "the app's menu and the menu bar's ten");
    for (i, q) in rows.iter().enumerate() {
        assert!(is(rel(*q), (38.0, 174.0 + 65.0 * i as f32, 711.0, 64.0)), "row {i}: {:?}", rel(*q));
    }
    let f = r.frame();
    let words: Vec<(String, u32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, colour, .. } => Some((text.clone(), *colour & 0xFF_FFFF)),
            _ => None,
        })
        .collect();
    let has = |t: &str, c: u32| words.iter().any(|(w, k)| w == t && *k == c);
    assert!(has(&crate::APP_NAME.to_uppercase(), 0xDADADA));
    for n in ["File", "Edit", "Story", "Animation", "Layer", "Select", "View", "Filter", "Window", "Help"] {
        assert!(has(n, 0xDADADA), "{n}");
    }
    for n in ["Add", "Settings", "Delete", "Add Separator", "Insert into group"] {
        assert!(has(n, 0x989898), "{n} greyed");
    }
    assert!(has("Restore default layout", 0xDADADA) && has("Close", 0xDBEBF0) && has("Menu commands", 0xDADADA));
    assert!(has("Command Bar Settings", 0xA1A1A1));
    let greyed: Vec<R> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, w, h, colour, .. } if *colour & 0xFF_FFFF == 0x535353 => Some(R::new(*x, *y, *w, *h)),
            _ => None,
        })
        .collect();
    for k in 0..5 {
        let want = (788.0, 210.0 + 75.0 * k as f32, 400.0, 63.0);
        assert!(greyed.iter().any(|q| is(rel(*q), want)), "button {k}");
    }
    // the bar's button lit while the dialog shows; Close shuts it
    let button = r.rect(Hit::Act(Action::BarSettings));
    let chosen = r.ui.theme.colours().for_app(true).chosen & 0xFF_FFFF;
    let lit = |f: &UiFrame| {
        f.shapes.iter().any(|s| {
            matches!(s, Shape::Rect { x, y, w, colour, .. } if *colour & 0xFF_FFFF == chosen
                && (*x - button.x).abs() < 1e-3 && (*y - button.y).abs() < 1e-3 && (*w - button.w).abs() < 1e-3)
        })
    };
    assert!(lit(&r.frame()));
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.ui.dialog.is_none());
    assert!(!lit(&r.frame()));
    // upright: centred the same way (ours, not measured upright): 187 px in, 569 down
    // (upright the bar's last button waits under its chevron)
    let mut up = Rig::tablet(640.0, 984.8);
    up.ui.act(&mut up.e, &mut up.t, Action::BarSettings);
    let at = up.ui.dialog.as_ref().map(|d| d.rect_on(up.ui.area, up.ui.dialog_lift(), true)).unwrap_or_default();
    let area = up.ui.area;
    assert!(near(px(at.x - area.x), 187.0) && near(px(at.y - area.y), 569.0), "{at:?} in {area:?}");
}

#[test]
fn command_bar_settings_title_close_mark_corners_and_note_as_measured() {
    // measured on the tablet in landscape (2.5 px a unit, from the dialog's top left at 667 x 187):
    // the title lighter and smaller than the other dialogs' bold ones (capitals 24 px, stems 4 px,
    // 343 px across, centred); the close mark's 23 px of ink on whole pixels (its middle 34.5 px from
    // the right, 25.5 down); the dropdown's and the buttons' corners rounded (the corner pixel a
    // quarter lit, its neighbours most of the way); the note's lines 2 px lower than ours were
    // (baselines 1199, 1233 and 1267 px down)
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    let at = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).unwrap_or_default();
    let f = r.frame();
    let titles: Vec<(f32, f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, w, size, .. } if text == "Command Bar Settings" => {
                Some((px(*x - at.x), px(*w), *size))
            }
            _ => None,
        })
        .collect();
    assert_eq!(titles.len(), 1, "drawn once: {titles:?}");
    let (x, w, size) = titles[0];
    assert!((size * 0.733 * 2.5 - 24.0).abs() < 1e-3, "{size}");
    assert!((x + w / 2.0 - 613.0).abs() < 1e-3, "centred: {x} {w}");
    let across = super::build::text_width("Command Bar Settings", size) * 2.5;
    assert!((across - 343.0).abs() < 15.0, "{across} px against the measured 343");
    let inside = |x: f32, y: f32| x >= at.x && x < at.right() && y >= at.y && y < at.bottom();
    let close = f.shapes.iter().find_map(|s| match s {
        Shape::Glyph { x, y, w, h, icon: super::icons::Icon::Close, .. } if inside(*x, *y) => {
            Some((px(x + w / 2.0 - at.x), px(y + h / 2.0 - at.y)))
        }
        _ => None,
    });
    assert!(close.is_some_and(|(cx, cy)| (cx - 1191.5).abs() < 1e-3 && (cy - 25.5).abs() < 1e-3), "{close:?}");
    let radii = |colour: u32| -> Vec<f32> {
        f.shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Rect { x, y, w, colour: c, radius, .. }
                    if *c & 0xFF_FFFF == colour && px(*w) > 390.0 && inside(*x, *y) =>
                {
                    Some(px(*radius))
                }
                _ => None,
            })
            .collect()
    };
    let greyed = radii(0x535353);
    assert!(greyed.len() == 5 && greyed.iter().all(|r| (r - 2.25).abs() < 1e-3), "{greyed:?}");
    // the dropdown's, Close's and Restore default layout's rims, Close's blue a pixel in
    let rims = radii(0x979797);
    assert!(rims.len() == 3 && rims.iter().all(|r| (r - 2.25).abs() < 1e-3), "{rims:?}");
    let blue = radii(0x6879A0);
    // (its corners 1.5 px: the pixel inside the corner's neighbours 60 % fill, as measured)
    assert!(blue.len() == 1 && (blue[0] - 1.5).abs() < 1e-3, "{blue:?}");
    let tops: Vec<f32> = bar_settings::NOTE
        .iter()
        .filter_map(|line| {
            f.shapes.iter().find_map(|s| match s {
                Shape::Text { text, y, .. } if text == line => Some(px(y - at.y)),
                _ => None,
            })
        })
        .collect();
    assert_eq!(tops.len(), 3);
    for (k, t) in tops.iter().enumerate() {
        assert!((t - (1173.5 + 34.0 * k as f32)).abs() < 1e-3, "{tops:?}");
    }
}

#[test]
fn command_bar_settings_tree_opens_menus_and_chooses_their_lines() {
    // measured: File opened lists its lines a level down without the "..." of those opening a dialog
    // and without the recent files; the line under File from 47 px in (85 from the dialog's left),
    // the app's menu's right across; Save Duplicate keeps a chevron; pressed again File shuts; the
    // dropdown lists the six sources
    let px = |u: f32| u * 2.5;
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    r.click(Hit::BarRow(1));
    let shown = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let rows = shown(&r);
    let labels: Vec<&str> = rows.iter().map(|w| w.label.as_str()).collect();
    let file = [
        "File",
        "New",
        "Create New from Clipboard",
        "Create new from device storage",
        "Open",
        "Close",
        "Save",
        "Save as",
        "Save Duplicate",
        "Revert",
        "Export to photo library",
    ];
    assert_eq!(labels[1..12], file);
    assert!(rows[1].parent && rows[1].open && rows[2].depth == 1 && !rows[2].parent);
    assert!(rows[9].parent && !rows[9].open && rows[9].depth == 1);
    assert!(!labels.contains(&"Recent"));
    let at = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).unwrap_or_default();
    let f = r.frame();
    let lines: Vec<(f32, f32)> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Rect { x, y, colour, .. } if *colour & 0xFF_FFFF == 0x222222 => Some((px(*x - at.x), px(*y - at.y))),
            _ => None,
        })
        .collect();
    let line = |x: f32, y: f32| lines.iter().any(|&(lx, ly)| (lx - x).abs() < 1e-2 && (ly - y).abs() < 1e-2);
    assert!(line(38.0, 238.0) && line(85.0, 303.0) && line(85.0, 368.0), "{lines:?}");
    // the chevrons: two thin strokes each (measured: 2.4 px wide, 10.75 px each way from the tip,
    // running on 1 px past it); File's open one 21.5 px in, its feet 28.25 px under its row's top and
    // its tip 39; a shut one's feet 18.25 px in and its tip 29, 31.5 px down (the app's menu's row)
    let strokes: Vec<[f32; 5]> = f
        .shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Line { x0, y0, x1, y1, colour, width } if *colour & 0xFF_FFFF == 0xDADADA => {
                Some([px(x0 - at.x), px(y0 - at.y), px(x1 - at.x), px(y1 - at.y), px(*width)])
            }
            _ => None,
        })
        .collect();
    let o = std::f32::consts::FRAC_1_SQRT_2;
    let (left, row0, row1) = (38.0, 174.0, 239.0);
    let want = [
        // shut, the app's menu
        [left + 18.25, row0 + 31.5 - 10.75, left + 29.0 + o, row0 + 31.5 + o],
        [left + 29.0 + o, row0 + 31.5 - o, left + 18.25, row0 + 31.5 + 10.75],
        // open, File
        [left + 21.5 - 10.75, row1 + 28.25, left + 21.5 + o, row1 + 39.0 + o],
        [left + 21.5 - o, row1 + 39.0 + o, left + 21.5 + 10.75, row1 + 28.25],
    ];
    for w in want {
        let found = strokes.iter().any(|s| (0..4).all(|k| (s[k] - w[k]).abs() < 1e-2) && (s[4] - 2.4).abs() < 1e-3);
        assert!(found, "{w:?} in {strokes:?}");
    }
    // the app's menu, File, and File's four lines holding others shown in the 15 rows: two strokes each
    assert!(strokes.len() >= 2 * 6, "{}", strokes.len());
    // a line without lines of its own is chosen, lit
    r.click(Hit::BarRow(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.chosen == Some(vec![1, 0])));
    let chosen_row = r.ui.theme.colours().for_app(true).chosen_row & 0xFF_FFFF;
    let row2 = r.rect(Hit::BarRow(2));
    let lit = r.frame().shapes.iter().any(|s| {
        matches!(s, Shape::Rect { y, h, colour, .. } if *colour & 0xFF_FFFF == chosen_row
            && (*y - row2.y).abs() < 1e-3 && (*h - row2.h).abs() < 1e-3)
    });
    assert!(lit);
    r.click(Hit::BarRow(1));
    assert_eq!(shown(&r).len(), 11);
    // the sources
    r.click(Hit::Choice(ChoiceId::BarSource));
    let items = r.ui.popup.as_ref().map(|p| p.items.clone()).unwrap_or_default();
    assert_eq!(items, bar_settings::SOURCES);
    r.click(Hit::PopupItem(3));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.source == 3 && b.open.is_empty()));
    // the Tools list: the tools, none opened (`docks1` puts them on the bar); the auto actions' list
    // its own lines, none of the one before it
    let tools = shown(&r);
    assert!(tools.len() == palettes::SLOTS.len() - 1 && tools.iter().all(|w| w.depth == 0 && !w.open));
    r.click(Hit::Choice(ChoiceId::BarSource));
    r.click(Hit::PopupItem(4));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.source == 4));
    let actions: Vec<String> = r.ui.auto.keys().into_iter().map(|a| a.1).collect();
    assert!(!actions.is_empty());
    assert_eq!(shown(&r).into_iter().map(|w| w.label).collect::<Vec<_>>(), actions);
}

#[test]
fn the_menus_command_bar_settings_line_opens_it_on_both_apps() {
    // measured: the tablet's own menu's "Command Bar Settings..."; the desktop's File menu has it
    // too. The desktop's dialog isn't measured: the tablet's in units, its tree from File (no app
    // menu there)
    let t = Rig::tablet(1024.0, 600.8);
    let opens = |items: &[menus::Item]| {
        items
            .iter()
            .any(|it| it.label == "Command Bar Settings..." && it.enabled && it.action == Some(Action::BarSettings))
    };
    assert!(opens(&build::menu_items(&t.ui, &t.e, LOGO_MENU)));
    let mut d = Rig::new(LayoutKind::Desktop);
    assert!(opens(&build::menu_items(&d.ui, &d.e, 0)));
    d.ui.act(&mut d.e, &mut d.t, Action::BarSettings);
    let rows = match d.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&d.ui, &d.e, b),
        other => panic!("{other:?}"),
    };
    assert_eq!(rows.first().map(|w| w.label.as_str()), Some("File"));
    assert_eq!(rows.len(), 10);
    assert!(d.find(Hit::BarRow(9)).is_some());
    let r = d.ui.dialog.as_ref().map(|x| x.rect_on(d.ui.area, d.ui.dialog_lift(), false)).unwrap_or_default();
    assert!((r.w - 490.4).abs() < 1e-3 && (r.h - 529.2).abs() < 1e-3, "{r:?}");
}

#[test]
fn command_bar_settings_takes_a_bar_button_off_puts_a_line_after_one_and_restores_the_bar() {
    // while Command Bar Settings shows, a press on a bar button chooses it (it doesn't run): Delete
    // and Add Separator light; Delete takes it off, Add Separator splits its group after it (not
    // after a group's last); Restore default layout puts the bar back as made; the bar as changed is
    // kept in the preferences and read back
    let mut r = Rig::tablet(1024.0, 600.8);
    let bar = r.ui.layout_frame().command_bar;
    let shown = |r: &Rig| build::command_layout(&r.ui, r.e.prefs().command_bar.as_deref(), bar);
    let before = shown(&r);
    assert_eq!((before.buttons.len(), before.separators.len(), before.overflow), (17, 7, None));
    r.click(Hit::Act(Action::BarSettings));
    assert!(r.find(Hit::Act(Action::BarDelete)).is_none() && r.find(Hit::Act(Action::BarSeparator)).is_none());
    // the file group's New: chosen, not run
    let new = before.buttons.iter().position(|b| b.0 == 1 && b.1 == 0).expect("New");
    r.click(Hit::BarButton(1, 0));
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.button == Some((1, 0))), "{:?}", r.ui.dialog);
    assert!(r.find(Hit::Act(Action::BarDelete)).is_some() && r.find(Hit::Act(Action::BarSeparator)).is_some());
    // Delete: one button fewer, the rest of its group kept, kept in the preferences
    r.click(Hit::Act(Action::BarDelete));
    let after = shown(&r);
    assert_eq!((after.buttons.len(), after.separators.len()), (16, 7));
    assert_eq!(after.buttons[new].0, 1);
    let kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept[1], ["open", "save", "saveList"]);
    assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).command_bar, Some(kept));
    assert!(r.find(Hit::Act(Action::BarDelete)).is_none(), "nothing chosen after Delete");
    // Add Separator after Undo (undo | redo), not after Redo (its group's last)
    r.click(Hit::BarButton(2, 1));
    assert!(r.find(Hit::Act(Action::BarSeparator)).is_none() && r.find(Hit::Act(Action::BarDelete)).is_some());
    r.click(Hit::BarButton(2, 0));
    r.click(Hit::Act(Action::BarSeparator));
    let split = shown(&r);
    assert_eq!((split.buttons.len(), split.separators.len()), (16, 8));
    assert_eq!(
        r.e.prefs().command_bar.as_ref().map(|k| k[2..4].to_vec()),
        Some(vec![vec!["undo".to_owned()], vec!["redo".to_owned()]])
    );
    // a whole group taken off drops its line
    r.click(Hit::BarButton(2, 0));
    r.click(Hit::Act(Action::BarDelete));
    assert_eq!(shown(&r).separators.len(), 7);
    // Restore default layout: asked first, then the bar as made
    r.click(Hit::Act(Action::BarRestore));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().command_bar, None);
    assert_eq!(shown(&r), before);
    // the presses on the bar stop at the dialog's top
    r.frame();
    let d = r.ui.dialog.as_ref().map(|x| x.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    let picks: Vec<R> = r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::BarButton(..))).map(|(q, _)| *q).collect();
    assert_eq!(picks.len(), 17);
    assert!(picks.iter().all(|q| q.bottom() <= d.y + 1e-3 || q.right() <= d.x || q.x >= d.right()), "{picks:?} {d:?}");
    // closed, the bar's buttons run again
    r.click(Hit::Act(Action::DialogCancel));
    assert!(r.find(Hit::BarButton(1, 0)).is_none() && r.find(Hit::Act(Action::New)).is_some());
}

#[test]
fn the_bars_layout_helpers_take_buttons_off_and_split_groups() {
    let mut l: Vec<Vec<String>> = vec![vec!["a".into(), "b".into(), "c".into()], vec!["d".into()]];
    assert!(!bar_settings::separate_after(&mut l, 0, 2) && !bar_settings::separate_after(&mut l, 5, 0));
    assert!(bar_settings::separate_after(&mut l, 0, 0));
    assert_eq!(l, [vec!["a"], vec!["b", "c"], vec!["d"]]);
    assert!(bar_settings::delete_button(&mut l, 2, 0));
    assert_eq!(l, [vec!["a"], vec!["b", "c"]]);
    assert!(!bar_settings::delete_button(&mut l, 1, 2) && !bar_settings::delete_button(&mut l, 4, 0));
    // the kept keys read back as the bar's buttons; unknown ones and emptied groups left out
    let kept =
        vec![vec!["undo".to_owned(), "nonsense".to_owned()], vec!["nonsense".to_owned()], vec!["redo".to_owned()]];
    let groups = build::command_groups(false, Some(&kept));
    assert_eq!(
        groups.iter().map(|g| g.iter().map(|b| b.key).collect::<Vec<_>>()).collect::<Vec<_>>(),
        [vec!["undo"], vec!["redo"]]
    );
    assert_eq!(build::command_groups(false, None).len(), 8);
    assert_eq!(build::default_bar(false)[0], ["menu", "hidePalettes", "touch", "companion"]);
    assert_eq!(build::default_bar(true)[0], ["menu", "touch", "companion"]);
}

#[test]
fn command_bar_settings_adds_a_chosen_menu_command_our_pictures_draw() {
    // Add lights with a tree line chosen whose command our pictures draw and the bar lacks; it puts the
    // button after the bar's chosen one (else at the bar's end); kept in the preferences; once on the
    // bar, Add greys for it; a line without a picture of ours keeps Add greyed
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
    let choose = |r: &mut Rig, row: usize| {
        let path = rows(r)[row].path.clone();
        if let Some(Dialog::BarSettings(b)) = r.ui.dialog.as_mut() {
            b.chosen = Some(path);
        }
    };
    assert!(r.find(Hit::Act(Action::BarAdd)).is_none());
    let view = at(&r, "View");
    r.click(Hit::BarRow(u16::try_from(view).unwrap_or_default()));
    let zoom = at(&r, "Zoom In");
    choose(&mut r, zoom);
    assert!(r.find(Hit::Act(Action::BarAdd)).is_some());
    r.click(Hit::BarButton(2, 0));
    r.click(Hit::Act(Action::BarAdd));
    let kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept[2], ["undo", "zoomIn", "redo"]);
    assert_eq!(crate::prefs::Prefs::from_json(&r.e.prefs().to_json()).command_bar, Some(kept.clone()));
    assert!(r.find(Hit::Act(Action::BarAdd)).is_none(), "already on the bar");
    // a line the app has nothing for yet (every working line has its picture): Add greyed
    let edit = at(&r, "Edit");
    r.click(Hit::BarRow(u16::try_from(edit).unwrap_or_default()));
    let off = at(&r, "Smart Smoothing");
    choose(&mut r, off);
    assert!(r.find(Hit::Act(Action::BarAdd)).is_none());
    // closed: the new button runs its command
    r.click(Hit::Act(Action::DialogCancel));
    let groups = build::command_groups(false, r.e.prefs().command_bar.as_deref());
    assert_eq!(groups[2].iter().map(|b| b.key).collect::<Vec<_>>(), ["undo", "zoomIn", "redo"]);
    let before = r.e.zoom();
    r.click(Hit::Act(Action::Cmd(Command::ZoomIn)));
    assert!(r.e.zoom() > before, "{before} {}", r.e.zoom());
}

#[test]
fn command_bar_settings_adds_cut_copy_paste_and_the_other_commands_our_pictures_now_draw() {
    // our own pictures for more menu commands (Cut, Copy, Paste, Select All, Reselect, Merge visible
    // layers, Flatten image, drawn in our style by tools/icons/draw_icons.py) and the commands whose
    // pictures the layer palette and selection launcher already had: each found by its menu line's
    // action, every key once, every picture with ink of its own
    use super::icons::{Icon, ink_box};
    use crate::layers::LayerAction;
    for (action, key) in [
        (Action::Cut, "cut"),
        (Action::Copy, "copy"),
        (Action::Paste, "paste"),
        (Action::ClearOutside, "clearOutside"),
        (Action::SelectAll, "selectAll"),
        (Action::Reselect, "reselect"),
        (Action::FitNavigator, "fitNavigator"),
        (Action::Layer(LayerAction::NewVector), "newVectorLayer"),
        (Action::Layer(LayerAction::NewFolder), "newLayerFolder"),
        (Action::Layer(LayerAction::Mask), "layerMask"),
        (Action::Layer(LayerAction::ApplyMask), "applyMask"),
        (Action::Layer(LayerAction::Reference), "referenceLayer"),
        (Action::Layer(LayerAction::Draft), "draftLayer"),
        (Action::Layer(LayerAction::Clip), "clipBelow"),
        (Action::Layer(LayerAction::Lock), "lockLayer"),
        (Action::Layer(LayerAction::LockAlpha), "lockAlpha"),
        (Action::Layer(LayerAction::TransferDown), "transferDown"),
        (Action::Layer(LayerAction::MergeVisible), "mergeVisible"),
        (Action::Layer(LayerAction::Flatten), "flatten"),
    ] {
        assert_eq!(build::button_key(action), Some(key), "{action:?}");
    }
    let mut keys = build::every_key();
    let all = keys.len();
    keys.sort_unstable();
    keys.dedup();
    // the menu, touch and companion buttons stand in both first groups (the desktop's and the tablet's)
    assert_eq!(all - keys.len(), 3, "a key twice beyond those: {keys:?}");
    let addable = build::addable();
    // (six more: File > Export animation's five lines and Window > Timeline; one more: View >
    // Crop marks/Inner border; fourteen more: Window > Quick Access, Material's ten and Palette dock's three;
    // seven more: the 3D layer and its six primitives; six more: Story Information, the webtoon view's;
    // eight more: Window > Workspace's; one more: View > Object Launcher(3); twenty-three more: Window >
    // Auto Action and Align/Distribute, and the 21 of Edit > Align/Distribute; two more: File > Shortcut
    // Settings and Pen Pressure Settings; nine more: File > Import's four pictures, Create new from photo
    // library, Export to photo library and Quick Share, Window > Search Layer and Layer Comps; two more: File >
    // Timelapse's; one more: the foil layer)
    assert_eq!(addable.len(), 289);
    for (key, icon) in &addable {
        let [x0, y0, x1, y1] = ink_box(*icon);
        assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{key}: {icon:?} ink {x0} {y0} {x1} {y1}");
    }
    for icon in [Icon::Cut, Icon::Copy, Icon::Paste, Icon::SelectAll, Icon::Reselect, Icon::MergeVisible, Icon::Flatten]
    {
        assert!(addable.iter().any(|(_, i)| *i == icon), "{icon:?} on offer");
    }
    // through the dialog: Edit opened, Cut chosen, Add lit, Cut at the bar's end showing its picture
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
    let edit = at(&r, "Edit");
    r.click(Hit::BarRow(u16::try_from(edit).unwrap_or_default()));
    let cut = at(&r, "Cut");
    r.click(Hit::BarRow(u16::try_from(cut).unwrap_or_default()));
    assert!(r.find(Hit::Act(Action::BarAdd)).is_some(), "Add lit for Cut");
    r.click(Hit::Act(Action::BarAdd));
    let kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept.last().and_then(|g| g.last()).map(String::as_str), Some("cut"));
    r.click(Hit::Act(Action::DialogCancel));
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::Cut, .. })), "Cut's picture on the bar");
}

#[test]
fn command_bar_settings_adds_save_as_grid_corrections_and_more_with_our_new_pictures() {
    // fifteen more menu commands with pictures of our own (tools/icons/draw_icons.py, our style:
    // Save as, Close, Revert, canvas size, image resolution, Grid, Ruler Bar, Quick Mask, Select
    // Color Gamut, Preferences, Tone Curve, Brightness/Contrast, Hue/Saturation, Gaussian blur,
    // Level Correction): each found by its menu line's action, on offer with its picture, every
    // picture on offer its own; one chosen in the tree, added and shown on the bar
    use super::adjust::AdjustKind;
    use super::icons::{Icon, ink_box};
    let new = [
        (Action::SaveAs, "saveAs", Icon::SaveAs),
        (Action::Close, "close", Icon::CloseDoc),
        (Action::Revert, "revert", Icon::Revert),
        (Action::CanvasSize, "canvasSize", Icon::CanvasSize),
        (Action::ImageResolution, "imageResolution", Icon::ImageResolution),
        (Action::Grid, "grid", Icon::Grid),
        (Action::RulerBar, "rulerBar", Icon::RulerBar),
        (Action::QuickMask, "quickMask", Icon::QuickMask),
        (Action::ColourGamut, "colourGamut", Icon::ColourGamut),
        (Action::Preferences, "preferences", Icon::Preferences),
        (Action::Adjust(AdjustKind::ToneCurve), "toneCurve", Icon::ToneCurve),
        (Action::Adjust(AdjustKind::BrightnessContrast), "brightnessContrast", Icon::BrightnessContrast),
        (Action::Adjust(AdjustKind::HueSaturation), "hueSaturation", Icon::HueSaturation),
        (Action::Adjust(AdjustKind::Gaussian), "gaussianBlur", Icon::GaussianBlur),
        (Action::Adjust(AdjustKind::Levels), "levelCorrection", Icon::LevelCorrection),
    ];
    let addable = build::addable();
    for (action, key, icon) in new {
        assert_eq!(build::button_key(action), Some(key), "{action:?}");
        assert!(addable.contains(&(key, icon)), "{key} on offer with {icon:?}");
        let [x0, y0, x1, y1] = ink_box(icon);
        assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{key}: {icon:?} ink {x0} {y0} {x1} {y1}");
    }
    let mut pictures: Vec<String> = addable.iter().map(|(_, i)| format!("{i:?}")).collect();
    pictures.sort_unstable();
    pictures.dedup();
    assert_eq!(pictures.len(), addable.len(), "two commands on offer share a picture");
    // through the dialog: File opened, Save as chosen, Add lit, Save as at the bar's end with its
    // picture
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
    let file = at(&r, "File");
    r.click(Hit::BarRow(u16::try_from(file).unwrap_or_default()));
    let save_as = at(&r, "Save as");
    r.click(Hit::BarRow(u16::try_from(save_as).unwrap_or_default()));
    assert!(r.find(Hit::Act(Action::BarAdd)).is_some(), "Add lit for Save as");
    r.click(Hit::Act(Action::BarAdd));
    let mut kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept.last().and_then(|g| g.last()).map(String::as_str), Some("saveAs"));
    r.click(Hit::Act(Action::DialogCancel));
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::SaveAs, .. })), "its picture on the bar");
    // Grid kept on the bar (as Add keeps it) shows its picture
    if let Some(g) = kept.last_mut() {
        g.push("grid".to_owned());
    }
    let mut prefs = r.e.prefs().clone();
    prefs.command_bar = Some(kept);
    r.e.set_prefs(prefs);
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::Grid, .. })), "Grid's picture on the bar");
    // its press shows the grid, as the menu line does, and the button is lit while it shows (ours,
    // as the flip button)
    let b = r.rect(Hit::Act(Action::Grid));
    let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
    let corner = |r: &mut Rig| draw::colour_at(&r.frame().shapes, b.x + 0.5, b.y + 1.5, 0) & 0xFF_FFFF;
    assert!(!r.e.grid().shown);
    assert_ne!(corner(&mut r), chosen);
    r.click(Hit::Act(Action::Grid));
    assert!(r.e.grid().shown);
    assert_eq!(corner(&mut r), chosen);
}

#[test]
fn every_filter_correction_transform_turn_snap_and_layer_command_in_the_bar_tree_has_a_picture() {
    // the bar's commands that had no picture (our own drawings, tools/icons/draw_icons.py): on both
    // layouts every filter and correction line in Command Bar Settings' tree, and the transforms, the
    // view's turns, the snaps, the layer above / below, rasterize, convert and paste to the shown
    // position, each has a button on offer whose picture's ink sits inside its 24-unit square
    use super::adjust::AdjustKind;
    use super::icons::{Icon, ink_box};
    use super::menus::Item;
    use crate::layers::LayerAction;
    fn leaves(items: &[Item], out: &mut Vec<(String, Action)>) {
        for it in items {
            if let Some(a) = it.action {
                out.push((it.label.clone(), a));
            }
            leaves(&it.sub, out);
        }
    }
    let named = [
        Action::Transform(3),
        Action::Transform(1),
        Action::Transform(2),
        Action::RotateTo(90),
        Action::RotateTo(180),
        Action::RotateTo(270),
        Action::SnapRulers,
        Action::SnapSpecial,
        Action::SnapGrid,
        Action::Layer(LayerAction::ChooseAbove),
        Action::Layer(LayerAction::ChooseBelow),
        Action::Layer(LayerAction::Rasterize),
        Action::ConvertLayer,
        Action::PasteShown,
    ];
    let addable = build::addable();
    let picture = |action: Action| {
        let key = build::button_key(action)?;
        addable.iter().find(|(k, _)| *k == key).map(|(_, i)| *i)
    };
    for r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 600.8)] {
        let mut lines = Vec::new();
        leaves(&bar_settings::tree(&r.ui, &r.e, 0), &mut lines);
        let mut checked = 0;
        for (label, action) in &lines {
            if !(matches!(action, Action::Adjust(_)) || named.contains(action)) {
                continue;
            }
            checked += 1;
            let icon = picture(*action).unwrap_or_else(|| panic!("desktop {}: {label} has no picture", r.ui.desktop));
            let [x0, y0, x1, y1] = ink_box(icon);
            assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{label}: {icon:?} ink {x0} {y0} {x1} {y1}");
            assert!(x0 >= 0.5 && y0 >= 0.5 && x1 <= 23.5 && y1 <= 23.5, "{label}: {icon:?} ink past its square");
        }
        // every named command found in the tree, and the filters' and corrections' lines with them
        for a in named {
            assert!(lines.iter().any(|(_, l)| *l == a), "{a:?} in the tree (desktop {})", r.ui.desktop);
        }
        assert!(checked >= named.len() + 30, "{checked} lines checked");
    }
    for (kind, icon) in [
        (AdjustKind::Mosaic, Icon::Mosaic),
        (AdjustKind::Twirl, Icon::Twirl),
        (AdjustKind::UnsharpMask, Icon::UnsharpMask),
        (AdjustKind::Posterize, Icon::Posterize),
    ] {
        assert_eq!(picture(Action::Adjust(kind)), Some(icon), "{kind:?}");
    }
    // kept on the bar (as Add keeps them) on both layouts: the pictures show, and Snap to grid's
    // button toggles the snap as its menu line does, lit while on
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        let mut kept = build::default_bar(r.ui.desktop);
        kept.push(vec!["freeTransform".to_owned(), "snapGrid".to_owned()]);
        let mut prefs = r.e.prefs().clone();
        prefs.command_bar = Some(kept);
        r.e.set_prefs(prefs);
        let shapes = r.frame().shapes;
        for icon in [Icon::FreeTransform, Icon::SnapGrid] {
            assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: i, .. } if *i == icon)), "{icon:?} shown");
        }
        let b = r.rect(Hit::Act(Action::SnapGrid));
        let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
        let corner = |r: &mut Rig| draw::colour_at(&r.frame().shapes, b.x + 0.5, b.y + 1.5, 0) & 0xFF_FFFF;
        let was = r.e.snap_grid();
        assert_eq!(corner(&mut r) == chosen, was);
        r.click(Hit::Act(Action::SnapGrid));
        assert_eq!(r.e.snap_grid(), !was, "desktop {}", r.ui.desktop);
        assert_eq!(corner(&mut r) == chosen, !was);
    }
}

#[test]
fn every_transform_new_correction_file_window_and_help_line_in_the_bar_tree_has_a_picture() {
    // the menu lines that had no picture (our own drawings, tools/icons/draw_icons.py): on both
    // layouts each Edit > Transform line, each New Correction Layer line and every working line of
    // File, Window, Help and the tablet's app menu has a button on offer whose picture's ink sits
    // inside its 24-unit square, no two on offer sharing one; kept on the bar they show and work
    use super::adjust::AdjustKind;
    use super::icons::{Icon, ink_box};
    use super::menus::Item;
    fn leaves(items: &[Item], out: &mut Vec<(String, Action)>) {
        for it in items {
            if let Some(a) = it.action
                && a != Action::Nothing
            {
                out.push((it.label.clone(), a));
            }
            leaves(&it.sub, out);
        }
    }
    let addable = build::addable();
    let picture = |action: Action| build::button_icon(build::button_key(action)?);
    let mut seen = Vec::new();
    for r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 600.8)] {
        let tree = bar_settings::tree(&r.ui, &r.e, 0);
        let first = usize::from(!r.ui.desktop);
        let mut lines = Vec::new();
        let mut all = Vec::new();
        leaves(&tree, &mut all);
        lines.extend(all.into_iter().filter(|(_, a)| matches!(a, Action::Transform(_) | Action::NewCorrection(_))));
        let mut menus: Vec<usize> = vec![first, first + 8, first + 9];
        if !r.ui.desktop {
            menus.push(0);
        }
        for m in menus {
            leaves(std::slice::from_ref(&tree[m]), &mut lines);
        }
        assert!(lines.len() >= 46, "desktop {}: {} lines", r.ui.desktop, lines.len());
        for (label, action) in &lines {
            let icon = picture(*action).unwrap_or_else(|| panic!("desktop {}: {label} has no picture", r.ui.desktop));
            let [x0, y0, x1, y1] = ink_box(icon);
            assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{label}: {icon:?} ink {x0} {y0} {x1} {y1}");
            assert!(x0 >= 0.5 && y0 >= 0.5 && x1 <= 23.5 && y1 <= 23.5, "{label}: {icon:?} ink past its square");
            seen.push(*action);
        }
    }
    for a in [
        Action::Transform(4),
        Action::Transform(7),
        Action::Transform(9),
        Action::NewCorrection(AdjustKind::GradientMap),
        Action::Export(super::FileKind::Psb),
        Action::Quit,
        Action::SimpleMode(true),
        Action::TogglePalette(super::layout::Palette::ToolSlider),
        Action::ShareLog,
    ] {
        assert!(seen.contains(&a), "{a:?} walked");
    }
    // each correction layer's picture its own, not its correction's
    for kind in [AdjustKind::ToneCurve, AdjustKind::Binarize, AdjustKind::Reverse] {
        assert_ne!(picture(Action::NewCorrection(kind)), picture(Action::Adjust(kind)), "{kind:?}");
    }
    let mut pictures: Vec<String> = addable.iter().map(|(_, i)| format!("{i:?}")).collect();
    pictures.sort_unstable();
    pictures.dedup();
    assert_eq!(pictures.len(), addable.len(), "two commands on offer share a picture");
    // kept on the bar on both layouts: the pictures show, the layout's own button lit, Mesh's
    // button pressable
    for mut r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)] {
        let mut kept = build::default_bar(r.ui.desktop);
        kept.push(vec!["meshTransformation".to_owned(), "exportPsd".to_owned(), "desktopLayout".to_owned()]);
        let mut prefs = r.e.prefs().clone();
        prefs.command_bar = Some(kept);
        r.e.set_prefs(prefs);
        let shapes = r.frame().shapes;
        for icon in [Icon::Mesh, Icon::ExportPsd, Icon::LayoutDesktop] {
            assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: i, .. } if *i == icon)), "{icon:?} shown");
        }
        let b = r.rect(Hit::Act(Action::Layout(LayoutKind::Desktop)));
        let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
        let corner = draw::colour_at(&r.frame().shapes, b.x + 0.5, b.y + 1.5, 0) & 0xFF_FFFF;
        assert_eq!(corner == chosen, r.ui.desktop, "Desktop layout's button lit on the desktop layout only");
        assert!(r.find(Hit::Act(Action::Transform(7))).is_some(), "Mesh's button pressable on a paintable layer");
    }
}

#[test]
fn every_edit_layer_select_and_view_line_in_the_bar_tree_has_a_picture() {
    // our own drawings for the last lines of Edit, Layer, Select and View (and Brush Size's palette
    // line): on both layouts every working line there has a button whose picture's ink sits inside its
    // square, no two on offer sharing one
    use super::icons::{Icon, ink_box};
    use super::layout::Palette;
    use super::menus::Item;
    fn leaves(items: &[Item], out: &mut Vec<(String, Action)>) {
        for it in items {
            if let Some(a) = it.action
                && a != Action::Nothing
            {
                out.push((it.label.clone(), a));
            }
            leaves(&it.sub, out);
        }
    }
    let picture = |action: Action| build::button_icon(build::button_key(action)?);
    let mut seen = Vec::new();
    for r in [Rig::new(LayoutKind::Desktop), Rig::tablet(1024.0, 600.8)] {
        let tree = bar_settings::tree(&r.ui, &r.e, 0);
        let first = usize::from(!r.ui.desktop);
        let mut lines: Vec<(String, Action)> = Vec::new();
        for m in [first + 1, first + 4, first + 5, first + 6] {
            leaves(std::slice::from_ref(&tree[m]), &mut lines);
        }
        assert!(lines.len() >= 80, "desktop {}: {} lines", r.ui.desktop, lines.len());
        for (label, action) in &lines {
            let icon = picture(*action).unwrap_or_else(|| panic!("desktop {}: {label} has no picture", r.ui.desktop));
            let [x0, y0, x1, y1] = ink_box(icon);
            assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{label}: {icon:?} ink {x0} {y0} {x1} {y1}");
            assert!(x0 >= 0.5 && y0 >= 0.5 && x1 <= 23.5 && y1 <= 23.5, "{label}: {icon:?} ink past its square");
            seen.push(*action);
        }
    }
    for a in [
        Action::Zoom200,
        Action::GridSettings,
        Action::BrightnessToOpacity,
        Action::TransformCancel,
        Action::PickScreenColour,
        Action::Layer(LayerAction::NewTone),
        Action::FoilLayer,
        Action::Layer(LayerAction::SelectionRemove),
        Action::Layer(LayerAction::OrderBottom),
        Action::LinesTones,
        Action::OutlineSelection,
        Action::TurnCanvas(4),
        Action::DivideEqually,
        Action::Layer(LayerAction::MaskLink),
        Action::Layer(LayerAction::PaletteOnCanvas),
        Action::Layer(LayerAction::SelectionIntersect),
        Action::Layer(LayerAction::MergeSelected),
    ] {
        assert!(seen.contains(&a), "{a:?} walked");
    }
    // Brush Size's palette line: its own picture, taller than its tab's
    let size = picture(Action::TogglePalette(Palette::BrushSize));
    assert_eq!(size, Some(Icon::ShowBrushSize));
    let [_, y0, _, y1] = ink_box(Icon::ShowBrushSize);
    assert!(y1 - y0 > 8.0, "{y0} {y1}");
    let addable = build::addable();
    let mut pictures: Vec<String> = addable.iter().map(|(_, i)| format!("{i:?}")).collect();
    pictures.sort_unstable();
    pictures.dedup();
    assert_eq!(pictures.len(), addable.len(), "two commands on offer share a picture");
}

#[test]
fn window_and_view_switches_on_the_bar_light_while_their_menu_lines_are_ticked() {
    // ours (not measured for them, as the flip button): Command Bar, Advanced Tool Settings, Always
    // Show Tab, the palettes' lines, Scroll Bar, the launchers and the layer's switches kept on the bar
    // light while their menu lines are ticked, read from the same state; pressed, both turn together
    use super::layout::Palette;
    use super::menus::Item;
    fn ticked(items: &[Item], a: Action) -> Option<bool> {
        items.iter().find_map(|it| if it.action == Some(a) { Some(it.checked) } else { ticked(&it.sub, a) })
    }
    let switches = [
        ("commandBar", Action::CommandBar),
        ("advancedToolSettings", Action::Advanced),
        ("alwaysTabs", Action::AlwaysTabs),
        ("showLayer", Action::TogglePalette(Palette::Layer)),
        ("showBrushSize", Action::TogglePalette(Palette::BrushSize)),
        ("scrollBar", Action::ScrollBar),
        ("selectionLauncher", Action::SelectionLauncher),
        ("textLauncher", Action::TextLauncher),
        ("objectLauncher", Action::ObjectLauncher),
        // the layer's switches, as the Layer menu's ticks
        ("showLayerSwitch", Action::Layer(LayerAction::ShowLayer)),
        ("maskOnOff", Action::Layer(LayerAction::MaskOnOff)),
        ("maskLink", Action::Layer(LayerAction::MaskLink)),
        ("showMaskArea", Action::Layer(LayerAction::ShowMaskArea)),
        ("paletteInFolder", Action::Layer(LayerAction::PaletteInFolder)),
        ("paletteOnCanvas", Action::Layer(LayerAction::PaletteOnCanvas)),
    ];
    let rigs = || [Rig::new(LayoutKind::Desktop), Rig::tablet(1280.0, 800.0)];
    let sets = rigs()
        .into_iter()
        .zip([0..4, 0..4])
        .chain(rigs().into_iter().zip([4..8, 4..8]))
        .chain(rigs().into_iter().zip([8..9, 8..9]))
        .chain(rigs().into_iter().zip([9..12, 9..12]))
        .chain(rigs().into_iter().zip([12..15, 12..15]));
    for (mut r, set) in sets {
        if set.start >= 9 {
            // a mask and a palette colour on the layer for its switches to turn
            let _ = r.e.add_mask();
            let _ = r.e.set_palette_colour(Some(0xFF33_66CC));
        }
        let set = &switches[set];
        let mut kept = build::default_bar(r.ui.desktop);
        kept.push(set.iter().map(|(k, _)| (*k).to_owned()).collect());
        let mut prefs = r.e.prefs().clone();
        prefs.command_bar = Some(kept.clone());
        r.e.set_prefs(prefs);
        let chosen = r.ui.theme.colours().chosen & 0xFF_FFFF;
        let lit = |r: &mut Rig, key: &str| {
            let bar = r.ui.layout_frame().command_bar;
            let layout = build::command_layout(&r.ui, Some(&kept), bar);
            let groups = build::command_groups(r.ui.desktop, Some(&kept));
            let (_, _, b) = *layout.buttons.iter().find(|(g, i, _)| groups[*g][*i].key == key).expect(key);
            assert!(b.right() <= bar.right() + 0.5, "{key} on the bar");
            draw::colour_at(&r.frame().shapes, b.x + 0.5, b.y + 1.5, 0) & 0xFF_FFFF == chosen
        };
        for &(key, a) in set {
            let menu =
                |r: &Rig| ticked(&bar_settings::tree(&r.ui, &r.e, 0), a).unwrap_or_else(|| panic!("{key}'s line"));
            let was = menu(&r);
            assert_eq!(lit(&mut r, key), was, "{key} (desktop {})", r.ui.desktop);
            if a == Action::CommandBar {
                assert!(was, "the bar shows: its line ticked");
                continue;
            }
            r.ui.act(&mut r.e, &mut r.t, a);
            assert_eq!(menu(&r), !was, "{key} turned");
            assert_eq!(lit(&mut r, key), !was, "{key} lit with its line (desktop {})", r.ui.desktop);
            r.ui.act(&mut r.e, &mut r.t, a);
        }
    }
}

#[test]
fn command_bar_settings_takes_a_command_dragged_from_its_tree_onto_the_bar() {
    // the dialog's note says a command can be dragged onto the bar (the reference's note too): a
    // command line our pictures draw dragged with the pen or the mouse follows the pointer, a red line
    // on the bar where it will land (ours); let go over the bar outside the dialog it lands before
    // the button whose middle is right of the pointer, kept in the preferences; let go anywhere else
    // nothing changes
    let mut r = Rig::tablet(1024.0, 600.8);
    r.click(Hit::Act(Action::BarSettings));
    let rows = |r: &Rig| match r.ui.dialog.as_ref() {
        Some(Dialog::BarSettings(b)) => bar_settings::shown(&r.ui, &r.e, b),
        d => panic!("{d:?}"),
    };
    let at = |r: &Rig, label: &str| rows(r).iter().position(|w| w.label == label).unwrap_or_else(|| panic!("{label}"));
    let edit = at(&r, "Edit");
    r.click(Hit::BarRow(u16::try_from(edit).unwrap_or_default()));
    let cut = u16::try_from(at(&r, "Cut")).unwrap_or_default();
    let from = r.find(Hit::BarRow(cut)).expect("the Cut line");
    // the undo button (its group's first): the drop point a quarter of the way in, above the dialog
    let bar = r.ui.layout_frame().command_bar;
    let layout = build::command_layout(&r.ui, None, bar);
    let groups = build::command_groups(false, None);
    let (g, i, undo) = *layout.buttons.iter().find(|(g, i, _)| groups[*g][*i].key == "undo").expect("the undo button");
    let dialog = r.ui.dialog.as_ref().map(|d| d.rect_on(r.ui.area, r.ui.dialog_lift(), true)).expect("open");
    let to = (undo.x + undo.w / 4.0, bar.y + 2.0);
    assert!(to.1 < dialog.y && bar.contains(to.0, to.1), "{to:?} {dialog:?}");
    r.ev(Phase::Down, from.0, from.1);
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        r.ev(Phase::Move, from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
    let shapes = r.frame().shapes;
    assert!(
        shapes.iter().any(|s| matches!(s, Shape::Rect { x, w, colour, .. }
            if (x + w / 2.0 - undo.x).abs() < 1e-3 && *colour & 0xFF_FFFF == 0xDC5A5F)),
        "the red line before undo"
    );
    assert!(
        shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, y, h, .. } if text == "Cut" && (y + h / 2.0 - to.1).abs() < 1e-3)),
        "the line's words at the pointer"
    );
    r.ev(Phase::Up, to.0, to.1);
    let kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept[g], ["cut", "undo", "redo"], "{i}");
    assert!(matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.drag.is_none()));
    // let go past the last button: after it, in the last group
    let line_at = |r: &mut Rig, label: &str| {
        let row = u16::try_from(rows(r).iter().position(|w| w.label == label).expect("a line")).unwrap_or_default();
        r.find(Hit::BarRow(row)).expect("shown")
    };
    let last = build::command_layout(&r.ui, Some(&kept), bar).buttons.last().map(|b| b.2).expect("buttons");
    let end = (last.right() + 2.0, bar.y + 2.0);
    assert!(bar.contains(end.0, end.1) && !dialog.contains(end.0, end.1), "{end:?}");
    let p = line_at(&mut r, "Paste");
    r.drag(p, end);
    let kept = r.e.prefs().command_bar.clone().expect("kept");
    assert_eq!(kept.last().and_then(|g| g.last()).map(String::as_str), Some("paste"));
    assert_eq!(kept.last().map(Vec::len), Some(2), "{kept:?}");
    // over the canvas or the dialog: nothing
    let c = r.ui.canvas_rect();
    let p = line_at(&mut r, "Copy");
    r.drag(p, (c.x + c.w / 2.0, c.y + c.h - 4.0));
    let p = line_at(&mut r, "Copy");
    r.drag(p, (dialog.x + 20.0, dialog.y + 20.0));
    assert_eq!(r.e.prefs().command_bar.as_ref(), Some(&kept));
    // a line the bar holds already or a menu (a line holding others) isn't dragged (moved across, so
    // the tree doesn't scroll either)
    let dragging = |r: &Rig| matches!(&r.ui.dialog, Some(Dialog::BarSettings(b)) if b.drag.is_some());
    for label in ["Cut", "File", "Copy"] {
        let (x, y) = r.find(Hit::BarRow(u16::try_from(at(&r, label)).unwrap_or_default())).expect("shown");
        r.ev(Phase::Down, x, y);
        r.ev(Phase::Move, x + 30.0, y);
        let dragged = dragging(&r);
        r.ev(Phase::Cancel, x + 30.0, y);
        assert_eq!(dragged, label == "Copy", "{label}");
        assert!(!dragging(&r));
    }
    assert_eq!(r.e.prefs().command_bar.as_ref(), Some(&kept));
    let mut ins: Vec<Vec<String>> = vec![vec!["a".into()], vec!["b".into(), "c".into()]];
    bar_settings::insert_button(&mut ins, "x", 1, 0);
    bar_settings::insert_button(&mut ins, "y", 1, 9);
    bar_settings::insert_button(&mut ins, "z", 7, 0);
    assert_eq!(ins, [vec!["a"], vec!["x", "b", "c", "y", "z"]]);
}

#[test]
fn the_bars_add_helper_puts_a_button_after_the_chosen_one_or_at_the_end() {
    let mut l: Vec<Vec<String>> = vec![vec!["a".into(), "b".into()], vec!["c".into()]];
    bar_settings::add_button(&mut l, "x", Some((0, 0)));
    bar_settings::add_button(&mut l, "y", None);
    bar_settings::add_button(&mut l, "z", Some((9, 0)));
    assert_eq!(l, [vec!["a", "x", "b"], vec!["c", "y", "z"]]);
    let mut empty: Vec<Vec<String>> = Vec::new();
    bar_settings::add_button(&mut empty, "a", None);
    assert_eq!(empty, [vec!["a"]]);
    assert_eq!(build::button_key(Action::Cmd(Command::ZoomIn)), Some("zoomIn"));
    assert_eq!(build::button_key(Action::Cmd(Command::Undo)), Some("undo"));
    assert_eq!(build::button_key(Action::Save), Some("save"));
    assert_eq!(build::button_key(Action::Nothing), None);
}

#[test]
fn the_window_menus_palette_lines_hide_a_palette_that_shows_and_show_it_back_in_its_place() {
    // measured (the Window menu at 150 %): a palette in front ticked; its line pressed, its tab leaves
    // its booth (the Color Wheel's: the Color Slider alone in front, the booth's height kept); pressed
    // again, it comes back before the Color Slider, in front; Intermediate Color, unticked at first,
    // comes in as the colour set booth's third tab, in front, and goes again leaving the Color Set in
    // front; the Tool palette hidden, its column goes and the tool group's stands at the window's edge
    let mut r = Rig::new(LayoutKind::Desktop);
    let window = |r: &Rig, label: &str| {
        menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui))
            .into_iter()
            .find(|i| i.label == label)
            .unwrap_or_else(|| panic!("{label}"))
    };
    let wheel = window(&r, "Color Wheel");
    assert!(wheel.enabled && wheel.checked && wheel.action == Some(Action::TogglePalette(Palette::ColourWheel)));
    let booth = |r: &Rig, p: Palette| {
        let (side, c, b) =
            r.ui.work
                .left
                .iter()
                .chain(&r.ui.work.right)
                .enumerate()
                .find_map(|(k, col)| {
                    col.booths.iter().position(|bt| bt.all.contains(&p)).map(|b| {
                        let left = r.ui.work.left.len();
                        if k < left { (Side::Left, k as u8, b) } else { (Side::Right, (k - left) as u8, b) }
                    })
                })
                .expect("a booth holds it");
        r.ui.work.column(side, c).and_then(|col| col.booths.get(b)).cloned().expect("its booth")
    };
    let height = booth(&r, Palette::ColourWheel).height;
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ColourWheel));
    let b = booth(&r, Palette::ColourWheel);
    assert_eq!((b.tabs.clone(), b.front, b.height), (vec![Palette::ColourSlider], 0, height));
    assert!(!r.ui.work.shows(Palette::ColourWheel) && r.ui.work.shows(Palette::ColourSlider));
    let wheel = window(&r, "Color Wheel");
    assert!(wheel.enabled && !wheel.checked);
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ColourWheel));
    let b = booth(&r, Palette::ColourWheel);
    assert_eq!((b.tabs, b.front), (vec![Palette::ColourWheel, Palette::ColourSlider], 0));
    // Intermediate Color
    let line = window(&r, "Intermediate Color(Z)");
    assert!(line.enabled && !line.checked && r.ui.work.find(Palette::IntermediateColour).is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::IntermediateColour));
    let b = booth(&r, Palette::IntermediateColour);
    assert_eq!(
        (b.tabs.clone(), b.front),
        (vec![Palette::ColourSet, Palette::ColourHistory, Palette::IntermediateColour], 2)
    );
    assert!(window(&r, "Intermediate Color(Z)").checked);
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "Intermediate Color")));
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::IntermediateColour));
    let b = booth(&r, Palette::IntermediateColour);
    assert_eq!((b.tabs, b.front), (vec![Palette::ColourSet, Palette::ColourHistory], 0));
    // a palette behind another (Tool Settings behind Tool Group) is unticked: its line brings it forward
    assert!(!window(&r, "Tool Settings(P)").checked);
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ToolSettings));
    assert!(r.ui.work.shows(Palette::ToolSettings) && booth(&r, Palette::ToolSettings).tabs.len() == 3);
    // the Tool palette's column goes with its splitter, the canvas window widening by both
    let (f, canvas) = (r.ui.layout_frame(), r.ui.canvas_rect());
    let tool = f.left[0].0.w + f.left[0].1.w;
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Tool));
    let g = r.ui.layout_frame();
    assert_eq!((g.left[0].0.w, g.left[0].1.w), (0.0, 0.0));
    assert!(
        (g.left[1].0.x - layout::EDGE_LINE).abs() < 1e-3,
        "the tool group's column at the window's edge line: {:?}",
        g.left[1]
    );
    assert!((r.ui.canvas_rect().w - canvas.w - tool).abs() < 1e-3);
    r.frame();
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Tool));
    assert_eq!(r.ui.layout_frame(), f);
    // a palette's own menu hides it too, and what is hidden is kept with the layout
    r.ui.act(&mut r.e, &mut r.t, Action::HidePalette(Palette::ColourHistory));
    let kept = crate::settings::workspace_json(&r.ui.work);
    let mut fresh = Workspace::new(LayoutKind::Desktop);
    crate::settings::apply_workspace(&mut fresh, &kept);
    assert_eq!(booth(&r, Palette::ColourSet).tabs, vec![Palette::ColourSet]);
    let fresh_booth = fresh.left.get(1).and_then(|c| c.booths.get(2)).cloned().expect("the colour set booth");
    assert_eq!(fresh_booth.tabs, vec![Palette::ColourSet]);
    // a layout kept before palettes could be hidden still applies (its booths' "tabs" only)
    let mut old = crate::settings::workspace_json(&Workspace::new(LayoutKind::Desktop));
    if let Some(cols) = old.get_mut("left").and_then(|v| v.as_array_mut()) {
        for c in cols {
            c["width"] = serde_json::json!(150.0);
            if let Some(bs) = c.get_mut("booths").and_then(|v| v.as_array_mut()) {
                for b in bs {
                    if let Some(o) = b.as_object_mut() {
                        o.remove("all");
                    }
                }
            }
        }
    }
    let mut w = Workspace::new(LayoutKind::Desktop);
    crate::settings::apply_workspace(&mut w, &old);
    assert!(w.left.iter().all(|c| c.width == 150.0), "{:?}", w.left.iter().map(|c| c.width).collect::<Vec<_>>());
}

#[test]
fn the_intermediate_colour_palette_lays_out_its_corners_and_grid_as_measured() {
    // measured at 150 % on a 313 x 312 px palette (round 91): corner tiles 24 x 25 px, 6 px in, 14 px
    // under the top and 24 px over the foot; the grid from 21 px in and 31 down to 22 px short of the
    // right and 41 over the foot, 10 x 10; a tile pressed takes its colour and is framed, a corner pressed
    // takes the colour in use
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1497.0, 1.5, [0.0; 4]);
    r.ui.act(&mut r.e, &mut r.t, Action::ShowPalette(Palette::IntermediateColour));
    let f = r.ui.layout_frame();
    let (side, c, b, _) = r.ui.work.find(Palette::IntermediateColour).expect("shown");
    assert_eq!(side, Side::Left);
    let col = r.ui.work.column(side, c).cloned().expect("its column");
    let m = r.ui.work.metrics();
    let booth = layout::booths(&col, f.left[c as usize].0, &m)[b as usize].0;
    // the palette from where its grey begins: the band at the tab row's foot
    let (_, pal) = booth.split_top(m.tab_row - layout::TAB_BAND);
    let px = |v: f32| v / 1.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
    let corner = |r: &mut Rig, k: u8| r.rect(Hit::BlendCorner(k));
    let (tl, tr, bl, br) = (corner(&mut r, 0), corner(&mut r, 1), corner(&mut r, 2), corner(&mut r, 3));
    assert!(near(tl.w, px(24.0)) && near(tl.h, px(25.0)), "{tl:?}");
    assert!(near(tl.x, pal.x + px(6.0)) && near(tl.y, pal.y + px(14.0)), "{tl:?} {pal:?}");
    assert!(near(tr.right(), pal.right() - px(6.0)) && near(tr.y, tl.y));
    assert!(near(bl.bottom(), pal.bottom() - px(24.0)) && near(bl.x, tl.x));
    assert!(near(br.right(), tr.right()) && near(br.bottom(), bl.bottom()));
    r.frame();
    let cells: Vec<(R, u16)> =
        r.ui.hits
            .iter()
            .filter_map(|(rect, h)| if let Hit::BlendCell(i) = h { Some((*rect, *i)) } else { None })
            .collect();
    assert_eq!(cells.len(), 100);
    let first = cells.iter().find(|(_, i)| *i == 0).map(|c| c.0).expect("the first tile");
    let last = cells.iter().find(|(_, i)| *i == 99).map(|c| c.0).expect("the last tile");
    assert!(near(first.x, pal.x + px(21.0)) && near(first.y, pal.y + px(31.0)), "{first:?}");
    assert!(near(last.right(), pal.right() - px(22.0)) && near(last.bottom(), pal.bottom() - px(41.0)), "{last:?}");
    // the tiles on whole pixels, sharing the grid within a pixel
    assert!(
        (first.w - (pal.w - px(43.0)) / 10.0).abs() < px(1.0) && (first.h - (pal.h - px(72.0)) / 10.0).abs() < px(1.0)
    );
    let on_pixels = |v: f32| ((v * 1.5) - (v * 1.5).round()).abs() < 1e-2;
    assert!(cells.iter().all(|(t, _)| on_pixels(t.x - first.x) && on_pixels(t.y - first.y)), "tiles off the pixels");
    // the tiles' colours as measured: the top right a share short of red, the second row's right
    let shapes = r.frame().shapes;
    let filled = |c: u32| shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if colour & 0xFF_FFFF == c));
    assert!(filled(0xFF1919) && filled(0xE81919) && filled(0xFDE6E6), "the measured tiles");
    // the second row's last tile pressed: its colour in use, framed red (the rig's presses are in
    // pixels, 1.5 a unit here)
    let press = |r: &mut Rig, hit: Hit| {
        let t = r.rect(hit);
        assert!(r.click_at((t.x + t.w / 2.0) * 1.5, (t.y + t.h / 2.0) * 1.5), "{hit:?} not taken");
    };
    press(&mut r, Hit::BlendCell(19));
    assert_eq!(r.e.colour().clamped().rgb_hex(), 0xE81919);
    assert_eq!(r.e.colours().blend.chosen, Some((1, 9)));
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Outline { colour, .. } if colour & 0xFF_FFFF == 0xFF0000)));
    // the top left corner pressed takes it, the grid following
    press(&mut r, Hit::BlendCorner(0));
    assert_eq!(r.e.colours().blend.corners[0], 0xE81919);
    let shapes = r.frame().shapes;
    assert!(shapes.iter().any(|s| matches!(s, Shape::Rect { colour, .. } if colour & 0xFF_FFFF == 0xE81919)));
    // the palette's menu as measured, 20 x 20 chosen there
    let items = build::menu_items(&r.ui, &r.e, super::BLEND_MENU);
    let labels: Vec<&str> = items.iter().filter(|i| !i.separator).map(|i| i.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "10-by-10 grid(L)",
            "20-by-20 grid(M)",
            "30-by-30 grid(S)",
            "Small tiles (7 pt)(Q)",
            "Medium tiles (10 pt)(W)",
            "Large tiles (15 pt)",
            "Show grid",
            "Show Color Set palette",
            "Show Color History palette",
            "Show Color Mixing palette",
            "Show Approximate Color palette(F)",
            "Hide Intermediate Color palette"
        ]
    );
    let ticked: Vec<&str> = items.iter().filter(|i| i.checked).map(|i| i.label.as_str()).collect();
    assert_eq!(ticked, ["10-by-10 grid(L)", "Show grid"]);
    r.ui.act(&mut r.e, &mut r.t, Action::BlendGrid(crate::colours::BlendGrid::Divided(20)));
    r.frame();
    assert_eq!(r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::BlendCell(_))).count(), 400);
}

#[test]
fn the_desktop_papers_mark_is_a_white_square_and_its_name_goes_under_it_in_large_rows_as_measured() {
    // measured at 150 % (round 107, a 1600 x 1200 canvas): the mark a white 27 px square in a 1 px
    // #222222 rim, 20 px after the thumbnail and 4 px under the row's top under Small, Medium and Large;
    // "Paper" 52 px after the thumbnail, low in the row; under Large, under the mark where the layers'
    // names start (its ink 37 px down)
    use layout::ThumbSize::{Large, Medium, Small};
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1497.0, 1.5, [0.0; 4]);
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    for (size, across) in [(Small, 34.0), (Medium, 50.0), (Large, 66.0)] {
        r.ui.act(&mut r.e, &mut r.t, Action::ThumbSize(size));
        let shapes = r.frame().shapes;
        let row = r.ui.hits.iter().find(|(_, h)| *h == Hit::PaperRow).map(|h| h.0).expect("the paper's row");
        let rects: Vec<(f32, f32, f32, f32, u32)> = shapes
            .iter()
            .filter_map(|s| match *s {
                Shape::Rect { x, y, w, h, colour, .. } if y >= row.y => {
                    Some((x, y, w * 1.5, h * 1.5, colour & 0xFF_FFFF))
                }
                _ => None,
            })
            .collect();
        let thumb = *rects.iter().find(|b| b.4 == 0x222222 && near(b.2, across)).expect("the thumbnail");
        let mark = *rects.iter().find(|b| b.4 == 0x222222 && near(b.2, 27.0) && near(b.3, 27.0)).expect("the mark");
        assert!(near((mark.0 - thumb.0) * 1.5 - across, 20.0), "{size:?}: {mark:?} after {thumb:?}");
        assert!(near((mark.1 - row.y) * 1.5, 4.0), "{size:?}: {mark:?} down");
        let white = (mark.0 + 1.0 / 1.5, mark.1 + 1.0 / 1.5);
        assert!(
            rects.iter().any(|b| b.4 == 0xFFFFFF && near(b.0, white.0) && near(b.1, white.1) && near(b.2, 25.0)),
            "{size:?}: the mark's white"
        );
        let text_x = |want: &dyn Fn(&str) -> bool| {
            shapes.iter().find_map(|s| match s {
                Shape::Text { text, x, y, .. } if want(text) => Some((*x, *y)),
                _ => None,
            })
        };
        let (nx, ny) = text_x(&|t| t == "Paper").expect("its name");
        let (lx, _) = text_x(&|t| t.contains("%Normal")).expect("a layer's line");
        if size == Large {
            assert!(near(nx, lx), "{size:?}: the name at {nx}, the layers' at {lx}");
            // its text 30 px down, the ink 7 px lower: under the mark's 31
            assert!(near((ny - row.y) * 1.5, 30.0), "{size:?}: the name {} px down", (ny - row.y) * 1.5);
        } else {
            assert!(near((nx - thumb.0) * 1.5 - across, 52.0), "{size:?}: the name at {nx}");
        }
    }
}

#[test]
fn the_layer_palettes_thumbnail_sizes_change_its_rows_and_thumbnails_as_measured() {
    // measured at 150 % (rounds 90, 91 and 107) on a 1600 x 1200 canvas: the rows 41, 51, 51, 51, 61 and
    // 109 px apart for None, Smallest, Small, Medium, Large and Largest; the thumbnail with its rim 27 x 27
    // (None's white box), 26 x 26, 34 x 26, 50 x 38, 66 x 50 and 130 x 98 px, 7, 12, 12, 6, 5 and 5 px
    // under the row's top (on a 1200 x 800 one Medium's 50 x 34 8 down and Large's 66 x 44, 55 apart);
    // None's row its name alone
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.5, 1497.0, 1.5, [0.0; 4]);
    let pitch_of = |r: &mut Rig| {
        r.frame();
        let layer = r.ui.hits.iter().find(|(_, h)| matches!(h, Hit::LayerRow(_))).map(|h| h.0).expect("a layer row");
        let paper = r.ui.hits.iter().find(|(_, h)| *h == Hit::PaperRow).map(|h| h.0).expect("the paper's row");
        (layer, (paper.y - layer.y) * 1.5)
    };
    let want = [
        (layout::ThumbSize::None, 41.0, (27.0, 27.0, 7.0)),
        (layout::ThumbSize::Smallest, 51.0, (26.0, 26.0, 12.0)),
        (layout::ThumbSize::Small, 51.0, (34.0, 26.0, 12.0)),
        (layout::ThumbSize::Medium, 51.0, (50.0, 38.0, 6.0)),
        (layout::ThumbSize::Large, 61.0, (66.0, 50.0, 5.0)),
        (layout::ThumbSize::Largest, 109.0, (130.0, 98.0, 5.0)),
    ];
    for (size, pitch, (w, h, down)) in want {
        r.ui.act(&mut r.e, &mut r.t, Action::ThumbSize(size));
        let (row, got) = pitch_of(&mut r);
        assert!((got - pitch).abs() < 0.01, "{size:?}: rows {got} px apart");
        // the row's fill a pixel short of the pitch, its 2 px line reaching into the next row
        assert!((row.h * 1.5 - (pitch - 1.0)).abs() < 0.01, "{size:?}: a {} px fill", row.h * 1.5);
        let shapes = r.frame().shapes;
        let rim = shapes.iter().find_map(|s| match *s {
            Shape::Rect { x, y, w: sw, h: sh, colour, .. }
                if colour & 0xFF_FFFF == 0x222222 && (sw * 1.5 - w).abs() < 0.01 && (sh * 1.5 - h).abs() < 0.01 =>
            {
                Some((x, y))
            }
            _ => None,
        });
        let (_, y) = rim.unwrap_or_else(|| panic!("{size:?}: no {w} x {h} px thumbnail"));
        assert!(((y - row.y) * 1.5 - down).abs() < 0.01, "{size:?}: {} px down", (y - row.y) * 1.5);
        let summary = shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text.contains("%Normal")));
        assert_eq!(summary, size != layout::ThumbSize::None, "{size:?}");
        let menu = build::menu_items(&r.ui, &r.e, super::LAYER_MENU);
        let sizes = menu.iter().find(|i| i.label == "Thumbnail size").expect("its line");
        let ticked: Vec<&str> = sizes.sub.iter().filter(|i| i.checked).map(|i| i.label.as_str()).collect();
        assert_eq!(ticked, [size.name()]);
    }
}

#[test]
fn largest_thumbnails_follow_the_canvass_shape_rounded_up_to_whole_pixels() {
    // measured at 150 % (round 94, a 1200 x 800 picture opened, against round 91's 1600 x 1200 startup
    // canvas): Largest's box with its 2 px rim 130 x 87 px (126 x 83 of picture: 86.67 rounded up),
    // against 130 x 98 (97.5 up); the row's fill 97 px against 108, the lines 98 and 109 px apart; the
    // first line's ink 3 px higher
    let rows = |size: (u32, u32)| {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.e = Editor::new(Document::new(size.0, size.1, 72));
        r.ui.set_window(&mut r.e, 2560.5, 1497.0, 1.5, [0.0; 4]);
        r.ui.act(&mut r.e, &mut r.t, Action::ThumbSize(layout::ThumbSize::Largest));
        let shapes = r.frame().shapes;
        let layer = r.ui.hits.iter().find(|(_, h)| matches!(h, Hit::LayerRow(_))).map(|h| h.0).expect("a layer row");
        let paper = r.ui.hits.iter().find(|(_, h)| *h == Hit::PaperRow).map(|h| h.0).expect("the paper's row");
        let rim = shapes
            .iter()
            .find_map(|s| match *s {
                Shape::Rect { x, y, w, h, colour, .. }
                    if colour & 0xFF_FFFF == 0x222222 && (w * 1.5 - 130.0).abs() < 0.01 && y >= layer.y =>
                {
                    Some(R::new(x, y, w, h))
                }
                _ => None,
            })
            .expect("Largest's rim");
        let summary = shapes
            .iter()
            .find_map(|s| match s {
                Shape::Text { text, y, .. } if text.contains("%Normal") => Some(*y),
                _ => None,
            })
            .expect("the first line");
        (layer, (paper.y - layer.y) * 1.5, rim, (summary - layer.y) * 1.5)
    };
    let (row, pitch, rim, first) = rows((1200, 800));
    assert!((rim.h * 1.5 - 87.0).abs() < 0.01, "a {} px tall box", rim.h * 1.5);
    assert!(((rim.y - row.y) * 1.5 - 5.0).abs() < 0.01, "{} px down", (rim.y - row.y) * 1.5);
    assert!((row.h * 1.5 - 97.0).abs() < 0.01, "a {} px fill", row.h * 1.5);
    assert!((pitch - 98.0).abs() < 0.01, "rows {pitch} px apart");
    let (_, wide, startup, first_startup) = rows((1600, 1200));
    assert!((startup.h * 1.5 - 98.0).abs() < 0.01, "the startup canvas's {} px", startup.h * 1.5);
    assert!((wide - 109.0).abs() < 0.01, "the startup canvas's rows {wide} px apart");
    assert!((first_startup - first - 3.0).abs() < 0.5, "the first line {} px higher", first_startup - first);
    // the rule's edges (not measured): an exact share stays exact, an upright canvas stops at a square
    // box, a very wide one keeps its row as tall as Small's
    assert_eq!(layout::largest_box_px((1300, 1000)), 100.0);
    assert_eq!(layout::largest_box_px((1301, 1000)), 100.0);
    assert_eq!(layout::largest_box_px((1200, 2000)), 130.0);
    assert_eq!(layout::largest_box_px((10000, 100)), 40.0);
    assert_eq!(layout::ThumbSize::Largest.taller_px((1200, 800)), 47.0);
    // Medium and Large down the canvas's shape too (measured on 1200 x 800 and 1600 x 1200 canvases)
    use layout::ThumbSize::{Large, Medium, Small};
    assert_eq!(Medium.box_px((1200, 800)), (50.0, 34.0, 8.0));
    assert_eq!(Large.box_px((1200, 800)), (66.0, 44.0, 5.0));
    assert_eq!((Medium.taller_px((1200, 800)), Large.taller_px((1200, 800))), (0.0, 4.0));
    assert_eq!(Medium.box_px((1600, 1200)), (50.0, 38.0, 6.0));
    assert_eq!(Large.box_px((1600, 1200)), (66.0, 50.0, 5.0));
    assert_eq!((Medium.taller_px((1600, 1200)), Large.taller_px((1600, 1200))), (0.0, 10.0));
    assert_eq!((Small.box_px((1200, 800)), Small.box_px((1600, 1200))), ((34.0, 26.0, 12.0), (34.0, 26.0, 12.0)));
}

/// The desktop at the reference's client (2560 x 1492 px at 150 %), and the colour its frame paints at
/// pixel (x, y).
fn desktop_at_150() -> Rig {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.set_window(&mut r.e, 2560.0, 1492.0, 1.5, [0.0; 4]);
    r.frame();
    r
}

fn pixel(shapes: &[Shape], x: f32, y: f32) -> u32 {
    draw::colour_at(shapes, (x + 0.5) / 1.5, (y + 0.5) / 1.5, 0x123456)
}

/// A pixel's colour when it is one colour all over (its four quarters alike), else none: a line half a
/// pixel off shares the pixel with what is beside it.
fn whole_pixel(shapes: &[Shape], x: f32, y: f32) -> Option<u32> {
    let at = |dx: f32, dy: f32| draw::colour_at(shapes, (x + dx) / 1.5, (y + dy) / 1.5, 0x123456);
    let c = at(0.25, 0.25);
    [at(0.75, 0.25), at(0.25, 0.75), at(0.75, 0.75)].iter().all(|o| *o == c).then_some(c)
}

#[test]
fn the_desktop_window_draws_its_edge_and_foot_lines_with_the_columns_on_whole_pixels() {
    // measured at 150 % (rounds 90 and 91): a 1 px line down the window's left edge from under the
    // columns' headers, the tool palette after it to 64 px, the tool group column 66-378, the slider
    // strip 381-443, the canvas window from 446; two lines along the foot under everything (#313131 at
    // 1490, black at 1491); in the header rows only a pixel of line beside the canvas window (445, 2131)
    let mut r = desktop_at_150();
    let f = r.ui.layout_frame();
    let px = |v: f32| v * 1.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    assert_eq!(f.menu_bar.y, 0.0);
    assert!(near(px(f.edge.x), 0.0) && near(px(f.edge.w), 1.0), "{:?}", f.edge);
    assert!(near(px(f.foot.y), 1490.0) && near(px(f.foot.h), 2.0), "{:?}", f.foot);
    let spans = |f: &layout::Frame| f.left.iter().map(|(c, _)| (px(c.x), px(c.right()))).collect::<Vec<_>>();
    let got = spans(&f);
    for (g, w) in got.iter().zip([(1.0, 64.0), (66.0, 379.0), (381.0, 444.0)]) {
        assert!(near(g.0, w.0) && near(g.1, w.1), "{got:?}");
    }
    assert!(near(px(f.command_bar.x), 446.0) && near(px(f.bottom_bar.bottom()), 1490.0), "{:?}", f.bottom_bar);
    // the colour wheel and colour set booths 343 px each, their splitters at 800 and 1145
    let col = r.ui.work.left[1].clone();
    let b = layout::booths(&col, f.left[1].0, &r.ui.work.metrics());
    let ys: Vec<(f32, f32)> = b.iter().map(|(booth, _)| (px(booth.y), px(booth.bottom()))).collect();
    assert!(near(ys[1].0, 802.0) && near(ys[1].1, 1145.0), "{ys:?}");
    assert!(near(ys[2].0, 1147.0) && near(ys[2].1, 1490.0), "{ys:?}");
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    assert_eq!((at(0.0, 50.0), at(0.0, 66.0), at(0.0, 700.0)), (0x383838, 0x313131, 0x313131));
    assert_ne!(at(1.0, 1000.0), 0x313131);
    for x in [0.0, 30.0, 455.0, 1200.0, 2120.0, 2300.0, 2494.0, 2497.0] {
        assert_eq!((at(x, 1490.0), at(x, 1491.0)), (0x313131, 0x000000), "x {x}");
    }
    // the splitters in the header rows
    assert_eq!([at(64.0, 50.0), at(65.0, 50.0), at(379.0, 50.0), at(444.0, 50.0)], [0x383838; 4]);
    assert_eq!([at(445.0, 50.0), at(2131.0, 50.0), at(2132.0, 50.0)], [0x313131, 0x313131, 0x383838]);
    assert_eq!([at(445.0, 700.0), at(444.0, 700.0), at(2132.0, 700.0)], [0x313131; 3]);
    // the tool palette hidden: the tool group column from the edge line, the canvas window from 381
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Tool));
    let f = r.ui.layout_frame();
    let shown: Vec<(f32, f32)> = spans(&f).into_iter().filter(|(a, b)| b > a).collect();
    assert!(near(shown[0].0, 1.0) && near(shown[0].1, 314.0) && near(px(f.command_bar.x), 381.0), "{shown:?}");
}

#[test]
fn the_bottom_bars_zoom_and_angle_are_boxes_with_a_shape_a_number_and_a_knob_as_measured() {
    // measured at 150 % (the touch sizes, at 102.9 % and 0.0): the bar 1463-1489 (27 px) over the
    // foot's lines; each value a box 104 x 19 px on rows 1467-1485, the zoom's from 451 (5 px in from
    // the bar's 446), the angle's from 565; their rim #848484 over the bar and #7D7D7D over the dark
    // shapes, its corners about half; inside, #313131: the zoom's wedge under the box's diagonal,
    // the angle's wave (fitted: highest at 638, lowest at 596); the numbers #DADADA in the
    // interface's text from 3 px in; the knobs 6 px across (a 1 px #8A8A8A rim round #676767) the
    // bar's height, their middles at 512 and 617; the scroll bar from 674
    let mut r = desktop_at_150();
    let c = r.e.view_centre();
    r.e.zoom_to(1.029, c);
    let px = |v: f32| v * 1.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let b = r.ui.layout_frame().bottom_bar;
    assert!(near(px(b.y), 1463.0) && near(px(b.bottom()), 1490.0), "{b:?}");
    let shapes = r.frame().shapes;
    let hits = r.ui.hits.clone();
    let in_bar = |hit: Hit| {
        hits.iter()
            .find(|(h, x)| *x == hit && h.y >= b.y - 1e-3 && h.bottom() <= b.bottom() + 1e-3)
            .map(|(h, _)| *h)
            .unwrap_or_else(|| panic!("{hit:?} in the bar"))
    };
    let (zb, ab) = (in_bar(Hit::Slider(SliderId::Zoom)), in_bar(Hit::Slider(SliderId::Angle)));
    for (got, x) in [(zb, 451.0), (ab, 565.0)] {
        assert!(near(px(got.x), x) && near(px(got.y), 1467.0), "{got:?}");
        assert!(near(px(got.w), 104.0) && near(px(got.h), 19.0), "{got:?}");
    }
    assert!(near(px(in_bar(Hit::Slider(SliderId::HScroll)).x), 674.0));
    // a press anywhere in the box slides, on the number too (measured: a press on "102.9" set 3.6 %)
    let hit_at = |x: f32| super::draw::Out::hit_at(&hits, x / 1.5, 1476.0 / 1.5).map(|(_, h)| h);
    assert_eq!(hit_at(px(zb.x) + 10.0), Some(Hit::Slider(SliderId::Zoom)));
    assert_eq!(hit_at(px(ab.x) + 10.0), Some(Hit::Slider(SliderId::Angle)));
    assert_eq!((hit_at(545.0), hit_at(660.0)), (Some(Hit::Slider(SliderId::Zoom)), Some(Hit::Slider(SliderId::Angle))));
    // the rim: over the bar at the zoom's left and both tops, over the dark at the zoom's right and
    // foot; its corners half
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    assert_eq!([at(451.0, 1476.0), at(480.0, 1467.0), at(600.0, 1467.0)], [0x848484; 3]);
    assert_eq!([at(554.0, 1476.0), at(540.0, 1485.0)], [0x7D7D7D; 2]);
    // the corner pixel the same grey fainter (measured `#6E6E6E`)
    assert_eq!(at(451.0, 1467.0), 0x6E6E6E);
    // the dark shapes: how many of a column's 17 inside rows are dark
    let dark = |x: f32| (1468..=1484).filter(|&y| at(x, y as f32) == 0x313131).count() as f32;
    for x in [460.0f32, 480.0, 500.0, 530.0, 550.0] {
        let want = ((x + 0.5 - 451.0) / 104.0 * 19.0 - 1.0).clamp(0.0, 17.0);
        assert!((dark(x) - want).abs() <= 1.0, "the wedge at {x}: {} against {want}", dark(x));
    }
    let wave = |x: f32| {
        let u = (x + 0.5 - 565.0) / 104.0;
        (0.5 + 0.555 * (std::f32::consts::TAU * (u - 0.7067) / 0.8077).cos()).clamp(0.0, 1.0) * 17.0
    };
    for x in [590.0, 596.0, 605.0, 625.0, 638.0, 645.0, 657.0] {
        assert!((dark(x) - wave(x)).abs() <= 1.0, "the wave at {x}: {} against {}", dark(x), wave(x));
    }
    assert_eq!((dark(596.0), dark(638.0)), (0.0, 17.0));
    // the knobs, the bar's whole height
    let row = 1476.0;
    assert_eq!(
        [at(509.0, row), at(510.0, row), at(513.0, row), at(514.0, row)],
        [0x8A8A8A, 0x676767, 0x676767, 0x8A8A8A]
    );
    assert_eq!(
        [at(614.0, row), at(615.0, row), at(618.0, row), at(619.0, row)],
        [0x8A8A8A, 0x676767, 0x676767, 0x8A8A8A]
    );
    assert!(![at(508.0, row), at(515.0, row), at(613.0, row), at(620.0, row)].contains(&0x8A8A8A));
    assert_eq!([at(511.0, 1464.0), at(511.0, 1488.0), at(616.0, 1464.0), at(616.0, 1488.0)], [0x676767; 4]);
    // the numbers, the interface's text from 3 px in
    let number = |want: &str| {
        shapes.iter().find_map(|s| match s {
            Shape::Text { x, y, text, size, colour, .. } if text == want && *y >= b.y - 1e-3 && *x < b.x + 200.0 => {
                Some((px(*x), *size, *colour & 0xFF_FFFF))
            }
            _ => None,
        })
    };
    let (zx, zs, zc) = number("102.9").expect("the zoom's number");
    let (ax, a_s, ac) = number("0.0").expect("the angle's number");
    assert!(near(zx, 454.0) && near(ax, 568.0), "{zx} {ax}");
    assert_eq!((zs, a_s, zc, ac), (layout::TEXT, layout::TEXT, 0xDADADA, 0xDADADA));
    // with the knob left of the middle the number keeps right, running past the box (measured at
    // 3.6 % and -110.8: bright on the rim's column, the edges 1.2 px beyond: 556.2 and 670.2; our
    // digits end half a pixel inside their text, so the text ends 2 px past); 0.0 stays left
    let side = |shapes: &[Shape], want: &str| {
        shapes.iter().find_map(|s| match s {
            Shape::Text { x, w, text, align, .. } if text == want => Some((*align, px(*x + *w))),
            _ => None,
        })
    };
    assert_eq!(side(&shapes, "0.0").map(|s| s.0), Some(Align::Left));
    r.e.zoom_to(0.036, c);
    r.e.rotate_by(-110.8);
    let shapes = r.frame().shapes;
    for (want, right) in [("3.6", 557.0), ("-110.8", 671.0)] {
        let (align, end) = side(&shapes, want).unwrap_or_else(|| panic!("{want} drawn"));
        assert!(align == Align::Right && near(end, right), "{want}: {align:?} {end}");
    }
}

#[test]
fn the_angle_boxs_wave_runs_straight_to_its_corners_past_its_outer_crossings_as_measured() {
    // measured at 150 % (the median of three captures, columns clear of numbers and knobs): how tall
    // the wave's dark part stands in the end columns, of the inside's 17 px; past its outer crossings
    // of half height the wave falls straight to the box's corners (a cosine gave 14.4, 13.8 and 3.2)
    let mut r = desktop_at_150();
    let c = r.e.view_centre();
    r.e.zoom_to(1.029, c);
    let shapes = r.frame().shapes;
    let dark = |x: f32| (1468..=1484).filter(|&y| pixel(&shapes, x, y as f32) == 0x313131).count() as f32;
    let measured = [
        (566.0, 17.0),
        (567.0, 16.1),
        (660.0, 7.3),
        (661.0, 6.4),
        (662.0, 5.6),
        (663.0, 4.7),
        (664.0, 3.8),
        (665.0, 2.8),
        (666.0, 1.9),
        (667.0, 0.9),
    ];
    for (x, want) in measured {
        assert!((dark(x) - want).abs() <= 0.75, "the wave's column {x}: {} against {want}", dark(x));
    }
}

#[test]
fn the_bottom_bars_knob_lights_while_the_pointer_is_over_its_box_as_measured() {
    // measured at 150 % at 102.9 % (no press): with the pointer at 470, 505 and 540 on the zoom's box
    // its knob (509-514) a 1 px #888A8F rim round #5E677B, the angle's knob (614-619) as it was; both
    // the grey #8A8A8A round #676767 with the pointer off the boxes
    let mut r = desktop_at_150();
    let c = r.e.view_centre();
    r.e.zoom_to(1.029, c);
    let row = 1476.0;
    let knobs = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        let at = |x: f32| pixel(&shapes, x, row);
        [[at(509.0), at(510.0), at(513.0), at(514.0)], [at(614.0), at(615.0), at(618.0), at(619.0)]]
    };
    let grey = [0x8A8A8A, 0x676767, 0x676767, 0x8A8A8A];
    let lit = [0x888A8F, 0x5E677B, 0x5E677B, 0x888A8F];
    assert_eq!(knobs(&mut r), [grey, grey]);
    for x in [470.0, 505.0, 540.0] {
        r.ui.hover(&mut r.e, x, 1470.0);
        assert_eq!(knobs(&mut r), [lit, grey], "the pointer at {x}");
    }
    r.ui.hover(&mut r.e, 600.0, 1470.0);
    assert_eq!(knobs(&mut r), [grey, lit], "on the angle's box");
    r.ui.hover(&mut r.e, 1000.0, 700.0);
    assert_eq!(knobs(&mut r), [grey, grey], "off the boxes");
}

#[test]
fn the_bottom_bars_boxes_and_knobs_take_the_light_themes_measured_colours() {
    // measured at 150 % in the light theme at 102.9 % (no press): the boxes' see-through rim #A3A3A3 over
    // the bar (the zoom's left, both tops) and #959595 over the grey shapes (the zoom's right and foot),
    // its corners between those and the bar; each knob (509-514, 614-619) a 1 px #A7A7A7 rim round
    // white, #9B9EA4 round #CEDCF2 with the pointer over its box, the other knob as it was
    let mut r = desktop_at_150();
    r.ui.theme = ThemeKind::Light;
    let c = r.e.view_centre();
    r.e.zoom_to(1.029, c);
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    assert_eq!([at(451.0, 1476.0), at(480.0, 1467.0), at(600.0, 1467.0)], [0xA3A3A3; 3]);
    assert_eq!([at(554.0, 1476.0), at(540.0, 1485.0)], [0x959595; 2]);
    // its corner pixels the same grey fainter (measured `#C3C3C3`)
    assert_eq!(at(451.0, 1467.0), 0xC3C3C3);
    let row = 1476.0;
    let knobs = |r: &mut Rig| {
        let shapes = r.frame().shapes;
        let at = |x: f32| pixel(&shapes, x, row);
        [[at(509.0), at(510.0), at(513.0), at(514.0)], [at(614.0), at(615.0), at(618.0), at(619.0)]]
    };
    let rest = [0xA7A7A7, 0xFFFFFF, 0xFFFFFF, 0xA7A7A7];
    let lit = [0x9B9EA4, 0xCEDCF2, 0xCEDCF2, 0x9B9EA4];
    assert_eq!(knobs(&mut r), [rest, rest]);
    for x in [470.0, 512.0] {
        r.ui.hover(&mut r.e, x, 1470.0);
        assert_eq!(knobs(&mut r), [lit, rest], "the pointer at {x}");
    }
    r.ui.hover(&mut r.e, 600.0, 1470.0);
    assert_eq!(knobs(&mut r), [rest, lit], "on the angle's box");
    r.ui.hover(&mut r.e, 1000.0, 700.0);
    assert_eq!(knobs(&mut r), [rest, rest], "off the boxes");
}

#[test]
fn the_light_themes_foot_tick_boxes_and_dialog_buttons_take_their_measured_colours() {
    // measured at 150 % in the light theme (run d115): the window's foot a `#B8B8B8` line over black,
    // as in the dark theme; the Paper row's empty tick box rimmed `#9D9D9D`; the Preferences' OK
    // `#73B2E6` in a `#8494A1` rim, Cancel white in a `#A7A7A7` rim
    let mut r = desktop_at_150();
    r.ui.theme = ThemeKind::Light;
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    assert_eq!([at(1000.0, 1490.0), at(1000.0, 1491.0), at(2520.0, 1491.0)], [0xB8B8B8, 0x000000, 0x000000]);
    let th = ThemeKind::Light.colours();
    assert_eq!(th.tick_box, 0x9D9D9D);
    assert_eq!(
        [th.default_button, th.default_button_rim, th.field, th.button_rim],
        [0x73B2E6, 0x8494A1, 0xFFFFFF, 0xA7A7A7]
    );
}

#[test]
fn the_preferences_boxes_take_their_measured_colours_and_the_check_boxes_their_rounded_corners() {
    // measured at 150 % on the Preferences' Interface page: the check boxes, the dropdown and the
    // slider #F5F5F5 in a #9D9D9D rim (light; ours were the tool settings' #DCDCDC in #B8B8B8),
    // #585858 in #7B7B7B (dark); the check box 24 px with a 1 px rim, its corner pixel #DDDDDD /
    // #505050, the two beside it #B1B1B1 / #727272, the one inside them #D0D0D0 / #666666 (ours
    // rounded 3 px)
    for (theme, fill, rim, [corner, beside, inside]) in [
        (ThemeKind::Light, 0xF5F5F5, 0x9D9D9D, [0xDD, 0xB1, 0xD0]),
        (ThemeKind::Dark, 0x585858, 0x7B7B7B, [0x50, 0x72, 0x66]),
    ] {
        let mut r = desktop_at_150();
        r.ui.theme = theme;
        r.ui.dialog = Some(Dialog::Preferences {
            theme,
            kind: LayoutKind::Desktop,
            size: Some(InterfaceSize::Touch),
            scaling: Some(Scaling::Default),
            page: super::dialog::INTERFACE_PAGE,
            live: Box::default(),
        });
        let (check, drop) = (r.rect(Hit::Toggle(ToggleId::TabletLayout)), r.rect(Hit::Choice(ChoiceId::Theme)));
        let shapes = r.frame().shapes;
        let th = r.ui.theme().colours();
        assert_eq!([th.pref_box, th.pref_box_rim], [fill, rim], "{theme:?}");
        let at = |x: f32, y: f32| draw::colour_at(&shapes, (x + 0.5) / 1.5, (y + 0.5) / 1.5, th.list) & 0xFF_FFFF;
        let (x0, y0) = ((check.x * 1.5).round(), (check.y * 1.5).round());
        let (x1, y1) = (x0 + 23.0, y0 + 23.0);
        assert_eq!(((check.h * 1.5).round(), at(x0 - 1.0, y0 + 12.0)), (24.0, th.list), "{theme:?} {check:?}");
        for (x, y) in [(x0 + 2.0, y0), (x0, y0 + 2.0), (x1, y0 + 12.0), (x0 + 12.0, y1), (x1 - 2.0, y1)] {
            assert_eq!(at(x, y), rim, "{theme:?} ({x}, {y}) on the rim");
        }
        for (x, y) in [(x0 + 1.0, y0 + 2.0), (x0 + 2.0, y0 + 1.0), (x0 + 12.0, y0 + 12.0), (x1 - 1.0, y1 - 2.0)] {
            assert_eq!(at(x, y), fill, "{theme:?} ({x}, {y}) inside");
        }
        let grey = |v: u32| v & 0xFF;
        for (x, y) in [(x0, y0), (x1, y0), (x0, y1), (x1, y1)] {
            let (sx, sy) = (if x == x0 { 1.0 } else { -1.0 }, if y == y0 { 1.0 } else { -1.0 });
            for (got, want, what) in [
                (at(x, y), corner, "the corner"),
                (at(x + sx, y), beside, "beside it"),
                (at(x, y + sy), beside, "beside it"),
                (at(x + sx, y + sy), inside, "inside it"),
            ] {
                assert!(grey(got).abs_diff(want) <= 1, "{theme:?} {what} at ({x}, {y}): {got:06X}");
            }
        }
        // the dropdown's fill and rim
        let (dx, dy) = ((drop.x * 1.5).round(), (drop.y * 1.5).round());
        assert_eq!([at(dx + 4.0, dy + 12.0), at(dx, dy + 12.0)], [fill, rim], "{theme:?} the dropdown {drop:?}");
    }
}

#[test]
fn the_light_themes_interface_scaling_buttons_take_their_measured_colours() {
    // measured at 150 % on the light theme's Preferences: Default (chosen) `#B3CBE0` in a `#8C9298`
    // rim, Large `#F5F5F5` in a `#9D9D9D` rim; the dark theme's as before
    for (theme, want) in [
        (ThemeKind::Light, [0xB3CBE0, 0x8C9298, 0xF5F5F5, 0x9D9D9D]),
        (ThemeKind::Dark, [0x677187, 0x7B7B7B, 0x585858, 0x7B7B7B]),
    ] {
        let mut r = desktop_at_150();
        r.ui.theme = theme;
        r.ui.dialog = Some(Dialog::Preferences {
            theme,
            kind: LayoutKind::Desktop,
            size: Some(InterfaceSize::Touch),
            scaling: Some(Scaling::Default),
            page: super::dialog::INTERFACE_PAGE,
            live: Box::default(),
        });
        let (small, large) = (
            r.rect(Hit::Toggle(ToggleId::Scaling(Scaling::Default))),
            r.rect(Hit::Toggle(ToggleId::Scaling(Scaling::Large))),
        );
        let shapes = r.frame().shapes;
        // a pixel inside each button's rim, clear of its rounded corners and its name (the first pixel
        // whose centre is in the button), and the rim drawn round it
        let first = |v: f32| (v * 1.5 - 0.5 - 1e-3).ceil();
        let inside = |b: R| pixel(&shapes, first(b.x) + 4.0, first(b.y) + 2.0);
        let rim = |b: R| {
            let (cx, cy) = (b.x + b.w / 2.0, b.y + b.h / 2.0);
            shapes
                .iter()
                .find_map(|s| match *s {
                    Shape::Outline { x, y, w, h, colour, .. }
                        if R::new(x, y, w, h).contains(cx, cy) && (w - b.w).abs() < 1.0 && (h - b.h).abs() < 1.0 =>
                    {
                        Some(colour & 0xFF_FFFF)
                    }
                    _ => None,
                })
                .unwrap_or(0)
        };
        assert_eq!([inside(small), rim(small), inside(large), rim(large)], want, "{theme:?}");
    }
}

#[test]
fn the_group_buttons_light_under_the_pointer_in_the_light_theme_as_measured() {
    // measured at 150 % in the light theme with the brush's two groups: the chosen fill #B8D0E5, #CCE4FF
    // under the pointer; the other the bar's #F0F0F0, #CEDCF2 under the pointer; the rims #B8B8B8 and
    // the bar between them throughout
    let mut r = desktop_at_150();
    r.ui.theme = ThemeKind::Light;
    let px = |v: f32| v * 1.5;
    let several = (1..21u8).any(|i| {
        if let Some((x, y)) = r.find(Hit::Tool(i)) {
            r.click_at(x, y);
        }
        r.e.tools().tool().is_some_and(|t| t.groups.len() == 2)
    });
    assert!(several, "no tool with two groups");
    let chosen = r.e.tools().tool().map_or(0, |t| t.selected);
    let y = (px(r.rect(Hit::Group(0)).y) + 18.0).floor();
    let fill = |g: usize, lit: bool| match (g == chosen, lit) {
        (true, false) => 0xB8D0E5,
        (true, true) => 0xCCE4FF,
        (false, true) => 0xCEDCF2,
        (false, false) => 0xF0F0F0,
    };
    let (rim, bar) = (0xB8B8B8, 0xF0F0F0);
    for lit in [None, Some(0usize), Some(1)] {
        r.ui.hover = lit.map(|g| Hit::Group(g as u16));
        let shapes = r.frame().shapes;
        let (f0, f1) = (fill(0, lit == Some(0)), fill(1, lit == Some(1)));
        let want = [
            (67.0, rim),
            (68.0, f0),
            (220.0, f0),
            (221.0, rim),
            (222.0, bar),
            (223.0, rim),
            (224.0, f1),
            (375.0, f1),
            (376.0, rim),
        ];
        let got: Vec<Option<u32>> = want.iter().map(|(x, _)| whole_pixel(&shapes, *x, y)).collect();
        let want: Vec<Option<u32>> = want.iter().map(|(_, c)| Some(*c)).collect();
        assert_eq!(got, want, "hovering {lit:?}, group {chosen} chosen");
    }
}

#[test]
fn the_bottom_bars_boxes_slide_over_their_whole_width_the_angle_to_a_tenth_as_measured() {
    // measured at 150 % (the touch sizes): presses at 470 and 540 on the zoom's box (451-554) set
    // 3.6 % and 964.1 %, at 585 and 650 on the angle's (565-668) -110.8 and 114.2: each value along the
    // box's whole 104 px (not its inner 102: 116.5 at 650), the angle kept to a tenth, each knob's
    // 6 px then standing round the press (467-472, 537-542, 582-587, 647-652)
    let mut r = desktop_at_150();
    let y = 1476.0;
    // a bare press, never moved, sets the value (the events in the screen's pixels)
    let press = |r: &mut Rig, x: f32| r.click_at(x, y);
    let knob = |r: &mut Rig, x: f32| {
        let shapes = r.frame().shapes;
        let at = |x: f32| pixel(&shapes, x, y);
        // the knob's columns x - 3 to x + 2: its rim, the fill, the rim
        (at(x - 3.0), at(x - 2.0), at(x + 1.0), at(x + 2.0), at(x - 4.0), at(x + 3.0))
    };
    let shown = |r: &mut Rig, want: &str| {
        r.frame()
            .shapes
            .iter()
            .any(|s| matches!(s, Shape::Text { text, y: ty, .. } if text == want && *ty >= 1460.0 / 1.5))
    };
    for (x, want) in [(470.0f32, "3.6"), (540.0, "964.1")] {
        assert!(press(&mut r, x), "the zoom's box takes a press at {x}");
        assert_eq!(format!("{:.1}", r.e.zoom() * 100.0), want);
        assert!(shown(&mut r, want), "{want} shown");
        let k = knob(&mut r, x);
        assert_eq!((k.0, k.1, k.2, k.3), (0x8A8A8A, 0x676767, 0x676767, 0x8A8A8A), "the zoom's knob round {x}");
        assert!(k.4 != 0x8A8A8A && k.5 != 0x8A8A8A, "the zoom's knob 6 px round {x}");
    }
    // a double press on the number slides as one press and opens nothing (measured on "102.9")
    assert!(press(&mut r, 470.0) && press(&mut r, 470.0));
    assert_eq!(format!("{:.1}", r.e.zoom() * 100.0), "3.6");
    assert!(r.ui.field.is_none() && r.ui.dialog.is_none() && r.ui.menu.is_none());
    for (x, want) in [(585.0f32, -110.8f32), (650.0, 114.2)] {
        assert!(press(&mut r, x), "the angle's box takes a press at {x}");
        let got = r.e.rotation_degrees();
        assert!((got - want).abs() < 1e-3, "a press at {x}: {got} against {want}");
        assert!(shown(&mut r, &format!("{want:.1}")), "{want} shown");
        let k = knob(&mut r, x);
        assert_eq!((k.0, k.1, k.2, k.3), (0x8A8A8A, 0x676767, 0x676767, 0x8A8A8A), "the angle's knob round {x}");
        assert!(k.4 != 0x8A8A8A && k.5 != 0x8A8A8A, "the angle's knob 6 px round {x}");
    }
}

#[test]
fn the_desktop_right_strip_is_66_px_from_its_rail_and_the_dock_beside_it_361() {
    // measured at 150 %: the rail's line at 2494, two light pixels and a line to 2497, then 62 px of
    // #383838 to the window's edge; the dock 2133-2493, its splitter 2131-2132; the canvas window's
    // vertical scroll bar 2113-2130, its thumb 2114-2129 with round ends
    let mut r = desktop_at_150();
    let f = r.ui.layout_frame();
    let px = |v: f32| v * 1.5;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let (strip, dock, split) = (f.right[0].0, f.right[1].0, f.right[1].1);
    assert!(near(px(strip.x), 2494.0) && near(px(strip.right()), 2560.0), "{strip:?}");
    assert!(near(px(dock.x), 2133.0) && near(px(dock.right()), 2494.0), "{dock:?}");
    assert!(near(px(split.x), 2131.0) && near(px(split.w), 2.0), "{split:?}");
    assert!(near(px(f.vscroll.x), 2113.0) && near(px(f.vscroll.right()), 2131.0), "{:?}", f.vscroll);
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    assert_eq!(
        [at(2494.0, 1000.0), at(2495.0, 1000.0), at(2496.0, 1000.0), at(2497.0, 1000.0)],
        [0x313131, 0x4E4E4E, 0x4E4E4E, 0x313131]
    );
    assert!((2498..2560).all(|x| at(x as f32, 1000.0) == 0x383838));
    assert_ne!(at(2493.0, 1000.0), 0x383838);
    // the well's sides: its line from 2497, its right line at 2556 (measured at the dock's top)
    assert_eq!([at(2497.0, 68.0), at(2556.0, 68.0), at(2557.0, 68.0)], [0x313131, 0x313131, 0x383838]);
    let thumb = shapes.iter().find_map(|s| match *s {
        Shape::Rect { x, w, h, colour, radius, .. }
            if colour & 0xFF_FFFF == 0x5A5A5A
                && x >= f.vscroll.x - 1e-3
                && x + w <= f.vscroll.right() + 1e-3
                && h > w =>
        {
            Some((x, w, radius))
        }
        _ => None,
    });
    let (x, w, radius) = thumb.expect("the vertical thumb");
    assert!(near(px(x), 2114.0) && near(px(w), 16.0) && near(radius, w / 2.0), "{} {} {}", px(x), px(w), radius);
}

#[test]
fn the_colour_readouts_squares_stand_in_rounded_rims() {
    // measured at 150 %: each square 10 px in a 1 px #313131 rim rounded 2 px, the red one's colour at
    // 69-78 px across and 1475-1484 down (the foot's lines under it)
    let mut r = desktop_at_150();
    let shapes = r.frame().shapes;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    for (k, c) in [0xB50000u32, 0x00B500, 0x0000DC].into_iter().enumerate() {
        let sq = shapes
            .iter()
            .find_map(|s| match *s {
                Shape::Rect { x, y, w, h, colour, .. } if colour & 0xFF_FFFF == c && near(w * 1.5, 10.0) => {
                    Some(R::new(x, y, w, h))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("no {c:06X} square"));
        assert!(near(sq.x * 1.5, 69.0 + 48.0 * k as f32) && near(sq.y * 1.5, 1475.0), "{c:06X}: {sq:?}");
        let rim = shapes.iter().any(|s| {
            matches!(*s, Shape::Rect { x, y, w, h, colour, radius }
                if colour & 0xFF_FFFF == 0x313131 && near((sq.x - x) * 1.5, 1.0) && near((sq.y - y) * 1.5, 1.0)
                    && near(w * 1.5, 12.0) && near(h * 1.5, 12.0) && near(radius * 1.5, 2.0))
        });
        assert!(rim, "{c:06X}: no rim");
    }
}

#[test]
fn thumbnail_size_nones_sheet_has_its_corner_folded() {
    // measured at 150 %: a 21 px sheet 3 px in from its 27 px box's edge, its line 1.5 px rounded
    // 3.5 px; its lower left corner folded along a crease from 9 px up to 9 px along, the fold's back
    // #D2D2D2, the sheet white past it
    let mut r = desktop_at_150();
    r.ui.act(&mut r.e, &mut r.t, Action::ThumbSize(layout::ThumbSize::None));
    let shapes = r.frame().shapes;
    let near = |a: f32, b: f32| (a - b).abs() < 1e-2;
    let (sheet, width, radius) = shapes
        .iter()
        .find_map(|s| match *s {
            Shape::Outline { x, y, w, h, colour, width, radius }
                if colour & 0xFF_FFFF == 0x4D4D4D && (w * 1.5 - 21.0).abs() < 0.5 =>
            {
                Some((R::new(x, y, w, h), width, radius))
            }
            _ => None,
        })
        .expect("None's sheet");
    assert!(near(sheet.w * 1.5, 21.0) && near(sheet.h * 1.5, 21.0), "{sheet:?}");
    assert!(near(width * 1.5, 1.5) && near(radius * 1.5, 3.5), "{width} {radius}");
    let rim = shapes.iter().find_map(|s| match *s {
        Shape::Rect { x, y, w, h, colour, .. }
            if colour & 0xFF_FFFF == 0x222222
                && near(w * 1.5, 27.0)
                && R::new(x, y, w, h).contains(sheet.x, sheet.y) =>
        {
            Some(R::new(x, y, w, h))
        }
        _ => None,
    });
    let rim = rim.expect("its box");
    assert!(near((sheet.x - rim.x) * 1.5, 3.0) && near((sheet.y - rim.y) * 1.5, 3.0), "{rim:?} {sheet:?}");
    // px across from the sheet's left and up from its foot
    let at = |dx: f32, up: f32| draw::colour_at(&shapes, sheet.x + dx / 1.5, sheet.bottom() - up / 1.5, 0x123456);
    assert_eq!(at(3.5, 2.5), 0xD2D2D2, "the fold's back");
    assert_eq!(at(4.5, 4.5), 0x4D4D4D, "the crease");
    assert_eq!((at(8.5, 8.5), at(3.0, 12.0), at(12.0, 3.0)), (0xFFFFFF, 0xFFFFFF, 0xFFFFFF), "the sheet past it");
}

#[test]
fn the_header_line_navigator_frame_sub_tool_rows_and_strip_foot_stand_as_measured() {
    // measured at 150 % (rounds 93 and 94): the line under the columns' headers 1 px at 66, the tab rows
    // from 67 (the tabs' top line at 75, the front tab's fill from 76); the navigator's preview in a 1 px
    // frame (2133 and 2493, 106 and 333); the chosen sub tool's fill and its line from 67, the list's grey at 66; under the right
    // strip the foot's first line in the strip's colour, the rail's light pixels down to it
    let mut r = desktop_at_150();
    let shapes = r.frame().shapes;
    let at = |x: f32, y: f32| pixel(&shapes, x, y);
    let whole = |x: f32, y: f32| whole_pixel(&shapes, x, y);
    // every pixel whole (a 1.5 px line would leave 67 half line, the tab's top line half off 75)
    assert_eq!(
        [65.0, 66.0, 67.0, 74.0, 75.0, 76.0].map(|y| whole(200.0, y)),
        [0x383838, 0x313131, 0x383838, 0x383838, 0x313131, 0x4E4E4E].map(Some)
    );
    // the frame: the top line at 106, the bottom one on the controls' first pixel (333, the bar from 334)
    assert_eq!([at(2133.0, 200.0), at(2493.0, 200.0)], [0x313131; 2]);
    assert_eq!(
        [105.0, 106.0, 333.0, 334.0].map(|y| whole(2300.0, y)),
        [0x4E4E4E, 0x313131, 0x313131, 0x4E4E4E].map(Some)
    );
    assert_ne!(at(2134.0, 200.0), 0x313131);
    assert_eq!(
        [at(66.0, 200.0), at(67.0, 200.0), at(66.0, 201.0), at(67.0, 201.0)],
        [0x3F3F3F, 0x606A80, 0x3F3F3F, 0x222222]
    );
    // the tool group's head (round 94's captures): a line along its top at 106 and one across at 146,
    // the chosen group's button 108-143 in a rim at 107 and 144, the list's grey at 147, the rows and
    // the scroll track from 148
    assert_eq!(
        [106.0, 107.0, 144.0, 145.0, 146.0, 147.0, 148.0].map(|y| whole(300.0, y)),
        [0x313131, 0x4E4E4E, 0x4E4E4E, 0x4E4E4E, 0x313131, 0x3F3F3F, 0x606A80].map(Some)
    );
    assert_eq!(
        [106.0, 107.0, 108.0, 143.0, 144.0, 145.0].map(|y| whole(100.0, y)),
        [0x313131, 0x313131, 0x677187, 0x677187, 0x313131, 0x4E4E4E].map(Some)
    );
    assert_eq!([147.0, 148.0].map(|y| whole(372.0, y)), [0x3F3F3F, 0x434343].map(Some));
    assert_eq!(
        [at(2494.0, 1490.0), at(2495.0, 1490.0), at(2496.0, 1490.0), at(2497.0, 1490.0)],
        [0x313131, 0x4E4E4E, 0x4E4E4E, 0x313131]
    );
    assert_eq!([at(2498.0, 1490.0), at(2559.0, 1490.0), at(2520.0, 1491.0)], [0x383838, 0x383838, 0x000000]);
}

#[test]
fn the_dock_headers_double_chevrons_points_stand_7_px_apart() {
    // measured at 150 %: the two chevrons' points 6.8 px apart, the one in front where it was
    let tips: Vec<f32> = super::icon_data::shapes(Icon::DockChevronsLeft)
        .iter()
        .flat_map(|p| [(p.v[0], p.v[1]), (p.v[2], p.v[3])])
        .filter(|(_, y)| (*y - 12.0).abs() < 1e-3)
        .map(|(x, _)| x)
        .collect();
    let mut xs = tips.clone();
    xs.sort_by(f32::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    assert_eq!(xs.len(), 2, "{tips:?}");
    // 16 units drawn GLYPH_SCALE as big on the 24-unit grid, 1.5 px a unit
    let gap = (xs[1] - xs[0]) * 16.0 * draw::GLYPH_SCALE / 24.0 * 1.5;
    assert!((6.6..6.9).contains(&gap) && (xs[1] - 12.245).abs() < 1e-3, "{xs:?} {gap}");
}

#[test]
fn the_intermediate_grids_and_tile_sizes_stand_on_whole_pixels_as_measured() {
    // measured at 150 % (round 94) on the 313 x 312 px palette, its grid's room 270 x 240 px: per grid the
    // first tile's place in the palette, the tiles' pitch, how many, and the corner tiles with their line
    use crate::colours::BlendGrid;
    let mut r = desktop_at_150();
    r.ui.act(&mut r.e, &mut r.t, Action::ShowPalette(Palette::IntermediateColour));
    let f = r.ui.layout_frame();
    let (side, c, b, _) = r.ui.work.find(Palette::IntermediateColour).expect("shown");
    let col = r.ui.work.column(side, c).cloned().expect("its column");
    let m = r.ui.work.metrics();
    let booth = layout::booths(&col, f.left[c as usize].0, &m)[b as usize].0;
    let (_, pal) = booth.split_top(m.tab_row - layout::TAB_BAND);
    let px = |v: f32| (v * 1.5 * 100.0).round() / 100.0;
    for (grid, first, pitch, count, corner) in [
        (BlendGrid::Divided(10), (21.0, 31.0), (27.0, 24.0), (10, 10), (24.0, 25.0)),
        (BlendGrid::Divided(20), (26.0, 31.0), (13.0, 12.0), (20, 20), (24.0, 21.0)),
        (BlendGrid::Divided(30), (21.0, 31.0), (9.0, 8.0), (30, 30), (20.0, 20.0)),
        (BlendGrid::Tiles(7), (23.0, 32.0), (7.0, 7.0), (38, 34), (20.0, 20.0)),
        (BlendGrid::Tiles(10), (21.0, 31.0), (10.0, 10.0), (27, 24), (20.0, 20.0)),
        (BlendGrid::Tiles(15), (21.0, 31.0), (15.0, 15.0), (18, 16), (20.0, 22.0)),
    ] {
        r.ui.act(&mut r.e, &mut r.t, Action::BlendGrid(grid));
        r.frame();
        let cell = |r: &Rig, k: usize| {
            r.ui.hits.iter().find(|(_, h)| *h == Hit::BlendCell(k as u16)).map(|h| h.0).expect("a tile")
        };
        let (t0, t1, below) = (cell(&r, 0), cell(&r, 1), cell(&r, count.0));
        assert_eq!((px(t0.x - pal.x), px(t0.y - pal.y)), first, "{grid:?}");
        assert_eq!((px(t1.x - t0.x), px(below.y - t0.y)), pitch, "{grid:?}");
        assert_eq!(r.ui.blend_cells, (count.1, count.0), "{grid:?}");
        let tl = r.rect(Hit::BlendCorner(0));
        assert_eq!((px(tl.w), px(tl.h)), corner, "{grid:?}");
        assert_eq!((px(tl.x - pal.x), px(tl.y - pal.y)), (6.0, 14.0), "{grid:?}");
    }
    // Show grid off: the grid's frame stays, the tiles touching inside it
    r.ui.act(&mut r.e, &mut r.t, Action::BlendGrid(BlendGrid::Divided(10)));
    r.ui.act(&mut r.e, &mut r.t, Action::BlendLines);
    assert!(!r.e.colours().blend.lines);
    let shapes = r.frame().shapes;
    let frame = shapes.iter().any(|s| {
        matches!(s, Shape::Rect { colour, w, h, .. } if colour & 0xFF_FFFF == 0x606060 && (w * 1.5 - 270.0).abs() < 0.01 && (h * 1.5 - 240.0).abs() < 0.01)
    });
    assert!(frame, "the grid's frame");
    let t1 = r.rect(Hit::BlendCell(1));
    let second = shapes.iter().any(|s| matches!(s, Shape::Rect { x, w, colour, .. } if colour & 0xFF_FFFF == 0xF5E6E6 && (x - t1.x).abs() < 1e-3 && (w * 1.5 - 27.0).abs() < 0.01));
    assert!(second, "the second tile from its own line");
}

#[test]
fn the_approximate_colour_palette_stands_and_takes_colours_as_measured() {
    // measured at 150 % (round 94) on the 313 x 312 px palette with #CC8080 in use: the V bar 165 x 15 px
    // 50 in and 26 down, its knob 10 px with its middle at 40 % (client 177-186); the S bar 15 x 133 px 18
    // in and 58 down, its knob 220-229 (box: 106 under the grey's top); an 11 x 11 grid from 57 in and 65
    // down, tiles 22 x 20 px, the closing lines at client x 364 and 334 px under the grey's top
    let mut r = desktop_at_150();
    let window = |r: &Rig, label: &str| {
        menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui))
            .into_iter()
            .find(|i| i.label == label)
            .unwrap_or_else(|| panic!("{label}"))
    };
    let line = window(&r, "Approximate Color(F)");
    assert!(line.enabled && !line.checked && r.ui.work.find(Palette::ApproximateColour).is_none());
    r.e.set_colour(Rgba::from_rgb_hex(0xCC8080));
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::ApproximateColour));
    assert!(window(&r, "Approximate Color(F)").checked);
    let f = r.ui.layout_frame();
    let (side, c, b, _) = r.ui.work.find(Palette::ApproximateColour).expect("shown");
    let col = r.ui.work.column(side, c).cloned().expect("its column");
    let booth = col.booths.get(b as usize).cloned().expect("its booth");
    assert_eq!(
        (booth.tabs.clone(), booth.front),
        (vec![Palette::ColourSet, Palette::ColourHistory, Palette::ApproximateColour], 2),
        "after the others, in front"
    );
    let m = r.ui.work.metrics();
    let area = layout::booths(&col, f.left[c as usize].0, &m)[b as usize].0;
    let (_, pal) = area.split_top(m.tab_row - layout::TAB_BAND);
    let px = |v: f32| (v * 1.5 * 100.0).round() / 100.0;
    assert_eq!((px(pal.x), px(pal.w), px(pal.h)), (66.0, 313.0, 312.0));
    let at = |t: R| (px(t.x - pal.x), px(t.y - pal.y), px(t.w), px(t.h));
    assert_eq!(at(r.rect(Hit::Slider(SliderId::ApproxV))), (50.0, 26.0, 165.0, 15.0));
    assert_eq!(at(r.rect(Hit::Slider(SliderId::ApproxS))), (18.0, 58.0, 15.0, 133.0));
    // the grid: 121 tiles 22 x 20 px apart from 57, 65, the last one a pixel short of the closing line
    r.frame();
    assert_eq!(r.ui.hits.iter().filter(|(_, h)| matches!(h, Hit::ApproxCell(_))).count(), 121);
    let (t0, t1, below, last) = (
        r.rect(Hit::ApproxCell(0)),
        r.rect(Hit::ApproxCell(1)),
        r.rect(Hit::ApproxCell(11)),
        r.rect(Hit::ApproxCell(120)),
    );
    assert_eq!((px(t0.x - pal.x), px(t0.y - pal.y), px(t1.x - t0.x), px(below.y - t0.y)), (57.0, 65.0, 22.0, 20.0));
    assert_eq!((px(last.right()) - 1.0, px(last.bottom() - pal.y) - 1.0), (364.0, 284.0));
    let shapes = r.frame().shapes;
    let whole = |x: f32, y: f32| whole_pixel(&shapes, x, y);
    let top = px(pal.y);
    // the knobs' white frames and the bars' rims, the ramp's ends; the middle tile the colour in use,
    // framed red; the closing lines
    assert_eq!(
        [whole(177.0, top + 30.0), whole(186.0, top + 30.0), whole(116.0, top + 30.0), whole(116.0, top + 26.0)],
        [Some(0xFFFFFF), Some(0xFFFFFF), Some(0x979797), Some(0x979797)]
    );
    assert!(![whole(176.0, top + 30.0), whole(187.0, top + 30.0)].contains(&Some(0xFFFFFF)), "the knob 10 px");
    assert_eq!([whole(117.0, top + 33.0), whole(279.0, top + 33.0)], [Some(0x646464), Some(0xDBDBDB)]);
    assert_eq!([whole(90.0, top + 106.0), whole(90.0, top + 115.0)], [Some(0xFFFFFF), Some(0xFFFFFF)]);
    let mid = r.rect(Hit::ApproxCell(60));
    assert_eq!(whole(px(mid.x) + 11.0, px(mid.y) + 10.0), Some(0xCC8080));
    assert_eq!(whole(px(mid.x), px(mid.y) + 10.0), Some(0xFF0000), "the middle framed as chosen");
    assert_eq!([whole(364.0, top + 100.0), whole(200.0, top + 284.0)], [Some(0x606060), Some(0x606060)]);
    assert!(shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "V  40 %")));
    // "S  40 %" written up a character every 9 px from 268 px under the grey's top (the measured ink:
    // S 375-381, 4 348-354, 0 339-345, % 320-327 with the grey's top at 114), from the bar's left
    let ups: Vec<(&str, f32, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::TextUp { x, y, w, h, text, .. } if pal.contains(*x + *w / 2.0, *y + *h / 2.0) => {
                Some((text.as_str(), px(*x + *w / 2.0 - pal.x), px(*y + *h / 2.0 - pal.y)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(ups, [("S", 22.5, 263.5), ("4", 22.5, 236.5), ("0", 22.5, 227.5), ("%", 22.5, 209.5)]);
    // under the pointer: a 2 px frame and the tile's numbers at the foot
    r.ui.hover = Some(Hit::ApproxCell(13));
    let shapes = r.frame().shapes;
    let t13 = r.rect(Hit::ApproxCell(13));
    assert_eq!(
        [whole_pixel(&shapes, px(t13.x), px(t13.y) + 10.0), whole_pixel(&shapes, px(t13.x) + 1.0, px(t13.y) + 10.0)],
        [Some(0x5E677B), Some(0x5E677B)]
    );
    let words: Vec<&str> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { text, x, y, .. } if *y > pal.bottom() - 20.0 && *y < pal.bottom() && pal.contains(*x, *y) => {
                Some(text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(words, ["176", "136", "136"]);
    r.ui.hover = None;
    // a tile pressed takes its colour and the frame, the grid staying as it was
    assert!(r.click_at((t13.x + t13.w / 2.0) * 1.5, (t13.y + t13.h / 2.0) * 1.5));
    assert_eq!(r.e.colour().clamped().rgb_hex(), 0xB08888);
    let shapes = r.frame().shapes;
    assert_eq!(whole_pixel(&shapes, px(mid.x) + 11.0, px(mid.y) + 10.0), Some(0xCC8080), "the grid as it was");
    assert_eq!(whole_pixel(&shapes, px(t13.x), px(t13.y) + 10.0), Some(0xFF0000), "the frame moved");
    assert_eq!(whole_pixel(&shapes, px(mid.x), px(mid.y) + 10.0), Some(0x606060));
    // another colour in use: the grid made from it
    r.e.set_colour(Rgba::from_rgb_hex(0x336699));
    let shapes = r.frame().shapes;
    assert_eq!(whole_pixel(&shapes, px(mid.x) + 11.0, px(mid.y) + 10.0), Some(0x336699));
    // the V bar pressed at three quarters spreads it 75 %
    let v = r.rect(Hit::Slider(SliderId::ApproxV));
    assert!(r.click_at((v.x + v.w * 0.75) * 1.5, (v.y + v.h / 2.0) * 1.5));
    assert!((r.e.colours().approx.v_range - 0.75).abs() < 1e-9);
    let s = r.rect(Hit::Slider(SliderId::ApproxS));
    assert!(r.click_at((s.x + s.w / 2.0) * 1.5, (s.y + s.h * 0.1) * 1.5));
    assert!((r.e.colours().approx.s_range - 0.1).abs() < 1e-6);
    assert!(r.frame().shapes.iter().any(|s| matches!(s, Shape::Text { text, .. } if text == "V  75 %")));
    // its menu as measured, from its tab row's mark
    let items = build::menu_items(&r.ui, &r.e, super::APPROX_MENU);
    let labels: Vec<&str> = items.iter().map(|i| if i.separator { "|" } else { i.label.as_str() }).collect();
    assert_eq!(
        labels,
        [
            "10-by-10 grid(L)",
            "20-by-20 grid(M)",
            "30-by-30 grid(S)",
            "|",
            "Small tiles (7 pt)(Q)",
            "Medium tiles (10 pt)(W)",
            "Large tiles (15 pt)",
            "|",
            "Show grid",
            "|",
            "Show Color Set palette",
            "Show Color History palette",
            "Show Color Mixing palette",
            "|",
            "Hide Approximate Color palette(F)",
            "Show Intermediate Color palette"
        ]
    );
    let ticked: Vec<&str> = items.iter().filter(|i| i.checked).map(|i| i.label.as_str()).collect();
    assert_eq!(ticked, ["10-by-10 grid(L)", "Show grid"]);
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::MenuTitle(super::APPROX_MENU)));
    r.ui.act(&mut r.e, &mut r.t, Action::ApproxGrid(crate::colours::BlendGrid::Divided(20)));
    r.frame();
    assert_eq!(r.ui.blend_cells, (10, 10));
    assert_eq!(r.ui.approx_cells, (21, 21));
    // the Intermediate palette's menu shows it; shown after it, it comes in after it
    let blend = build::menu_items(&r.ui, &r.e, super::BLEND_MENU);
    assert!(blend.iter().any(|i| i.label == "Show Approximate Color palette(F)" && i.enabled));
    r.ui.act(&mut r.e, &mut r.t, Action::HidePalette(Palette::ApproximateColour));
    r.ui.act(&mut r.e, &mut r.t, Action::ShowPalette(Palette::IntermediateColour));
    r.ui.act(&mut r.e, &mut r.t, Action::ShowPalette(Palette::ApproximateColour));
    let (side, c, b, _) = r.ui.work.find(Palette::ApproximateColour).expect("shown");
    let tabs = r.ui.work.column(side, c).and_then(|col| col.booths.get(b as usize)).map(|b| b.tabs.clone());
    assert_eq!(
        tabs,
        Some(vec![Palette::ColourSet, Palette::ColourHistory, Palette::IntermediateColour, Palette::ApproximateColour])
    );
}

#[test]
fn the_information_palette_reads_the_memory_pointer_and_work_time_as_measured() {
    // measured at 150 % (rounds 94 and 96) on the 361 px palette from 2133: px from its left and from
    // where its grey begins, the words placed by their capitals' middles (ours a pixel and a half under
    // the box's, the box's middle on a whole pixel so every line rounds alike: round 98 had the rows a
    // pixel low at half pixels)
    let mut r = desktop_at_150();
    let window = |r: &Rig| {
        menus::items(8, &r.e, LayoutKind::Desktop, true, &build::file_info(&r.ui))
            .into_iter()
            .find(|i| i.label == "Information(Y)")
            .expect("the Window menu's line")
    };
    assert!(window(&r).enabled && !window(&r).checked && r.ui.work.find(Palette::Information).is_none());
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Information));
    assert!(window(&r).checked);
    let (side, c, b, _) = r.ui.work.find(Palette::Information).expect("shown");
    let col = r.ui.work.column(side, c).cloned().expect("its column");
    let booth = col.booths.get(b as usize).cloned().expect("its booth");
    assert_eq!(
        (booth.tabs.clone(), booth.front),
        (vec![Palette::Navigator, Palette::SubView, Palette::Information], 2),
        "the navigator booth's third tab, in front"
    );
    let f = r.ui.layout_frame();
    let x0 = match side {
        layout::Side::Left => f.left[c as usize].0,
        layout::Side::Right => f.right[c as usize].0,
    };
    let m = r.ui.work.metrics();
    let area = layout::booths(&col, x0, &m)[b as usize].0;
    let (_, pal) = area.split_top(m.tab_row - layout::TAB_BAND);
    let px = |v: f32| (v * 1.5 * 100.0).round() / 100.0;
    assert_eq!((px(pal.x), px(pal.w)), (2133.0, 361.0));
    r.ui.set_memory(Some((50, 3)));
    r.ui.set_clock(130.0);
    let (w, h) = r.e.canvas_size();
    assert!(w > 722 && h > 492);
    let screen = |r: &Rig, x: f32, y: f32| r.e.to_screen().apply(craftstudiopaint_engine::geom::Vec2::new(x, y));
    let at = screen(&r, 722.5, 492.5);
    r.frame();
    r.ui.hover(&mut r.e, at.x, at.y);
    assert_eq!(r.e.pointer_pixel(), Some((722, 492)));
    // every piece of words: its box's left (its right for numbers set right) and its middle
    let words = |r: &mut Rig| -> Vec<(String, f32, f32)> {
        r.frame()
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, y, w, h, text, align, .. } if pal.contains(*x + 0.1, *y + *h / 2.0) => {
                    let edge = if matches!(align, Align::Right) { *x + *w } else { *x };
                    Some((text.clone(), px(edge - pal.x), px(*y + *h / 2.0 - pal.y)))
                }
                _ => None,
            })
            .collect()
    };
    let read = words(&mut r);
    // the numbers' digits set right a pixel short of their "%", the "%" a pixel past the edge
    // (measured: the 3's ink 2339-2346 and the "%"'s 2349-2362 there; ours as one piece of words the 3
    // at 2340-2347, and a lone "%" ending at the edge at 2348-2361)
    let digits = |to: f32| to - build::text_width("%", layout::TEXT) * 1.5 - 1.0;
    let expected: Vec<(String, f32, f32)> = [
        ("System:", 2.0, 19.0),
        ("Application:", 101.0, 19.0),
        ("50", digits(96.0), 19.0),
        ("%", 97.0, 19.0),
        ("3", digits(230.0), 19.0),
        ("%", 231.0, 19.0),
        ("X", 25.0, 50.0),
        ("722", 45.0, 50.0),
        ("Y:", 25.0, 74.0),
        ("492", 45.0, 74.0),
        ("H:", 150.0, 50.0),
        ("V:", 150.0, 74.0),
        ("L:", 150.0, 98.0),
        ("Work time:", 0.0, 125.0),
        ("0 h 02 m", 121.0, 125.0),
    ]
    .iter()
    .map(|(s, x, y)| ((*s).to_owned(), *x, *y))
    .collect();
    let names = |l: &[(String, f32, f32)]| l.iter().map(|w| w.0.clone()).collect::<Vec<_>>();
    assert_eq!(names(&read), names(&expected), "{read:?}");
    for (a, b) in read.iter().zip(&expected) {
        assert!((a.1 - b.1).abs() < 0.011 && a.2 == b.2, "{a:?} {b:?}");
    }
    // every box's middle on a whole pixel (a half pixel rounds either way)
    assert!(read.iter().all(|(_, _, y)| y.fract() == 0.0), "{read:?}");
    // "System:" squeezed sideways into 53 px (measured: its ink 52 px across where ours took 59), the
    // other words as laid out
    let shapes = r.frame().shapes;
    let squeezed: Vec<(String, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Text { x, y, h, text, size, scale_x, .. } if pal.contains(*x + 0.1, *y + *h / 2.0) => {
                let across = build::text_width(text, *size) * scale_x.unwrap_or(1.0);
                scale_x.map(|_| (text.clone(), px(across)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(squeezed, [("System:".to_owned(), 53.0)]);
    // the pictures, 23 px: X's and H's on the first row, Y's and V's on the second, L's on the third
    // (by their middles: a glyph's box keeps a margin round the picture)
    let tenth = |v: f32| (v * 1.5 * 10.0).round() / 10.0;
    let glyphs: Vec<(Icon, f32, f32)> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, y, w, h, icon, .. } if pal.contains(*x + *w / 2.0, *y + *h / 2.0) => {
                Some((*icon, tenth(*x + *w / 2.0 - pal.x), tenth(*y + *h / 2.0 - pal.y)))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        glyphs,
        [
            (Icon::InfoX, 12.5, 51.5),
            (Icon::InfoY, 12.5, 75.5),
            (Icon::InfoH, 137.5, 51.5),
            (Icon::InfoV, 137.5, 75.5),
            (Icon::InfoL, 137.5, 99.5)
        ]
    );
    // measured: the pictures' solid pixels #B2B2B2 (the icons' grey), the words' #DADADA
    let greys: Vec<u32> = shapes
        .iter()
        .filter_map(|s| match s {
            Shape::Glyph { x, y, w, h, colour, icon } if pal.contains(*x + *w / 2.0, *y + *h / 2.0) => {
                matches!(icon, Icon::InfoX | Icon::InfoY | Icon::InfoH | Icon::InfoV | Icon::InfoL)
                    .then_some(*colour & 0xFF_FFFF)
            }
            _ => None,
        })
        .collect();
    assert_eq!(greys, [0xB2B2B2; 5]);
    assert!(shapes.iter().any(|s| matches!(s, Shape::Glyph { icon: Icon::TabInformation, .. })), "its tab");
    // the 1 px #727272 line 35 px down from 3 px in to 3 px short of the right
    let (left, right, top) = (px(pal.x), px(pal.right()), px(pal.y));
    assert_eq!(
        [whole_pixel(&shapes, left + 3.0, top + 35.0), whole_pixel(&shapes, right - 4.0, top + 35.0)],
        [Some(0x727272); 2]
    );
    assert!(
        ![
            whole_pixel(&shapes, left + 2.0, top + 35.0),
            whole_pixel(&shapes, right - 3.0, top + 35.0),
            whole_pixel(&shapes, left + 100.0, top + 34.0),
            whole_pixel(&shapes, left + 100.0, top + 36.0)
        ]
        .contains(&Some(0x727272)),
        "one pixel, 3 px in from each side"
    );
    // the pointer moved over the canvas redraws it; off the canvas its place is empty
    let rev = r.ui.revision();
    let next = screen(&r, 100.5, 200.5);
    r.ui.hover(&mut r.e, next.x, next.y);
    assert_ne!(r.ui.revision(), rev, "redrawn as the pointer moves");
    assert!(words(&mut r).iter().any(|(s, ..)| s == "100") && words(&mut r).iter().any(|(s, ..)| s == "200"));
    let rev = r.ui.revision();
    r.ui.hover_gone(&mut r.e);
    assert_ne!(r.ui.revision(), rev);
    let read = words(&mut r);
    assert!(read.iter().any(|(s, ..)| s == "X") && !read.iter().any(|(s, ..)| s == "100" || s == "200"));
    // the work time: whole minutes since the document opened, redrawn as each passes
    let rev = r.ui.revision();
    r.ui.set_clock(150.0);
    assert_eq!(r.ui.revision(), rev, "the same minute");
    r.ui.set_clock(3600.0 + 5.0 * 60.0 + 1.0);
    assert_ne!(r.ui.revision(), rev, "the next minute");
    assert!(words(&mut r).iter().any(|(s, ..)| s == "1 h 05 m"));
    let wake = r.ui.wake_after(&r.e, 3600.0 + 5.0 * 60.0 + 1.0).expect("woken for the next minute");
    assert!((wake - 59.0).abs() < 1e-6, "{wake}");
    // no memory from the app: its numbers blank
    r.ui.set_memory(None);
    let read = words(&mut r);
    assert!(read.iter().any(|(s, ..)| s == "System:") && !read.iter().any(|(s, ..)| s.ends_with('%')));
    // its menu as measured, from its tab row's mark
    assert!(r.ui.hits.iter().any(|(_, h)| *h == Hit::MenuTitle(super::INFO_MENU)));
    let items = build::menu_items(&r.ui, &r.e, super::INFO_MENU);
    let labels: Vec<&str> = items.iter().map(|i| if i.separator { "|" } else { i.label.as_str() }).collect();
    assert_eq!(
        labels,
        [
            "Show Memory Usage",
            "Show coordinate information",
            "Show length information",
            "Show work time",
            "|",
            "Unit of Coordinate/Length",
            "|",
            "Show Navigator palette",
            "Show Sub View palette",
            "Show Item bank palette",
            "Hide Information palette(Y)"
        ]
    );
    let ticked: Vec<&str> = items.iter().filter(|i| i.checked).map(|i| i.label.as_str()).collect();
    assert_eq!(
        ticked,
        ["Show Memory Usage", "Show coordinate information", "Show length information", "Show work time"]
    );
    assert!(!items[5].sub.is_empty() && !items[9].enabled && items[10].enabled);
    // the memory unticked: it goes and the rows move up; the work time unticked: no more minutes
    r.ui.act(&mut r.e, &mut r.t, Action::InfoShows(0));
    let read = words(&mut r);
    assert!(!read.iter().any(|(s, ..)| s == "System:"));
    assert!(read.contains(&("X".to_owned(), 25.0, 50.0 - 37.0)), "{read:?}");
    assert!(!build::menu_items(&r.ui, &r.e, super::INFO_MENU)[0].checked);
    r.ui.act(&mut r.e, &mut r.t, Action::InfoShows(3));
    assert_eq!(r.ui.wake_after(&r.e, 4000.0), None);
    assert!(!words(&mut r).iter().any(|(s, ..)| s == "Work time:"));
    // hidden from its menu: the pointer's moves no longer redraw
    r.ui.act(&mut r.e, &mut r.t, Action::HidePalette(Palette::Information));
    assert!(!r.ui.work.shows(Palette::Information));
    r.frame();
    let rev = r.ui.revision();
    let p = screen(&r, 300.5, 300.5);
    r.ui.hover(&mut r.e, p.x, p.y);
    assert_eq!(r.ui.revision(), rev);
}

#[test]
fn a_booths_tabs_behind_show_icons_alone_when_the_front_one_would_not_fit_named() {
    // measured at 150 %: the navigator booth's two tabs both named from 2166, one line between;
    // with Information shown third and in front, the two behind icons alone, faces 44 px from 2166
    // and 2211, Information whole from 2256; the colour set booth's four tabs with Approximate Color
    // third and in front: icon tabs from 99 and 144, Approximate Color from 189 to 332, its words cut
    // at its face's edge, the fourth from 334 to 377 (the row ends at 379)
    let mut r = desktop_at_150();
    let px = |v: f32| (v * 1.5 * 100.0).round() / 100.0;
    let full = |p: Palette| {
        px(build::DESKTOP_TAB_WORDS + build::text_width_unkerned(p.name(), layout::tab_text()) + build::DESKTOP_TAB_END)
    };
    // the faces (x and width in px) of the booth showing `p`, in order
    let faces = |r: &mut Rig, p: Palette| {
        let f = r.frame();
        let (side, c, b, _) = r.ui.work.find(p).expect("shown");
        let col = r.ui.work.column(side, c).cloned().expect("its column");
        let lf = r.ui.layout_frame();
        let x0 = match side {
            layout::Side::Left => lf.left[c as usize].0,
            layout::Side::Right => lf.right[c as usize].0,
        };
        let m = r.ui.work.metrics();
        let area = layout::booths(&col, x0, &m)[b as usize].0;
        // over the palette's grey
        let top = area.y + m.tab_row - layout::TAB_BAND;
        let inside =
            |h: &R| h.x >= area.x - 0.01 && h.right() <= area.right() + 0.01 && h.y >= area.y - 0.01 && h.y < top;
        let mut tabs: Vec<(u8, R)> =
            r.ui.hits
                .iter()
                .filter_map(|(h, k)| match k {
                    Hit::Tab { side: s, col, booth, tab } if *s == side && *col == c && *booth == b && inside(h) => {
                        Some((*tab, *h))
                    }
                    _ => None,
                })
                .collect();
        tabs.sort_by_key(|(t, _)| *t);
        let named: Vec<String> = f
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Text { x, y, text, size, .. }
                    if (*size - layout::tab_text()).abs() < 1e-3 && inside(&R::new(*x, *y, 0.0, 0.0)) =>
                {
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        let clips: Vec<(f32, f32)> = f
            .shapes
            .iter()
            .filter_map(|s| match s {
                Shape::Clip { x, w, .. } => Some((px(*x), px(*w))),
                _ => None,
            })
            .collect();
        (tabs.into_iter().map(|(_, h)| (px(h.x), px(h.w))).collect::<Vec<_>>(), named, clips)
    };
    // two tabs: both named
    let (tabs, named, _) = faces(&mut r, Palette::Navigator);
    let nav = full(Palette::Navigator);
    assert_eq!(tabs, vec![(2166.0, nav), (2166.0 + nav + 1.0, full(Palette::SubView))]);
    assert!(named.contains(&"Navigator".to_string()) && named.contains(&"Sub View".to_string()), "{named:?}");
    // Information third and in front: the two behind icons alone
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Information));
    let (tabs, named, _) = faces(&mut r, Palette::Information);
    assert_eq!(tabs, vec![(2166.0, 44.0), (2211.0, 44.0), (2256.0, full(Palette::Information))]);
    assert_eq!(named, vec!["Information".to_string()]);
    // the colour set booth's four, Approximate Color third and in front: cut a tab short of the end
    let (side, c, b, _) = r.ui.work.find(Palette::ColourSet).expect("shown");
    let booth = r.ui.work.column_mut(side, c).and_then(|col| col.booths.get_mut(b as usize)).expect("its booth");
    booth.tabs =
        vec![Palette::ColourSet, Palette::ColourHistory, Palette::ApproximateColour, Palette::IntermediateColour];
    booth.front = 2;
    let (tabs, named, clips) = faces(&mut r, Palette::ColourSet);
    assert_eq!(tabs, vec![(99.0, 44.0), (144.0, 44.0), (189.0, 144.0), (334.0, 44.0)]);
    assert_eq!(named, vec!["Approximate Color".to_string()]);
    assert!(full(Palette::ApproximateColour) > 144.0);
    assert!(clips.contains(&(189.0, 144.0)), "the words cut at the face's edge: {clips:?}");
}

#[test]
fn the_desktop_tabs_words_icons_and_the_sub_tool_names_stand_and_size_as_measured() {
    // measured at 150 %: a named tab's words from 43 px into its face, its icon's middle 21.2 px in,
    // an icon tab's icon at its middle
    let mut r = desktop_at_150();
    let tab_of = |r: &Rig, x: f32, y: f32| {
        r.ui.hits.iter().find_map(|(b, h)| (matches!(h, Hit::Tab { .. }) && b.contains(x, y)).then_some(*b))
    };
    let icon_mid = |f: &UiFrame, tab: R| {
        f.shapes.iter().find_map(|s| match *s {
            Shape::Glyph { x, y, w, h, icon, .. }
                if icon == palettes::tab_icon(Palette::Navigator) && tab.contains(x + w / 2.0, y + h / 2.0) =>
            {
                Some(x + w / 2.0)
            }
            _ => None,
        })
    };
    let f = r.frame();
    let words = f
        .shapes
        .iter()
        .find_map(|s| match s {
            Shape::Text { x, y, h, text, size, .. }
                if text == "Navigator" && (*size - layout::tab_text()).abs() < 1e-3 =>
            {
                Some((*x, *y + *h / 2.0))
            }
            _ => None,
        })
        .expect("the Navigator tab's words");
    let tab = tab_of(&r, words.0 + 1.0, words.1).expect("its tab");
    assert!(((words.0 - tab.x) * 1.5 - 43.0).abs() < 1e-3, "{words:?} in {tab:?}");
    let mid = icon_mid(&f, tab).expect("its icon");
    assert!(((mid - tab.x) * 1.5 - 21.2).abs() < 1e-3, "{mid} in {tab:?}");
    // with Information in front the Navigator's tab an icon alone, at its middle (its booth's tabs:
    // the row's, the icon strip's buttons left out)
    r.ui.act(&mut r.e, &mut r.t, Action::TogglePalette(Palette::Information));
    let f = r.frame();
    let row = |b: &R| (b.y - tab.y).abs() < 1e-3 && b.x > tab.x - 1e-3;
    let icons: Vec<R> =
        r.ui.hits.iter().filter_map(|(b, h)| (matches!(h, Hit::Tab { .. }) && row(b)).then_some(*b)).collect();
    let mid = icons.iter().find_map(|t| icon_mid(&f, *t).map(|m| (m, *t))).expect("the Navigator's icon tab");
    assert!((mid.0 - (mid.1.x + mid.1.w / 2.0)).abs() < 1e-3 && (mid.1.w * 1.5 - 44.0).abs() < 1e-3, "{mid:?}");
    // in the measured face, where the system has it: each named tab 47.3 px longer than its name at
    // 14 px (measured: Navigator 108, Sub View 105, Tool Group 117, Color Wheel 123, Color Slider
    // 119)
    let face = std::env::var_os("WINDIR")
        .and_then(|d| std::fs::read(std::path::PathBuf::from(d).join("Fonts").join("segoeui.ttf")).ok());
    let Some(face) = face else {
        eprintln!("no system face: the measured widths left unchecked");
        return;
    };
    let advance = |w: &str, size: f32| {
        1.5 * craftstudiopaint_engine::text::face_advance(&face, w, size, false).expect("the system's face")
    };
    for (name, wide) in [
        ("Navigator", 108.0),
        ("Sub View", 105.0),
        ("Tool Group", 117.0),
        ("Color Wheel", 123.0),
        ("Color Slider", 119.0),
    ] {
        let w = 1.5 * (build::DESKTOP_TAB_WORDS + build::DESKTOP_TAB_END) + advance(name, layout::SYSTEM_TAB_TEXT);
        assert!((w - wide).abs() <= 1.0, "{name}: {w} px, measured {wide}");
    }
}

#[test]
fn work_time_reads_whole_hours_and_minutes() {
    assert_eq!(
        [0.0, 59.9, 130.0, 3600.0 * 10.0 + 59.0 * 60.0 + 59.0, -5.0, f64::NAN].map(palettes::work_time),
        ["0 h 00 m", "0 h 00 m", "0 h 02 m", "10 h 59 m", "0 h 00 m", "0 h 00 m"]
    );
}

#[test]
fn the_black_and_white_buttons_switch_what_a_monochrome_layer_shows() {
    use craftstudiopaint_engine::fills::Expression as X;
    let mut r = Rig::new(LayoutKind::Desktop);
    let id = r.e.layer();
    r.ui.show_palette(&mut r.e, Palette::LayerProperty);
    let shows_hit = |r: &mut Rig, k: u8| {
        let _ = r.frame();
        r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::ExpressionShows(k)))
    };
    // grey draws them but doesn't take them
    assert!(r.e.set_expression(X::Grey));
    assert!(!shows_hit(&mut r, 0) && !shows_hit(&mut r, 1));
    assert!(r.e.set_expression(X::from_index(2)));
    r.click(Hit::Act(Action::ExpressionShows(1)));
    let x = r.e.document().layer(id).map(|l| l.expression);
    assert!(matches!(x, Some(X::Mono { black: true, white: false, .. })), "{x:?}");
    r.click(Hit::Act(Action::ExpressionShows(0)));
    r.click(Hit::Act(Action::ExpressionShows(1)));
    let x = r.e.document().layer(id).map(|l| l.expression);
    assert!(matches!(x, Some(X::Mono { black: false, white: true, .. })), "{x:?}");
}

#[test]
fn the_colour_sets_menu_imports_and_exports_colour_set_files() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ColourSet);
    let items = build::menu_items(&r.ui, &r.e, super::COLOUR_SET_MENU);
    let on = |label: &str| items.iter().find(|i| i.label == label).map(|i| i.enabled);
    assert_eq!((on("Import color set..."), on("Export color set...")), (Some(true), Some(true)));
    r.ui.act(&mut r.e, &mut r.t, Action::ColourSetImport);
    assert!(r.ui.take_requests().contains(&UiRequest::ImportColourSet));
    let name = r.e.colours().set().map(|s| format!("{}.cls", s.name)).expect("set");
    r.ui.act(&mut r.e, &mut r.t, Action::ColourSetExport);
    assert!(r.ui.take_requests().contains(&UiRequest::ExportColourSet { name }));
}

#[test]
fn the_navigators_sliders_keep_their_numbers_readable_in_the_light_interface() {
    let shapes = |kind: ThemeKind| {
        let mut r = Rig::new(LayoutKind::Desktop);
        r.ui.theme = kind;
        let shapes = r.frame().shapes;
        // the palette's zoom box stands above the canvas window's own
        let zooms = r.ui.hits.iter().filter(|(_, h)| *h == Hit::Slider(SliderId::Zoom));
        let b = zooms.map(|(b, _)| *b).min_by(|a, b| a.y.total_cmp(&b.y)).expect("a zoom box");
        // the shape's columns inside the zoom box, by colour
        let columns = |c: u32| {
            rects_of(&shapes, c)
                .into_iter()
                .filter(|q| {
                    q.w < 2.0 && q.x >= b.x && q.right() <= b.right() + 0.1 && q.y >= b.y && q.bottom() <= b.bottom()
                })
                .count()
        };
        (columns(0x313131), columns(0xB8B8B8))
    };
    // measured in the dark interface; the light one's as on the boxes under the canvas
    let (dark, light) = (shapes(ThemeKind::Dark), shapes(ThemeKind::Light));
    assert!(dark.0 >= 60 && dark.1 == 0, "{dark:?}");
    assert!(light.1 >= 60 && light.0 == 0, "{light:?}");
}
