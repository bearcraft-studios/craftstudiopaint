//! About › Licenses: the project's notice and every third-party licence the app carries
//! (`crate::licences`), in full, in a scrolling page of our own.

use super::Ui;
use super::draw::{Align, Out, R};
use super::hits::{Action, Hit, ScrollId};
use super::icons::Icon;
use super::layout::TEXT;
use super::theme::Theme;

/// The dialog's size, interface units (ours: wide enough for a licence's lines as written).
pub const SIZE: (f32, f32) = (560.0, 440.0);

/// A line of the page, units.
pub const LINE: f32 = 16.0;

/// Where the page's text stands in the dialog at `r`: inside its frame, title, margins and OK.
fn page_of(r: R) -> (R, R) {
    let (_, body) = r.split_top(24.0);
    let (foot, page) = body.inset(14.0).split_bottom(34.0);
    (page, foot)
}

/// How wide the page's lines may be in the dialog at `r`, units.
fn line_width(view: R) -> f32 {
    view.w - 30.0
}

/// The page's lines in the dialog at `r`.
pub fn lines_in(r: R) -> Vec<String> {
    lines(line_width(page_of(r).0.inset(1.0)))
}

/// The page's paragraphs wrapped to `width` units, a line each (an empty one a gap).
pub fn lines(width: f32) -> Vec<String> {
    let mut out = Vec::new();
    for p in crate::licences::paragraphs() {
        if p.trim().is_empty() {
            out.push(String::new());
            continue;
        }
        let mut now = String::new();
        for word in p.split_whitespace() {
            let next = if now.is_empty() { word.to_owned() } else { format!("{now} {word}") };
            if super::build::text_width(&next, TEXT) > width && !now.is_empty() {
                out.push(std::mem::replace(&mut now, word.to_owned()));
            } else {
                now = next;
            }
        }
        out.push(now);
    }
    out
}

/// The page in `r`: its frame and title, the text scrolling (with `ui`), OK under it.
pub fn draw(out: &mut Out, r: R, th: &Theme, ui: Option<&mut Ui>) {
    out.hit(r, Hit::Block);
    out.rect_a(R::new(r.x + 3.0, r.y + 3.0, r.w, r.h), 0x5000_0000, 2.0);
    out.rect(r, th.bar);
    out.outline(r, th.menu_rim, 1.0, 0.0);
    let (title, _) = r.split_top(24.0);
    out.rect(title, th.header);
    out.system_words(title, "Licenses", TEXT, th.text_dim, Align::Centre);
    let close = R::new(title.right() - 24.0, title.y, 24.0, 24.0);
    out.icon(close, Icon::Close, 12.0, th.icon);
    out.hit(close, Hit::Act(Action::DialogCancel));
    let (page, foot) = page_of(r);
    out.rect(page, th.list);
    out.outline(page, th.splitter, 1.0, 0.0);
    let view = page.inset(1.0);
    let width = line_width(view);
    let text = lines_in(r);
    let content = text.len() as f32 * LINE + 12.0;
    let offset = match ui {
        Some(ui) => super::palettes::scroll_list(out, ui, ScrollId::Licences, view, content, th),
        None => 0.0,
    };
    out.clip(view);
    for (n, line) in text.iter().enumerate() {
        let y = view.y + 6.0 + n as f32 * LINE - offset;
        if line.is_empty() || y + LINE < view.y || y > view.bottom() {
            continue;
        }
        out.text(R::new(view.x + 10.0, y, width, LINE), line.clone(), TEXT, th.text, Align::Left);
    }
    out.unclip();
    let ok = R::new(foot.right() - 88.0, foot.bottom() - 26.0, 88.0, 26.0);
    out.round(ok, th.chosen, 2.0);
    out.text(ok, "OK", TEXT, th.text, Align::Centre);
    out.hit(ok, Hit::Act(Action::DialogOk));
}
