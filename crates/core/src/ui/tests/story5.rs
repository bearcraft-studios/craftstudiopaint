//! A work's pages as a strip: the View and reading direction lines, the page manager's columns,
//! what the work's file keeps of them, and Export webtoon's files.

use super::story1::{act, new_work, press, work_name, write_all, written};
use super::*;
use crate::story;
use crate::ui::menus::{self, Item};
use crate::ui::story::{StoryAction, StoryDialog};
use crate::ui::webtoon as strip;

fn line(r: &mut Rig, menu: &str, words: &str) -> Option<Item> {
    fn seek(v: Vec<Item>, words: &str) -> Option<Item> {
        v.into_iter().find_map(|it| if it.label == words { Some(it) } else { seek(it.sub, words) })
    }
    let k = menus::TITLES.iter().position(|t| t.starts_with(menu)).unwrap();
    let info = crate::ui::build::file_info(&r.ui);
    seek(menus::items(k, &r.e, LayoutKind::Desktop, true, &info), words)
}

fn strip_work(r: &mut Rig, pages: &str) {
    let reqs = new_work(r, pages, false);
    write_all(r, &reqs);
    act(r, StoryAction::View(true));
}

fn page(r: &mut Rig, i: u16) -> R {
    r.rect(Hit::Page(i))
}

#[test]
fn view_webtoon_stacks_the_pages_in_columns_the_reading_directions_way_and_the_file_keeps_it() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "12", false);
    write_all(&mut r, &reqs);
    assert_eq!(line(&mut r, "Story", "Webtoon").map(|l| (l.enabled, l.checked)), Some((true, false)));
    assert_eq!(line(&mut r, "Story", "Left-to-right").map(|l| l.enabled), Some(false));
    act(&mut r, StoryAction::View(true));
    let reqs = r.ui.take_requests();
    let out = write_all(&mut r, &reqs);
    assert_eq!(out.len(), 1, "the management file alone");
    let l = story::read_cmc(&out[0].1).unwrap();
    assert!(l.webtoon && !l.wrap_left);
    assert_eq!(line(&mut r, "Story", "Webtoon").map(|l| l.checked), Some(true));
    assert_eq!(line(&mut r, "Story", "Left-to-right").map(|l| (l.enabled, l.checked)), Some((true, true)));
    // one under the other with no gap, then a column to the right
    let all: Vec<R> = (0..12).map(|i| page(&mut r, i)).collect();
    assert!((all[1].y - all[0].bottom()).abs() < 0.01 && all[1].x == all[0].x);
    let turn = (1..12).find(|&i| all[i].x > all[0].x).expect("a second column");
    assert!((all[turn].y - all[0].y).abs() < 0.01 && turn > 2);
    // the other way they run from the right
    act(&mut r, StoryAction::WebtoonWay(true));
    let reqs = r.ui.take_requests();
    let out = write_all(&mut r, &reqs);
    assert!(story::read_cmc(&out[0].1).unwrap().wrap_left);
    let (first, second) = (page(&mut r, 0), page(&mut r, turn as u16));
    assert!(second.x < first.x && first.x > all[0].x);
    // a page dragged stands where it is let go: page 5 before page 2
    press(&mut r, 4);
    let to = page(&mut r, 1);
    r.ui.drop_page(4, (to.x + 2.0, to.y + 2.0));
    let w = &r.ui.story.works[0].work;
    assert_eq!(w.pages[1].file, "page0005.clip");
    // back to page by page: the cells again
    act(&mut r, StoryAction::View(false));
    assert!(page(&mut r, 1).x != page(&mut r, 2).x);
}

#[test]
fn a_story_folder_made_for_a_webtoon_opens_in_its_view() {
    let mut r = Rig::new(LayoutKind::Desktop);
    act(&mut r, StoryAction::Next);
    r.click(Hit::Act(Action::Story(StoryAction::View(true))));
    let Some(Dialog::Story(d)) = &r.ui.dialog else { panic!() };
    assert!(matches!(&**d, StoryDialog::Create(c) if c.webtoon));
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    r.ui.folder_chosen(&mut r.e, "/w", "/w");
    super::story1::nothing_there(&mut r);
    assert!(r.ui.story.works[0].work.webtoon);
}

/// The dialog open over the work, its folder chosen.
fn export(r: &mut Rig) {
    act(r, StoryAction::ExportWebtoon);
    r.ui.act(&mut r.e, &mut r.t, Action::Story(StoryAction::SaveTo));
    assert!(r.ui.take_requests().contains(&UiRequest::ChooseFolder));
    r.ui.folder_chosen(&mut r.e, "/out", "/out");
}

fn set(r: &mut Rig, k: u8, text: &str) {
    assert!(r.find(Hit::Field(FieldId::Adjust(k))).is_some(), "box {k} is live");
    r.ui.dialog.as_mut().unwrap().set_field(FieldId::Adjust(k), text);
}

/// OK, with nothing of that name in the folder: the files written.
fn go(r: &mut Rig) -> Vec<(String, Vec<u8>)> {
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    super::story1::nothing_there(r);
    let reqs = r.ui.take_requests();
    write_all(r, &reqs)
}

fn png_of(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes.to_vec())).read_info().unwrap();
    let mut px = vec![0; d.output_buffer_size().unwrap()];
    let info = d.next_frame(&mut px).unwrap();
    px.truncate(info.buffer_size());
    (info.width, info.height, px)
}

#[test]
fn export_webtoon_writes_one_long_picture_or_divides_it_and_the_pages_follow_each_other() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "3", false);
    write_all(&mut r, &reqs);
    // (the line only in the webtoon view)
    assert!(line(&mut r, "File", "Export webtoon...").is_none());
    act(&mut r, StoryAction::View(true));
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    assert!(line(&mut r, "File", "Export webtoon...").is_some_and(|l| l.enabled));
    // page 2 all red (the page open, not saved: as it stands)
    super::story1::open(&mut r, 1);
    r.e.set_colour(Rgba::from_rgb_hex(0xFF0000));
    r.ui.act(&mut r.e, &mut r.t, Action::Fill);
    let name = work_name(&r);
    export(&mut r);
    r.ui.dialog.as_mut().unwrap().choose(ChoiceId::AdjustList(strip::FORMAT_LIST), 1);
    act(&mut r, StoryAction::WebtoonTick(strip::T_WIDTH));
    set(&mut r, strip::WIDTH, "262");
    // half of 524 x 717: 359 px a page (rounded), three of them
    let out = go(&mut r);
    assert_eq!(out.iter().map(|o| o.0.clone()).collect::<Vec<_>>(), [format!("{name}.png")]);
    let (w, h, px) = png_of(&out[0].1);
    assert_eq!((w, h), (262, 3 * 359));
    let step = px.len() / (w * h) as usize;
    let at = |y: u32| {
        let i = (y * w + 100) as usize * step;
        [px[i], px[i + 1], px[i + 2]]
    };
    assert_eq!([at(350), at(368), at(710), at(728)], [[255; 3], [255, 0, 0], [255, 0, 0], [255; 3]]);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(_))));
    // divided at 400 px: full files, the rest in the last, in a folder of their own
    r.ui.dialog = None;
    export(&mut r);
    r.ui.dialog.as_mut().unwrap().choose(ChoiceId::AdjustList(strip::FORMAT_LIST), 1);
    act(&mut r, StoryAction::WebtoonTick(strip::T_WIDTH));
    set(&mut r, strip::WIDTH, "262");
    act(&mut r, StoryAction::WebtoonTick(strip::T_DIVIDE));
    set(&mut r, strip::HEIGHT, "400");
    let out = go(&mut r);
    let want: Vec<String> = (1..=3).map(|k| format!("{name}_Output/{name}_{k:03}.png")).collect();
    assert_eq!(out.iter().map(|o| o.0.clone()).collect::<Vec<_>>(), want);
    let parts: Vec<(u32, u32, Vec<u8>)> = out.iter().map(|o| png_of(&o.1)).collect();
    assert_eq!(parts.iter().map(|p| p.1).collect::<Vec<_>>(), [400, 400, 277]);
    // together they are the one picture
    let joined: Vec<u8> = parts.iter().flat_map(|p| p.2.clone()).collect();
    assert!(joined == px, "the parts join without a seam");
}

#[test]
fn a_strip_already_there_is_asked_about_and_what_cant_be_made_is_said_over_the_dialog() {
    let mut r = Rig::new(LayoutKind::Desktop);
    strip_work(&mut r, "2");
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    export(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let name = format!("{}.jpg", work_name(&r));
    assert_eq!(r.ui.take_requests(), [UiRequest::ReadInFolder { folder: "/out".into(), name: name.clone() }]);
    r.ui.read_in_folder(&mut r.e, &name, Some(vec![1]));
    assert!(matches!(&r.ui.dialog, Some(Dialog::WorkAsk { .. })));
    assert!(written(&r.ui.take_requests()).is_empty(), "nothing before the answer");
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    let reqs = r.ui.take_requests();
    assert_eq!(written(&reqs), [name]);
    let out = write_all(&mut r, &reqs);
    assert!(out[0].1.starts_with(&[0xFF, 0xD8]));
    // an end page before the start: said, the dialog still there under it
    r.ui.dialog = None;
    export(&mut r);
    act(&mut r, StoryAction::WebtoonTick(strip::T_SOME));
    set(&mut r, strip::START, "2");
    set(&mut r, strip::END, "1");
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if *m == story::webtoon::Cant::Range.words()));
    assert!(r.ui.take_requests().is_empty());
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Story(d)) if matches!(**d, StoryDialog::Webtoon(_))));
}

#[test]
fn a_works_spreads_cant_be_a_strip() {
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "4", true);
    write_all(&mut r, &reqs);
    act(&mut r, StoryAction::View(true));
    let reqs = r.ui.take_requests();
    write_all(&mut r, &reqs);
    export(&mut r);
    r.ui.act(&mut r.e, &mut r.t, Action::DialogOk);
    assert!(matches!(&r.ui.dialog, Some(Dialog::Message(m)) if *m == story::webtoon::Cant::Spreads.words()));
}

#[test]
fn every_two_pages_of_a_strip_have_a_whole_pixels_line_between_them_at_every_zoom() {
    use crate::ui::story::{PAGE_THUMB, PM_LINE, PM_STOPS};
    let mut r = Rig::new(LayoutKind::Desktop);
    strip_work(&mut r, "8");
    let id = r.ui.story.works[0].id;
    let mut seen = 0;
    for d in [1.0, 1.25, 1.5, 2.0] {
        r.ui.set_window(&mut r.e, 1707.0, 1019.0, d, [0.0; 4]);
        for stop in PM_STOPS.map(|v| v / 1.5).into_iter().chain([61.3, 97.7]) {
            (r.ui.story.works[0].zoom, r.ui.story.works[0].fit) = (stop, false);
            let shapes = r.frame().shapes;
            let page = |i: u64| {
                shapes.iter().enumerate().find_map(|(at, s)| match s {
                    Shape::Image { x, y, h, id: pid, .. } if *pid == PAGE_THUMB + (id << 16) + i => {
                        Some((at, *x, *y, y + h))
                    }
                    _ => None,
                })
            };
            for i in 0..7 {
                let (Some((_, x0, _, foot)), Some((after, x, y, _))) = (page(i), page(i + 1)) else { continue };
                if x0 != x {
                    continue;
                }
                // in one column they run on, also where the window has room for no second one
                assert!((y - foot).abs() < 0.01, "page {} at {y} after {foot} at {stop}, {d}", i + 2);
                let lines: Vec<(f32, f32)> = shapes[after..]
                    .iter()
                    .filter_map(|s| match s {
                        Shape::Rect { x: lx, y: ly, h, colour, .. }
                            if *lx == x && (ly - y).abs() <= 0.51 / d && colour & 0xFF_FFFF == PM_LINE =>
                        {
                            Some((ly * d, h * d))
                        }
                        _ => None,
                    })
                    .collect();
                let [(top, tall)] = lines[..] else { panic!("{lines:?} over page {} at {stop}, {d}", i + 2) };
                assert!((top - top.round()).abs() < 1e-2 && (tall - 1.0).abs() < 1e-2, "{top} {tall} at {stop}, {d}");
                seen += 1;
            }
        }
    }
    assert!(seen > 60, "only {seen} joins looked at");
}

#[test]
fn the_webtoons_and_page_numbers_menu_lines_each_have_a_button_of_their_own_picture() {
    use crate::ui::build;
    use crate::ui::hits::Hit;
    use crate::ui::icons::{Icon, ink_box, mask};
    let mut r = Rig::new(LayoutKind::Desktop);
    let reqs = new_work(&mut r, "2", false);
    write_all(&mut r, &reqs);
    let export = Action::Story(StoryAction::ExportWebtoon);
    // named also while its line isn't in the menu
    assert!(line(&mut r, "File", "Export webtoon...").is_none());
    assert_eq!(crate::ui::tips::text(&r.ui, &r.e, Hit::Act(export)).as_deref(), Some("Export webtoon"));
    assert!(!build::command_enabled(&r.ui, &r.e, export));
    act(&mut r, StoryAction::View(true));
    assert!(build::command_enabled(&r.ui, &r.e, export));
    for (menu, words) in [
        ("View", "Story Information(X)"),
        ("Story", "Page-by-page"),
        ("Story", "Webtoon"),
        ("Story", "Right-to-left"),
        ("Story", "Left-to-right"),
        ("File", "Export webtoon..."),
    ] {
        let action = line(&mut r, menu, words).and_then(|l| l.action).expect(words);
        let icon = build::button_key(action).and_then(build::button_icon).expect(words);
        let [x0, y0, x1, y1] = ink_box(icon);
        assert!(x1 - x0 > 8.0 && y1 - y0 > 8.0, "{words}: {x0} {y0} {x1} {y1}");
        assert!(x0 >= 0.5 && y0 >= 0.5 && x1 <= 23.5 && y1 <= 23.5, "{words}: {x0} {y0} {x1} {y1}");
        let own = mask(icon, 48);
        for other in Icon::ALL {
            assert!(other == icon || mask(other, 48) != own, "{words}: the same picture as {other:?}");
        }
    }
}
