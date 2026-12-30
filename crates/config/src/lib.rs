//! App settings: what describes one ([`Setting`]) and what a person has
//! chosen ([`Settings`]), each on its own
//! ([decision 0363](../../../docs/decisions/0363-each-setting-on-its-own.md)).
//!
//! Layer 1 (core). Never touches the disk; never fails to give a usable
//! value. The settings themselves are described in `ui::settings::pages`,
//! where the types of their values are. See this crate's README for its
//! purpose and limits.

mod setting;
mod settings;

pub use setting::{Setting, Unit, Value};
pub use settings::Settings;
