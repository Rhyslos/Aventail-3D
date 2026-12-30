//! Speed and memory: undo's memory and how the view draws.

use crate::settings::held::Held;
use crate::text;
use config::Setting;
use crate::undo_memory::UndoMemory;
use crate::viewport::{Smoothing, SteadyFrames};

/// How much memory the undo history may fill (decision 0022).
pub(crate) const UNDO_MEMORY: Setting<UndoMemory> =
    Setting::new("speed.undo_memory", text!("Undo memory"), UndoMemory::Gb2);
/// How smooth the shapes' outlines are drawn (decision 0316).
pub(crate) const SMOOTH_OUTLINES: Setting<Smoothing> = Setting::new(
    "speed.smooth_outlines",
    text!("Smooth outlines"),
    Smoothing::Automatic,
);
/// When the app keeps drawing at the screen's pace (decision 0231).
pub(crate) const STEADY_FRAMES: Setting<SteadyFrames> = Setting::new(
    "speed.steady_frames",
    text!("Steady frame rate"),
    SteadyFrames::WhilePainting,
);

pub(super) const HELD: &[&dyn Held] = &[
    at!(UNDO_MEMORY, undo_memory),
    at!(SMOOTH_OUTLINES, view.smoothing),
    at!(STEADY_FRAMES, view.steady_frames),
];
