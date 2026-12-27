//! The desktop app: a thin egui interface over `craftstudiopaint-core`. The window, its GPU
//! surface and the interface's drawing are here; what the canvas is and where it shows come from
//! the core's [`Session`], as they do for the Android app.

// no console window behind the app on Windows (a debug build keeps it, for the log)
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ending;
mod files;
#[cfg(target_os = "macos")]
mod finder;
mod memory;
mod pen;
mod screen;
mod snap;
mod snapshot;
mod touch_screen;
mod ui;
mod video;

use std::sync::Arc;

use craftstudiopaint_core::applog::{self, stall};
use craftstudiopaint_core::{APP_NAME, Session};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{Window, WindowId};

fn main() {
    let system = env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).build();
    applog::install(Some(Box::new(system)));
    if args_say_snapshot() {
        // (a headless snapshot keeps no log file)
    } else if let Some(dir) = settings_folder().parent() {
        applog::set_log_folder(dir.join("logs").to_string_lossy().into_owned());
        stall::watch();
    }
    log::info!("{APP_NAME} {} (core {})", env!("CRAFTSTUDIOPAINT_VERSION"), craftstudiopaint_core::core_version());
    let cores = std::thread::available_parallelism().map_or(0, usize::from);
    let chip = std::env::var("PROCESSOR_IDENTIFIER").unwrap_or_else(|_| "chip not told".to_owned());
    applog::tell("device", &format!("{chip}, {cores} cores"));
    let args: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    // the system's faces where it has those the app we match uses
    let faces = craftstudiopaint_core::use_system_interface_faces();
    log::info!(
        "interface text: the menus in {}, the palettes and dialogs in {}",
        if faces.interface { "the system's face" } else { "the built-in face" },
        if faces.words { "the system's face for them" } else { "the menus'" },
    );
    if args.first().is_some_and(|a| a == "--snapshot") {
        if let Err(e) = snapshot::run(args.get(1..).unwrap_or_default()) {
            log::error!("snapshot: {e}");
            std::process::exit(1);
        }
        return;
    }
    let event_loop = match EventLoop::new() {
        Ok(l) => l,
        Err(e) => {
            log::error!("the window's event loop couldn't be made: {e}");
            return;
        }
    };
    event_loop.set_control_flow(ControlFlow::Wait);
    // a Mac hands the files opened from the Finder to the app as it runs, not in its arguments
    #[cfg(target_os = "macos")]
    finder::watch();
    let mut app = App {
        wake: event_loop.create_proxy(),
        pointer_at: (0.0, 0.0),
        session: None,
        screen: None,
        ui: ui::UiState::default(),
        title: String::new(),
        started: std::time::Instant::now(),
        framed: false,
        snap_over: false,
        memory_read: None,
        losses: craftstudiopaint_core::gpu::Losses::default(),
        screen_due: None,
    };
    if let Err(e) = event_loop.run_app(&mut app) {
        log::error!("the window's event loop stopped: {e}");
        // (the display it was on gone, as its session ended)
        ending::keep(ending::MOST);
    }
}

struct App {
    /// Wakes the app for a pen read beside the window's own events.
    wake: winit::event_loop::EventLoopProxy<()>,
    /// Where the mouse pointer last was, window pixels.
    pointer_at: (f32, f32),
    /// The document open.
    session: Option<Arc<Session>>,
    screen: Option<screen::Screen>,
    ui: ui::UiState,
    /// The window's title as last set.
    title: String,
    /// When the app started, and whether a frame has been shown since (the log says how long the
    /// window took to open, find its GPU and show its first frame).
    started: std::time::Instant,
    framed: bool,
    /// The pointer over the maximise button as the system last told (its snap layouts showing).
    snap_over: bool,
    /// When the system's memory in use was last asked (the Information palette shows it).
    memory_read: Option<std::time::Instant>,
    /// The GPU devices lost since the start.
    losses: craftstudiopaint_core::gpu::Losses,
    /// When the window's next screen is made (its GPU's device lost again so soon that it waits).
    screen_due: Option<(Arc<Window>, std::time::Instant)>,
}

impl App {
    /// The GPU's device was lost (its driver reset, updated or out of memory): the documents are the
    /// core's, so the window gets a new screen and shows them again; what isn't saved is kept first.
    fn screen_again(&mut self, event_loop: &ActiveEventLoop) {
        let Some(screen) = self.screen.take() else { return };
        if let Some(session) = &self.session {
            session.keep_recovery();
        }
        let wait = self.losses.lost(self.started.elapsed().as_secs_f64());
        log::warn!("the window's GPU device is made again in {wait} s ({} in a row)", self.losses.in_a_row());
        let window = Arc::clone(&screen.window);
        // the window takes one surface at a time
        drop(screen);
        self.screen_due = Some((window, std::time::Instant::now() + std::time::Duration::from_secs_f64(wait)));
        self.screen_if_due(event_loop);
    }

    /// Makes the window's next screen once it is due; one that can't be made is tried again a few
    /// times, then the app ends (what isn't saved opens again at the next start).
    fn screen_if_due(&mut self, event_loop: &ActiveEventLoop) {
        let Some((window, at)) = self.screen_due.take() else { return };
        if at > std::time::Instant::now() {
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
            self.screen_due = Some((window, at));
            return;
        }
        match screen::Screen::new(Arc::clone(&window), &event_loop.owned_display_handle()) {
            Ok(mut screen) => {
                screen.set_canvas_budget(self.losses.budget(u64::MAX));
                self.ui.screen_made_again();
                screen.window.request_redraw();
                self.screen = Some(screen);
            }
            Err(e) if self.losses.in_a_row() < GPU_TRIES => {
                log::error!("no GPU for the window: {e}");
                let wait = self.losses.lost(self.started.elapsed().as_secs_f64());
                let at = std::time::Instant::now() + std::time::Duration::from_secs_f64(wait);
                event_loop.set_control_flow(ControlFlow::WaitUntil(at));
                self.screen_due = Some((window, at));
            }
            Err(e) => {
                log::error!("no GPU for the window, tried {GPU_TRIES} times: the app ends: {e}");
                event_loop.exit();
            }
        }
    }
}

/// The screen the window opens on, for the log.
fn tell_screen(window: &Window) {
    let size = window.inner_size();
    let screen = window.current_monitor().map_or("a screen not told".to_owned(), |m| {
        let hz = m.refresh_rate_millihertz().map_or(String::new(), |r| format!(", {} Hz", (r + 500) / 1000));
        format!("a screen of {}\u{d7}{} px{hz}", m.size().width, m.size().height)
    });
    let (w, h, scale) = (size.width, size.height, window.scale_factor() * 100.0);
    applog::tell("device", &format!("a window of {w}\u{d7}{h} px on {screen}, drawn at {scale:.0}%"));
}

/// How often in a row the window's GPU device is made before the app gives up.
const GPU_TRIES: u32 = 8;

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.screen.is_some() || self.screen_due.is_some() {
            return;
        }
        let _busy = stall::Busy::with(stall::Doing::Start);
        // on Windows the interface draws the window's own title bar (as the app we match does)
        let own_title = cfg!(windows);
        let attributes = Window::default_attributes()
            .with_title(APP_NAME)
            .with_window_icon(app_icon())
            .with_decorations(!own_title)
            .with_inner_size(LogicalSize::new(1440.0, 900.0))
            .with_min_inner_size(LogicalSize::new(640.0, 480.0))
            // shown once its GPU is ready: the GPU's start holds the window's thread for seconds on
            // a busy PC, and a shown window would stand white and "not responding" meanwhile
            .with_visible(false);
        let window = match event_loop.create_window(attributes) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                log::error!("the window couldn't be opened: {e}");
                event_loop.exit();
                return;
            }
        };
        tell_screen(&window);
        pen::watch(&window, self.wake.clone());
        let session = Session::new();
        // the interface's sizes follow whether there is a touch screen (the core's rule), unless
        // the kept settings say otherwise
        session.set_touch_screen(touch_screen::present());
        session.set_reduce_motion(touch_screen::less_motion());
        // Display resolution settings start from the screen's own resolution
        if let Some((px, mm)) = touch_screen::width() {
            session.set_screen(px, mm, window.scale_factor() as f32);
        }
        session.set_own_title_bar(own_title);
        session.use_settings_but_tools(settings_folder().to_string_lossy().into_owned());
        // pictures copied in other apps paste in, and our own copies take the clipboard
        session.set_system_clipboard(true);
        // Batch export starts in the documents folder (measured)
        if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
            let docs = std::path::Path::new(&home).join("Documents");
            if docs.is_dir() {
                let s = docs.to_string_lossy().into_owned();
                session.set_documents_folder(s.clone(), s);
            }
        }
        // the system's fonts for the text tool, listed while the window opens
        let fonts = Arc::clone(&session);
        let _ = std::thread::Builder::new().name("fonts".into()).spawn(move || {
            let n = fonts.use_font_folders(craftstudiopaint_core::system_font_folders());
            log::info!("{n} font faces listed");
        });
        // a file read or written: the window shows it
        let waked = Arc::downgrade(&window);
        self.ui.files.wake_with(move || {
            if let Some(w) = waked.upgrade() {
                w.request_redraw();
            }
        });
        self.ui.files.start(&session);
        // the files named on the command line (the system's Open with) open at the start
        let (named, missing) = named_files(std::env::args_os().skip(1));
        for path in named {
            self.ui.files.open(&session, path);
        }
        for path in missing {
            let place = path.to_string_lossy().into_owned();
            session.open_failed(files::file_name(&path), place, String::new(), true);
        }
        ending::follow(&session);
        #[cfg(unix)]
        ending::watch();
        self.session = Some(session);
        match screen::Screen::new(window, &event_loop.owned_display_handle()) {
            Ok(screen) => {
                log::info!("the window's GPU ready after {} ms", self.started.elapsed().as_millis());
                // the system's snap layouts on the interface's own maximise button
                #[cfg(windows)]
                if own_title && !snap::install(&screen.window) {
                    log::warn!("the maximise button couldn't be told to the system");
                }
                screen.window.set_visible(true);
                screen.window.request_redraw();
                self.screen = Some(screen);
            }
            Err(e) => {
                log::error!("no GPU for the window: {e}");
                event_loop.exit();
            }
        }
    }

    // a frame the interface asked for after a while (a tooltip coming up): the loop wakes for it
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.screen_if_due(event_loop);
        #[cfg(target_os = "macos")]
        if let Some(session) = &self.session {
            for path in finder::take() {
                self.ui.files.open(session, path);
            }
        }
        let Some(screen) = self.screen.as_mut() else { return };
        match screen.next_frame {
            Some(at) if at <= std::time::Instant::now() => {
                screen.next_frame = None;
                screen.window.request_redraw();
                event_loop.set_control_flow(ControlFlow::Wait);
            }
            Some(at) => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            None => event_loop.set_control_flow(ControlFlow::Wait),
        }
    }

    /// A pen read by the app itself did something: its touches and hovering, as winit's would come.
    fn user_event(&mut self, event_loop: &ActiveEventLoop, (): ()) {
        let Some((id, scale)) = self.screen.as_ref().map(|s| (s.window.id(), s.window.scale_factor())) else { return };
        pen::take_events(scale, |event| self.window_event(event_loop, id, event));
    }

    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        // before winit closes the connection the pens are read on
        pen::stop();
        // not by its window closing, which asks about what isn't saved: a Mac's Quit, no GPU to be had
        if !self.ui.quit {
            ending::keep(ending::MOST);
            // (with no GPU it isn't as it should)
            if self.screen.is_some() {
                applog::log_app_closed();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, mut event: WindowEvent) {
        let Some(screen) = self.screen.as_mut() else { return };
        let _busy = stall::Busy::with(stall::Doing::Other);
        // Ctrl+C, Ctrl+X and Ctrl+V are the canvas's, as keys, while nothing is typed in a field
        screen.egui.set_clipboard_shortcuts(self.ui.typing());
        // what a pen says is kept with its event, by the event's place among the frame's
        let place = screen.egui.egui_input().events.len();
        match &mut event {
            WindowEvent::Touch(t) => {
                use winit::event::TouchPhase as T;
                let taken_back = matches!(t.phase, T::Started | T::Ended) && pen::was_taken_back(t.id);
                if t.phase == T::Started {
                    // whether it is a finger or a pen: asked now, the system forgets it with the lift
                    self.ui.touch_begins(t.id, pen::is_pen(t.id).or_else(|| touch_screen::is_pen(t.id)));
                } else if taken_back {
                    // a palm the system made out: no lift
                    t.phase = T::Cancelled;
                }
                self.ui.pen_told(place, pen::Told::touch(t.id));
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer_at = (position.x as f32, position.y as f32);
                self.ui.pen_told(place, pen::Told::mouse(self.pointer_at, pen::PointerDid::Move));
            }
            WindowEvent::MouseInput { state, .. } => {
                let did = if state.is_pressed() { pen::PointerDid::Press } else { pen::PointerDid::Lift };
                self.ui.pen_told(place, pen::Told::mouse(self.pointer_at, did));
            }
            _ => {}
        }
        let response = screen.egui.on_window_event(&screen.window, &event);
        match event {
            // closing asks to save a changed document first (the core says when it may go)
            WindowEvent::CloseRequested => {
                if let Some(session) = &self.session {
                    session.request_quit();
                }
                screen.window.request_redraw();
            }
            WindowEvent::Resized(size) => {
                screen.resize(size.width, size.height);
                if let Some(session) = &self.session {
                    session.set_window_maximised(screen.window.is_maximized());
                }
                screen.window.request_redraw();
            }
            // a file dropped on the window: a sub tool file is brought in, anything else opens
            WindowEvent::DroppedFile(path) => {
                if let Some(session) = &self.session {
                    self.ui.files.take_dropped(session, path);
                }
                screen.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                if let Some(session) = &self.session {
                    // the memory in use, asked again each minute at most
                    if self.memory_read.is_none_or(|at| at.elapsed() >= memory::EVERY) {
                        self.memory_read = Some(std::time::Instant::now());
                        if let Some(m) = memory::in_use() {
                            let (system, app) = m.percents();
                            session.set_device_memory(m.total);
                            session.set_memory_use(system, app);
                            session.tell_memory(&m, false);
                        }
                    }
                    let before = session.revision();
                    screen.frame(session, &mut self.ui);
                    if screen.lost() {
                        self.screen_again(event_loop);
                        return;
                    }
                    if !self.framed {
                        self.framed = true;
                        log::info!("the first frame shown after {} ms", self.started.elapsed().as_millis());
                        if let Some(folder) = settings_folder().parent() {
                            pen::start_tablet(&screen.window, folder);
                        }
                    }
                    // the maximise button told to the system (its snap layouts come up over it), and
                    // what the system keeps to itself there handed to the interface: the pointer
                    // over it and its presses
                    snap::set_button(session.maximise_button());
                    let (over, clicked) = snap::take();
                    match over {
                        Some((x, y)) => session.hover(x, y),
                        None if self.snap_over => session.hover_gone(),
                        None => {}
                    }
                    self.snap_over = over.is_some();
                    if clicked {
                        self.ui.window_ops.push(craftstudiopaint_core::WindowOp::ToggleMaximise);
                    }
                    if session.revision() != before {
                        screen.window.request_redraw();
                    }
                    window_ops(&screen.window, &mut self.ui);
                    // the title follows the document (its name, size and zoom)
                    let title = session.title();
                    if title != self.title {
                        screen.window.set_title(&title);
                        self.title = title;
                    }
                    if self.ui.quit {
                        session.keep_settings();
                        applog::log_app_closed();
                        event_loop.exit();
                    }
                }
            }
            WindowEvent::Focused(true) => {
                // (it may have been turned on or off in the system's settings meanwhile)
                if let Some(session) = &self.session {
                    session.set_reduce_motion(touch_screen::less_motion());
                }
                if response.repaint {
                    screen.window.request_redraw();
                }
            }
            // another window comes to the front: the app runs on
            WindowEvent::Focused(false) => {
                applog::log_window_left();
                // what isn't saved kept for a start after the app stops, as the settings are
                if let Some(session) = &self.session {
                    session.keep_settings();
                }
                if response.repaint {
                    screen.window.request_redraw();
                }
            }
            _ => {
                if response.repaint {
                    screen.window.request_redraw();
                }
            }
        }
    }
}

/// What the interface's own title bar and edges asked of the window: moving and resizing take the
/// mouse's press over.
fn window_ops(window: &Window, ui: &mut ui::UiState) {
    use craftstudiopaint_core::{WindowEdge as E, WindowOp};
    use winit::window::ResizeDirection as D;
    for op in std::mem::take(&mut ui.window_ops) {
        match op {
            WindowOp::Move => {
                ui.release_mouse();
                if let Err(e) = window.drag_window() {
                    log::warn!("the window couldn't be moved: {e}");
                }
            }
            WindowOp::Minimise => window.set_minimized(true),
            WindowOp::ToggleMaximise => window.set_maximized(!window.is_maximized()),
            WindowOp::Resize { edge } => {
                ui.release_mouse();
                let d = match edge {
                    E::North => D::North,
                    E::South => D::South,
                    E::East => D::East,
                    E::West => D::West,
                    E::NorthEast => D::NorthEast,
                    E::NorthWest => D::NorthWest,
                    E::SouthEast => D::SouthEast,
                    E::SouthWest => D::SouthWest,
                };
                if let Err(e) = window.drag_resize_window(d) {
                    log::warn!("the window couldn't be resized: {e}");
                }
            }
        }
    }
}

/// The files among the command line's words (the system's Open with names each file it opens), and
/// those named that aren't there (a word with an ending, no option).
fn named_files(args: impl Iterator<Item = std::ffi::OsString>) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    let words = args.map(std::path::PathBuf::from).filter(|p| !p.is_dir());
    let (files, others): (Vec<_>, Vec<_>) = words.partition(|p| p.is_file());
    let named = |p: &std::path::PathBuf| p.extension().is_some() && !p.to_string_lossy().starts_with('-');
    (files, others.into_iter().filter(named).collect())
}

/// Whether the app was started for a headless snapshot.
fn args_say_snapshot() -> bool {
    std::env::args_os().nth(1).is_some_and(|a| a == "--snapshot")
}

/// Where the settings are kept: the system's folder for an app's settings, in a folder named
/// after the app.
fn settings_folder() -> std::path::PathBuf {
    use std::path::PathBuf;
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let home = var("HOME");
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        home.map(|h| h.join("Library").join("Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| home.map(|h| h.join(".config")))
    };
    let name: String = APP_NAME.chars().filter(|c| !c.is_whitespace()).collect();
    base.unwrap_or_else(|| PathBuf::from(".")).join(name).join("settings")
}

/// The app's icon, the rainbow bear on a black tile, drawn from `assets/icons/app/craftstudiopaint.svg` by
/// `tools/icons/app_icon.py`.
const ICON_PNG: &[u8] = include_bytes!("../../assets/icons/app/craftstudiopaint-128.png");

/// A PNG's pixels: its width, height and RGBA bytes.
fn png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut pixels).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    pixels.truncate(info.buffer_size());
    Some((info.width, info.height, pixels))
}

/// The window's and the task bar's icon.
fn app_icon() -> Option<winit::window::Icon> {
    let (width, height, pixels) = png_rgba(ICON_PNG)?;
    winit::window::Icon::from_rgba(pixels, width, height).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many of the pixels are bright colour (the bear's line), a share of them all.
    fn coloured(pixels: &[u8]) -> f32 {
        let all = pixels.as_chunks::<4>().0;
        let coloured = all.iter().filter(|p| p[..3].iter().max().unwrap() - p[..3].iter().min().unwrap() > 60).count();
        coloured as f32 / all.len() as f32
    }

    #[test]
    fn only_files_named_on_the_command_line_open() {
        let dir = std::env::temp_dir().join(format!("csp-named-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let file = dir.join("Work.cmc");
        std::fs::write(&file, b"x").expect("a file");
        let gone = dir.join("Moved.craft");
        let words = [file.as_os_str(), dir.as_os_str(), "--flag".as_ref(), "-a.b".as_ref(), gone.as_os_str()];
        // (one that isn't there is told rather than left out)
        assert_eq!(named_files(words.into_iter().map(Into::into)), (vec![file.clone()], vec![gone]));
        assert_eq!(named_files(std::iter::empty()), (Vec::new(), Vec::new()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_icon_is_the_bear_on_a_black_tile() {
        let (width, height, pixels) = png_rgba(ICON_PNG).expect("the icon decodes");
        assert_eq!((width, height), (128, 128));
        assert_eq!(pixels.len(), 128 * 128 * 4);
        let at = |x: usize, y: usize| &pixels[(y * 128 + x) * 4..][..4];
        // the tile's corners rounded off, clear
        for (x, y) in [(0, 0), (127, 0), (0, 127), (127, 127)] {
            assert_eq!(at(x, y)[3], 0, "at {x},{y}");
        }
        // black and opaque round the bear and inside its head
        for (x, y) in [(8, 64), (119, 64), (64, 8), (64, 40)] {
            assert_eq!(at(x, y), [0, 0, 0, 255], "at {x},{y}");
        }
        // the line is bright and coloured: a quarter of the pixels or so
        let share = coloured(&pixels);
        assert!((0.2..0.3).contains(&share), "{share} coloured");
        assert!(app_icon().is_some());
    }

    #[test]
    fn the_exes_icon_holds_every_size_with_the_small_drawing_to_32_px() {
        // an .ico: its directory, then a PNG for each size (Windows reads them from Vista on)
        let ico: &[u8] = include_bytes!("../../assets/icons/app/craftstudiopaint.ico");
        let word = |at: usize| u16::from_le_bytes([ico[at], ico[at + 1]]);
        let long = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((word(0), word(2)), (0, 1), "an icon file");
        let mut sizes = Vec::new();
        for k in 0..usize::from(word(4)) {
            let entry = 6 + 16 * k;
            let side = if ico[entry] == 0 { 256 } else { u32::from(ico[entry]) };
            let (len, offset) = (long(entry + 8), long(entry + 12));
            let (w, h, pixels) = png_rgba(&ico[offset..offset + len]).expect("each size decodes");
            assert_eq!((w, h), (side, side));
            // the small drawing (a thicker line, a plain snout) up to 32 px, the full one above
            let share = coloured(&pixels);
            if side <= 32 {
                assert!(share > 0.3, "{side} px: {share} coloured");
            } else {
                assert!(share < 0.28, "{side} px: {share} coloured");
            }
            sizes.push(side);
        }
        assert_eq!(sizes, [16, 24, 32, 48, 64, 128, 256]);
    }

    #[test]
    fn the_mac_icon_holds_every_size() {
        // an .icns: its chunks, a table of contents then a PNG for each size
        let icns: &[u8] = include_bytes!("../../assets/icons/app/craftstudiopaint.icns");
        let long = |at: usize| u32::from_be_bytes(icns[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((&icns[..4], long(4)), (&b"icns"[..], icns.len()));
        let mut found = Vec::new();
        let mut at = 8;
        while at < icns.len() {
            let (kind, len) = (&icns[at..at + 4], long(at + 4));
            if kind != b"TOC " {
                let (w, h, _) = png_rgba(&icns[at + 8..at + len]).expect("each picture decodes");
                assert_eq!(w, h);
                found.push((String::from_utf8_lossy(kind).into_owned(), w));
            }
            at += len;
        }
        assert_eq!(at, icns.len());
        let want = [
            ("icp4", 16),
            ("icp5", 32),
            ("ic11", 32),
            ("ic12", 64),
            ("ic07", 128),
            ("ic13", 256),
            ("ic08", 256),
            ("ic14", 512),
            ("ic09", 512),
            ("ic10", 1024),
        ];
        assert_eq!(found, want.map(|(k, w)| (k.to_owned(), w)));
    }
}
