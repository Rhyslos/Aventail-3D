//! Scripts: the limits of a run, and what is set up in the Script manager
//! (decision 0305).

use super::{Extra, Page, PageOf, SectionOf};
use crate::script_commands::{MEMORY_RANGE, TIME_RANGE};
use crate::settings::held::Held;
use crate::text;
use config::{Setting, Unit};

/// How long a run may take, in seconds.
pub(crate) const TIME_LIMIT: Setting<u32> =
    Setting::new("scripts.time_limit", text!("Time limit"), 10)
        .within(*TIME_RANGE.start() as f64, *TIME_RANGE.end() as f64)
        .says(text!(
            "A script that runs longer is stopped, and nothing it did is kept"
        ))
        .tip(text!(
            "From 1 second to 10 minutes. Type 90 for 90 seconds, or 2 min. It keeps a script \
             with an endless loop from holding up your work."
        ))
        .words(text!("timeout seconds minutes plugin rhai"))
        .unit(Unit::Seconds)
        .slider(1.0, 120.0, 1.0);
/// How much memory a run may use, in MB.
pub(crate) const MEMORY_LIMIT: Setting<u32> =
    Setting::new("scripts.memory_limit", text!("Memory limit"), 256)
        .within(*MEMORY_RANGE.start() as f64, *MEMORY_RANGE.end() as f64)
        .says(text!(
            "A script that uses more is stopped, and nothing it did is kept"
        ))
        .tip(text!(
            "From 32 MB to 2,048 MB (2 GB). Raise it for a script that does a lot of work on \
             heavy shapes."
        ))
        .words(text!("ram plugin rhai"))
        .unit(Unit::Sign(text!(" MB")))
        .slider(
            *MEMORY_RANGE.start() as f64,
            *MEMORY_RANGE.end() as f64,
            32.0,
        );

/// What the rest is called: the Script manager's.
const NAME: &str = text!("Scripts");

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Scripts,
    name: text!("Scripts"),
    sections: &[SectionOf {
        extra: Some(Extra::ScriptManager),
        ..SectionOf::new(
            text!("Limits for each run"),
            &[
                at!(TIME_LIMIT, scripts.time_seconds),
                at!(MEMORY_LIMIT, scripts.memory_mb),
            ],
        )
    }],
};

pub(super) const REMEMBERED: &[&dyn Held] = &[
    remembered!("scripts.palette", NAME, scripts.palette),
    remembered!("scripts.keys", NAME, scripts.keys),
    remembered!("scripts.off", NAME, scripts.off),
    remembered!("scripts.values", NAME, scripts.values),
    remembered!("scripts.approvals", NAME, scripts.approvals),
    remembered!("scripts.trusted", NAME, scripts.trusted),
    remembered!("scripts.moments", NAME, scripts.moments),
];
