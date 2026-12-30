//! Keeps what the player shows from flashing too often ([decision 0365](../../../../docs/decisions/0365-dangers-first.md)).
//!
//! More than three flashes a second over a good part of what one looks at
//! can bring on a seizure (WCAG 2.3.1). A flash is light that rises and
//! falls again, or falls and rises, by a tenth of full brightness. The
//! player already plays a quick Pulse slower; this looks at the pictures
//! themselves, so nothing gets past it: stripes sliding by, a time run
//! through a gradient of many bands, two pulses over each other.
//!
//! Each box's new pictures are looked at in a grid of spots. If an eighth
//! of a box's spots or more would turn (lighter after darker, or the other
//! way) a sixth time within a second, the pictures aren't shown yet: two
//! and a half flashes, a little under the limit whichever way it is
//! counted.

use super::pictures::colour_at;
use matgraph::{BoxId, Evaluation};
use std::collections::{HashMap, VecDeque};

/// Spots a side.
const SPOTS: usize = 8;
/// How much lighter or darker counts, in light from 0 to 1. Less than the
/// standard's 0.1, as the preview's own lights can make more of it.
const CHANGE: f32 = 0.07;
/// Turns allowed within a second: under three flashes.
const TURNS: usize = 5;
/// The most turns there may be in any second, counted by the standard's
/// own measure: three flashes.
#[cfg(test)]
const SAFE_TURNS: usize = 6;
/// A box's spots turning at once that count, one in so many.
const SHARE: usize = 8;

/// One spot of one box's picture.
#[derive(Debug, Clone, Default)]
struct Spot {
    /// The lightest or darkest since it last turned.
    extreme: f32,
    /// 1 getting lighter, -1 darker, 0 not known yet.
    way: i8,
    /// When it turned, in the last second.
    turns: VecDeque<f64>,
}

impl Spot {
    /// Whether light `now` is a turn.
    fn turns_with(&self, now: f32) -> bool {
        match self.way {
            1 => self.extreme - now >= CHANGE,
            -1 => now - self.extreme >= CHANGE,
            _ => false,
        }
    }

    /// Whether it has turned as often as it may in the second before
    /// `time`.
    fn is_full(&self, time: f64) -> bool {
        self.turns.iter().filter(|t| time - **t < 1.0).count() >= TURNS
    }

    /// It shows `now` from `time` on.
    fn show(&mut self, now: f32, time: f64) {
        if self.turns_with(now) {
            self.turns.push_back(time);
            self.way = -self.way;
            self.extreme = now;
        } else if self.way == 0 {
            if (now - self.extreme).abs() >= CHANGE {
                self.way = if now > self.extreme { 1 } else { -1 };
                self.turns.push_back(time);
                self.extreme = now;
            }
        } else if (self.way > 0) == (now > self.extreme) {
            self.extreme = now;
        }
        while self.turns.front().is_some_and(|t| time - *t >= 1.0) {
            self.turns.pop_front();
        }
    }
}

/// What every box's picture has shown in the last second.
#[derive(Debug, Default)]
pub(super) struct FlashGuard {
    boxes: HashMap<BoxId, Vec<Spot>>,
}

impl FlashGuard {
    /// Whether `pictures` may show at `time` (seconds on the interface's
    /// clock); if so they are taken to.
    pub(super) fn may_show(&mut self, pictures: &Evaluation, time: f64) -> bool {
        let new: Vec<(BoxId, Vec<f32>)> = pictures
            .pictures()
            .map(|(id, value)| (id, lights(value)))
            .collect();
        self.may_show_lights(&new, time)
    }

    fn may_show_lights(&mut self, new: &[(BoxId, Vec<f32>)], time: f64) -> bool {
        for (id, lights) in new {
            let Some(spots) = self.boxes.get(id) else {
                continue;
            };
            let over = spots
                .iter()
                .zip(lights)
                .filter(|(spot, now)| spot.turns_with(**now) && spot.is_full(time))
                .count();
            if over * SHARE >= lights.len().max(1) {
                return false;
            }
        }
        for (id, lights) in new {
            match self.boxes.get_mut(id) {
                Some(spots) => {
                    for (spot, now) in spots.iter_mut().zip(lights) {
                        spot.show(*now, time);
                    }
                }
                None => {
                    let first = |now: &f32| Spot {
                        extreme: *now,
                        ..Spot::default()
                    };
                    self.boxes.insert(*id, lights.iter().map(first).collect());
                }
            }
        }
        true
    }
}

/// How light each spot of `value`'s picture is, 0 to 1 (as light, not as
/// the screen's numbers).
fn lights(value: &matgraph::Value) -> Vec<f32> {
    let size = value.size().max(1) as usize;
    let linear = |c: f32| c.clamp(0.0, 1.0).powf(2.2);
    (0..SPOTS * SPOTS)
        .map(|i| {
            let at = |n: usize| ((n * 2 + 1) * size / (SPOTS * 2)) as i64;
            let [r, g, b] = colour_at(value, at(i % SPOTS), at(i / SPOTS)).map(linear);
            r * 0.2126 + g * 0.7152 + b * 0.0722
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows `light` (by the player's time) at `frames` a second for ten
    /// seconds, the player waiting while pictures are held back. The most
    /// turns within any second, and how much of the time was played.
    fn played(frames: f64, light: impl Fn(f64) -> f32) -> (usize, f64) {
        let mut guard = FlashGuard::default();
        let mut player = 0.0;
        let mut shown: Vec<(f64, f32)> = Vec::new();
        for frame in 0..(frames * 10.0) as usize {
            let now = frame as f64 / frames;
            let picture = vec![(BoxId(1), vec![light(player); SPOTS * SPOTS])];
            if guard.may_show_lights(&picture, now) {
                shown.push((now, light(player)));
                player += 1.0 / frames;
            }
        }
        // Counted afresh: turns of a tenth or more.
        let (mut way, mut extreme) = (0i32, shown[0].1);
        let mut turns: Vec<f64> = Vec::new();
        for (at, light) in shown {
            let step = light - extreme;
            if step.abs() >= 0.1 && (way == 0 || (step > 0.0) != (way > 0)) {
                way = if step > 0.0 { 1 } else { -1 };
                turns.push(at);
                extreme = light;
            } else if way != 0 && (step > 0.0) == (way > 0) {
                extreme = light;
            }
        }
        let most = turns
            .iter()
            .map(|from| {
                let within = |t: &&f64| **t >= *from && **t < *from + 1.0;
                turns.iter().filter(within).count()
            })
            .max()
            .unwrap_or(0);
        (most, player / 10.0)
    }

    fn wave(rate: f64) -> impl Fn(f64) -> f32 {
        move |t| (0.5 - 0.5 * (t * rate * std::f64::consts::TAU).cos()) as f32
    }

    #[test]
    fn never_more_than_three_flashes_within_a_second() {
        for frames in [10.0, 30.0, 60.0, 144.0] {
            for rate in [3.5, 5.0, 7.3, 12.0, 20.0, 29.0] {
                let (turns, _) = played(frames, wave(rate));
                assert!(
                    turns <= SAFE_TURNS,
                    "{turns} turns, {rate} at {frames} frames"
                );
                let blink = |t: f64| ((t * rate).fract() < 0.5) as u8 as f32;
                let (turns, _) = played(frames, blink);
                assert!(
                    turns <= SAFE_TURNS,
                    "{turns} turns blinking, {rate} at {frames}"
                );
            }
        }
    }

    #[test]
    fn what_is_calm_or_faint_plays_as_it_is() {
        for rate in [0.2, 1.0, 2.2] {
            let (_, share) = played(30.0, wave(rate));
            assert!(share > 0.99, "{rate}: {share}");
        }
        // Many small changes, and one long rise: no flash.
        let shimmer = |t: f64| 0.5 + 0.02 * wave(12.0)(t);
        assert!(played(30.0, shimmer).1 > 0.99);
        assert!(played(30.0, |t| (t / 10.0) as f32).1 > 0.99);
    }

    #[test]
    fn a_small_part_may_twinkle() {
        let mut guard = FlashGuard::default();
        for frame in 0..60 {
            let mut lights = vec![0.2; SPOTS * SPOTS];
            for light in lights.iter_mut().take(SPOTS * SPOTS / SHARE - 1) {
                *light = (frame % 2) as f32;
            }
            assert!(guard.may_show_lights(&[(BoxId(1), lights)], f64::from(frame) / 30.0));
        }
    }
}
