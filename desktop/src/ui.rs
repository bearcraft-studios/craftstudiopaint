//! The editor's interface in egui: the core lays the whole window out (`Session::ui_frame`) and
//! this paints its shapes, hands it the pointer, the wheel and the keys, shows the text field it
//! asks for, and runs the system's file dialogs when it asks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use craftstudiopaint_core::{
    FileKind, HeldKeys, Icon, Phase, PointerEvent, PointerKind, Session, Shape, UiFrame, UiRequest, ui::Align,
};
use egui::{Align2, Color32, FontId, Pos2, Rect, Stroke, TextureHandle, TextureOptions, Ui, pos2, vec2};

/// An `0xAARRGGBB` colour from the core.
pub fn argb(c: u32) -> Color32 {
    Color32::from_rgba_unmultiplied((c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8)
}

/// What the interface itself keeps: the pointers held, the window's last size, the pictures sent
/// to the GPU, the file last written.
#[derive(Default)]
pub struct UiState {
    /// The mouse's button is held.
    mouse_down: bool,
    /// Touches (and pens) held.
    touches: Vec<u64>,
    held: HeldKeys,
    /// The window's size and scale the core was last told.
    viewport: Option<(f32, f32, f32)>,
    fonts: bool,
    icons: HashMap<(Icon, u32), TextureHandle>,
    images: HashMap<u64, (u64, TextureHandle)>,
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
    /// The system took the mouse's press over (moving or resizing the window): its release won't
    /// come.
    pub fn release_mouse(&mut self) {
        self.mouse_down = false;
    }
}

pub fn editor(ui: &mut Ui, session: &Session, state: &mut UiState) {
    if !state.fonts {
        let mut fonts = egui::FontDefinitions::default();
        // the interface's face, the core measuring its text with the same one
        let face = craftstudiopaint_core::engine::text::interface_face();
        fonts.font_data.insert("inter".into(), egui::FontData::from_static(face).into());
        if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
            family.insert(0, "inter".into());
        }
        ui.ctx().set_fonts(fonts);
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
    let frame = session.ui_frame();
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
    requests(session, state);
    // a stroke spraying while the pen is held still wants frames; a selection's border marches
    if session.tick() {
        ui.ctx().request_repaint();
    }
    let wake = session.ui_wake_after();
    if wake >= 0.0 {
        ui.ctx().request_repaint_after(std::time::Duration::from_secs_f64(wake));
    }
}

/// Paints the frame's shapes in order.
fn paint(ui: &Ui, session: &Session, state: &mut UiState, frame: &UiFrame) {
    let full = ui.max_rect();
    let mut painter = ui.painter().with_clip_rect(full);
    let ctx = ui.ctx().clone();
    let ppp = ctx.pixels_per_point();
    let o = full.min.to_vec2();
    let r = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y) + o, vec2(w, h));
    let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
    for s in &frame.shapes {
        match s {
            Shape::Rect { x, y, w, h, colour, radius } => {
                painter.rect_filled(r(*x, *y, *w, *h), *radius, argb(*colour));
            }
            Shape::Outline { x, y, w, h, colour, width, radius } => {
                let stroke = Stroke::new(*width, argb(*colour));
                painter.rect_stroke(r(*x, *y, *w, *h), *radius, stroke, egui::StrokeKind::Inside);
            }
            Shape::Line { x0, y0, x1, y1, colour, width } => {
                painter.line_segment([pos2(*x0, *y0) + o, pos2(*x1, *y1) + o], Stroke::new(*width, argb(*colour)));
            }
            Shape::Disc { x, y, r: rad, colour } => {
                painter.circle_filled(pos2(*x, *y) + o, *rad, argb(*colour));
            }
            Shape::Ring { x, y, r: rad, colour, width } => {
                painter.circle_stroke(pos2(*x, *y) + o, *rad, Stroke::new(*width, argb(*colour)));
            }
            Shape::Text { x, y, w, h, text, size, colour, align } => {
                let b = r(*x, *y, *w, *h);
                let (at, anchor) = match align {
                    Align::Left => (pos2(b.left(), b.center().y), Align2::LEFT_CENTER),
                    Align::Centre => (b.center(), Align2::CENTER_CENTER),
                    Align::Right => (pos2(b.right(), b.center().y), Align2::RIGHT_CENTER),
                };
                let clip = painter.clip_rect().intersect(b.expand(1.0));
                painter.with_clip_rect(clip).text(at, anchor, text, FontId::proportional(*size), argb(*colour));
            }
            Shape::TextUp { x, y, w, h, text, size, colour } => {
                let b = r(*x, *y, *w, *h);
                let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(*size), argb(*colour));
                let (tw, th) = (galley.size().x, galley.size().y);
                // turned a quarter to the left about its top left corner: it then runs up from there
                let at = pos2(b.center().x - th / 2.0, b.center().y + tw / 2.0);
                let shape =
                    egui::epaint::TextShape::new(at, galley, argb(*colour)).with_angle(-std::f32::consts::FRAC_PI_2);
                let clip = painter.clip_rect().intersect(b.expand(1.0));
                painter.with_clip_rect(clip).add(shape);
            }
            Shape::Glyph { x, y, w, h, icon, colour } => {
                let px = (w * ppp).round().clamp(1.0, 512.0) as u32;
                let tex = state.icons.entry((*icon, px)).or_insert_with(|| {
                    let mask = craftstudiopaint_core::ui::icons::mask(*icon, px);
                    let rgba: Vec<u8> = mask.iter().flat_map(|a| [255, 255, 255, *a]).collect();
                    let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
                    ctx.load_texture(format!("icon {icon:?} {px}"), img, TextureOptions::LINEAR)
                });
                painter.image(tex.id(), r(*x, *y, *w, *h), whole, argb(*colour));
            }
            Shape::Image { x, y, w, h, id, version } => {
                let current = state.images.get(id).is_some_and(|(v, _)| v == version);
                if !current && let Some(img) = session.ui_image(*id) {
                    let size = [img.width as usize, img.height as usize];
                    let picture = egui::ColorImage::from_rgba_unmultiplied(size, &img.rgba);
                    match state.images.get_mut(id) {
                        Some((v, tex)) => {
                            tex.set(picture, TextureOptions::LINEAR);
                            *v = img.version;
                        }
                        None => {
                            let tex = ctx.load_texture(format!("image {id}"), picture, TextureOptions::LINEAR);
                            state.images.insert(*id, (img.version, tex));
                        }
                    }
                }
                if let Some((_, tex)) = state.images.get(id) {
                    painter.image(tex.id(), r(*x, *y, *w, *h), whole, Color32::WHITE);
                }
            }
            Shape::Checker { x, y, w, h, cell, a, b } => {
                let area = r(*x, *y, *w, *h);
                painter.rect_filled(area, 0.0, argb(*a));
                let cell = cell.max(1.0);
                let (cols, rows) = ((w / cell).ceil() as i32, (h / cell).ceil() as i32);
                let checker = painter.with_clip_rect(painter.clip_rect().intersect(area));
                for j in 0..rows.min(400) {
                    for i in 0..cols.min(400) {
                        if (i + j) % 2 == 1 {
                            let p = area.min + vec2(i as f32 * cell, j as f32 * cell);
                            checker.rect_filled(Rect::from_min_size(p, vec2(cell, cell)), 0.0, argb(*b));
                        }
                    }
                }
            }
            Shape::Clip { x, y, w, h } => painter = ui.painter().with_clip_rect(r(*x, *y, *w, *h).intersect(full)),
            Shape::Unclip => painter = ui.painter().with_clip_rect(full),
        }
    }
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
            let edit = edit
                .desired_width(rect.width() - 8.0)
                .font(FontId::proportional(f.size))
                .text_color(argb(f.colour))
                .background_color(argb(f.background))
                .margin(egui::Margin::symmetric(4, 2))
                .min_size(rect.size());
            let output = ui.allocate_ui(rect.size(), |ui| edit.show(ui)).inner;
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
        if let egui::Event::Key { key, pressed, modifiers, .. } = event
            && let Some(name) = key_name(key)
        {
            if pressed {
                session.key(name.to_owned(), modifiers.ctrl || modifiers.command, modifiers.shift, modifiers.alt);
            } else {
                session.key_up(name.to_owned());
            }
        }
    }
}

/// Hands the pointers to the core, in screen pixels: it decides what is the interface's and what
/// the canvas's.
fn pointers(ui: &mut Ui, session: &Session, state: &mut UiState, ppp: f32) {
    let events = ui.input(|i| i.events.clone());
    let origin = ui.max_rect().min;
    let now = session.now();
    let px = |p: Pos2| ((p.x - origin.x) * ppp, (p.y - origin.y) * ppp);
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
                if pressed {
                    state.mouse_down = true;
                    send(0, Phase::Down, PointerKind::Mouse, pos, 1.0);
                } else if state.mouse_down {
                    state.mouse_down = false;
                    send(0, Phase::Up, PointerKind::Mouse, pos, 1.0);
                }
            }
            egui::Event::PointerMoved(pos) if state.touches.is_empty() => {
                if state.mouse_down {
                    send(0, Phase::Move, PointerKind::Mouse, pos, 1.0);
                } else {
                    let (x, y) = px(pos);
                    session.hover(x, y);
                }
            }
            egui::Event::PointerGone if state.mouse_down => {
                state.mouse_down = false;
                send(0, Phase::Cancel, PointerKind::Mouse, origin, 1.0);
            }
            // the pointer left the window: nothing lit, no tooltip
            egui::Event::PointerGone => session.hover_gone(),
            egui::Event::MouseWheel { delta, unit, modifiers, .. } => {
                // with Shift some systems turn the wheel sideways
                let d = if delta.y == 0.0 && modifiers.shift { delta.x } else { delta.y };
                let notches = match unit {
                    egui::MouseWheelUnit::Point => d / 120.0,
                    egui::MouseWheelUnit::Line => d / 3.0,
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

/// Writes `bytes` whole: to a file beside the target, then over it.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".partial");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

fn file_name(path: &Path) -> String {
    path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_owned()
}

/// Reads the file at `path` and opens it (beside the documents open).
fn open_path(session: &Session, path: &Path) {
    match std::fs::read(path) {
        Ok(bytes) => {
            session.open_file_at(file_name(path), path.to_string_lossy().into_owned(), bytes);
        }
        Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(path))),
    }
}

/// Reads a file dropped on the window and hands it to the core (a sub tool file is brought in,
/// anything else opens beside the documents).
pub fn drop_path(session: &Session, path: &Path) {
    match std::fs::read(path) {
        Ok(bytes) => {
            session.drop_file(file_name(path), path.to_string_lossy().into_owned(), bytes);
        }
        Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(path))),
    }
}

/// Runs what the core asked for: the system's open and save dialogs, leaving.
fn requests(session: &Session, state: &mut UiState) {
    for r in session.take_requests() {
        match r {
            UiRequest::Quit => state.quit = true,
            UiRequest::ShareLog => {
                let name = craftstudiopaint_core::applog::shared_log_name();
                let picked = rfd::FileDialog::new().add_filter("Text", &["txt"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                if !craftstudiopaint_core::applog::write_log_to_share(path.to_string_lossy().into_owned()) {
                    session.tell(craftstudiopaint_core::applog::share_log_failed());
                }
            }
            _ if state.headless => {}
            UiRequest::Window { op } => state.window_ops.push(op),
            UiRequest::Open => {
                // our project files, .clip documents, and pictures made elsewhere
                let ext = FileKind::Project.extension();
                let old = craftstudiopaint_core::old_project_extension();
                let clip = FileKind::Clip.extension();
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported files", &[ext, old.as_str(), clip, "png", "psd", "jpg", "jpeg"])
                    .add_filter(craftstudiopaint_core::APP_NAME, &[ext, old.as_str()])
                    .add_filter(".clip", &[clip])
                    .add_filter("PNG", &["png"])
                    .add_filter("JPEG", &["jpg", "jpeg"])
                    .add_filter("Photoshop Document", &["psd"])
                    .pick_file();
                let Some(path) = picked else { continue };
                open_path(session, &path);
            }
            UiRequest::OpenLocation { location } => open_path(session, Path::new(&location)),
            UiRequest::ImportSubTool => {
                // the measured filters: all, sub tools, tool groups, Photoshop brushes
                let picked = rfd::FileDialog::new()
                    .add_filter("All supported formats", &["sut", "sutg", "abr"])
                    .add_filter("Tool file", &["sut"])
                    .add_filter("Tool group file", &["sutg"])
                    .add_filter("Photoshop brush file", &["abr"])
                    .pick_file();
                let Some(path) = picked else { continue };
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        session.import_sub_tool(file_name(&path), bytes);
                    }
                    Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(&path))),
                }
            }
            UiRequest::ExportSubTool { name } => {
                let picked = rfd::FileDialog::new().add_filter("Tool file", &["sut"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                match session.sub_tool_file() {
                    Ok(bytes) => {
                        if let Err(e) = write_whole(&path, &bytes) {
                            session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                        }
                    }
                    Err(e) => session.tell(e.to_string()),
                }
            }
            UiRequest::ChooseExport { name, kind } => {
                let filter = match kind {
                    FileKind::Png => "PNG",
                    FileKind::Jpeg => "JPEG",
                    FileKind::Bmp => "BMP",
                    FileKind::Tiff => "TIFF",
                    FileKind::Tga => "Targa",
                    FileKind::Webp => "WebP",
                    FileKind::Psb => "Photoshop Big Document",
                    FileKind::Pdf => "PDF",
                    _ => "Photoshop Document",
                };
                let picked =
                    rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                session.export_chosen(file_name(&path), path.to_string_lossy().into_owned(), kind);
            }
            UiRequest::ExportToolGroup { name } => {
                let picked =
                    rfd::FileDialog::new().add_filter("Tool group file", &["sutg"]).set_file_name(&name).save_file();
                let Some(path) = picked else { continue };
                match session.tool_group_file() {
                    Ok(bytes) => {
                        if let Err(e) = write_whole(&path, &bytes) {
                            session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                        }
                    }
                    Err(e) => session.tell(e.to_string()),
                }
            }
            UiRequest::ChooseFolder => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else { continue };
                let shown = folder.to_string_lossy().into_owned();
                session.folder_chosen(shown.clone(), shown);
            }
            UiRequest::SaveInFolder { folder, name, kind } => {
                let path = std::path::Path::new(&folder).join(&name);
                let ok = match session.file_bytes(kind) {
                    Ok(bytes) => match write_whole(&path, &bytes) {
                        Ok(()) => true,
                        Err(e) => {
                            session.tell(format!("{name} couldn't be saved: {e}"));
                            false
                        }
                    },
                    Err(e) => {
                        session.tell(e.to_string());
                        false
                    }
                };
                session.saved_in_folder(ok);
            }
            UiRequest::ExportSubTools => {
                let Some(folder) = rfd::FileDialog::new().pick_folder() else { continue };
                for i in 0..session.group_sub_tool_count() {
                    let path = folder.join(session.group_sub_tool_name(i));
                    match session.group_sub_tool_bytes(i) {
                        Ok(bytes) => {
                            if let Err(e) = write_whole(&path, &bytes) {
                                session.tell(format!("{} couldn't be saved: {e}", file_name(&path)));
                                break;
                            }
                        }
                        Err(e) => {
                            session.tell(e.to_string());
                            break;
                        }
                    }
                }
            }
            UiRequest::PasteClipboard { new_document, shown } => {
                // a picture copied in another app; else our own copy
                let image = arboard::Clipboard::new().and_then(|mut c| c.get_image());
                match image {
                    Ok(img) => {
                        let (w, h) = (img.width as u32, img.height as u32);
                        if !session.paste_pixels(w, h, img.bytes.into_owned(), new_document) && !new_document {
                            session.paste_own(shown);
                        }
                    }
                    Err(_) if !new_document => {
                        session.paste_own(shown);
                    }
                    Err(_) => {}
                }
            }
            UiRequest::ClaimClipboard => {
                // our own copy is what pastes now: the system's clipboard lets go of a picture
                if let Ok(mut c) = arboard::Clipboard::new() {
                    let _ = c.clear();
                }
            }
            UiRequest::OpenPicture => {
                // a Color Match source
                let picked = rfd::FileDialog::new().add_filter("Pictures", &["png", "jpg", "jpeg"]).pick_file();
                let Some(path) = picked else { continue };
                match std::fs::read(&path) {
                    Ok(bytes) => {
                        session.add_picture(file_name(&path), bytes);
                    }
                    Err(e) => session.tell(format!("{} couldn't be read: {e}", file_name(&path))),
                }
            }
            UiRequest::Save { name, kind, ask, location } => {
                let known = if ask { None } else { location.map(PathBuf::from) };
                let path = match known {
                    Some(p) => p,
                    None => {
                        let filter = match kind {
                            FileKind::Project => craftstudiopaint_core::APP_NAME,
                            FileKind::Png => "PNG",
                            FileKind::Psd => "Photoshop Document",
                            FileKind::Jpeg => "JPEG",
                            FileKind::Bmp => "BMP",
                            FileKind::Tiff => "TIFF",
                            FileKind::Tga => "Targa",
                            FileKind::Webp => "WebP",
                            FileKind::Psb => "Photoshop Big Document",
                            FileKind::Pdf => "PDF",
                            FileKind::Clip => ".clip",
                        };
                        let mut dialog =
                            rfd::FileDialog::new().add_filter(filter, &[kind.extension()]).set_file_name(&name);
                        // the document's own formats: either may be chosen
                        if kind == FileKind::Project {
                            dialog = dialog.add_filter(".clip", &[FileKind::Clip.extension()]);
                        } else if kind == FileKind::Clip {
                            dialog =
                                dialog.add_filter(craftstudiopaint_core::APP_NAME, &[FileKind::Project.extension()]);
                        }
                        let Some(p) = dialog.save_file() else {
                            // what waited on this save (a prompt's) stays undone
                            session.save_cancelled();
                            continue;
                        };
                        p
                    }
                };
                // the document saved as either of its formats: the name chosen says which
                let kind = if kind.is_document() { FileKind::document_of(&file_name(&path)) } else { kind };
                let bytes = match session.file_bytes(kind) {
                    Ok(b) => b,
                    Err(e) => {
                        session.tell(e.to_string());
                        continue;
                    }
                };
                match write_whole(&path, &bytes) {
                    Ok(()) => {
                        session.saved_at(file_name(&path), path.to_string_lossy().into_owned(), kind);
                    }
                    Err(e) => session.tell(format!("{} couldn't be saved: {e}", file_name(&path))),
                }
            }
        }
    }
}
