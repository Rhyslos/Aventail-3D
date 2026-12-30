//! Saving and backups: the backup copies (decision 0036).

use crate::autosave::{COPIES as COPIES_RANGE, MINUTES as MINUTES_RANGE};
use crate::settings::held::Held;
use crate::text;
use config::Setting;

/// Whether backup copies are saved in the background.
pub(crate) const BACKUPS: Setting<bool> = Setting::new(
    "saving.backups",
    text!("Save backup copies in the background"),
    true,
);
/// How many minutes lie between two backup copies.
pub(crate) const MINUTES: Setting<u32> = Setting::new(
    "saving.backup_minutes",
    text!("Minutes between backup copies"),
    5,
)
.within(*MINUTES_RANGE.start() as f64, *MINUTES_RANGE.end() as f64);
/// How many backup copies are kept.
pub(crate) const COPIES: Setting<u32> =
    Setting::new("saving.backup_copies", text!("Backup copies kept"), 5)
        .within(*COPIES_RANGE.start() as f64, *COPIES_RANGE.end() as f64);

pub(super) const HELD: &[&dyn Held] = &[
    at!(BACKUPS, autosave.on),
    at!(MINUTES, autosave.minutes),
    at!(COPIES, autosave.copies),
];
