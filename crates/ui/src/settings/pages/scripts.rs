//! Scripts: the limits of a run, and what is set up in the Script manager
//! (decision 0305).

use crate::script_commands::{MEMORY_RANGE, TIME_RANGE};
use crate::settings::held::Held;
use crate::text;
use config::Setting;

/// How long a run may take, in seconds.
pub(crate) const TIME_LIMIT: Setting<u32> =
    Setting::new("scripts.time_limit", text!("Time limit"), 10)
        .within(*TIME_RANGE.start() as f64, *TIME_RANGE.end() as f64);
/// How much memory a run may use, in MB.
pub(crate) const MEMORY_LIMIT: Setting<u32> =
    Setting::new("scripts.memory_limit", text!("Memory limit"), 256)
        .within(*MEMORY_RANGE.start() as f64, *MEMORY_RANGE.end() as f64);

/// What the rest is called: the Script manager's.
const NAME: &str = text!("Scripts");

pub(super) const HELD: &[&dyn Held] = &[
    at!(TIME_LIMIT, scripts.time_seconds),
    at!(MEMORY_LIMIT, scripts.memory_mb),
    remembered!("scripts.palette", NAME, scripts.palette),
    remembered!("scripts.keys", NAME, scripts.keys),
    remembered!("scripts.off", NAME, scripts.off),
    remembered!("scripts.values", NAME, scripts.values),
    remembered!("scripts.approvals", NAME, scripts.approvals),
    remembered!("scripts.trusted", NAME, scripts.trusted),
    remembered!("scripts.moments", NAME, scripts.moments),
];
