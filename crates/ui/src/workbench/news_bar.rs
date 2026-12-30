//! The bar that stays ([decision 0368](../../../../docs/decisions/0368-nothing-lost.md)):
//! news that must not be missed, over the view and under the menus, as the
//! bar about a project's scripts. A save that failed, a project that is
//! damaged, backup copies that can't be written. It says in plain words what
//! is wrong and what to do, has a button that does it, and stays until that
//! is over or the person closes it. The status bar's note, which the next key
//! replaces, is for everything else.
//!
//! One message shows at a time, the gravest first, and what other tabs have
//! to say after the tab's own. Screen readers are told it at once. If it
//! answers a key, `Tab` goes to its buttons ([`crate::focus::keep_bar`]);
//! the command search has a way there too.

use super::{Workbench, WorkbenchAction};
use crate::announcing::{self, News};
use crate::project::Pending;
use crate::scene_tabs::strip::TabEvent;
use crate::text::tr;
use egui::{RichText, Ui};
use fileio::trouble::Trouble;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Why a save failed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveTrouble {
    /// What is wrong with the disk or folder, if that is it.
    pub trouble: Trouble,
    /// Whether the saved file wouldn't have opened again: a fault in the
    /// app, so it wasn't written.
    pub would_not_open: bool,
    /// Why, in the words of the system or the app.
    pub why: String,
}

/// What a message is about: the gravest first.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum About {
    /// The project couldn't be saved to this file (`None`: none was asked
    /// for yet).
    Save { path: Option<PathBuf>, report: bool },
    /// This project is damaged. The save before it, if there is one that
    /// opens.
    Damaged {
        path: PathBuf,
        before: Option<PathBuf>,
        when: String,
    },
    /// Backup copies can't be written.
    Backups,
}

/// Something that must not be missed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Message {
    about: About,
    words: String,
    /// What the system says, for somebody who can use it.
    details: String,
    /// Counts up with each message, so the same words said again are new.
    number: u64,
}

/// A message of another tab, shown in the one in use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct FromAnotherTab {
    /// Which tab.
    pub(crate) tab: u64,
    /// What it says.
    words: String,
    number: u64,
}

/// The messages waiting, and how the bar was last drawn.
#[derive(Debug, Clone, Default)]
pub(super) struct NewsBar {
    messages: Vec<Message>,
    count: u64,
    /// Closed here, so other tabs don't say it either.
    heard: u64,
    /// What the other tabs have to say, this frame.
    elsewhere: Vec<FromAnotherTab>,
    /// The message drawn last: its tab (none: this one) and number.
    drawn: Option<(Option<u64>, u64)>,
    /// Whether the system's words show.
    details: bool,
    /// Whether the bar has been drawn before: until then a screen reader is
    /// told of nothing.
    begun: bool,
    /// The person knows that backup copies can't be written: not said again
    /// until one was.
    backups_known: bool,
    /// The status bar's note that says the same in short.
    same_note: Option<String>,
}

/// The names of the bar's buttons.
pub(crate) const TRY_AGAIN: &str = crate::text!("Try again");
pub(crate) const OPEN_BEFORE: &str = crate::text!("Open the save before");
pub(crate) const DETAILS: &str = crate::text!("Details");
pub(crate) const GO_TO_TAB: &str = crate::text!("Go to its tab");
pub(crate) const CLOSE_MESSAGE: &str = crate::text!("Close this message");

/// The bar's place for news to screen readers.
const TOLD_AS: &str = r"message at the top";

/// What a person does about a save that failed for `trouble`.
fn what_to_do(trouble: Trouble) -> &'static str {
    match trouble {
        Trouble::Full => tr(
            "Your work is still open here: make room on the disk and try again, or save it on another disk.",
        ),
        Trouble::NotAllowed => tr("Your work is still open here: save it in another folder."),
        Trouble::Gone => tr(
            "Your work is still open here: connect the drive and try again, or save it somewhere else.",
        ),
        Trouble::InUse => tr(
            "Your work is still open here: close it there and try again, or save it under another name.",
        ),
        Trouble::BadName => tr("Your work is still open here: save it under another name."),
        Trouble::Failing => tr("Your work is still open here: save it on another disk now."),
        Trouble::Other => tr("Your work is still open here: try again, or save it somewhere else."),
    }
}

impl NewsBar {
    /// A new message, in place of an older one about the same thing.
    fn say(&mut self, about: About, words: String, details: String) {
        let same = |m: &Message| std::mem::discriminant(&m.about) == std::mem::discriminant(&about);
        self.messages.retain(|m| !same(m));
        self.count += 1;
        self.messages.push(Message {
            about,
            words,
            details,
            number: self.count,
        });
        self.messages.sort_by(|a, b| a.about.cmp(&b.about));
    }

    /// The first of the tab's messages, for the tab in use to show while
    /// this one isn't. A damaged project isn't one: that is about a file,
    /// not about the work in the tab.
    pub(super) fn for_another_tab(&self, tab: u64) -> Option<FromAnotherTab> {
        let first = self
            .messages
            .iter()
            .find(|m| m.number > self.heard && !matches!(m.about, About::Damaged { .. }))?;
        Some(FromAnotherTab {
            tab,
            words: first.words.clone(),
            number: first.number,
        })
    }

    /// Whether `note` is what the bar says already.
    pub(super) fn says(&self, note: Option<&str>) -> bool {
        note.is_some() && note == self.same_note.as_deref()
    }

    /// The messages' words, for a report.
    pub(super) fn all_words(&self) -> impl Iterator<Item = String> + '_ {
        self.messages.iter().map(|m| match m.details.is_empty() {
            true => m.words.clone(),
            false => crate::trf!("{} ({})", m.words, m.details),
        })
    }
}

impl Workbench {
    /// Saving failed: says why, and stops whatever was waiting for it.
    pub fn save_failed(&mut self, reason: &str) {
        self.save_failed_because(SaveTrouble {
            why: reason.to_string(),
            ..SaveTrouble::default()
        });
    }

    /// [`Self::save_failed`], knowing what is wrong. The bar says it until
    /// the project is saved.
    pub fn save_failed_because(&mut self, what: SaveTrouble) {
        let path = match self.file_work() {
            Some(super::FileWork::Saving(path)) => Some(path.clone()),
            _ => self.file.path.clone(),
        };
        self.file_work_done();
        self.file.after_save = None;
        self.scripts.moments.skip_save_export = None;
        self.scripts.moments.said = None;
        let name = path
            .as_deref()
            .map_or_else(|| self.project_name(), super::files::file_name);
        let plain = what.trouble.words();
        let words = if what.would_not_open {
            crate::trf!(
                "{} isn't saved: the file wouldn't have opened again. That is a fault in the app. Your work is still open here, and your last save is as it was.",
                name
            )
        } else {
            let why = plain.unwrap_or(&what.why);
            crate::trf!(
                "{} isn't saved: {}. {}",
                name,
                why,
                what_to_do(what.trouble)
            )
        };
        self.note = Some(crate::trf!(
            "Couldn't save: {}.",
            plain.unwrap_or(&what.why)
        ));
        self.note_is_a_mistake();
        self.news.same_note = self.note.clone();
        let details = match plain.is_some() || what.would_not_open {
            true => what.why,
            false => String::new(),
        };
        let about = About::Save {
            path,
            report: what.would_not_open,
        };
        self.news.say(about, words, details);
    }

    /// The project at `path` is damaged and can't be opened, for the reason
    /// `why`. `before` is the save before it, if it opens, and when it was
    /// made.
    pub fn project_damaged(
        &mut self,
        path: &Path,
        why: &str,
        before: Option<(PathBuf, SystemTime)>,
    ) {
        let name = super::files::file_name(path);
        let (before, when) = match before {
            Some((before, made)) => (Some(before), crate::ago(made, SystemTime::now())),
            None => (None, String::new()),
        };
        let words = match &before {
            Some(_) => crate::trf!(
                "{} is damaged and can't be opened. The save before it, from {}, is still there.",
                name,
                when
            ),
            None => crate::trf!(
                "{} is damaged and can't be opened, and there is no save before it that can.",
                name
            ),
        };
        self.note = Some(crate::trf!("Couldn't open {}: it is damaged.", name));
        self.note_is_a_mistake();
        self.news.same_note = self.note.clone();
        let about = About::Damaged {
            path: path.to_path_buf(),
            before,
            when,
        };
        self.news.say(about, words, why.to_string());
    }

    /// Writing a backup copy failed: the bar says why until one is written
    /// or the project is saved; it is tried again after the next interval.
    /// Closed, it stays away until one was written.
    pub fn autosave_failed(&mut self, reason: &str) {
        self.autosave_failed_because(Trouble::Other, reason);
    }

    /// [`Self::autosave_failed`], knowing what is wrong.
    pub fn autosave_failed_because(&mut self, trouble: Trouble, why: &str) {
        self.autosaver.finished(false);
        let known = self
            .news
            .messages
            .iter()
            .any(|m| m.about == About::Backups && m.details == why);
        if self.news.backups_known || known {
            return;
        }
        let words = crate::trf!(
            "No backup copies of {} can be written: {}. If the app or the computer stops now, what you did since your last save is lost. Save the project often until this is mended.",
            self.project_name(),
            trouble.words().unwrap_or(why)
        );
        self.news.say(About::Backups, words, why.to_string());
    }

    /// The project is saved: nothing is wrong with that any more.
    pub(super) fn news_of_a_save(&mut self) {
        self.news
            .messages
            .retain(|m| !matches!(m.about, About::Save { .. }));
    }

    /// Backup copies can be written.
    pub(super) fn news_of_a_backup(&mut self) {
        self.news.backups_known = false;
        self.news.messages.retain(|m| m.about != About::Backups);
    }

    /// Another project takes this one's place: what was said was about that.
    pub(super) fn forget_news(&mut self) {
        self.news.messages.clear();
    }

    /// What this tab, called `tab`, has to say in the one in use.
    pub(crate) fn news_for_another_tab(&self, tab: u64) -> Option<FromAnotherTab> {
        self.news.for_another_tab(tab)
    }

    /// What the other tabs have to say, this frame.
    pub(crate) fn set_news_from_other_tabs(&mut self, news: Vec<FromAnotherTab>) {
        self.news.elsewhere = news;
    }

    /// The message `number` was closed in another tab.
    pub(crate) fn news_heard(&mut self, number: u64) {
        self.news.heard = self.news.heard.max(number);
    }

    /// Whether the bar shows a message.
    pub fn has_news(&self) -> bool {
        !self.news.messages.is_empty() || !self.news.elsewhere.is_empty()
    }

    /// Gives the keyboard to the bar's first button (the command search's
    /// entry).
    pub(super) fn go_to_news(&mut self, ctx: &egui::Context) {
        if !crate::focus::go_to_bar(ctx) {
            self.note = Some(tr("There is no message at the top now.").to_string());
        }
    }

    /// Draws the bar, if there is something to say.
    pub(super) fn news_bar(&mut self, ui: &mut Ui, actions: &mut Vec<WorkbenchAction>) {
        // What is there in the very first frame is no news to a reader: it is
        // told in the second.
        let begun = std::mem::replace(&mut self.news.begun, true);
        let shown = self.news.messages.first().map(|m| (None, m.number));
        let shown = shown.or_else(|| {
            let other = self.news.elsewhere.first()?;
            Some((Some(other.tab), other.number))
        });
        let fresh = shown.is_some() && shown != self.news.drawn;
        self.news.drawn = shown.filter(|_| begun);
        let Some((tab, number)) = shown else {
            announcing::tell_unseen(ui, TOLD_AS, News::default());
            return;
        };
        if fresh {
            self.news.details = false;
            ui.ctx().request_repaint();
        }
        let words = match tab {
            None => self.news.messages[0].words.clone(),
            Some(_) => self.news.elsewhere[0].words.clone(),
        };
        egui::Panel::top(r"news bar")
            .frame(crate::theme::palette_frame())
            .show(ui, |ui| {
                let name = tr("Message at the top");
                crate::focus::in_part(ui, crate::focus::Part::News, name, |ui| {
                    let label = ui.horizontal_wrapped(|ui| {
                        let colour = ui.visuals().warn_fg_color;
                        let label = ui.label(RichText::new(&words).color(colour));
                        match tab {
                            None => self.message_buttons(ui, actions),
                            Some(tab) => self.other_tabs_buttons(ui, tab, number),
                        }
                        label
                    });
                    if tab.is_none()
                        && self.news.details
                        && let Some(message) = self.news.messages.first()
                    {
                        ui.label(RichText::new(&message.details).color(crate::theme::TEXT_WEAK));
                    }
                    // On screen the buttons are in sight; a reader is told the way.
                    let way = match crate::focus::keep_bar(ui, fresh) {
                        true => tr("Tab goes to its buttons."),
                        false => {
                            tr("To reach its buttons, press Space and type: message at the top.")
                        }
                    };
                    crate::focus::tell_about(&label.inner, way);
                    let news = News {
                        words: if begun { &words } else { "" },
                        at_once: true,
                        again: fresh,
                    };
                    announcing::tell(ui, label.inner.id, TOLD_AS, news);
                });
            });
    }

    /// The buttons of the tab's first message.
    fn message_buttons(&mut self, ui: &mut Ui, actions: &mut Vec<WorkbenchAction>) {
        let Some(message) = self.news.messages.first().cloned() else {
            return;
        };
        let mut over = false;
        match &message.about {
            About::Save { path, report } => {
                if *report {
                    if ui
                        .button(tr(super::reporting::REPORT_ENTRY))
                        .on_hover_text(tr(super::reporting::REPORT_HELP))
                        .clicked()
                    {
                        self.start_report();
                    }
                } else if ui
                    .button(tr("Save as…"))
                    .on_hover_text(tr("Save the project under a new name or in another folder"))
                    .clicked()
                {
                    actions.push(WorkbenchAction::Save { path: None });
                }
                if ui
                    .button(tr(TRY_AGAIN))
                    .on_hover_text(tr("Save it to the same file once more"))
                    .clicked()
                {
                    actions.push(WorkbenchAction::Save { path: path.clone() });
                }
            }
            About::Damaged { path, before, when } => match before {
                Some(before) => {
                    if ui
                        .button(tr(OPEN_BEFORE))
                        .on_hover_text(tr(
                            "Open the project as it was at the save before the last. The damaged file stays as it is until you save.",
                        ))
                        .clicked()
                    {
                        actions.push(WorkbenchAction::OpenSaveBefore {
                            path: path.clone(),
                            before: before.clone(),
                            when: when.clone(),
                        });
                        over = true;
                    }
                }
                None => {
                    if ui.button(tr("Open another project…")).clicked() {
                        self.ask_then(Pending::Open(None), actions);
                    }
                }
            },
            About::Backups => {
                if ui
                    .button(tr("Save the project"))
                    .on_hover_text(tr("What is saved is safe, with backup copies or without"))
                    .clicked()
                {
                    actions.push(WorkbenchAction::Save {
                        path: self.file.path.clone(),
                    });
                }
                if ui
                    .button(tr(TRY_AGAIN))
                    .on_hover_text(tr("Write a backup copy now"))
                    .clicked()
                {
                    self.autosaver.due_now();
                    over = true;
                }
            }
        }
        if !message.details.is_empty()
            && ui
                .add(egui::Button::selectable(self.news.details, tr(DETAILS)))
                .on_hover_text(tr("What the computer says about it"))
                .clicked()
        {
            self.news.details = !self.news.details;
        }
        if close_button(ui) {
            self.news.backups_known |= message.about == About::Backups;
            over = true;
        }
        self.how_many_more(ui);
        if over {
            self.news.messages.retain(|m| m.number != message.number);
            ui.ctx().request_repaint();
        }
    }

    /// The buttons of a message about the tab `tab`.
    fn other_tabs_buttons(&mut self, ui: &mut Ui, tab: u64, number: u64) {
        let go = ui
            .button(tr(GO_TO_TAB))
            .on_hover_text(tr("Show that project, where this can be mended"))
            .clicked();
        let closed = close_button(ui);
        self.how_many_more(ui);
        let event = match (go, closed) {
            (true, _) => TabEvent::Switch(tab),
            (_, true) => TabEvent::Heard { id: tab, number },
            _ => return,
        };
        if let Some(strip) = self.tab_strip.as_mut() {
            strip.events.push(event);
        }
        ui.ctx().request_repaint();
    }

    /// Says how many messages wait behind the one shown.
    fn how_many_more(&self, ui: &mut Ui) {
        let more = (self.news.messages.len() + self.news.elsewhere.len()).saturating_sub(1);
        if more > 0 {
            let words = crate::trf!("{} more {message|messages} after this", more);
            ui.label(RichText::new(words).color(crate::theme::TEXT_WEAK));
        }
    }
}

/// The bar's ×. Whether it was pressed.
fn close_button(ui: &mut Ui) -> bool {
    let button = ui
        .button("×")
        .on_hover_text(tr("Close this message. What it is about stays as it is."));
    button.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tr(CLOSE_MESSAGE))
    });
    button.clicked()
}

#[cfg(test)]
#[path = "news_bar_tests.rs"]
mod tests;
