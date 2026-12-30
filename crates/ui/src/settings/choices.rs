//! The settings that are one of several: each type's choices, with their
//! names and what they do, for the Settings window, its search and the
//! manual's table.

use crate::text::tr;
use crate::theme::Accent;
use crate::tool_menu::ToolMenuStyle;
use crate::transforming::Axes;
use crate::undo_memory::UndoMemory;
use crate::units::Units;
use crate::viewport::{
    Environment, GridDetail, LayoutSwitch, LookChoice, Smoothing, SteadyFrames, TabPlacement,
    TabSleep,
};
use crate::workbench::{PackQuality, SeamHiding, UnwrapWay};
use config::Value;
use egui::Color32;

/// A value that is one of several.
pub(crate) trait Choice: Value + Copy + Sync + 'static {
    /// Every one, in the order shown.
    fn all() -> &'static [Self];
    /// Its name.
    fn name(self) -> &'static str;
    /// What it does; empty when its name says it.
    fn help(self) -> &'static str {
        ""
    }
    /// Its colour, for what is chosen by colour.
    fn swatch(self) -> Option<Color32> {
        None
    }
}

/// `choices!(TabSleep: label, explanation)`: a type with a list called
/// `ALL`, and the methods that name and explain one.
macro_rules! choices {
    ($($type:ty: $name:ident $(, $help:ident)?;)+) => {$(
        impl Choice for $type {
            fn all() -> &'static [Self] {
                &<$type>::ALL
            }
            fn name(self) -> &'static str {
                <$type>::$name(self)
            }
            $(fn help(self) -> &'static str {
                <$type>::$help(self)
            })?
        }
    )+};
}

choices! {
    LayoutSwitch: label, explanation;
    TabPlacement: label, explanation;
    TabSleep: label, explanation;
    GridDetail: label, explanation;
    Smoothing: label, explanation;
    SteadyFrames: label, explanation;
    LookChoice: label, explanation;
    Environment: label;
    UndoMemory: label, explanation;
    ToolMenuStyle: name, description;
    crate::selecting::SelectKeys: name, summary;
    tools::Scheme: name, summary;
    Units: name;
    SeamHiding: name, help;
    PackQuality: name, help;
    UnwrapWay: name, help;
}

impl Choice for Accent {
    fn all() -> &'static [Self] {
        &Self::ALL
    }
    fn name(self) -> &'static str {
        Self::name(self)
    }
    fn swatch(self) -> Option<Color32> {
        Some(self.colors().fill)
    }
}

impl Choice for Axes {
    fn all() -> &'static [Self] {
        &[Self::World, Self::Object]
    }
    fn name(self) -> &'static str {
        match self {
            Self::World => tr("The world's"),
            Self::Object => tr("The object's own"),
        }
    }
}

impl Choice for fileio::export::TextureFormat {
    fn all() -> &'static [Self] {
        &Self::ALL
    }
    fn name(self) -> &'static str {
        match self {
            Self::Png => tr("PNG"),
            Self::Tga => tr("TGA"),
            Self::None => tr("Leave out"),
        }
    }
}

impl Choice for fileio::export::PrintUnits {
    fn all() -> &'static [Self] {
        &Self::ALL
    }
    fn name(self) -> &'static str {
        match self {
            Self::Millimetres => tr("Millimetres"),
            Self::Centimetres => tr("Centimetres"),
            Self::Metres => tr("Metres"),
            Self::Inches => tr("Inches"),
        }
    }
}

/// The keyboard drawn in the Keys window: the computer's own until one is
/// chosen.
impl Choice for Option<crate::KeyboardLayout> {
    fn all() -> &'static [Self] {
        use crate::KeyboardLayout as K;
        const EVERY: [Option<K>; K::ALL.len() + 1] = {
            let mut every = [None; K::ALL.len() + 1];
            let mut i = 0;
            while i < K::ALL.len() {
                every[i + 1] = Some(K::ALL[i]);
                i += 1;
            }
            every
        };
        &EVERY
    }
    fn name(self) -> &'static str {
        match self {
            None => tr("As the computer's"),
            Some(layout) => layout.name(),
        }
    }
}
