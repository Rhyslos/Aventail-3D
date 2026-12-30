//! A menu's list of settings or choices as a small window of its own, opened
//! from command search: "packing" or "checker" finds the list the entry is
//! in, and picking it shows the very same entries, wherever in the menus
//! they are (the December 2026 review: many entries couldn't be found).
//!
//! Commands that do one thing are found and run directly
//! ([`crate::command_search::MenuAction`]); what is a setting, or needs a
//! choice made beside it, is found here by its list.

use super::{Workbench, WorkbenchAction};
use crate::focus::InSight;
use crate::objects::DocRequest;
use crate::text::tr;
use egui::Ui;

/// A list inside the menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum MenuList {
    OpenRecent,
    KitGrid,
    SelectByMaterial,
    ApplyTransforms,
    AutoUnwrap,
    TrimRow,
    Project,
    Intents,
    AlignAndSpread,
    PackValues,
    UvBrushes,
    PieceSettings,
    StretchBudget,
    SeamBalance,
    SelectInUvs,
    Lightmap,
    UvSets,
    Texture,
    TrimSheet,
    TexturePicture,
    SeamSettings,
    UnwrapSettings,
    RelaxSettings,
    PackSettings,
    PlayerView,
    MendSettings,
    PaintPreview,
    Navigation,
    UvSnap,
    UvPivot,
    UvExact,
    UnwrapHistory,
    UvView,
    ExportScript,
    ExampleScripts,
    ObjectSettings,
    Units,
}

/// How a list is found and named.
pub(crate) struct ListInfo {
    /// Its own name, as the menu shows it.
    pub(crate) name: &'static str,
    /// The menu it is in: "UV → Settings".
    pub(crate) place: &'static str,
    /// What it is for.
    pub(crate) help: &'static str,
    /// What is in it, for the search: every entry's name (a test checks
    /// that none is missing), and what people call it elsewhere.
    pub(crate) words: &'static str,
}

impl MenuList {
    pub(crate) const ALL: [Self; 37] = [
        Self::OpenRecent,
        Self::KitGrid,
        Self::SelectByMaterial,
        Self::ApplyTransforms,
        Self::AutoUnwrap,
        Self::TrimRow,
        Self::Project,
        Self::Intents,
        Self::AlignAndSpread,
        Self::PackValues,
        Self::UvBrushes,
        Self::PieceSettings,
        Self::StretchBudget,
        Self::SeamBalance,
        Self::SelectInUvs,
        Self::Lightmap,
        Self::UvSets,
        Self::Texture,
        Self::TrimSheet,
        Self::TexturePicture,
        Self::SeamSettings,
        Self::UnwrapSettings,
        Self::RelaxSettings,
        Self::PackSettings,
        Self::PlayerView,
        Self::MendSettings,
        Self::PaintPreview,
        Self::Navigation,
        Self::UvSnap,
        Self::UvPivot,
        Self::UvExact,
        Self::UnwrapHistory,
        Self::UvView,
        Self::ExportScript,
        Self::ExampleScripts,
        Self::ObjectSettings,
        Self::Units,
    ];

    /// Its name, place, purpose and what is in it.
    pub(crate) fn info(self) -> ListInfo {
        let (name, place, help, words) = match self {
            Self::OpenRecent => (
                tr("Open recent"),
                tr("File"),
                tr("The projects you saved or opened last"),
                tr("clear the list"),
            ),
            Self::KitGrid => (
                tr(crate::kit::KIT_MENU),
                tr("Create"),
                tr("The kit grid modular pieces fit on, and its helpers"),
                tr("kit grid 1 m 2 m 4 m other: increase decrease size to kit grid"),
            ),
            Self::SelectByMaterial => (
                tr("Select by material"),
                tr("Select"),
                tr("Select the polygons of the selected objects that use a material"),
                "",
            ),
            Self::ApplyTransforms => (
                tr(crate::objects::APPLY_MENU),
                tr("Mesh → Shape and object"),
                tr("Set the objects' position, rotation or size back to none, looking the same"),
                tr("position rotation scale size everything freeze reset"),
            ),
            Self::AutoUnwrap => (
                tr(super::auto_unwrap::AUTO_UNWRAP_LABEL),
                tr("UV"),
                tr("Choose the steps of Auto-unwrap, run it, and keep them as recipes"),
                tr(
                    "steps suggest seams unwrap straighten set texel density pack lightmap uvs show \
                     the last auto-unwrap recipes keep in the project keep in the app",
                ),
            ),
            Self::TrimRow => (
                tr(super::unwrapping::PUT_ON_TRIM_LABEL),
                tr("UV → Lay out"),
                tr("Lay the selected strips on a row of the trim sheet"),
                tr("no rows yet"),
            ),
            Self::Project => (
                tr(super::projecting::PROJECT_LABEL),
                tr("UV"),
                tr("Make the selection's UVs by projecting a picture's shape onto it"),
                tr("flat box cylinder ball flat, from the view world-aligned planar cubic sphere"),
            ),
            Self::Intents => (
                tr(super::intents::INTENTS_LABEL),
                tr("UV → Pieces"),
                tr("What pieces keep after modelling changes them"),
                tr("keep this way up clear intents"),
            ),
            Self::AlignAndSpread => (
                tr(super::uv_pieces::ALIGN_LABEL),
                tr("UV → Pieces"),
                tr("Line up the pieces holding the selection, or spread them evenly"),
                tr(
                    "align left align centres across align right align top align middles up and down \
                     align bottom spread evenly across spread evenly up distribute",
                ),
            ),
            Self::PackValues => (
                tr(super::pack_values::PACK_VALUES_LABEL),
                tr("UV → Pieces"),
                tr("A packing group, the grain and a texture scale for the selected pieces"),
                tr(
                    "put in this group take out of its group keep the grain free to turn as the \
                     app's setting standard texture scale set",
                ),
            ),
            Self::UvBrushes => (
                tr(super::uv_brushes::UV_BRUSH_MENU),
                tr("UV → Pieces"),
                tr("Brushes that move, relax and pinch UVs in the UV Editor"),
                tr("grab uvs relax uvs pinch uvs brushes"),
            ),
            Self::PieceSettings => (
                tr(super::piece_settings::PIECE_SETTINGS_LABEL),
                tr("UV → Pieces"),
                tr("Give the selected pieces their own unwrap settings"),
                tr(
                    "method the app's automatic keep shapes, smoother keep sizes straighten as a \
                     strip don't straighten its own texel density give the selection these settings \
                     clear the selection's settings",
                ),
            ),
            Self::StretchBudget => (
                tr(super::seam_preferences::BUDGET_LABEL),
                tr("UV → Pieces"),
                tr("Give the selected pieces a stretch budget of their own"),
                tr("budget give the selection this budget clear the selection's budget"),
            ),
            Self::SeamBalance => (
                tr(super::seam_tools::BALANCE_LABEL),
                tr("UV → Seams"),
                tr("Whether suggested seams are few, or cut more so pieces stretch less"),
                tr("balance slider"),
            ),
            Self::SelectInUvs => (
                tr(super::uv_select::UV_SELECT_MENU),
                tr("UV"),
                tr("Select pieces by what is wrong with them, and grow or shrink in the texture"),
                tr(
                    "select overlapping select mirrored select stretched select similar pieces grow \
                     in the texture shrink in the texture shortest path in the texture isolate the \
                     selected pieces uv editor follows the viewport's selection copy uvs to similar \
                     pieces",
                ),
            ),
            Self::Lightmap => (
                tr(super::lightmap::LIGHTMAP_LABEL),
                tr("UV"),
                tr("The size and padding of a second UV set for baked light"),
                tr("lightmap size room round pieces light map 128 256 512 1024 2048 × px"),
            ),
            Self::UvSets => (
                tr(super::uv_sets::UV_SETS_LABEL),
                tr("UV"),
                tr("Several UV layouts on one object: choose, add, rename and delete them"),
                tr(
                    "add a set with this name rename the set worked on delete the set worked on uv \
                     channel uv map second set",
                ),
            ),
            Self::Texture => (
                tr("Texture"),
                tr("UV"),
                tr("The project's texture size and texel density"),
                tr(
                    "texture size texel density 256 512 1024 2048 4096 8192 16384 × px pixels per \
                     metre resolution",
                ),
            ),
            Self::TrimSheet => (
                tr("Trim sheet"),
                tr("UV"),
                tr("The rows of a shared texture strips are laid on"),
                tr("add a row even rows: 2 4 8 16 trims"),
            ),
            Self::TexturePicture => (
                tr(super::uv_texture::TEXTURE_PICTURE_LABEL),
                tr("UV"),
                tr("A picture of your own on the model, and the UV layout as a picture"),
                tr(
                    "choose picture… clear picture mip level export uv layout as png… export uv \
                     layout as svg… image template",
                ),
            ),
            Self::SeamSettings => (
                tr(super::automation::SEAMS_SETTINGS_LABEL),
                tr("UV → Settings"),
                tr("How Suggest seams picks seams"),
                tr(
                    "cut corners sharper than cut along hard edges stretch budget for every piece \
                     hide cuts underneath and at the back anywhere (shortest cuts) where the player \
                     doesn't look",
                ),
            ),
            Self::UnwrapSettings => (
                tr(super::automation::UNWRAP_SETTINGS_LABEL),
                tr("UV → Settings"),
                tr("How Unwrap lays pieces flat"),
                tr(
                    "method automatic keep shapes, smoother keep sizes straighten strips when \
                     unwrapping strip corners within unwrap as seams change live unwrap",
                ),
            ),
            Self::RelaxSettings => (
                tr(super::automation::RELAX_SETTINGS_LABEL),
                tr("UV → Settings"),
                tr("How much Relax evens UVs out"),
                tr("strength steps"),
            ),
            Self::PackSettings => (
                tr(super::automation::PACK_SETTINGS_LABEL),
                tr("UV → Settings"),
                tr("How Pack fits pieces into the square"),
                tr(
                    "padding turn pieces to fit stack identical pieces a texture per material a \
                     texture per object keep the grain more texture where wear is painted pack into \
                     a region udim tiles across fit fast standard best margin rotate",
                ),
            ),
            Self::PlayerView => (
                tr(super::player_view::PLAYER_VIEW_LABEL),
                tr("UV → Settings"),
                tr("How the player sees your assets, for seams and packing"),
                tr(
                    "third person first person top-down distance pack gives more texture where the \
                     player looks closest camera",
                ),
            ),
            Self::MendSettings => (
                tr(super::automation::MEND_SETTINGS_LABEL),
                tr("UV → Settings"),
                tr("How modelling edits fix the UVs they break"),
                tr("mend uvs after each edit mend when stretched mend when sized off repair"),
            ),
            Self::PaintPreview => (
                tr(crate::viewport::look::PREVIEW_LABEL),
                tr("Display"),
                tr("How your painting is lit, or one of its channels on its own"),
                tr(
                    "lit unlit toon godot value check squint godot toon realistic roughness only \
                     metal only height only glow only studio lights outdoors sunset light",
                ),
            ),
            Self::Navigation => (
                tr("Options"),
                tr("Viewport"),
                tr("How the mouse moves the view"),
                tr(
                    "navigation controls… orbit and zoom around the point under the mouse invert \
                     orbit direction show the turning point while orbiting alt + mouse works in \
                     every scheme pan",
                ),
            ),
            Self::UvSnap => (
                tr(crate::uv_editor::placing::SNAP_MENU),
                tr("UV Editor"),
                tr("What moves in the UV Editor snap to"),
                tr("a grid of texture pixels other pieces' corners other pieces' edges trim rows"),
            ),
            Self::UvPivot => (
                tr(crate::uv_editor::placing::PIVOT_MENU),
                tr("UV Editor"),
                tr("The point turns and sizes work round in the UV Editor"),
                tr(
                    "the selection's middle bottom left of the selection bottom right of the \
                     selection top left of the selection top right of the selection each piece's \
                     own middle the texture's middle your own point (ctrl + click) corner",
                ),
            ),
            Self::UvExact => (
                tr(crate::uv_editor::placing::EXACT_MENU),
                tr("UV Editor"),
                tr("Place, turn and size the selected UVs by typing numbers"),
                tr("pixels 0 to 1 numbers typed position rotate scale move place"),
            ),
            Self::UnwrapHistory => (
                tr(crate::uv_editor::history::HISTORY_TITLE),
                tr("UV"),
                tr(super::tabs::UNWRAP_HISTORY_HELP),
                tr(
                    "show unwrap history keep this unwrap versions snapshot compare go back \
                     before pack undo layout",
                ),
            ),
            Self::UvView => (
                tr("View"),
                tr("UV Editor"),
                tr("What the UV Editor shows: numbers on pieces, why a seam is there, a ruler"),
                tr(
                    "frame the texture square frame selected texels per screen pixel explain \
                     choices piece numbers measure ruler",
                ),
            ),
            Self::ExportScript => (
                tr("Export a script"),
                tr("Scripts"),
                tr("Save one of your scripts as a file of its own, to give to someone"),
                tr("share"),
            ),
            Self::ExampleScripts => (
                tr(super::scripting::EXAMPLES_ENTRY),
                tr("Scripts"),
                tr("Scripts to learn from and change"),
                tr("samples learn"),
            ),
            Self::ObjectSettings => (
                tr("Copy and paste settings"),
                tr("Attributes → Edit"),
                tr("Copy a shape's settings and give them to another of its kind"),
                tr("copy settings paste settings"),
            ),
            Self::Units => (
                tr("Units"),
                tr("Attributes"),
                tr("Show and type lengths in metres or centimetres"),
                tr("metres centimetres cm m length"),
            ),
        };
        ListInfo {
            name,
            place,
            help,
            words,
        }
    }
}

impl Workbench {
    /// Shows `list` in a small window.
    pub(crate) fn open_menu_list(&mut self, list: MenuList) {
        self.menu_list = Some(list);
    }

    /// The open list's window: the menu's own entries. An entry that would
    /// close the menu closes it, as do Esc and its close button.
    pub(super) fn menu_list_window(
        &mut self,
        ctx: &egui::Context,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        let Some(list) = self.menu_list else {
            return;
        };
        let info = list.info();
        let mut chosen = false;
        let height = (ctx.content_rect().height() - 160.0).clamp(120.0, 560.0);
        let outcome = crate::dialog::Dialog::new(info.name, 330.0)
            .id("menu list")
            .show(ctx, |d| {
                d.header(true, |_| {});
                d.body(|ui| {
                    crate::dialog::help(ui, info.help);
                    egui::ScrollArea::vertical()
                        .max_height(height)
                        .auto_shrink([false, true])
                        .show_in_sight(ui, |ui| {
                            let inner = ui.scope_builder(
                                egui::UiBuilder::new()
                                    .closable()
                                    .layout(egui::Layout::top_down_justified(egui::Align::Min)),
                                |ui| {
                                    crate::dialog::menu_style(ui.style_mut());
                                    self.menu_list_entries(ui, list, actions, requests);
                                },
                            );
                            chosen = inner.response.should_close();
                        });
                });
            });
        let (_, escape) = crate::dialog::enter_or_escape(ctx);
        if chosen || escape || outcome.closed {
            self.menu_list = None;
        }
    }

    /// The entries of `list`, as its menu draws them.
    fn menu_list_entries(
        &mut self,
        ui: &mut Ui,
        list: MenuList,
        actions: &mut Vec<WorkbenchAction>,
        requests: &mut Vec<DocRequest>,
    ) {
        match list {
            MenuList::OpenRecent => self.recent_entries(ui, actions),
            MenuList::KitGrid => self.kit_menu(ui, requests),
            MenuList::SelectByMaterial => self.material_names(ui),
            MenuList::ApplyTransforms => {
                crate::objects::apply_choices(ui, &self.document, requests);
            }
            MenuList::AutoUnwrap => self.auto_unwrap_entries(ui),
            MenuList::TrimRow => self.put_on_trim_menu(ui),
            MenuList::Project => self.project_entries(ui),
            MenuList::Intents => self.intent_entries(ui),
            MenuList::AlignAndSpread => self.align_entries(ui),
            MenuList::PackValues => self.pack_values_entries(ui),
            MenuList::UvBrushes => self.uv_brush_entries(ui),
            MenuList::PieceSettings => self.piece_settings_menu(ui),
            MenuList::StretchBudget => self.budget_menu(ui),
            MenuList::SeamBalance => self.seam_balance_slider(ui),
            MenuList::SelectInUvs => self.uv_select_entries(ui),
            MenuList::Lightmap => self.lightmap_entries(ui),
            MenuList::UvSets => self.uv_sets_entries(ui),
            MenuList::Texture => crate::uv_editor::texture_menu(ui, &mut self.document),
            MenuList::TrimSheet => crate::uv_editor::trim_menu(ui, &mut self.document),
            MenuList::TexturePicture => self.uv_texture_entries(ui),
            MenuList::SeamSettings
            | MenuList::UnwrapSettings
            | MenuList::RelaxSettings
            | MenuList::PackSettings
            | MenuList::PlayerView
            | MenuList::MendSettings => {
                let mut view = super::automation::UvSettingsView {
                    uv_settings: &mut self.uv_settings,
                    document: &mut self.document,
                };
                match list {
                    MenuList::SeamSettings => view.seams_settings(ui),
                    MenuList::UnwrapSettings => view.unwrap_settings(ui),
                    MenuList::RelaxSettings => view.relax_settings(ui),
                    MenuList::PackSettings => view.packing_menu(ui),
                    MenuList::PlayerView => view.player_settings(ui),
                    _ => view.mending_settings(ui),
                }
            }
            MenuList::PaintPreview => self.viewport.preview_entries(ui),
            MenuList::Navigation => {
                crate::viewport::chrome::option_entries(ui, &mut self.viewport);
            }
            MenuList::UvSnap => {
                crate::uv_editor::placing::snap_menu(ui, self.uv_editor.snap_to_mut());
            }
            MenuList::UvPivot => {
                let (pivot, own) = self.uv_editor.pivot_mut();
                crate::uv_editor::placing::pivot_menu(ui, pivot, own);
            }
            MenuList::UvExact => {
                self.uv_editor.exact_menu(ui, &mut self.document, self.mode);
            }
            MenuList::UnwrapHistory => self.unwrap_history_entries(ui),
            MenuList::UvView => super::tabs::uv_view_entries(ui, &mut self.uv_editor),
            MenuList::ExportScript => self.export_script_entries(ui, actions),
            MenuList::ExampleScripts => self.example_entries(ui),
            MenuList::ObjectSettings => crate::attributes::settings_entries(
                ui,
                &self.document,
                &mut self.objects.clipboard,
                requests,
            ),
            MenuList::Units => crate::attributes::unit_entries(ui, &mut self.units),
        }
    }
}
