#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Life {
    Hidden = 0,
    Placed = 1,
    Shown = 2,
    Key = 3,
    Hiding = 4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Event {
    Show {
        keyboard: bool,
        minimized: bool,
        later: bool,
    },
    Hide {
        fade: bool,
    },
    Faded,
    Pressed,
    ClickedOutside,
    ScaleChanged,
    DeviceLost,
    Minimized,
    Restored,
    Activated,
    Deactivated,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Actions(pub u16);

impl Actions {
    pub const NONE: Self = Self(0);
    pub const TAKE_POINTER: Self = Self(1 << 0);
    pub const PLACE: Self = Self(1 << 1);
    pub const TELL_SCALE: Self = Self(1 << 2);
    pub const ON_SCREEN: Self = Self(1 << 3);
    pub const TAKE_KEYBOARD: Self = Self(1 << 4);
    pub const LET_GO: Self = Self(1 << 5);
    pub const OFF_SCREEN: Self = Self(1 << 6);
    pub const GIVE_BACK: Self = Self(1 << 7);
    pub const KEEP_OFF: Self = Self(1 << 8);
    pub const DRAW: Self = Self(1 << 9);
    pub const DISMISS: Self = Self(1 << 10);

    pub fn has(self, action: Self) -> bool {
        self.0 & action.0 == action.0 && action.0 != 0
    }
}

impl std::ops::BitOr for Actions {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

pub fn step(life: Life, event: Event) -> (Life, Actions) {
    use Actions as A;
    use Event::*;
    use Life::*;
    let on_screen = matches!(life, Shown | Key | Hiding);
    match (life, event) {
        (
            Placed,
            Show {
                minimized: true, ..
            },
        ) => (Placed, A::NONE),
        (
            Hidden | Shown | Key | Hiding,
            Show {
                minimized: true, ..
            },
        ) => (
            Hidden,
            A::LET_GO | A::GIVE_BACK | A::OFF_SCREEN | A::DISMISS,
        ),
        (Hidden | Placed, Show { later: true, .. }) => (Placed, A::NONE),
        (Shown | Key | Hiding, Show { later: true, .. }) => (life, A::NONE),
        (Key, Show { .. }) => (Key, A::PLACE | A::TELL_SCALE),
        (_, Show { keyboard: true, .. }) => (
            Key,
            A::TAKE_POINTER | A::PLACE | A::TELL_SCALE | A::ON_SCREEN | A::TAKE_KEYBOARD,
        ),
        (
            _,
            Show {
                keyboard: false, ..
            },
        ) => (Shown, A::PLACE | A::TELL_SCALE | A::ON_SCREEN),

        (Hidden | Placed, Hide { .. }) => (Hidden, A::NONE),
        (Hiding, Hide { fade: true }) => (Hiding, A::NONE),
        (Shown | Key, Hide { fade: true }) => (Hiding, A::LET_GO | A::GIVE_BACK),
        (Shown | Key | Hiding, Hide { fade: false }) | (Hiding, Faded) => {
            (Hidden, A::LET_GO | A::GIVE_BACK | A::OFF_SCREEN)
        }
        (_, Faded) => (life, A::NONE),

        (_, Pressed) => (life, A::NONE),
        (Shown | Key, ClickedOutside) => (life, A::DISMISS),
        (_, ClickedOutside) => (life, A::NONE),

        (_, ScaleChanged) if on_screen => (life, A::TELL_SCALE),
        (_, ScaleChanged) => (life, A::NONE),
        (_, DeviceLost) if on_screen => (life, A::DRAW),
        (_, DeviceLost) => (life, A::NONE),

        (Shown | Key, Minimized) => (Placed, A::LET_GO),
        (Hiding, Minimized) => (Hidden, A::LET_GO),
        (_, Minimized) => (life, A::NONE),
        (Placed, Restored) => (Shown, A::TELL_SCALE),
        (Hidden, Restored) => (Hidden, A::KEEP_OFF),
        (_, Restored) => (life, A::NONE),

        (Shown, Activated) => (Key, A::TAKE_POINTER),
        (Key, Activated) => (Key, A::NONE),
        (Hidden | Placed | Hiding, Activated) => (life, A::GIVE_BACK),
        (Key, Deactivated) => (Shown, A::NONE),
        (_, Deactivated) => (life, A::NONE),
    }
}

pub const KEYBOARD: u8 = 1 << 0;
pub const MINIMIZED: u8 = 1 << 1;
pub const LATER: u8 = 1 << 2;

#[unsafe(no_mangle)]
pub extern "C" fn browser_overlay_step(life: u8, event: u8, flags: u8) -> u32 {
    let life = match life {
        1 => Life::Placed,
        2 => Life::Shown,
        3 => Life::Key,
        4 => Life::Hiding,
        _ => Life::Hidden,
    };
    let event = match event {
        0 => Event::Show {
            keyboard: flags & KEYBOARD != 0,
            minimized: flags & MINIMIZED != 0,
            later: flags & LATER != 0,
        },
        1 => Event::Hide {
            fade: flags & LATER != 0,
        },
        2 => Event::Faded,
        3 => Event::Pressed,
        4 => Event::ClickedOutside,
        5 => Event::ScaleChanged,
        6 => Event::DeviceLost,
        7 => Event::Minimized,
        8 => Event::Restored,
        9 => Event::Activated,
        _ => Event::Deactivated,
    };
    let (life, actions) = step(life, event);
    life as u32 | (actions.0 as u32) << 8
}

#[cfg(test)]
mod tests {
    use std::collections::{HashSet, VecDeque};

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Holder {
        Nobody,
        Browser,
        OtherApp,
        Overlay(usize),
    }

    const OVERLAYS: usize = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct World {
        life: [Life; OVERLAYS],
        on_screen: [bool; OVERLAYS],
        scaled: [bool; OVERLAYS],
        drawn: [bool; OVERLAYS],
        taken_off: [bool; OVERLAYS],
        minimized: bool,
        keyboard: Holder,
        capture: Holder,
    }

    impl World {
        fn new() -> Self {
            World {
                life: [Life::Hidden; OVERLAYS],
                on_screen: [false; OVERLAYS],
                scaled: [true; OVERLAYS],
                drawn: [true; OVERLAYS],
                taken_off: [false; OVERLAYS],
                minimized: false,
                keyboard: Holder::Browser,
                capture: Holder::Nobody,
            }
        }

        fn deliver(&mut self, i: usize, event: Event, depth: usize) {
            let (life, actions) = step(self.life[i], event);
            self.life[i] = life;
            if actions.has(Actions::TAKE_POINTER)
                && !matches!(self.capture, Holder::Overlay(at) if at == i)
            {
                self.capture = Holder::Nobody;
            }
            if actions.has(Actions::TELL_SCALE) {
                self.scaled[i] = true;
            }
            if actions.has(Actions::ON_SCREEN) {
                self.on_screen[i] = true;
                self.drawn[i] = true;
            }
            if actions.has(Actions::DRAW) {
                self.drawn[i] = true;
            }
            if actions.has(Actions::TAKE_KEYBOARD) {
                self.give_keyboard(Holder::Overlay(i), depth);
            }
            if actions.has(Actions::LET_GO) && self.capture == Holder::Overlay(i) {
                self.capture = Holder::Nobody;
            }
            if actions.has(Actions::OFF_SCREEN) {
                self.on_screen[i] = false;
            }
            if actions.has(Actions::GIVE_BACK) && self.keyboard == Holder::Overlay(i) {
                if !self.minimized {
                    self.give_keyboard(Holder::Browser, depth);
                }
            }
        }

        fn give_keyboard(&mut self, to: Holder, depth: usize) {
            let from = self.keyboard;
            if from == to {
                return;
            }
            assert!(depth < 8, "the keyboard moves without end: {self:?}");
            self.keyboard = to;
            if let Holder::Overlay(i) = from {
                self.deliver(i, Event::Deactivated, depth + 1);
            }
            if let Holder::Overlay(i) = to
                && self.keyboard == to
            {
                self.deliver(i, Event::Activated, depth + 1);
            }
        }

        fn next(&self) -> Vec<(String, World)> {
            let mut next = Vec::new();
            let mut add = |what: String, change: &dyn Fn(&mut World)| {
                let mut world = *self;
                change(&mut world);
                next.push((what, world));
            };
            for i in 0..OVERLAYS {
                for keyboard in [false, true] {
                    for later in [false, true] {
                        add(
                            format!("ui shows {i}, keyboard {keyboard}, later {later}"),
                            &|w| {
                                let minimized = w.minimized;
                                let keyboard = keyboard && !minimized;
                                w.deliver(
                                    i,
                                    Event::Show {
                                        keyboard,
                                        minimized,
                                        later,
                                    },
                                    0,
                                )
                            },
                        );
                    }
                }
                for fade in [false, true] {
                    add(format!("ui hides {i}, fade {fade}"), &|w| {
                        w.deliver(i, Event::Hide { fade }, 0)
                    });
                }
                add(format!("{i}'s fade ends"), &|w| {
                    w.deliver(i, Event::Faded, 0)
                });
                if self.on_screen[i] {
                    add(format!("press on {i}"), &|w| {
                        w.capture = Holder::Overlay(i);
                        w.deliver(i, Event::Pressed, 0);
                        w.give_keyboard(Holder::Overlay(i), 0);
                        let others: Vec<_> = (0..OVERLAYS)
                            .filter(|&o| o != i && w.on_screen[o])
                            .collect();
                        for other in others {
                            w.deliver(other, Event::ClickedOutside, 0);
                        }
                    });
                }
                if !self.minimized {
                    add(format!("the OS activates {i}"), &|w| {
                        w.give_keyboard(Holder::Overlay(i), 0)
                    });
                }
            }
            if !self.minimized {
                add("press in the browser window".into(), &|w| {
                    w.capture = Holder::Browser;
                    let shown: Vec<_> = (0..OVERLAYS).filter(|&i| w.on_screen[i]).collect();
                    for i in shown {
                        w.deliver(i, Event::ClickedOutside, 0);
                    }
                    w.give_keyboard(Holder::Browser, 0);
                });
            }
            add("release".into(), &|w| w.capture = Holder::Nobody);
            add("another app takes the keyboard".into(), &|w| {
                w.give_keyboard(Holder::OtherApp, 0)
            });
            add("scale changes".into(), &|w| {
                w.scaled = [false; OVERLAYS];
                for i in 0..OVERLAYS {
                    w.deliver(i, Event::ScaleChanged, 0);
                }
            });
            add("device lost".into(), &|w| {
                w.drawn = [false; OVERLAYS];
                for i in 0..OVERLAYS {
                    w.deliver(i, Event::DeviceLost, 0);
                }
            });
            if self.minimized {
                add("restored".into(), &|w| {
                    w.minimized = false;
                    let taken_off: Vec<_> = (0..OVERLAYS).filter(|&i| w.taken_off[i]).collect();
                    for i in taken_off {
                        let (_, actions) = step(w.life[i], Event::Restored);
                        w.taken_off[i] = false;
                        w.deliver(i, Event::Restored, 0);
                        if !actions.has(Actions::KEEP_OFF) {
                            w.on_screen[i] = true;
                            w.drawn[i] = true;
                        }
                    }
                    w.give_keyboard(Holder::Browser, 0);
                });
            } else {
                add("minimized".into(), &|w| {
                    w.minimized = true;
                    w.give_keyboard(Holder::OtherApp, 0);
                    for i in 0..OVERLAYS {
                        w.taken_off[i] = w.on_screen[i];
                        w.on_screen[i] = false;
                    }
                    let taken_off: Vec<_> = (0..OVERLAYS).filter(|&i| w.taken_off[i]).collect();
                    for i in taken_off {
                        w.deliver(i, Event::Minimized, 0);
                    }
                });
            }
            next
        }

        fn broken(&self) -> Option<String> {
            let keys = (0..OVERLAYS).filter(|&i| self.life[i] == Life::Key).count();
            if keys > 1 {
                return Some(format!("{keys} overlays have the keyboard"));
            }
            for i in 0..OVERLAYS {
                let life = self.life[i];
                let shows = matches!(life, Life::Shown | Life::Key | Life::Hiding);
                let off = matches!(life, Life::Hidden | Life::Placed);
                if off && self.keyboard == Holder::Overlay(i) {
                    return Some(format!("{i} is {life:?} and has the keyboard"));
                }
                if off && self.capture == Holder::Overlay(i) {
                    return Some(format!("{i} is {life:?} and has the pointer's capture"));
                }
                if (life == Life::Key) != (self.keyboard == Holder::Overlay(i)) {
                    return Some(format!(
                        "{i} is {life:?}, the keyboard is {:?}'s",
                        self.keyboard
                    ));
                }
                if life == Life::Key
                    && !matches!(self.capture, Holder::Nobody)
                    && self.capture != Holder::Overlay(i)
                {
                    return Some(format!(
                        "{i} has the keyboard, the capture is {:?}'s",
                        self.capture
                    ));
                }
                if self.on_screen[i] != shows {
                    return Some(format!(
                        "{i} is {life:?} and on screen {}",
                        self.on_screen[i]
                    ));
                }
                if shows && !self.scaled[i] {
                    return Some(format!(
                        "{i} is {life:?} at a scale its window doesn't have"
                    ));
                }
                if shows && !self.drawn[i] {
                    return Some(format!("{i} is {life:?}, drawn on a device that's gone"));
                }
            }
            None
        }
    }

    #[test]
    fn every_order_of_events_keeps_an_overlays_promises() {
        let start = World::new();
        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([(start, Vec::<String>::new())]);
        while let Some((world, path)) = queue.pop_front() {
            for (what, next) in world.next() {
                if seen.insert(next) {
                    let mut path = path.clone();
                    path.push(what);
                    if let Some(broken) = next.broken() {
                        panic!("{broken}, after: {}", path.join(", "));
                    }
                    queue.push_back((next, path));
                }
            }
        }
        for life in [
            Life::Hidden,
            Life::Placed,
            Life::Shown,
            Life::Key,
            Life::Hiding,
        ] {
            assert!(
                seen.iter().any(|w| w.life[0] == life),
                "{life:?} is never reached"
            );
        }
    }

    #[test]
    fn a_hidden_window_keeps_nothing_it_held() {
        let mut world = World::new();
        world.capture = Holder::Browser;
        world.deliver(
            0,
            Event::Show {
                keyboard: true,
                minimized: false,
                later: false,
            },
            0,
        );
        assert_eq!(
            world.capture,
            Holder::Nobody,
            "the browser window kept the pointer"
        );

        let mut world = World::new();
        world.scaled = [false; OVERLAYS];
        world.deliver(
            0,
            Event::Show {
                keyboard: false,
                minimized: false,
                later: false,
            },
            0,
        );
        assert!(
            world.scaled[0],
            "shown at the scale it was told while hidden"
        );

        let mut world = World::new();
        world.give_keyboard(Holder::Overlay(0), 0);
        assert_eq!(
            world.keyboard,
            Holder::Browser,
            "the hidden bar kept the keyboard"
        );

        let mut world = World::new();
        world.deliver(
            0,
            Event::Show {
                keyboard: true,
                minimized: false,
                later: false,
            },
            0,
        );
        world.drawn[0] = false;
        world.deliver(0, Event::DeviceLost, 0);
        assert!(
            world.drawn[0],
            "the open bar showed nothing after the device was lost"
        );
    }

    #[test]
    fn the_host_reads_what_step_returns() {
        let packed = browser_overlay_step(Life::Hidden as u8, 0, KEYBOARD);
        let (life, actions) = step(
            Life::Hidden,
            Event::Show {
                keyboard: true,
                minimized: false,
                later: false,
            },
        );
        assert_eq!(packed & 0xff, life as u32);
        assert_eq!(packed >> 8, actions.0 as u32);
        assert_eq!(
            browser_overlay_step(Life::Key as u8, 10, 0) & 0xff,
            Life::Shown as u32
        );
    }
}
