use std::collections::HashSet;
use std::time::{Duration, Instant};

pub const ENTER: u8 = 2;
pub const EXIT: u8 = 0;
pub const SETTLE: Duration = Duration::from_millis(160);
pub const EXIT_CALM: Duration = Duration::from_millis(320);
pub const MAX_WAIT: Duration = Duration::from_millis(1000);
pub const MIN_DWELL: Duration = Duration::from_millis(600);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Control,
    Panel,
    FramePanel,
    Surface,
    Text,
    Media,
    Embed,
    Inert,
}

impl Kind {
    pub fn weight(self) -> u8 {
        match self {
            Kind::Control | Kind::Panel | Kind::FramePanel | Kind::Surface => 2,
            Kind::Text | Kind::Media | Kind::Embed => 1,
            Kind::Inert => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub kind: Kind,
    pub key: Option<u64>,
}

pub fn score(hits: impl IntoIterator<Item = Hit>) -> u8 {
    let mut seen = HashSet::new();
    let mut score = 0u8;
    for hit in hits {
        let weight = hit.kind.weight();
        if weight == 0 || hit.key.is_some_and(|key| !seen.insert(key)) {
            continue;
        }
        score = score.saturating_add(weight);
        if score >= ENTER {
            break;
        }
    }
    score
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Clear,
    Busy,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Slimming {
    #[default]
    Automatic,
    AlwaysRail,
    AlwaysBezel,
}

impl Slimming {
    pub fn resolve(self, sensed: Option<Edge>) -> Edge {
        match self {
            Slimming::Automatic => sensed.unwrap_or(Edge::Busy),
            Slimming::AlwaysRail => Edge::Clear,
            Slimming::AlwaysBezel => Edge::Busy,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Poke {
    Scroll,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Idle,
    Again(Duration),
    Flipped(Edge),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AutoSlim {
    edge: Edge,
    sensed: bool,
    first_pending: Option<Instant>,
    last_scroll: Option<Instant>,
    exit_since: Option<Instant>,
    last_flip: Option<Instant>,
}

impl Default for AutoSlim {
    fn default() -> Self {
        Self {
            edge: Edge::Clear,
            sensed: false,
            first_pending: None,
            last_scroll: None,
            exit_since: None,
            last_flip: None,
        }
    }
}

impl AutoSlim {
    pub fn edge(&self) -> Edge {
        self.edge
    }

    pub fn sensed(&self) -> Option<Edge> {
        self.sensed.then_some(self.edge)
    }

    pub fn poke(&mut self, poke: Poke, now: Instant) -> Duration {
        if poke == Poke::Scroll {
            self.last_scroll = Some(now);
        }
        let first = *self.first_pending.get_or_insert(now);
        match poke == Poke::Other && now - first >= MAX_WAIT {
            true => Duration::ZERO,
            false => SETTLE,
        }
    }

    pub fn hide(&mut self) {
        self.first_pending = None;
    }

    pub fn tick(&mut self, now: Instant, sense: impl FnOnce() -> Option<u8>) -> Tick {
        if let Some(scrolled) = self.last_scroll {
            let since = now - scrolled;
            if since < SETTLE {
                return Tick::Again(SETTLE - since);
            }
        }
        self.first_pending = None;
        let Some(score) = sense() else {
            return Tick::Idle;
        };
        self.sensed = true;
        let dwell = self
            .last_flip
            .map(|flip| now - flip)
            .filter(|dwell| *dwell < MIN_DWELL)
            .map(|dwell| MIN_DWELL - dwell);
        match self.edge {
            Edge::Clear => {
                self.exit_since = None;
                match (score >= ENTER, dwell) {
                    (false, _) => Tick::Idle,
                    (true, Some(wait)) => Tick::Again(wait),
                    (true, None) => self.flip(Edge::Busy, now),
                }
            }
            Edge::Busy if score > EXIT => {
                self.exit_since = None;
                Tick::Idle
            }
            Edge::Busy => {
                let since = *self.exit_since.get_or_insert(now);
                let calm = now - since;
                match (calm, dwell) {
                    (calm, _) if calm.is_zero() => Tick::Again(EXIT_CALM),
                    (calm, _) if calm < EXIT_CALM => Tick::Again(EXIT_CALM - calm),
                    (_, Some(wait)) => Tick::Again(wait),
                    (_, None) => self.flip(Edge::Clear, now),
                }
            }
        }
    }

    fn flip(&mut self, edge: Edge, now: Instant) -> Tick {
        self.edge = edge;
        self.last_flip = Some(now);
        self.exit_since = None;
        Tick::Flipped(edge)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(kind: Kind, key: Option<u64>) -> Hit {
        Hit { kind, key }
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn one_control_or_panel_or_surface_is_enough_to_slim() {
        for kind in [Kind::Control, Kind::Panel, Kind::FramePanel, Kind::Surface] {
            assert_eq!(score([hit(kind, None)]), ENTER, "{kind:?}");
        }
    }

    #[test]
    fn a_stray_link_line_or_one_avatar_never_slims() {
        assert_eq!(score([hit(Kind::Text, Some(1))]), 1);
        assert_eq!(score([hit(Kind::Media, Some(7))]), 1);
        assert_eq!(
            score([hit(Kind::Media, Some(7)), hit(Kind::Media, Some(7))]),
            1,
            "one avatar hit twice is still one item"
        );
        assert_eq!(
            score([hit(Kind::Text, Some(1)), hit(Kind::Text, Some(2))]),
            2
        );
    }

    #[test]
    fn inert_hits_count_nothing_and_a_busy_strip_stops_early() {
        assert_eq!(score([hit(Kind::Inert, None); 29]), 0);
        assert_eq!(score([hit(Kind::Control, None); 29]), ENTER);
    }

    #[test]
    fn a_clean_page_enters_nothing_and_a_sidebar_slims_on_the_first_check() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        assert_eq!(slim.poke(Poke::Other, start), SETTLE);
        assert_eq!(slim.tick(start + SETTLE, || Some(0)), Tick::Idle);
        assert_eq!(slim.edge(), Edge::Clear);
        slim.poke(Poke::Other, start + ms(400));
        assert_eq!(
            slim.tick(start + ms(560), || Some(2)),
            Tick::Flipped(Edge::Busy)
        );
    }

    #[test]
    fn a_page_reads_as_unsensed_until_its_first_check_lands() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        slim.poke(Poke::Other, start);
        assert_eq!(slim.sensed(), None);
        slim.tick(start + SETTLE, || None);
        assert_eq!(slim.sensed(), None);
        slim.tick(start + SETTLE, || Some(0));
        assert_eq!(slim.sensed(), Some(Edge::Clear));
    }

    #[test]
    fn a_score_of_one_holds_either_state() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        assert_eq!(slim.tick(start, || Some(1)), Tick::Idle);
        assert_eq!(slim.edge(), Edge::Clear);
        slim.tick(start, || Some(2));
        assert_eq!(slim.tick(start + ms(2000), || Some(1)), Tick::Idle);
        assert_eq!(slim.edge(), Edge::Busy);
    }

    #[test]
    fn leaving_the_bezel_takes_two_clean_checks_far_enough_apart() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        slim.tick(start, || Some(2));
        let later = start + ms(1000);
        assert_eq!(slim.tick(later, || Some(0)), Tick::Again(EXIT_CALM));
        assert_eq!(slim.tick(later + ms(100), || Some(0)), Tick::Again(ms(220)));
        assert_eq!(
            slim.tick(later + EXIT_CALM, || Some(0)),
            Tick::Flipped(Edge::Clear)
        );
    }

    #[test]
    fn a_dirty_check_between_the_clean_ones_restarts_the_calm() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        slim.tick(start, || Some(2));
        let later = start + ms(1000);
        slim.tick(later, || Some(0));
        assert_eq!(slim.tick(later + ms(200), || Some(1)), Tick::Idle);
        assert_eq!(
            slim.tick(later + ms(400), || Some(0)),
            Tick::Again(EXIT_CALM)
        );
        assert_eq!(slim.edge(), Edge::Busy);
    }

    #[test]
    fn flips_wait_out_the_minimum_dwell() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        slim.tick(start, || Some(2));
        slim.tick(start + ms(10), || Some(0));
        assert_eq!(
            slim.tick(start + ms(10) + EXIT_CALM, || Some(0)),
            Tick::Again(MIN_DWELL - ms(330))
        );
        assert_eq!(
            slim.tick(start + MIN_DWELL, || Some(0)),
            Tick::Flipped(Edge::Clear)
        );
        assert_eq!(
            slim.tick(start + MIN_DWELL + ms(100), || Some(3)),
            Tick::Again(ms(500)),
            "a quick return to busy waits too, so the rail can't ping-pong"
        );
    }

    #[test]
    fn no_check_runs_while_the_page_scrolls() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        assert_eq!(slim.poke(Poke::Scroll, start), SETTLE);
        let mut sensed = false;
        assert_eq!(
            slim.tick(start + ms(100), || {
                sensed = true;
                Some(2)
            }),
            Tick::Again(ms(60))
        );
        assert!(!sensed);
        assert_eq!(
            slim.tick(start + SETTLE, || Some(2)),
            Tick::Flipped(Edge::Busy)
        );
    }

    #[test]
    fn a_burst_of_triggers_forces_a_check_after_the_max_wait_but_scrolling_never_does() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        assert_eq!(slim.poke(Poke::Other, start), SETTLE);
        assert_eq!(slim.poke(Poke::Other, start + ms(900)), SETTLE);
        assert_eq!(slim.poke(Poke::Scroll, start + MAX_WAIT), SETTLE);
        assert_eq!(slim.poke(Poke::Other, start + MAX_WAIT), Duration::ZERO);
        slim.tick(start + ms(1200), || Some(0));
        assert_eq!(
            slim.poke(Poke::Other, start + ms(1300)),
            SETTLE,
            "a check clears the burst"
        );
    }

    #[test]
    fn a_hidden_tab_forgets_its_pending_burst_and_cannot_sense() {
        let start = Instant::now();
        let mut slim = AutoSlim::default();
        slim.poke(Poke::Other, start);
        slim.hide();
        assert_eq!(slim.poke(Poke::Other, start + MAX_WAIT), SETTLE);
        assert_eq!(slim.tick(start + ms(1200), || None), Tick::Idle);
        assert_eq!(slim.edge(), Edge::Clear);
    }

    #[test]
    fn the_user_override_wins_and_automatic_is_the_way_back() {
        assert_eq!(Slimming::default(), Slimming::Automatic);
        assert_eq!(Slimming::Automatic.resolve(Some(Edge::Clear)), Edge::Clear);
        assert_eq!(
            Slimming::Automatic.resolve(None),
            Edge::Busy,
            "an unsensed page yields as the rail always has"
        );
        assert_eq!(Slimming::AlwaysRail.resolve(Some(Edge::Busy)), Edge::Clear);
        assert_eq!(Slimming::AlwaysBezel.resolve(Some(Edge::Clear)), Edge::Busy);
    }
}
