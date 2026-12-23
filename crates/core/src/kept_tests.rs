//! The settings kept between launches with hundreds of brushes brought in: read and written without holding
//! the interface or the canvas up.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use craftstudiopaint_engine::materials::{TIP_SIZE, add_tip};
use craftstudiopaint_engine::subtool::BrushSettings;

use crate::touch::{Phase, PointerEvent, PointerKind};
use crate::{Session, settings, sut};

const BRUSHES: usize = 500;
const CHANGED: usize = 100;
/// How often what is timed is timed.
const LOOKS: usize = 7;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("craftstudiopaint-kept-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn place(dir: &std::path::Path) -> String {
    dir.to_string_lossy().into_owned()
}

/// Brush file `i`: a pen with a tip picture of its own kind (eight of them), as testers' files have.
fn brush_file(i: usize) -> Vec<u8> {
    let k = i % 8;
    let grain = |n: usize| (n.wrapping_mul(2_654_435_761 + k) >> 7) as u8;
    let tip = add_tip((0..TIP_SIZE * TIP_SIZE).map(grain).collect(), &format!("Grain {k}")).unwrap();
    let mut s = BrushSettings::round(3.0 + i as f32 / 10.0);
    s.tip.pictures = vec![tip];
    sut::write(&format!("Brought {i:03}"), s.kind, 102, &s, None)
}

/// A session with its settings in `dir`, `brushes` brought in to Pen and the last `changed` of them changed.
fn with_brushes(dir: &std::path::Path, brushes: usize, changed: usize) -> Arc<Session> {
    let s = Session::new();
    s.set_settings_folder(place(dir));
    s.with_ui(|_, e, _| e.select_tool_named("Pen"));
    for from in (0..brushes).step_by(50) {
        let some = from..(from + 50).min(brushes);
        let names = some.clone().map(|i| format!("Brought {i:03}.sut")).collect();
        assert!(s.import_sub_tool_files(names, some.map(brush_file).collect(), vec![]));
    }
    s.with_ui(|ui, _, _| ui.dialog = None);
    s.with_editor(|e| {
        let set = e.tools_mut();
        let (t, g) = (set.current(), set.tool().unwrap().selected);
        for sub in set.tools[t].groups[g].sub_tools.iter_mut().rev().take(changed) {
            sub.settings.ink.opacity = 0.5;
        }
    });
    s.keep_settings();
    s
}

/// The names and opacities of the group in hand.
fn brushes(s: &Session) -> Vec<(String, f32)> {
    s.with_editor(|e| {
        let group = e.tools().group().unwrap();
        group.sub_tools.iter().map(|t| (t.name.clone(), t.settings.ink.opacity)).collect()
    })
}

#[test]
fn hundreds_of_brushes_come_back_at_the_start_without_holding_the_interface_up() {
    let dir = folder("start");
    let was = brushes(&with_brushes(&dir, BRUSHES, CHANGED));
    assert!(was.len() >= BRUSHES);
    let s = Session::new();
    let began = Instant::now();
    s.use_settings_but_tools(place(&dir));
    let first = began.elapsed();
    let reads = Arc::clone(&s);
    let began = Instant::now();
    let reader = std::thread::spawn(move || reads.use_kept_tools());
    // the interface asks meanwhile: what it waits for the session at most
    let (mut most, mut asked) = (Duration::ZERO, 0);
    while !reader.is_finished() {
        let now = Instant::now();
        s.look(|_| ());
        most = most.max(now.elapsed());
        asked += 1;
        std::thread::sleep(Duration::from_millis(1));
    }
    reader.join().unwrap();
    let whole = began.elapsed();
    println!(
        "the start holds the interface {first:?}, then the tools take {whole:?}, held {most:?} at most ({asked} asked)"
    );
    assert!(first * 4 < whole, "the start waits {first:?}, the tools take {whole:?}");
    assert!(most * 2 < whole, "held {most:?} of {whole:?}");
    assert!(asked > 20, "{asked}");
    let sorted = |mut v: Vec<(String, f32)>| {
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    };
    assert_eq!(sorted(brushes(&s)), sorted(was));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn nothing_is_kept_and_no_brush_comes_in_until_the_tools_are_back() {
    let dir = folder("until");
    let was = brushes(&with_brushes(&dir, 4, 1));
    let file = dir.join(settings::FILE);
    let kept = std::fs::read(&file).unwrap();
    let s = Session::new();
    s.use_settings_but_tools(place(&dir));
    // the app leaves the screen before the brushes are read: the file still has them
    s.keep_settings();
    assert_eq!(std::fs::read(&file).unwrap(), kept);
    // a brush file another app shared as this one starts comes in after them, not to be lost with the defaults
    let shared = Arc::clone(&s);
    let coming = std::thread::spawn(move || {
        shared.import_sub_tool_files(vec!["Shared.sut".into()], vec![brush_file(900)], vec![])
    });
    // a stroke under way isn't cut off by the tools coming back
    s.set_viewport(1280.0, 800.0, 1.0, 0.0, 0.0, 0.0, 0.0);
    let pen = |phase, x: f32| {
        s.with(|st| {
            let ev = PointerEvent::new(3, phase, PointerKind::Pen, x, 400.0, 0.5, 0.0, 0.0);
            st.touches.handle(&mut st.editor, ev)
        });
    };
    pen(Phase::Down, 560.0);
    pen(Phase::Move, 600.0);
    assert!(s.with_editor(|e| e.stroking()));
    let reads = Arc::clone(&s);
    let reader = std::thread::spawn(move || reads.use_kept_tools());
    std::thread::sleep(Duration::from_millis(120));
    assert!(s.with_editor(|e| e.stroking()) && !reader.is_finished() && !coming.is_finished());
    pen(Phase::Up, 640.0);
    reader.join().unwrap();
    assert!(coming.join().unwrap());
    let now = brushes(&s);
    assert_eq!(now.len(), was.len() + 1);
    assert_eq!(now.last().unwrap().0, "Shared");
    s.keep_settings();
    assert!(String::from_utf8(std::fs::read(&file).unwrap()).unwrap().contains("Shared"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// After each change of the interface the settings are looked at: the brushes' rows are read again only for one
/// that changed.
#[test]
fn only_a_brush_that_changed_is_worked_out_again_to_be_kept() {
    let dir = folder("again");
    let s = with_brushes(&dir, BRUSHES, CHANGED);
    let taken = |s: &Session| {
        s.look(|st| {
            let (before, began) = (st.tool_entries.1, Instant::now());
            let v = settings::snapshot(st);
            (v, st.tool_entries.1 - before, began.elapsed())
        })
    };
    // (the quickest of several each: a single look varies with what else the machine does)
    let looks: Vec<Duration> = (0..LOOKS)
        .map(|_| {
            let (_, worked, took) = taken(&s);
            assert_eq!(worked, 0);
            took
        })
        .collect();
    s.with_editor(|e| {
        let set = e.tools_mut();
        let (t, g) = (set.current(), set.tool().unwrap().selected);
        set.tools[t].groups[g].sub_tools.last_mut().unwrap().settings.ink.opacity = 0.25;
    });
    // (looked at as the change was made: that brush alone)
    let (v, worked, _) = taken(&s);
    assert_eq!(worked, 0);
    let total = s.look(|st| st.tool_entries.1);
    assert!(total <= CHANGED + 1, "{total} worked out in all");
    let anew: Vec<Duration> = (0..LOOKS)
        .map(|_| {
            s.look(|st| st.tool_entries = settings::Entries::default());
            let (fresh, worked, took) = taken(&s);
            assert_eq!(worked, CHANGED);
            assert_eq!(v, fresh, "what is kept is what working all out again gives");
            took
        })
        .collect();
    println!("{BRUSHES} brushes, {CHANGED} changed: looked at in {looks:?}, all worked out again {anew:?}");
    let (warm, cold) = (*looks.iter().min().unwrap(), *anew.iter().min().unwrap());
    // (measured 2.1 to 3.6 times quicker: what is kept of each changed brush is still copied at every look; that
    // none is worked out again is what the counts above hold)
    assert!(warm * 3 < cold * 2, "{warm:?} of {cold:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_newest_settings_are_the_ones_written_and_read_again() {
    let dir = folder("newest");
    for i in 0..200 {
        settings::save_soon(&dir, Arc::new(serde_json::json!({ "at": i })));
    }
    assert_eq!(settings::load(&dir), Some(serde_json::json!({ "at": 199 })));
    let _ = std::fs::remove_dir_all(&dir);
}
