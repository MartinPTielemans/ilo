#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Life {
    Unseen,
    UnseenToGo,
    ToGo,
    Entering,
    Moving,
    MovingThere,
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Event {
    Frame { full_screen: bool, on_space: bool },
    Heard { full_screen: bool },
    Asked { already: bool },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Actions(u8);

impl Actions {
    pub const NONE: Self = Self(0);
    pub const FIRST_FRAME: Self = Self(1 << 0);
    pub const ASK: Self = Self(1 << 1);
    pub const TAKE: Self = Self(1 << 2);
    pub const WENT: Self = Self(1 << 3);
    pub const OPEN_BAR: Self = Self(1 << 4);
    pub const NEXT_FRAME: Self = Self(1 << 5);
    pub const AGAIN: Self = Self(1 << 6);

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

pub(crate) fn start(full_screen: bool, drawn: bool) -> Life {
    match (full_screen, drawn) {
        (false, false) => Life::Unseen,
        (true, false) => Life::UnseenToGo,
        (false, true) => Life::Moving,
        (true, true) => Life::ToGo,
    }
}

pub(crate) fn step(life: Life, event: Event) -> (Life, Actions) {
    use Actions as A;
    use Event::*;
    use Life::*;
    match (life, event) {
        (Unseen, Frame { .. }) => (Moving, A::FIRST_FRAME | A::AGAIN),
        (UnseenToGo, Frame { .. }) => (ToGo, A::FIRST_FRAME | A::AGAIN),
        (Unseen | UnseenToGo, _) => (life, A::NONE),

        (
            ToGo | Entering,
            Frame {
                full_screen: true, ..
            },
        ) => (MovingThere, A::AGAIN),
        (
            ToGo,
            Frame {
                full_screen: false, ..
            },
        ) => (Entering, A::ASK),
        (ToGo, _) => (ToGo, A::NONE),

        (Entering, Asked { already: true }) => (MovingThere, A::TAKE | A::AGAIN),
        (Entering, Asked { already: false }) => (Entering, A::NONE),
        (Entering, Heard { full_screen: true }) => (Entering, A::NEXT_FRAME),
        (Entering, Heard { full_screen: false }) => (Moving, A::NEXT_FRAME),
        (
            Entering,
            Frame {
                full_screen: false, ..
            },
        ) => (Entering, A::NONE),

        (
            MovingThere,
            Frame {
                full_screen: false, ..
            }
            | Heard { full_screen: false },
        ) => (Moving, A::NEXT_FRAME),
        (
            Moving | MovingThere,
            Frame {
                on_space: false, ..
            },
        ) => (life, A::NEXT_FRAME),
        (Moving, Frame { on_space: true, .. }) => (Open, A::OPEN_BAR),
        (
            MovingThere,
            Frame {
                full_screen: true,
                on_space: true,
            },
        ) => (Open, A::WENT | A::OPEN_BAR),
        (Moving | MovingThere, Heard { .. }) => (life, A::NEXT_FRAME),
        (Moving | MovingThere, Asked { .. }) => (life, A::NONE),

        (Open, _) => (Open, A::NONE),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{HashSet, VecDeque};

    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct World {
        life: Life,
        from_full: bool,
        visible: bool,
        full: bool,
        pending: bool,
        heard: bool,
        owed: u8,
        told: bool,
        changes: u8,
        on_space: bool,
        left: bool,
        frames_logged: u8,
        asks: u8,
        asked_while_heard: bool,
        went: u8,
        bars: u8,
        opened: Option<(bool, bool, bool, bool)>,
    }

    impl World {
        fn starts() -> Vec<World> {
            let mut starts = Vec::new();
            for from_full in [false, true] {
                for drawn in [false, true] {
                    for taken in [false, true] {
                        if taken && !from_full {
                            continue;
                        }
                        starts.push(World {
                            life: start(from_full, drawn),
                            from_full,
                            visible: drawn,
                            full: taken,
                            pending: false,
                            heard: false,
                            owed: taken as u8,
                            told: false,
                            changes: taken as u8,
                            on_space: !taken,
                            left: false,
                            frames_logged: drawn as u8,
                            asks: 0,
                            asked_while_heard: false,
                            went: 0,
                            bars: 0,
                            opened: None,
                        });
                    }
                }
            }
            starts
        }

        fn deliver(&mut self, event: Event) -> Actions {
            let (life, mut actions) = step(self.life, event);
            self.life = life;
            if actions.has(Actions::ASK) {
                self.asks += 1;
                self.asked_while_heard |= self.heard;
                let already = self.full;
                if !already {
                    self.pending = true;
                }
                let (life, more) = step(self.life, Event::Asked { already });
                assert!(!more.has(Actions::ASK), "it asked again in its answer");
                self.life = life;
                actions = actions | more;
            }
            if actions.has(Actions::FIRST_FRAME) {
                self.frames_logged += 1;
            }
            if actions.has(Actions::TAKE) {
                self.heard = true;
                self.deliver(Event::Heard { full_screen: true });
            }
            if actions.has(Actions::WENT) {
                self.went += 1;
            }
            if actions.has(Actions::OPEN_BAR) {
                self.bars += 1;
                let drawn = self.frames_logged > 0;
                self.opened = Some((drawn, self.on_space, self.full, self.heard));
            }
            if let Event::Heard { .. } = event {
                assert!(
                    (actions.0 & !Actions::NEXT_FRAME.0) == 0,
                    "{event:?} in {:?} did more than ask for a frame: {actions:?}",
                    self.life
                );
            }
            actions
        }

        fn frame(&mut self) {
            for _ in 0..8 {
                let actions = self.deliver(Event::Frame {
                    full_screen: self.heard,
                    on_space: self.on_space,
                });
                if !actions.has(Actions::AGAIN) {
                    return;
                }
            }
            panic!("a frame steps without end: {self:?}");
        }

        fn goes_full(&mut self) {
            self.full = true;
            self.pending = false;
            self.on_space = false;
            self.owed += 1;
            self.changes += 1;
        }

        fn taken_out(&mut self) {
            self.full = false;
            self.pending = false;
            self.on_space = false;
            self.left = true;
            self.owed += 1;
            self.changes += 1;
        }

        fn tell(&mut self) {
            self.owed -= 1;
            self.told = !self.told;
            self.heard = self.told;
            self.deliver(Event::Heard {
                full_screen: self.told,
            });
        }

        fn next(&self) -> Vec<(&'static str, World)> {
            let mut next = Vec::new();
            let mut add = |what: &'static str, change: &dyn Fn(&mut World)| {
                let mut world = *self;
                change(&mut world);
                next.push((what, world));
            };
            if !self.visible {
                add("GPUI has it visible", &|w| w.visible = true);
            } else {
                add("a frame", &|w| w.frame());
            }
            if self.changes < 3 && !self.full {
                add("AppKit or the user takes it full screen", &|w| {
                    w.goes_full()
                });
            } else if self.changes < 3 {
                add("AppKit or the user takes it out", &|w| w.taken_out());
            }
            if !self.on_space {
                add("macOS shows its desktop", &|w| w.on_space = true);
            }
            if self.full && !self.heard {
                add("the shell hears from the bounds", &|w| w.heard = true);
            }
            if self.owed > 0 {
                add("the host tells the shell", &|w| w.tell());
            }
            next
        }

        fn broken(&self) -> Option<String> {
            if self.bars > 1 {
                return Some(format!("its bar opened {} times", self.bars));
            }
            if self.asks > 1 {
                return Some(format!("it asked for full screen {} times", self.asks));
            }
            if self.asked_while_heard {
                return Some("it asked for a full screen the shell had, which takes it out".into());
            }
            if self.frames_logged > 1 {
                return Some(format!(
                    "its first frame was logged {} times",
                    self.frames_logged
                ));
            }
            if self.went > 1 {
                return Some(format!("it went full screen {} times", self.went));
            }
            if self.went == 1 && !self.from_full {
                return Some("it went full screen, not from a full-screen window".into());
            }
            let Some((drawn, on_space, full, heard)) = self.opened else {
                return None;
            };
            if !drawn {
                return Some("its bar opened before its first frame".into());
            }
            if !on_space {
                return Some("its bar opened before the window's desktop showed".into());
            }
            if self.from_full && !self.left && !(full && heard) {
                return Some(format!(
                    "from full screen, its bar opened with full screen {full}, the shell's {heard}"
                ));
            }
            if self.from_full && !self.left && self.went != 1 {
                return Some("from full screen, it didn't say it went full screen".into());
            }
            if self.went == 1 && !heard {
                return Some("it went full screen without the shell having it".into());
            }
            None
        }

        fn settled(mut self) -> World {
            for _ in 0..16 {
                if self.bars > 0 {
                    break;
                }
                if !self.visible {
                    self.visible = true;
                } else if self.pending {
                    self.goes_full();
                } else if self.owed > 0 {
                    self.tell();
                } else if !self.on_space {
                    self.on_space = true;
                } else {
                    self.frame();
                }
            }
            self
        }
    }

    #[test]
    fn every_order_of_events_opens_a_new_windows_bar_once_where_it_should() {
        let mut seen = HashSet::new();
        let mut lives = HashSet::new();
        let mut queue = VecDeque::new();
        for start in World::starts() {
            seen.insert(start);
            queue.push_back((start, vec!["opens"]));
        }
        while let Some((world, path)) = queue.pop_front() {
            lives.insert(world.life);
            let settled = world.settled();
            if let Some(broken) = settled.broken() {
                panic!("{broken}, as it settled after: {}", path.join(", "));
            }
            assert!(
                settled.bars == 1,
                "its bar never opened, after: {}, then settling: {settled:?}",
                path.join(", ")
            );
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
            Life::Unseen,
            Life::UnseenToGo,
            Life::ToGo,
            Life::Entering,
            Life::Moving,
            Life::MovingThere,
            Life::Open,
        ] {
            assert!(lives.contains(&life), "no order of events reaches {life:?}");
        }
    }
}
