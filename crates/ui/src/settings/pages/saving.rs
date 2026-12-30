//! Saving and backups: the backup copies (decision 0036).

use super::{Extra, Page, PageOf, SectionOf};
use crate::autosave::{COPIES as COPIES_RANGE, MINUTES as MINUTES_RANGE};
use crate::text;
use config::{Setting, Unit};

/// Whether backup copies are saved in the background.
pub(crate) const BACKUPS: Setting<bool> = Setting::new(
    "saving.backups",
    text!("Save backup copies in the background"),
    true,
)
.says(text!(
    "Offered at the next start if the app ever closes without saving"
))
.tip(text!(
    "While you work, the app saves a backup copy of your scene in the background, only when \
     something changed. They never replace your project file: saving does that."
))
.words(text!("autosave auto save recovery crash"));
/// How many minutes lie between two backup copies.
pub(crate) const MINUTES: Setting<u32> = Setting::new(
    "saving.backup_minutes",
    text!("Minutes between backup copies"),
    5,
)
.within(*MINUTES_RANGE.start() as f64, *MINUTES_RANGE.end() as f64)
.tip(text!("Counted from the first change since the last copy."))
.words(text!("autosave interval time how often"))
.unit(Unit::Sign(text!(" min")))
.slider(
    *MINUTES_RANGE.start() as f64,
    *MINUTES_RANGE.end() as f64,
    1.0,
)
.while_on(|s| s.get(&BACKUPS));
/// How many backup copies are kept.
pub(crate) const COPIES: Setting<u32> =
    Setting::new("saving.backup_copies", text!("Backup copies kept"), 5)
        .within(*COPIES_RANGE.start() as f64, *COPIES_RANGE.end() as f64)
        .tip(text!(
            "More copies let you go further back after a crash. A heavy scene takes tens of MB \
             per copy."
        ))
        .words(text!("autosave versions number how many"))
        .slider(
            *COPIES_RANGE.start() as f64,
            *COPIES_RANGE.end() as f64,
            1.0,
        )
        .while_on(|s| s.get(&BACKUPS));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Saving,
    name: text!("Saving and backups"),
    sections: &[
        SectionOf {
            extra: Some(Extra::BackupFolder),
            ..SectionOf::new(
                text!("Backup copies"),
                &[
                    at!(BACKUPS, autosave.on),
                    at!(MINUTES, autosave.minutes),
                    at!(COPIES, autosave.copies),
                ],
            )
        },
        SectionOf {
            extra: Some(Extra::SettingsFile),
            ..SectionOf::new(text!("Your settings"), &[])
        },
    ],
};
