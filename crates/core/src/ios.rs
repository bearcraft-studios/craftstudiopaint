//! What the iPad's and the iPhone's app (ios/) tells in the system's own terms, turned into the
//! core's: the touches and the Pencil, the keyboard's keys, the scrolling, which device it is, and
//! the names files are made under. The Swift app only passes on what it is given, so what any of it
//! means is here, where every computer can check it.

use std::f64::consts::FRAC_PI_2;

mod keys;
mod touches;

pub use keys::{KeysTold, SystemKey, SystemKeyboard, SystemModifiers};
pub use touches::{KnownForce, SystemTouch, SystemTouches, TouchesTold};

/// The pressure a Pencil's force gives, `most` being the most it can tell (both as the system
/// measures them, an ordinary press being 1 and the most about 4.2): its share of the most, bent so
/// that an ordinary press gives about two fifths rather than a quarter (ours: the pens of the other
/// tablets give an ordinary press that much). Full where no force is told.
pub fn pressure(force: f64, most: f64) -> f32 {
    if !(most.is_finite() && most > 0.0) {
        return 1.0;
    }
    if !force.is_finite() {
        return 0.0;
    }
    let share = (force / most).clamp(0.0, 1.0);
    (share * (2.0 - share)) as f32
}

/// How far a pen `altitude` radians off the glass leans from upright.
pub fn tilt(altitude: f64) -> f32 {
    if altitude.is_finite() { (FRAC_PI_2 - altitude).clamp(0.0, FRAC_PI_2) as f32 } else { f32::NAN }
}

/// The points a wheel or two fingers on a trackpad scroll the page by for one notch of the wheel (as
/// on the desktop).
const NOTCH: f64 = 120.0;

/// The wheel's notches for a scroll of `points` down the screen (positive away from the user).
#[uniffi::export]
pub fn scroll_notches(points: f64) -> f32 {
    if points.is_finite() { (points / NOTCH) as f32 } else { 0.0 }
}

/// A key's name as the core's shortcuts know it: `usage` is its number in the USB keyboards' table
/// (`UIKeyboardHIDUsage`), `characters` what it types on the keyboard's own layout without the
/// modifier keys. None for a key no shortcut has.
fn key_name(usage: u32, characters: String) -> Option<String> {
    let mut typed = characters.chars();
    let c = typed.next().filter(|_| typed.next().is_none());
    // a letter, a digit or a sign goes by what the layout types there, wherever the key is
    let by_layout = c.and_then(|c| match c {
        'a'..='z' | 'A'..='Z' | '0'..='9' => Some(c.to_ascii_uppercase().to_string()),
        '-' => Some("Minus".to_owned()),
        '+' | '=' => Some("Plus".to_owned()),
        ';' => Some("Semicolon".to_owned()),
        '[' => Some("BracketLeft".to_owned()),
        ']' => Some("BracketRight".to_owned()),
        '@' => Some("At".to_owned()),
        '`' => Some("Backquote".to_owned()),
        ',' => Some("Comma".to_owned()),
        '.' => Some("Period".to_owned()),
        '/' => Some("Slash".to_owned()),
        '\\' => Some("Backslash".to_owned()),
        '\'' => Some("Quote".to_owned()),
        _ => None,
    });
    by_layout.or_else(|| by_place(usage))
}

/// A key's name by its place on the keyboard.
fn by_place(usage: u32) -> Option<String> {
    let nth = |first: char, from: u32| {
        char::from_u32(u32::from(first).saturating_add(usage.saturating_sub(from))).map(String::from)
    };
    let named = match usage {
        0x04..=0x1D => return nth('A', 0x04),
        0x1E..=0x26 => return nth('1', 0x1E),
        0x59..=0x61 => return nth('1', 0x59),
        0x3A..=0x45 => return Some(format!("F{}", usage - 0x39)),
        0x27 | 0x62 => "0",
        0x28 | 0x58 => "Enter",
        0x29 => "Escape",
        0x2A => "Backspace",
        0x2B => "Tab",
        0x2D | 0x56 => "Minus",
        0x2E | 0x57 => "Plus",
        0x2F => "BracketLeft",
        0x30 => "BracketRight",
        0x31 => "Backslash",
        0x33 => "Semicolon",
        0x34 => "Quote",
        0x35 => "Backquote",
        0x36 => "Comma",
        0x37 => "Period",
        0x38 => "Slash",
        0x49 => "Insert",
        0x4A => "Home",
        0x4B => "PageUp",
        0x4C => "Delete",
        0x4D => "End",
        0x4E => "PageDown",
        0x4F => "ArrowRight",
        0x50 => "ArrowLeft",
        0x51 => "ArrowDown",
        0x52 => "ArrowUp",
        _ => return None,
    };
    Some(named.to_owned())
}

/// The small iPads' models: their screens have the phones' pixels an inch.
const SMALL: [&str; 6] = ["iPad11,1", "iPad11,2", "iPad14,1", "iPad14,2", "iPad16,1", "iPad16,2"];
/// The shorter side of the small iPads' screens since 2021, pixels: no other iPad's is as short.
const SMALL_SIDE: u32 = 1488;

/// The pixels an inch of the screen of `model` (as the system names it: `iPad14,1`), `side` pixels
/// across its shorter side, `scale` pixels a point. The system doesn't tell it.
fn pixels_an_inch(model: &str, side: u32, scale: f64) -> f32 {
    if model.starts_with("iPad") {
        if SMALL.contains(&model) || side == SMALL_SIDE { 326.0 } else { 264.0 }
    } else if scale > 2.0 {
        460.0
    } else {
        326.0
    }
}

/// The device as the layout's rule wants it: its `model`, its whole screen in pixels and the pixels
/// to a point.
#[uniffi::export]
pub fn device_facts(model: String, width: u32, height: u32, scale: f64) -> crate::DeviceFacts {
    let dpi = pixels_an_inch(&model, width.min(height), scale);
    crate::DeviceFacts { chrome_os: false, width, height, dpi_x: dpi, dpi_y: dpi, brand: "Apple".to_owned(), model }
}

/// How hot the device runs, `state` as the system tells it (0 to 3: not at all, a little, serious,
/// critical), for the log, whose words are Android's seven steps.
#[uniffi::export]
pub fn log_heat(state: i64) {
    crate::applog::device::log_thermal(heat(state));
}

/// The log's step for the system's `state`.
fn heat(state: i64) -> i32 {
    match state {
        ..=0 => 0,
        1 => 1,
        2 => 3,
        _ => 4,
    }
}

/// The longest file name made, bytes (a file system takes 255; room is left for a number).
const NAME_MOST: usize = 200;

/// `name` as a file can be made under it: nothing in it that means a folder, no dot leading it, not
/// too long (its ending kept); a word of our own for one with nothing left.
#[uniffi::export]
pub fn plain_file_name(name: String) -> String {
    let plain: String =
        name.chars().map(|c| if c.is_control() || matches!(c, '/' | ':' | '\\') { '-' } else { c }).collect();
    let plain = plain.trim().trim_start_matches('.');
    if plain.is_empty() {
        return "Untitled".to_owned();
    }
    let (stem, ending) = split(plain);
    let mut end = stem.len().min(NAME_MOST.saturating_sub(ending.len()));
    while !stem.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ending}", stem.get(..end).unwrap_or(stem))
}

/// A file name's stem and its ending with the dot (none: empty; one longer than any kind of file's
/// is part of the name).
fn split(name: &str) -> (&str, &str) {
    let at = name.rfind('.').filter(|at| *at > 0 && name.len() - at <= 24);
    at.and_then(|at| Some((name.get(..at)?, name.get(at..)?))).unwrap_or((name, ""))
}

/// `name` for the `number`th file of that name in a folder: `Page (2).png` (the first, 0: as it is).
#[uniffi::export]
pub fn numbered_file_name(name: String, number: u32) -> String {
    if number == 0 {
        return name;
    }
    let (stem, ending) = split(&name);
    format!("{stem} ({number}){ending}")
}

/// The folders and the file `name` leads through inside a picked folder (`Comic/page0001.clip`),
/// never out of it.
#[uniffi::export]
pub fn steps_in_folder(name: String) -> Vec<String> {
    let steps = name.split('/').map(str::trim);
    steps.filter(|s| !matches!(*s, "" | "." | "..")).map(|s| plain_file_name(s.to_owned())).collect()
}

/// Whether a file another app opens the app with, or shares to it, is a tool file or an archive of
/// them, by its name: those come in together, any other is opened as a document.
#[uniffi::export]
pub fn is_tool_file(name: String) -> bool {
    let name = name.to_ascii_lowercase();
    [".sut", ".sutg", ".abr", ".zip"].iter().any(|ending| name.ends_with(ending))
}

/// Where `location` (a file's address or path) in the app's own folder is now, that folder being `home`:
/// the system gives the folder another name with each installation and many updates. None: it is
/// elsewhere, or right as it is.
#[uniffi::export]
pub fn place_after_update(location: String, home: String) -> Option<String> {
    const APPS: &str = "/Containers/Data/Application/";
    // (what is before the folder's name, that name, and what follows it)
    let split = |path: &str| {
        let (before, rest) = path.split_once(APPS)?;
        let (name, inside) = rest.split_once('/').unwrap_or((rest, ""));
        Some((before.to_owned(), name.to_owned(), inside.to_owned()))
    };
    let (before, old, inside) = split(&location)?;
    let (_, now, _) = split(&home)?;
    (old != now && !old.is_empty() && !now.is_empty()).then(|| format!("{before}{APPS}{now}/{inside}"))
}

#[cfg(test)]
mod tests;
