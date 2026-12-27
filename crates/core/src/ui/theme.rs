//! The interface's colours in its two themes, as measured (`0xRRGGBB`).

/// Which colours the interface shows in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Enum)]
pub enum ThemeKind {
    #[default]
    Dark,
    Light,
}

/// Every colour the interface draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    /// The menu bar, the command bar, palette frames and bars, the front tab.
    pub bar: u32,
    /// Dock headers, tab rows, collapsed icon strips.
    pub header: u32,
    /// List content (the tool palette, the tool and layer lists).
    pub list: u32,
    /// The canvas window round the canvas, and the navigator's preview.
    pub surround: u32,
    /// The chosen row (sub tool, layer, tool).
    pub chosen_row: u32,
    /// A layer row selected with the chosen one, and the chosen sub tool's name box (measured in both
    /// themes: the name box).
    pub selected_row: u32,
    /// The empty tick box of a layer row that isn't selected (measured dark; light by eye).
    pub tick_box: u32,
    /// A material's check box's rim and fill (measured, the light one on the phone).
    pub list_tick: [u32; 2],
    /// A chosen button, group, tab of a project or menu title; a hovered menu item.
    pub chosen: u32,
    /// The rim round the chosen tool and the colour in use.
    pub focus: u32,
    /// Splitters between columns and booths, frames round icon strip buttons.
    pub splitter: u32,
    /// The desktop window's second line along its foot, under the splitter-coloured one.
    pub foot: u32,
    /// Separators inside palettes and menus.
    pub separator: u32,
    /// Dividers between list rows.
    pub divider: u32,
    /// Dropdown and number fields.
    pub field: u32,
    /// A menu panel's rim.
    pub menu_rim: u32,
    pub scroll_track: u32,
    pub scroll_thumb: u32,
    /// The rim round the canvas window's zoom and angle boxes, see-through (`0xAARRGGBB`), and its
    /// corner pixels, the same grey fainter (measured over the bar). Each strength is one whose
    /// colour comes out as measured both blended exactly and with the colour premultiplied to whole
    /// levels first, as the desktop's painter blends.
    pub value_rim: u32,
    pub value_corner: u32,
    pub text: u32,
    pub text_dim: u32,
    pub text_disabled: u32,
    /// The chosen layer's text.
    pub text_chosen: u32,
    pub icon: u32,
    pub icon_disabled: u32,
    /// A palette's icon on the desktop's strip while the palette is behind another (measured dim).
    pub icon_dim: u32,
    /// The well the desktop's strip sets its palettes' buttons in (measured a shade over the header).
    pub strip_well: u32,
    /// A hovered button.
    pub hover: u32,
    /// A tool's group button under the pointer: one not chosen, and the chosen one (measured).
    pub group_hover: u32,
    pub group_chosen_hover: u32,
    /// A canvas window bottom bar box's knob: its rim and fill, and the two while the pointer is
    /// anywhere over its box (measured).
    pub knob: [u32; 2],
    pub knob_lit: [u32; 2],
    /// The tool slider strip's readout discs (the brush size's, the opacity's darker: measured).
    pub readout: u32,
    /// A list box's inside (the Preferences' scale list).
    pub list_box: u32,
    pub readout_opacity: u32,
    pub readout_text: u32,
    /// The slider tracks and their filled parts.
    pub track: u32,
    pub track_fill: u32,
    /// The checkerboard's two colours (transparent areas).
    pub checker_a: u32,
    pub checker_b: u32,
    /// A row of icon buttons in the tool settings: its ground and rim, the chosen one's.
    pub segment: u32,
    pub segment_rim: u32,
    pub segment_chosen: u32,
    pub segment_chosen_rim: u32,
    /// The selection launcher: its ground, its rim, its grip.
    pub launcher: u32,
    pub launcher_rim: u32,
    pub launcher_grip: u32,
    /// The font list's chosen face.
    pub font_chosen: u32,
    /// A message's buttons: the one Enter presses and its rim, and the others' rim.
    pub default_button: u32,
    pub default_button_rim: u32,
    pub button_rim: u32,
    /// The Preferences' Interface Scaling buttons: the chosen one's fill and rim.
    pub scaling_chosen: u32,
    pub scaling_chosen_rim: u32,
    /// The Preferences' boxes (check boxes, dropdowns, fields, sliders, buttons, the unchosen
    /// scaling button): their fill and rim.
    pub pref_box: u32,
    pub pref_box_rim: u32,
    /// The tablet app's dialogs' rims (measured on its New dialog): round its fields and buttons, and
    /// round the fields on its darker blocks.
    pub tablet_rim: u32,
    pub tablet_block_rim: u32,
    /// The tablet app's marks on its headers: the columns' and the strip's chevrons and the palettes'
    /// menu marks (measured a shade lighter than its greyed icons).
    pub tablet_mark: u32,
    /// The desktop's palette tabs (measured): a palette's name and its icon while it is behind another,
    /// and the menu mark before the tabs.
    pub tab_behind: [u32; 2],
    pub tab_mark: u32,
    /// The disc before the sub tool list's last line on the desktop (measured).
    pub list_disc: u32,
    /// The tablet app's greyed button's face, drawn with no rim (measured on its New dialog's preset
    /// row).
    pub tablet_greyed: u32,
    /// The tablet app's greyed icons (measured a level darker than the desktop's: its greyed undo
    /// and redo, the layer palette's trash, the tool group palette's foot).
    pub tablet_icon_disabled: u32,
}

impl Theme {
    /// The colours a frame draws with: in the tablet app (`app`) its greyed icons take its own grey.
    pub fn for_app(&self, app: bool) -> Theme {
        if app { Theme { icon_disabled: self.tablet_icon_disabled, ..*self } } else { *self }
    }

    /// The light one: its words darker than its bars.
    pub fn is_light(&self) -> bool {
        self.text < self.bar
    }

    /// A colour measured in the dark interface, or the light one's in its place.
    pub fn pick(&self, dark: u32, light: u32) -> u32 {
        if self.is_light() { light } else { dark }
    }
}

/// The dark theme (the default).
pub const DARK: Theme = Theme {
    bar: 0x4E4E4E,
    header: 0x383838,
    list: 0x3F3F3F,
    surround: 0x2D2D2D,
    chosen_row: 0x606A80,
    selected_row: 0x4F545F,
    tick_box: 0x2A2A2A,
    list_tick: [0x6F6F6F, 0x585858],
    chosen: 0x677187,
    focus: 0x7C91C0,
    splitter: 0x313131,
    foot: 0x000000,
    separator: 0x727272,
    divider: 0x222222,
    field: 0x676767,
    menu_rim: 0x383838,
    scroll_track: 0x434343,
    scroll_thumb: 0x5A5A5A,
    // measured `#848484` over the bar and `#7D7D7D` over the boxes' dark shapes: a light grey at
    // about three quarters
    value_rim: 0xC195_9595,
    // measured `#6E6E6E` over the bar
    value_corner: 0x7295_9595,
    text: 0xDADADA,
    text_dim: 0xA1A1A1,
    text_disabled: 0x989898,
    text_chosen: 0xFFFFFF,
    icon: 0xB2B2B2,
    icon_disabled: 0x6E6E6E,
    icon_dim: 0x7F7F7F,
    strip_well: 0x3B3B3B,
    hover: 0x5A5A5A,
    group_hover: 0x5E677B,
    group_chosen_hover: 0x7A87A1,
    knob: [0x8A8A8A, 0x676767],
    knob_lit: [0x888A8F, 0x5E677B],
    readout: 0x313131,
    list_box: 0x303030,
    readout_opacity: 0x151515,
    readout_text: 0xFFFFFF,
    track: 0x313131,
    track_fill: 0xB2B2B2,
    checker_a: 0xFFFFFF,
    checker_b: 0xCCCCCC,
    segment: 0x585858,
    segment_rim: 0x7B7B7B,
    segment_chosen: 0x798DB9,
    segment_chosen_rim: 0x848994,
    launcher: 0x6B6B6B,
    launcher_rim: 0x313131,
    launcher_grip: 0x8B8B8B,
    font_chosen: 0x4C515C,
    default_button: 0x6879A0,
    default_button_rim: 0x8B8F99,
    button_rim: 0x8A8A8A,
    // not measured in the dark theme: the chosen colour and the segment buttons' fill and rim
    scaling_chosen: 0x677187,
    scaling_chosen_rim: 0x7B7B7B,
    // measured on the Preferences' Interface page: its check boxes, dropdown, slider and Large
    pref_box: 0x585858,
    pref_box_rim: 0x7B7B7B,
    tablet_rim: 0x979797,
    tablet_block_rim: 0x888888,
    tablet_mark: 0x747474,
    tab_behind: [0x828282, 0x7F7F7F],
    tab_mark: 0x747474,
    list_disc: 0xBFBFBF,
    tablet_greyed: 0x535353,
    tablet_icon_disabled: 0x6D6D6D,
};

/// The light theme.
pub const LIGHT: Theme = Theme {
    bar: 0xF0F0F0,
    header: 0xE0E0E0,
    list: 0xE6E6E6,
    surround: 0xC7C7C7,
    chosen_row: 0xB3CBE0,
    // measured: the chosen sub tool's name box `#CCD8E3`
    selected_row: 0xCCD8E3,
    // measured: the Paper row's empty box rimmed `#9D9D9D`
    tick_box: 0x9D9D9D,
    list_tick: [0x808080, 0xF5F5F5],
    chosen: 0xB8D0E5,
    // measured on the phone and the iPad
    focus: 0x95ADDF,
    splitter: 0xB8B8B8,
    // measured black under the `#B8B8B8` line, as in the dark theme
    foot: DARK.foot,
    separator: 0xBDBDBD,
    divider: 0xAEAEAE,
    field: 0xFFFFFF,
    menu_rim: 0xB8B8B8,
    scroll_track: 0xEFEFEF,
    scroll_thumb: 0xD9D9D9,
    // measured `#A3A3A3` over the bar and `#959595` over the boxes' grey shapes: a mid grey at about
    // the dark theme's strength (a level less: premultiplied at the dark's it came out `#A2A2A2`)
    value_rim: 0xC08A_8A8A,
    // measured `#C3C3C3` over the bar
    value_corner: 0x718A_8A8A,
    text: 0x333333,
    text_dim: 0x4D4D4D,
    text_disabled: 0x9A9A9A,
    text_chosen: 0x1E1E1E,
    icon: 0x4D4D4D,
    icon_disabled: 0xAAAAAA,
    icon_dim: 0x8F8F8F,
    strip_well: 0xE3E3E3,
    hover: 0xDCDCDC,
    group_hover: 0xCEDCF2,
    group_chosen_hover: 0xCCE4FF,
    knob: [0xA7A7A7, 0xFFFFFF],
    knob_lit: [0x9B9EA4, 0xCEDCF2],
    // measured on the iPad: the brush size's `#4D4D4D`, the opacity's black
    readout: 0x4D4D4D,
    list_box: 0xFFFFFF,
    readout_opacity: 0x000000,
    readout_text: 0xFFFFFF,
    track: 0xB8B8B8,
    track_fill: 0x4D4D4D,
    checker_a: 0xFFFFFF,
    checker_b: 0xCCCCCC,
    // not measured in the light theme: its own greys and chosen colour
    segment: 0xDCDCDC,
    segment_rim: 0xB8B8B8,
    segment_chosen: 0xB8D0E5,
    segment_chosen_rim: 0x9DB4CC,
    launcher: 0xDCDCDC,
    launcher_rim: 0xB8B8B8,
    launcher_grip: 0x8B8B8B,
    font_chosen: 0xB3CBE0,
    // measured on the Preferences: OK `#73B2E6` in a `#8494A1` rim, Cancel white in a `#A7A7A7` rim
    default_button: 0x73B2E6,
    default_button_rim: 0x8494A1,
    button_rim: 0xA7A7A7,
    // measured on the Preferences: Default (chosen) `#B3CBE0` in a `#8C9298` rim, Large `#F5F5F5` in
    // a `#9D9D9D` rim, as are the Interface page's check boxes, dropdown and slider
    scaling_chosen: 0xB3CBE0,
    scaling_chosen_rim: 0x8C9298,
    pref_box: 0xF5F5F5,
    pref_box_rim: 0x9D9D9D,
    // not measured in the light theme: its buttons' rim
    tablet_rim: 0xB8B8B8,
    tablet_block_rim: 0xB8B8B8,
    // measured on the iPad (`#9C9C9C` to `#9F9F9F`)
    tablet_mark: 0x9E9E9E,
    tab_behind: [0xA8A8A8, 0x9D9D9D],
    tab_mark: 0x9E9E9E,
    list_disc: 0x4D4D4D,
    tablet_greyed: 0xE0E0E0,
    // not measured in the light theme: its greyed icons keep their grey
    tablet_icon_disabled: 0xAAAAAA,
};

impl ThemeKind {
    pub fn colours(self) -> &'static Theme {
        match self {
            ThemeKind::Dark => &DARK,
            ThemeKind::Light => &LIGHT,
        }
    }
}

/// `0xRRGGBB` made opaque `0xAARRGGBB`.
pub const fn opaque(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0x00FF_FFFF)
}

/// The empty tick box's rounded corners at 150 % (measured over both themes' rows): its rim colour's
/// strength on the two pixels beside the corner one, the two beyond them and the one inside them
/// (the corner pixel is left out).
pub const TICK_ROUNDING: [u32; 3] = [0x96, 0xF1, 0x33];

/// The Preferences' check box's rounded corners at 150 % (measured in both themes, 24 px with a 1 px
/// rim): the fill's then the rim's strength on the corner pixel, on the two beside it and on the
/// one inside them.
pub const CHECK_ROUNDING: [[u32; 2]; 3] = [[0x46, 0x2D], [0xAB, 0xC4], [0xE4, 0x69]];

/// The chosen sub tool's name box's rounded corners at 150 % (measured over both themes' chosen
/// row, within a level): its colour's strength on the corner pixel and on the two beside it.
pub const NAME_ROUNDING: [u32; 2] = [0x64, 0xEC];

/// `0xRRGGBB` at `alpha` (0..1) as `0xAARRGGBB`.
pub fn with_alpha(rgb: u32, alpha: f32) -> u32 {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    (a << 24) | (rgb & 0x00FF_FFFF)
}

/// The system's status bar over the tablet app, which keeps it shown (measured: in both modes and
/// both ways up, 98 px of #303030 at 2.5 px a unit with light icons; the navigation bar hidden).
pub const STATUS_BAR: u32 = 0x303030;

/// The colour the tablet app gives the system's status bar, `0xRRGGBB` (the app is laid out under
/// it; the navigation bar stays hidden).
#[uniffi::export]
pub fn status_bar_colour() -> u32 {
    STATUS_BAR
}

/// The status bar over the iPad's app: the light interface's is its bars' grey, under dark letters
/// (measured); the dark one's as the tablet's.
#[uniffi::export]
pub fn pad_status_bar_colour(light: bool) -> u32 {
    if light { LIGHT.bar } else { STATUS_BAR }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tablets_status_bar_is_the_measured_grey() {
        // read from the reference's captures: the rows above its menu bar, 0..97 px, all #303030
        assert_eq!(status_bar_colour(), 0x303030);
        assert_eq!((pad_status_bar_colour(false), pad_status_bar_colour(true)), (0x303030, 0xF0F0F0));
    }

    #[test]
    fn the_themes_keep_their_measured_greys() {
        assert_eq!((DARK.bar, DARK.header, DARK.list, DARK.surround), (0x4E4E4E, 0x383838, 0x3F3F3F, 0x2D2D2D));
        assert_eq!((LIGHT.bar, LIGHT.header, LIGHT.list, LIGHT.surround), (0xF0F0F0, 0xE0E0E0, 0xE6E6E6, 0xC7C7C7));
        assert_eq!(ThemeKind::default().colours(), &DARK);
        assert_eq!(opaque(0x123456), 0xFF12_3456);
        assert_eq!(with_alpha(0x123456, 0.5), 0x8012_3456);
    }

    #[test]
    fn the_tablet_apps_greyed_icons_are_their_measured_grey() {
        // measured on the tablet: greyed undo / redo, the layer palette's trash and the tool group's
        // foot all #6D6D6D; the desktop keeps its #6E6E6E, the light theme its own
        assert_eq!(DARK.for_app(true).icon_disabled, 0x6D6D6D);
        assert_eq!(DARK.for_app(false).icon_disabled, 0x6E6E6E);
        assert_eq!(DARK.for_app(true), Theme { icon_disabled: 0x6D6D6D, ..DARK });
        assert_eq!(LIGHT.for_app(true).icon_disabled, LIGHT.icon_disabled);
    }
}
