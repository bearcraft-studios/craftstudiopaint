//! Simple Mode in the light interface (measured on a phone, where it starts light): the same shapes with
//! their greys turned over. What shows a colour of the user's (the discs, the colour set's tiles, the
//! pictures) stays.

use super::super::draw::Shape;
use super::BLUE;

/// The dark interface's colours and the light one's in their place (each measured on the reference's cards,
/// bars, rims and marks, but for the last three: GUESS). How see-through a shape is stays with it.
const TURNED: [(u32, u32); 20] = [
    (0x202020, 0xF5F5F5),
    (0x1F1F1F, 0xF5F5F5),
    (0x212121, 0xF5F5F5),
    (0x414141, 0xF5F5F5),
    (0x3A3A3A, 0xFFFFFF),
    (0x424242, 0xFFFFFF),
    (super::PAPER_RIM, 0xD7D7D7),
    (0x474747, 0xD7D7D7),
    (0x4D4D4D, 0xD7D7D7),
    (0x505050, 0xE7E7E7),
    (0x525252, 0xD7D7D7),
    (0x555555, 0xBDBDBD),
    (0xE0E0E0, 0x424242),
    (0xD6D6D6, 0x757575),
    (0xCACACA, 0x757575),
    (0x616161, 0xC4C4C4),
    (0x6A6A6A, 0xC4C4C4),
    (0x757575, 0xBDBDBD),
    (0x8A8A8A, 0xAEAEAE),
    (super::phone::GREYED, 0xBDBDBD),
];
/// The light interface's words (its blue is the dark one's: measured).
pub const WORDS: u32 = 0x424242;
/// The buttons' pictures, lighter than their words.
pub const GLYPHS: u32 = 0x616161;
/// The thin rim round the sliders, which a shadow does there.
const RIM: u32 = 0x2000_0000;
/// A straight-edged rectangle thinner than this is a line; a bigger one may show a colour of the user's.
const LINE: f32 = 3.0;
/// ... up to the size of a page's ground.
const GROUND: f32 = 200.0;
/// The strip's black frames there.
const FRAME: u32 = 0xFFD7_D7D7;

fn turned(argb: u32) -> u32 {
    let rgb = argb & 0xFF_FFFF;
    TURNED.iter().find(|(dark, _)| *dark == rgb).map_or(argb, |(_, light)| (argb & 0xFF00_0000) | light)
}

/// Turns the shapes from `from` on to the light interface.
pub(crate) fn turn(shapes: &mut [Shape], from: usize) {
    // the words on a blue button stay white
    let mut on_blue = false;
    for s in shapes.iter_mut().skip(from) {
        match s {
            Shape::Rect { w, h, colour, radius, .. } => {
                on_blue = *colour & 0xFF_FFFF == BLUE && *h > LINE;
                if *radius > 0.0 && *colour == 0xFF00_0000 {
                    *colour = FRAME;
                } else if *radius > 0.0 || *w <= LINE || *w > GROUND || *h <= LINE || *colour >> 24 != 0xFF {
                    *colour = turned(*colour);
                }
            }
            Shape::Line { colour, .. } if *colour == 0xFF00_0000 => *colour = FRAME,
            Shape::Outline { colour, .. } | Shape::Line { colour, .. } | Shape::Ring { colour, .. }
                if *colour == super::LIGHT_RIM =>
            {
                *colour = RIM;
            }
            Shape::Outline { colour, .. } | Shape::Line { colour, .. } | Shape::Ring { colour, .. } => {
                *colour = turned(*colour);
            }
            Shape::Text { colour, .. } if *colour & 0xFF_FFFF == 0xFF_FFFF => {
                if !on_blue {
                    *colour = (*colour & 0xFF00_0000) | WORDS;
                }
            }
            Shape::Glyph { colour, .. } if *colour & 0xFF_FFFF == super::ICON => {
                *colour = (*colour & 0xFF00_0000) | GLYPHS;
            }
            Shape::Text { colour, .. } | Shape::Glyph { colour, .. } => *colour = turned(*colour),
            Shape::Checker { a, b, .. } => (*a, *b) = (turned(*a), turned(*b)),
            _ => {}
        }
    }
}
