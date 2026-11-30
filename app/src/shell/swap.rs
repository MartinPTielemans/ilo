use std::time::Duration;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, Hsla, PathBuilder, Transformation, Window, canvas, div, fill, point,
    prelude::*, px, size, svg,
};

use super::{Folders, Page, cubic_bezier, header::reload_glyph, rows::speaker_glyph};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Swapped {
    Reload(u64),
    Speaker(u64),
    Folder(u64),
    CopyUrl,
    Away(u64),
}

pub(super) const CHECK: &str = "icons/check.svg";
pub(super) const LINK: &str = "icons/link.svg";
pub(super) const UNDO: &str = "icons/undo-2.svg";
pub(super) const NONE: &str = "";
const CHECK_DRAW: f32 = 0.25;
const CHECK_LINE: [(f32, f32); 3] = [(4., 12.), (9., 17.), (20., 6.)];
use crate::tokens::shell::swap::CHECK_BOX;
use crate::tokens::shell::swap::CHECK_STROKE;
use crate::tokens::shell::swap::motion::{COME, LEAVE, SHRUNK, SMALL, SWAP};

struct Swap {
    what: Swapped,
    from: &'static str,
    to: &'static str,
    start: Instant,
}

impl Swap {
    fn elapsed(&self, now: Instant) -> f32 {
        now.saturating_duration_since(self.start).as_secs_f32()
    }
}

#[derive(Default)]
pub(super) struct Swaps(Vec<Swap>);

impl Swaps {
    pub(super) fn start(
        &mut self,
        what: Swapped,
        from: &'static str,
        to: &'static str,
        now: Instant,
    ) {
        if from == to {
            return;
        }
        let mut start = now;
        if let Some(index) = self.0.iter().position(|swap| swap.what == what) {
            let was = self.0.remove(index);
            if (was.from, was.to) == (to, from) {
                let left = 1. - arrived(was.to, was.elapsed(now));
                let back = left * LEAVE;
                start = now
                    .checked_sub(Duration::from_secs_f32(back))
                    .unwrap_or(now);
            }
        }
        self.0.push(Swap {
            what,
            from,
            to,
            start,
        });
    }

    pub(super) fn page_changed(
        &mut self,
        tab: u64,
        selected: u64,
        before: &Page,
        after: &Page,
        now: Instant,
    ) {
        if tab == selected {
            let (from, to) = (reload_glyph(before.loading), reload_glyph(after.loading));
            self.start(Swapped::Reload(tab), from, to, now);
        }
        let speaker = |page: &Page| page.audible || page.muted;
        if speaker(before) && speaker(after) {
            let (from, to) = (speaker_glyph(before.muted), speaker_glyph(after.muted));
            self.start(Swapped::Speaker(tab), from, to, now);
        }
        if !before.url.is_empty() {
            let mark = |page: &Page| {
                if page.away_from_pinned_url {
                    UNDO
                } else {
                    NONE
                }
            };
            self.start(Swapped::Away(tab), mark(before), mark(after), now);
        }
    }

    pub(super) fn folders_changed(
        &mut self,
        before: &Folders,
        after: &Folders,
        eliding: (Vec<u64>, Vec<u64>),
        now: Instant,
    ) {
        for (&folder, &(_, open)) in &after.folders {
            if let Some(&(_, was)) = before.folders.get(&folder) {
                self.start(
                    Swapped::Folder(folder),
                    folder_glyph(was, eliding.0.contains(&folder)),
                    folder_glyph(open, eliding.1.contains(&folder)),
                    now,
                );
            }
        }
    }

    pub(super) fn end(&mut self, what: Swapped) {
        self.0.retain(|swap| swap.what != what);
    }

    pub(super) fn changing(&self, what: Swapped) -> bool {
        self.0.iter().any(|swap| swap.what == what)
    }

    pub(super) fn toward(&self, what: Swapped, path: &'static str, now: Instant) -> Option<f32> {
        let swap = self.0.iter().find(|swap| swap.what == what)?;
        let way = ease(swap.elapsed(now) / lasts(swap.to));
        Some(if swap.to == path { way } else { 1. - way })
    }

    pub(super) fn step(&mut self, window: &mut Window, now: Instant) {
        if self.0.is_empty() {
            return;
        }
        self.0.retain(|swap| swap.elapsed(now) < lasts(swap.to));
        if !self.0.is_empty() {
            window.request_animation_frame();
        }
    }

    pub(super) fn glyph(
        &self,
        what: Swapped,
        path: &'static str,
        side: f32,
        color: Hsla,
        cx: &App,
    ) -> AnyElement {
        let Some(swap) = self
            .0
            .iter()
            .find(|swap| swap.what == what && swap.to == path)
        else {
            return match path {
                NONE => div().flex_none().size(px(side)).into_any_element(),
                _ => svg()
                    .path(path)
                    .size(px(side))
                    .text_color(color)
                    .into_any_element(),
            };
        };
        let elapsed = swap.elapsed(cx.background_executor().now());
        let glyph = |path: &'static str, opacity: f32, scale: f32| {
            if path == NONE {
                return div().into_any_element();
            }
            let scale = crate::motion::scale(scale, cx);
            svg()
                .absolute()
                .size_full()
                .path(path)
                .text_color(color.opacity(opacity))
                .with_transformation(Transformation::scale(size(scale, scale)))
                .into_any_element()
        };
        let coming = match path {
            CHECK => drawing_check(ease(elapsed / CHECK_DRAW), color).into_any_element(),
            _ => {
                let (opacity, scale) = arriving(elapsed);
                glyph(path, opacity, scale)
            }
        };
        let (opacity, scale) = going(elapsed);
        div()
            .relative()
            .flex_none()
            .size(px(side))
            .child(glyph(swap.from, opacity, scale))
            .child(coming)
            .into_any_element()
    }
}

pub(super) fn folder_glyph(open: bool, elided: bool) -> &'static str {
    match (open, elided) {
        (true, _) => "icons/row-folder-open.svg",
        (false, true) => "icons/row-folder-ellipsis.svg",
        (false, false) => "icons/row-folder.svg",
    }
}

fn lasts(to: &'static str) -> f32 {
    match to {
        CHECK => CHECK_DRAW,
        _ => SWAP,
    }
}

fn leaving(elapsed: f32) -> f32 {
    (elapsed / LEAVE).clamp(0., 1.)
}

fn coming(elapsed: f32) -> f32 {
    (elapsed / COME).clamp(0., 1.)
}

fn grown(elapsed: f32) -> f32 {
    (elapsed / SWAP).clamp(0., 1.)
}

pub(crate) fn going(elapsed: f32) -> (f32, f32) {
    let gone = leaving(elapsed);
    (1. - gone, 1. - (1. - SHRUNK) * gone)
}

pub(crate) fn arriving(elapsed: f32) -> (f32, f32) {
    (coming(elapsed), SMALL + (1. - SMALL) * grown(elapsed))
}

fn arrived(to: &'static str, elapsed: f32) -> f32 {
    match to {
        CHECK => ease(elapsed / CHECK_DRAW),
        _ => coming(elapsed),
    }
}

fn ease(t: f32) -> f32 {
    match t {
        ..=0. => 0.,
        1.0.. => 1.,
        _ => cubic_bezier(0.42, 0., 0.58, 1., t),
    }
}

fn check_line(way: f32) -> Vec<(f32, f32)> {
    let length = |(ax, ay): (f32, f32), (bx, by): (f32, f32)| (bx - ax).hypot(by - ay);
    let total: f32 = CHECK_LINE
        .windows(2)
        .map(|pair| length(pair[0], pair[1]))
        .sum();
    let mut left = way.clamp(0., 1.) * total;
    let mut line = vec![CHECK_LINE[0]];
    for pair in CHECK_LINE.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let part = length(a, b);
        if left >= part {
            line.push(b);
            left -= part;
            continue;
        }
        if left > 0. {
            let t = left / part;
            line.push((a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t));
        }
        break;
    }
    line
}

pub(crate) fn drawing_check(way: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let line = check_line(way);
            if line.len() < 2 {
                return;
            }
            let scale = f32::from(bounds.size.width) / CHECK_BOX;
            let at = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
            let width = px(CHECK_STROKE * scale);
            for pair in line.windows(2) {
                let mut path = PathBuilder::stroke(width);
                path.move_to(at(pair[0]));
                path.line_to(at(pair[1]));
                if let Ok(path) = path.build() {
                    window.paint_path(path, color);
                }
            }
            for &each in &line {
                let dot = Bounds::centered_at(at(each), size(width, width));
                window.paint_quad(fill(dot, color).corner_radii(width / 2.));
            }
        },
    )
    .absolute()
    .size_full()
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{
        COME, LEAVE, Page, SHRUNK, SMALL, SWAP, Swapped, Swaps, UNDO, arriving, check_line, coming,
        going, grown, leaving,
    };

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn the_check_draws_from_its_left_end_down_then_up() {
        assert_eq!(check_line(0.), vec![(4., 12.)]);
        let down = check_line(5. / 32.);
        assert_eq!(down.len(), 2);
        assert!(
            near(down[1], (6.5, 14.5)),
            "half way down it's at {:?}",
            down[1]
        );
        let point = check_line(5. / 16.);
        assert!(near(*point.last().unwrap(), (9., 17.)), "{point:?}");
        let up = check_line(5. / 16. + 11. / 32.);
        assert_eq!(up.len(), 3);
        assert!(near(up[2], (14.5, 11.5)), "half way up it's at {:?}", up[2]);
        assert_eq!(check_line(1.), vec![(4., 12.), (9., 17.), (20., 6.)]);
        assert_eq!(check_line(2.), check_line(1.));
    }

    #[test]
    fn the_old_glyph_leaves_as_the_new_one_comes() {
        assert_eq!((leaving(0.), coming(0.), grown(0.)), (0., 0., 0.));
        let early = SWAP / 8.;
        assert!(leaving(early) > 0. && coming(early) > 0. && grown(early) > 0.);
        assert_eq!(coming(COME), 1.);
        assert!(leaving(COME) < 1. && grown(COME) < 1.);
        assert_eq!((leaving(LEAVE), grown(SWAP)), (1., 1.));
    }

    #[test]
    fn a_change_goes_from_whole_to_shrunk_and_from_small_to_whole() {
        assert_eq!(going(0.), (1., 1.));
        assert_eq!(going(LEAVE), (0., SHRUNK));
        assert_eq!(arriving(0.), (0., SMALL));
        assert_eq!(arriving(SWAP), (1., 1.));
        let (old, old_scale) = going(COME);
        let (new, new_scale) = arriving(COME);
        assert!(0. < old && old < 1. && SHRUNK < old_scale && old_scale < 1.);
        assert!(new == 1. && SMALL < new_scale && new_scale < 1.);
    }

    #[test]
    fn only_a_change_on_the_tab_shown_moves_its_reload() {
        let now = Instant::now();
        let idle = Page::default();
        let loading = Page {
            loading: true,
            ..Page::default()
        };
        let mut swaps = Swaps::default();
        swaps.page_changed(2, 1, &idle, &loading, now);
        assert!(!swaps.changing(Swapped::Reload(2)));
        swaps.page_changed(1, 1, &idle, &loading, now);
        assert!(swaps.changing(Swapped::Reload(1)));
        assert!(!swaps.changing(Swapped::Reload(2)));
        swaps.page_changed(1, 1, &loading, &loading, now);
        assert!(
            swaps.changing(Swapped::Reload(1)),
            "a report that changes nothing keeps it"
        );

        let audible = Page {
            audible: true,
            ..Page::default()
        };
        let muted = Page {
            audible: true,
            muted: true,
            ..Page::default()
        };
        swaps.page_changed(3, 1, &idle, &muted, now);
        assert!(
            !swaps.changing(Swapped::Speaker(3)),
            "a speaker that just came shows at once"
        );
        swaps.page_changed(3, 1, &audible, &muted, now);
        assert!(swaps.changing(Swapped::Speaker(3)));
    }

    #[test]
    fn a_return_mark_comes_and_goes_but_shows_at_once_on_a_new_row() {
        let now = Instant::now();
        let home = Page {
            url: "https://example.com/".into(),
            ..Page::default()
        };
        let away = Page {
            url: "https://example.com/notes".into(),
            away_from_pinned_url: true,
            ..Page::default()
        };
        let mut swaps = Swaps::default();
        swaps.page_changed(4, 1, &Page::default(), &away, now);
        assert!(
            !swaps.changing(Swapped::Away(4)),
            "a new row's mark shows at once"
        );
        swaps.page_changed(4, 1, &home, &away, now);
        assert!(
            swaps
                .toward(Swapped::Away(4), UNDO, now)
                .is_some_and(|way| way < 0.5)
        );
        swaps.page_changed(5, 1, &away, &home, now);
        assert!(
            swaps
                .toward(Swapped::Away(5), UNDO, now)
                .is_some_and(|way| way > 0.5),
            "going, it starts whole"
        );
    }

    #[test]
    fn a_change_undone_goes_back_from_where_it_is() {
        let start = Instant::now();
        let mut swaps = Swaps::default();
        swaps.start(Swapped::CopyUrl, "a", "b", start);
        let back = start + Duration::from_secs_f32(COME / 2.);
        let came = coming(COME / 2.);
        swaps.start(Swapped::CopyUrl, "b", "a", back);
        let swap = &swaps.0[0];
        assert_eq!((swap.from, swap.to), ("b", "a"));
        let gone = leaving(swap.elapsed(back));
        assert!(
            (1. - gone - came).abs() < 1e-3,
            "it came {came} and is {} there",
            1. - gone
        );
    }
}
