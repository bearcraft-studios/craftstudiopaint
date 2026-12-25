//! A line of words drawn by Apple's own text: our face for the letters it has, the system's own faces
//! for the rest, chosen, joined and ordered as everywhere else on the device.
#![allow(unsafe_code)]

use std::ptr;

use objc2_core_foundation::{CFAttributedString, CFBoolean, CFData, CFDictionary, CFString, CFType};
use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
use objc2_core_text::{
    CTFont, CTFontManagerCreateFontDescriptorFromData, CTLine, kCTFontAttributeName,
    kCTForegroundColorFromContextAttributeName,
};

use super::Look;
use super::foreign::Drawn;
use crate::engine::text::{interface_face, words_face};

/// Room round the line for letters that reach past it, pixels.
const ROOM: usize = 2;
/// The widest picture made, pixels.
const WIDEST: usize = 8192;

/// `text` in `look`, `ppp` pixels to a unit.
pub(super) fn draw(text: &str, look: Look, ppp: f32) -> Option<Drawn> {
    let face = CFData::from_static_bytes(if look.system { interface_face() } else { words_face() });
    let size = f64::from(look.size * ppp);
    if !(size.is_finite() && size > 0.0) {
        return None;
    }
    // SAFETY: the data is a font's bytes, which live as long as the app; no matrix is given
    let font = unsafe {
        let kind = CTFontManagerCreateFontDescriptorFromData(&face)?;
        CTFont::with_font_descriptor(&kind, size, ptr::null())
    };
    // SAFETY: the names are constants of the system's
    let names: [&CFString; 2] = unsafe { [kCTFontAttributeName, kCTForegroundColorFromContextAttributeName] };
    let values: [&CFType; 2] = [&font, CFBoolean::new(true)];
    let looks = CFDictionary::from_slices(&names, &values);
    // SAFETY: the attributes are the font and the flag their names ask for
    let line = unsafe {
        let words = CFAttributedString::new(None, Some(&CFString::from_str(text)), Some(looks.as_opaque()))?;
        CTLine::with_attributed_string(&words)
    };
    let (mut up, mut down) = (0.0f64, 0.0f64);
    // SAFETY: both places are ours, the third isn't asked for
    let wide = unsafe { line.typographic_bounds(&raw mut up, &raw mut down, ptr::null_mut()) };
    if !(wide.is_finite() && wide > 0.0 && up.is_finite() && down.is_finite()) {
        return None;
    }
    let (up, down) = (up.max(0.0).ceil() as usize, down.max(0.0).ceil() as usize);
    let (w, h) = ((wide.ceil() as usize + 2 * ROOM).min(WIDEST), (up + down + 2 * ROOM).min(WIDEST));
    let mut rgba = vec![0u8; w * h * 4];
    {
        let space = CGColorSpace::new_device_rgb()?;
        let kind = CGImageAlphaInfo::PremultipliedLast.0;
        // SAFETY: `rgba` holds `h` rows of `w` pixels of four bytes and outlives the paper
        let paper = unsafe { CGBitmapContextCreate(rgba.as_mut_ptr().cast(), w, h, 8, w * 4, Some(&space), kind) }?;
        let [r, g, b, a] = look.colour.to_srgba_unmultiplied().map(|v| f64::from(v) / 255.0);
        CGContext::set_rgb_fill_color(Some(&paper), r, g, b, a);
        // (its places are counted from the foot up)
        CGContext::set_text_position(Some(&paper), ROOM as f64, (ROOM + down) as f64);
        // SAFETY: the paper is alive
        unsafe { line.draw(&paper) };
    }
    Some(Drawn { size: [w, h], rgba, start: [ROOM as f32, h.saturating_sub(ROOM + down) as f32], wide: wide as f32 })
}
