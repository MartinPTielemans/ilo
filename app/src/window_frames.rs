#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    pub fn is_empty(&self) -> bool {
        let finite = [self.x, self.y, self.width, self.height]
            .iter()
            .all(|each| each.is_finite());
        !finite || !(self.width > 0. && self.height > 0.)
    }

    fn holds(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    fn overlap(&self, other: &Frame) -> f64 {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        width.max(0.) * height.max(0.)
    }
}

pub fn place(saved: Frame, screens: &[Frame]) -> Option<Frame> {
    if saved.is_empty() {
        return None;
    }
    match screen_of(saved, screens) {
        Some(screen) => Some(inside(saved, screen)),
        None => Some(saved),
    }
}

fn screen_of<'a>(frame: Frame, screens: &'a [Frame]) -> Option<&'a Frame> {
    let screens = screens.iter().filter(|screen| !screen.is_empty());
    let first = screens.clone().next();
    screens
        .map(|screen| (screen, frame.overlap(screen)))
        .filter(|&(_, overlap)| overlap > 0.)
        .fold(None, |best: Option<(&Frame, f64)>, each| match best {
            Some(best) if best.1 >= each.1 => Some(best),
            _ => Some(each),
        })
        .map(|(screen, _)| screen)
        .or(first)
}

fn inside(frame: Frame, screen: &Frame) -> Frame {
    let width = frame.width.min(screen.width);
    let height = frame.height.min(screen.height);
    Frame {
        x: frame.x.min(screen.x + screen.width - width).max(screen.x),
        y: frame.y.min(screen.y + screen.height - height).max(screen.y),
        width,
        height,
    }
}

pub fn over(opener: Frame, size: (f64, f64), screens: &[Frame]) -> Frame {
    let (width, height) = size;
    let (x, y) = whole_point((
        opener.x + (opener.width - width) / 2.,
        opener.y + (opener.height - height) / 2.,
    ));
    let centred = Frame {
        x,
        y,
        width,
        height,
    };
    screen_of(opener, screens).map_or(centred, |screen| inside(centred, screen))
}

pub fn whole_point((x, y): (f64, f64)) -> (f64, f64) {
    (x.round(), y.round())
}

pub fn raised(centered: Frame, screens: &[Frame]) -> Frame {
    let (x, y) = (
        centered.x + centered.width / 2.,
        centered.y + centered.height / 2.,
    );
    let Some(screen) = screens.iter().find(|screen| screen.holds(x, y)) else {
        return centered;
    };
    if (screen.x + screen.width / 2. - x).abs() > 1. {
        return centered;
    }
    let room = (screen.height - centered.height).max(0.);
    let (x, y) = whole_point((centered.x, screen.y + room * 0.4));
    Frame { x, y, ..centered }
}

pub fn on_screen_of(pointer: (f64, f64), size: (f64, f64), screens: &[Frame]) -> Option<Frame> {
    let screen = screens
        .iter()
        .find(|screen| screen.holds(pointer.0, pointer.1))?;
    let (width, height) = size;
    let x = screen.x + (screen.width - width) / 2.;
    let y = screen.y + (screen.height - height) / 2.;
    Some(raised(
        Frame {
            x,
            y,
            width,
            height,
        },
        screens,
    ))
}

pub fn popup(
    opener: Frame,
    content: (f64, f64),
    asked: Option<(f64, f64)>,
    screens: &[Frame],
) -> Frame {
    use crate::tokens::shell::{CARD_INSET, LITTLE_BAR};
    let (bar, inset) = (f64::from(LITTLE_BAR), f64::from(CARD_INSET));
    let side = |asked: f64, opener: f64| match asked > 0. {
        true => asked.max(MINIMUM),
        false => opener,
    };
    let width = side(content.0, opener.width - 2. * inset) + 2. * inset;
    let height = side(content.1, opener.height - bar - inset) + bar + inset;
    let (x, y) = match asked {
        Some((x, y)) => (x - inset, y - bar),
        None => (
            opener.x + (opener.width - width) / 2.,
            opener.y + POPUP_DROP,
        ),
    };
    let (x, y) = whole_point((x, y));
    let frame = Frame {
        x,
        y,
        width,
        height,
    };
    place(frame, screens).unwrap_or(frame)
}

const MINIMUM: f64 = 100.;
const POPUP_DROP: f64 = 10.;

pub fn saved_at(first: bool, regular: bool, saved: Option<usize>) -> Option<usize> {
    match (regular, saved) {
        (false, _) => None,
        (true, Some(index)) => Some(index),
        (true, None) => first.then_some(0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_window_a_launch_brings_back_is_the_one_saved_at_its_place() {
        assert_eq!(saved_at(true, true, None), Some(0));
        assert_eq!(saved_at(false, true, Some(1)), Some(1));
        assert_eq!(saved_at(false, true, Some(3)), Some(3));
        assert_eq!(saved_at(false, true, None), None);
        assert_eq!(saved_at(true, false, None), None);
        assert_eq!(saved_at(false, false, Some(1)), None);
    }

    fn frame(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    const LAPTOP: Frame = Frame {
        x: 0.,
        y: 25.,
        width: 1512.,
        height: 957.,
    };
    const DISPLAY: Frame = Frame {
        x: 1512.,
        y: 25.,
        width: 2560.,
        height: 1415.,
    };

    #[test]
    fn a_sign_in_window_opens_centred_over_its_window_on_its_screen() {
        let screens = [LAPTOP, DISPLAY];
        let size = (520., 790.);
        let opener = frame(2000., 200., 1281., 1000.);
        assert_eq!(over(opener, size, &screens), frame(2381., 305., 520., 790.));
        let opener = frame(1312., 100., 200., 300.);
        assert_eq!(over(opener, size, &screens), frame(992., 25., 520., 790.));
        let opener = frame(1600., 1200., 900., 200.);
        let placed = over(opener, size, &screens);
        assert_eq!(placed.y + placed.height, DISPLAY.y + DISPLAY.height);
        assert_eq!(placed.x, 1790.);
        let short = frame(0., 25., 1280., 695.);
        let placed = over(frame(0., 25., 1280., 695.), size, &[short]);
        assert_eq!(placed, frame(380., 25., 520., 695.));
        assert_eq!(
            over(frame(0., 0., 1000., 600.), size, &[]),
            frame(240., -95., 520., 790.)
        );
    }

    #[test]
    fn a_frame_on_its_screen_stays_where_it_was() {
        let saved = frame(1700., 100., 1400., 900.);
        assert_eq!(place(saved, &[LAPTOP, DISPLAY]), Some(saved));
        let saved = frame(40., 60., 1000., 700.);
        assert_eq!(place(saved, &[LAPTOP, DISPLAY]), Some(saved));
    }

    #[test]
    fn a_frame_whose_display_is_gone_moves_onto_the_main_screen_and_fits_it() {
        let saved = frame(1700., 100., 1400., 1200.);
        assert_eq!(place(saved, &[LAPTOP]), Some(frame(112., 25., 1400., 957.)));
    }

    #[test]
    fn a_frame_bigger_than_its_screen_now_shrinks_to_it() {
        let saved = frame(1600., 30., 3000., 1600.);
        assert_eq!(place(saved, &[LAPTOP, DISPLAY]), Some(DISPLAY));
    }

    #[test]
    fn a_frame_hanging_off_its_screen_comes_back_on_it() {
        let saved = frame(3000., 1000., 1200., 800.);
        assert_eq!(
            place(saved, &[LAPTOP, DISPLAY]),
            Some(frame(2872., 640., 1200., 800.))
        );
        let saved = frame(100., -400., 800., 600.);
        assert_eq!(
            place(saved, &[LAPTOP, DISPLAY]),
            Some(frame(100., 25., 800., 600.))
        );
    }

    #[test]
    fn a_frame_across_two_screens_goes_to_the_one_with_more_of_it() {
        let saved = frame(1312., 100., 1000., 600.);
        assert_eq!(
            place(saved, &[LAPTOP, DISPLAY]),
            Some(frame(1512., 100., 1000., 600.))
        );
        let saved = frame(812., 100., 1000., 600.);
        assert_eq!(
            place(saved, &[LAPTOP, DISPLAY]),
            Some(frame(512., 100., 1000., 600.))
        );
    }

    #[test]
    fn a_maximized_frame_past_its_work_area_fills_its_screen() {
        const PRIMARY: Frame = Frame {
            x: 0.,
            y: 0.,
            width: 1920.,
            height: 1168.,
        };
        const LEFT: Frame = Frame {
            x: -2560.,
            y: 0.,
            width: 2560.,
            height: 1408.,
        };
        let maximized = frame(-3848. / 1.5, -8. / 1.5, 3856. / 1.5, 2128. / 1.5);
        assert_eq!(place(maximized, &[PRIMARY, LEFT]), Some(LEFT));
        assert_eq!(place(maximized, &[PRIMARY]), Some(PRIMARY));
    }

    #[test]
    fn a_frame_saved_empty_is_the_apps_to_place() {
        assert_eq!(place(frame(0., 0., 0., 0.), &[LAPTOP]), None);
        assert_eq!(place(frame(0., 0., 0., 0.), &[]), None);
    }

    #[test]
    fn little_ilo_opens_on_the_pointers_screen() {
        let on_display = on_screen_of((3000., 700.), (900., 640.), &[LAPTOP, DISPLAY]);
        assert_eq!(on_display, Some(frame(2342., 25. + 775. * 0.4, 900., 640.)));
        let on_laptop = on_screen_of((10., 900.), (900., 640.), &[LAPTOP, DISPLAY]);
        assert_eq!(on_laptop, Some(frame(306., 152., 900., 640.)));
        assert_eq!(
            on_screen_of((-50., 700.), (900., 640.), &[LAPTOP, DISPLAY]),
            None
        );
        assert_eq!(on_screen_of((10., 900.), (900., 640.), &[]), None);
    }

    #[test]
    fn with_no_screens_a_frame_stays_as_saved() {
        let saved = frame(10., 10., 800., 600.);
        assert_eq!(place(saved, &[]), Some(saved));
    }

    #[test]
    fn a_little_window_opens_a_little_above_the_middle() {
        let centered = frame(306., 183.5, 900., 640.);
        assert_eq!(
            raised(centered, &[LAPTOP, DISPLAY]),
            frame(306., 152., 900., 640.)
        );
        let centered = frame(2342., 412.5, 900., 640.);
        assert_eq!(raised(centered, &[LAPTOP, DISPLAY]).y, 25. + 775. * 0.4);
        assert_eq!(raised(centered, &[]), centered);
        let placed = frame(0., 0., 900., 640.);
        assert_eq!(raised(placed, &[LAPTOP, DISPLAY]), placed);
    }

    #[test]
    fn a_centred_window_opens_at_whole_points() {
        assert_eq!(whole_point((320., 116.5)), (320., 117.));
        assert_eq!(whole_point((319.6, 85.25)), (320., 85.));
        assert_eq!(whole_point((-1280.5, 0.)), (-1281., 0.));
        assert_eq!(whole_point((0., 0.)), (0., 0.));
    }

    #[test]
    fn a_little_window_opens_at_whole_points() {
        const SMALL: Frame = Frame {
            x: 0.,
            y: 31.,
            width: 1023.,
            height: 674.,
        };
        let opened = on_screen_of((500., 300.), (900., 640.), &[SMALL]);
        assert_eq!(opened, Some(frame(62., 45., 900., 640.)));
    }

    #[test]
    fn a_popup_gets_its_pages_size_over_its_opener() {
        use crate::tokens::shell::{CARD_INSET, LITTLE_BAR};
        let (bar, inset) = (f64::from(LITTLE_BAR), f64::from(CARD_INSET));
        let opener = frame(300., 200., 900., 640.);
        let screens = [LAPTOP];
        let asked = popup(opener, (500., 600.), None, &screens);
        assert_eq!(
            (asked.width, asked.height),
            (500. + 2. * inset, 600. + bar + inset)
        );
        assert_eq!(asked.x + asked.width / 2., opener.x + opener.width / 2.);
        assert_eq!(asked.y, opener.y + 10.);

        let placed = popup(opener, (500., 600.), Some((100., 150.)), &screens);
        assert_eq!((placed.x, placed.y), (100. - inset, 150. - bar));

        let unasked = popup(opener, (0., 0.), None, &screens);
        assert_eq!(
            (unasked.width, unasked.height),
            (opener.width, opener.height)
        );
        let tiny = popup(opener, (20., 20.), None, &screens);
        assert_eq!(tiny.width, 100. + 2. * inset);

        let off = popup(opener, (500., 600.), Some((5000., -400.)), &screens);
        assert!(
            off.x + off.width <= LAPTOP.x + LAPTOP.width && off.y >= LAPTOP.y,
            "{off:?}"
        );
    }

    fn layout() -> impl Strategy<Value = Vec<Frame>> {
        let screen = (-6000i32..6000, -3000i32..3000, 1i32..5000, 1i32..3000)
            .prop_map(|(x, y, w, h)| frame(x.into(), y.into(), w.into(), h.into()));
        prop::collection::vec(screen, 1..4)
    }

    fn any_frame() -> impl Strategy<Value = Frame> {
        let number = prop_oneof![
            4 => -1e5..1e5f64,
            1 => any::<f64>(),
            1 => prop::sample::select(&[0., -0., -1., f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN_POSITIVE, 1e300][..]),
        ];
        (number.clone(), number.clone(), number.clone(), number)
            .prop_map(|(x, y, width, height)| frame(x, y, width, height))
    }

    fn within(placed: &Frame, screens: &[Frame]) -> bool {
        const ROUNDING: f64 = 1e-6;
        screens.iter().any(|screen| {
            placed.x >= screen.x
                && placed.y >= screen.y
                && placed.x + placed.width <= screen.x + screen.width + ROUNDING
                && placed.y + placed.height <= screen.y + screen.height + ROUNDING
        })
    }

    use proptest::prelude::*;

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        #[test]
        fn no_numbers_at_all_make_placing_panic(
            saved in any_frame(),
            screens in prop::collection::vec(any_frame(), 0..4),
            size in (any::<f64>(), any::<f64>()),
            pointer in (any::<f64>(), any::<f64>()),
            asked in prop::option::of((any::<f64>(), any::<f64>())),
        ) {
            if let Some(placed) = place(saved, &screens) {
                prop_assert!(!placed.is_empty(), "{placed:?} from {saved:?} on {screens:?}");
            }
            let _ = over(saved, size, &screens);
            let _ = raised(saved, &screens);
            let _ = on_screen_of(pointer, size, &screens);
            let _ = popup(saved, size, asked, &screens);
        }

        #[test]
        fn a_placed_frame_is_whole_and_on_a_screen(
            saved in (-20_000i32..20_000, -20_000i32..20_000, 1i32..9000, 1i32..9000),
            screens in layout(),
            broken in prop::collection::vec(any_frame().prop_filter("a broken screen", Frame::is_empty), 0..3),
        ) {
            let saved = frame(saved.0.into(), saved.1.into(), saved.2.into(), saved.3.into());
            let all: Vec<Frame> = broken.iter().copied().chain(screens.iter().copied()).collect();
            let usable: Vec<Frame> = all.iter().copied().filter(|each| !each.is_empty()).collect();
            let placed = place(saved, &all).expect("a whole frame is placed");
            prop_assert!(!placed.is_empty());
            prop_assert!(placed.width <= saved.width && placed.height <= saved.height);
            prop_assert!(within(&placed, &usable), "{placed:?} on {usable:?}");
            if within(&saved, &usable) {
                prop_assert_eq!(placed, saved);
            }
            prop_assert_eq!(place(placed, &all), Some(placed));
        }

        #[test]
        fn an_opened_window_is_on_its_openers_screen(
            opener in (-8000i32..8000, -4000i32..4000, 1i32..4000, 1i32..3000),
            size in (1i32..3000, 1i32..3000),
            screens in layout(),
        ) {
            let opener = frame(opener.0.into(), opener.1.into(), opener.2.into(), opener.3.into());
            let size = (f64::from(size.0), f64::from(size.1));
            let opened = over(opener, size, &screens);
            prop_assert!(!opened.is_empty());
            prop_assert!(within(&opened, &screens), "{opened:?} on {screens:?}");
            prop_assert_eq!(whole_point((opened.x, opened.y)), (opened.x, opened.y));
        }

        #[test]
        fn a_popup_has_room_and_stays_on_a_screen(
            opener in (-8000i32..8000, -4000i32..4000, 300i32..4000, 300i32..3000),
            content in (-50i32..4000, -50i32..4000),
            asked in prop::option::of((-20_000i32..20_000, -20_000i32..20_000)),
            screens in layout(),
        ) {
            let opener = frame(opener.0.into(), opener.1.into(), opener.2.into(), opener.3.into());
            let content = (f64::from(content.0), f64::from(content.1));
            let asked = asked.map(|(x, y)| (f64::from(x), f64::from(y)));
            let popped = popup(opener, content, asked, &screens);
            prop_assert!(!popped.is_empty());
            prop_assert!(within(&popped, &screens), "{popped:?} on {screens:?}");
        }

        #[test]
        fn a_little_window_opens_on_the_pointers_screen(
            pointer in (-8000i32..8000, -4000i32..4000),
            size in (1i32..3000, 1i32..3000),
            screens in layout(),
        ) {
            let pointer = (f64::from(pointer.0), f64::from(pointer.1));
            let size = (f64::from(size.0), f64::from(size.1));
            let pointed = screens.iter().find(|screen| screen.holds(pointer.0, pointer.1));
            let opened = on_screen_of(pointer, size, &screens);
            prop_assert_eq!(opened.is_some(), pointed.is_some());
            if let (Some(opened), Some(screen)) = (opened, pointed) {
                prop_assert_eq!((opened.width, opened.height), size);
                if size.0 <= screen.width && size.1 <= screen.height {
                    prop_assert!(opened.y >= screen.y && opened.y + opened.height <= screen.y + screen.height + 1.);
                }
            }
        }
    }
}
