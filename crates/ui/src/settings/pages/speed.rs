//! Speed and memory: undo's memory and how the view draws.

use super::{Extra, Page, PageOf, SectionOf};
use crate::text;
use crate::undo_memory::UndoMemory;
use crate::viewport::{Smoothing, SteadyFrames};
use config::Setting;

/// How much memory the undo history may fill (decision 0022).
pub(crate) const UNDO_MEMORY: Setting<UndoMemory> =
    Setting::new("speed.undo_memory", text!("Undo memory"), UndoMemory::Gb2)
        .says(text!(
            "The oldest steps go when it is full; the newest always stays"
        ))
        .tip(text!(
            "Undo keeps steps until they fill this much memory, then forgets the oldest first. \
             There is no limit on the number of steps."
        ))
        .words(text!("history steps levels ram limit"));
/// How smooth the shapes' outlines are drawn (decision 0316).
pub(crate) const SMOOTH_OUTLINES: Setting<Smoothing> = Setting::new(
    "speed.smooth_outlines",
    text!("Smooth outlines"),
    Smoothing::Automatic,
)
.says(text!("Turn it off if the view feels slow"))
.tip(text!("How smooth the outlines of shapes are drawn."))
.words(text!(
    "antialiasing anti-aliasing msaa jagged samples quality"
));
/// When the app keeps drawing at the screen's pace (decision 0231).
pub(crate) const STEADY_FRAMES: Setting<SteadyFrames> = Setting::new(
    "speed.steady_frames",
    text!("Steady frame rate"),
    SteadyFrames::WhilePainting,
)
.says(text!("Stops the flicker some screens have"))
.tip(text!(
    "Some screens with a variable refresh rate (FreeSync, G-Sync) flicker when the app draws \
     unevenly. Drawing at the screen's own steady pace stops it."
))
.words(text!("vsync fps freesync gsync flicker refresh"));

/// The page.
pub(super) const PAGE: PageOf = PageOf {
    page: Page::Speed,
    name: text!("Speed and memory"),
    sections: &[
        SectionOf::new(
            text!("Drawing"),
            &[
                at!(SMOOTH_OUTLINES, view.smoothing),
                at!(STEADY_FRAMES, view.steady_frames),
            ],
        ),
        SectionOf {
            extra: Some(Extra::UndoInUse),
            ..SectionOf::new(
                text!("Memory"),
                &[
                    at!(super::general::TABS_SLEEP, view.tab_sleep),
                    at!(UNDO_MEMORY, undo_memory),
                ],
            )
        },
    ],
};
