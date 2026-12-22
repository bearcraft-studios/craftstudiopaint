//! What of the device's memory the app may take: the undo steps', the canvas's on the GPU, and the
//! largest canvas made; and the memory in use, where the system tells it in files (Android, Linux).
//!
//! The shares are ours (nothing of the reference's is known here but its Preferences' share of the
//! memory, which the undo steps' follows).

/// What the undo steps of all open documents may hold where the device's memory isn't known.
const UNDO_UNKNOWN: u64 = 2 << 30;

/// What the undo steps hold at least, however small the device.
pub(crate) const UNDO_LEAST: u64 = 64 << 20;

/// The bytes a pixel of a canvas takes at the least: a layer painted all over, the picture of all the
/// layers, and one more while either is worked on.
const PIXEL: u64 = 12;

/// A canvas up to this many pixels is made on any device (4000 x 4000).
const CANVAS_LEAST: u64 = 16_000_000;

/// The bytes the undo steps may hold on a device of `total` bytes (none: not known), the app allowed
/// `share` percent of them by the Preferences. Android closes an app long before it takes that much.
pub(crate) fn undo_most(total: Option<u64>, share: u32, desktop: bool) -> u64 {
    let part = if desktop { 2 } else { 4 };
    total.map_or(UNDO_UNKNOWN, |t| (t / 100 * u64::from(share) / part).max(UNDO_LEAST))
}

/// The bytes the canvas may take on a GPU that shares the device's memory.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn canvas_on_gpu(total: Option<u64>) -> u64 {
    total.map_or(u64::MAX, |t| t / 8)
}

/// Why a canvas of `width` x `height` pixels isn't made on a device of `total` bytes; none when it may
/// be.
pub(crate) fn too_large(total: Option<u64>, desktop: bool, width: u32, height: u32) -> Option<String> {
    let total = total?;
    let pixels = u64::from(width) * u64::from(height);
    let most = total / if desktop { 2 } else { 4 } / PIXEL;
    if pixels <= most.max(CANVAS_LEAST) {
        return None;
    }
    let gb = |bytes: u64| format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64);
    Some(format!(
        "A canvas of {width} x {height} pixels takes about {} of memory, too much for this device's {}. Choose a smaller size or resolution.",
        gb(pixels * PIXEL),
        gb(total)
    ))
}

/// The memory as the system tells it, bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What apps can still take.
    pub available: u64,
    /// What this app holds.
    pub ours: u64,
}

impl Memory {
    /// The memory now; none where the system has no such files.
    pub fn now() -> Option<Memory> {
        if !cfg!(any(target_os = "android", target_os = "linux")) {
            return None;
        }
        let read = |f: &str| std::fs::read_to_string(f).ok();
        Memory::read(&read("/proc/meminfo")?, &read("/proc/self/status")?)
    }

    fn read(meminfo: &str, status: &str) -> Option<Memory> {
        let kb = |text: &str, name: &str| {
            let line = text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
            line.trim().strip_suffix("kB")?.trim().parse::<u64>().ok()?.checked_mul(1024)
        };
        let total = kb(meminfo, "MemTotal").filter(|t| *t > 0)?;
        Some(Memory { total, available: kb(meminfo, "MemAvailable")?.min(total), ours: kb(status, "VmRSS")? })
    }

    /// The whole system's memory in use and this app's, percent of the total.
    pub fn percents(&self) -> (u8, u8) {
        let of = |part: u64| (part as f64 / self.total.max(1) as f64 * 100.0).round().clamp(0.0, 100.0) as u8;
        (of(self.total.saturating_sub(self.available)), of(self.ours))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    use craftstudiopaint_engine::colour::Rgba;
    use craftstudiopaint_engine::document::Document;

    use crate::Session;
    use crate::editor::Editor;
    use crate::ui::FileKind;
    use crate::ui::layout::LayoutKind;

    const GB: u64 = 1 << 30;

    /// The layer filled `n` times over, each time another colour: a canvas of 2000 x 2000 px is 16 MB
    /// of tiles, so each fill after the first is a step that holds as much.
    fn fills(s: &Session, n: u32) {
        for i in 0..n {
            assert!(s.with_editor(|e| e.fill_layer(Rgba::from_rgb_hex(0x10_0000 * (i % 9 + 1)))));
        }
    }

    fn held(s: &Session) -> u64 {
        s.with_ui(|ui, e, _| ui.undo_bytes(e))
    }

    #[test]
    fn undo_steps_hold_no_more_than_their_part_of_a_small_devices_memory() {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.with_editor(|e| *e = Editor::new(Document::new(2000, 2000, 72)));
        s.set_device_memory(GB / 2);
        let most = undo_most(Some(GB / 2), 70, false);
        fills(&s, 15);
        let bytes = held(&s);
        assert!(bytes <= most && bytes > most / 2, "{} MB of {}", bytes >> 20, most >> 20);
        let steps = s.with_editor(|e| e.history_done());
        assert!((3..15).contains(&steps), "{steps}");
        // what is left can be undone, step by step, to the colours filled before
        let colour = |s: &Session| s.with_editor(|e| e.document().layers[0].pixels.pixel(5, 5)[0]);
        assert_eq!(colour(&s), 0x60);
        assert!(s.undo());
        assert_eq!(colour(&s), 0x50);
        // the documents not shown give theirs up first, and all of them count
        s.with_ui(|ui, e, _| ui.add_doc(e, Document::new(2000, 2000, 72), "B", false, None, FileKind::Project));
        fills(&s, 4);
        assert!(held(&s) <= most, "{} MB", held(&s) >> 20);
        assert_eq!(s.with_editor(|e| e.history_done()), 4);
        // steps that hold nothing are kept, however many
        s.with_editor(|e| {
            (0..60).for_each(|_| {
                e.add_layer();
            })
        });
        assert_eq!(s.with_editor(|e| e.history_done()), 64);
    }

    #[test]
    fn short_of_memory_half_the_undo_goes_and_a_step_taken_stays() {
        let s = Session::for_app(LayoutKind::Tablet, false);
        s.with_editor(|e| *e = Editor::new(Document::new(2000, 2000, 72)));
        s.set_device_memory(8 * GB);
        fills(&s, 13);
        let before = held(&s);
        assert!(before > 180 << 20, "{before}");
        s.mind_memory(false);
        assert_eq!(held(&s), before);
        s.set_device_memory(8 * GB);
        s.mind_memory(true);
        assert!(held(&s) <= before / 2, "{}", held(&s));
        for _ in 0..9 {
            s.mind_memory(true);
        }
        assert!(held(&s) > UNDO_LEAST / 2, "not below what any device has room for");
    }

    #[test]
    fn the_systems_files_are_read() {
        let info = "MemTotal:       3906250 kB\nMemFree:          1024 kB\nMemAvailable:     976562 kB\n";
        let m = Memory::read(info, "Name:\tapp\nVmHWM:\t  999999 kB\nVmRSS:\t  390625 kB\n").unwrap();
        assert_eq!((m.total, m.ours), (4_000_000_000, 400_000_000));
        assert_eq!(m.percents(), (75, 10));
        assert_eq!(Memory::read("", ""), None);
        assert_eq!(Memory::read("MemTotal: 0 kB\nMemAvailable: 0 kB", "VmRSS: 1 kB"), None);
        assert_eq!(Memory::now().is_some(), cfg!(any(target_os = "android", target_os = "linux")));
    }

    #[test]
    fn a_small_device_keeps_less_undo_and_makes_smaller_canvases() {
        assert_eq!(undo_most(Some(3 * GB), 70, false) >> 20, 537);
        assert_eq!(undo_most(Some(16 * GB), 70, true) >> 20, 5734);
        assert_eq!((undo_most(Some(1), 70, false), undo_most(None, 70, false)), (UNDO_LEAST, UNDO_UNKNOWN));
        // B4 at 600 dpi is made on a phone of 3 GB, 20000 a side isn't; on a PC of 16 GB it is
        assert_eq!(too_large(Some(3 * GB), false, 6071, 8598), None);
        let why = too_large(Some(3 * GB), false, 20_000, 20_000).unwrap();
        assert!(why.contains("20000 x 20000") && why.contains("4.5 GB") && why.contains("3.0 GB"), "{why}");
        assert_eq!(too_large(Some(16 * GB), true, 20_000, 20_000), None);
        assert_eq!((too_large(None, false, 20_000, 20_000), too_large(Some(1), false, 4000, 4000)), (None, None));
    }
}
