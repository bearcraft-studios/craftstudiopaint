//! Modifier Key Settings, the Tool Settings palette's lock, and adding sub tools from the
//! defaults and of one's own, driven as the apps drive them.

use super::*;
use crate::modkeys::{self, Process, TempTool};
use crate::touch::HeldKeys;

/// The canvas's middle on the screen.
fn middle(r: &mut Rig) -> (f32, f32) {
    let c = r.ui.canvas_rect();
    (c.x + c.w / 2.0, c.y + c.h / 2.0)
}

/// Choose line `label` of the list `hit` opens.
fn choose(r: &mut Rig, hit: Hit, label: &str) {
    r.click(hit);
    let p = r.ui.popup.as_ref().expect("its list");
    let i = p.items.iter().position(|it| it == label).unwrap_or_else(|| panic!("{label} not in {:?}", p.items));
    r.click(Hit::PopupItem(i as u16));
}

#[test]
fn modifier_key_settings_opens_from_both_menus_and_ok_keeps_a_change() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    // lit in the File menu (Ctrl+Shift+Alt+Y) and the tool group palette's menu
    let line = |r: &Rig, menu: u8| {
        build::menu_items(&r.ui, &r.e, menu)
            .into_iter()
            .find(|i| i.label == "Modifier Key Settings...")
            .expect("its line")
    };
    let file = line(&r, 0);
    assert!(file.enabled && file.action == Some(Action::ModifierKeys(false)));
    assert_eq!(file.keys, "Ctrl+Shift+Alt+Y");
    assert_eq!(menus::shortcut("Y", true, true, true), Some(Action::ModifierKeys(false)));
    let group = line(&r, GROUP_MENU);
    assert!(group.enabled && group.action == Some(Action::ModifierKeys(true)));
    // from the tool group palette: the sub tool in hand's own page (the pencil: a pen's kind)
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(true));
    let pencil = r.e.tools().sub_tool().name.clone();
    match &r.ui.dialog {
        Some(Dialog::ModifierKeys(m)) => {
            assert!(m.tool_page);
            assert_eq!(m.tool, pencil);
            assert_eq!((m.kind.input, m.kind.output), (11, 11));
            assert_eq!(r.ui.dialog.as_ref().map(|d| d.title()), Some("Modifier Key Settings"));
        }
        other => panic!("{other:?}"),
    }
    // the first rows, Select tool, the pages, Reset, OK, Cancel
    for i in 0..5 {
        assert!(r.find(Hit::Choice(ChoiceId::AdjustList(i))).is_some(), "row {i}");
    }
    for hit in [
        Hit::Act(Action::ModifierKeysDetail(modifier_keys::SELECT_TOOL)),
        Hit::Act(Action::ModifierKeysPage(false)),
        Hit::Act(Action::ModifierKeysReset),
        Hit::Act(Action::DialogOk),
        Hit::Act(Action::DialogCancel),
    ] {
        assert!(r.find(hit).is_some(), "{hit:?}");
    }
    let row = |keys: u32| modkeys::ROWS.iter().position(|k| *k == keys).unwrap() as u8;
    let alt_row = row(modkeys::ALT);
    // Alt's list on the pen's page: General, None, its extras, the brush size, another tool; the
    // tool lit. None chosen, then Cancel: nothing kept
    r.click(Hit::Choice(ChoiceId::AdjustList(alt_row)));
    let p = r.ui.popup.as_ref().expect("its list");
    assert_eq!(
        p.items,
        ["General", "None", "Tool aux. operation", "Change brush size", "Change tool temporarily"].map(String::from)
    );
    assert_eq!(p.selected.and_then(|i| p.items.get(i)).map(String::as_str), Some("Change tool temporarily"));
    r.click(Hit::PopupItem(1));
    r.click(Hit::Act(Action::DialogCancel));
    let pen = modkeys::kind_in_hand(&r.e, r.t.mode);
    assert_eq!(r.e.prefs().modifier_keys.process(pen, modkeys::ALT), Process::Tool(TempTool::Eyedropper));
    // again with OK: kept (the tool's own "None")
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(true));
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(alt_row)), "None");
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    assert_eq!(r.e.prefs().modifier_keys.process(pen, modkeys::ALT), Process::None);
    assert_eq!(r.e.prefs().modifier_keys.own(pen, modkeys::ALT), Some(Process::Off));
    // the general page from the File menu: Space made Rotate by its Settings' tool list (the Space
    // rows shown by Refine's Space)
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(false));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ModifierKeys(m)) if !m.tool_page));
    r.click(Hit::Act(Action::ModifierKeysRefine(modkeys::SPACE)));
    r.click(Hit::Act(Action::ModifierKeysDetail(row(modkeys::SPACE))));
    let rotate = match &r.ui.dialog {
        Some(Dialog::ModifierKeys(m)) => m.tree.iter().position(|t| t.name == "Rotate" && t.depth == 1).unwrap(),
        other => panic!("{other:?}"),
    };
    r.ui.scroll.insert(ScrollId::ModifierKeysTools, 10_000.0);
    r.click(Hit::Act(Action::ModifierKeysDetailItem(rotate as u16)));
    r.click(Hit::Act(Action::ModifierKeysDetailAnswer(true)));
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().modifier_keys.process(pen, modkeys::SPACE), Process::Tool(TempTool::Rotate));
}

#[test]
fn the_keys_held_do_what_the_settings_say() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let (x, y) = middle(&mut r);
    // the pencil in hand: Alt and a press take the colour under it, drawing nothing
    r.e.set_colour(craftstudiopaint_engine::colour::Rgba::from_rgb_hex(0x102030));
    r.t.set_keys(&mut r.e, HeldKeys { alt: true, ..HeldKeys::default() });
    r.drag((x, y), (x + 40.0, y));
    assert!(!r.e.can_undo(), "nothing drawn");
    assert_eq!(r.e.colour().rgb_hex(), 0xFFFFFF, "the paper's colour taken");
    // Ctrl + Alt and a drag across: the brush size follows it (a canvas pixel a screen pixel)
    let size = r.e.settings().size_px();
    r.t.set_keys(&mut r.e, HeldKeys { ctrl: true, alt: true, ..HeldKeys::default() });
    r.drag((x, y), (x + 30.0, y));
    let want = size + 30.0 / r.e.zoom();
    assert!((r.e.settings().size_px() - want).abs() < 0.5, "{} against {want}", r.e.settings().size_px());
    assert!(!r.e.can_undo());
    // Alt set to nothing for the pen's kind: Alt and a drag draw
    let pen = modkeys::kind_in_hand(&r.e, r.t.mode);
    let mut p = r.e.prefs().clone();
    p.modifier_keys.set(pen, modkeys::ALT, Process::None);
    r.e.set_prefs(p);
    r.t.set_keys(&mut r.e, HeldKeys { alt: true, ..HeldKeys::default() });
    r.drag((x, y + 30.0), (x + 40.0, y + 30.0));
    assert!(r.e.can_undo(), "drawn");
    // Space given the rotate tool for every tool: Space and a drag round the middle turn the canvas
    let mut p = r.e.prefs().clone();
    p.modifier_keys.set(None, modkeys::SPACE, Process::Tool(TempTool::Rotate));
    r.e.set_prefs(p);
    r.t.set_keys(&mut r.e, HeldKeys { space: true, ..HeldKeys::default() });
    let c = r.e.view_centre();
    let before = r.e.rotation_degrees();
    r.drag((c.x + 60.0, c.y), (c.x, c.y + 60.0));
    assert!((r.e.rotation_degrees() - before).abs() > 45.0, "turned");
    r.t.set_keys(&mut r.e, HeldKeys::default());
}

#[test]
fn reset_asks_first_and_puts_the_shipped_settings_back() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let mut p = r.e.prefs().clone();
    p.modifier_keys.set(None, modkeys::SPACE, Process::None);
    r.e.set_prefs(p);
    r.ui.act(&mut r.e, &mut r.t, Action::ModifierKeys(false));
    r.click(Hit::Act(Action::ModifierKeysReset));
    assert!(matches!(&r.ui.dialog, Some(Dialog::ModifierKeys(m)) if m.asking));
    // the question's Cancel keeps the changes; its OK puts them back (kept only with the dialog's OK)
    r.click(Hit::Act(Action::ModifierKeysResetAnswer(false)));
    assert!(
        matches!(&r.ui.dialog, Some(Dialog::ModifierKeys(m)) if !m.asking && m.keys.general(modkeys::SPACE) == Some(Process::None))
    );
    r.click(Hit::Act(Action::ModifierKeysReset));
    r.click(Hit::Act(Action::ModifierKeysResetAnswer(true)));
    assert_ne!(r.e.prefs().modifier_keys, modkeys::ModifierKeys::default(), "not kept yet");
    r.click(Hit::Act(Action::DialogOk));
    assert_eq!(r.e.prefs().modifier_keys, modkeys::ModifierKeys::default());
    // kept with the preferences only once changed
    assert!(r.e.prefs().to_json().get("modifierKeys").is_none());
    let mut p = r.e.prefs().clone();
    p.modifier_keys.set(Some(modkeys::Kind { input: 11, output: 11, range: 0 }), modkeys::ALT, Process::None);
    let again = crate::prefs::Prefs::from_json(&p.to_json());
    assert_eq!(again.modifier_keys, p.modifier_keys);
}

#[test]
fn select_tool_lists_our_tools_and_their_sub_tools() {
    let r = Rig::new(LayoutKind::Desktop);
    let tree = modifier_keys::tree(&r.e);
    // the palette's tools in its order, each sub tool with its kind
    assert_eq!(tree.first().map(|t| (t.name.as_str(), t.depth)), Some(("Pen", 0)));
    for name in ["Lasso", "Rectangle", "Straight line", "Hand"] {
        assert!(tree.iter().any(|t| t.name == name && t.kind.is_some()), "{name}");
    }
    assert!(tree.iter().filter(|t| t.depth == 0).all(|t| t.kind.is_none()), "a tool has no kind of its own");
    // a sub tool chosen there shows its kind's settings
    let mut d = modifier_keys::ModifierKeysDialog::open(&r.e, r.t.mode, true);
    let lasso = tree.iter().position(|t| t.name == "Lasso").unwrap();
    d.open_detail(None, modkeys::Line::Tool);
    d.detail_tick(lasso);
    d.detail_answer(true);
    assert_eq!(d.tool, "Lasso");
    let shift = modkeys::ROWS.iter().position(|k| *k == modkeys::SHIFT).unwrap() as u8;
    let (items, lit) = d.choices(shift);
    assert_eq!(lit.and_then(|i| items.get(i)).map(String::as_str), Some("Tool aux. operation"));
    d.open_detail(Some(shift), modkeys::Line::Aux);
    let ticked: Vec<String> = d
        .detail_lines()
        .into_iter()
        .zip(d.detail.as_ref().map_or(Vec::new(), |x| x.ticked.clone()))
        .filter(|(_, t)| *t)
        .map(|(n, _)| n)
        .collect();
    assert_eq!(ticked, ["Add to selection"]);
    d.detail_answer(false);
    // a combination it has none for shows the general one, dimmed
    assert_eq!(d.shown(modkeys::SPACE), (vec![Process::Tool(TempTool::Hand)], false));
    assert_eq!(d.kind_text(modkeys::SPACE), "General");
}

#[test]
fn the_tool_settings_palettes_padlock_and_menu_lock_the_sub_tool_in_hand_alone() {
    let mut r = Rig::new(LayoutKind::Desktop);
    // (the tool group and tool settings palettes are tabs of one booth: each brought to the front
    // in turn)
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    let padlock = |r: &mut Rig| {
        let b = r.rect(Hit::Act(Action::LockSubTool));
        r.frame()
            .shapes
            .iter()
            .find_map(|s| match s {
                Shape::Glyph { icon, x, y, .. } if b.contains(*x, *y) => Some(*icon),
                _ => None,
            })
            .expect("its picture")
    };
    assert_eq!(padlock(&mut r), Icon::Unlocked);
    // two rows ticked: the padlock locks the one in hand alone
    let hand = r.e.tools().group().unwrap().selected;
    let other = (hand + 1) % r.e.tools().group().unwrap().sub_tools.len();
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    r.ui.act(&mut r.e, &mut r.t, Action::SubToolChecks);
    r.click(Hit::SubToolCheck(other as u16));
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    r.click(Hit::Act(Action::LockSubTool));
    let g = r.e.tools().group().unwrap();
    assert!(g.sub_tools[hand].is_locked() && !g.sub_tools[other].is_locked());
    assert_eq!(padlock(&mut r), Icon::Lock);
    // changed while locked, chosen again: back as locked
    let size = r.e.settings().size_px();
    r.e.set_brush_size(size * 2.0);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    r.click(Hit::SubTool(other as u16));
    r.click(Hit::SubTool(hand as u16));
    assert!((r.e.settings().size_px() / size - 1.0).abs() < 0.01);
    r.ui.show_palette(&mut r.e, Palette::ToolSettings);
    // the palette's menu: Lock ticked; pressed, unlocked
    assert!(r.find(Hit::MenuTitle(SETTINGS_MENU)).is_some(), "the palette's menu button");
    let items = build::menu_items(&r.ui, &r.e, SETTINGS_MENU);
    let words: Vec<&str> = items.iter().map(|i| if i.separator { "|" } else { i.label.as_str() }).collect();
    assert_eq!(
        words,
        [
            "Lock",
            "Reset to default",
            "Save as default",
            "|",
            "Show category",
            "Show stroke preview",
            "Show command bar",
            "|",
            "Hide Tool Settings palette",
            "Show Tool Group palette",
            "Show Brush Size palette"
        ]
    );
    let lock = items.iter().find(|i| i.label == "Lock").unwrap();
    assert!(lock.enabled && lock.checked && lock.action == Some(Action::LockSubTool));
    r.ui.act(&mut r.e, &mut r.t, Action::LockSubTool);
    assert!(!r.e.tools().sub_tool().is_locked());
    assert_eq!(padlock(&mut r), Icon::Unlocked);
    // a tool that isn't the tool set's (the hand): no padlock to press, Lock greyed
    let slot = palettes::SLOTS.iter().position(|s| s.name == "Move").unwrap() as u8;
    r.click(Hit::Tool(slot));
    r.frame();
    assert!(!r.ui.hits.iter().any(|(_, h)| *h == Hit::Act(Action::LockSubTool)));
    let items = build::menu_items(&r.ui, &r.e, SETTINGS_MENU);
    assert!(!items.iter().find(|i| i.label == "Lock").unwrap().enabled);
}

#[test]
fn add_from_default_and_create_custom_tool_add_a_sub_tool_from_the_group_menu() {
    let mut r = Rig::new(LayoutKind::Desktop);
    r.ui.show_palette(&mut r.e, Palette::ToolGroup);
    assert!(r.e.select_tool_named("Brush"));
    r.ui.follow_tool(&r.e, &mut r.t);
    let line = |r: &Rig, label: &str| {
        build::menu_items(&r.ui, &r.e, GROUP_MENU).into_iter().find(|i| i.label == label).expect(label)
    };
    let add = line(&r, "Add from default...");
    assert!(add.enabled && add.action == Some(Action::AddFromDefault));
    let create = line(&r, "Create custom tool(N)...");
    assert!(create.enabled && create.action == Some(Action::CreateCustomTool));
    // Add from default: the group in hand's defaults shown, OK greyed until one is chosen
    let n = r.e.tools().group().unwrap().sub_tools.len();
    r.ui.act(&mut r.e, &mut r.t, Action::AddFromDefault);
    let first = match &r.ui.dialog {
        Some(Dialog::AddDefault(a)) => {
            assert_eq!(a.groups.len(), r.e.tools().tool().unwrap().groups.len());
            assert_eq!(a.groups[a.group].0, r.e.tools().group().unwrap().origin);
            a.names()[0].clone()
        }
        other => panic!("{other:?}"),
    };
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.title()), Some("Add from default"));
    assert!(r.find(Hit::Act(Action::DialogOk)).is_none(), "OK greyed");
    // another group's list, its first sub tool chosen and added: at the end, chosen
    let other = match &r.ui.dialog {
        Some(Dialog::AddDefault(a)) => a.groups[if a.group == 0 { 1 } else { 0 }].0.clone(),
        other => panic!("{other:?}"),
    };
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(tool_materials::DEFAULT_GROUP_LIST)), &other);
    let second = match &r.ui.dialog {
        Some(Dialog::AddDefault(a)) => a.names()[0].clone(),
        other => panic!("{other:?}"),
    };
    assert_ne!(second, first);
    r.click(Hit::Act(Action::DefaultSubTool(0)));
    r.click(Hit::Act(Action::DialogOk));
    assert!(r.ui.dialog.is_none());
    let g = r.e.tools().group().unwrap();
    assert_eq!((g.sub_tools.len(), g.selected), (n + 1, n));
    assert_eq!(r.e.tools().sub_tool().origin, second);
    // Create custom tool: the settings dialog titled so, its name all selected, Output process a list
    r.ui.act(&mut r.e, &mut r.t, Action::CreateCustomTool);
    assert_eq!(r.ui.dialog.as_ref().map(|d| d.title()), Some("Create custom tool"));
    let f = r.frame().field.expect("its field");
    assert_eq!((f.select_from, f.select_to), (0, tool_materials::CUSTOM_NAME.chars().count() as u32));
    r.ui.set_field_text(&mut r.e, "My eraser".to_owned());
    r.ui.field_done(&mut r.e, true);
    choose(&mut r, Hit::Choice(ChoiceId::AdjustList(tool_materials::CUSTOM_OUTPUT_LIST)), "Eraser");
    r.click(Hit::Act(Action::DialogOk));
    let s = r.e.tools().sub_tool();
    assert_eq!((s.name.as_str(), s.settings.kind), ("My eraser", craftstudiopaint_engine::subtool::ToolKind::Eraser));
    assert!(s.is_custom());
    assert_eq!(r.e.tools().group().unwrap().sub_tools.len(), n + 2);
    // the tools laying no strokes: Create custom tool greyed
    assert!(r.e.select_tool_named("Fill"));
    r.ui.follow_tool(&r.e, &mut r.t);
    assert!(!line(&r, "Create custom tool(N)...").enabled);
    assert!(line(&r, "Add from default...").enabled);
}
