//! Trying paint out ([decision 0350](../../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! a line or a shape is painted for real before it is asked for, on a copy
//! of its layer that only the views show. Nothing is in the project, so
//! there is nothing to undo. What is then laid is that very paint.
//!
//! The painting is done on a thread of its own, and a frame waits a moment
//! for it ([`PATIENCE`]) before it shows the last one instead.

use super::lines::Straight;
use super::{BrushSession, Workbench};
use crate::attributes::BrushSettings;
use crate::background::Task;
use crate::drawing::SceneDrawing;
use crate::paint_layers::own_texture;
use paint::TextureSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a frame waits for the paint it asked for.
const PATIENCE: Duration = Duration::from_millis(12);

/// Painting a line for longer than this is long, in frames.
const LONG: Duration = Duration::from_millis(25);

/// How far apart, as a share of the brush, the dabs of a line that is long
/// to paint lie while the pointer moves it: the rim between two goes in by a
/// twentieth of the radius.
const APART: f32 = 0.3;

/// How long laying it waits: until it is there, but not for ever.
const LAYING: Duration = Duration::from_secs(20);

/// What a trial was made of: the same again gives the same paint.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TriedOf<T> {
    pub(super) what: T,
    pub(super) settings: BrushSettings,
    /// How far the project was, and where which shapes stood.
    pub(super) revision: u64,
    pub(super) shapes: u64,
    /// The layer chosen, and what else decides where the paint goes.
    pub(super) on: (Option<String>, Option<paint::LayerPath>, bool),
    /// The picture over the views, where it plays a part, and where it lies.
    pub(super) picture: Option<(u64, crate::attributes::brush_rows::ProjectionSettings)>,
}

/// What is tried out.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tried {
    /// And whether with fewer dabs than what is laid.
    Line(Straight, bool),
    Shape(super::shaping::OnBoard),
}

/// A stroke painted on its own copy of the layer.
#[derive(Debug)]
pub(super) struct Trial {
    pub(super) session: BrushSession,
    /// The texture set with its layer in it, as the stroke found it.
    pub(super) set: TextureSet,
}

/// The work that paints a trial.
pub(super) type Painting = Box<dyn FnOnce(&mut BrushSession) + Send>;

/// A trial, and how long painting it took.
type Timed = (Trial, Duration);

/// The trial shown, and the one being painted.
#[derive(Debug, Default)]
pub(in crate::workbench) struct Trials {
    done: Option<(TriedOf<Tried>, Trial)>,
    /// The set of the one done, as the views show it, and its material.
    shown: Option<(String, Arc<TextureSet>)>,
    under_way: Option<(TriedOf<Tried>, Task<Timed>)>,
    /// The line shown a frame ago, to tell whether the pointer moves.
    line: Option<Straight>,
    /// Whether the last line painted as it will be laid took long
    /// ([`LONG`]): until the pointer stands still, lines are then painted
    /// with fewer dabs.
    slow: bool,
    /// Whether what was asked for last has fewer dabs than what is laid.
    rough: bool,
    /// How long the last such line took, for the heavy painting check.
    #[cfg(test)]
    pub(in crate::workbench) rough_took: Duration,
    /// Why nothing can be painted, for the last one asked for.
    refused: Option<(TriedOf<Tried>, String)>,
    /// How long a frame waits, in place of [`PATIENCE`]: the tests wait
    /// until it is there.
    #[cfg(test)]
    pub(in crate::workbench) as_the_app_does: bool,
}

impl Trials {
    /// `usual`, or in tests long enough for it to be there.
    pub(super) fn waits(&self, usual: Duration) -> Duration {
        #[cfg(test)]
        if !self.as_the_app_does {
            return LAYING;
        }
        usual
    }

    /// Whether some paint is still on its way.
    pub(in crate::workbench) fn busy(&self) -> bool {
        self.under_way.is_some() || self.rough
    }

    /// What to show `line` as, and with which of `settings`. While the
    /// pointer moves a line that takes long, dabs that overlap lie further
    /// apart, so there are fewer: each spot keeps the strongest dab, so
    /// only its rim tells. Standing still, it is painted as it will be laid.
    pub(super) fn line(
        &mut self,
        line: Straight,
        mut settings: BrushSettings,
    ) -> (Tried, BrushSettings) {
        let moves = self.line.replace(line) != Some(line);
        // (Growing dabs would each move to another place.)
        let grows = settings.brush.growing().is_some();
        let spacing = &mut settings.brush.spacing;
        self.rough = moves && self.slow && *spacing < APART && !grows;
        if self.rough {
            *spacing = APART;
        }
        (Tried::Line(line, self.rough), settings)
    }

    /// The stroke tried out, once painted.
    #[cfg(test)]
    pub(in crate::workbench) fn is_shown(&self) -> bool {
        self.done.is_some()
    }

    /// Whether what was asked for last has fewer dabs than what is laid.
    #[cfg(test)]
    pub(in crate::workbench) fn is_rough(&self) -> bool {
        self.rough
    }

    /// Takes in what is painted, waiting for it `patience` at most.
    fn collect(&mut self, patience: Duration) {
        let Some((_, task)) = &self.under_way else {
            return;
        };
        let Some(done) = task.finished(patience) else {
            return;
        };
        let of = self.under_way.take().map(|(of, _)| of);
        // (One that went wrong is not tried again until something changes:
        // the lines round it still show.)
        match (of, done) {
            (Some(of), Ok((trial, took))) => {
                match of.what {
                    Tried::Line(_, false) => self.slow = took > self.waits(LONG),
                    #[cfg(test)]
                    Tried::Line(_, true) => self.rough_took = took,
                    _ => {}
                }
                self.done = Some((of, trial));
                self.shown = None;
            }
            (Some(of), Err(why)) => self.refused = Some((of, why)),
            (None, _) => {}
        }
    }

    /// Lets go of all of it.
    pub(in crate::workbench) fn clear(&mut self) {
        self.done = None;
        self.shown = None;
        self.refused = None;
        (self.line, self.rough) = (None, false);
        if let Some((_, task)) = self.under_way.take() {
            task.watch().stop();
        }
    }
}

/// A number for the shapes shown and where they stand: another when one is
/// changed, moved, hidden or shown.
fn shapes_of(drawing: &SceneDrawing) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut sum = DefaultHasher::new();
    for item in &drawing.items {
        (item.id, Arc::as_ptr(&item.drawn) as usize, item.outline).hash(&mut sum);
        for v in item.transform.to_cols_array() {
            v.to_bits().hash(&mut sum);
        }
    }
    sum.finish()
}

impl Workbench {
    /// What a trial of `what` is made of now.
    pub(super) fn tried_of(&self, drawing: &SceneDrawing, what: Tried) -> TriedOf<Tried> {
        let material = self.paint_layers.material(&self.document);
        let path = material.as_deref().and_then(|m| {
            let set = self.document.scene().paint().set(m)?;
            self.paint_layers.active(m, set)
        });
        TriedOf {
            what,
            settings: self.attributes.brush,
            revision: self.document.revision(),
            shapes: shapes_of(drawing),
            on: (material, path, self.paint_layers.editing_mask()),
            picture: self.picture_used(),
        }
    }

    /// Shows what `of` paints: `open` gives a stroke to paint it with, and
    /// the work of painting it, done on a thread of its own. The trial before stays in sight until it is
    /// there. Why nothing can be painted, if so.
    pub(super) fn try_out(
        &mut self,
        of: TriedOf<Tried>,
        open: impl FnOnce(&mut Self) -> Result<(Trial, Painting), String>,
    ) -> Option<String> {
        let trials = &mut self.brushing.trial;
        trials.collect(Duration::ZERO);
        // What was painted for another state of things isn't true now.
        if (trials.done.as_ref()).is_some_and(|(d, _)| {
            d.revision != of.revision || d.on != of.on || d.shapes != of.shapes
        }) {
            trials.done = None;
        }
        if let Some((for_it, why)) = &trials.refused {
            if *for_it == of {
                return Some(why.clone());
            }
            trials.refused = None;
        }
        let there = (trials.done.as_ref()).is_some_and(|(d, _)| *d == of);
        // One is painted at a time: the newest asked for comes after it.
        if there || trials.under_way.is_some() {
            return None;
        }
        match open(self) {
            Ok((mut trial, paint)) => {
                let task = Task::start(move || {
                    let begun = Instant::now();
                    paint(&mut trial.session);
                    (trial, begun.elapsed())
                });
                let trials = &mut self.brushing.trial;
                trials.under_way = Some((of, task));
                let patience = trials.waits(PATIENCE);
                trials.collect(patience);
                None
            }
            Err(why) => {
                self.brushing.trial.done = None;
                self.brushing.trial.refused = Some((of, why.clone()));
                Some(why)
            }
        }
    }

    /// The paint tried out for `of`, waited for if it is on its way.
    pub(super) fn take_trial(&mut self, of: &TriedOf<Tried>) -> Option<Trial> {
        let trials = &mut self.brushing.trial;
        if trials.under_way.as_ref().is_some_and(|(o, _)| o == of) {
            trials.collect(LAYING);
        }
        if trials.done.as_ref().is_some_and(|(d, _)| d == of) {
            trials.shown = None;
            return trials.done.take().map(|(_, trial)| trial);
        }
        None
    }

    /// Lays a stroke that was tried out: it becomes the stroke under way,
    /// already painted, and is given to the project.
    pub(super) fn lay_trial(&mut self, trial: Trial) {
        self.brushing.trial.clear();
        let Trial { mut session, set } = trial;
        if !session.painted {
            return;
        }
        session.to_give = true;
        self.take_up(session, &set);
        self.note_colour_used();
        self.give_stroke();
    }

    /// The texture set of the trial shown, and its material, for the views.
    pub(in crate::workbench) fn show_trial(&mut self) {
        let trials = &mut self.brushing.trial;
        match &mut trials.done {
            Some((_, trial)) if trial.session.painted => {
                if trials.shown.is_none() {
                    let session = &mut trial.session;
                    let now = self.document.scene().paint().set(&session.material);
                    // (Its own idea of its layer stays: it isn't in the
                    // project.)
                    let own = session.own.clone();
                    let set = session.painted_into(now, false).map(Arc::new);
                    session.own = own;
                    trials.shown = set.map(|set| (session.material.clone(), set));
                }
            }
            _ => trials.shown = None,
        }
        // On an object that shares the standard material it shows there
        // alone, as its paint will once it is laid (decision 0232).
        let on = trials.done.as_ref().and_then(|(_, trial)| {
            let super::StrokePlace::Model { id, .. } = trial.session.place else {
                return None;
            };
            let material = &trial.session.material;
            own_texture::needs_own(self.document.scene(), id, material).then_some(id)
        });
        self.bakes.guides.try_out(trials.shown.as_ref(), on);
    }
}
