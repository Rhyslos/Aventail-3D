//! The long work the person waits for, done away from the interface
//! thread ([decision 0330](../../../../docs/decisions/0330-long-work-in-the-background.md)):
//! starting it, the status bar's progress and Stop, what waits for it,
//! and taking in its result.
//!
//! Two kinds of work go through here:
//! - a **command** that takes long (the UV tools): it runs on a workbench
//!   of its own with a copy of the document ([`Workbench::do_away`]), and
//!   everything it did lands as one undo step. One at a time;
//! - **paint** that has to follow a change of the model or the texture
//!   size (`paint_following`): it lands in the step of the change that
//!   brought it about. One for each material.
//!
//! Work is started at once and given a moment ([`PATIENCE`]): done by
//! then, it lands in the same frame, as if it had never left. What takes
//! longer shows in the status bar, and what it relies on is protected
//! meanwhile (`scene::Protected`), so its result always lands on just what
//! it was worked out from.

use super::{Workbench, WorkbenchAction};
use crate::background::Task;
use crate::text::tr;
use egui::Ui;
use scene::{Document, ObjectId, Protected, StepId};
use std::collections::BTreeSet;
use std::time::Duration;

/// How long the window waits for work it starts: what is done by then
/// shows at once, and nobody notices so short a wait.
const PATIENCE: Duration = Duration::from_millis(50);

/// Work younger than this isn't shown in the status bar: a bar that comes
/// and goes at once is only a flicker.
pub(super) const SHOW_AFTER: Duration = Duration::from_millis(250);

/// How often the window looks whether work is done, and shows how far it
/// is.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// The long work under way.
#[derive(Debug)]
pub(super) struct LongWork {
    command: Option<CommandWork>,
    /// A shape's changed settings or edits.
    pub(super) reworking: super::reworking::Reworking,
    pub(super) paint: Vec<super::paint_following::PaintWork>,
    /// Saves and exports waiting for paint that is behind.
    waiting: Vec<WorkbenchAction>,
    /// How long to wait for work just started. Tests of everything else
    /// wait for all of it, so they see what a person sees once it is done.
    pub(super) patience: Duration,
    /// On a workbench a command runs on away from the interface: what it
    /// does in turn is done there and then.
    pub(super) at_once: bool,
    /// What tests have the work started from now on do first.
    pub(super) first: First,
}

impl Default for LongWork {
    fn default() -> Self {
        Self {
            command: None,
            reworking: Default::default(),
            paint: Vec::new(),
            waiting: Vec::new(),
            patience: if cfg!(test) {
                Duration::from_secs(600)
            } else {
                PATIENCE
            },
            at_once: false,
            first: First::default(),
        }
    }
}

/// A command being carried out on a copy.
#[derive(Debug)]
struct CommandWork {
    name: String,
    task: Task<Box<Outcome>>,
    /// What keeps the objects it works on as they are.
    protection: u64,
    /// The last step when it started: nothing was done since while that is
    /// still the last.
    after: Option<StepId>,
}

/// What a command carried out on a copy came to.
#[derive(Debug)]
struct Outcome {
    document: Document,
    note: Option<String>,
    report: Option<super::auto_unwrap::AutoReport>,
    seen: super::player_view::PlayerSeen,
}

impl LongWork {
    /// Whether anything is under way.
    pub(super) fn busy(&self) -> bool {
        self.command.is_some() || self.reworking.busy() || !self.paint.is_empty()
    }

    /// Whether a command is.
    #[cfg(test)]
    pub(super) fn busy_with_a_command(&self) -> bool {
        self.command.is_some()
    }

    /// Whether anything is, other than paint following the step `last`.
    pub(super) fn busy_beside(&self, last: Option<StepId>) -> bool {
        self.command.is_some()
            || self.reworking.busy()
            || self.paint.iter().any(|w| !w.follows(last))
    }

    /// What is being done, in words, if anything is.
    pub(super) fn doing(&self) -> Option<String> {
        let command = self.command.as_ref().map(|w| w.name.clone());
        command
            .or_else(|| Some(self.reworking.work()?.0.to_string()))
            .or_else(|| Some(self.paint.first()?.name().to_string()))
    }

    /// Whether the document's paint is behind its shapes: until it has
    /// caught up, the project isn't as it will be, so it isn't saved.
    pub(super) fn paint_is_behind(&self) -> bool {
        !self.paint.is_empty()
    }
}

/// What work does before anything else, for tests: goes wrong, or waits
/// at a gate until the test has done what it does meanwhile. Nothing in
/// the app.
#[derive(Debug, Clone, Default)]
pub(super) struct First {
    #[cfg(test)]
    pub(super) fault: bool,
    #[cfg(test)]
    pub(super) gate: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl First {
    /// On the work's thread, as it starts.
    pub(super) fn run(self) {
        #[cfg(test)]
        {
            assert!(!self.fault, "a fault made for a test");
            while let Some(gate) = &self.gate
                && !gate.load(std::sync::atomic::Ordering::Relaxed)
                && !mesh::watch::stopped()
            {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }
}

/// What long work called `name` is doing now, in words.
fn doing_words(name: &str, doing: &str) -> String {
    if doing.is_empty() || doing == name {
        crate::trf!("{}…", name)
    } else {
        crate::trf!("{}: {}…", name, doing)
    }
}

impl Workbench {
    /// Carries `run` out, called `name` in words ("Auto-unwrap"), as one
    /// undo step, away from the interface thread: on a workbench of its
    /// own holding a copy of the document, with the selection, mode and UV
    /// settings as they are now. `run` does what it always did there,
    /// notes and all. What is quick lands before this returns.
    ///
    /// The selected objects are protected meanwhile.
    pub(super) fn do_away(
        &mut self,
        name: impl Into<String>,
        run: impl FnOnce(&mut Workbench) + Send + 'static,
    ) {
        let selected = self.document.selection().into_iter().collect();
        self.do_away_on(selected, name, run);
    }

    /// [`Self::do_away`] for a command that works on the objects `ids`.
    /// Whether it could be started.
    pub(super) fn do_away_on(
        &mut self,
        ids: BTreeSet<ObjectId>,
        name: impl Into<String>,
        run: impl FnOnce(&mut Workbench) + Send + 'static,
    ) -> bool {
        if self.long_work.at_once {
            run(self);
            return true;
        }
        let name = name.into();
        if let Some(work) = &self.long_work.command {
            self.note = Some(crate::trf!(
                "{} is still being worked out: wait for it, or press Stop here.",
                work.name
            ));
            return false;
        }
        if let Some((label, ..)) = self.long_work.reworking.work() {
            self.note = Some(crate::trf!(
                "{} is still being worked out: wait for it, or press Stop here.",
                label
            ));
            return false;
        }
        if self.document.is_held() {
            self.note = Some(crate::trf!(
                "Couldn't do that: {}.",
                scene::SceneError::Held
            ));
            self.note_is_a_mistake();
            return false;
        }
        let mut desk = self.desk();
        let targets: Vec<ObjectId> = ids.iter().copied().collect();
        let first = self.long_work.first.clone();
        let task = Task::start(move || {
            first.run();
            run(&mut desk);
            // The shapes too, so the window has nothing left to work out.
            for id in targets {
                if mesh::watch::stopped() {
                    break;
                }
                desk.document.scene().evaluated(id);
            }
            Box::new(Outcome {
                note: desk.note.take(),
                report: desk.auto_report.take(),
                seen: std::mem::take(&mut desk.player_seen),
                document: std::mem::take(&mut desk.document),
            })
        });
        let protection = self.document.protect(Protected {
            shapes: ids,
            why: crate::trf!(
                "{} is still being worked out from it. Wait for that, or press Stop in the status bar",
                name
            ),
            ..Protected::default()
        });
        self.long_work.command = Some(CommandWork {
            name,
            task,
            protection,
            after: self.document.last_step(),
        });
        self.take_command(self.long_work.patience);
        true
    }

    /// A workbench for a command to run on away from the interface.
    pub(super) fn desk(&mut self) -> Workbench {
        let mut info = self.info.clone();
        // It looks at no scripts and no files.
        info.script_library = None;
        let mut desk = Workbench::new(info, None);
        desk.document = self.document.copy_for_work();
        desk.mode = self.mode;
        desk.uv_settings = self.uv_settings;
        desk.player_seen = std::mem::take(&mut self.player_seen);
        self.player_seen = desk.player_seen.clone();
        desk.note = None;
        desk.long_work.at_once = true;
        desk
    }

    /// Takes in the command under way if it is done, waiting `patience`.
    fn take_command(&mut self, patience: Duration) {
        let Some(done) = self
            .long_work
            .command
            .as_ref()
            .and_then(|work| work.task.finished(patience))
        else {
            return;
        };
        let Some(work) = self.long_work.command.take() else {
            return;
        };
        self.document.unprotect(work.protection);
        let outcome = match done {
            Ok(outcome) => *outcome,
            Err(why) => {
                self.command_landed(false);
                self.note = Some(crate::trf!("Couldn't do {}: {}.", work.name, why));
                self.note_is_a_mistake();
                return;
            }
        };
        self.player_seen = outcome.seen;
        let landed = self.document.land(outcome.document);
        self.command_landed(matches!(landed, Ok(true)));
        match landed {
            Ok(_) => {
                if outcome.note.is_some() {
                    self.note = outcome.note;
                }
                if outcome.report.is_some() {
                    self.auto_report = outcome.report;
                }
            }
            Err(why) => {
                self.note = Some(crate::trf!("Couldn't do that: {}.", why));
                self.note_is_a_mistake();
            }
        }
    }

    /// Each frame, for every tab, shown or not: takes in the work that is
    /// done, and looks again soon while some isn't.
    pub(crate) fn poll_long_work(&mut self, ctx: &egui::Context) {
        self.put_versions_away();
        let making = self.making.behind() || self.brushing.preparing.busy();
        if !self.long_work.busy() && self.long_work.waiting.is_empty() && !making {
            return;
        }
        if !self.document.is_held() {
            self.take_paint(Duration::ZERO);
            // A drag builds on the last step: nothing comes between.
            let dragging = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
            if !dragging {
                self.take_command(Duration::ZERO);
            }
            if let Err(why) = self.take_rework(Duration::ZERO, dragging) {
                self.note = Some(crate::trf!("Couldn't do that: {}.", why));
                self.note_is_a_mistake();
            }
        }
        // What waited for the paint goes now, by way of the scripts that run
        // at its moment (decision 0309).
        if !self.saves_wait() {
            let mut ready = std::mem::take(&mut self.long_work.waiting);
            self.hold_for_moments(&mut ready);
            self.scripts.moments.released.append(&mut ready);
        }
        if self.long_work.busy() || making {
            ctx.request_repaint_after(LOOK_EVERY);
        }
    }

    /// The status bar's part for long work: what is being done and how
    /// far it is, and Stop. Drawn from the right, as a running script's.
    /// Whether anything is shown.
    pub(super) fn long_work_status(&mut self, ui: &mut Ui) -> bool {
        let Some((name, help, doing, share)) = self.long_work_shown() else {
            // Getting a shape ready to paint: short, and nothing to stop.
            let age = self.brushing.preparing.age();
            let shown = age.is_some_and(|age| age >= SHOW_AFTER);
            if shown {
                ui.label(egui::RichText::new(tr("Getting the shape ready to paint on…")).weak());
                ui.add(egui::Spinner::new().size(12.0));
            }
            return shown;
        };
        if ui.small_button(tr("Stop")).on_hover_text(help).clicked() {
            self.stop_long_work();
        }
        let words = doing_words(&name, &doing);
        ui.add(
            egui::ProgressBar::new(share)
                .desired_width(120.0)
                .show_percentage(),
        );
        ui.label(egui::RichText::new(words).weak());
        ui.add(egui::Spinner::new().size(12.0));
        true
    }

    /// What takes long now, long work or a script, and how far it is, in
    /// words for screen readers; empty while nothing does.
    pub(super) fn work_in_words(&self) -> String {
        if let Some((name, _, doing, share)) = self.long_work_shown() {
            let words = doing_words(&name, &doing);
            return crate::trf!("{} {}%", words, (share * 100.0).round());
        }
        if let Some(words) = self.file_work_in_words() {
            return words;
        }
        let running = self.scripts.running.as_ref();
        match running.and_then(|r| r.progress.as_ref()) {
            Some((done, what)) => crate::trf!("{} {}%", what, (done * 100.0).round()),
            None => String::new(),
        }
    }

    /// The work the status bar shows: its name, what Stop does, what it is
    /// doing now and how far it is.
    fn long_work_shown(&self) -> Option<(String, String, String, f32)> {
        let command = self.long_work.command.as_ref().map(|work| {
            let help = crate::trf!("Stop {}: everything stays as it was", work.name);
            (work.name.clone(), help, work.task.age(), work.task.watch())
        });
        let reworking = self.long_work.reworking.work().map(|(name, age, watch)| {
            (
                name.to_string(),
                super::reworking::stop_help(name),
                age,
                watch,
            )
        });
        let paint = self.long_work.paint.first().map(|work| {
            let help = tr(
                "Stop: the paint stays where it is on the texture, and the change that moved its \
                 polygons stays too (Ctrl + Z takes that back)",
            )
            .to_string();
            (
                work.name().to_string(),
                help,
                work.task.age(),
                work.task.watch(),
            )
        });
        let making = self.making.work().map(|(age, watch)| {
            let help = tr("Stop: the layers keep what they show until a setting is changed again");
            let name = tr("Making the paint layers from their settings");
            (name.to_string(), help.to_string(), age, watch)
        });
        let (name, help, age, watch) = command.or(reworking).or(paint).or(making)?;
        (age >= SHOW_AFTER).then(|| (name, help, watch.doing(), watch.share()))
    }

    /// Stop in the status bar: ends the work shown there and keeps
    /// nothing of it.
    pub(super) fn stop_long_work(&mut self) {
        if self.stop_command() {
            return;
        }
        if let Some(label) = self.stop_rework() {
            self.note = Some(super::reworking::stopped_note(&label));
            return;
        }
        if !self.long_work.paint.is_empty() {
            let work = self.long_work.paint.remove(0);
            self.stop_paint(work);
            self.note = Some(
                tr("Stopped: the paint stays where it was on the texture. Ctrl + Z takes the change back.")
                    .to_string(),
            );
        } else if self.making.work().is_some() {
            self.leave_unmade();
            self.note = Some(
                tr("Stopped: the paint layers keep what they show until a setting is changed again. Ctrl + Z takes the last change back.")
                    .to_string(),
            );
        }
    }

    /// Ends the command under way, if any. Whether there was one.
    fn stop_command(&mut self) -> bool {
        let Some(work) = self.long_work.command.take() else {
            return false;
        };
        self.document.unprotect(work.protection);
        self.command_landed(false);
        self.note = Some(crate::trf!("Stopped {}: nothing changed.", work.name));
        true
    }

    /// Before an undo: the newest thing done goes first. A command still
    /// under way, with nothing done since, is that; its stopping is the
    /// undo, and what it was is returned. Paint still following the last
    /// step stops with it (and follows it again if it is redone).
    pub(super) fn undo_long_work(&mut self) -> Option<String> {
        let last = self.document.last_step();
        if let Some(work) = &self.long_work.command
            && work.after == last
        {
            let name = work.name.clone();
            self.stop_command();
            return Some(name);
        }
        if let Some(name) = self.undo_rework() {
            return Some(name);
        }
        self.paint_goes_back(last);
        None
    }

    /// Holds back the saves and exports among `actions` while the paint is
    /// behind its shapes: they are handed on once it isn't
    /// ([`Self::poll_long_work`], in a tab not in use too).
    pub(super) fn hold_for_paint(&mut self, actions: &mut Vec<WorkbenchAction>) {
        if !self.saves_wait() {
            return;
        }
        let why = if self.long_work.reworking.busy() {
            super::reworking::save_waits()
        } else {
            tr("The paint is still being worked out: that starts by itself once it's done.")
                .to_string()
        };
        let mut kept = Vec::new();
        for action in std::mem::take(actions) {
            if waits_for_paint(&action) && !action.asks_first() {
                if !self.long_work.waiting.contains(&action) {
                    self.long_work.waiting.push(action);
                }
                self.note = Some(why.clone());
            } else {
                kept.push(action);
            }
        }
        *actions = kept;
    }

    /// Has `action` carried out as if it was asked for just now: the app has
    /// asked where the file goes, which waits for nothing, and hands the save
    /// or export back with its name (decision 0368).
    pub fn go_on_with(&mut self, action: WorkbenchAction) {
        self.queued.push(action);
    }

    /// Whether a save would write the project without what the person has
    /// done: paint behind its shapes, or a shape's last change still being
    /// worked out.
    fn saves_wait(&self) -> bool {
        self.paint_is_behind() || self.long_work.reworking.busy()
    }

    /// Whether the document is between a change and the paint that belongs
    /// to it: a backup copy or an emergency copy made now would keep the
    /// one without the other.
    pub fn paint_is_behind(&self) -> bool {
        self.long_work.paint_is_behind()
            || self.making.behind()
            || self.following.is_behind(&self.document)
    }

    /// Waits for long work as the app does, for the heavy checks.
    #[cfg(test)]
    pub(super) fn wait_as_the_app_does(&mut self) {
        self.long_work.patience = PATIENCE;
    }

    /// Has work started from now on wait at the gate returned until it is
    /// opened (set), the window going on meanwhile, for tests.
    #[cfg(test)]
    pub(crate) fn gate_long_work(&mut self) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        let gate = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.long_work.first.gate = Some(std::sync::Arc::clone(&gate));
        self.long_work.patience = Duration::ZERO;
        gate
    }

    /// Whether long work is under way, whose result isn't in the project
    /// yet.
    pub fn working_long(&self) -> bool {
        self.long_work.busy()
    }

    /// Ends all long work, keeping nothing of it (another project takes
    /// this one's place).
    pub(super) fn forget_long_work(&mut self) {
        let patience = self.long_work.patience;
        let first = self.long_work.first.clone();
        self.long_work = LongWork {
            patience,
            first,
            ..LongWork::default()
        };
        self.making = Default::default();
        self.attributes.asked = None;
    }
}

impl WorkbenchAction {
    /// Whether the person is asked where the file goes before anything else
    /// happens. That comes at once, whatever is still being worked out: a
    /// window that came up later took the keyboard from whatever was being
    /// done by then (F-722).
    pub fn asks_first(&self) -> bool {
        match self {
            Self::Save { path } => path.is_none(),
            Self::Export(request) => request.path.is_none(),
            Self::ExportKit(request) => request.folder.is_none(),
            _ => false,
        }
    }
}

/// Whether `action` writes the project's paint to a file.
fn waits_for_paint(action: &WorkbenchAction) -> bool {
    matches!(
        action,
        WorkbenchAction::Save { .. }
            | WorkbenchAction::Export(_)
            | WorkbenchAction::ExportToTarget(_)
            | WorkbenchAction::ExportKit(_)
    )
}
