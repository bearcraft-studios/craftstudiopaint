//! Preferences as a phone page (measured): the pages' list across the top, then each group's heading
//! with its line and its settings one under another at the page's width. The rows come from the
//! tablet's pages (`prefs.rs`: the tables of what isn't built, greyed, and the live controls' list),
//! paired by their places there: a label with the control after it, a unit put behind the label in
//! brackets (measured: "Opacity(%)"), a note with its lines. A setting made live there is live here.

use super::super::dialog::{self, PREFERENCE_PAGES, PrefsEdit};
use super::super::draw::{Align, R};
use super::super::hits::{Action, ChoiceId, FieldId, Hit, ToggleId};
use super::super::layout::{InterfaceSize, LayoutKind, Scaling};
use super::super::prefs::{self, L, P};
use super::super::theme::ThemeKind;
use super::form::{CORNER, Form, NUMBER, RIM, ROW, STACKED, TICK, TIGHT};
use super::px;

/// A number's row (measured: a pixel taller here than on the other pages), and the room over and under a
/// line of words on its own.
const NUMBER_ROW: f32 = px(65.0);
const LONE: f32 = px(11.5);

/// The dialog's choices its interface page shows, and the page shown.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub theme: ThemeKind,
    pub kind: LayoutKind,
    pub size: Option<InterfaceSize>,
    pub scaling: Option<Scaling>,
    pub page: u8,
    /// The tablet app's pages.
    pub app: bool,
}

/// A group on the tablet's page: its rim (left, top, right, bottom) and its name.
struct Group {
    rim: [f32; 4],
    name: &'static str,
}

/// Something on the tablet's page: where it starts (words ending at a place: there), its middle, and
/// what it is.
#[derive(Clone, Debug, PartialEq)]
struct Thing {
    x: f32,
    cy: f32,
    what: What,
}

#[derive(Clone, Debug, PartialEq)]
enum What {
    /// Words naming what comes after them.
    Label(&'static str),
    /// Words of their own: a value after a label, a unit after a number.
    Words(String),
    /// The pop-up slider's ">".
    More,
    Check(bool, &'static str, Option<Hit>),
    Radio(bool, &'static str),
    Number(String, Option<FieldId>),
    /// A list, its width in units.
    List(f32, String, Option<ChoiceId>),
    Well(u32, Option<Action>),
    Button(f32, &'static str),
    Slider(f32),
    Note(Vec<&'static str>),
    Scaling(bool, Scaling),
}

/// The tablet's pages' pixels (at 150 %) to units.
fn units(v: f32) -> f32 {
    v / 1.5
}

/// Two things stand on one line when their middles are this near (the tablet's pixels).
const SAME_LINE: f32 = 12.0;
/// Two lines of one note or paragraph are no further apart than this.
const SAME_WORDS: f32 = 30.0;

/// The greyed things of a table and its groups.
fn of_table(items: &'static [P], groups: &mut Vec<Group>, things: &mut Vec<Thing>) {
    let mut push = |x: f32, cy: f32, what: What| things.push(Thing { x, cy, what });
    let mut i = 0;
    while let Some(item) = items.get(i) {
        i += 1;
        match *item {
            P::Group(x0, y0, x1, y1, name) => groups.push(Group { rim: [x0, y0, x1, y1], name }),
            P::Check(x, cy, on, words) => push(x, cy, What::Check(on, words, None)),
            P::Radio(x, cy, on, words) => push(x, cy, What::Radio(on, words)),
            P::Label(x, cy, words) => push(x, cy, What::Label(words)),
            P::Text(x, cy, ">") => push(x, cy, What::More),
            P::Text(x, mut cy, words) => {
                // the next lines of the same words
                let first = cy;
                let mut all = words.to_owned();
                while let Some(P::Text(x2, cy2, more)) = items.get(i) {
                    if (x2 - x).abs() > 3.0 || *more == ">" || !(1.0..SAME_WORDS).contains(&(cy2 - cy)) {
                        break;
                    }
                    all = format!("{all} {more}");
                    cy = *cy2;
                    i += 1;
                }
                push(x, first, What::Words(all));
            }
            P::Field(x, y, _, h, text) => push(x, y + h / 2.0, What::Number(text.to_owned(), None)),
            P::Drop(x, y, w, h, text) => push(x, y + h / 2.0, What::List(units(w), text.to_owned(), None)),
            P::Well(x, y, _, h, rgb) => push(x, y + h / 2.0, What::Well(rgb, None)),
            P::Button(x, y, w, h, text) => push(x, y + h / 2.0, What::Button(units(w), text)),
            P::Slider(x, cy, _, t) => push(x, cy, What::Slider(t)),
            P::Note(x, y) => {
                let mut lines = Vec::new();
                let mut last = y;
                while let Some(P::Text(x2, cy2, words)) = items.get(i) {
                    let near = if lines.is_empty() { 60.0 } else { SAME_WORDS };
                    if !(50.0..70.0).contains(&(x2 - x)) || cy2 - last > near {
                        break;
                    }
                    lines.push(*words);
                    last = *cy2;
                    i += 1;
                }
                push(x, y + 21.0, What::Note(lines));
            }
        }
    }
}

/// The live things.
fn of_live(items: &[L], things: &mut Vec<Thing>) {
    for item in items {
        let (x, cy, what) = match item {
            L::Check(x, cy, on, words, id) => (*x, *cy, What::Check(*on, words, id.map(Hit::Toggle))),
            L::Label(x, cy, words) => (*x, *cy, What::Label(words)),
            L::Field(x, y, _, h, text, id) => (*x, y + h / 2.0, What::Number(text.clone(), Some(*id))),
            L::Drop(x, y, w, h, text, id) => (*x, y + h / 2.0, What::List(units(*w), text.clone(), Some(*id))),
            L::Well(x, y, _, h, rgb, action) => (*x, y + h / 2.0, What::Well(*rgb, Some(*action))),
            // (a page's ">" is live by its number's range)
            L::Popup(..) => continue,
        };
        things.push(Thing { x, cy, what });
    }
}

/// A page's groups in their order (down, then across: measured on the canvas page's), each with its
/// lines of things from left to right.
fn lines_of(mut groups: Vec<Group>, things: Vec<Thing>) -> Vec<(&'static str, Vec<Vec<Thing>>)> {
    groups.sort_by(|a, b| a.rim[1].total_cmp(&b.rim[1]).then(a.rim[0].total_cmp(&b.rim[0])));
    let mut of: Vec<Vec<Thing>> = groups.iter().map(|_| Vec::new()).collect();
    for t in things {
        // the smallest group round it
        let inside = groups.iter().enumerate().filter(|(_, g)| {
            let [x0, y0, x1, y1] = g.rim;
            (x0..=x1).contains(&t.x) && (y0..=y1).contains(&t.cy)
        });
        let area = |g: &Group| (g.rim[2] - g.rim[0]) * (g.rim[3] - g.rim[1]);
        let home = inside.min_by(|a, b| area(a.1).total_cmp(&area(b.1))).map(|(i, _)| i);
        if let Some(list) = home.and_then(|i| of.get_mut(i)) {
            list.push(t);
        }
    }
    let lines = |mut list: Vec<Thing>| {
        list.sort_by(|a, b| a.cy.total_cmp(&b.cy));
        let mut lines: Vec<Vec<Thing>> = Vec::new();
        for t in list {
            match lines.last_mut() {
                Some(line) if line.first().is_some_and(|f| (t.cy - f.cy).abs() <= SAME_LINE) => line.push(t),
                _ => lines.push(vec![t]),
            }
        }
        for line in &mut lines {
            line.sort_by(|a, b| a.x.total_cmp(&b.x));
        }
        lines
    };
    groups.iter().map(|g| g.name).zip(of.into_iter().map(lines)).collect()
}

/// `label` with its number's unit: "Step:" and "degrees" give "Step(degrees):" (measured).
fn with_unit(label: &str, unit: Option<&str>) -> String {
    match (unit, label.strip_suffix(':')) {
        (None, _) => label.to_owned(),
        (Some(u), Some(l)) => format!("{l}({u}):"),
        (Some(u), None) => format!("{label}({u})"),
    }
}

/// Page `s.page`'s things.
fn things_of(s: Shown, edit: &PrefsEdit) -> Vec<(&'static str, Vec<Vec<Thing>>)> {
    let (mut groups, mut things) = (Vec::new(), Vec::new());
    let table = if s.app { prefs::app_page(s.page) } else { prefs::page(s.page) };
    if let Some((items, _)) = table {
        of_table(items, &mut groups, &mut things);
    }
    of_live(&prefs::live(s.page, edit, s.app), &mut things);
    if s.page == dialog::INTERFACE_PAGE {
        // the interface page's own: the colours, the touch sizes and the scaling, the layout (the
        // tablet's places, its groups one under another)
        let name = if s.theme == ThemeKind::Dark { "Dark mode" } else { "Light mode" };
        let mut live = vec![
            L::Label(474.0, 235.0, "Interface color:"),
            L::Drop(483.0, 216.0, 150.0, 38.0, name.to_owned(), ChoiceId::Theme),
            L::Label(474.0, 632.5, "Layout:"),
            L::Drop(
                483.0,
                613.5,
                222.0,
                38.0,
                edit.layout.choice.label().to_owned(),
                ChoiceId::Pref(dialog::PREF_LAYOUT),
            ),
        ];
        if let Some(size) = s.size {
            of_table(if s.app { prefs::INTERFACE_TOUCH_APP } else { prefs::INTERFACE_TOUCH }, &mut groups, &mut things);
            let on = edit.layout.touch_sized(s.kind, size);
            let touch = (!s.app || s.kind == LayoutKind::Desktop).then_some(ToggleId::TouchSize);
            live.push(L::Check(255.0, 353.5, on, "Make the interface suit touch input", touch));
            live.push(L::Label(434.0, 408.0, "Interface Scaling:"));
            let what = What::Scaling(on, s.scaling.unwrap_or_default());
            things.push(Thing { x: 444.0, cy: 408.0, what });
        }
        let layout = if s.app { prefs::INTERFACE_LAYOUT_APP } else { prefs::INTERFACE_LAYOUT };
        of_table(layout, &mut groups, &mut things);
        of_live(&live, &mut things);
    }
    lines_of(groups, things)
}

/// The page.
pub(super) fn preferences(f: &mut Form<'_>, s: Shown, edit: &PrefsEdit) {
    let r = f.place(ROW);
    let name = PREFERENCE_PAGES.get(usize::from(s.page)).copied().unwrap_or_default();
    f.list_at(r, name, Some(ChoiceId::PrefsPage));
    for (name, lines) in things_of(s, edit) {
        // a number with no words of its own gives its unit to the heading (measured: "Scale(%)")
        let unit = lines.iter().find_map(|l| match l.as_slice() {
            [Thing { what: What::Number(..), .. }, rest @ ..] => unit_in(rest),
            _ => None,
        });
        f.heading(&with_unit(name, unit));
        // how far a check box stands in from the group's others
        let left = lines.iter().flatten().filter(|t| matches!(t.what, What::Check(..))).map(|t| t.x);
        let left = left.fold(f32::MAX, f32::min);
        for line in &lines {
            row(f, line, left, edit);
        }
    }
}

/// The unit among the things after a number.
fn unit_in(rest: &[Thing]) -> Option<&str> {
    match rest {
        [Thing { what: What::More, .. }, after @ ..] => unit_in(after),
        [Thing { what: What::Words(u), .. }, ..] => Some(u.as_str()),
        _ => None,
    }
}

/// One line of the tablet's page as the phone's rows: each label with its control a row of its own.
fn row(f: &mut Form<'_>, line: &[Thing], left: f32, edit: &PrefsEdit) {
    let mut rest = line;
    // the label last seen, for a second control after it
    let mut named = "";
    while let [t, after @ ..] = rest {
        let here = rest;
        rest = after;
        match &t.what {
            What::Label(words) => {
                named = *words;
                rest = labelled(f, words, after);
            }
            // words ending in a colon name the control after them; else a value's own line
            What::Words(words) => {
                let control = after.first().is_some_and(|a| matches!(a.what, What::Number(..) | What::List(..)));
                if control && words.ends_with(':') {
                    rest = labelled(f, words, after);
                } else if after.first().is_some_and(|a| matches!(a.what, What::Button(..))) {
                    f.lead = px(20.0);
                    f.value_row("", words);
                    f.lead = TIGHT;
                } else {
                    // (measured: a line of its own takes 50 px)
                    f.lead += LONE;
                    f.text_row(words, None);
                    f.y += LONE;
                }
            }
            What::Check(on, words, hit) => match after {
                [Thing { what: What::Number(text, id), .. }, more @ ..] => {
                    let words = with_unit(words, unit_in(more));
                    let r = f.place(NUMBER_ROW);
                    let (w, right) = NUMBER;
                    checked(f, r, r.right() - right - w, *on, &words, *hit);
                    f.number_at(r, "", text, *id, true);
                    rest = after_number(more);
                }
                [Thing { what: What::List(w, text, id), .. }, more @ ..] => {
                    let r = f.place(ROW);
                    let b = R::new(r.right() - w, r.y, *w, r.h);
                    checked(f, r, b.x, *on, words, *hit);
                    f.list_at(b, text, *id);
                    rest = more;
                }
                _ => {
                    let inset = if t.x - left > 20.0 { units(t.x - left) } else { 0.0 };
                    f.check_row(inset, *on, words, *hit);
                }
            },
            What::Radio(on, words) => f.radio_row(*on, words, None),
            What::Note(lines) => f.note(lines),
            What::Button(w, words) => f.button_row(*w, words, None),
            What::Number(text, id) => {
                if *id == Some(FieldId::Pref(dialog::PREF_SCALE)) {
                    scales(f, edit, text, *id);
                } else {
                    f.number_row_of(NUMBER_ROW, &with_unit(named, unit_in(after)), text, *id, true);
                }
                rest = after_number(after);
            }
            What::List(..) | What::Well(..) | What::Slider(_) | What::Scaling(..) => {
                rest = labelled(f, "", here);
            }
            What::More => {}
        }
    }
}

/// What follows a number's ">" and unit.
fn after_number(rest: &[Thing]) -> &[Thing] {
    match rest {
        [Thing { what: What::More | What::Words(_), .. }, after @ ..] => after_number(after),
        _ => rest,
    }
}

/// A check box and its words in the middle of row `r`, up to `right`.
fn checked(f: &mut Form<'_>, r: R, right: f32, on: bool, words: &str, hit: Option<Hit>) {
    let tick = R::new(r.x, r.y + (r.h - TICK) / 2.0, TICK, TICK);
    f.check_at(tick, right - TIGHT, on, words, hit);
    f.y = f.y.max(r.bottom());
}

/// Label `words` and the control after it; what is left of the line.
fn labelled<'t>(f: &mut Form<'_>, words: &str, after: &'t [Thing]) -> &'t [Thing] {
    let Some((t, more)) = after.split_first() else {
        f.text_row(words, None);
        return after;
    };
    match &t.what {
        What::Number(text, id) => {
            let unit = unit_in(more);
            let words = with_unit(words, unit);
            f.number_row_of(NUMBER_ROW, &words, text, *id, more.iter().any(|m| m.what == What::More));
            after_number(more)
        }
        What::List(w, text, id) => {
            f.list_row(words, *w, text, *id, false);
            more
        }
        What::Well(colour, action) => {
            f.well_row(words, *colour, *action);
            more
        }
        What::Words(value) => {
            f.value_row(words, value);
            more
        }
        What::Slider(t) => {
            density(f, words, *t);
            more
        }
        What::Scaling(on, now) => {
            scaling(f, words, *on, *now);
            more
        }
        _ => {
            f.text_row(words, None);
            f.lead = TIGHT;
            after
        }
    }
}

/// The colour density's slider (greyed; measured: a 224 x 23 px track, its knob 10 x 51 px).
fn density(f: &mut Form<'_>, words: &str, t: f32) {
    let r = f.place(ROW);
    let w = px(224.0);
    let track = R::new(r.right() - px(19.0) - w, r.y + (r.h - px(23.0)) / 2.0, w, px(23.0));
    f.label(r.y + r.h / 2.0, track.x - TIGHT, words, false);
    f.boxed(track, false, false);
    let (kw, kh) = (px(10.0), px(51.0));
    let knob = R::new(track.x + t.clamp(0.0, 1.0) * w - kw / 2.0, r.y + (r.h - kh) / 2.0, kw, kh);
    f.out.rimmed(knob, f.lk.greyed_mark, f.lk.greyed, RIM, CORNER, CORNER - RIM);
}

/// Interface Scaling's three buttons (ours; greyed without the touch sizes), the one chosen lit.
fn scaling(f: &mut Form<'_>, words: &str, on: bool, now: Scaling) {
    let r = f.place(ROW);
    let names = [Scaling::Small, Scaling::Default, Scaling::Large];
    let w = f.beside(words, px(3.0 * 150.0)) / 3.0;
    f.label(r.y + r.h / 2.0, r.right() - 3.0 * w - TIGHT, words, on);
    for (k, s) in names.into_iter().enumerate() {
        let b = R::new(r.right() - (3 - k) as f32 * w, r.y, w - RIM, r.h);
        let hit = on.then_some(Hit::Toggle(ToggleId::Scaling(s)));
        f.button_at(b, if on && s == now { "" } else { s.name() }, hit);
        if on && s == now {
            f.out.round(b.inset(RIM), f.lk.chosen, CORNER - RIM);
            let ink = f.th.text;
            f.words(b.inset(RIM), s.name(), ink, Align::Centre);
        }
    }
}

/// The canvas page's scale list (measured: at the page's width, every row of 50 px shown, the page
/// scrolling), the scale typed and its buttons one under another at the right.
fn scales(f: &mut Form<'_>, edit: &PrefsEdit, text: &str, id: Option<FieldId>) {
    let count = edit.prefs.zoom_steps.len();
    let row = px(50.0);
    // (measured: from 21 px under the heading's line, a pixel over and under the rows)
    f.lead = px(21.0);
    let r = f.place(row * count as f32 + 2.0 * RIM);
    f.out.rect(r, f.th.list);
    for (i, z) in edit.scales().enumerate() {
        let b = R::new(r.x, r.y + RIM + i as f32 * row, r.w, row);
        let i = i.min(usize::from(u8::MAX)) as u8;
        if edit.scale_row == Some(i) {
            f.out.rect(R::new(b.x + 2.0 * RIM, b.y + RIM, b.w - 4.0 * RIM, b.h - 2.0 * RIM), f.th.chosen_row);
        }
        let ink = f.th.text;
        let words = R::new(b.x + TIGHT, b.y, (b.w - 2.0 * TIGHT).max(1.0), b.h);
        f.words(words, &crate::prefs::zoom_label(z), ink, Align::Left);
        f.out.hit(b, Hit::Act(Action::PreferencesScale(i)));
    }
    f.lead = TIGHT;
    f.number_row_of(NUMBER_ROW, "", text, id, true);
    // Add and Change need a scale typed, Delete and Change a row chosen, Delete more than one row
    let typed = crate::prefs::parse_percent(&edit.scale_text).is_some();
    let chosen = edit.scale_row.is_some();
    for (n, (name, on)) in
        [("Add", typed), ("Delete", chosen && count > 1), ("Change", typed && chosen), ("Revert", true)]
            .into_iter()
            .enumerate()
    {
        f.lead = STACKED;
        f.button_row(px(257.0), name, on.then_some(Hit::Act(Action::PreferencesScaleButton(n as u8))));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(page: u8) -> Shown {
        Shown {
            theme: ThemeKind::Light,
            kind: LayoutKind::Mobile,
            size: Some(InterfaceSize::Touch),
            scaling: Some(Scaling::Default),
            page,
            app: true,
        }
    }

    /// What a page's lines hold, counted.
    fn count(lines: &[(&'static str, Vec<Vec<Thing>>)], of: impl Fn(&What) -> bool) -> usize {
        lines.iter().flat_map(|g| g.1.iter().flatten()).filter(|t| of(&t.what)).count()
    }

    #[test]
    fn every_thing_of_every_tablet_page_is_on_the_phones() {
        let edit = PrefsEdit::default();
        for page in 0..PREFERENCE_PAGES.len() as u8 {
            let (mut groups, mut things) = (Vec::new(), Vec::new());
            let (items, _) = prefs::app_page(page).expect("a table");
            of_table(items, &mut groups, &mut things);
            of_live(&prefs::live(page, &edit, true), &mut things);
            let (names, all) = (groups.len(), things.len());
            let lines = lines_of(groups, things);
            assert_eq!(lines.len(), names, "page {page}'s groups");
            assert_eq!(count(&lines, |_| true), all, "page {page}: something stands in no group");
            // every note has its words, every label something after it on its line
            for (name, line) in lines.iter().flat_map(|g| g.1.iter().map(move |l| (g.0, l))) {
                for (k, t) in line.iter().enumerate() {
                    match &t.what {
                        What::Note(lines) => assert!(!lines.is_empty(), "page {page}, {name}: a bare note"),
                        What::Label(w) => assert!(k + 1 < line.len(), "page {page}, {name}: {w:?} names nothing"),
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn the_groups_come_in_the_measured_order_and_the_units_go_behind_their_labels() {
        let edit = PrefsEdit::default();
        // measured on the phone: View, Transparent, Scale(%), Angle, Display resolution
        let names: Vec<&str> = things_of(shown(dialog::CANVAS_PAGE), &edit).iter().map(|g| g.0).collect();
        assert_eq!(names, ["View", "Transparency", "Scale", "Angle", "Screen resolution"]);
        assert_eq!(with_unit("Step:", Some("degrees")), "Step(degrees):");
        assert_eq!(with_unit("Scale", Some("%")), "Scale(%)");
        assert_eq!(with_unit("Undo levels:", None), "Undo levels:");
        // the interface page's own controls among its table's
        let lines = things_of(shown(dialog::INTERFACE_PAGE), &edit);
        assert_eq!(count(&lines, |w| matches!(w, What::List(_, _, Some(_)))), 2, "the colour's and the layout's");
        assert_eq!(count(&lines, |w| matches!(w, What::Scaling(true, _))), 1);
    }
}
