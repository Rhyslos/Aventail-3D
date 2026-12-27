//! How the brush feels ([decision 0184](../../../docs/decisions/0184-brush-feel.md)):
//! the pen's pressure and tilt, the curves that turn pressure into size
//! and flow, and smoothing (a "lazy mouse": the brush follows the pointer
//! on a string, so strokes come out steadier).
//!
//! Pressure comes from a tablet through Wintab (read by the app, which
//! hands it over with [`crate::Workbench::set_tablet_pen`]) or, for other
//! pens, from the system as touch with force (read here from egui's
//! events). A mouse has no pressure: the brush then paints at full size
//! and flow.

/// A pen's state while it is near the tablet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PenState {
    /// How hard it presses, 0 to 1.
    pub pressure: f32,
    /// Which way and how far it leans, across the tablet (x right, y
    /// down; length 0 upright to 1 flat), if the tablet tells.
    pub tilt: Option<[f32; 2]>,
    /// Whether its eraser end is down (the brush then erases).
    pub eraser: bool,
}

impl PenState {
    /// How the pen leans along and across a stroke going the way of
    /// `angle` on screen (radians, y down), 0 upright to 1 flat.
    pub(crate) fn lean(&self, angle: f32) -> glam::Vec2 {
        let Some(tilt) = self.tilt.map(glam::Vec2::from).filter(|t| t.is_finite()) else {
            return glam::Vec2::ZERO;
        };
        let tilt = tilt.clamp_length_max(1.0);
        let along = glam::Vec2::from_angle(angle);
        glam::Vec2::new(tilt.dot(along), tilt.dot(along.perp()))
    }
}

/// What a tablet told of its pen since the last frame, for the views'
/// brushes ([decision 0337](../../../docs/decisions/0337-strokes-follow-the-hand.md)).
#[derive(Debug, Clone, Default)]
pub(crate) struct Tablet {
    /// Its states since then, oldest first: many a frame.
    pub(crate) readings: Vec<PenState>,
    /// Its state now, if the pen is near.
    pub(crate) now: Option<PenState>,
}

impl Tablet {
    /// Hands it to whatever takes the pointer this frame.
    pub(crate) fn tell(self, ctx: &egui::Context) {
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("tablet_pen"), std::sync::Arc::new(self)));
    }

    /// What was told this frame.
    pub(crate) fn told(ctx: &egui::Context) -> std::sync::Arc<Self> {
        ctx.data(|d| d.get_temp(egui::Id::new("tablet_pen")))
            .unwrap_or_default()
    }

    /// The times its pen was pressed down, each with the states of it, in
    /// order.
    pub(crate) fn presses(&self) -> Vec<Vec<PenState>> {
        let one = self.now.as_slice();
        let readings = if self.readings.is_empty() {
            one
        } else {
            &self.readings
        };
        readings
            .chunk_by(|a, b| (a.pressure > 0.0) == (b.pressure > 0.0))
            .filter(|run| run[0].pressure > 0.0)
            .map(<[PenState]>::to_vec)
            .collect()
    }
}

/// The way of a stroke between the places a mouse or pen tells of: bent
/// where they lie far apart, as the hand went, instead of corner by corner
/// ([decision 0337](../../../docs/decisions/0337-strokes-follow-the-hand.md)).
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Way {
    last: Option<glam::Vec2>,
    /// The way to the last place from the one before, and which way it was
    /// going as it got there.
    came: glam::Vec2,
    arrived: glam::Vec2,
}

impl Way {
    /// Places nearer than this, in points, are joined straight.
    const NEAR: f32 = 6.0;

    /// Starts afresh at `at`.
    pub(crate) fn begin(at: glam::Vec2) -> Self {
        Self {
            last: Some(at),
            came: glam::Vec2::ZERO,
            arrived: glam::Vec2::ZERO,
        }
    }

    /// On to `to`: the places to go through, the last of them `to`, each
    /// with how far along it is, 0 to 1.
    pub(crate) fn on(&mut self, to: glam::Vec2) -> Vec<(glam::Vec2, f32)> {
        let from = self.last.replace(to).unwrap_or(to);
        let came = std::mem::replace(&mut self.came, to - from);
        let (by, far) = (to - from, from.distance(to));
        let arrived = std::mem::replace(&mut self.arrived, by);
        if !far.is_finite() || far < Self::NEAR {
            return vec![(to, 1.0)];
        }
        // Between two places on a round way it turns half as much as from
        // one stretch to the next, before and after each: so it leaves the
        // last place the way it got there, and turns on as much to the next.
        // Not where it turned a corner, or came such a short way that the
        // direction says little.
        let turned = came.angle_to(by);
        let turn = turned.abs().to_degrees();
        let smooth = |v: f32| v.clamp(0.0, 1.0);
        let bend = if came == glam::Vec2::ZERO || !turn.is_finite() {
            0.0
        } else {
            smooth((75.0 - turn) / 30.0) * smooth((came.length() / far - 0.15) / 0.35)
        };
        let leaves = by.lerp(arrived.normalize_or_zero() * far, bend);
        let arrives = if bend > 0.0 {
            glam::Vec2::from_angle(turned * 0.5 * bend).rotate(by)
        } else {
            by
        };
        self.arrived = arrives;
        let count = (far / 4.0).ceil().clamp(1.0, 64.0) as u32;
        (1..=count)
            .map(|i| {
                if i == count {
                    return (to, 1.0);
                }
                let t = i as f32 / count as f32;
                let left = 1.0 - t;
                // From one place to the other, leaving one way and arriving
                // the other.
                let at = from * (left * left * (1.0 + 2.0 * t))
                    + to * (t * t * (3.0 - 2.0 * t))
                    + leaves * (t * left * left)
                    - arrives * (t * t * left);
                (at, t)
            })
            .collect()
    }
}

/// The shape of a pressure curve: how fast size or flow grows as the pen
/// presses harder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Curve {
    /// Grows quickly at first: light touches already paint well.
    Soft,
    /// In step with the pressure.
    #[default]
    Even,
    /// Grows slowly at first: a firm press is needed.
    Firm,
}

impl Curve {
    /// Every curve, in the order Attributes lists them.
    pub(crate) const ALL: [Curve; 3] = [Self::Soft, Self::Even, Self::Firm];

    /// Its number in kept brushes.
    pub(crate) fn index(self) -> u8 {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as u8
    }

    /// The curve kept as `index`, if known.
    pub(crate) fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    fn power(self) -> f32 {
        match self {
            Self::Soft => 0.6,
            Self::Even => 1.0,
            Self::Firm => 1.7,
        }
    }
}

/// How pressure changes a brush setting.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PressureCurve {
    /// Whether pressure changes it at all.
    pub(crate) on: bool,
    /// The share of the setting at the lightest touch, 0 to 1.
    pub(crate) least: f32,
    /// How it grows in between.
    pub(crate) curve: Curve,
}

impl PressureCurve {
    /// The share of the setting at `pressure` (none: a mouse, full).
    pub(crate) fn share(&self, pressure: Option<f32>) -> f32 {
        let Some(p) = pressure.filter(|_| self.on) else {
            return 1.0;
        };
        let p = if p.is_finite() {
            p.clamp(0.0, 1.0)
        } else {
            1.0
        };
        let least = self.least.clamp(0.0, 1.0);
        least + (1.0 - least) * p.powf(self.curve.power())
    }
}

/// The longest string of the lazy mouse, at full smoothing, in points.
pub(crate) const SMOOTHING_REACH: f32 = 60.0;

/// Moves `brush` toward `pointer` on a string `reach` long: it stays
/// put while the pointer is within reach, and is pulled along behind it
/// beyond. Returns whether it moved.
pub(crate) fn follow(brush: &mut glam::Vec2, pointer: glam::Vec2, reach: f32) -> bool {
    let gap = pointer - *brush;
    let length = gap.length();
    if !length.is_finite() || length <= reach {
        return false;
    }
    *brush += gap * (1.0 - reach / length);
    true
}

/// The pen's pressure in this frame's touch events (a pen through the
/// system), if any: `Some(None)` when the pen lifted.
pub(crate) fn touch_pressure(ctx: &egui::Context) -> Option<Option<f32>> {
    ctx.input(|i| {
        let mut out = None;
        for event in &i.events {
            if let egui::Event::Touch { phase, force, .. } = event {
                out = match phase {
                    egui::TouchPhase::End | egui::TouchPhase::Cancel => Some(None),
                    _ => force.map(|f| Some(f.clamp(0.0, 1.0))).or(out),
                };
            }
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    #[test]
    fn curves_turn_pressure_into_a_share() {
        let even = PressureCurve {
            on: true,
            least: 0.2,
            curve: Curve::Even,
        };
        assert_eq!(even.share(None), 1.0, "a mouse paints fully");
        assert!((even.share(Some(0.0)) - 0.2).abs() < 1e-6);
        assert!((even.share(Some(1.0)) - 1.0).abs() < 1e-6);
        assert!((even.share(Some(0.5)) - 0.6).abs() < 1e-6);
        let soft = PressureCurve {
            curve: Curve::Soft,
            ..even
        };
        let firm = PressureCurve {
            curve: Curve::Firm,
            ..even
        };
        assert!(soft.share(Some(0.3)) > even.share(Some(0.3)));
        assert!(firm.share(Some(0.3)) < even.share(Some(0.3)));
        let off = PressureCurve { on: false, ..even };
        assert_eq!(off.share(Some(0.1)), 1.0);
        assert_eq!(even.share(Some(f32::NAN)), 1.0);
        assert_eq!(even.share(Some(7.0)), 1.0);
    }

    #[test]
    fn a_way_of_far_places_is_bent_as_the_hand_went() {
        // Round a circle of 100, a place every 30 degrees.
        let place = |i: u32| Vec2::from_angle((i as f32 * 30.0).to_radians()) * 100.0;
        let mut way = Way::begin(place(0));
        let mut off = 0.0f32;
        for i in 1..24 {
            let points = way.on(place(i));
            assert_eq!(points.last(), Some(&(place(i), 1.0)));
            if i > 2 {
                for (p, _) in points {
                    off = off.max((p.length() - 100.0).abs());
                }
            }
        }
        // Straight pieces would be 3.4 off.
        assert!(off < 0.9, "{off}");
    }

    #[test]
    fn a_straight_way_stays_straight_and_a_corner_a_corner() {
        let mut way = Way::begin(Vec2::ZERO);
        for x in [40.0, 90.0, 110.0] {
            let points = way.on(Vec2::new(x, 0.0));
            assert!(points.iter().all(|(p, _)| p.y.abs() < 1e-3));
            assert!(points.windows(2).all(|w| w[0].0.x < w[1].0.x));
        }
        // Square to where it came from: straight there.
        let points = way.on(Vec2::new(110.0, 50.0));
        assert!(points.iter().all(|(p, _)| (p.x - 110.0).abs() < 1e-3));
        // A short way before a long one says little about its direction.
        let mut way = Way::begin(Vec2::ZERO);
        way.on(Vec2::new(1.0, 1.0));
        let points = way.on(Vec2::new(61.0, 1.0));
        assert!(points.iter().all(|(p, _)| (p.y - 1.0).abs() < 1e-3));
        // Nowhere, and nonsense.
        assert_eq!(way.on(Vec2::new(61.0, 1.0)).len(), 1);
        assert_eq!(way.on(Vec2::splat(f32::NAN)).len(), 1);
        assert_eq!(way.on(Vec2::ZERO).len(), 1);
    }

    #[test]
    fn a_pens_lean_goes_by_the_way_of_the_stroke() {
        let pen = PenState {
            pressure: 1.0,
            tilt: Some([0.6, 0.0]),
            eraser: false,
        };
        // Leaning right, along a stroke to the right and across one down.
        assert!((pen.lean(0.0) - Vec2::new(0.6, 0.0)).length() < 1e-5);
        let down = pen.lean(std::f32::consts::FRAC_PI_2);
        assert!((down - Vec2::new(0.0, -0.6)).length() < 1e-5);
        let odd = PenState {
            tilt: Some([f32::NAN, 9.0]),
            ..pen
        };
        assert_eq!(odd.lean(1.0), Vec2::ZERO);
        assert_eq!(PenState { tilt: None, ..pen }.lean(1.0), Vec2::ZERO);
    }

    #[test]
    fn the_lazy_brush_follows_on_a_string() {
        let mut brush = Vec2::ZERO;
        assert!(!follow(&mut brush, Vec2::new(10.0, 0.0), 20.0));
        assert_eq!(brush, Vec2::ZERO, "within reach, it stays");
        assert!(follow(&mut brush, Vec2::new(50.0, 0.0), 20.0));
        assert!((brush - Vec2::new(30.0, 0.0)).length() < 1e-4);
        assert!(!follow(&mut brush, Vec2::splat(f32::NAN), 20.0));
        // No string: it is the pointer.
        assert!(follow(&mut brush, Vec2::new(31.0, 0.0), 0.0));
        assert_eq!(brush, Vec2::new(31.0, 0.0));
    }
}
