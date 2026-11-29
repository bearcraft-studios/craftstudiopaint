//! The dialogs: New (the canvas's name, size, resolution and paper), Preferences (the interface's
//! colours, its touch or mouse sizes and layout), Expand and Shrink selected area, About, and
//! messages. Each is drawn over the window, the rest of it held.

use super::draw::{Align, Out, R};
use super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::layout::{InterfaceSize, LayoutKind, TEXT};
use super::theme::{Theme, ThemeKind};

/// The New dialog's size list: name, width and height in millimetres (none: Custom).
pub const SIZES: [(&str, Option<(f32, f32)>); 10] = [
    ("B4", Some((257.0, 364.0))),
    ("B5", Some((182.0, 257.0))),
    ("B6", Some((128.0, 182.0))),
    ("A4", Some((210.0, 297.0))),
    ("A5", Some((148.0, 210.0))),
    ("A6", Some((105.0, 148.0))),
    ("B5 square", Some((182.0, 182.0))),
    ("A5 square", Some((148.0, 148.0))),
    ("Postcard", Some((100.0, 148.0))),
    ("Custom", None),
];

/// The resolution list, dots per inch.
pub const RESOLUTIONS: [u32; 6] = [72, 144, 300, 350, 600, 1200];

/// The new canvas's defaults (measured): 1600 × 1200 px at 72 dpi on white paper.
pub const DEFAULT_CANVAS: (u32, u32, u32) = (1600, 1200, 72);

/// The New dialog's values.
#[derive(Clone, Debug, PartialEq)]
pub struct NewCanvas {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub dpi: u32,
    pub paper: bool,
    /// The size list's choice (Custom when the numbers were typed).
    pub size: usize,
}

/// The Expand / Shrink selected area dialog's values.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionChange {
    /// Shrinking (else expanding).
    pub shrink: bool,
    /// Pixels.
    pub width: f32,
    /// Round corners (else square).
    pub round: bool,
    /// Shrinks from the canvas's edge too.
    pub at_edge: bool,
}

/// The widths a selection may grow or shrink by, pixels.
pub const MAX_SELECTION_CHANGE: f32 = 1000.0;

/// An open dialog.
#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    NewCanvas(NewCanvas),
    /// `size` is the touch option's (none where the option isn't offered: always touch-sized).
    Preferences {
        theme: ThemeKind,
        kind: LayoutKind,
        size: Option<InterfaceSize>,
    },
    Selection(SelectionChange),
    About,
    Message(String),
}

/// Today's date as YYYYMMDD (UTC), for a new canvas's name.
fn today() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // days since 1970-01-01 to a civil date
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}{m:02}{d:02}")
}

impl Dialog {
    pub fn new_canvas(current: &str) -> Dialog {
        let base = format!("Illustration {}", today());
        let name = if current == base { format!("{base} 2") } else { base };
        let (width, height, dpi) = DEFAULT_CANVAS;
        Dialog::NewCanvas(NewCanvas { name, width, height, dpi, paper: true, size: SIZES.len() - 1 })
    }

    pub fn preferences(theme: ThemeKind, kind: LayoutKind, size: Option<InterfaceSize>) -> Dialog {
        Dialog::Preferences { theme, kind, size }
    }

    /// Expand (or `shrink`) selected area, as it starts (measured: 1 px, square corners, the
    /// canvas's edge shrinking too).
    pub fn selection_change(shrink: bool) -> Dialog {
        Dialog::Selection(SelectionChange { shrink, width: 1.0, round: false, at_edge: true })
    }

    pub fn about() -> Dialog {
        Dialog::About
    }

    /// A field's text.
    pub fn field(&self, id: FieldId) -> String {
        match (self, id) {
            (Dialog::NewCanvas(n), FieldId::DialogName) => n.name.clone(),
            (Dialog::NewCanvas(n), FieldId::DialogWidth) => n.width.to_string(),
            (Dialog::NewCanvas(n), FieldId::DialogHeight) => n.height.to_string(),
            (Dialog::NewCanvas(n), FieldId::DialogDpi) => n.dpi.to_string(),
            (Dialog::Selection(c), FieldId::DialogAmount) => format!("{}", c.width),
            _ => String::new(),
        }
    }

    /// A field typed in.
    pub fn set_field(&mut self, id: FieldId, text: &str) {
        if let (Dialog::Selection(c), FieldId::DialogAmount) = (&mut *self, id) {
            if let Some(v) = text.trim().replace(',', ".").parse::<f32>().ok().filter(|v| v.is_finite()) {
                c.width = v.clamp(1.0, MAX_SELECTION_CHANGE);
            }
            return;
        }
        let Dialog::NewCanvas(n) = self else { return };
        let number = text.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 1.0).map(|v| v.round() as u32);
        let side =
            |v: u32| v.clamp(craftstudiopaint_engine::document::MIN_SIDE, craftstudiopaint_engine::document::MAX_SIDE);
        match id {
            FieldId::DialogName => {
                let t = text.trim();
                if !t.is_empty() {
                    n.name = t.chars().take(120).collect();
                }
            }
            FieldId::DialogWidth => {
                if let Some(v) = number {
                    n.width = side(v);
                    n.size = SIZES.len() - 1;
                }
            }
            FieldId::DialogHeight => {
                if let Some(v) = number {
                    n.height = side(v);
                    n.size = SIZES.len() - 1;
                }
            }
            FieldId::DialogDpi => {
                if let Some(v) = number {
                    n.dpi = v.clamp(1, 9_999);
                }
            }
            _ => {}
        }
    }

    pub fn swap(&mut self) {
        if let Dialog::NewCanvas(n) = self {
            std::mem::swap(&mut n.width, &mut n.height);
        }
    }

    pub fn toggle(&mut self, id: ToggleId) {
        match (self, id) {
            (Dialog::NewCanvas(n), ToggleId::DialogPaper) => n.paper = !n.paper,
            (Dialog::Preferences { kind, .. }, ToggleId::TabletLayout) => {
                *kind = if *kind == LayoutKind::Tablet { LayoutKind::Desktop } else { LayoutKind::Tablet };
            }
            (Dialog::Preferences { size: Some(size), .. }, ToggleId::TouchSize) => {
                *size = if *size == InterfaceSize::Touch { InterfaceSize::Mouse } else { InterfaceSize::Touch };
            }
            (Dialog::Selection(c), ToggleId::DialogEdge) => c.at_edge = !c.at_edge,
            (Dialog::Selection(c), ToggleId::DialogRound(round)) => c.round = round,
            _ => {}
        }
    }

    pub fn choices(&self, id: ChoiceId) -> (Vec<String>, Option<usize>) {
        match (self, id) {
            (Dialog::NewCanvas(n), ChoiceId::DialogSize) => {
                (SIZES.iter().map(|(name, _)| (*name).to_owned()).collect(), Some(n.size))
            }
            (Dialog::NewCanvas(n), ChoiceId::DialogDpi) => {
                (RESOLUTIONS.iter().map(|d| format!("{d} dpi")).collect(), RESOLUTIONS.iter().position(|d| *d == n.dpi))
            }
            (Dialog::Preferences { theme, .. }, ChoiceId::Theme) => {
                (vec!["Light mode".to_owned(), "Dark mode".to_owned()], Some(usize::from(*theme == ThemeKind::Dark)))
            }
            _ => (Vec::new(), None),
        }
    }

    pub fn choose(&mut self, id: ChoiceId, i: usize) {
        match (self, id) {
            (Dialog::NewCanvas(n), ChoiceId::DialogSize) => {
                if let Some((_, Some((w, h)))) = SIZES.get(i) {
                    let dpi = n.dpi as f32;
                    let px = |mm: f32| ((mm / 25.4 * dpi).round() as u32).max(1);
                    n.width = px(*w);
                    n.height = px(*h);
                }
                n.size = i.min(SIZES.len() - 1);
            }
            (Dialog::NewCanvas(n), ChoiceId::DialogDpi) => {
                if let Some(d) = RESOLUTIONS.get(i) {
                    // a size from the list keeps its millimetres
                    n.dpi = *d;
                    if let Some((_, Some((w, h)))) = SIZES.get(n.size) {
                        n.width = ((w / 25.4 * n.dpi as f32).round() as u32).max(1);
                        n.height = ((h / 25.4 * n.dpi as f32).round() as u32).max(1);
                    }
                }
            }
            (Dialog::Preferences { theme, .. }, ChoiceId::Theme) => {
                *theme = if i == 0 { ThemeKind::Light } else { ThemeKind::Dark };
            }
            _ => {}
        }
    }

    /// The dialog's title.
    fn title(&self) -> &'static str {
        match self {
            Dialog::NewCanvas(_) => "New",
            Dialog::Preferences { .. } => "Preferences",
            Dialog::Selection(c) if c.shrink => "Shrink selected area",
            Dialog::Selection(_) => "Expand selected area",
            Dialog::About => "About",
            Dialog::Message(_) => crate::APP_NAME,
        }
    }

    /// Its size, units (its title bar included).
    fn size(&self) -> (f32, f32) {
        match self {
            Dialog::NewCanvas(_) => (560.0, 330.0),
            Dialog::Preferences { size: Some(_), .. } => (500.0, 270.0),
            Dialog::Preferences { .. } => (500.0, 200.0),
            // measured: 364 × 136 and 364 × 156
            Dialog::Selection(c) if c.shrink => (364.0, 156.0),
            Dialog::Selection(_) => (364.0, 136.0),
            Dialog::About | Dialog::Message(_) => (380.0, 150.0),
        }
    }

    /// Draws the dialog centred in `area`, over a hold on everything else.
    pub fn draw(&self, out: &mut Out, area: R, th: &Theme, field: Option<FieldId>) {
        out.hit(area, Hit::Block);
        let (w, h) = self.size();
        let r = area.centred(w.min(area.w), h.min(area.h));
        // a soft shadow, the frame, its title bar
        out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
        out.rect(r, th.bar);
        out.outline(r, th.menu_rim, 1.0, 0.0);
        let (title, body) = r.split_top(24.0);
        out.rect(title, th.header);
        out.text(title, self.title(), TEXT, th.text_dim, Align::Centre);
        let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
        out.icon(close, super::icons::Icon::Close, 12.0, th.icon);
        out.hit(close, Hit::Act(Action::DialogCancel));
        let body = body.inset(14.0);
        let button = |out: &mut Out, r: R, label: &str, action: Action, chosen: bool| {
            out.round(r, if chosen { th.chosen } else { th.field }, 2.0);
            out.text(r, label, TEXT, th.text, Align::Centre);
            out.hit(r, Hit::Act(action));
        };
        let value_box = |out: &mut Out, r: R, text: String, id: FieldId| {
            out.rect(r, th.list);
            out.outline(r, th.splitter, 1.0, 0.0);
            if field != Some(id) {
                out.text(R::new(r.x + 5.0, r.y, r.w - 8.0, r.h), text, TEXT, th.text, Align::Left);
            }
            out.hit(r, Hit::Field(id));
        };
        let dropdown = |out: &mut Out, r: R, text: String, id: ChoiceId| {
            out.round(r, th.field, 2.0);
            out.text(R::new(r.x, r.y, r.w - 18.0, r.h), text, TEXT, th.text, Align::Centre);
            out.icon(R::new(r.right() - 20.0, r.y, 18.0, r.h), super::icons::Icon::ChevronDown, 14.0, th.icon);
            out.hit(r, Hit::Choice(id));
        };
        let checkbox = |out: &mut Out, x: f32, y: f32, on: bool, label: &str, id: ToggleId| {
            let b = R::new(x, y, 16.0, 16.0);
            out.rect(b, th.list);
            out.outline(b, th.separator, 1.0, 0.0);
            if on {
                out.icon(b, super::icons::Icon::Check, 14.0, th.text);
            }
            out.text(R::new(x + 22.0, y - 2.0, 220.0, 20.0), label, TEXT, th.text, Align::Left);
            out.hit(R::new(x, y - 2.0, 22.0 + super::build::text_width(label, TEXT) + 4.0, 20.0), Hit::Toggle(id));
        };
        let label = |out: &mut Out, r: R, text: &str| out.text(r, text, TEXT, th.text, Align::Right);
        match self {
            Dialog::NewCanvas(n) => {
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 88.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 32.0, 88.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let lx = form.x;
                let row = |i: f32| form.y + i * 30.0;
                label(out, R::new(lx, row(0.0), 96.0, 24.0), "File name:");
                value_box(out, R::new(lx + 104.0, row(0.0), form.w - 110.0, 24.0), n.name.clone(), FieldId::DialogName);
                label(out, R::new(lx, row(1.0), 96.0, 24.0), "Unit:");
                out.text(R::new(lx + 104.0, row(1.0), 60.0, 24.0), "px", TEXT, th.text, Align::Left);
                // the canvas group
                out.text(R::new(lx, row(2.0) + 4.0, 60.0, 20.0), "Canvas", TEXT, th.text, Align::Left);
                out.hline(lx + 54.0, form.right() - 4.0, row(2.0) + 14.0, th.separator);
                label(out, R::new(lx, row(3.0), 96.0, 24.0), "Width:");
                value_box(out, R::new(lx + 104.0, row(3.0), 84.0, 24.0), n.width.to_string(), FieldId::DialogWidth);
                let size_name = SIZES.get(n.size).map_or("Custom", |s| s.0).to_owned();
                dropdown(out, R::new(lx + 196.0, row(3.0), 100.0, 24.0), size_name, ChoiceId::DialogSize);
                label(out, R::new(lx, row(4.0), 96.0, 24.0), "Height:");
                value_box(out, R::new(lx + 104.0, row(4.0), 84.0, 24.0), n.height.to_string(), FieldId::DialogHeight);
                let swap = R::new(lx + 196.0, row(4.0), 24.0, 24.0);
                out.round(swap, th.field, 2.0);
                out.icon(swap, super::icons::Icon::Swap, 16.0, th.icon);
                out.hit(swap, Hit::Act(Action::DialogSwap));
                label(out, R::new(lx, row(5.0), 96.0, 24.0), "Resolution:");
                value_box(out, R::new(lx + 104.0, row(5.0), 84.0, 24.0), n.dpi.to_string(), FieldId::DialogDpi);
                dropdown(out, R::new(lx + 196.0, row(5.0), 32.0, 24.0), String::new(), ChoiceId::DialogDpi);
                checkbox(out, lx + 16.0, row(6.0) + 6.0, n.paper, "Paper color", ToggleId::DialogPaper);
                let swatch = R::new(lx + 196.0, row(6.0) + 2.0, 100.0, 22.0);
                out.rect(swatch, th.list);
                out.rect(swatch.inset(3.0), 0xFFFFFF);
                // the canvas's shape
                let p = R::new(lx + 310.0, row(3.0), form.right() - lx - 316.0, row(7.0) - row(3.0));
                out.rect(p, th.list);
                let s = (p.w / n.width.max(1) as f32).min(p.h / n.height.max(1) as f32) * 0.92;
                let shape = p.centred(n.width as f32 * s, n.height as f32 * s);
                out.rect(shape, if n.paper { 0xFFFFFF } else { th.surround });
                out.outline(shape, th.separator, 1.0, 0.0);
            }
            Dialog::Preferences { theme, kind, size } => {
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 88.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 32.0, 88.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                out.text(R::new(form.x, form.y, 200.0, 20.0), "Interface", TEXT, th.text, Align::Left);
                out.hline(form.x + 64.0, form.right() - 4.0, form.y + 10.0, th.separator);
                label(out, R::new(form.x, form.y + 30.0, 130.0, 24.0), "Interface color:");
                let name = if *theme == ThemeKind::Dark { "Dark mode" } else { "Light mode" };
                dropdown(out, R::new(form.x + 138.0, form.y + 30.0, 120.0, 24.0), name.to_owned(), ChoiceId::Theme);
                let mut y = form.y + 70.0;
                if let Some(size) = size {
                    out.text(R::new(form.x, y, 200.0, 20.0), "Touch Operations", TEXT, th.text, Align::Left);
                    out.hline(form.x + 112.0, form.right() - 4.0, y + 10.0, th.separator);
                    checkbox(
                        out,
                        form.x + 16.0,
                        y + 32.0,
                        *size == InterfaceSize::Touch,
                        "Adjust interface for touch operations",
                        ToggleId::TouchSize,
                    );
                    y += 70.0;
                }
                out.text(R::new(form.x, y, 200.0, 20.0), "Layout", TEXT, th.text, Align::Left);
                out.hline(form.x + 52.0, form.right() - 4.0, y + 10.0, th.separator);
                checkbox(
                    out,
                    form.x + 16.0,
                    y + 32.0,
                    *kind == LayoutKind::Tablet,
                    "Switch to tablet interface",
                    ToggleId::TabletLayout,
                );
            }
            Dialog::Selection(c) => {
                let (buttons, form) = body.split_right(96.0);
                button(out, R::new(buttons.x + 8.0, buttons.y, 80.0, 26.0), "OK", Action::DialogOk, true);
                button(
                    out,
                    R::new(buttons.x + 8.0, buttons.y + 32.0, 80.0, 26.0),
                    "Cancel",
                    Action::DialogCancel,
                    false,
                );
                let (width, kind) = if c.shrink {
                    ("Shrinking width:", "Shrinking type:")
                } else {
                    ("Expansion width:", "Expansion type:")
                };
                label(out, R::new(form.x, form.y, 116.0, 24.0), width);
                value_box(
                    out,
                    R::new(form.x + 124.0, form.y, 64.0, 24.0),
                    format!("{}", c.width),
                    FieldId::DialogAmount,
                );
                out.text(R::new(form.x + 210.0, form.y, 30.0, 24.0), "px", TEXT, th.text, Align::Left);
                label(out, R::new(form.x, form.y + 40.0, 116.0, 24.0), kind);
                for (i, (icon, round)) in
                    [(super::icons::Icon::CornerSquare, false), (super::icons::Icon::CornerRound, true)]
                        .into_iter()
                        .enumerate()
                {
                    let b = R::new(form.x + 124.0 + i as f32 * 48.0, form.y + 32.0, 40.0, 40.0);
                    if c.round == round {
                        out.rect(b, th.chosen);
                    }
                    out.icon(b, icon, 22.0, th.icon);
                    out.hit(b, Hit::Toggle(ToggleId::DialogRound(round)));
                }
                if c.shrink {
                    checkbox(out, form.x, form.y + 86.0, c.at_edge, "Shrink at edge of canvas", ToggleId::DialogEdge);
                }
            }
            Dialog::About => {
                let (foot, text) = body.split_bottom(28.0);
                out.text(
                    R::new(text.x, text.y + 10.0, text.w, 22.0),
                    format!("{} {}", crate::APP_NAME, env!("CARGO_PKG_VERSION")),
                    TEXT + 2.0,
                    th.text,
                    Align::Centre,
                );
                out.text(
                    R::new(text.x, text.y + 36.0, text.w, 20.0),
                    "MIT OR Apache-2.0",
                    TEXT,
                    th.text_dim,
                    Align::Centre,
                );
                button(out, foot.centred(88.0, 26.0), "OK", Action::DialogOk, true);
            }
            Dialog::Message(m) => {
                let (foot, text) = body.split_bottom(28.0);
                out.text(text, m.clone(), TEXT, th.text, Align::Centre);
                button(out, foot.centred(88.0, 26.0), "OK", Action::DialogOk, true);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_new_dialog_starts_as_measured_and_takes_sizes() {
        let Dialog::NewCanvas(n) = Dialog::new_canvas("x") else { panic!("not new") };
        assert_eq!((n.width, n.height, n.dpi, n.paper), (1600, 1200, 72, true));
        assert!(n.name.starts_with("Illustration 20") && n.name.len() == "Illustration 20261129".len());
        let mut d = Dialog::NewCanvas(n);
        // A4 at 350 dpi
        d.choose(ChoiceId::DialogDpi, 3);
        d.choose(ChoiceId::DialogSize, 3);
        assert_eq!((d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight)), ("2894".into(), "4093".into()));
        // typed sizes make it Custom; nonsense is ignored; the swap swaps
        d.set_field(FieldId::DialogWidth, "800");
        d.set_field(FieldId::DialogHeight, "abc");
        d.swap();
        assert_eq!((d.field(FieldId::DialogWidth), d.field(FieldId::DialogHeight)), ("4093".into(), "800".into()));
        assert_eq!(d.choices(ChoiceId::DialogSize).1, Some(SIZES.len() - 1));
        d.toggle(ToggleId::DialogPaper);
        assert!(matches!(d, Dialog::NewCanvas(NewCanvas { paper: false, .. })));
    }

    #[test]
    fn preferences_choose_the_colours_and_layout() {
        let mut d = Dialog::preferences(ThemeKind::Dark, LayoutKind::Desktop, Some(InterfaceSize::Touch));
        assert_eq!(d.choices(ChoiceId::Theme), (vec!["Light mode".to_owned(), "Dark mode".to_owned()], Some(1)));
        d.choose(ChoiceId::Theme, 0);
        d.toggle(ToggleId::TabletLayout);
        d.toggle(ToggleId::TouchSize);
        assert_eq!(
            d,
            Dialog::Preferences { theme: ThemeKind::Light, kind: LayoutKind::Tablet, size: Some(InterfaceSize::Mouse) }
        );
        // where the option isn't offered, nothing to switch
        let mut t = Dialog::preferences(ThemeKind::Dark, LayoutKind::Tablet, None);
        t.toggle(ToggleId::TouchSize);
        assert_eq!(t, Dialog::Preferences { theme: ThemeKind::Dark, kind: LayoutKind::Tablet, size: None });
        assert_eq!(today().len(), 8);
    }

    #[test]
    fn the_selection_dialogs_start_as_measured_and_take_their_width() {
        let mut d = Dialog::selection_change(true);
        assert_eq!(d.field(FieldId::DialogAmount), "1");
        d.set_field(FieldId::DialogAmount, "12,5");
        d.set_field(FieldId::DialogAmount, "nonsense");
        d.toggle(ToggleId::DialogRound(true));
        d.toggle(ToggleId::DialogEdge);
        assert_eq!(d, Dialog::Selection(SelectionChange { shrink: true, width: 12.5, round: true, at_edge: false }));
        d.set_field(FieldId::DialogAmount, "-4");
        assert_eq!(d.field(FieldId::DialogAmount), "1");
    }
}
