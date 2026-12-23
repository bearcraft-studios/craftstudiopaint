//! A log made through the app as a tester's is: it tells how the run before ended, the settings, the
//! files opened and saved, the strokes and the memory, and never the user's folder, a file's name or a
//! name the user gave. In a program of its own: the log is the whole process's.
#![allow(clippy::unwrap_used)]

use craftstudiopaint_core::applog;
use craftstudiopaint_core::memory::Memory;
use craftstudiopaint_core::ui::FileKind;
use craftstudiopaint_core::{LayoutKind, Phase, PointerKind, Session};

#[test]
fn a_tester_s_log_tells_what_happened_and_nothing_private() {
    let dir = std::env::temp_dir().join(format!("csp-log-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let crashed = "10:00:00.000 INFO action: Cmd(Undo)\n10:00:01.000 ERROR crash: uncaught on the thread \"main\": x\n";
    std::fs::write(logs.join(applog::LOG_FILE), crashed).unwrap();
    let home = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap();

    applog::install(None);
    assert!(applog::set_log_folder(logs.to_string_lossy().into_owned()));
    let s = Session::for_app(LayoutKind::Tablet, false);
    s.set_settings_folder(dir.join("settings").to_string_lossy().into_owned());
    // the run before crashed: its log is offered
    assert!(format!("{:?}", s.ui_frame().shapes).contains("Share Log..."));
    let secret = |ext: &str| format!("My Secret Drawing.{ext}");
    let at = |ext: &str| format!("{home}/Pictures/{}", secret(ext));
    // a file that opens, one that can't be read, one that can't be saved, one the platform couldn't read
    let png = s.file_bytes(FileKind::Png).unwrap();
    assert!(s.open_file_at(secret("png"), at("png"), png));
    assert!(!s.open_file_at(secret("clip"), at("clip"), b"not a drawing".to_vec()));
    assert!(!s.open_file_at("letter.My Secret Drawing".to_owned(), String::new(), b"nothing".to_vec()));
    s.save_failed(0, secret("clip"), at("clip"), format!("{}: no space left", at("clip")), false);
    s.tell(format!("{} couldn't be read: {}: denied", secret("psd"), at("psd")));
    assert!(!s.import_sub_tool(secret("sut"), b"nothing".to_vec()));
    // a sub tool the user named, and a stroke with it whose last samples no frame shows
    s.with_ui(|ui, e, t| ui.act(e, t, craftstudiopaint_core::ui::Action::DialogCancel));
    assert!(s.with_editor(|e| e.tools_mut().duplicate_sub_tool("My Secret Drawing", None)));
    for (phase, x) in [(Phase::Down, 500.0), (Phase::Move, 560.0), (Phase::Up, 600.0)] {
        s.pointer_now(1, phase, PointerKind::Pen, x, 400.0, 0.6, 0.0);
    }
    s.tell_memory(&Memory { total: 8 << 30, available: 2 << 30, ours: 600 << 20 }, false);
    log::warn!("something in {home}\\art and {:?}", home);
    s.keep_settings();

    let out = dir.join("out").join(applog::shared_log_name());
    assert!(applog::write_log_to_share(out.to_string_lossy().into_owned()));
    let log = std::fs::read_to_string(&out).unwrap();
    for told in [
        "INFO app: the run before crashed (its log has the exception); the last 1 things done in it",
        "INFO settings: the tablet layout (the device's own), Studio Mode, ",
        "INFO save: a Png file of ",
        "INFO action: opened a .png file of ",
        "INFO open: a .png file read in ",
        "INFO open: a .clip file couldn't be read (",
        "INFO open: a file of another kind couldn't be read (",
        "INFO save: a .clip file couldn't be written: ",
        "INFO files: couldn't be read: ",
        "INFO stroke: pen, ",
        "samples not seen shown",
        "INFO memory: 2.0 GB of 8.0 GB free; the app holds 600 MB, ",
        "WARN log_kept: something in ~\\art",
        "\n== the run before ==\n10:00:00.000 INFO action: Cmd(Undo)\n",
    ] {
        assert!(log.contains(told), "{told:?} isn't in:\n{log}");
    }
    assert!(!log.contains("Secret"), "a name is in:\n{log}");
    let kept = std::fs::read_to_string(logs.join(applog::LOG_FILE)).unwrap();
    for text in [&log, &kept] {
        assert!(!text.contains(&home) && !text.contains(&home.replace('\\', "/")), "the user's folder is in:\n{text}");
    }
    let user = home.rsplit(['/', '\\']).next().unwrap();
    assert!(user.len() < 5 || !log.contains(user), "the user's name is in:\n{log}");
    let _ = std::fs::remove_dir_all(&dir);
}
