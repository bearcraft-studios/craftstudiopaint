//! The editor's interface in egui: the core lays the whole window out (`Session::ui_frame`) and
//! this paints its shapes, hands it the pointer, the wheel and the keys, shows the text field it
//! asks for, and runs the system's file dialogs when it asks.

use std::collections::HashMap;
use std::sync::Arc;

use crate::pen::{Pose, Strokes, Told};
use craftstudiopaint_core::paint::{
    Look, Pictures, argb, interface_fonts, on_whole_pixels, passes, system_faces, system_line,
};
use craftstudiopaint_core::{
    HeldKeys, Phase, PointerButtons, PointerEvent, PointerKind, Session, Shape, UiFrame, paint as painter,
};
use egui::epaint::FontColorTransferFunction;
use egui::{Color32, Pos2, Rect, Ui, pos2, vec2};

/// What the interface itself keeps: the pointers held, the window's last size, the pictures sent
/// to the GPU, the file last written.
#[derive(Default)]
pub struct UiState {
    /// The mouse's button is held.
    mouse_down: bool,
    /// The button held is the right or middle one (the modifier key settings say what it does).
    other_button: bool,
    /// Touches (and pens) held, and what each is.
    touches: Vec<(u64, PointerKind)>,
    /// The touches begun since the last frame, whether each is a pen (where the system says).
    begun: HashMap<u64, bool>,
    /// What was read of the pen with the events since the last frame, by their place among them.
    told: HashMap<usize, Told>,
    /// The pressure last read of the tablet pen that moves the mouse, while it presses: kept through a
    /// moment it goes unread.
    mouse_pen: Option<f32>,
    /// The first strokes, for the log.
    strokes: Strokes,
    /// When the pointers were last read (the session's clock).
    read_at: f64,
    /// The clock the pointers are read by in place of the session's (for tests).
    #[cfg(test)]
    clock: Option<f64>,
    held: HeldKeys,
    /// The window's size and scale the core was last told.
    viewport: Option<(f32, f32, f32)>,
    fonts: bool,
    /// The interface as last read: painted again until it changes.
    frame: Option<UiFrame>,
    /// The selection's border over it, and when (the session's clock) it marches on.
    border: Option<(Vec<Shape>, f64)>,
    /// The files read and written, on a thread of their own.
    pub files: crate::files::Files,
    pictures: Pictures,
    /// The field shown last frame (to focus a new one).
    field_open: bool,
    /// The characters last reported selected in it.
    field_selection: Option<(u32, u32)>,
    /// The last selection of the canvas text the field took from the core.
    field_select_version: u64,
    /// The app should close.
    pub quit: bool,
    /// What the window's own title bar and edges asked of the window, for the app to do.
    pub window_ops: Vec<craftstudiopaint_core::WindowOp>,
    /// No system dialogs (the headless snapshot).
    pub headless: bool,
}

impl UiState {
    /// The window has a new screen (its GPU's device was lost): the fonts and the pictures sent to the
    /// one before are sent again.
    pub fn screen_made_again(&mut self) {
        self.fonts = false;
        self.pictures.clear();
        self.viewport = None;
        self.field_open = false;
    }

    /// The system took the mouse's press over (moving or resizing the window): its release won't
    /// come.
    pub fn release_mouse(&mut self) {
        self.mouse_down = false;
        self.mouse_pen = None;
    }

    /// What was read of the pen with the event at `place` among those since the last frame.
    pub fn pen_told(&mut self, place: usize, told: Told) {
        self.told.insert(place, told);
    }

    /// Whether a field is being typed in.
    pub fn typing(&self) -> bool {
        self.field_open
    }

    /// Touch `id` begins: a pen's, a finger's, or not known (then a touch with a pressure is a pen's).
    pub fn touch_begins(&mut self, id: u64, pen: Option<bool>) {
        match pen {
            Some(pen) => self.begun.insert(id, pen),
            None => self.begun.remove(&id),
        };
    }
}

pub fn editor(ui: &mut Ui, session: &Arc<Session>, state: &mut UiState) {
    if !state.fonts {
        // the interface's faces, the core measuring its text with the same ones
        use craftstudiopaint_core::engine::text as t;
        ui.ctx().set_fonts(interface_fonts(t::interface_face(), t::words_face()));
        // and the system's own for the letters they haven't (names in Japanese, Chinese, Arabic...)
        system_faces(ui.ctx());
        // the letters' pictures keep their edges as covered, whatever theme the system is in (egui's
        // dark one lit them more, its light one didn't): `text_passes` says how often each is laid
        ui.ctx().all_styles_mut(|s| s.visuals.text_options.color_transfer_function = FontColorTransferFunction::Off);
        state.fonts = true;
    }
    let screen = ui.max_rect();
    let ppp = ui.ctx().pixels_per_point();
    let size = (screen.width() * ppp, screen.height() * ppp, ppp);
    if state.viewport != Some(size) {
        session.set_viewport(size.0, size.1, ppp, 0.0, 0.0, 0.0, 0.0);
        state.viewport = Some(size);
    }
    if !state.field_open {
        keys(ui, session, state);
    }
    pointers(ui, session, state, ppp);
    let frame = match (session.ui_frame_if_new(), state.frame.take()) {
        (None, Some(shown)) => shown,
        (new, _) => {
            state.border = None;
            new.unwrap_or_else(|| session.ui_frame())
        }
    };
    march(session, state, &frame);
    // the window's edges show which way a press resizes it
    if let Some(edge) = frame.resize_edge {
        use craftstudiopaint_core::WindowEdge as E;
        ui.ctx().set_cursor_icon(match edge {
            E::North | E::South => egui::CursorIcon::ResizeVertical,
            E::East | E::West => egui::CursorIcon::ResizeHorizontal,
            E::NorthWest | E::SouthEast => egui::CursorIcon::ResizeNwSe,
            E::NorthEast | E::SouthWest => egui::CursorIcon::ResizeNeSw,
        });
    }
    paint(ui, session, state, &frame);
    field(ui, session, state, &frame);
    crate::files::requests(session, state);
    state.frame = Some(frame);
    // a stroke spraying while the pen is held still wants frames; a selection's border marches
    if session.tick() {
        ui.ctx().request_repaint();
    }
    let border = state.border.as_ref().map(|(_, due)| (due - session.now()).max(0.0));
    let wake = Some(session.ui_wake_after()).filter(|w| *w >= 0.0).into_iter().chain(border).reduce(f64::min);
    if let Some(wake) = wake {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wake));
    }
}

/// The selection's border over `frame` as it shows now: drawn anew when it marches, the frame standing.
fn march(session: &Session, state: &mut UiState, frame: &UiFrame) {
    if frame.border_from == frame.border_to {
        state.border = None;
    } else if state.border.as_ref().is_none_or(|(_, due)| *due <= session.now()) {
        state.border = session.ui_border().map(|b| (b.shapes, session.now() + b.after));
    }
}

/// Paints the frame's shapes in order, the selection's border as it marched on.
fn paint(ui: &Ui, session: &Session, state: &mut UiState, frame: &UiFrame) {
    let border = state.border.as_ref().map(|(shapes, _)| shapes.as_slice());
    painter::paint(ui, &mut state.pictures, frame, border, &mut |id| session.ui_image(id));
}

/// A one-line field's text laid out as the dialogs' words are, see-through, in a line as tall as the
/// system's face sets it (its caret and its selection's box).
fn field_line(painter: &egui::Painter, text: &str, look: Look) -> std::sync::Arc<egui::Galley> {
    let ppp = painter.ctx().pixels_per_point();
    let look = Look { colour: Color32::TRANSPARENT, ..look };
    let tall = painter.layout_no_wrap("x".to_owned(), Look { system: true, ..look }.font(), look.colour).size().y;
    let letters = craftstudiopaint_core::letter_advances(look.system, text, look.size * ppp);
    let mut job = match letters {
        Some(letters) if !text.is_empty() => on_whole_pixels(text, look, Some(tall), &letters, ppp),
        _ => {
            let mut job = egui::text::LayoutJob::simple(text.to_owned(), look.font(), look.colour, f32::INFINITY);
            job.sections.iter_mut().for_each(|s| s.format.line_height = Some(tall));
            job
        }
    };
    job.break_on_newline = false;
    painter.layout_job(job)
}

/// `galley` with only its letters' triangles (a text field's selection box left out).
fn letters_only(galley: &egui::Galley) -> egui::Galley {
    let mut g = galley.clone();
    for placed in &mut g.rows {
        let mut row = (*placed.row).clone();
        let letters = row.visuals.glyph_vertex_range.clone();
        let mesh = &mut row.visuals.mesh;
        let kept =
            mesh.indices.as_chunks::<3>().0.iter().filter(|t| t.iter().all(|&v| letters.contains(&(v as usize))));
        mesh.indices = kept.flatten().copied().collect();
        placed.row = std::sync::Arc::new(row);
    }
    g
}

/// The text field the core asks for, over its box: typing goes to it, Enter or a press elsewhere
/// takes it, Escape drops it.
fn field(ui: &mut Ui, session: &Session, state: &mut UiState, frame: &UiFrame) {
    let Some(f) = &frame.field else {
        state.field_open = false;
        state.field_selection = None;
        return;
    };
    let origin = ui.max_rect().min;
    let rect = Rect::from_min_size(origin + vec2(f.x, f.y), vec2(f.w, f.h));
    let mut text = f.text.clone();
    let mut done = None;
    egui::Area::new(egui::Id::unique("core field")).fixed_pos(rect.min).order(egui::Order::Foreground).show(
        ui.ctx(),
        |ui| {
            ui.visuals_mut().text_cursor.stroke.color = argb(f.caret);
            if f.multiline {
                // a text typed on the canvas: the core draws its selected characters
                ui.visuals_mut().selection.bg_fill = egui::Color32::TRANSPARENT;
            }
            // a text typed on the canvas: Enter makes a new line
            let edit = if f.multiline {
                egui::TextEdit::multiline(&mut text).desired_rows(1)
            } else {
                egui::TextEdit::singleline(&mut text)
            };
            let look = Look { size: f.size, colour: argb(f.colour), system: false };
            // a one-line field's letters are laid here, twice as the dialogs' words are (`text_passes`),
            // on the line those stand on; the field's own, see-through, keep their places in it
            let mut lay = |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| field_line(ui.painter(), text.as_str(), look);
            let edit = if f.multiline {
                edit.text_color(argb(f.colour))
            } else {
                edit.text_color(Color32::TRANSPARENT).layouter(&mut lay)
            };
            let edit = edit
                .desired_width(rect.width() - 8.0)
                .font(look.font())
                .background_color(argb(f.background))
                .margin(egui::Margin::symmetric(4, 2))
                .min_size(rect.size());
            let output = ui.allocate_ui(rect.size(), |ui| edit.show(ui)).inner;
            if !f.multiline {
                let painter = ui.painter_at(output.text_clip_rect.expand(1.0));
                let (_, down) = system_line(&painter, &output.galley, look);
                let letters = std::sync::Arc::new(letters_only(&output.galley));
                let at = output.galley_pos + vec2(-output.galley.rect.left(), down);
                for _ in 0..passes(false, craftstudiopaint_core::engine::text::words_face_is_built_in()) {
                    painter.galley_with_override_text_color(at, std::sync::Arc::clone(&letters), look.colour);
                }
            }
            // characters selected on the canvas (a drag over the text), or those a one-line field
            // opens with: the field selects them
            if f.select_version != state.field_select_version || (!state.field_open && !f.multiline) {
                state.field_select_version = f.select_version;
                let mut s = output.state.clone();
                s.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(f.select_from as usize),
                    egui::text::CCursor::new(f.select_to as usize),
                )));
                s.store(ui.ctx(), output.response.response.id);
                state.field_selection = Some((f.select_from, f.select_to));
            }
            let response = output.response.response;
            if !state.field_open {
                response.request_focus();
                state.field_open = true;
            }
            if response.changed() {
                session.set_field_text(text.clone());
            }
            // the characters selected (a text typed on the canvas styles them)
            if let Some(range) = output.cursor_range {
                let (a, b) = (range.primary.index.0, range.secondary.index.0);
                let sel = (a.min(b) as u32, a.max(b) as u32);
                if state.field_selection != Some(sel) {
                    state.field_selection = Some(sel);
                    session.set_field_selection(sel.0, sel.1);
                }
            }
            if response.lost_focus() {
                let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
                if f.multiline && !escape {
                    // a text typed on the canvas stays while the palettes are used: the core ends
                    // it (a press on the canvas, its keep or drop buttons)
                    response.request_focus();
                } else {
                    done = Some(!escape);
                }
            }
        },
    );
    if let Some(commit) = done {
        session.field_done(commit);
        state.field_open = false;
        state.field_selection = None;
    }
}

/// A key's name as the core knows it.
fn key_name(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::Minus => "Minus",
        Key::Plus | Key::Equals => "Plus",
        Key::Semicolon => "Semicolon",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Escape => "Escape",
        Key::Enter => "Enter",
        Key::Delete => "Delete",
        Key::Backspace => "Backspace",
        Key::Tab => "Tab",
        Key::Comma => "Comma",
        Key::Period => "Period",
        Key::Slash => "Slash",
        Key::Backslash => "Backslash",
        Key::Quote => "Quote",
        Key::Backtick => "Backquote",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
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
            let function = name.strip_prefix('F').is_some_and(|n| n.parse::<u8>().is_ok_and(|n| n <= 24));
            if function || (name.len() == 1 && name.chars().all(|c| c.is_ascii_alphabetic())) {
                name
            } else {
                return None;
            }
        }
    })
}

/// Hands the keys to the core: the ones held (they change what the pen does), each press and each
/// let-go.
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
        // (a key Shift makes a sign of with no name, "<" or "!", is the key it is on)
        if let egui::Event::Key { key, physical_key, pressed, modifiers, .. } = event
            && let Some(name) = key_name(key).or_else(|| physical_key.and_then(key_name))
        {
            if pressed {
                session.key(name.to_owned(), modifiers.ctrl || modifiers.command, modifiers.shift, modifiers.alt);
            } else {
                session.key_up(name.to_owned());
            }
        }
    }
}

/// The longest two samples of a frame are taken to be apart, seconds: a pen or mouse that tells 125 a
/// second.
const SAMPLE_APART: f64 = 0.008;

/// How far apart (seconds) the `count` samples of a frame `since` the last one are taken to be.
fn samples_apart(since: f64, count: usize) -> f64 {
    (since / count.max(1) as f64).clamp(0.0, SAMPLE_APART)
}

/// Whether an event is a pointer's sample.
fn is_sample(event: &egui::Event) -> bool {
    matches!(event, egui::Event::Touch { .. } | egui::Event::PointerMoved(_) | egui::Event::PointerButton { .. })
}

/// What the mouse pointer's sample is: the mouse's, pressing fully, or a tablet pen's that moves it, by
/// its pose. `pen`: the pressure last read of it in this press, which stands while it goes unread.
fn mouse_or_pen(pen: &mut Option<f32>, pose: Option<&Pose>) -> (PointerKind, f32) {
    *pen = pose.and_then(|p| p.pressure).or(*pen);
    pen.map_or((PointerKind::Mouse, 1.0), |p| (PointerKind::Pen, p))
}

/// The pressure of a touch's sample that is a pen's, by the window's `force` and its pose: no number (NaN)
/// for a pen that is read and says it gives none, which the core has press fully; none (0) for one told
/// at this sample, as the window tells none where the pen presses with none.
fn touch_pressure(force: Option<f32>, pose: Option<&Pose>) -> f32 {
    let gives_none = pose.is_some_and(|p| p.pressure.is_none());
    force.or(pose.and_then(|p| p.pressure)).unwrap_or(if gives_none { f32::NAN } else { 0.0 })
}

/// A pen's eraser end and side buttons as the core takes them (its modifier key settings say what a
/// press with them does).
fn pen_buttons(pose: Option<&Pose>) -> PointerButtons {
    pose.map_or_else(PointerButtons::default, |p| {
        let [side_1, side_2] = p.sides;
        PointerButtons { tail_switch: p.eraser, side_1, side_2, ..PointerButtons::default() }
    })
}

/// Puts a pen's lean and turn into its event, the lean's direction as the core takes it: a screen angle, 0
/// to the right.
fn posed(ev: &mut PointerEvent, pose: &Pose) {
    if let Some((tilt, towards)) = pose.lean {
        ev.tilt = tilt;
        ev.azimuth = towards - std::f32::consts::FRAC_PI_2;
    }
    ev.twist = pose.roll.unwrap_or(0.0);
}

/// What a pointer is, in the log's words.
fn way(id: u64, kind: PointerKind) -> &'static str {
    match kind {
        PointerKind::Touch => "a finger",
        PointerKind::Mouse => "the mouse",
        PointerKind::Pen if id == 0 => crate::pen::MOUSE_WAY,
        PointerKind::Pen => crate::pen::touch_way(id),
    }
}

/// Hands the pointers to the core, in screen pixels: it decides what is the interface's and what
/// the canvas's.
fn pointers(ui: &mut Ui, session: &Session, state: &mut UiState, ppp: f32) {
    let events = ui.input(|i| i.events.clone());
    let origin = ui.max_rect().min;
    // the samples of a frame come together: each is given its time, evenly up to now and none before the
    // last frame's (a stroke's speed is told by them)
    let now = session.now();
    #[cfg(test)]
    let now = state.clock.unwrap_or(now);
    let told = std::mem::take(&mut state.told);
    // (a tablet pen's places since the event before come with it, each a sample of its own)
    let earlier = |place: usize| told.get(&place).map_or(&[][..], Told::earlier);
    let samples = events.iter().enumerate().filter(|(_, e)| is_sample(e));
    let mut left: usize = samples.map(|(place, _)| 1 + earlier(place).len()).sum();
    let apart = samples_apart(now - state.read_at, left);
    state.read_at = now;
    let px = |p: Pos2| ((p.x - origin.x) * ppp, (p.y - origin.y) * ppp);
    for (place, event) in events.into_iter().enumerate() {
        for pose in earlier(place) {
            left -= 1;
            let Some(at) = pose.fine.filter(|_| state.mouse_down && state.touches.is_empty()) else { continue };
            let (x, y) = px(pos2(at.0 / ppp, at.1 / ppp));
            let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, Some(pose));
            let mut ev = PointerEvent::new(0, Phase::Move, kind, x, y, pressure, 0.0, now - left as f64 * apart);
            posed(&mut ev, pose);
            session.pointer(ev);
            state.strokes.sample(0, Some(pose));
        }
        if is_sample(&event) {
            left -= 1;
        }
        let time = now - left as f64 * apart;
        let pose = told.get(&place).and_then(Told::pose);
        let strokes = &mut state.strokes;
        let mut send = |id: u64, phase: Phase, kind: PointerKind, at: Pos2, pressure: f32| {
            let (x, y) = pose.and_then(|p| p.fine).map_or_else(|| px(at), |f| px(pos2(f.0 / ppp, f.1 / ppp)));
            let mut ev = PointerEvent::new(id, phase, kind, x, y, pressure, 0.0, time);
            if let Some(p) = &pose {
                posed(&mut ev, p);
            }
            session.pointer(ev);
            // the log's word of the first strokes: what they came by
            if phase == Phase::Down {
                strokes.begin(id, way(id, kind));
            }
            if matches!(phase, Phase::Down | Phase::Move) {
                strokes.sample(id, pose.as_ref());
            } else if let Some(line) = strokes.end(id) {
                log::info!("pen: {line}");
            }
        };
        match event {
            egui::Event::Touch { id, phase, pos, force, .. } => {
                let key = id.0;
                if phase == egui::TouchPhase::Start {
                    // what it is as it begins, to its lift (a pen lifting tells no pressure)
                    let pen = state.begun.remove(&key).unwrap_or(force.is_some());
                    state.touches.retain(|t| t.0 != key);
                    state.touches.push((key, if pen { PointerKind::Pen } else { PointerKind::Touch }));
                    if pen {
                        // its eraser end and side buttons as it lands: the core says what the press does
                        session.set_pointer_buttons(pen_buttons(pose.as_ref()));
                    }
                }
                let Some(&(_, kind)) = state.touches.iter().find(|t| t.0 == key) else { continue };
                let phase = match phase {
                    egui::TouchPhase::Start => Phase::Down,
                    egui::TouchPhase::Move => Phase::Move,
                    egui::TouchPhase::End => Phase::Up,
                    egui::TouchPhase::Cancel => Phase::Cancel,
                };
                if matches!(phase, Phase::Up | Phase::Cancel) {
                    state.touches.retain(|t| t.0 != key);
                }
                let pressure = if kind == PointerKind::Pen { touch_pressure(force, pose.as_ref()) } else { 1.0 };
                send(key, phase, kind, pos, pressure);
                if kind == PointerKind::Pen && matches!(phase, Phase::Up | Phase::Cancel) {
                    session.set_pointer_buttons(PointerButtons::default());
                }
            }
            // the mouse (touches also come as a simulated mouse: those are left out)
            egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, .. }
                if state.touches.is_empty() =>
            {
                if pressed && !state.mouse_down {
                    state.mouse_down = true;
                    session.set_pointer_buttons(pen_buttons(pose.as_ref()));
                    let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, pose.as_ref());
                    send(0, Phase::Down, kind, pos, pressure);
                } else if !pressed && state.mouse_down && !state.other_button {
                    state.mouse_down = false;
                    let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, pose.as_ref());
                    send(0, Phase::Up, kind, pos, pressure);
                    state.mouse_pen = None;
                    session.set_pointer_buttons(PointerButtons::default());
                }
            }
            // the right and middle buttons: a press the modifier key settings say what to do with
            egui::Event::PointerButton {
                pos,
                button: button @ (egui::PointerButton::Secondary | egui::PointerButton::Middle),
                pressed,
                ..
            } if state.touches.is_empty() => {
                if pressed && !state.mouse_down {
                    let right = button == egui::PointerButton::Secondary;
                    // (a tablet pen's side button given as this one is this one)
                    let tail_switch = pose.is_some_and(|p| p.eraser);
                    let buttons = PointerButtons { right, middle: !right, tail_switch, ..PointerButtons::default() };
                    session.set_pointer_buttons(buttons);
                    state.mouse_down = true;
                    state.other_button = true;
                    let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, pose.as_ref());
                    send(0, Phase::Down, kind, pos, pressure);
                } else if !pressed && state.mouse_down && state.other_button {
                    state.mouse_down = false;
                    state.other_button = false;
                    let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, pose.as_ref());
                    send(0, Phase::Up, kind, pos, pressure);
                    state.mouse_pen = None;
                    session.set_pointer_buttons(PointerButtons::default());
                }
            }
            egui::Event::PointerMoved(pos) if state.touches.is_empty() => {
                if state.mouse_down {
                    let (kind, pressure) = mouse_or_pen(&mut state.mouse_pen, pose.as_ref());
                    send(0, Phase::Move, kind, pos, pressure);
                } else {
                    let (x, y) = px(pos);
                    session.hover(x, y);
                }
            }
            // past the window's edge with the button held: its moves and its release still come
            egui::Event::PointerGone if state.mouse_down => {}
            // another window took the focus: the release may never come
            egui::Event::WindowFocused(false) if state.mouse_down => {
                state.mouse_down = false;
                state.other_button = false;
                state.mouse_pen = None;
                session.pointer_lost(0);
                session.set_pointer_buttons(PointerButtons::default());
            }
            // the pointer left the window: nothing lit, no tooltip
            egui::Event::PointerGone => session.hover_gone(),
            egui::Event::MouseWheel { delta, unit, modifiers, .. } => {
                // with Shift some systems turn the wheel sideways
                let d = if delta.y == 0.0 && modifiers.shift { delta.x } else { delta.y };
                let notches = match unit {
                    egui::MouseWheelUnit::Point => d / 120.0,
                    // (a notch is one line)
                    egui::MouseWheelUnit::Line => d,
                    egui::MouseWheelUnit::Page => d,
                };
                let at = ui.input(|i| i.pointer.hover_pos()).unwrap_or(origin);
                let (x, y) = px(at);
                session.wheel(x, y, notches, modifiers.shift);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use craftstudiopaint_core::paint::{baseline, fill, on_pixels, ring, system_family, words};
    use craftstudiopaint_core::ui::Align;
    use egui::FontId;

    /// The interface over a session, fed the window system's events a frame at a time.
    struct Played {
        ctx: egui::Context,
        session: std::sync::Arc<Session>,
        state: UiState,
    }

    /// On the canvas, in the middle of the window.
    const MIDDLE: Pos2 = pos2(720.0, 450.0);

    impl Played {
        fn new() -> Played {
            let session = Session::for_app(craftstudiopaint_core::LayoutKind::Desktop, true);
            let state = UiState { headless: true, ..UiState::default() };
            let mut p = Played { ctx: egui::Context::default(), session, state };
            p.frame(vec![]);
            p.frame(vec![]);
            p
        }

        fn frame(&mut self, events: Vec<egui::Event>) {
            self.frame_read(events);
        }

        /// A frame, and whether the interface was built for it.
        fn frame_read(&mut self, events: Vec<egui::Event>) -> bool {
            let before = self.state.frame.as_ref().map(|f| f.shapes.as_ptr());
            let screen_rect = Some(Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0)));
            let raw = egui::RawInput { screen_rect, events, ..Default::default() };
            let (session, state) = (&self.session, &mut self.state);
            // (nothing is painted: the pictures are let go)
            self.ctx.run_ui(raw, |ui| editor(ui, session, state)).textures_delta.clear();
            before != self.state.frame.as_ref().map(|f| f.shapes.as_ptr())
        }

        /// A frame of `events`, the pen having said `told` with the first of them on.
        fn posed(&mut self, events: Vec<egui::Event>, told: Vec<Told>) {
            for (place, t) in told.into_iter().enumerate() {
                self.state.pen_told(place, t);
            }
            self.frame(events);
        }

        fn drawn(&self) -> bool {
            self.session.tool_state().can_undo
        }
    }

    fn button(pos: Pos2, pressed: bool) -> egui::Event {
        let button = egui::PointerButton::Primary;
        egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::default() }
    }

    fn touch(id: u64, phase: egui::TouchPhase, pos: Pos2, force: Option<f32>) -> egui::Event {
        egui::Event::Touch { device_id: egui::TouchDeviceId(1), id: egui::TouchId(id), phase, pos, force }
    }

    #[test]
    fn every_key_told_is_one_the_core_knows() {
        let told: Vec<&str> = egui::Key::ALL.iter().filter_map(|k| key_name(*k)).collect();
        for name in &told {
            let known = craftstudiopaint_core::shortcuts::Keys::new(name, false, false, false).is_some();
            assert!(known || matches!(*name, "Enter" | "Escape"), "{name}");
        }
        for name in ["A", "7", "F1", "F12", "Comma", "Backquote", "ArrowUp", "PageDown"] {
            assert!(told.contains(&name), "{name}");
        }
        assert_eq!(key_name(egui::Key::Space), None);
    }

    #[test]
    fn a_mouse_stroke_off_the_window_and_back_is_one_stroke_and_one_cut_by_the_focus_is_kept() {
        let mut p = Played::new();
        p.frame(vec![egui::Event::PointerMoved(MIDDLE), button(MIDDLE, true)]);
        p.frame(vec![egui::Event::PointerMoved(MIDDLE + vec2(60.0, 0.0))]);
        // over the edge: the system says the pointer is gone, then tells its moves all the same
        p.frame(vec![egui::Event::PointerGone, egui::Event::PointerMoved(pos2(-40.0, 450.0))]);
        assert!(p.state.mouse_down, "the button is still held");
        p.frame(vec![egui::Event::PointerMoved(pos2(-60.0, 480.0)), button(pos2(-60.0, 480.0), false)]);
        assert!(p.drawn() && !p.state.mouse_down);
        assert!(p.session.command(craftstudiopaint_core::Command::Undo));
        assert!(!p.drawn(), "one step");
        // another window takes the focus: what was drawn stays, and the next press draws again
        p.frame(vec![button(MIDDLE, true), egui::Event::PointerMoved(MIDDLE + vec2(60.0, 0.0))]);
        p.frame(vec![egui::Event::WindowFocused(false)]);
        assert!(p.drawn() && !p.state.mouse_down);
    }

    /// The frame shown is the one that would be read now, but for the border's march.
    fn shown_is_now(p: &mut Played, what: &str) {
        let stroking = p.session.with_ui(|_, e, _| e.stroking());
        let without = |f: &UiFrame| {
            let mut f = f.clone();
            // (the thumbnails follow a stroke once it is over)
            for s in f.shapes.iter_mut().filter(|_| stroking) {
                if let Shape::Image { version, .. } = s {
                    *version = 0;
                }
            }
            f.shapes.drain(f.border_from as usize..f.border_to as usize);
            (f.shapes, f.field, f.resize_edge, f.border_from)
        };
        let shown = without(p.state.frame.as_ref().expect("a frame"));
        // (told as read: a frame late would only show here)
        let now = without(&p.session.ui_frame());
        let at = shown.0.iter().zip(&now.0).position(|(a, b)| a != b);
        assert!(shown == now, "{what}: {at:?} {:?} {:?}", at.map(|i| &shown.0[i]), at.map(|i| &now.0[i]));
    }

    #[test]
    fn the_interface_is_built_only_when_something_in_it_changed_and_shows_nothing_late() {
        let mut p = Played::new();
        p.frame(vec![egui::Event::PointerMoved(MIDDLE)]);
        p.frame(vec![]);
        let built = |p: &mut Played, what: &str, frames: Vec<Vec<egui::Event>>| {
            let all = frames.len();
            let mut n = 0;
            for events in frames {
                n += usize::from(p.frame_read(events));
                shown_is_now(p, what);
            }
            eprintln!("LAG desktop interface, {what}: built {n} times in {all} frames ({all} before)");
            n
        };
        let to = |k: usize| egui::Event::PointerMoved(MIDDLE + vec2(k as f32 * 3.0, k as f32));
        assert_eq!(built(&mut p, "nothing done", vec![vec![]; 20]), 0);
        assert!(built(&mut p, "the pointer over the canvas", (0..20).map(|k| vec![to(k)]).collect()) <= 1);
        p.session.with_editor(|e| e.select_all());
        p.frame(vec![]);
        // the border marching, nothing else
        let marches = |p: &mut Played| {
            p.state.border.as_mut().expect("a border").1 = 0.0;
            p.frame_read(vec![])
        };
        assert!((0..10).all(|_| !marches(&mut p)), "the border alone is drawn anew");
        shown_is_now(&mut p, "a selection");
        // a stroke under the selection: its press and its lift at most
        p.frame(vec![button(MIDDLE, true)]);
        assert!(built(&mut p, "a stroke", (0..20).map(|k| vec![to(k)]).collect()) <= 1);
        p.frame(vec![button(MIDDLE, false)]);
        shown_is_now(&mut p, "the stroke's end");
        assert!(p.drawn());
        // over the whole window, the palettes, the bars and the menus lighting up as they do
        let over = (0..60).map(|k| pos2(1430.0 - 24.0 * k as f32, 14.0 * k as f32 + 5.0));
        built(&mut p, "the pointer over the window", over.map(|at| vec![egui::Event::PointerMoved(at)]).collect());
        // a press on each part of the window
        for at in (0..40).map(|k| pos2(5.0 + 36.0 * k as f32, 8.0 + (k * 211 % 880) as f32)) {
            p.frame(vec![egui::Event::PointerMoved(at), button(at, true)]);
            shown_is_now(&mut p, "a press");
            p.frame(vec![button(at, false)]);
            shown_is_now(&mut p, "a lift");
            p.frame(vec![egui::Event::PointerMoved(MIDDLE)]);
            shown_is_now(&mut p, "moved away");
        }
    }

    #[test]
    fn a_notch_of_the_wheel_zooms_a_step() {
        let mut p = Played::new();
        let was = p.session.view_map()[0];
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: vec2(0.0, 1.0),
            modifiers: egui::Modifiers::default(),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        };
        p.frame(vec![egui::Event::PointerMoved(MIDDLE), wheel]);
        assert!(p.session.view_map()[0] > was);
    }

    #[test]
    fn a_screens_fingers_pinch_though_they_tell_a_pressure_and_a_pen_stays_one_to_its_lift() {
        use egui::TouchPhase as T;
        let mut p = Played::new();
        let was = p.session.view_map()[0];
        let at = |dx: f32| MIDDLE + vec2(dx, 0.0);
        p.state.touch_begins(11, Some(false));
        p.state.touch_begins(12, Some(false));
        let half = Some(0.5);
        p.frame(vec![touch(11, T::Start, at(-50.0), half), touch(12, T::Start, at(50.0), half)]);
        for k in 1..=5 {
            let d = 50.0 + 20.0 * k as f32;
            p.frame(vec![touch(11, T::Move, at(-d), half), touch(12, T::Move, at(d), half)]);
        }
        p.frame(vec![touch(11, T::End, at(-150.0), None), touch(12, T::End, at(150.0), None)]);
        assert!(p.session.view_map()[0] > was * 1.5, "{was} {}", p.session.view_map()[0]);
        assert!(!p.drawn());
        // a pen, with fingers not drawing: its lift tells no pressure
        p.session.set_gesture_settings(craftstudiopaint_core::GestureSettings {
            finger_drawing: false,
            ..p.session.gesture_settings()
        });
        p.state.touch_begins(13, Some(true));
        p.frame(vec![touch(13, T::Start, at(0.0), None), touch(13, T::Move, at(40.0), half)]);
        p.frame(vec![touch(13, T::End, at(40.0), None)]);
        assert!(p.drawn() && p.state.touches.is_empty());
    }

    /// A pen's pose: its pressure, a lean of half a radian to the right.
    fn pose(pressure: f32) -> Pose {
        Pose { pressure: Some(pressure), lean: Some((0.5, std::f32::consts::FRAC_PI_2)), ..Pose::default() }
    }

    #[test]
    fn a_pens_pose_goes_to_the_core_as_the_core_has_it() {
        let mut ev = PointerEvent::new(1, Phase::Move, PointerKind::Pen, 0.0, 0.0, 0.5, 0.0, 0.0);
        posed(&mut ev, &Pose { roll: Some(0.25), ..pose(0.5) });
        // leaning right is 0 there, clockwise from it
        assert!((ev.tilt, ev.twist) == (0.5, 0.25) && ev.azimuth.abs() < 1e-6, "{ev:?}");
        let mut ev = PointerEvent::new(1, Phase::Move, PointerKind::Pen, 0.0, 0.0, 0.5, 0.0, 0.0);
        posed(&mut ev, &Pose { lean: None, ..pose(0.5) });
        assert!(ev.tilt.is_nan() && ev.azimuth.is_nan() && ev.twist == 0.0, "not told: not known");
        let buttons = pen_buttons(Some(&Pose { eraser: true, sides: [false, true], ..pose(0.5) }));
        assert_eq!(buttons, PointerButtons { tail_switch: true, side_2: true, ..PointerButtons::default() });
        assert_eq!(pen_buttons(None), PointerButtons::default());
    }

    #[test]
    fn a_tablet_pen_moving_the_mouse_is_a_pen_through_a_moment_it_goes_unread() {
        let mut pen = None;
        let mut sample = |p: Option<f32>| mouse_or_pen(&mut pen, p.map(pose).as_ref());
        assert_eq!(sample(None), (PointerKind::Mouse, 1.0));
        assert_eq!(sample(Some(0.25)), (PointerKind::Pen, 0.25));
        assert_eq!(sample(None), (PointerKind::Pen, 0.25), "not the mouse's full pressure");
        assert_eq!(sample(Some(0.0)), (PointerKind::Pen, 0.0));
    }

    #[test]
    fn a_pen_that_says_it_gives_no_pressure_isnt_one_that_presses_with_none() {
        let none = Pose { pressure: None, ..pose(0.0) };
        assert!(touch_pressure(None, Some(&none)).is_nan());
        // landing or lifting, the window tells no force; what the pen says of itself stands
        assert_eq!(touch_pressure(None, Some(&pose(0.0))), 0.0);
        assert_eq!(touch_pressure(None, None), 0.0);
        assert_eq!((touch_pressure(Some(0.5), None), touch_pressure(Some(0.5), Some(&none))), (0.5, 0.5));
    }

    /// The layer's pixels, the clear ones alike.
    fn painted(p: &Played) -> Vec<[u8; 4]> {
        p.session.with_editor(|e| {
            e.flush();
            let px = &e.document().layer(e.layer()).expect("a layer").pixels;
            (0..px.height())
                .flat_map(|y| (0..px.width()).map(move |x| px.pixel(x, y)))
                .map(|c| if c[3] == 0 { [0; 4] } else { c })
                .collect()
        })
    }

    /// How many of them have paint on them.
    fn ink(p: &Played) -> usize {
        painted(p).iter().filter(|c| c[3] > 0).count()
    }

    #[test]
    fn a_tablet_pen_moving_the_mouse_draws_by_its_pressure() {
        let points: Vec<Pos2> = (0..9).map(|k| MIDDLE + vec2(k as f32 * 10.0, 0.0)).collect();
        let mouse = |pen: Option<f32>| {
            let mut p = Played::new();
            let told = || vec![Told::of(pen.map(pose)); 2];
            p.posed(vec![egui::Event::PointerMoved(points[0]), button(points[0], true)], told());
            for at in &points {
                p.posed(vec![egui::Event::PointerMoved(*at)], told());
            }
            p.posed(vec![button(points[8], false)], told());
            assert!(p.drawn() && p.state.mouse_pen.is_none(), "the press is over");
            ink(&p)
        };
        let (full, light) = (mouse(None), mouse(Some(0.2)));
        assert!(light > 0 && light * 10 < full * 8, "a light pen {light}, the mouse {full}");
    }

    #[test]
    fn a_tablet_pens_places_between_the_pointers_moves_are_drawn_through() {
        // a pen going up and down 60 px between two moves of the pointer along a level line
        let mut p = Played::new();
        let told = |at: Pos2, earlier: Vec<Pos2>| {
            let there = |p: Pos2| Pose { fine: Some((p.x, p.y)), ..pose(1.0) };
            Told::of(Some(there(at))).after(earlier.into_iter().map(there).collect())
        };
        let (from, to) = (MIDDLE, MIDDLE + vec2(80.0, 0.0));
        p.posed(
            vec![egui::Event::PointerMoved(from), button(from, true)],
            vec![told(from, vec![]), told(from, vec![])],
        );
        let way = (1..8).map(|k| MIDDLE + vec2(k as f32 * 10.0, -60.0 * (k as f32 / 4.0 * 1.57).sin().abs())).collect();
        p.posed(vec![egui::Event::PointerMoved(to)], vec![told(to, way)]);
        // (not pressing, its places are no stroke's)
        p.posed(vec![button(to, false)], vec![told(to, vec![])]);
        let was = ink(&p);
        p.posed(vec![egui::Event::PointerMoved(from)], vec![told(from, vec![MIDDLE, to])]);
        assert_eq!(ink(&p), was);
        let px = painted(&p);
        let wide = p.session.with_editor(|e| e.document().width as usize);
        let rows = px.chunks(wide).filter(|r| r.iter().any(|c| c[3] > 0)).count();
        let across = (0..wide).filter(|x| px.iter().skip(*x).step_by(wide).any(|c| c[3] > 0)).count();
        assert!(rows * 3 > across, "{rows} rows, {across} columns");
    }

    /// A pen's stroke of 80 points as touch `id`, its samples `apart` seconds from `from` on by the test's
    /// clock (none: by the session's), and the layer it leaves.
    fn pen_stroke(p: &mut Played, id: u64, eraser: bool, clock: Option<(f64, f64)>) -> Vec<[u8; 4]> {
        use egui::TouchPhase as T;
        p.state.touch_begins(id, Some(true));
        for k in 0..10 {
            let (phase, force) = match k {
                0 => (T::Start, Some(1.0)),
                9 => (T::End, None),
                _ => (T::Move, Some(1.0)),
            };
            let at = MIDDLE + vec2(f32::from(k.min(8u8)) * 10.0, 0.0);
            p.state.clock = clock.map(|(from, apart)| from + f64::from(k) * apart);
            let told = Told::of(Some(Pose { eraser, ..pose(1.0) }));
            p.posed(vec![touch(id, phase, at, force)], vec![told]);
        }
        p.state.clock = None;
        painted(p)
    }

    #[test]
    fn a_pens_eraser_end_rubs_out_and_its_next_stroke_draws() {
        // the strokes timed alike: 128 samples a second, whole in binary
        let clock = |n: f64| Some((1000.0 + n, 1.0 / 128.0));
        let count = |l: &[[u8; 4]]| l.iter().filter(|c| c[3] > 0).count();
        let mut p = Played::new();
        let drawn = pen_stroke(&mut p, 21, false, clock(0.0));
        let rubbed = pen_stroke(&mut p, 22, true, clock(1.0));
        let again = pen_stroke(&mut p, 23, false, clock(2.0));
        assert!(count(&drawn) > 0 && count(&rubbed) < count(&drawn), "{} {}", count(&drawn), count(&rubbed));
        // a brush's rough edge goes by its stroke's number: the third stroke is, from its first sample to its
        // last, the third of a document that never saw the eraser, the two before it undone
        let mut other = Played::new();
        for n in [0.0, 1.0] {
            pen_stroke(&mut other, 21, false, clock(n));
            assert!(other.session.command(craftstudiopaint_core::Command::Undo));
        }
        assert_eq!(count(&painted(&other)), 0);
        let third = pen_stroke(&mut other, 24, false, clock(2.0));
        let unlike = third.iter().zip(&again).filter(|(a, b)| a != b).count();
        assert_eq!(unlike, 0, "pixels unlike ({} without the eraser, {} after it)", count(&third), count(&again));
    }

    #[test]
    fn a_frames_samples_are_spread_over_it() {
        assert!((samples_apart(0.010, 5) - 0.002).abs() < 1e-9);
        // after a pause they are no further apart than a device tells them
        assert_eq!(samples_apart(3.0, 4), SAMPLE_APART);
        assert_eq!(samples_apart(-1.0, 0), 0.0);
    }

    const BUILT_IN: &[u8] = craftstudiopaint_core::engine::fonts::BUILT_IN;

    /// Another face than the built-in one: one of egui's own, by name.
    fn another_face(name: &str) -> &'static [u8] {
        let fonts = egui::FontDefinitions::default();
        let face = fonts.font_data.get(name).expect("egui brings it");
        Box::leak((*face.font).as_ref().to_vec().into_boxed_slice())
    }

    /// Runs `f` with the painter of one frame whose two faces are `system` and `words`, and gives the
    /// texts laid.
    fn laid(
        system: &'static [u8],
        words: &'static [u8],
        mut f: impl FnMut(&egui::Painter),
    ) -> Vec<egui::epaint::TextShape> {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().set_fonts(interface_fonts(system, words));
            f(&ui.ctx().layer_painter(egui::LayerId::background()));
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        shapes
            .into_iter()
            .filter_map(|c| match c.shape {
                egui::Shape::Text(t) => Some(t),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_two_faces_words_stand_on_one_line() {
        // the palettes' face has less room over its letters than the system's, which every word's place
        // was measured with: centred in the same box, both stand where the system's does
        let sizes = (9..=30).flat_map(|size| ["Ubuntu-Light", "Hack"].map(|other| (size as f32, other)));
        for (size, other) in sizes {
            let b = Rect::from_min_size(pos2(20.0, 40.0 + size / 7.0), vec2(200.0, 17.0));
            let got = laid(BUILT_IN, another_face(other), |painter| {
                for system in [true, false] {
                    let look = Look { size, colour: Color32::WHITE, system };
                    words(painter, b, "Layer 1", look, Align::Left, None, 1);
                }
            });
            let at: Vec<f32> = got.iter().map(|t| t.pos.y + baseline(&t.galley).expect("letters")).collect();
            let tall: Vec<f32> = got.iter().map(|t| t.galley.size().y).collect();
            assert_eq!(at.len(), 2);
            assert!((at[0] - at[1]).abs() < 1e-3, "{other} at {size}: {at:?}, lines {tall:?} tall");
            let face = |t: &egui::epaint::TextShape| t.galley.job.sections[0].format.font_id.family.clone();
            assert_eq!([face(&got[0]), face(&got[1])], [system_family(), egui::FontFamily::Proportional]);
        }
    }

    #[test]
    fn letters_set_on_whole_pixels_start_where_the_advances_before_them_end() {
        // "AVAVA" is the pair egui draws together most, "To" and "Ty" next; each letter's start is the
        // whole advances before it
        let text = "AVAVA To Type 1";
        let letters = craftstudiopaint_core::engine::text::pixel_advances(BUILT_IN, text, 18).expect("letters");
        let look = Look { size: 18.0, colour: Color32::WHITE, system: false };
        let got = laid(BUILT_IN, BUILT_IN, |painter| {
            let galley = painter.layout_job(on_whole_pixels(text, look, None, &letters, 1.0));
            painter.galley(pos2(10.0, 10.0), galley, Color32::WHITE);
            painter.galley(
                pos2(10.0, 50.0),
                painter.layout_no_wrap(text.into(), look.font(), look.colour),
                Color32::WHITE,
            );
        });
        let starts = |t: &egui::epaint::TextShape| t.galley.rows[0].glyphs.iter().map(|g| g.pos.x).collect::<Vec<_>>();
        let want: Vec<f32> = letters
            .iter()
            .scan(0.0, |from, l| {
                let at = *from;
                *from += l.whole;
                Some(at)
            })
            .collect();
        assert_eq!(got[0].galley.text(), text);
        assert_eq!(starts(&got[0]), want);
        assert_ne!(starts(&got[1]), want, "as the face spaces them they'd start elsewhere");
    }

    #[test]
    fn a_fields_words_are_laid_in_a_line_as_tall_as_the_systems_face_sets() {
        let look = Look { size: 12.0, colour: Color32::WHITE, system: false };
        let got = laid(BUILT_IN, another_face("Ubuntu-Light"), |painter| {
            for text in ["Layer 1", ""] {
                let galley = field_line(painter, text, look);
                let system = painter.layout_no_wrap("x".into(), Look { system: true, ..look }.font(), look.colour);
                assert_eq!(galley.size().y, system.size().y, "{text:?}");
            }
            painter.galley(Pos2::ZERO, field_line(painter, "Layer 1", look), Color32::WHITE);
        });
        // the field's own letters see-through: the app lays them on the dialogs' words' line
        assert_eq!(got[0].galley.job.sections[0].format.color, Color32::TRANSPARENT);
    }

    /// Where each line of words went and its ink's bounds, as the painter sets them in one frame.
    fn drawn(lines: &[(Align, Option<f32>)]) -> Vec<(Rect, Rect)> {
        let ctx = egui::Context::default();
        let b = Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, 20.0));
        let mut placed = Vec::new();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            placed.clear();
            ui.ctx().set_fonts(interface_fonts(BUILT_IN, BUILT_IN));
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            for (align, k) in lines {
                let look = Look { size: 12.0, colour: Color32::WHITE, system: false };
                placed.push(words(&painter, b, "System: 50%", look, *align, *k, 1));
            }
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        // the letters' pictures' corners, where they land
        let inks: Vec<Rect> = shapes
            .iter()
            .filter_map(|c| match &c.shape {
                egui::Shape::Text(t) => Some(Rect::from_points(
                    &t.galley
                        .rows
                        .iter()
                        .flat_map(|r| {
                            r.row.visuals.mesh.vertices.iter().map(move |v| t.pos + r.pos.to_vec2() + v.pos.to_vec2())
                        })
                        .collect::<Vec<_>>(),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(inks.len(), lines.len());
        placed.into_iter().zip(inks).collect()
    }

    #[test]
    fn squeezed_words_are_drawn_narrower_about_the_edge_they_are_set_by() {
        let near = |a: f32, b: f32, d: f32| (a - b).abs() <= d;
        let lines = [
            (Align::Left, None),
            (Align::Left, Some(0.5)),
            (Align::Centre, Some(0.5)),
            (Align::Right, Some(0.5)),
            (Align::Left, Some(1.0)),
        ];
        let d = drawn(&lines);
        let (full, full_ink) = d[0];
        assert!(full.width() > 40.0, "{full:?}");
        for (i, &(at, ink)) in d.iter().enumerate().skip(1) {
            let k = lines[i].1.unwrap_or(1.0);
            // the box it takes and its ink both k times as wide, their height kept
            assert!(near(at.width(), full.width() * k, 0.01), "{i}: {at:?} {full:?}");
            assert!(near(ink.width(), full_ink.width() * k, 1.0), "{i}: {ink:?} {full_ink:?}");
            assert!(near(ink.height(), full_ink.height(), 0.01), "{i}: {ink:?} {full_ink:?}");
        }
        // set by their left, middle and right as the box asks
        let (left, centre, right) = (d[1].0, d[2].0, d[3].0);
        assert!(near(left.left(), 100.0, 0.01) && near(centre.center().x, 250.0, 0.01), "{left:?} {centre:?}");
        assert!(near(right.right(), 400.0, 0.01), "{right:?}");
        // the ink inside the place it went
        for (at, ink) in &d[1..4] {
            assert!(ink.left() >= at.left() - 1.0 && ink.right() <= at.right() + 1.0, "{at:?} {ink:?}");
        }
    }

    /// The colour the meshes leave at `p` (points): the last triangle over it, its corners' colours
    /// mixed (premultiplied); none where no triangle with an area covers it.
    fn sample(prims: &[egui::ClippedPrimitive], p: Pos2) -> Option<Color32> {
        let mut got = None;
        for prim in prims {
            let egui::epaint::Primitive::Mesh(m) = &prim.primitive else { continue };
            for t in m.indices.chunks(3) {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.vertices[i as usize]);
                let cross = |u: egui::Vec2, v: egui::Vec2| u.x * v.y - u.y * v.x;
                let d = cross(b.pos - a.pos, c.pos - a.pos);
                let w1 = cross(p - a.pos, c.pos - a.pos) / d;
                let w2 = cross(b.pos - a.pos, p - a.pos) / d;
                let w0 = 1.0 - w1 - w2;
                // NaN weights (a triangle with no area) count as outside
                let inside = w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0;
                if d.abs() < 1e-9 || !inside {
                    continue;
                }
                let mix = |f: fn(&Color32) -> u8| {
                    (w0 * f(&a.color) as f32 + w1 * f(&b.color) as f32 + w2 * f(&c.color) as f32).round() as u8
                };
                got = Some(Color32::from_rgba_premultiplied(
                    mix(Color32::r),
                    mix(Color32::g),
                    mix(Color32::b),
                    mix(Color32::a),
                ));
            }
        }
        got
    }

    #[test]
    fn a_ring_is_painted_centred_on_its_radius() {
        // the core's ring is centred on its radius (the Android app's is): egui stroked it outside, so
        // the colour wheel's marker, 4.5 units out and a unit wide, came out from 4.5 to 5.5 units
        let ppp = 1.5;
        let (c, rad, width) = (pos2(100.0, 100.0), 4.5, 1.0);
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            ring(&painter, c, rad, width, Color32::RED);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let prims = ctx.tessellate(shapes, ppp);
        // its strength across it, in points from the middle (the edges feathered a pixel)
        let alpha = |d: f32| sample(&prims, c + vec2(d, 0.0)).map_or(0, |c| c.a());
        assert_eq!(alpha(rad), 255, "its middle line");
        assert_eq!(alpha(rad - 0.1), 255);
        assert_eq!(alpha(rad + 0.1), 255);
        for d in [rad - width / 2.0 - 0.4, rad + width / 2.0 + 0.4] {
            assert_eq!(alpha(d), 0, "nothing at {d}");
        }
        // its edges half strength where the core puts them
        for d in [rad - width / 2.0, rad + width / 2.0] {
            assert!((100..=155).contains(&alpha(d)), "{d}: {}", alpha(d));
        }
    }

    #[test]
    fn the_letters_keep_their_edges_as_covered_in_either_system_theme() {
        // egui's dark theme lit a letter's edges in its pictures (2c - c²) and its light one didn't:
        // the interface's words were lighter on a system in its light theme
        let session = Session::new();
        let mut state = UiState { headless: true, ..UiState::default() };
        let ctx = egui::Context::default();
        ctx.run_ui(egui::RawInput::default(), |ui| editor(ui, &session, &mut state)).drop_without_applying_deltas();
        for theme in [egui::Theme::Dark, egui::Theme::Light] {
            let got = ctx.style_of(theme).visuals.text_options.color_transfer_function;
            assert_eq!(got, FontColorTransferFunction::Off, "{theme:?}");
        }
    }

    #[test]
    fn the_systems_faces_words_are_laid_once_and_every_other_text_twice() {
        let session = Session::new();
        let mut state = UiState { headless: true, ..UiState::default() };
        let text = |t: &str, y: f32| Shape::Text {
            x: 10.0,
            y,
            w: 200.0,
            h: 20.0,
            text: t.into(),
            size: 12.0,
            colour: 0xFFDA_DADA,
            align: Align::Left,
            scale_x: None,
        };
        let up = Shape::TextUp {
            x: 300.0,
            y: 10.0,
            w: 20.0,
            h: 200.0,
            text: "Ruler".into(),
            size: 12.0,
            colour: 0xFFDA_DADA,
        };
        let frame = UiFrame {
            shapes: vec![
                text("Layer 1", 10.0),
                text("Animation", 40.0),
                up,
                text("Window", 70.0),
                text("Navigator", 100.0),
            ],
            canvas_x: 0.0,
            canvas_y: 0.0,
            canvas_w: 0.0,
            canvas_h: 0.0,
            field: None,
            background: 0xFF2B_2B2B,
            revision: 0,
            resize_edge: None,
            system_text: vec![1, 3],
            system_face: vec![4],
            fade_from: 0,
            fade_to: 0,
            fade: 1.0,
            border_from: 0,
            border_to: 0,
            navigation_bar: false,
        };
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().set_fonts(interface_fonts(BUILT_IN, BUILT_IN));
            paint(ui, &session, &mut state, &frame);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let laid = |words: &str| {
            shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Text(t) if t.galley.text() == words)).count()
        };
        assert_eq!([laid("Layer 1"), laid("Animation"), laid("Ruler"), laid("Window")], [2, 1, 2, 1]);
        assert_eq!(laid("Navigator"), 1);
        // the palettes' words once where they are in the system's face for them
        assert_eq!([passes(false, true), passes(false, false), passes(true, true), passes(true, false)], [2, 1, 1, 1]);
        // the menus' words, the tabs' and the titles' in the system's face, the palettes' in their own
        let family = |words: &str| {
            shapes.iter().find_map(|c| match &c.shape {
                egui::Shape::Text(t) if t.galley.text() == words => {
                    t.galley.job.sections.first().map(|s| s.format.font_id.family.clone())
                }
                _ => None,
            })
        };
        for (words, system) in
            [("Layer 1", false), ("Animation", true), ("Ruler", false), ("Window", true), ("Navigator", true)]
        {
            let want = if system { system_family() } else { egui::FontFamily::Proportional };
            assert_eq!(family(words), Some(want), "{words}");
        }
    }

    #[test]
    fn two_passes_of_the_covered_edges_light_them_as_the_lit_pictures_did_within_a_level() {
        // a letter's edge over what is under it: the GPU blends the colour, then keeps whole levels,
        // pass by pass; over the measured grounds of the dark palettes and dialogs and the light ones
        let pass = |under: f32, over: f32, a: f32| (over * a + under * (1.0 - a)).round();
        let level =
            |f: FontColorTransferFunction, c: u8| f.to_atlas_color(Color32::from_white_alpha(c)).a() as f32 / 255.0;
        for (ink, ground) in [(218.0, 63.0), (218.0, 78.0), (51.0, 230.0), (51.0, 255.0)] {
            for c in 0..=255u8 {
                let lit = pass(ground, ink, level(FontColorTransferFunction::TwoCoverageMinusCoverageSq, c));
                let a = level(FontColorTransferFunction::Off, c);
                let twice = pass(pass(ground, ink, a), ink, a);
                assert!((twice - lit).abs() <= 1.0, "{c} over {ground}: {twice} for {lit}");
            }
        }
    }

    #[test]
    fn a_fields_letters_are_laid_again_without_its_selections_box() {
        let ctx = egui::Context::default();
        let mut kept = None;
        ctx.run_ui(egui::RawInput::default(), |ui| {
            let mut galley =
                ui.painter().layout_no_wrap("Illustration 2".into(), FontId::proportional(12.0), Color32::WHITE);
            let plain = galley.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            let range =
                egui::text_selection::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(5));
            egui::text_selection::visuals::paint_text_selection(&mut galley, ui.visuals(), &range, None);
            let selected = galley.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            let letters = letters_only(&galley);
            let again = letters.rows.iter().map(|r| r.row.visuals.mesh.indices.len()).sum::<usize>();
            kept = Some((plain, selected, again));
        })
        .drop_without_applying_deltas();
        // the box is two triangles; the letters' all kept
        let (plain, selected, again) = kept.expect("laid out");
        assert!(plain >= 6 * 13, "{plain}");
        assert_eq!((selected, again), (plain + 6, plain));
    }

    #[test]
    fn a_pixel_square_rectangle_is_painted_whole() {
        // the value boxes' corner pixels at 150 %: a rectangle a pixel square came out as nothing (egui
        // drew it as a line it shortened to no length); a pixel-tall rim below it and a wide box stay
        // egui's own rectangles, whose rounding placed every thin line and box
        let ppp = 1.5;
        let colour = argb(0x718A_8A8A);
        let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x / ppp, y / ppp), vec2(w / ppp, h / ppp));
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            fill(&painter, at(451.0, 1467.0, 1.0, 1.0), 0.0, colour, ppp);
            fill(&painter, at(452.0, 1480.0, 150.0, 1.0), 0.0, Color32::RED, ppp);
            fill(&painter, at(451.0, 1500.0, 20.0, 10.0), 0.0, Color32::BLUE, ppp);
        });
        let shapes = std::mem::take(&mut out.shapes);
        out.drop_without_applying_deltas();
        let meshes: Vec<bool> = shapes.iter().map(|s| matches!(s.shape, egui::Shape::Mesh(_))).collect();
        assert_eq!(meshes, [true, false, false], "only the pixel square is laid as a mesh");
        let prims = ctx.tessellate(shapes, ppp);
        let centre = |x: f32, y: f32| sample(&prims, pos2((x + 0.5) / ppp, (y + 0.5) / ppp));
        assert_eq!(centre(451.0, 1467.0), Some(colour), "the corner pixel");
        for (x, y) in [(450.0, 1467.0), (451.0, 1466.0), (451.0, 1468.0)] {
            assert_eq!(centre(x, y), None, "next to it: {x}, {y}");
        }
        // (egui's own rectangle: its feathered edge leaves see-through colour beside it)
        let seen = |c: Option<Color32>| c.filter(|c| c.a() > 0);
        assert_eq!(
            [seen(centre(451.0, 1500.0)), seen(centre(470.0, 1509.0)), seen(centre(471.0, 1509.0))],
            [Some(Color32::BLUE), Some(Color32::BLUE), None]
        );
    }

    #[test]
    fn the_value_boxes_rims_and_corners_blend_to_the_measured_greys() {
        // the GPU blends the colour premultiplied to whole levels over what is under it: the light rim
        // at the dark theme's strength came out #A2A2A2 over the bar where #A3A3A3 was measured
        use craftstudiopaint_core::ui::theme::{DARK, LIGHT};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, rim_bar, rim_shape, corner) in
            [(&DARK, 0x848484, 0x7D7D7D, 0x6E6E6E), (&LIGHT, 0xA3A3A3, 0x959595, 0xC3C3C3)]
        {
            let got = [over(th.value_rim, th.bar), over(th.value_rim, th.track), over(th.value_corner, th.bar)];
            assert_eq!(got, [rim_bar, rim_shape, corner], "{:06X}", th.bar);
        }
    }

    #[test]
    fn the_tick_boxes_and_name_boxes_corners_blend_to_the_measured_colours() {
        // measured at 150 %: the tick box's corner pixels #BBBBBB, #A1A1A1, #D7D7D7 over the light
        // rows and #333333, #2B2B2B, #3A3A3A over the dark; the chosen sub tool's name box's corner
        // and the two beside it #596173 and #505661 over the dark chosen row, #BCD0E1 and #CAD7E2
        // over the light (within a level each)
        use craftstudiopaint_core::ui::theme::{DARK, LIGHT, NAME_ROUNDING, TICK_ROUNDING};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, want) in [(&LIGHT, [0xBBBBBB, 0xA1A1A1, 0xD7D7D7]), (&DARK, [0x333333, 0x2B2B2B, 0x3A3A3A])] {
            let got = TICK_ROUNDING.map(|a| over((a << 24) | th.tick_box, th.list));
            assert_eq!(got, want, "over {:06X}", th.list);
        }
        let near = |a: u32, b: u32| [0, 8, 16].iter().all(|s| ((a >> s) & 0xFF).abs_diff((b >> s) & 0xFF) <= 1);
        for (th, want) in [(&DARK, [0x596173, 0x505661]), (&LIGHT, [0xBCD0E1, 0xCAD7E2])] {
            let got = NAME_ROUNDING.map(|a| over((a << 24) | th.selected_row, th.chosen_row));
            assert!(near(got[0], want[0]) && near(got[1], want[1]), "{got:06X?} for {want:06X?}");
        }
    }

    #[test]
    fn the_preferences_check_boxes_corners_blend_to_the_measured_colours() {
        // measured at 150 % on the Preferences' Interface page: the check box's corner pixel, the two
        // beside it and the one inside them #DDDDDD, #B1B1B1, #D0D0D0 over the light page and #505050,
        // #727272, #666666 over the dark (each the box's fill, then its rim, at their strengths)
        use craftstudiopaint_core::ui::theme::{CHECK_ROUNDING, DARK, LIGHT};
        let over = |argb_: u32, under: u32| -> u32 {
            let c = argb(argb_);
            let k = 1.0 - c.a() as f32 / 255.0;
            let d = |s: u32| ((under >> s) & 0xFF) as f32;
            let mix = |p: u8, s: u32| ((p as f32 + d(s) * k).round() as u32) << s;
            mix(c.r(), 16) | mix(c.g(), 8) | mix(c.b(), 0)
        };
        for (th, want) in [(&LIGHT, [0xDDDDDD, 0xB1B1B1, 0xD0D0D0]), (&DARK, [0x505050, 0x727272, 0x666666])] {
            let got =
                CHECK_ROUNDING.map(|[f, r]| over((r << 24) | th.pref_box_rim, over((f << 24) | th.pref_box, th.list)));
            assert_eq!(got, want, "over {:06X}", th.list);
        }
    }

    #[test]
    fn pictures_sit_on_whole_pixels_as_filled_rectangles_do() {
        // a thumbnail's rim from 578.5 px fills from 579 (rounded), so its picture 2 px in from 580.5 px
        // must start at 581 as well, not cover row 580 (seen at 150 %: the picture a pixel high)
        for ppp in [2.0, 1.5] {
            let rim = Rect::from_min_size(pos2(10.0, 578.5 / ppp), vec2(26.0 / ppp, 26.0 / ppp));
            let pic = on_pixels(rim.shrink(2.0 / ppp), ppp);
            assert_eq!(((pic.min.y * ppp).round(), (pic.max.y * ppp).round()), (581.0, 603.0), "at {ppp}");
            assert!(((pic.min.y * ppp) - 581.0).abs() < 1e-3, "at {ppp}: {pic:?}");
        }
        // a picture already on whole pixels stays where it is
        let ppp = 1.5;
        let whole = Rect::from_min_size(pos2(4.0 / ppp, 8.0 / ppp), vec2(22.0 / ppp, 22.0 / ppp));
        let kept = on_pixels(whole, ppp);
        assert!((kept.min - whole.min).length() < 1e-4 && (kept.max - whole.max).length() < 1e-4);
    }
}
