//! The editor's interface in egui: the bar across the top, the tool panel down the right with the
//! layer panel under it, and the canvas between, which hands its pointers and keys to the core.
//! The bar's buttons, the panels' rows, their sizes and colours come from the core (`chrome`,
//! `panels`, `layers`); what each one does is the core's.

use craftstudiopaint_core::{Bar, Control, HeldKeys, LayerPanel, Phase, PointerEvent, PointerKind, Session};
use craftstudiopaint_core::{chrome, panels};
use egui::{Align2, Color32, FontId, Pos2, Rect, Sense, Ui, pos2, vec2};

pub fn c(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// What the interface itself keeps: the pointers held on the canvas.
#[derive(Default)]
pub struct UiState {
    /// The mouse's button is held on the canvas.
    mouse_down: bool,
    /// Touches (and pens) held on the canvas.
    touches: Vec<u64>,
    held: HeldKeys,
}

pub fn editor(ui: &mut Ui, session: &Session, state: &mut UiState) {
    let screen = ui.max_rect();
    let ppp = ui.ctx().pixels_per_point();
    // the core fits the canvas below its bar
    session.set_viewport(screen.width() * ppp, screen.height() * ppp, ppp, 0.0, 0.0, 0.0, 0.0);
    let layout = session.bar();
    let bar = Rect::from_min_size(screen.min, vec2(screen.width(), layout.height));
    let panel = Rect::from_min_max(pos2(screen.right() - panels::PANEL_WIDTH, bar.bottom()), screen.max);
    let canvas = Rect::from_min_max(pos2(screen.left(), bar.bottom()), pos2(panel.left(), screen.bottom()));
    keys(ui, session, state);
    canvas_input(ui, session, state, canvas, ppp);
    top_bar(ui, session, bar, layout);
    let split = panel.top() + panel.height() * panels::TOOL_SHARE;
    tool_panel(ui, session, Rect::from_min_max(panel.min, pos2(panel.right(), split)));
    layer_panel(ui, session, Rect::from_min_max(pos2(panel.left(), split), panel.max));
    // a stroke spraying while the pen is held still wants frames
    if session.tick() {
        ui.ctx().request_repaint();
    }
}

/// The tool panel: the tools, the chosen tool's groups and sub tools, and the sub tool's settings,
/// as the core lists them.
fn tool_panel(ui: &mut Ui, session: &Session, rect: Rect) {
    ui.painter().rect_filled(rect, 0, c(panels::BACKGROUND));
    ui.painter().line_segment([rect.left_top(), rect.left_bottom()], (1.0, c(panels::DIVIDER)));
    let list = session.tool_panel();
    let rows = session.property_rows();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(8.0)), |ui| {
        ui.visuals_mut().override_text_color = Some(c(chrome::TEXT));
        ui.visuals_mut().selection.bg_fill = c(panels::SELECTED);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (i, t) in list.tools.iter().enumerate() {
                    if ui.selectable_label(t.selected, &t.name).clicked() {
                        session.select_tool(i as u32);
                    }
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                for (i, g) in list.groups.iter().enumerate() {
                    if ui.selectable_label(g.selected, &g.name).clicked() {
                        session.select_group(i as u32);
                    }
                }
            });
            for (i, s) in list.sub_tools.iter().enumerate() {
                let r = ui.add_sized(
                    [ui.available_width(), panels::ROW_HEIGHT],
                    egui::Button::selectable(s.selected, s.name.as_str()),
                );
                if r.clicked() {
                    session.select_sub_tool(i as u32);
                }
            }
            ui.separator();
            for row in rows {
                property(ui, session, row);
            }
            if ui.button("Reset to default").clicked() {
                session.reset_sub_tool();
            }
        });
    });
}

/// The layer panel: the chosen layer's mode and opacity, the buttons, and the layers top first.
fn layer_panel(ui: &mut Ui, session: &Session, rect: Rect) {
    ui.painter().rect_filled(rect, 0, c(panels::BACKGROUND));
    ui.painter().line_segment([rect.left_top(), rect.right_top()], (1.0, c(panels::DIVIDER)));
    ui.painter().line_segment([rect.left_top(), rect.left_bottom()], (1.0, c(panels::DIVIDER)));
    let p: LayerPanel = session.layer_panel();
    let inner = rect.shrink(8.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.set_max_width(inner.width());
        ui.visuals_mut().override_text_color = Some(c(chrome::TEXT));
        ui.visuals_mut().selection.bg_fill = c(panels::SELECTED);
        // the mode's list and the opacity's number take their room; the slider the rest
        ui.spacing_mut().slider_width = (inner.width() - 110.0 - 90.0).max(40.0);
        ui.horizontal(|ui| {
            let mut mode = p.mode as usize;
            let shown = p.modes.get(mode).cloned().unwrap_or_default();
            egui::ComboBox::from_id_salt("layer mode").selected_text(shown).width(110.0).show_ui(ui, |ui| {
                for (i, m) in p.modes.iter().enumerate() {
                    ui.selectable_value(&mut mode, i, m);
                }
            });
            if mode != p.mode as usize {
                session.set_layer_mode(mode as u32);
            }
            let mut opacity = p.opacity;
            let slider = egui::Slider::new(&mut opacity, 0.0..=100.0).step_by(1.0).fixed_decimals(0).suffix(" %");
            if ui.add(slider).changed() {
                session.set_layer_opacity(opacity);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for b in &p.buttons {
                if ui.add_enabled(b.enabled, egui::Button::selectable(b.on, b.label.as_str())).clicked() {
                    session.layer_action(b.action);
                }
            }
        });
        // the chosen text layer's text
        if let Some(text) = &p.text {
            let mut edited = text.clone();
            let field = egui::TextEdit::multiline(&mut edited).desired_rows(2).desired_width(f32::INFINITY);
            if ui.add(field).changed() {
                session.set_layer_text(edited);
            }
        }
        ui.separator();
        egui::ScrollArea::vertical().id_salt("layers").auto_shrink([false, false]).show(ui, |ui| {
            for row in &p.rows {
                ui.horizontal(|ui| {
                    ui.add_space(row.depth as f32 * panels::LAYER_INDENT);
                    let mut visible = row.visible;
                    if ui.checkbox(&mut visible, "").changed() {
                        session.set_layer_visible(row.id, visible);
                    }
                    if row.folder {
                        let arrow = if row.open { "v" } else { ">" };
                        if ui.small_button(arrow).clicked() {
                            session.set_folder_open(row.id, !row.open);
                        }
                    }
                    let text = if row.flags.is_empty() {
                        format!("{}\n{}", row.summary, row.name)
                    } else {
                        format!("{}  {}\n{}", row.summary, row.flags, row.name)
                    };
                    let r = ui.add_sized(
                        [ui.available_width(), panels::LAYER_ROW_HEIGHT],
                        egui::Button::selectable(row.selected, text),
                    );
                    if r.clicked() {
                        session.select_layer(row.id);
                    }
                });
            }
        });
    });
}

/// One row of the sub tool's settings.
fn property(ui: &mut Ui, session: &Session, row: craftstudiopaint_core::PropertyRow) {
    ui.label(&row.label);
    match row.control {
        Control::Slider { min, max, step, value, unit, log } => {
            let mut v = value;
            let slider = egui::Slider::new(&mut v, min..=max).step_by(f64::from(step)).logarithmic(log).suffix(unit);
            if ui.add_sized([ui.available_width(), 20.0], slider).changed() {
                session.set_property(row.item, v);
            }
        }
        Control::Toggle { on } => {
            let mut v = on;
            if ui.checkbox(&mut v, "").changed() {
                session.set_property(row.item, if v { 1.0 } else { 0.0 });
            }
        }
        Control::Choice { options, selected } => {
            let mut v = selected as usize;
            let shown = options.get(v).cloned().unwrap_or_default();
            egui::ComboBox::from_id_salt(("property", row.item)).selected_text(shown).show_ui(ui, |ui| {
                for (i, o) in options.iter().enumerate() {
                    ui.selectable_value(&mut v, i, o);
                }
            });
            if v != selected as usize {
                session.set_property(row.item, v as f32);
            }
        }
    }
    ui.add_space(4.0);
}

/// The bar and its buttons, as the core lays them out.
fn top_bar(ui: &mut Ui, session: &Session, bar: Rect, layout: Bar) {
    let p = ui.painter().clone();
    p.rect_filled(bar, 0, c(chrome::BAR));
    for b in layout.buttons {
        let at = pos2(bar.left() + b.x, bar.top() + b.y + 6.0);
        let rect = Rect::from_min_size(at, vec2(b.width - 4.0, b.height - 12.0));
        let response = ui.interact(rect, ui.scope_id().with(("bar", b.label.as_str())), Sense::click());
        if b.on {
            p.rect_filled(rect, 6, c(chrome::BUTTON_ON));
        } else if response.hovered() && b.enabled {
            p.rect_filled(rect, 6, c(chrome::BAR).gamma_multiply(1.6));
        }
        let colour = if b.enabled { c(chrome::TEXT) } else { c(chrome::TEXT_DISABLED) };
        p.text(rect.center(), Align2::CENTER_CENTER, &b.label, FontId::proportional(chrome::TEXT_SIZE), colour);
        if response.clicked() && b.enabled {
            session.command(b.command);
        }
    }
}

/// A key's name as the core's shortcuts know it.
fn key_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::Minus => "Minus",
        Key::Plus => "Plus",
        Key::Semicolon => "Semicolon",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        other => {
            let name = other.name();
            if name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic()) {
                name
            } else {
                return None;
            }
        }
    })
}

/// Hands the keys to the core: the ones held (they change what the pen does) and each press.
fn keys(ui: &mut Ui, session: &Session, state: &mut UiState) {
    let (held, events) = ui.input(|i| {
        let held = HeldKeys {
            space: i.key_down(egui::Key::Space),
            shift: i.modifiers.shift,
            ctrl: i.modifiers.ctrl || i.modifiers.command,
            alt: i.modifiers.alt,
        };
        (held, i.events.clone())
    });
    if held != state.held {
        state.held = held;
        session.set_held_keys(held);
    }
    for event in events {
        if let egui::Event::Key { key, pressed: true, modifiers, .. } = event
            && let Some(name) = key_name(key)
        {
            session.key(name.to_owned(), modifiers.ctrl || modifiers.command, modifiers.shift, modifiers.alt);
        }
    }
}

/// Hands the canvas's pointers to the core, in screen pixels.
fn canvas_input(ui: &mut Ui, session: &Session, state: &mut UiState, canvas: Rect, ppp: f32) {
    let response = ui.interact(canvas, ui.scope_id().with("canvas"), Sense::click_and_drag());
    let events = ui.input(|i| i.events.clone());
    // the session's clock, as its continuous spraying keeps time by
    let now = session.now();
    let px = |p: Pos2| (p.x * ppp, p.y * ppp);
    let send = |id: u64, phase: Phase, kind: PointerKind, at: Pos2, pressure: f32| {
        let (x, y) = px(at);
        session.pointer(PointerEvent::new(id, phase, kind, x, y, pressure, 0.0, now));
    };
    for event in events {
        match event {
            egui::Event::Touch { id, phase, pos, force, .. } => {
                let key = id.0;
                let phase = match phase {
                    egui::TouchPhase::Start => {
                        if !canvas.contains(pos) {
                            continue;
                        }
                        state.touches.push(key);
                        Phase::Down
                    }
                    egui::TouchPhase::Move if state.touches.contains(&key) => Phase::Move,
                    egui::TouchPhase::End if state.touches.contains(&key) => {
                        state.touches.retain(|t| *t != key);
                        Phase::Up
                    }
                    egui::TouchPhase::Cancel if state.touches.contains(&key) => {
                        state.touches.retain(|t| *t != key);
                        Phase::Cancel
                    }
                    _ => continue,
                };
                // a pen reports its pressure; a finger doesn't
                let kind = if force.is_some() { PointerKind::Pen } else { PointerKind::Touch };
                send(key, phase, kind, pos, force.unwrap_or(1.0));
            }
            // the mouse (touches also come as a simulated mouse: those are left out)
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. }
                if state.touches.is_empty() =>
            {
                if pressed && canvas.contains(pos) {
                    state.mouse_down = true;
                    send(0, Phase::Down, PointerKind::Mouse, pos, 1.0);
                } else if !pressed && state.mouse_down {
                    state.mouse_down = false;
                    send(0, Phase::Up, PointerKind::Mouse, pos, 1.0);
                }
            }
            egui::Event::PointerMoved(pos) if state.mouse_down && state.touches.is_empty() => {
                send(0, Phase::Move, PointerKind::Mouse, pos, 1.0);
            }
            egui::Event::PointerGone if state.mouse_down => {
                state.mouse_down = false;
                send(0, Phase::Cancel, PointerKind::Mouse, canvas.center(), 1.0);
            }
            egui::Event::MouseWheel { delta, unit, modifiers, .. } if response.hovered() => {
                // with Shift some systems turn the wheel sideways
                let d = if delta.y == 0.0 && modifiers.shift { delta.x } else { delta.y };
                let notches = match unit {
                    egui::MouseWheelUnit::Point => d / 120.0,
                    egui::MouseWheelUnit::Line => d / 3.0,
                    egui::MouseWheelUnit::Page => d,
                };
                let at = ui.input(|i| i.pointer.hover_pos()).unwrap_or(canvas.center());
                let (x, y) = px(at);
                session.wheel(x, y, notches, modifiers.shift);
            }
            _ => {}
        }
    }
}
