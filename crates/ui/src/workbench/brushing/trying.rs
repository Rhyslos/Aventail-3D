//! Trying paint out ([decision 0350](../../../../../docs/decisions/0350-clean-lines-and-shapes.md)):
//! a line or a shape is painted for real before it is asked for, on a copy
//! of its layer that only the views show. Nothing is in the project, so
//! there is nothing to undo. What is then laid is that very paint.
//!
//! The painting is done on a thread of its own, and a frame waits a moment
//! for it ([`PATIENCE`]). (How much of it that is enough for isn't measured
//! yet.)

use super::{BrushSession, Workbench};
use crate::attributes::BrushSettings;
use crate::background::Task;
use crate::drawing::SceneDrawing;
use paint::TextureSet;
use std::sync::Arc;
use std::time::Duration;

/// How long a frame waits for the paint it asked for.
const PATIENCE: Duration = Duration::from_millis(12);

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
}

/// What is tried out.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tried {
    Line(super::lines::Straight),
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

/// The trial shown, and the one being painted.
#[derive(Debug, Default)]
pub(in crate::workbench) struct Trials {
    done: Option<(TriedOf<Tried>, Trial)>,
    /// The set of the one done, as the views show it, and its material.
    shown: Option<(String, Arc<TextureSet>)>,
    under_way: Option<(TriedOf<Tried>, Task<Trial>)>,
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
        self.under_way.is_some()
    }

    /// The stroke tried out, once painted.
    #[cfg(test)]
    pub(in crate::workbench) fn is_shown(&self) -> bool {
        self.done.is_some()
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
            (Some(of), Ok(trial)) => {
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
                    paint(&mut trial.session);
                    trial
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
        self.bakes.guides.try_out(trials.shown.as_ref());
    }
}
