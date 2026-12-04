use std::collections::HashMap;
use std::hash::Hash;
use std::time::Instant;

pub fn gap_at(cells: &[f32], first: f32, from: usize, at: f32) -> usize {
    let mut start = first;
    let mut gap = 0;
    for (index, &cell) in cells.iter().enumerate() {
        if index != from && start + cell / 2. < at {
            gap += 1;
        }
        start += cell;
    }
    gap
}

pub fn held_middle(pointer: f32, grab: f32, size: f32) -> f32 {
    pointer - grab + size / 2.
}

pub fn held_offset(middle: f32, first: f32, pitch: f32, from: usize) -> f32 {
    middle - (first + pitch * from as f32 + pitch / 2.)
}

pub fn shifts_for(count: usize, from: usize, gap: usize, pitch: f32) -> Vec<(usize, f32)> {
    let others = (0..count).filter(|&at| at != from);
    others
        .enumerate()
        .filter_map(|(other, at)| {
            let now = if other < gap { other } else { other + 1 };
            (at != now).then(|| (at, (now as f32 - at as f32) * pitch))
        })
        .collect()
}

pub fn slot_shift(from: usize, gap: usize, pitch: f32) -> f32 {
    (gap as f32 - from as f32) * pitch
}

pub fn edge_scroll(middle: f32, top: f32, shown: f32, edge: f32, speed: f32, dt: f32) -> f32 {
    if middle < top + edge {
        -speed * dt
    } else if middle > top + shown - edge {
        speed * dt
    } else {
        0.
    }
}

pub type Ease = fn(f32) -> Option<f32>;

pub struct Sent<K> {
    pub to: HashMap<K, f32>,
    pub slides: HashMap<K, (f32, Instant)>,
}

impl<K> Default for Sent<K> {
    fn default() -> Self {
        Sent {
            to: HashMap::new(),
            slides: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash> Sent<K> {
    pub fn slide(&self, key: K, ease: Ease) -> f32 {
        self.slides.get(&key).map_or(0., |&(from, start)| {
            ease(start.elapsed().as_secs_f32()).map_or(0., |done| from * (1. - done))
        })
    }

    pub fn drawn(&self, key: K, ease: Ease) -> f32 {
        self.to.get(&key).copied().unwrap_or(0.) + self.slide(key, ease)
    }

    pub fn send(
        &mut self,
        keys: impl IntoIterator<Item = K>,
        to: HashMap<K, f32>,
        held: Option<(K, f32)>,
        now: Instant,
        ease: Ease,
    ) {
        for key in keys {
            let target = to.get(&key).copied().unwrap_or(0.);
            let drawn = match held {
                Some((held, offset)) if held == key => offset,
                _ => self.drawn(key, ease),
            };
            if drawn != target {
                self.slides.insert(key, (drawn - target, now));
            } else {
                self.slides.remove(&key);
            }
        }
        self.to = to;
    }

    pub fn step(&mut self, ease: Ease) -> (bool, bool) {
        let was = !self.slides.is_empty();
        self.slides
            .retain(|_, (_, start)| ease(start.elapsed().as_secs_f32()).is_some());
        (!self.slides.is_empty(), was && self.slides.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::{edge_scroll, gap_at, held_offset, shifts_for, slot_shift};

    #[test]
    fn a_cell_sent_where_it_is_drawn_keeps_no_old_spring() {
        use std::collections::HashMap;
        use std::time::{Duration, Instant};
        let ease: super::Ease = |t| (t < 1.).then_some(t);
        let mut sent = super::Sent::<u8>::default();
        let held = Instant::now() + Duration::from_secs(3600);
        sent.send([1], HashMap::from([(1, -10.)]), None, held, ease);
        assert_eq!(sent.drawn(1, ease), 0.);
        sent.send([1], HashMap::new(), None, held, ease);
        assert_eq!(sent.drawn(1, ease), 0.);
    }

    #[test]
    fn a_middle_at_an_end_scrolls_toward_it() {
        assert_eq!(edge_scroll(5., 0., 100., 12., 200., 0.5), -100.);
        assert_eq!(edge_scroll(95., 0., 100., 12., 200., 0.5), 100.);
        assert_eq!(edge_scroll(50., 0., 100., 12., 200., 0.5), 0.);
    }

    const CELLS: [f32; 3] = [34.; 3];

    #[test]
    fn the_gap_counts_the_others_the_middle_is_past() {
        assert_eq!(gap_at(&CELLS, 57., 1, 0.), 0);
        assert_eq!(gap_at(&CELLS, 57., 1, 80.), 1);
        assert_eq!(gap_at(&CELLS, 57., 1, 108.), 1);
        assert_eq!(gap_at(&CELLS, 57., 1, 150.), 2);
        assert_eq!(gap_at(&CELLS, 57., 0, 120.), 1);
        assert_eq!(gap_at(&CELLS, 57., 0, 216.), 2);
    }

    #[test]
    fn the_others_move_one_cell_for_each_the_held_one_passed() {
        assert!(shifts_for(3, 0, 0, 34.).is_empty());
        assert_eq!(shifts_for(3, 0, 1, 34.), [(1, -34.)]);
        assert_eq!(shifts_for(3, 0, 2, 34.), [(1, -34.), (2, -34.)]);
        assert_eq!(shifts_for(3, 2, 0, 34.), [(0, 34.), (1, 34.)]);
        assert_eq!(shifts_for(3, 1, 1, 34.), []);
        assert_eq!(slot_shift(0, 2, 34.), 68.);
        assert_eq!(held_offset(142., 57., 34., 1), 34.);
    }
}
