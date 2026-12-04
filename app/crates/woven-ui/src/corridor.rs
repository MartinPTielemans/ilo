use std::time::{Duration, Instant};

use crate::layout::{Pt, Rect};
use crate::tokens::motion;

pub const SLACK: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Inside,
    Corridor,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HoverCorridor {
    apex: Pt,
    target: Rect,
    since: Instant,
    grace: Duration,
}

fn cross(o: Pt, a: Pt, b: Pt) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn in_triangle(p: Pt, a: Pt, b: Pt, c: Pt) -> bool {
    let (d1, d2, d3) = (cross(a, b, p), cross(b, c, p), cross(c, a, p));
    let negative = d1 < 0. || d2 < 0. || d3 < 0.;
    let positive = d1 > 0. || d2 > 0. || d3 > 0.;
    !(negative && positive)
}

impl HoverCorridor {
    pub fn new(apex: Pt, target: Rect, now: Instant) -> Self {
        Self {
            apex,
            target,
            since: now,
            grace: motion::CORRIDOR,
        }
    }

    pub fn target(&self) -> Rect {
        self.target
    }

    pub fn apex(&self) -> Pt {
        self.apex
    }

    fn near_edge(&self) -> (Pt, Pt) {
        let target = self.target;
        let (a, b) = match self.apex {
            apex if apex.y >= target.bottom() => (
                Pt::new(target.x, target.bottom()),
                Pt::new(target.right(), target.bottom()),
            ),
            apex if apex.y <= target.y => (
                Pt::new(target.x, target.y),
                Pt::new(target.right(), target.y),
            ),
            apex if apex.x <= target.x => (
                Pt::new(target.x, target.y),
                Pt::new(target.x, target.bottom()),
            ),
            _ => (
                Pt::new(target.right(), target.y),
                Pt::new(target.right(), target.bottom()),
            ),
        };
        let along = |from: Pt, to: Pt| {
            let (dx, dy) = (to.x - from.x, to.y - from.y);
            let length = (dx * dx + dy * dy).sqrt().max(1.);
            Pt::new(to.x + dx / length * SLACK, to.y + dy / length * SLACK)
        };
        (along(b, a), along(a, b))
    }

    pub fn holds(&self, point: Pt, now: Instant) -> bool {
        if self.target.contains(point) {
            return true;
        }
        let (a, b) = self.near_edge();
        now.duration_since(self.since) <= self.grace && in_triangle(point, self.apex, a, b)
    }

    pub fn track(&mut self, point: Pt, now: Instant) -> Verdict {
        if self.target.contains(point) {
            self.apex = point;
            self.since = now;
            return Verdict::Inside;
        }
        match self.holds(point, now) {
            true => {
                self.apex = point;
                self.since = now;
                Verdict::Corridor
            }
            false => Verdict::Left,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tray() -> Rect {
        Rect {
            x: 18.,
            y: 400.,
            width: 264.,
            height: 220.,
        }
    }

    fn footer_icon() -> Pt {
        Pt::new(40., 660.)
    }

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn a_point_in_the_tray_is_inside_whatever_the_time() {
        let start = Instant::now();
        let corridor = HoverCorridor::new(footer_icon(), tray(), start);
        assert!(corridor.holds(Pt::new(270., 410.), start + Duration::from_secs(60)));
    }

    #[test]
    fn a_diagonal_from_the_footer_icon_to_the_trays_top_right_stays_locked() {
        let start = Instant::now();
        let mut corridor = HoverCorridor::new(footer_icon(), tray(), start);
        let goal = Pt::new(tray().right() - 4., tray().y + 4.);
        let mut verdicts = Vec::new();
        for step in 1..=20 {
            let t = step as f32 / 20.;
            let point = Pt::new(
                footer_icon().x + (goal.x - footer_icon().x) * t,
                footer_icon().y + (goal.y - footer_icon().y) * t,
            );
            verdicts.push(corridor.track(point, start + ms(step * 12)));
        }
        assert!(
            !verdicts.contains(&Verdict::Left),
            "the diagonal slipped out: {verdicts:?}"
        );
        assert_eq!(verdicts.last(), Some(&Verdict::Inside));
        assert!(verdicts.contains(&Verdict::Corridor));
    }

    #[test]
    fn sliding_sideways_along_the_footer_leaves_the_corridor() {
        let start = Instant::now();
        let mut corridor = HoverCorridor::new(footer_icon(), tray(), start);
        assert_eq!(
            corridor.track(Pt::new(120., 664.), start + ms(10)),
            Verdict::Left,
            "moving onto the next footer icon is a real move"
        );
    }

    #[test]
    fn heading_down_and_away_leaves_the_corridor() {
        let start = Instant::now();
        let mut corridor = HoverCorridor::new(footer_icon(), tray(), start);
        assert_eq!(
            corridor.track(Pt::new(42., 690.), start + ms(10)),
            Verdict::Left
        );
    }

    #[test]
    fn a_pointer_that_dawdles_in_the_corridor_loses_it() {
        let start = Instant::now();
        let mut corridor = HoverCorridor::new(footer_icon(), tray(), start);
        let partway = Pt::new(80., 630.);
        assert_eq!(corridor.track(partway, start + ms(50)), Verdict::Corridor);
        let further = Pt::new(100., 625.);
        assert_eq!(
            corridor.track(further, start + ms(50) + motion::CORRIDOR + ms(1)),
            Verdict::Left
        );
    }

    #[test]
    fn the_corridor_narrows_as_the_apex_follows_the_pointer() {
        let start = Instant::now();
        let mut corridor = HoverCorridor::new(footer_icon(), tray(), start);
        let near = Pt::new(150., 625.);
        assert_eq!(corridor.track(near, start + ms(10)), Verdict::Corridor);
        assert_eq!(corridor.apex(), near);
        assert!(
            !corridor.holds(Pt::new(30., 640.), start + ms(20)),
            "a step back toward the first icon left the narrowed corridor"
        );
    }

    #[test]
    fn the_corridor_works_toward_a_target_on_any_side() {
        let start = Instant::now();
        let target = Rect {
            x: 300.,
            y: 100.,
            width: 200.,
            height: 300.,
        };
        let corridor = HoverCorridor::new(Pt::new(250., 120.), target, start);
        assert!(corridor.holds(Pt::new(280., 200.), start));
        assert!(!corridor.holds(Pt::new(240., 400.), start));
    }
}
