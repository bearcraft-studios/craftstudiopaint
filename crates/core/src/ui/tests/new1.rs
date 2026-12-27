//! The New dialog's Unit, Record timelapse and Preset lists: the units it lists with the canvas's
//! size shown in each, and the timelapse's choices, as read from the dialog's strings in the tablet
//! app's interface resource (the same in both versions read); the illustration's presets as read
//! from the tablet app's library (5.2.1).

use super::*;

/// The New dialog's width and height fields as shown, and the pixels OK would make.
fn sides(r: &Rig) -> (String, String, u32, u32) {
    match r.ui.dialog.as_ref() {
        Some(d @ Dialog::NewCanvas(n)) => {
            (d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight), n.width, n.height)
        }
        d => panic!("{d:?}"),
    }
}

fn pick(r: &mut Rig, list: ChoiceId, i: u16) {
    r.click(Hit::Choice(list));
    r.click(Hit::PopupItem(i));
    assert!(r.ui.popup.is_none(), "{list:?} closed");
}

fn type_in(r: &mut Rig, id: FieldId, text: &str) {
    r.click(Hit::Field(id));
    r.ui.set_field_text(&mut r.e, text.into());
    r.ui.field_done(&mut r.e, true);
}

/// Words `text` drawn inside `b`, and their colour.
fn words_in(shapes: &[Shape], b: R, text: &str) -> Option<u32> {
    shapes.iter().rev().find_map(|s| match s {
        Shape::Text { x, y, w, h, text: t, colour, .. }
            if t == text
                && x + w / 2.0 > b.x
                && x + w / 2.0 < b.right()
                && y + h / 2.0 > b.y
                && y + h / 2.0 < b.bottom() =>
        {
            Some(colour & 0xFF_FFFF)
        }
        _ => None,
    })
}

#[test]
fn the_new_dialogs_unit_list_shows_the_size_in_each_unit_it_lists_and_keeps_the_pixels() {
    // read (the New dialog's strings in the tablet app's interface resource, the same in 5.1.4 and
    // 5.2.1): the Unit list cm, mm, in, px, pt, px at first (measured); the length table's counts to
    // the inch: cm 2.54, mm 25.4, inch 1, point 72; other units than px to hundredths (the dialog's
    // range messages give them so)
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let text = r.ui.theme().colours().text & 0xFF_FFFF;
        let unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
        assert_eq!(words_in(&r.frame().shapes, unit, "px"), Some(text), "px, lit ({tablet})");
        r.click(Hit::Choice(ChoiceId::NewUnit));
        let listed = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected));
        let want: Vec<String> = ["cm", "mm", "in", "px", "pt"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(listed, Some((want, Some(3))), "{tablet}");
        r.click(Hit::PopupItem(0));
        // 1600 x 1200 px at 72 dpi in centimetres, the pixels kept
        assert_eq!(sides(&r), ("56.44".into(), "42.33".into(), 1600, 1200), "{tablet}");
        assert_eq!(words_in(&r.frame().shapes, unit, "cm"), Some(text), "cm in the box");
        let width = r.rect(Hit::Field(FieldId::DialogWidth));
        assert_eq!(words_in(&r.frame().shapes, width, "56.44"), Some(text), "the field shows it");
        // a typed length kept as typed, its pixels at the resolution
        type_in(&mut r, FieldId::DialogWidth, "10");
        assert_eq!(sides(&r), ("10.00".into(), "42.33".into(), 283, 1200));
        // another resolution keeps the lengths
        pick(&mut r, ChoiceId::DialogDpi, 2);
        assert_eq!(sides(&r), ("10.00".into(), "42.33".into(), 1181, 5000));
        // the other units show the same lengths; px the pixels again
        for (k, w, h) in
            [(1, "100.00", "423.33"), (2, "3.94", "16.67"), (4, "283.46", "1200.00"), (0, "10.00", "42.33")]
        {
            pick(&mut r, ChoiceId::NewUnit, k);
            assert_eq!(sides(&r), (w.into(), h.into(), 1181, 5000), "unit {k}");
        }
        pick(&mut r, ChoiceId::NewUnit, 3);
        assert_eq!(sides(&r), ("1181".into(), "5000".into(), 1181, 5000));
        r.click(Hit::Act(Action::DialogSwap));
        assert_eq!(sides(&r), ("5000".into(), "1181".into(), 5000, 1181));
        // a named size in millimetres: its own, a typed resolution keeping them
        pick(&mut r, ChoiceId::NewUnit, 1);
        pick(&mut r, ChoiceId::DialogSize, 3);
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2480, 3508), "A4 at 300 dpi");
        type_in(&mut r, FieldId::DialogDpi, "350");
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2894, 4093), "A4 at 350 dpi");
        // a typed length past the canvas's limit shows the limit's
        type_in(&mut r, FieldId::DialogHeight, "5000");
        assert_eq!(dialog::NEW_MAX_SIDE, 20_000);
        assert_eq!(sides(&r), ("210.00".into(), "1451.43".into(), 2894, 20_000));
        type_in(&mut r, FieldId::DialogHeight, "297");
        // OK: the canvas in pixels, the unit kept for the next New
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.e.canvas_size(), r.e.document().dpi), ((2894, 4093), 350));
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        assert_eq!(sides(&r), ("210.00".into(), "297.00".into(), 2894, 4093), "the next New in mm");
    }
}

#[test]
fn the_new_dialogs_width_and_height_go_from_1_to_20000_px() {
    // read (the tablet app's library: New's check of the size, 1 to 20000 px outside the smallest
    // edition) and captured on the phone; the same dialog on the desktop (GUESS: the same check)
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        type_in(&mut r, FieldId::DialogWidth, "25000");
        type_in(&mut r, FieldId::DialogHeight, "1");
        assert_eq!(sides(&r), ("20000".into(), "1".into(), 20_000, 1), "{tablet}");
        type_in(&mut r, FieldId::DialogHeight, "20000");
        assert_eq!(sides(&r), ("20000".into(), "20000".into(), 20_000, 20_000));
        // a named size at a high resolution: within it too (A4 at 2000 dpi: 16535 x 23386 px)
        pick(&mut r, ChoiceId::DialogSize, 3);
        type_in(&mut r, FieldId::DialogDpi, "2000");
        assert_eq!(sides(&r), ("16535".into(), "20000".into(), 16_535, 20_000), "{tablet}");
    }
}

#[test]
fn the_tablet_apps_new_dialog_unit_and_timelapse_lists_open_as_its_others() {
    // GUESS (neither captured open): as New's size and resolution lists (measured): the panel from
    // the box's left rim, 2 px wider, rows 50 px apart from 2 px in, the chosen lit 3 px in and a
    // pixel in from its row, the box rimmed white while it shows. Read: Unit's five units (the box
    // 1438-1562 px, measured); Record timelapse's Off, Prioritize quality, Prioritize file size
    // (its words and Off lit, measured in `75-new`)
    let mut r = Rig::tablet(640.0, 984.8);
    r.ui.dialog = Some(Dialog::new_canvas("x", None));
    let text = r.ui.theme().colours().text & 0xFF_FFFF;
    let d = r.ui.dialog.as_ref().expect("the dialog").rect_on(r.ui.area, 0.0, true);
    let unit = r.rect(Hit::Choice(ChoiceId::NewUnit));
    let across = |b: R| (((b.x - d.x) * 2.5).round(), ((b.right() - d.x) * 2.5).round());
    assert_eq!(across(unit), (1438.0, 1563.0), "the unit's box as measured");
    for (list, rows, lit) in
        [(ChoiceId::NewUnit, 5.0, 3.0), (ChoiceId::NewTimelapse, 3.0, 0.0), (ChoiceId::NewPreset, 16.0, 8.0)]
    {
        let b = r.rect(Hit::Choice(list));
        r.click(Hit::Choice(list));
        let shapes = r.frame().shapes;
        let w = (b.w * 2.5).round();
        let at = |x: f32, y: f32| {
            draw::colour_at(&shapes, b.x + (x + 0.5) / 2.5, b.bottom() + (y + 0.5) / 2.5, 0xFFFFFF) & 0xFF_FFFF
        };
        let foot = 2.0 + 50.0 * rows + 1.0;
        let row = 2.0 + 50.0 * lit;
        for (x, y, want, what) in [
            (0.0, 20.0, 0x383838, "the left rim"),
            (w + 1.0, 20.0, 0x383838, "the right rim, 2 px past the box's"),
            (w, 20.0, 0x3F3F3F, "inside it"),
            (20.0, foot, 0x383838, "the foot's rim"),
            (20.0, foot - 1.0, 0x3F3F3F, "over it"),
            (20.0, row, 0x3F3F3F, "the chosen row's first pixel"),
            (20.0, row + 1.0, 0x606A80, "the chosen row lit"),
            (2.0, row + 20.0, 0x3F3F3F, "beside it"),
            (3.0, row + 20.0, 0x606A80, "3 px in"),
            (0.0, -20.0, 0xFFFFFF, "the box rimmed white"),
        ] {
            assert_eq!(at(x, y), want, "{list:?}: {what} ({x}, {y})");
        }
        r.click(Hit::PopupItem(0));
    }
    // Record timelapse's words and Off lit, as measured
    let b = r.rect(Hit::Choice(ChoiceId::NewTimelapse));
    let shapes = r.frame().shapes;
    assert_eq!(words_in(&shapes, b, "Off"), Some(text), "Off lit");
    let lit = shapes.iter().any(
        |s| matches!(s, Shape::Text { text: t, colour, .. } if t == "Record timelapse:" && colour & 0xFF_FFFF == text),
    );
    assert!(lit, "Record timelapse: lit");
    // its list's words; the one chosen shows
    r.click(Hit::Choice(ChoiceId::NewTimelapse));
    let listed = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected));
    let want: Vec<String> = dialog::NEW_TIMELAPSE.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(listed, Some((want, Some(0))));
    assert_eq!(dialog::NEW_TIMELAPSE, ["Off", "Prioritize quality", "Prioritize file size"]);
    r.click(Hit::PopupItem(2));
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.timelapse == 2), "{:?}", r.ui.dialog);
    let shapes = r.frame().shapes;
    assert_eq!(words_in(&shapes, b, "Prioritize file size"), Some(text));
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(_))), "{:?}", r.ui.dialog);
}

/// The dialog's resolution, unit and size list's choice.
fn dpi_unit_size(r: &Rig) -> (u32, usize, usize) {
    match r.ui.dialog.as_ref() {
        Some(Dialog::NewCanvas(n)) => (n.dpi, n.unit, n.size),
        d => panic!("{d:?}"),
    }
}

#[test]
fn the_new_dialogs_preset_box_names_the_preset_the_values_match_and_its_list_sets_them() {
    // read (the tablet app's library, 5.2.1): the illustration's list in the stock size sets' order,
    // the screen's size and square, the nine screen sizes, Postcard, the sticker and the animated
    // stickers; each with its unit and resolution (72 dpi; Postcard millimetres at 350 dpi).
    // Measured: UXGA (1600 x 1200px) lit at the default 1600 x 1200 px, 72 dpi. GUESS: the screen's
    // two from the window's pixels (the square its shorter side), a chosen preset's unit taken, the
    // box naming whichever preset the values match, else Custom
    for tablet in [true, false] {
        let mut r = if tablet { Rig::tablet(640.0, 984.8) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let text = r.ui.theme().colours().text & 0xFF_FFFF;
        let preset = r.rect(Hit::Choice(ChoiceId::NewPreset));
        let named = |r: &mut Rig, name: &str| words_in(&r.frame().shapes, preset, name);
        assert_eq!(named(&mut r, "UXGA (1600 x 1200px)"), Some(text), "UXGA lit ({tablet})");
        // Add to presets beside it, lit (measured): opens its dialog (see `presets1`), Cancel closes it
        r.frame();
        let mid = preset.y + preset.h / 2.0;
        let add = Hit::Toggle(ToggleId::NewPreset(super::super::new_presets::ADD));
        let save =
            r.ui.hits.iter().find(|(b, h)| *h == add && b.x >= preset.right() && (b.y + b.h / 2.0 - mid).abs() < 2.0);
        let save = save.map(|(b, _)| *b).expect("the Add to presets button answers");
        r.click_at(save.x + save.w / 2.0, save.y + save.h / 2.0);
        assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.user.add.is_some()), "{:?}", r.ui.dialog);
        r.click(Hit::Act(Action::DialogCancel));
        assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if n.user.add.is_none()), "{:?}", r.ui.dialog);
        r.click(Hit::Choice(ChoiceId::NewPreset));
        let listed = r.ui.popup.as_ref().map(|p| (p.items.clone(), p.selected));
        let (w, h) = if tablet { (640, 985) } else { (1707, 1019) };
        let side = w.min(h);
        let mut want = vec![format!("Screen size ({w} x {h}px)"), format!("Square ({side} x {side}px)")];
        want.extend(
            [
                "SVGA (800 x 600px)",
                "XGA (1024 x 768px)",
                "WXGA + (1440 x 900px)",
                "SXGA (1280 x 1024px)",
                "WSXGA + (1680 x 1050px)",
                "UXGA (1600 x 1200px)",
                "FHD (1920 x 1080px)",
                "WUXGA (1920 x 1200px)",
                "4K (3840 x 2160px)",
                "Postcard (100 x 148mm)",
                "Sticker size (370 x 320px)",
                "Animated sticker (APNG) x 1 (320 x 270px)",
                "Animated sticker (APNG) x 2 (640 x 540px)",
            ]
            .map(String::from),
        );
        assert_eq!(listed, Some((want, Some(7))), "{tablet}");
        // FHD: its pixels at 72 dpi in px, named in the box
        r.click(Hit::PopupItem(8));
        assert_eq!(sides(&r), ("1920".into(), "1080".into(), 1920, 1080));
        assert_eq!(dpi_unit_size(&r), (72, dialog::NEW_UNIT_PX, dialog::SIZES.len() - 1));
        assert_eq!(named(&mut r, "FHD (1920 x 1080px)"), Some(text), "FHD named");
        // Postcard: 100 x 148 mm at 350 dpi, in mm, the size list's Postcard
        pick(&mut r, ChoiceId::NewPreset, 11);
        assert_eq!(sides(&r), ("100.00".into(), "148.00".into(), 1378, 2039), "Postcard ({tablet})");
        let postcard = dialog::SIZES.iter().position(|s| s.0 == "Postcard").expect("Postcard");
        assert_eq!(dpi_unit_size(&r), (350, dialog::NEW_UNIT_MM, postcard));
        assert_eq!(named(&mut r, "Postcard (100 x 148mm)"), Some(text));
        let size = r.rect(Hit::Choice(ChoiceId::DialogSize));
        assert_eq!(words_in(&r.frame().shapes, size, "Postcard"), Some(text), "the size list's Postcard");
        // a typed width matches none: Custom, still lit
        pick(&mut r, ChoiceId::NewUnit, 3);
        type_in(&mut r, FieldId::DialogWidth, "1601");
        assert_eq!(named(&mut r, "Custom"), Some(text), "Custom ({tablet})");
        r.click(Hit::Choice(ChoiceId::NewPreset));
        assert_eq!(r.ui.popup.as_ref().map(|p| p.selected), Some(None), "none lit");
        r.click(Hit::PopupItem(0));
        // the screen's size and its square
        assert_eq!(sides(&r), (w.to_string(), h.to_string(), w, h), "the screen ({tablet})");
        pick(&mut r, ChoiceId::NewPreset, 1);
        assert_eq!(sides(&r), (side.to_string(), side.to_string(), side, side), "its square");
        // OK and the next New: the chosen preset named again
        pick(&mut r, ChoiceId::NewPreset, 8);
        r.click(Hit::Act(Action::DialogOk));
        assert_eq!((r.e.canvas_size(), r.e.document().dpi), ((1920, 1080), 72));
        r.ui.act(&mut r.e, &mut r.t, Action::New);
        let preset = r.rect(Hit::Choice(ChoiceId::NewPreset));
        assert_eq!(words_in(&r.frame().shapes, preset, "FHD (1920 x 1080px)"), Some(text), "kept ({tablet})");
    }
}

/// A canvas the device's memory can't hold isn't made: New, Change Canvas Size and Change Image
/// Resolution say so and stay as they were typed.
#[test]
fn a_canvas_too_large_for_the_device_is_told_and_not_made() {
    let told = |r: &Rig| matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("20000 x 20000"));
    let mut r = Rig::tablet(1200.0, 800.0);
    r.ui.device_memory = Some(3 << 30);
    r.ui.act(&mut r.e, &mut r.t, Action::New);
    let set = |r: &mut Rig, w: u32, h: u32| match r.ui.dialog.as_mut() {
        Some(Dialog::NewCanvas(n)) => (n.width, n.height) = (w, h),
        Some(Dialog::CanvasSize(c)) => (c.width, c.height) = (w, h),
        d => panic!("{d:?}"),
    };
    let ok = |r: &mut Rig| r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    set(&mut r, 20_000, 20_000);
    ok(&mut r);
    assert!(told(&r), "{:?}", r.ui.dialog);
    assert_eq!(r.e.document().size(), (1600, 1200));
    // its OK gives New back as it was; a size the device holds is made
    ok(&mut r);
    assert!(matches!(&r.ui.dialog, Some(Dialog::NewCanvas(n)) if (n.width, n.height) == (20_000, 20_000)));
    set(&mut r, 6071, 8598);
    ok(&mut r);
    assert_eq!((r.ui.dialog.is_none(), r.e.document().size()), (true, (6071, 8598)));
    r.ui.act(&mut r.e, &mut r.t, Action::CanvasSize);
    set(&mut r, 20_000, 20_000);
    ok(&mut r);
    assert!(told(&r), "{:?}", r.ui.dialog);
    ok(&mut r);
    // on a device with less memory yet a canvas may always be made smaller
    r.ui.device_memory = Some(1 << 30);
    set(&mut r, 6000, 8500);
    ok(&mut r);
    assert_eq!(r.e.document().size(), (6000, 8500));
    r.ui.act(&mut r.e, &mut r.t, Action::ImageResolution);
    let Some(Dialog::Resolution(d)) = r.ui.dialog.as_mut() else { panic!("{:?}", r.ui.dialog) };
    d.height = 17_000;
    ok(&mut r);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if m.contains("12000 x 17000")), "{:?}", r.ui.dialog);
}

/// New on a screen lower than it is (a tablet on its side, a laptop): Record timelapse stays in the
/// dialog, under everything else, and what doesn't fit of the comic's and the animation's form scrolls
/// into it.
#[test]
fn new_keeps_all_its_rows_on_a_low_screen() {
    let lapse = Hit::Choice(ChoiceId::NewTimelapse);
    for (tablet, w, h) in [(true, 1138.0, 711.0), (true, 1024.0, 640.0), (false, 1280.0, 672.0), (false, 1366.0, 728.0)]
    {
        let mut r = if tablet { Rig::tablet(w, h) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
        for properties in [false, true] {
            let what = format!("{w} x {h}, tablet {tablet}, properties {properties}");
            let d =
                if properties { Dialog::canvas_properties(r.e.document(), 0) } else { Dialog::new_canvas("x", None) };
            r.ui.dialog = Some(d);
            let row = r.rect(lapse);
            assert!(row.h > 17.0 && row.bottom() <= h - 2.0, "{what}: {row:?}");
            let foot = dialog::NEW_ANIMATION_NOTE[1];
            let shapes = r.frame().shapes;
            let at = |words: &str| {
                let found = shapes.iter().find_map(|s| match s {
                    Shape::Text { text, y, h, .. } if text == words => Some((*y, *y + *h)),
                    _ => None,
                });
                found.unwrap_or_else(|| panic!("{what}: no {words}"))
            };
            assert!(at(foot).1 < row.y, "{what}: the note runs into the timelapse's row");
            let order = ["Embedded profile:", "About color profiles", "Create animated illustration", foot];
            for pair in order.windows(2) {
                assert!(at(pair[0]).0 + 10.0 < at(pair[1]).0, "{what}: {pair:?}");
            }
        }
        // the animation's and the comic's forms: all of them comes up by the wheel
        r.ui.dialog = Some(Dialog::new_canvas("x", None));
        r.ui.act(&mut r.e, &mut r.t, Action::Anim(animation::AnimAction::NewKind(5)));
        assert!(r.rect(lapse).bottom() <= h - 2.0, "{w} x {h}: the animation's timelapse");
        for comic in [false, true] {
            if comic {
                r.ui.act(&mut r.e, &mut r.t, Action::Story(story::StoryAction::Kind(2)));
            }
            r.frame();
            for _ in 0..40 {
                r.ui.wheel(w / 2.0, h / 2.0, -1.0);
            }
            let (all, view) = r.ui.extents[&ScrollId::StoryDialog];
            let gone = r.ui.scroll[&ScrollId::StoryDialog];
            assert!((gone - (all - view)).abs() < 0.5 && gone > 100.0, "{w} x {h}, comic {comic}: {gone}");
        }
    }
}

/// A notice or a question longer than the screen is wide is read whole: it goes on in more lines, all
/// inside its box and clear of its buttons.
#[test]
fn a_long_notice_is_read_whole() {
    let long = opening::unopened("A drawing with a rather long name, kept twice (2).craft", "", true);
    for (tablet, w, h) in [(true, 1138.0, 711.0), (true, 640.0, 1024.0), (false, 1280.0, 672.0)] {
        let mut r = if tablet { Rig::tablet(w, h) } else { Rig::new(LayoutKind::Desktop) };
        r.ui.set_window(&mut r.e, w, h, 1.0, [0.0; 4]);
        for d in [Dialog::Message(long.clone()), Dialog::ChangedOutside { why: long.clone(), work: false }] {
            let button = if matches!(d, Dialog::Message(_)) { Action::DialogOk } else { Action::DialogDiscard };
            r.ui.dialog = Some(d.clone());
            let foot = r.rect(Hit::Act(button));
            let bounds = d.rect_on(r.ui.area, r.ui.dialog_lift(), tablet);
            let (mut said, mut low) = (Vec::new(), 0.0_f32);
            for s in r.frame().shapes {
                if let Shape::Text { x, y, w, h, text, size, align, .. } = s
                    && !text.is_empty()
                    && long.contains(&text)
                {
                    let wide = build::text_width(&text, size);
                    let left = if align == Align::Centre { x + (w - wide) / 2.0 } else { x };
                    assert!(left >= bounds.x && left + wide <= bounds.right(), "{w}: {text} is cut off");
                    low = low.max(y + h / 2.0 + size / 2.0);
                    said.push(text);
                }
            }
            assert_eq!(said.join(" "), long, "{w}, tablet {tablet}");
            assert!(low <= foot.y, "{w}, tablet {tablet}: {low} runs into {foot:?}");
        }
    }
    // a short one as it was: one line
    let d = Dialog::Message("Saved.".to_owned());
    let area = R::new(0.0, 0.0, 1138.0, 711.0);
    assert_eq!((d.rect_on(area, 0.0, true).w, d.rect_on(area, 0.0, true).h), (380.0, 150.0));
}
