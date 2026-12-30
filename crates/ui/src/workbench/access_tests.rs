//! What a screen reader is given, and where the keyboard can go, in every
//! panel, window, question, mode and menu (the accessibility review of
//! December 2026).
//!
//! `places` opens each place with as much in it as possible; `tree` reads
//! what the app hands to Windows there (each thing's kind, name, value and
//! state, as AccessKit passes it on) and finds what is missing; `keys`
//! walks through with Tab; `held` lets go of Ctrl, Shift and Alt as soon as
//! a mouse button is down, as Windows' Sticky Keys may.
//!
//! **What runs on every pull request** holds what is mended: every window by
//! keys, the lists, the console, what is told (`said`), and a walk through
//! every place there is, which takes a minute and fails with the place and
//! the control that has no name, kind or value, or that no key gets to
//! (`stops`). `fits` holds that nothing is
//! cut off, covered or out of reach at any interface size (decision 0370).
//!
//! **The tests marked `ignore`** are of two kinds. Some hold what isn't mended
//! yet: each names its finding, and loses its mark with the fix. The others
//! walk through every place there is, and write lists to look at into the
//! folder named by `ACCESS_OUT`: the tree of each takes half a minute, what
//! fits at three sizes seven minutes, Tab through them all seven minutes. They
//! are run by hand at the end of a phase, with the heavy-mesh check:
//! `ACCESS_OUT=out cargo test -p ui --lib access_tests -- --ignored`.

mod crate_story;
mod fits;
mod held;
mod into;
mod keys;
mod places;
mod said;
mod second;
mod stops;
pub(super) use places::with_cube;
pub(super) use tree::heard;
mod tree;

use super::tests::State;

/// The workbench, run without a window.
type H = egui_kittest::Harness<'static, State>;

/// Writes `text` as `name` into the folder `ACCESS_OUT`, when it is set.
fn write_out(name: &str, text: &str) {
    if let Some(folder) = std::env::var_os("ACCESS_OUT") {
        let path = std::path::PathBuf::from(folder).join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
}
