//! Changes to a shape's settings and recorded edits that take long to work
//! out ([decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)):
//! a heavy bevel being dragged, or an unwrap made again because an edit
//! under it changed. They are worked out on a copy of the document, away
//! from the interface thread, and land with the shape ready.
//!
//! While a value is dragged, only the newest is worked out next: the view
//! shows the last one that is ready, and the panel the value asked for.
//! What a light shape takes is done at once, as ever.

use super::Workbench;
use super::long_work::First;
use super::modelling::ModellingSession;
use crate::background::Task;
use crate::text::tr;
use scene::{Command, Document, ObjectId, Protected, StepId};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

/// A change asked for.
#[derive(Debug, Clone)]
pub(super) struct Asked {
    /// What the status bar calls it, and the undo step.
    pub(super) label: String,
    /// The changes with the same key are one drag, or one value typed, and
    /// one undo step.
    pub(super) key: Option<u64>,
    pub(super) commands: Vec<Command>,
    /// The objects it changes.
    pub(super) ids: BTreeSet<ObjectId>,
    /// The document as it was before the drag, when each change takes the
    /// place of the last (a tool's); without it, each is made to what the
    /// last left (a setting's).
    pub(super) before: Option<Arc<Document>>,
}

/// The change being worked out.
#[derive(Debug)]
struct Running {
    asked: Asked,
    task: Task<Result<Box<Document>, String>>,
    /// What keeps the shapes as they are.
    protection: u64,
    /// The last step when it started.
    after: Option<StepId>,
}

/// The change being worked out, and the newest one asked for since.
#[derive(Debug, Default)]
pub(super) struct Reworking {
    running: Option<Running>,
    next: Option<Asked>,
    /// The step the drag under way has made so far.
    step: Option<StepId>,
    /// A tool's drag that has ended, to be finished with its last change.
    ended: Option<ModellingSession>,
}

impl Reworking {
    /// Whether a change is still being worked out.
    pub(super) fn busy(&self) -> bool {
        self.running.is_some()
    }

    /// Why a new drag on the objects `ids` must wait, if it must: they are
    /// about to change, or it would take long too (`slow`), and only one
    /// change is worked out at a time.
    pub(super) fn in_the_way(&self, ids: &[ObjectId], slow: bool) -> Option<String> {
        let asked = &self.running.as_ref()?.asked;
        (slow || ids.iter().any(|id| asked.ids.contains(id)))
            .then(|| still_worked_out(&asked.label))
    }

    /// What is worked out, how long it has been, and how far it is.
    pub(super) fn work(&self) -> Option<(&str, Duration, &mesh::watch::Watch)> {
        let running = self.running.as_ref()?;
        let label = running.asked.label.as_str();
        Some((label, running.task.age(), running.task.watch()))
    }
}

/// The objects whose recorded edits `command` has worked out again.
fn reworks(command: &Command) -> &[ObjectId] {
    match command {
        Command::SetPrimitive { ids, .. } => ids,
        Command::ReplaceOperation { id, .. }
        | Command::SetEditEnabled { id, .. }
        | Command::DeleteEdit { id, .. }
        | Command::ChangeLayer { id, .. }
        | Command::Freeze { id, .. } => std::slice::from_ref(id),
        _ => &[],
    }
}

/// Carries `asked` out on `work`, with its shapes worked out.
fn carry_out(mut work: Document, asked: Asked) -> Result<Box<Document>, String> {
    for command in asked.commands {
        let done = match asked.key {
            Some(key) => work.execute_labelled(command, asked.label.as_str(), Some(key)),
            None => work.execute(command),
        };
        done.map_err(|why| why.to_string())?;
    }
    for id in asked.ids {
        if mesh::watch::stopped() {
            break;
        }
        work.scene().evaluated(id);
    }
    Ok(Box::new(work))
}

impl Workbench {
    /// Carries `command` out as one undo step (merged under `key`, if one
    /// is given), on another thread when it could take long.
    pub(super) fn run_or_rework(
        &mut self,
        command: Command,
        key: Option<u64>,
    ) -> Result<(), String> {
        let ids = reworks(&command);
        let scene = self.document.scene();
        if !self.long_work.at_once && ids.iter().any(|id| scene.may_take_long(*id)) {
            let asked = Asked {
                label: command.describe(scene),
                key,
                ids: ids.iter().copied().collect(),
                commands: vec![command],
                before: None,
            };
            return self.rework(asked);
        }
        match key {
            Some(key) => self.document.execute_merging(command, key),
            None => self.document.execute(command),
        }
        .map_err(|why| why.to_string())
    }

    /// Has `asked` worked out, or, while an earlier change of the same drag
    /// is, next. What is quick is done when this returns; why it can't be
    /// done, if that is known by then.
    pub(super) fn rework(&mut self, asked: Asked) -> Result<(), String> {
        let work = &mut self.long_work.reworking;
        if let Some(running) = &work.running {
            if asked.key.is_none() || running.asked.key != asked.key {
                return Err(still_worked_out(&running.asked.label));
            }
            self.attributes.asked = asked.commands.last().cloned();
            work.next = Some(asked);
            return Ok(());
        }
        if self.document.last_merge_key() != asked.key {
            work.step = None;
        }
        self.document
            .may_change(&asked.commands)
            .map_err(|why| why.to_string())?;
        self.start_rework(asked);
        self.take_rework(self.long_work.patience, false)
    }

    fn start_rework(&mut self, asked: Asked) {
        let document = asked.before.as_deref().unwrap_or(&self.document);
        let work = document.copy_for_work();
        let first: First = self.long_work.first.clone();
        let does = asked.clone();
        let task = Task::start(move || {
            first.run();
            carry_out(work, does)
        });
        let protection = self.document.protect(Protected {
            shapes: asked.ids.clone(),
            why: still_worked_out(&asked.label),
            ..Protected::default()
        });
        self.attributes.asked = asked.commands.last().cloned();
        self.long_work.reworking.running = Some(Running {
            asked,
            task,
            protection,
            after: self.document.last_step(),
        });
    }

    /// Takes in the change being worked out if it is done, waiting
    /// `patience`, and starts on the newest asked for since. While a mouse
    /// button is held (`dragging`), only if nothing was done meanwhile: a
    /// drag of something else builds on its own last step.
    pub(super) fn take_rework(&mut self, patience: Duration, dragging: bool) -> Result<(), String> {
        let last = self.document.last_step();
        let work = &mut self.long_work.reworking;
        let Some(running) = &work.running else {
            return Ok(());
        };
        if dragging && running.after != last {
            return Ok(());
        }
        let Some(done) = running.task.finished(patience) else {
            return Ok(());
        };
        let Some(running) = work.running.take() else {
            return Ok(());
        };
        self.document.unprotect(running.protection);
        let landed = done
            .and_then(|done| done)
            .and_then(|done| self.land_rework(&running.asked, *done));
        if let Err(why) = landed {
            self.long_work.reworking = Reworking::default();
            self.attributes.asked = None;
            return Err(why);
        }
        if let Some(next) = self.long_work.reworking.next.take() {
            self.start_rework(next);
            return Ok(());
        }
        self.attributes.asked = None;
        let step = self.long_work.reworking.step;
        if let Some(session) = self.long_work.reworking.ended.take()
            && step == self.document.last_step()
        {
            self.finish_modelling(&session);
        }
        Ok(())
    }

    /// Lands `done`, what `asked` came to.
    fn land_rework(&mut self, asked: &Asked, done: Document) -> Result<(), String> {
        let earlier = self.long_work.reworking.step;
        let Some(key) = asked.key else {
            return self
                .document
                .land(done)
                .map(|_| ())
                .map_err(|why| why.to_string());
        };
        let mut on_top = true;
        if asked.before.is_some()
            && !self.document.abandon(key)
            && let Some(step) = earlier.filter(|s| self.document.has_step(*s))
        {
            // Something was done since: its step is changed where it is.
            on_top = false;
            self.document
                .land_in_place_of(done, step)
                .map_err(|why| why.to_string())?;
        } else {
            self.document
                .land_merging(done, key)
                .map_err(|why| why.to_string())?;
        }
        if on_top {
            let ours = self.document.last_merge_key() == Some(key);
            self.long_work.reworking.step = self.document.last_step().filter(|_| ours);
        }
        Ok(())
    }

    /// A tool's drag has ended: it is finished now, or once its last
    /// change is worked out.
    pub(super) fn end_modelling(&mut self, session: ModellingSession) {
        if self.long_work.reworking.busy() {
            self.long_work.reworking.ended = Some(session);
        } else {
            self.finish_modelling(&session);
        }
    }

    /// Ends the change being worked out, keeping what the drag has shown.
    /// What it was called, if there was one.
    pub(super) fn stop_rework(&mut self) -> Option<String> {
        let stopped = std::mem::take(&mut self.long_work.reworking);
        self.attributes.asked = None;
        let running = stopped.running?;
        self.document.unprotect(running.protection);
        Some(running.asked.label)
    }

    /// Before an undo: the change still being worked out, if nothing was
    /// done since, is the newest thing. Stopping it is the undo, unless its
    /// drag has made a step already, which is then undone. What it was
    /// called, in the first case.
    pub(super) fn undo_rework(&mut self) -> Option<String> {
        let last = self.document.last_step();
        let work = &self.long_work.reworking;
        if work.running.as_ref()?.after != last {
            return None;
        }
        let made = work.step.is_some() && work.step == last;
        let label = self.stop_rework();
        label.filter(|_| !made)
    }
}

/// Why something must wait for the change called `label`.
fn still_worked_out(label: &str) -> String {
    crate::trf!(
        "{} is still being worked out: wait for it, or press Stop in the status bar",
        label
    )
}

/// The status bar's words on Stop for the change called `label`.
pub(super) fn stop_help(label: &str) -> String {
    crate::trf!("Stop {}: the shape stays as it is shown", label)
}

/// What is said once it is stopped.
pub(super) fn stopped_note(label: &str) -> String {
    crate::trf!("Stopped {}: the shape stays as it is shown.", label)
}

/// Why a save waits while a change is being worked out.
pub(super) fn save_waits() -> String {
    tr("The shape is still being worked out: that starts by itself once it's done.").to_string()
}
