//! This project's page in the Settings window: what is saved in the project
//! and not with the app, so a change is a step to undo.
//!
//! Its values are laid out as settings for the time the window is drawn
//! ([`of`]), so that they look and work as every other row; what was changed
//! becomes commands ([`commands`]).

use super::pages::{Page, PageOf, SectionOf};
use crate::text;
use crate::units::Units;
use config::{Setting, Settings, Unit};
use scene::{Command, KitGrid, MendOptions, Scene, TextureSettings};
use serde::{Deserialize, Serialize};

/// A texture's width and height, in pixels, from [`scene::TEXTURE_SIZES`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TextureSize(u32);

impl super::choices::Choice for TextureSize {
    fn all() -> &'static [Self] {
        const EVERY: [TextureSize; scene::TEXTURE_SIZES.len()] = {
            let mut every = [TextureSize(0); scene::TEXTURE_SIZES.len()];
            let mut i = 0;
            while i < every.len() {
                every[i] = TextureSize(scene::TEXTURE_SIZES[i]);
                i += 1;
            }
            every
        };
        &EVERY
    }
    fn name(self) -> &'static str {
        crate::text::tr(match self.0 {
            256 => text!("256 px"),
            512 => text!("512 px"),
            1024 => text!("1024 px"),
            2048 => text!("2048 px"),
            4096 => text!("4096 px"),
            8192 => text!("8192 px"),
            16384 => text!("16384 px"),
            _ => text!("A size of its own"),
        })
    }
}

/// The units lengths are shown and typed in.
pub(crate) const UNITS: Setting<Units> =
    Setting::new("project.units", text!("Units"), Units::Metres)
        .says(text!(
            "Only how sizes are shown and typed, never the shapes"
        ))
        .words(text!("metres centimetres meters scale measure"));
const KIT_STEP: Setting<f32> = Setting::new("project.kit_step", text!("Kit grid"), 1.0)
    .within(
        mesh::MIN_GRID_STEP as f64 / 100.0,
        mesh::MAX_GRID_STEP as f64 / 100.0,
    )
    .says(text!("The step a modular kit's pieces are sized to"))
    .words(text!("modular tile snap size"))
    .unit(Unit::Sign(text!(" m")))
    .slider(0.25, 8.0, 0.25);
const KIT_SIZED: Setting<bool> =
    Setting::new("project.kit_sized", crate::kit::KIT_SIZED_LABEL, false)
        .tip(crate::kit::KIT_SIZED_HELP)
        .words(text!("modular new primitives"));
const TEXTURE_SIZE: Setting<TextureSize> = Setting::new(
    "project.texture_size",
    text!("Texture size"),
    TextureSize(2048),
)
.says(text!("The width and height textures are made for"))
.words(text!("resolution pixels 2k 4k"));
const DENSITY: Setting<f32> =
    Setting::new("project.density", text!("Texture on each metre"), 512.0)
        .within(1.0, scene::MAX_DENSITY as f64)
        .says(text!("The texel density Set texel density aims for"))
        .words(text!("texel density pixels resolution"))
        .unit(Unit::Sign(text!(" px/m")))
        .slider(64.0, 2048.0, 64.0);
const MENDING: Setting<bool> =
    Setting::new("project.mending", text!("Mend UVs after each edit"), true)
        .says(text!(
            "What an edit squashed or stretched is laid out again"
        ))
        .tip(text!(
            "When on (standard), each modelling edit lays out again the UVs it broke (squashed, \
             stretched, mirrored or far off in size), around the UVs it kept. Off: edits leave \
             UVs as they come out, for you to unwrap."
        ))
        .words(text!("repair fix automatic uv"));
const UNEVEN: Setting<f32> =
    Setting::new("project.mending_uneven", text!("Mend when stretched"), 3.0)
        .within(
            *uv::mend::LIMITS.start() as f64,
            *uv::mend::LIMITS.end() as f64,
        )
        .tip(text!(
            "A polygon an edit changed counts as broken when it is stretched this many times \
             more one way than the other. Lower mends more."
        ))
        .words(text!("uv distortion limit"))
        .unit(Unit::Sign(text!("×")))
        .slider(*uv::mend::LIMITS.start() as f64, 10.0, 0.5)
        .while_on(|s| s.get(&MENDING))
        .rare();
const SIZE_OFF: Setting<f32> =
    Setting::new("project.mending_size", text!("Mend when sized off"), 3.0)
        .within(
            *uv::mend::LIMITS.start() as f64,
            *uv::mend::LIMITS.end() as f64,
        )
        .tip(text!(
            "A polygon an edit changed counts as broken when its texture is this many times \
             bigger or smaller than the polygons' around it. Lower mends more."
        ))
        .words(text!("uv scale limit"))
        .unit(Unit::Sign(text!("×")))
        .slider(*uv::mend::LIMITS.start() as f64, 10.0, 0.5)
        .while_on(|s| s.get(&MENDING))
        .rare();

/// The page.
pub(crate) const PAGE: PageOf = PageOf {
    page: Page::Project,
    name: super::pages::PROJECT,
    sections: &[
        SectionOf::new(text!("Measuring"), &[own!(UNITS)]),
        SectionOf::new(text!("Modular kit"), &[own!(KIT_STEP), own!(KIT_SIZED)]),
        SectionOf::new(
            text!("Textures and UVs"),
            &[
                own!(TEXTURE_SIZE),
                own!(DENSITY),
                own!(MENDING),
                own!(UNEVEN),
                own!(SIZE_OFF),
            ],
        ),
    ],
};

/// What of `scene` is on the page.
pub(crate) fn of(scene: &Scene) -> Settings {
    let mut values = Settings::default();
    values.set(&UNITS, scene.units().into());
    let kit = scene.kit_grid();
    values.set(&KIT_STEP, kit.step / 100.0);
    values.set(&KIT_SIZED, kit.sized_shapes);
    let texture = scene.texture();
    values.set(&TEXTURE_SIZE, TextureSize(texture.size));
    values.set(&DENSITY, texture.density);
    let mending = scene.mending();
    values.set(&MENDING, mending.on);
    values.set(&UNEVEN, mending.uneven);
    values.set(&SIZE_OFF, mending.size_off);
    values
}

/// The commands that make `before` (as [`of`] gave it) into `after`.
pub(crate) fn commands(before: &Settings, after: &Settings) -> Vec<Command> {
    let mut commands = Vec::new();
    let differ = |id: &str| {
        let of = |s: &Settings| {
            s.texts()
                .find(|(i, _)| *i == id)
                .map(|(_, t)| t.to_string())
        };
        of(before) != of(after)
    };
    if differ(UNITS.id) {
        commands.push(Command::SetUnits(after.get(&UNITS).into()));
    }
    if differ(KIT_STEP.id) || differ(KIT_SIZED.id) {
        commands.push(Command::SetKitGrid(KitGrid {
            step: after.get(&KIT_STEP) * 100.0,
            sized_shapes: after.get(&KIT_SIZED),
        }));
    }
    if differ(TEXTURE_SIZE.id) || differ(DENSITY.id) {
        commands.push(Command::SetTexture(TextureSettings {
            size: after.get(&TEXTURE_SIZE).0,
            density: after.get(&DENSITY),
        }));
    }
    if [MENDING.id, UNEVEN.id, SIZE_OFF.id].into_iter().any(differ) {
        commands.push(Command::SetMending(MendOptions {
            on: after.get(&MENDING),
            uneven: after.get(&UNEVEN),
            size_off: after.get(&SIZE_OFF),
        }));
    }
    commands
}
