//! The interface's part in updates ([decision 0169](../../../../docs/decisions/0169-installer-and-updates.md),
//! [0172](../../../../docs/decisions/0172-update-popup-and-splash-check.md)):
//! when the app around the workbench has downloaded a newer build, a
//! window in the middle says so, once nothing has been touched for a minute
//! ([decision 0368](../../../../docs/decisions/0368-nothing-lost.md)), with **Restart now**, **Later** and
//! **What's new**. Later (or Esc) puts it away; the app installs the
//! update when it closes. The workbench never downloads or installs anything: it
//! shows what it is told ([`Workbench::offer_update`],
//! [`Workbench::set_update_status`]) and returns
//! [`WorkbenchAction::InstallUpdate`].

use super::{Workbench, WorkbenchAction};
use crate::text::tr;
use crate::theme;
use egui::RichText;

/// A newer build, downloaded and ready to install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOffer {
    /// Its build number.
    pub build: u32,
    /// The page listing what changed in it.
    pub notes_url: String,
}

/// What the workbench knows about updates.
#[derive(Debug, Clone, Default)]
pub(super) struct Updating {
    /// The build ready to install, if any.
    offer: Option<UpdateOffer>,
    /// Later was clicked for the offer: the bar stays away.
    later: bool,
    /// What the last check found, for Settings.
    pub(super) status: Option<String>,
    /// The window's Skip this version box.
    skip: bool,
    /// When a key, the mouse or a pen was last used.
    touched: Option<f64>,
    /// Whether the window has come up: it stays until it is answered.
    asking: bool,
}

/// How long (seconds) nothing has been touched before the window comes up:
/// in the middle of a stroke or of typing it took the keyboard away.
const STILL_FOR: f64 = 60.0;
/// How soon (seconds) it is looked at again while something is under way.
const LOOK_AGAIN: f64 = 5.0;

/// The Skip this version box, here and on the splash screen.
pub(crate) const SKIP_VERSION: &str = crate::text!("Skip this version");
/// What skipping does.
pub(crate) const SKIP_HELP: &str = crate::text!(
    "Don't ask about this version again. You'll be asked when a newer one comes out; Settings → \
     General → Updates can ask about it again."
);

/// The update window's title.
pub(crate) const UPDATE_TITLE: &str = crate::text!("A new version is ready");
/// The accessible name of the window's Restart now button.
pub(crate) const RESTART_NOW: &str = crate::text!("Restart now");
/// The accessible name of the window's Later button.
pub(crate) const LATER: &str = crate::text!("Later");

impl Workbench {
    /// A newer build is downloaded and ready: the bar offers it (again,
    /// unless Later was clicked for this same build).
    pub fn offer_update(&mut self, offer: UpdateOffer) {
        if self.updating.offer.as_ref() != Some(&offer) {
            self.updating.later = false;
            self.updating.asking = false;
        }
        self.updating.offer = Some(offer);
    }

    /// What the last check for updates found, in a few words (shown in
    /// Settings → Interface → Updates).
    pub fn set_update_status(&mut self, status: String) {
        self.updating.status = Some(status);
    }

    /// The build the person chose to skip, if any: not offered again
    /// (decision 0173). Remembered with the view options.
    pub fn skipped_update(&self) -> Option<u32> {
        self.viewport.options().skipped_update
    }

    /// Skips `build` (Skip this version on the splash screen), or forgets
    /// the skip (`None`).
    pub fn skip_update(&mut self, build: Option<u32>) {
        self.viewport.options_mut().skipped_update = build;
    }

    /// Whether the person wants the app to look for new versions
    /// (Settings → Interface → Updates; on as standard).
    pub fn checks_for_updates(&self) -> bool {
        self.viewport.options().check_for_updates
    }

    /// Whether the update window is shown.
    pub(super) fn update_window_shown(&self) -> bool {
        self.updating.offer.is_some() && !self.updating.later && self.updating.asking
    }

    /// Each frame: notes whether anything is touched, and brings the window
    /// up once nothing was for a minute and nothing is under way.
    pub(super) fn note_hands(&mut self, ctx: &egui::Context) {
        let (now, used) = ctx.input(|i| {
            let held = i.pointer.any_down() || !i.keys_down.is_empty();
            (i.time, held || !i.events.is_empty())
        });
        if used || self.updating.touched.is_none_or(|t| t > now) {
            self.updating.touched = Some(now);
        }
        if self.updating.offer.is_none() || self.updating.later || self.updating.asking {
            return;
        }
        let still = now - self.updating.touched.unwrap_or(now);
        let mut wait = STILL_FOR - still;
        if wait <= 0.0 {
            if !self.busy_with_something(ctx) {
                self.updating.asking = true;
                return;
            }
            wait = LOOK_AGAIN;
        }
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(wait));
    }

    /// Whether something is under way that a question would break into:
    /// typing, work that takes long, another window or question.
    fn busy_with_something(&self, ctx: &egui::Context) -> bool {
        ctx.text_edit_focused()
            || self.renaming()
            || self.window_takes_esc(ctx)
            || self.question_open()
            || self.long_work.busy()
            || self.file_work().is_some()
            || self.bakes.is_baking()
            || self.baking_to_files()
            || self.scripts.is_running()
    }

    /// Has the window come up as if nothing had been touched for a minute.
    #[cfg(test)]
    pub(crate) fn nothing_was_touched_for_a_minute(&mut self) {
        self.updating.asking = true;
    }

    /// The window offering the update.
    pub(super) fn update_window(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
    ) {
        if !self.update_window_shown() {
            return;
        }
        let Some(offer) = self.updating.offer.clone() else {
            return;
        };
        let mut answer = None;
        crate::dialog::Dialog::new(tr(UPDATE_TITLE), 420.0)
            .id("update_offer")
            .modal()
            .show(ctx, |d| {
                d.header(false, |_| {});
                d.body(|ui| {
                    ui.label(
                        RichText::new(crate::trf!(
                            "Build {} is downloaded and ready to install.",
                            offer.build
                        ))
                        .color(theme::TEXT_STRONG),
                    );
                    ui.add_space(4.0);
                    ui.label(tr(
                        "Restart now to install it: the app closes (asking about unsaved work \
                         first), updates and opens again in a few seconds. Or keep working: it \
                         installs when you close the app.",
                    ));
                    ui.add_space(4.0);
                    ui.hyperlink_to(tr("What's new in this build"), &offer.notes_url);
                    ui.add_space(4.0);
                    ui.checkbox(&mut self.updating.skip, tr(SKIP_VERSION))
                        .on_hover_text(tr(SKIP_HELP));
                    crate::dialog::help(ui, tr("Esc: later"));
                });
                d.footer(None, |ui| {
                    if crate::dialog::main_button(ui, tr(RESTART_NOW)).clicked() {
                        answer = Some(true);
                    }
                    if crate::dialog::safe_button(ui, tr(LATER)).clicked() {
                        answer = Some(false);
                    }
                });
            });
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            answer = Some(false);
        }
        match answer {
            Some(true) => actions.push(WorkbenchAction::InstallUpdate { now: true }),
            Some(false) if self.updating.skip => {
                self.updating.later = true;
                self.skip_update(Some(offer.build));
                self.note = Some(crate::trf!(
                    "Build {} skipped: you'll be asked again when a newer one comes out.",
                    offer.build
                ));
                actions.push(WorkbenchAction::SkipUpdate);
            }
            Some(false) => {
                self.updating.later = true;
                self.note = Some(crate::trf!(
                    "The new version (build {}) installs when you close the app.",
                    offer.build
                ));
                actions.push(WorkbenchAction::InstallUpdate { now: false });
            }
            None => {}
        }
    }
}
