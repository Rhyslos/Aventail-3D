//! The viewport's options, kept with the settings: the grid's detail,
//! the surface (plain, checker or stretch), the shading, symmetry, and
//! the grid and checker images the renderer draws with.

use crate::selecting::SelectKeys;
use crate::text::tr;
use crate::transforming::{Axes, SnapSettings};
use serde::{Deserialize, Serialize};
use tools::NavigationSettings;

/// How detailed the grid is: how far apart its finest lines are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GridDetail {
    /// Lines every metre (and stronger ones every 10 m): the calmest.
    #[default]
    Metre,
    /// Each metre square cut into four: lines every 50 cm as well.
    HalfMetre,
    /// Thin lines every 10 cm as well: for placing things precisely.
    TenCentimetres,
}

/// What shapes' surfaces show ([decision 0102](../../../../docs/decisions/0102-checker-and-stretch.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Surface {
    /// Their materials' colours.
    #[default]
    Plain,
    /// A checker laid on by their UVs, to see how a texture would sit.
    Checker,
    /// How much their UVs stretch: green where even, through yellow to
    /// red.
    Stretch,
    /// Only how much their UVs stretch one way more than the other: their
    /// angles (decision 0244).
    StretchAngle,
    /// Only how far their UVs' size is off the object's texel density.
    StretchSize,
    /// A picture of your own (decision 0244), laid on by their UVs and
    /// shown behind the UVs.
    Texture,
    /// The numbered checker (decision 0107): cells labelled A1 to H8 in
    /// a gradient of the app's accent colour, laid on by their UVs.
    NumberedChecker,
    /// Their painted textures (decision 0177), laid on by their UVs over
    /// their materials' colours.
    Painted,
    /// Their vertex colours (decision 0205), over their materials'
    /// colours.
    VertexColours,
}

impl Surface {
    /// Every choice, in the order offered.
    pub const ALL: [Surface; 9] = [
        Self::Plain,
        Self::Painted,
        Self::VertexColours,
        Self::Texture,
        Self::Checker,
        Self::NumberedChecker,
        Self::Stretch,
        Self::StretchAngle,
        Self::StretchSize,
    ];

    /// Its name in the Display menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Plain => tr("Colours"),
            Self::Checker => tr("Checker"),
            Self::Stretch => tr("Stretch"),
            Self::StretchAngle => tr("Stretch: angles"),
            Self::StretchSize => tr("Stretch: size"),
            Self::Texture => tr("Texture picture"),
            Self::NumberedChecker => tr("Numbered checker"),
            Self::Painted => tr("Painted"),
            Self::VertexColours => tr("Vertex colours"),
        }
    }

    /// What it shows, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Plain => tr("Each surface in its material's colour"),
            Self::Painted => tr(
                "Each material's painted texture, laid on by the UVs over its colour. Where \
                 nothing is painted, the colour shows. The UV Editor shows it behind the \
                 UVs too.",
            ),
            Self::VertexColours => tr(
                "Each polygon corner's vertex colour, over its material's colour: the \
                 colours a game can read from the shape itself, with no texture",
            ),
            Self::Checker => tr(
                "A checker laid on by the UVs: where the squares stay square and even, a \
                 texture will too. The tint runs red across and green up the texture, so a \
                 piece turned or mirrored shows.",
            ),
            Self::NumberedChecker => tr(
                "A checker of labelled cells laid on by the UVs, A1 at the top left of the \
                 texture to H8 at the bottom right, in colours from the app's accent: see \
                 at once which part of the texture each part of the shape uses, and which \
                 way round it lies (the labels turn and mirror with it). The UV Editor shows \
                 it behind the UVs too.",
            ),
            Self::StretchAngle => tr(
                "Only whether the UVs stretch one way more than the other (their angles are \
                 off): green where square, red where twice as long one way. Size doesn't count.",
            ),
            Self::StretchSize => tr(
                "Only whether the UVs are too big or too small against the rest of the object \
                 (its texel density): green where right, red where twice off. Shape doesn't count.",
            ),
            Self::Texture => tr(
                "A picture of your own (UV → Texture picture → Choose picture…), laid on by the UVs and \
                 shown behind the UVs in the UV Editor: see how a real texture will sit. Its mip \
                 level shows how it looks far away.",
            ),
            Self::Stretch => tr(
                "How evenly the UVs lie: green where even, yellow where 1.5 times off, red \
                 where twice off (stretched one way, or too big or small against the rest \
                 of the object), purple where a polygon has no room on the texture",
            ),
        }
    }
}

/// How painted surfaces are lit and shown ([decision 0198](../../../../docs/decisions/0198-paint-previews.md)):
/// the ways a painter checks a texture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PaintPreview {
    /// The viewport's soft studio light.
    #[default]
    Lit,
    /// The texture's own colours with no light, as most hand-painted
    /// games show them.
    Unlit,
    /// Cel shading: lit and shaded bands with a hard edge.
    Toon,
    /// Close to how Godot shows it as standard.
    Godot,
    /// The colours as greys, to check light and dark.
    Values,
    /// Blurred, as if squinting.
    Squint,
    /// Godot's look with its toon shading.
    GodotToon,
    /// Lit realistically by a turnable light and the sky, with the
    /// realism channels (decision 0207).
    Realistic,
    /// The roughness channel as greys.
    Roughness,
    /// The metal channel as greys.
    Metal,
    /// The height channel as greys (decision 0213).
    Height,
    /// Only the glow, on black (decision 0213).
    Glow,
}

impl PaintPreview {
    /// Every preview, in the order offered.
    pub const ALL: [PaintPreview; 12] = [
        Self::Lit,
        Self::Unlit,
        Self::Toon,
        Self::Godot,
        Self::GodotToon,
        Self::Realistic,
        Self::Values,
        Self::Squint,
        Self::Roughness,
        Self::Metal,
        Self::Height,
        Self::Glow,
    ];

    /// Whether it shows one realism channel on its own.
    pub fn is_channel(self) -> bool {
        matches!(
            self,
            Self::Roughness | Self::Metal | Self::Height | Self::Glow
        )
    }

    /// Its name in the menus.
    pub fn label(self) -> &'static str {
        match self {
            Self::Lit => tr("Lit"),
            Self::Unlit => tr("Unlit"),
            Self::Toon => tr("Toon"),
            Self::Godot => tr("Godot"),
            Self::Values => tr("Value check"),
            Self::Squint => tr("Squint"),
            Self::GodotToon => tr("Godot toon"),
            Self::Realistic => tr("Realistic"),
            Self::Roughness => tr("Roughness only"),
            Self::Metal => tr("Metal only"),
            Self::Height => tr("Height only"),
            Self::Glow => tr("Glow only"),
        }
    }

    /// What it shows, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Lit => tr("The viewport's soft studio light over the painting"),
            Self::Unlit => tr(
                "The painting's own colours, with no light: how most hand-painted games \
                 show it, since the light and shade are painted in",
            ),
            Self::Toon => tr(
                "Cartoon (cel) shading: a lit side and a cooler shaded side with a hard \
                 line between, and a thin rim of light around the outline, as toon games \
                 draw it",
            ),
            Self::GodotToon => tr(
                "Godot's look with its own toon shading (a material's Diffuse Mode set to \
                 Toon): the sun's light in a soft step",
            ),
            Self::Godot => tr(
                "Close to Godot's standard look: a sun, the sky's light and Filmic tone \
                 mapping. Its own lights and settings will still change it a little",
            ),
            Self::Realistic => tr(
                "Lit as a game engine lights realistic materials: a sun you can turn round \
                 the model and the sky's light and reflections, with the roughness, metal \
                 and glow you painted",
            ),
            Self::Roughness => tr(
                "Only the roughness, as greys: white is rough (a dull, spread reflection), \
                 black is smooth (a sharp, shiny one)",
            ),
            Self::Metal => tr("Only the metal, as greys: white is metal, black isn't"),
            Self::Height => tr(
                "Only the height, as greys: mid-grey is flat, lighter is raised, darker is \
                 sunk",
            ),
            Self::Glow => {
                tr("Only the glow, its colour on black: where the surface gives off light")
            }
            Self::Values => tr(
                "The painting in greys, to check light against dark: a texture reads well \
                 when its parts differ in lightness, not only in colour",
            ),
            Self::Squint => tr(
                "The painting blurred, as if squinting at it: only big shapes and colours \
                 remain, as from far away in a game",
            ),
        }
    }
}

/// How many checker squares go across the texture: one per 128 pixels,
/// at least 4.
pub fn checker_squares(texture_size: u32) -> f32 {
    (texture_size as f32 / 128.0).max(4.0)
}

/// The numbered checker image's size in pixels (decision 0107): its
/// labels stay sharp up close.
pub const GRID_IMAGE_SIZE: usize = 1024;

/// How far round the colour wheel object `id`'s numbered checker is
/// turned when each object has its own (decision 0243): spread by the
/// golden ratio, so neighbouring ids get far-apart colours.
pub fn checker_hue(id: u64) -> f32 {
    const GOLDEN: f64 = 0.618_033_988_749_895;
    ((id as f64 * GOLDEN).fract()) as f32
}

/// The numbered checker image in `colors` (`ViewportView::grid_colors`):
/// [`GRID_IMAGE_SIZE`] pixels square, four bytes a pixel (sRGB), its first
/// row the top of the texture square.
pub fn grid_image(colors: [[u8; 3]; 2]) -> Vec<u8> {
    uv::grid::numbered_checker(GRID_IMAGE_SIZE, colors[0], colors[1])
}

/// How shapes are drawn in the viewport ([decision 0063](../../../../docs/decisions/0063-wireframe.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Shading {
    /// Solid, softly lit surfaces; their edges drawn on top only with
    /// [`ViewOptions::show_edges`] (decision 0220). The earlier Shaded
    /// with wires look, saved in older settings, reads as this one.
    #[default]
    #[serde(alias = "ShadedWithWires")]
    Shaded,
    /// Only the edges, seen through the shape: every edge at once, front
    /// and back.
    Wireframe,
}

impl Shading {
    /// Every look, in the order offered.
    pub const ALL: [Shading; 2] = [Self::Shaded, Self::Wireframe];

    /// Its name, in the menu and on the button.
    pub fn label(self) -> &'static str {
        match self {
            Self::Shaded => tr("Shaded"),
            Self::Wireframe => tr("Wireframe"),
        }
    }

    /// What it shows, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Shaded => {
                tr("Solid, softly lit surfaces. Tick Edges to draw every edge on top as well")
            }
            Self::Wireframe => tr(
                "Only the edges, seen through the shape: front and back at once. Clicking \
                 still picks the shape.",
            ),
        }
    }

    /// Whether surfaces are drawn.
    pub fn shows_faces(self) -> bool {
        self != Self::Wireframe
    }
}

/// The angle new objects are smoothed by (decision 0126): the same as
/// Hard edges by angle starts at.
pub const AUTO_HARD_ANGLE: f32 = scene::STANDARD_SMOOTHING_ANGLE;

impl ViewOptions {
    /// These options with an old "fine grid lines on" setting turned into
    /// the finest grid level.
    #[must_use]
    pub fn migrated(mut self) -> Self {
        if self.legacy_fine_grid {
            self.grid_detail = GridDetail::TenCentimetres;
            self.legacy_fine_grid = false;
        }
        self.interface_size = self.interface_size.map(crate::interface_size::within);
        self
    }

    /// These options as the app starts with them: locked axes and the
    /// view as a player sees it are off, whatever they were. Left on, they
    /// were a trap the next day: nothing moved sideways, or everything was
    /// big pixels, for no reason one could see (decision 0362).
    #[must_use]
    pub fn at_start(self) -> Self {
        Self {
            locked: [false; 3],
            player_view: false,
            ..self.migrated()
        }
    }

    /// How large the interface is, in per cent.
    pub fn interface_size(&self) -> u32 {
        self.interface_size
            .unwrap_or(crate::interface_size::STANDARD)
    }
}

impl GridDetail {
    /// Every level, from calm to detailed.
    pub const ALL: [GridDetail; 3] = [Self::Metre, Self::HalfMetre, Self::TenCentimetres];

    /// The menu entry's name.
    pub fn label(self) -> &'static str {
        match self {
            Self::Metre => tr("Every 1 m"),
            Self::HalfMetre => tr("Every 50 cm (quarters)"),
            Self::TenCentimetres => tr("Every 10 cm (fine)"),
        }
    }

    /// The finest lines' spacing, as written in the viewport's corner.
    pub fn spacing_text(self) -> &'static str {
        match self {
            Self::Metre => "1 m",
            Self::HalfMetre => tr("50 cm"),
            Self::TenCentimetres => tr("10 cm"),
        }
    }

    /// The finest lines' spacing for the renderer, in centimetres, or
    /// `None` for only the 1 m and 10 m lines.
    pub fn fine_spacing(self) -> Option<f32> {
        match self {
            Self::Metre => None,
            Self::HalfMetre => Some(50.0),
            Self::TenCentimetres => Some(10.0),
        }
    }

    /// The next level, round again after the finest (the palette button).
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            Self::Metre => Self::HalfMetre,
            Self::HalfMetre => Self::TenCentimetres,
            Self::TenCentimetres => Self::Metre,
        }
    }

    /// A plain-language description, for tooltips.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Metre => tr("Grid lines every metre: the calmest ground"),
            Self::HalfMetre => tr("Each metre square cut into four: lines every 50 cm"),
            Self::TenCentimetres => tr("Thin lines every 10 cm, for placing things precisely"),
        }
    }
}

/// When the app keeps drawing at the screen's own pace instead of only
/// when something changes ([decision 0231](../../../../docs/decisions/0231-steady-frame-rate.md)).
///
/// Screens with a variable refresh rate (FreeSync, G-Sync) follow the
/// app's pace: drawing only when the mouse moves makes that pace jump,
/// and some such screens flicker in brightness when it does. Drawing
/// steadily keeps them calm, for a little more power use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum SteadyFrames {
    /// On the Paint page only, where the flicker was seen (the standard).
    #[default]
    WhilePainting,
    /// On every page.
    Always,
    /// Never: draw only when something changes, the least power.
    Off,
}

impl SteadyFrames {
    /// Every choice, in the order listed.
    pub const ALL: [SteadyFrames; 3] = [Self::WhilePainting, Self::Always, Self::Off];

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::WhilePainting => tr("While painting"),
            Self::Always => tr("Always"),
            Self::Off => tr("Off"),
        }
    }

    /// What it does, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::WhilePainting => tr(
                "Draw steadily on the Paint and Sculpt pages, where the most changes with each \
                 move of the mouse: stops the flicker some FreeSync and G-Sync screens show (the standard)",
            ),
            Self::Always => tr(
                "Draw steadily on every page: for a screen that flickers elsewhere too. Uses a \
                 little more power",
            ),
            Self::Off => tr(
                "Draw only when something changes: the least power; a screen with a variable \
                 refresh rate may flicker",
            ),
        }
    }

    /// Whether to keep drawing now: `painting` while on the Paint or
    /// Sculpt page,
    /// `focused` while the window is the one in use (an app in the
    /// background never keeps drawing).
    pub fn keeps_drawing(self, painting: bool, focused: bool) -> bool {
        focused
            && match self {
                Self::WhilePainting => painting,
                Self::Always => true,
                Self::Off => false,
            }
    }
}

/// How smooth the edges of what the views draw are (Settings → Viewport →
/// Smooth outlines; [decision 0316](../../../../docs/decisions/0316-viewport-overhaul-plan.md)):
/// how many samples each pixel is drawn from.
///
/// Saved with the view options. A value this version doesn't know (one a
/// newer version wrote, or a mistyped one) reads as Automatic, so the
/// other options beside it are kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub enum Smoothing {
    /// 4×, except where the computer draws without a graphics card, which
    /// 4× would slow down many times over (the standard).
    #[default]
    Automatic,
    /// Four samples a pixel: smooth outlines.
    Four,
    /// One: the least work. Lines and dots still smooth themselves.
    Off,
}

impl<'de> Deserialize<'de> for Smoothing {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// What the setting is saved as.
        #[derive(Deserialize)]
        #[serde(rename = "Smoothing")]
        enum Saved {
            Four,
            Off,
            #[serde(other)]
            Automatic,
        }
        Ok(match Saved::deserialize(deserializer)? {
            Saved::Four => Self::Four,
            Saved::Off => Self::Off,
            Saved::Automatic => Self::Automatic,
        })
    }
}

impl Smoothing {
    /// Every choice, in the order listed.
    pub const ALL: [Smoothing; 3] = [Self::Automatic, Self::Four, Self::Off];

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => tr("Automatic"),
            Self::Four => tr("4×"),
            Self::Off => tr("Off"),
        }
    }

    /// What it does, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Automatic => tr(
                "4×, or Off on a computer without a graphics card in use, where 4× would make \
                 every frame several times slower (the standard)",
            ),
            Self::Four => tr(
                "Each pixel is drawn from four samples, so the outlines of shapes look smooth. \
                 A little more work for the graphics card",
            ),
            Self::Off => tr(
                "The quickest, for a slow computer: the outlines of shapes show small steps. \
                 Edges, points and the grid stay smooth",
            ),
        }
    }

    /// How many samples a pixel is drawn from, `software` being whether
    /// the computer draws without a graphics card.
    pub fn samples(self, software: bool) -> u32 {
        match self {
            Self::Automatic if software => 1,
            Self::Automatic | Self::Four => 4,
            Self::Off => 1,
        }
    }
}

/// How the layouts are switched on the right of the menu bar (decision
/// 0265): the bigger buttons with pictures (the standard), or the small
/// text tabs the app had before, kept so the two can be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LayoutSwitch {
    /// One bar of buttons, each with a picture and a name; the layout in
    /// use is filled with the accent colour. The menu bar is a little
    /// taller for them.
    #[default]
    Buttons,
    /// Small text tabs, the one in use underlined in the accent colour.
    SmallTabs,
}

impl LayoutSwitch {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [LayoutSwitch; 2] = [Self::Buttons, Self::SmallTabs];

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::Buttons => tr("Buttons with pictures"),
            Self::SmallTabs => tr("Small tabs"),
        }
    }

    /// What it looks like, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::Buttons => tr(
                "Bigger buttons, each with a picture and a name; the layout in use is filled \
                 with the accent colour (the standard)",
            ),
            Self::SmallTabs => {
                tr("Small text tabs, the layout in use underlined: a slimmer menu bar")
            }
        }
    }
}

/// Where the scene tabs sit (decision 0266): one tab for each project
/// open in the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TabPlacement {
    /// In the menu bar, between the menus and the layout buttons: no
    /// room taken from the views (the standard).
    #[default]
    InMenuBar,
    /// On a row of their own above the menu bar, as in a web browser:
    /// more room for long names, a little less for the views.
    OwnRow,
}

impl TabPlacement {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [TabPlacement; 2] = [Self::InMenuBar, Self::OwnRow];

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::InMenuBar => tr("In the menu bar"),
            Self::OwnRow => tr("On their own row"),
        }
    }

    /// What it looks like, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::InMenuBar => tr(
                "The tabs sit between the menus and the layout buttons, so the views keep all their height (the standard)",
            ),
            Self::OwnRow => tr(
                "The tabs get a row of their own above the menu bar, as in a web browser: more room for long names",
            ),
        }
    }
}

/// When a tab left for another goes to sleep ([decision 0267](../../../../docs/decisions/0267-sleeping-tabs.md)):
/// what is costly to keep (its meshes and textures on the graphics card,
/// worked-out shapes and pictures) is let go of, and everything needed to
/// carry on exactly as left is kept. Waking a big project takes a moment,
/// so the standard waits a little before putting a tab to sleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TabSleep {
    /// As soon as another tab is used: the least memory, but coming back
    /// to a big project waits while it wakes.
    StraightAway,
    /// Two minutes after it was left (the standard): switching back and
    /// forth is instant, tabs left a while free their memory.
    #[default]
    After2Minutes,
    /// Ten minutes after it was left.
    After10Minutes,
    /// Half an hour after it was left.
    After30Minutes,
    /// Never: every tab keeps everything, even when memory runs low.
    Never,
}

impl TabSleep {
    /// Every choice, in the order Settings lists them.
    pub const ALL: [TabSleep; 5] = [
        Self::StraightAway,
        Self::After2Minutes,
        Self::After10Minutes,
        Self::After30Minutes,
        Self::Never,
    ];

    /// How long after being left a tab sleeps; `None` for never.
    pub fn delay(self) -> Option<std::time::Duration> {
        let minutes = match self {
            Self::StraightAway => 0,
            Self::After2Minutes => 2,
            Self::After10Minutes => 10,
            Self::After30Minutes => 30,
            Self::Never => return None,
        };
        Some(std::time::Duration::from_secs(minutes * 60))
    }

    /// Its name in Settings.
    pub fn label(self) -> &'static str {
        match self {
            Self::StraightAway => tr("Straight away"),
            Self::After2Minutes => tr("After 2 minutes"),
            Self::After10Minutes => tr("After 10 minutes"),
            Self::After30Minutes => tr("After 30 minutes"),
            Self::Never => tr("Never"),
        }
    }

    /// What it means, for its tooltip.
    pub fn explanation(self) -> &'static str {
        match self {
            Self::StraightAway => tr(
                "A tab sleeps as soon as you use another: the least memory used, but coming back \
                 to a big project takes a moment while it wakes",
            ),
            Self::After2Minutes => tr(
                "A tab sleeps two minutes after you leave it, so switching back and forth is \
                 instant (the standard)",
            ),
            Self::After10Minutes => tr("A tab sleeps ten minutes after you leave it"),
            Self::After30Minutes => tr("A tab sleeps half an hour after you leave it"),
            Self::Never => tr(
                "Tabs never sleep: each keeps everything ready, even when the computer runs low \
                 on memory",
            ),
        }
    }
}

/// How the viewport is shown and steered: choices the user can switch,
/// which are remembered between sessions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewOptions {
    /// How detailed the grid is. Lines every metre as standard, for a calm
    /// ground.
    pub grid_detail: GridDetail,
    /// Settings saved before the grid had three levels said only whether
    /// the 10 cm lines were on; read so that choice carries over.
    #[serde(rename = "fine_grid", skip_serializing)]
    pub legacy_fine_grid: bool,
    /// Which mouse controls move the view.
    pub navigation: NavigationSettings,
    /// Whether all four views (perspective, top, front, right) are shown
    /// at once, rather than one filling the viewport.
    pub four_views: bool,
    /// Whether the box, lasso and brush only select what can be seen, as
    /// a click does. On as standard (decision 0126; before, off, decision
    /// 0029): the saved name changed with it, so everyone starts with the
    /// new standard once.
    #[serde(rename = "select_visible")]
    pub select_visible_only: bool,
    /// Which keys add to and take from the selection.
    pub select_keys: SelectKeys,
    /// How the move, rotate and scale gizmos snap.
    pub snap: SnapSettings,
    /// Texture lock (milestone 5): moving points keeps the texture in
    /// place. Remembered; off as standard.
    pub texture_lock: bool,
    /// Axes that can't change while moving, rotating or scaling (X, Y,
    /// Z).
    pub locked: [bool; 3],
    /// Whether the gizmo follows the world's axes or the object's own.
    pub axes: Axes,
    /// Whether hard edges are *not* marked in the Points, Edges and
    /// Polygons modes (they are as standard; decision 0053).
    pub hide_hard_edges: bool,
    /// Whether the selected objects show which way each polygon faces,
    /// as short lines (off as standard; decision 0053).
    pub show_normals: bool,
    /// Whether every object's collision shapes are outlined, not only the
    /// selected objects' (off as standard; decision 0151).
    pub show_collision: bool,
    /// Whether every shown object's polygons are drawn cut into the
    /// triangles the export makes, as faint lines (off as standard;
    /// decision 0161).
    pub show_triangles: bool,
    /// Whether seams are marked in the Points, Edges and Polygons modes
    /// (off as standard; always in the UV mode; decision 0096).
    pub show_seams: bool,
    /// Show where a normal-map bake will show a line or smear (decision
    /// 0249).
    pub show_bake_seams: bool,
    /// Whether each object's numbered checker is in colours of its own
    /// (decision 0243), to tell objects' UVs apart.
    pub checker_per_object: bool,
    /// The mip level the texture picture is shown at (0 itself; decision
    /// 0244): how a game shows it from further away.
    pub mip_level: u32,
    /// The live mirror's settings, remembered for the next object
    /// mirrored (decision 0088).
    pub symmetry: Symmetry,
    /// Whether Dissolve goes ahead across a sharp corner without asking
    /// first ("Don't warn me again"; it asks as standard, decision 0057).
    pub dissolve_without_warning: bool,
    /// How shapes are drawn: shaded or wireframe.
    pub shading: Shading,
    /// Whether the shapes' edges are drawn over their surfaces (decision
    /// 0220): off as standard, so a shape reads as its form; the Points,
    /// Edges and Polygons modes tick it while they are in use. Wireframe
    /// always shows them.
    pub show_edges: bool,
    /// Whether the Paint page shows the grid (off as standard, decision
    /// 0223): painting is about the model, and the grid is only clutter
    /// round it.
    pub paint_grid: bool,
    /// What shapes' surfaces show: colours, a checker or the stretch.
    pub surface: Surface,
    /// How painted surfaces are lit and shown (decision 0198).
    pub paint_preview: PaintPreview,
    /// Whether the paint tools sit in the left bar, under the modes,
    /// rather than floating along the viewport's bottom (the standard;
    /// decision 0213).
    pub paint_tools_left: bool,
    /// Where the reference picture lies on the Paint page (decision 0355).
    pub reference: crate::ReferencePlace,
    /// How far the realistic preview's sun is turned round the model, in
    /// degrees (decision 0207).
    pub light_turn: f32,
    /// What surrounds the model in the realistic preview: the light and
    /// reflections it gets (see `Environment`).
    pub environment: Environment,
    /// How bright the realistic preview is, in stops: 0 as lit, each
    /// step up doubling the light, each step down halving it.
    pub exposure: f32,
    /// Whether the views show the model as a player sees it (decision
    /// 0200), and how.
    pub player_view: bool,
    /// See `player_view`.
    pub player: super::PlayerView,
    /// Whether Cavity is *off*: ridges not brightened and creases not
    /// darkened. Cavity is on as standard (decision 0065).
    pub hide_cavity: bool,
    /// Whether surfaces are softly darkened where they meet and in deep
    /// folds (Display → Soft corners; decision 0316): off as standard.
    pub soft_corners: bool,
    /// The keyboard the Keys window draws, once picked there (`None`:
    /// guessed from the system language; decision 0061).
    pub keyboard: Option<crate::KeyboardLayout>,
    /// Whether clicking the view dice (or snapping to it with Ctrl while
    /// orbiting) turns a perspective view orthographic, until it is
    /// orbited away (off as standard; decision 0084).
    pub flat_from_dice: bool,
    /// Whether the selection is drawn larger, with a dark rim, in the
    /// viewport and the UV Editor (Settings → Interface → High contrast;
    /// off as standard; decision 0126).
    pub high_contrast: bool,
    /// Whether the app looks for new versions and downloads them, to
    /// offer (Settings → Interface → Updates; on as standard; decision
    /// 0169). Only an installed copy updates itself.
    pub check_for_updates: bool,
    /// The build the person chose to skip ("Skip this version"): it isn't
    /// offered again; a newer one is (decision 0173).
    pub skipped_update: Option<u32>,
    /// What clearing the selection does in the Points, Edges and Polygons
    /// modes (decision 0175): off (standard), the mode stays and a click on
    /// a shape selects it; on, the app goes back to the Model mode.
    pub leave_element_modes_when_empty: bool,
    /// How large the interface is, in per cent (Settings → Interface →
    /// Interface size; decision 0362). `None` until the app has started
    /// once with the setting: the scale kept before then is taken over.
    pub interface_size: Option<u32>,
    /// When the app keeps drawing at the screen's pace (decision 0231):
    /// while painting and sculpting, as standard.
    pub steady_frames: SteadyFrames,
    /// How smooth edges are drawn (Settings → Viewport → Smooth outlines;
    /// decision 0316): Automatic as standard.
    pub smoothing: Smoothing,
    /// How the viewport draws the scene (Settings → Viewport → Look;
    /// decision 0230): the one called Standard unless chosen.
    pub look: super::LookChoice,
    /// The person's own look, used when `look` is Custom.
    pub custom_look: super::SceneLook,
    /// How the layouts are switched on the menu bar (Settings →
    /// Interface → Layouts; decision 0265): buttons with pictures as
    /// standard.
    pub layout_switch: LayoutSwitch,
    /// Where the scene tabs sit (Settings → Interface → Projects;
    /// decision 0266): in the menu bar as standard.
    pub tab_placement: TabPlacement,
    /// Whether New and Open start a new tab (the standard; an empty,
    /// untouched project's tab is used instead) rather than replacing the
    /// project in the tab in use (decision 0266). Options saved before it
    /// read as on.
    pub open_in_new_tab: bool,
    /// When a tab left for another goes to sleep (Settings → Interface →
    /// Projects; decision 0267): after two minutes as standard.
    pub tab_sleep: TabSleep,
}

impl Default for ViewOptions {
    fn default() -> Self {
        Self {
            grid_detail: GridDetail::default(),
            legacy_fine_grid: false,
            navigation: NavigationSettings::default(),
            four_views: false,
            select_visible_only: true,
            select_keys: SelectKeys::default(),
            snap: SnapSettings::default(),
            texture_lock: false,
            locked: [false; 3],
            axes: Axes::default(),
            hide_hard_edges: false,
            show_normals: false,
            show_collision: false,
            show_triangles: false,
            show_seams: false,
            show_bake_seams: false,
            checker_per_object: false,
            mip_level: 0,
            symmetry: Symmetry::default(),
            dissolve_without_warning: false,
            shading: Shading::default(),
            show_edges: false,
            paint_grid: false,
            surface: Surface::default(),
            paint_preview: PaintPreview::default(),
            light_turn: 0.0,
            environment: Environment::default(),
            exposure: 0.0,
            player_view: false,
            player: super::PlayerView::default(),
            hide_cavity: false,
            soft_corners: false,
            keyboard: None,
            flat_from_dice: false,
            high_contrast: false,
            check_for_updates: true,
            skipped_update: None,
            leave_element_modes_when_empty: false,
            interface_size: None,
            steady_frames: SteadyFrames::default(),
            smoothing: Smoothing::default(),
            look: super::LookChoice::default(),
            custom_look: super::SceneLook::default(),
            paint_tools_left: false,
            reference: crate::ReferencePlace::default(),
            layout_switch: LayoutSwitch::default(),
            tab_placement: TabPlacement::default(),
            open_in_new_tab: true,
            tab_sleep: TabSleep::default(),
        }
    }
}

/// The live mirror's settings ([decision 0088](../../../../docs/decisions/0088-live-mirror.md)):
/// what the Symmetry button gives the selected objects, and what its menu
/// shows. Each object keeps its own mirror; these are remembered for the
/// next one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Symmetry {
    /// Across which of the world's axes, X, Y and Z (X as standard: left
    /// and right).
    pub axes: [bool; 3],
    /// How far the mirror is moved from the world centre along X, Y and Z,
    /// in centimetres.
    pub offset: [f32; 3],
    /// How near points at the seam must be to become one, in centimetres
    /// (0.1 as standard).
    pub weld_distance: f32,
}

/// The standard weld distance, in centimetres.
pub(crate) const WELD_DISTANCE: f32 = scene::LiveMirror::WELD_DISTANCE;

impl Default for Symmetry {
    fn default() -> Self {
        Self {
            axes: [true, false, false],
            offset: [0.0; 3],
            weld_distance: WELD_DISTANCE,
        }
    }
}

impl Symmetry {
    /// The mirror these settings make, if any axis is chosen.
    pub fn mirror(&self) -> Option<scene::LiveMirror> {
        // On the object (decision 0126): the offset is from its pivot,
        // along its own axes.
        let mirror = scene::LiveMirror {
            axes: self.axes,
            centre: glam::Vec3::from_array(self.offset),
            weld_distance: self
                .weld_distance
                .clamp(0.0, scene::LiveMirror::MAX_WELD_DISTANCE),
            on_object: true,
        };
        mirror.is_valid().then_some(mirror)
    }

    /// The settings of an object's `mirror`.
    pub fn of(mirror: scene::LiveMirror) -> Self {
        Self {
            axes: mirror.axes,
            offset: mirror.centre.to_array(),
            weld_distance: mirror.weld_distance,
        }
    }
}

/// What surrounds the model in the realistic preview: the light from all
/// round and what shiny surfaces reflect. Made by the app (no picture
/// files), so it costs nothing to switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Environment {
    /// A dark studio with big soft lights: shiny metal shows clear,
    /// bright reflections (the standard).
    #[default]
    Studio,
    /// Outdoors: a blue sky, a bright sun and the ground below.
    Sky,
    /// A low, warm sun and a cooler sky.
    Sunset,
}

impl Environment {
    /// Every choice, in the order listed.
    pub const ALL: [Environment; 3] = [Self::Studio, Self::Sky, Self::Sunset];

    /// Its name in the list.
    pub fn label(self) -> &'static str {
        match self {
            Self::Studio => crate::text::tr("Studio lights"),
            Self::Sky => crate::text::tr("Outdoors"),
            Self::Sunset => crate::text::tr("Sunset"),
        }
    }

    /// Its number for the renderer.
    pub fn index(self) -> u32 {
        match self {
            Self::Studio => 0,
            Self::Sky => 1,
            Self::Sunset => 2,
        }
    }
}

/// The most the realistic preview's exposure is turned up or down, in
/// stops.
pub(crate) const MAX_EXPOSURE: f32 = 4.0;

#[cfg(test)]
mod checker_hue_tests {
    use super::*;

    #[test]
    fn neighbouring_objects_get_far_apart_hues() {
        for id in 1..50u64 {
            let (a, b) = (checker_hue(id), checker_hue(id + 1));
            assert!((0.0..1.0).contains(&a));
            let d = (a - b).abs();
            let apart = d.min(1.0 - d);
            assert!(apart > 0.2, "{id}: {a} {b}");
        }
        assert_eq!(
            checker_hue(7),
            checker_hue(7),
            "always the same for an object"
        );
    }

    #[test]
    fn the_switch_is_off_as_standard() {
        assert!(!ViewOptions::default().checker_per_object);
    }
}
