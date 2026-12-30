//! Laying a stroke's dabs away from the interface ([decision 0361](../../../../../docs/decisions/0361-big-dabs-on-heavy-models.md)):
//! a dab as big as a heavy model reaches a hundred thousand triangles and
//! millions of texels, and the window mustn't stand still for them, neither
//! as the pen touches down nor as it is lifted.
//!
//! The canvases go to a thread of their own with the dabs a frame brought. A
//! frame waits a moment for them ([`PATIENCE`]), so that ordinary strokes
//! show in the frame they are painted in; what is there later shows in the
//! next one. Dabs found meanwhile wait, and are laid after, in order: the
//! paint is the same however it is shared out. A stroke let go of before its
//! last dabs are laid ends once they are, and before anything else is done.

use super::super::Workbench;
use super::{BrushSession, StrokePlace};
use crate::background::Task;
use glam::{Mat4, Vec2};
use paint::{Channel, Dab, DabJob, DepthMap, PaintSurface, StrokeCanvas, Target, View};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How long a frame waits for the paint of the dabs it brought, in all.
const PATIENCE: Duration = Duration::from_millis(30);

/// How long a frame waits for paint that is late already, and for a stroke's
/// last: waiting as long again in every frame would only hold the window up.
const LATE: Duration = Duration::from_millis(10);

/// How long the frames after a stroke was let go of wait: its paint shows as
/// soon as it is there, and nothing more is drawn that it could lag behind.
const LET_GO: Duration = Duration::from_millis(4);

/// How long is waited at a time for paint that must be there.
const AT_A_TIME: Duration = Duration::from_secs(1);

/// The canvases a stroke paints: its layer's, and each realism channel's
/// with the value it paints there.
#[derive(Debug)]
pub(super) struct Canvases {
    pub(super) colour: StrokeCanvas,
    pub(super) channels: Vec<(Channel, StrokeCanvas, [u8; 4])>,
}

/// A dab found on the model, with all it is laid on.
#[derive(Debug, Clone)]
pub(super) struct Found {
    pub(super) on: Arc<On>,
    pub(super) brush: paint::Brush,
    pub(super) dab: Dab,
}

/// What dabs are laid on, seen from one side.
#[derive(Debug)]
pub(super) struct On {
    pub(super) surface: Arc<PaintSurface>,
    pub(super) slots: Vec<u32>,
    pub(super) model: Mat4,
    pub(super) view: View,
    pub(super) depth: Arc<DepthMap>,
}

impl Found {
    fn job(&self) -> DabJob<'_> {
        DabJob {
            target: Target {
                surface: &self.on.surface,
                slots: &self.on.slots,
                model: self.on.model,
                view: &self.on.view,
                depth: Some(&self.on.depth),
            },
            brush: self.brush,
            dab: self.dab,
            laying: paint::Laying::Fine,
        }
    }
}

impl Canvases {
    /// Lays `dabs` on all of them, each channel's with its own value in
    /// place of the colour. Where they land is worked out once for all.
    pub(super) fn lay(&mut self, dabs: &[Found]) {
        let jobs: Vec<DabJob<'_>> = dabs.iter().map(Found::job).collect();
        let size = self.colour.image().size();
        let alike = |c: &&(Channel, StrokeCanvas, [u8; 4])| c.1.image().size() == size;
        let ready = {
            let others = self.channels.iter().filter(alike).map(|(_, c, _)| c);
            let all: Vec<&StrokeCanvas> = std::iter::once(&self.colour).chain(others).collect();
            paint::ReadyDabs::for_canvases(&jobs, &all)
        };
        ready.paint(&mut self.colour, None);
        for (_, canvas, value) in &mut self.channels {
            if canvas.image().size() == size {
                ready.paint(canvas, Some(*value));
            } else {
                paint::ReadyDabs::new(&jobs, canvas.image().size()).paint(canvas, Some(*value));
            }
        }
    }

    /// What stands in for them while they are away: their pictures as they
    /// were last shown.
    fn stand_in(&self) -> Self {
        let channel = |(channel, canvas, value): &(Channel, StrokeCanvas, [u8; 4])| {
            (*channel, canvas.stand_in(), *value)
        };
        Self {
            colour: self.colour.stand_in(),
            channels: self.channels.iter().map(channel).collect(),
        }
    }
}

/// A stroke's dabs on their way onto its canvases.
#[derive(Debug, Default)]
pub(super) struct Laying {
    /// Whether they are laid on a thread. A stroke that is itself tried out
    /// on one lays them at once.
    pub(super) apart: bool,
    /// Those found, still to be laid.
    found: Vec<Found>,
    /// The canvases, away being painted.
    away: Option<Task<Canvases>>,
    /// The stroke was let go of, the pointer going this way on screen.
    pub(super) let_go: Option<Vec2>,
    /// Where they wait in tests.
    #[cfg(test)]
    gate: Option<Gate>,
}

/// Holds a stroke's paint up until it is opened, for tests: shut, open, or
/// broken, when painting goes wrong.
#[cfg(test)]
pub(in crate::workbench) type Gate = Arc<std::sync::atomic::AtomicU8>;

#[cfg(test)]
fn wait_at(gate: Option<Gate>) {
    use std::sync::atomic::Ordering::Relaxed;
    while let Some(gate) = &gate {
        match gate.load(Relaxed) {
            0 => std::thread::sleep(Duration::from_millis(2)),
            1 => return,
            _ => panic!("the brush broke"),
        }
    }
}

#[cfg(test)]
impl Laying {
    pub(super) fn wait_at(&mut self, gate: Option<&Gate>) {
        self.gate = gate.cloned();
    }
}

/// How the wait for a stroke's paint went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Waited {
    /// Nothing is away.
    There,
    /// It still is.
    Away,
    /// It went wrong, and what was painted is lost.
    Lost(String),
}

impl BrushSession {
    /// Lays `dabs`, now or as soon as may be.
    pub(super) fn lay(&mut self, dabs: Vec<Found>) {
        if self.laying.apart {
            self.laying.found.extend(dabs);
        } else {
            self.canvases.lay(&dabs);
        }
    }

    /// Whether its canvases are away.
    pub(super) fn is_away(&self) -> bool {
        self.laying.away.is_some()
    }

    /// Whether some of its paint is still to come.
    pub(super) fn is_behind(&self) -> bool {
        self.laying.away.is_some() || !self.laying.found.is_empty()
    }

    /// Sends the canvases off to have the dabs found laid on them. (Not
    /// while they are away.)
    pub(super) fn send_off(&mut self) {
        if self.laying.away.is_some() || self.laying.found.is_empty() {
            return;
        }
        let found = std::mem::take(&mut self.laying.found);
        let stand_in = self.canvases.stand_in();
        let mut canvases = std::mem::replace(&mut self.canvases, stand_in);
        #[cfg(test)]
        let gate = self.laying.gate.clone();
        self.laying.away = Some(Task::start(move || {
            #[cfg(test)]
            wait_at(gate);
            canvases.lay(&found);
            canvases
        }));
    }

    /// Waits `patience` at most for the canvases.
    pub(super) fn wait_for_canvases(&mut self, patience: Duration) -> Waited {
        let Some(task) = &self.laying.away else {
            return Waited::There;
        };
        match task.finished(patience) {
            None => Waited::Away,
            Some(done) => {
                self.laying.away = None;
                match done {
                    Ok(canvases) => {
                        self.canvases = canvases;
                        Waited::There
                    }
                    Err(why) => Waited::Lost(why),
                }
            }
        }
    }

    /// Forgets the dabs still to be laid, once the canvases are back.
    pub(super) fn drop_what_is_coming(&mut self) {
        self.laying.found.clear();
        while self.wait_for_canvases(AT_A_TIME) == Waited::Away {}
    }
}

/// How long a frame may still wait for paint.
#[derive(Debug)]
pub(super) struct Patience(Duration);

impl Default for Patience {
    fn default() -> Self {
        // (Tests that show no frame wait for it all.)
        let tests = Duration::from_secs(60);
        Self(if cfg!(test) { tests } else { PATIENCE })
    }
}

impl Workbench {
    /// A frame begins: it may wait for paint again. A stroke that was let go
    /// of ends first if anything is done but moving the pointer.
    pub(in crate::workbench) fn begin_brush_frame(&mut self, ctx: &egui::Context) {
        let session = self.brushing.session.as_ref();
        let usual = match session {
            Some(_) if self.stroke_let_go() => LET_GO,
            Some(session) if session.is_away() => LATE,
            _ => PATIENCE,
        };
        self.brushing.patience = Patience(self.brushing.trial.waits(usual));
        #[cfg(test)]
        if self.brushing.paint_gate.is_some() {
            self.brushing.patience = Patience(Duration::ZERO);
        }
        if ctx.input(|i| i.events.iter().any(does_something)) {
            self.end_stroke_let_go();
        }
    }

    /// Ends a stroke that was let go of now, waiting for its paint.
    pub(in crate::workbench) fn end_stroke_let_go(&mut self) {
        if self.stroke_let_go() {
            self.end_stroke();
        }
    }

    /// Whether the stroke was let go of, and only its last paint is still
    /// to come.
    fn stroke_let_go(&self) -> bool {
        let session = self.brushing.session.as_ref();
        session.is_some_and(|s| s.laying.let_go.is_some())
    }

    /// Has the paint of strokes wait at the gate returned until it is opened,
    /// the window going on meanwhile, for tests.
    #[cfg(test)]
    pub(in crate::workbench) fn gate_paint(&mut self) -> Gate {
        let gate = Gate::default();
        self.brushing.paint_gate = Some(Arc::clone(&gate));
        gate
    }

    /// Whether some of a stroke's paint is on its way.
    pub(in crate::workbench) fn laying_paint(&self) -> bool {
        let session = self.brushing.session.as_ref();
        session.is_some_and(|s| s.is_behind() || s.laying.let_go.is_some())
    }

    /// Waits for the canvases as long as this frame still may, or, when they
    /// `must` be there, until they are. Whether they are; a stroke whose
    /// paint was lost is over.
    pub(super) fn canvases_are_there(&mut self, must: bool) -> bool {
        let brushing = &mut self.brushing;
        let Some(session) = brushing.session.as_mut() else {
            return false;
        };
        loop {
            let begun = Instant::now();
            let patience = if must { AT_A_TIME } else { brushing.patience.0 };
            let waited = session.wait_for_canvases(patience);
            if !must {
                brushing.patience.0 = patience.saturating_sub(begun.elapsed());
            }
            match waited {
                Waited::There => return true,
                Waited::Away if must => {}
                Waited::Away => return false,
                Waited::Lost(why) => {
                    self.note = Some(crate::trf!("The stroke stopped: {}.", why));
                    brushing.session = None;
                    return false;
                }
            }
        }
    }

    /// The stroke is let go of: it ends now if its paint is there, or else
    /// in one of the frames that follow.
    pub(super) fn let_go_of_stroke(&mut self) {
        self.catch_up();
        let heading = self.way_on_screen(&self.attributes.brush.brush);
        if let Some(session) = self.brushing.session.as_mut() {
            session.laying.let_go = Some(heading);
        }
        let still = self.brushing.trial.waits(LATE);
        let patience = &mut self.brushing.patience.0;
        *patience = still.min(*patience);
        self.give_stroke();
        self.end_if_there();
    }

    /// Ends a stroke that was let go of, if its paint is there.
    pub(super) fn end_if_there(&mut self) {
        if !self.stroke_let_go() {
            return;
        }
        // (All that was found before is given first, then the last dabs of a
        // growing stroke are laid.)
        self.give_stroke();
        if self
            .brushing
            .session
            .as_ref()
            .is_some_and(|s| s.is_behind())
        {
            return;
        }
        self.finish_growing();
        self.give_stroke();
        if self
            .brushing
            .session
            .as_ref()
            .is_some_and(|s| !s.is_behind())
        {
            self.end_stroke();
        }
    }
}

/// Whether `event` may do something to the project or the brush: anything
/// but the pointer moving.
fn does_something(event: &egui::Event) -> bool {
    use egui::Event::{MouseMoved, PointerGone, PointerMoved, WindowFocused};
    !matches!(
        event,
        PointerMoved(_) | MouseMoved(_) | PointerGone | WindowFocused(_)
    )
}

/// What a stroke on the model at `place` is laid on, seen from the front and,
/// when mirroring, from the other side.
pub(super) fn laid_on(place: &StrokePlace) -> Option<(Arc<On>, Option<Arc<On>>)> {
    let StrokePlace::Model {
        slots,
        surface,
        model,
        view,
        depth,
        mirror,
        ..
    } = place
    else {
        return None;
    };
    let on = |view: View, depth: &Arc<DepthMap>| {
        Arc::new(On {
            surface: Arc::clone(surface),
            slots: slots.clone(),
            model: *model,
            view,
            depth: Arc::clone(depth),
        })
    };
    let other = mirror.as_ref().map(|m| on(m.view, &m.depth));
    Some((on(*view, depth), other))
}
