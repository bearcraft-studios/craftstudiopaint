//! A `.clip` layer's effects: one blob (big-endian) of named sections, each a name's length in
//! UTF-16 units, the name, then its settings: the border (on, its thickness in pixels, its colour
//! as three words, each channel's 16 bits twice), the tone (on, its frequency, its angle, ...),
//! then sections ours keeps as the app writes them at first (the texture, opacity, tone area
//! colour and posterization, watercolour edge and line extraction), each its own length first.
//!
//! Read and written: the border (on, thickness, colour) and the tone (on, frequency; GUESS the
//! angle's word). The layer colour lives in the layer's own columns.

use craftstudiopaint_engine::colour::Rgba;
use craftstudiopaint_engine::fills::{Border, Tone};

/// The tone section's settings as the app writes them at first (read, a new file of the app's,
/// the effect on), after its on word: 72.0, 1, 0, 20, the frequency 60.0, 1, 0, the angle 45, 30,
/// then seven zero words.
const TONE_FREQUENCY_AT: usize = 4 + 8 + 12;
const TONE_ANGLE_AT: usize = TONE_FREQUENCY_AT + 8 + 8;

/// The sections after the tone's as the app writes them at first (read): the texture, the
/// opacity, the tone area's colour and posterization, the watercolour edge, the line extraction.
const LATER: &str = concat!(
    "000000100045006600660065006300740054006500780074007500720065004d0061007000000010000000000000001e",
    "8080808000000012004500660066006500630074004100700070006c0079004f00700061006300690074007900000008",
    "00000001000000130045006600660065006300740054006f006e006500410072006500610043006f006c006f00720000",
    "00100000006f000000d7000000f1000000130045006600660065006300740054006f006e00650050006f007300740065",
    "00720069007a00650000001c00000000000000020000003c00000032000000780000001e0000000f0045006600660065",
    "006300740057006100740065007200450064006700650000003c00000000400000000000000040490000000000004034",
    "000000000000402400000000000000000001405900000000000040490000000000000000000a00450066006600650063",
    "0074004c0069006e0065000000740000000000000001f0f0f0f0000000000000000000000000000000000000000f4014",
    "000000000000401400000000000000000004000000000000000100000001000000010000000200000001000000030000",
    "000100000003000000400000004b0000008000000032000000c0000000190000000100000001000000c8000000010000",
    "0001",
);

fn hex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| s.get(2 * i..2 * i + 2).and_then(|h| u8::from_str_radix(h, 16).ok())).collect()
}

fn utf16(out: &mut Vec<u8>, name: &str) {
    let units: Vec<u16> = name.encode_utf16().collect();
    out.extend_from_slice(&(units.len() as u32).to_be_bytes());
    for u in units {
        out.extend_from_slice(&u.to_be_bytes());
    }
}

fn words(out: &mut Vec<u8>, w: &[u32]) {
    for v in w {
        out.extend_from_slice(&v.to_be_bytes());
    }
}

fn colour_word(v: f32) -> u32 {
    (v.clamp(0.0, 1.0) * 65535.0).round() as u32 * 0x0001_0001
}

fn word_colour(w: u32) -> f32 {
    f32::from((w >> 16) as u16) / 65535.0
}

fn be32(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

fn be_f64(b: &[u8], at: usize) -> Option<f64> {
    Some(f64::from_be_bytes(b.get(at..at + 8)?.try_into().ok()?))
}

/// The sections a blob holds, each its name and its body (up to the next section's name).
fn sections(b: &[u8]) -> Vec<(String, &[u8])> {
    let mut names: Vec<(usize, usize, String)> = Vec::new();
    let mut at = 8usize;
    while at + 4 <= b.len() {
        let n = be32(b, at).unwrap_or(0) as usize;
        if (6..=40).contains(&n)
            && let Some(raw) = b.get(at + 4..at + 4 + 2 * n)
        {
            let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c)).collect();
            if let Ok(s) = String::from_utf16(&units)
                && s.starts_with("Effect")
                && s.chars().all(|c| c.is_ascii_alphanumeric())
            {
                names.push((at, at + 4 + 2 * n, s));
                at += 4 + 2 * n;
                continue;
            }
        }
        at += 1;
    }
    names
        .iter()
        .enumerate()
        .map(|(k, (_, body, s))| {
            let end = names.get(k + 1).map_or(b.len(), |n| n.0);
            (s.clone(), b.get(*body..end).unwrap_or_default())
        })
        .collect()
}

/// The border and tone a layer's effect blob sets (none: the effect off).
pub(super) fn read(b: &[u8]) -> (Border, Option<Tone>) {
    let mut border = Border::default();
    let mut tone = None;
    for (name, body) in sections(b) {
        match name.as_str() {
            "EffectEdge" => {
                border.on = be32(body, 0).unwrap_or(0) != 0;
                if let Some(t) = be_f64(body, 4).filter(|t| t.is_finite() && *t > 0.0) {
                    border.thickness = (t as f32)
                        .clamp(craftstudiopaint_engine::fills::BORDER_MIN, craftstudiopaint_engine::fills::BORDER_MAX);
                }
                let c = |k: usize| be32(body, 12 + 4 * k).map_or(1.0, word_colour);
                border.colour = Rgba::new(c(0), c(1), c(2), 1.0);
            }
            "EffectTone" if be32(body, 0).unwrap_or(0) != 0 => {
                let mut t = Tone::default();
                if let Some(f) = be_f64(body, TONE_FREQUENCY_AT).filter(|f| f.is_finite() && *f > 0.0) {
                    t.frequency = f as f32;
                }
                if let Some(a) = be32(body, TONE_ANGLE_AT).filter(|a| *a <= 360) {
                    t.angle = a as f32;
                }
                tone = Some(t);
            }
            _ => {}
        }
    }
    (border, tone)
}

/// A layer's effect blob as `old` (one the file read held) with its border and tone set to
/// `border` and `tone`: only the numbers that differ from what `old` says change, its other
/// sections and the words of these two this app doesn't read stay as they were; none when `old`
/// isn't laid out as the app lays one out.
pub(super) fn patched(old: &[u8], border: &Border, tone: Option<&Tone>) -> Option<Vec<u8>> {
    let secs = sections(old);
    let at = |name: &str, least: usize| -> Option<usize> {
        let (_, body) = secs.iter().find(|(n, b)| n == name && b.len() >= least)?;
        (body.as_ptr() as usize).checked_sub(old.as_ptr() as usize)
    };
    let edge = at("EffectEdge", 24)?;
    let screen = at("EffectTone", TONE_ANGLE_AT + 4)?;
    let (was, was_tone) = read(old);
    let mut out = old.to_vec();
    let mut put = |at: usize, b: &[u8]| {
        if let Some(s) = out.get_mut(at..at + b.len()) {
            s.copy_from_slice(b);
        }
    };
    if border.on != was.on {
        put(edge, &u32::from(border.on).to_be_bytes());
    }
    if border.thickness != was.thickness {
        put(edge + 4, &f64::from(border.thickness).to_be_bytes());
    }
    if border.colour != was.colour {
        for (k, v) in [border.colour.r, border.colour.g, border.colour.b].into_iter().enumerate() {
            put(edge + 12 + 4 * k, &colour_word(v).to_be_bytes());
        }
    }
    if tone.is_some() != was_tone.is_some() {
        put(screen, &u32::from(tone.is_some()).to_be_bytes());
    }
    if let Some(t) = tone {
        if was_tone.is_none_or(|w| w.frequency != t.frequency) {
            put(screen + TONE_FREQUENCY_AT, &f64::from(t.frequency).to_be_bytes());
        }
        if was_tone.is_none_or(|w| w.angle != t.angle) {
            put(screen + TONE_ANGLE_AT, &(t.angle.round().clamp(0.0, 360.0) as u32).to_be_bytes());
        }
    }
    Some(out)
}

/// A layer's effect blob with `border` and `tone`, the other sections as the app writes them at
/// first (read from a file it saved).
pub(super) fn blob(border: &Border, tone: Option<&Tone>) -> Vec<u8> {
    let mut body = Vec::new();
    words(&mut body, &[2]);
    utf16(&mut body, "EffectEdge");
    words(&mut body, &[u32::from(border.on)]);
    body.extend_from_slice(&f64::from(border.thickness).to_be_bytes());
    words(&mut body, &[colour_word(border.colour.r), colour_word(border.colour.g), colour_word(border.colour.b)]);
    utf16(&mut body, "EffectTone");
    let default = Tone::default();
    let t = tone.unwrap_or(&default);
    words(&mut body, &[u32::from(tone.is_some())]);
    body.extend_from_slice(&72f64.to_be_bytes());
    words(&mut body, &[1, 0, 20]);
    body.extend_from_slice(&f64::from(t.frequency).to_be_bytes());
    words(&mut body, &[1, 0, t.angle.round().clamp(0.0, 360.0) as u32, 30, 0, 0, 0, 0, 0, 0, 0]);
    body.extend(hex(LATER));
    let mut out = ((body.len() + 4) as u32).to_be_bytes().to_vec();
    out.extend(body);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The effect blob a file the app saved holds (its layer's border on at 7 px in white and its
    /// tone on at 45 lines, the rest as at first).
    const SAVED: &str = concat!(
        "0000027e000000020000000a004500660066006500630074004500640067006500000001401c000000000000ffffffff",
        "ffffffffffffffff0000000a0045006600660065006300740054006f006e006500000001405200000000000000000001",
        "0000000000000014404680000000000000000001000000000000002d0000001e00000000000000000000000000000000",
        "000000000000000000000000000000100045006600660065006300740054006500780074007500720065004d00610070",
        "00000010000000000000001e8080808000000012004500660066006500630074004100700070006c0079004f00700061",
        "00630069007400790000000800000001000000130045006600660065006300740054006f006e00650041007200650061",
        "0043006f006c006f0072000000100000006f000000d7000000f1000000130045006600660065006300740054006f006e",
        "00650050006f00730074006500720069007a00650000001c00000000000000020000003c00000032000000780000001e",
        "0000000f0045006600660065006300740057006100740065007200450064006700650000003c00000000400000000000",
        "000040490000000000004034000000000000402400000000000000000001405900000000000040490000000000000000",
        "000a004500660066006500630074004c0069006e0065000000740000000000000001f0f0f0f000000000000000000000",
        "0000000000000000000f4014000000000000401400000000000000000004000000000000000100000001000000010000",
        "000200000001000000030000000100000003000000400000004b0000008000000032000000c000000019000000010000",
        "0001000000c80000000100000001",
    );

    #[test]
    fn the_border_and_tone_read_from_a_saved_blob_and_written_back_alike() {
        let saved = hex(SAVED);
        let (border, tone) = read(&saved);
        assert!(border.on);
        assert!((border.thickness - 7.0).abs() < 1e-6);
        assert_eq!(border.colour.rgb_hex(), 0xFFFFFF);
        let tone = tone.unwrap();
        assert!((tone.frequency - 45.0).abs() < 1e-6);
        let ours = blob(&border, Some(&tone));
        // ours is the app's byte for byte
        assert_eq!(ours, saved);
        let (b2, t2) = read(&ours);
        assert_eq!((b2, t2), (border, Some(tone)));
        // patched: the border and tone changed, the later sections as the old blob held them
        let mut odd = saved.clone();
        let last = odd.len() - 1;
        odd[last] ^= 0x7F;
        let thin = Border { thickness: 2.0, ..border };
        let p = patched(&odd, &thin, None).unwrap();
        assert_eq!(p.len(), odd.len());
        assert_eq!(p[p.len() - 1], odd[last]);
        let (b3, t3) = read(&p);
        assert!((b3.thickness - 2.0).abs() < 1e-6 && t3.is_none());
    }
}
