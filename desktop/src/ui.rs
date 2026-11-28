//! The editor's interface in egui: the bar across the top and the canvas under it, which hands its
//! pointers and keys to the core. The bar's buttons, sizes and colours come from the core's
//! `chrome` module; what each one does is the core's.

use craftstudiopaint_core::chrome;
use craftstudiopaint_core::{Bar, HeldKeys, Phase, PointerEvent, PointerKind, Session};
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
    /// When the session started, for the pointers' time.
    started: Option<std::time::Instant>,
    held: HeldKeys,
}

impl UiState {
    fn now(&mut self) -> f64 {
        self.started.get_or_insert_with(std::time::Instant::now).elapsed().as_secs_f64()
    }
}

pub fn editor(ui: &mut Ui, session: &Session, state: &mut UiState) {
    let screen = ui.max_rect();
    let ppp = ui.ctx().pixels_per_point();
    // the core fits the canvas below its bar
    session.set_viewport(screen.width() * ppp, screen.height() * ppp, ppp, 0.0, 0.0, 0.0, 0.0);
    let layout = session.bar();
    let bar = Rect::from_min_size(screen.min, vec2(screen.width(), layout.height));
    let canvas = Rect::from_min_max(pos2(screen.left(), bar.bottom()), screen.max);
    keys(ui, session, state);
    canvas_input(ui, session, state, canvas, ppp);
    top_bar(ui, session, bar, layout);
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
    let now = state.now();
    let px = |p: Pos2| (p.x * ppp, p.y * ppp);
    let send = |id: u64, phase: Phase, kind: PointerKind, at: Pos2, pressure: f32| {
        let (x, y) = px(at);
        session.pointer(PointerEvent { id, phase, kind, x, y, pressure, radius: 0.0, time: now });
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
