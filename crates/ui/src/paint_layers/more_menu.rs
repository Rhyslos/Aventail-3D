//! The buttons under the layer list and its ··· menu ([decision 0227](../../../../docs/decisions/0227-paint-layers-on-top.md)):
//! every kind of layer to add ([`NewLayer`]) and everything that can be
//! done with the chosen one ([`LayerOp`]). Command search lists the same
//! two, so each is written once.

use super::alone::SHOW_ONLY_LABEL;
use super::{Change, GRAPH_FILL_MENU, PaintLayersPanel, Parts};
use super::{add_mask, add_smart_mask, delete_layer, graph_layer, presets, remove_mask};
use crate::focus::{InSight, WhyNot, WithKeys};
use crate::text::tr;
use crate::theme;
use egui::containers::menu::MenuConfig;
use egui::{Popup, PopupCloseBehavior, RectAlign, Ui, UiKind, UiStackInfo};
use paint::{Layer, LayerPath, SmartKind, TextureSet};

/// The button under the list with everything else (decision 0227).
pub(crate) const MORE_LABEL: &str = crate::text!("···");

/// What that button is called: three dots say nothing alone.
pub(crate) const MORE_NAME: &str = crate::text!("··· More for layers");

/// The entry that brings a picture in as a layer.
pub(crate) const PICTURE_LABEL: &str = crate::text!("+ Picture…");

/// The entry that lays a picture on the model as a decal, and what it does.
pub(crate) const DECAL_LABEL: &str = crate::text!("+ Decal…");
pub(crate) const DECAL_HINT: &str = crate::text!(
    "Lay a picture file on the model like a sticker, in the middle of the view: a label, a crest, \
     a rune. It is a layer above the chosen one, and can be moved, turned and sized whenever you \
     like"
);

/// The entry that copies a layer to another material.
pub(crate) const COPY_TO_LABEL: &str = crate::text!("Copy to material");

/// A layer to add.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NewLayer {
    Paint,
    Fill,
    Group,
    Gradient,
    LightAndShade,
    EdgeHighlight,
    Material,
    ColourChange,
    Dirt,
    Wear,
    Rust,
}

impl NewLayer {
    /// The three with a button of their own under the list.
    pub(crate) const COMMON: [Self; 3] = [Self::Paint, Self::Fill, Self::Group];

    /// Those in ···, as it lists them.
    pub(crate) const MORE: [Self; 5] = [
        Self::Gradient,
        Self::LightAndShade,
        Self::EdgeHighlight,
        Self::Material,
        Self::ColourChange,
    ];

    /// Those that lay roughness and metal, so only with the realism
    /// channels.
    pub(crate) const REALISM: [Self; 3] = [Self::Dirt, Self::Wear, Self::Rust];

    /// Its entry, what it does, and its undo step.
    pub(crate) fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Paint => (
                crate::text!("+ Paint"),
                crate::text!("A new paint layer above the chosen one, to paint on"),
                crate::text!("Add a paint layer"),
            ),
            Self::Fill => (
                crate::text!("+ Fill"),
                crate::text!(
                    "A new fill layer above the chosen one: one colour everywhere. Clip it to \
                     the layer below to colour only what that layer covers"
                ),
                crate::text!("Add a fill layer"),
            ),
            Self::Group => (
                crate::text!("+ Group"),
                crate::text!(
                    "A new empty group above the chosen layer: drag layers onto it to put them in"
                ),
                crate::text!("Add a paint layer group"),
            ),
            Self::Gradient => (
                crate::text!("+ Gradient"),
                crate::text!(
                    "A new gradient above the chosen layer: dark at the bottom of the object \
                     to light at the top, to give it form. Change its colours and direction \
                     in its settings"
                ),
                crate::text!("Add a gradient layer"),
            ),
            Self::LightAndShade => (
                crate::text!("+ Light and shade"),
                crate::text!(
                    "A new layer above the chosen one with soft light and shade from a sun: \
                     warm where the sun reaches, cool in the shade, as a start to paint \
                     over. Hide it with its eye to paint without lighting"
                ),
                crate::text!("Add a light and shade layer"),
            ),
            Self::EdgeHighlight => (
                crate::text!("+ Edge highlight"),
                crate::text!(
                    "A new layer above the chosen one that catches the light along the \
                     object's outer edges, as hand-painted textures do. Change its colour, \
                     and the edges' width and breakup in its smart mask"
                ),
                crate::text!("Add an edge highlight"),
            ),
            Self::Material => (
                crate::text!("+ Material"),
                crate::text!(
                    "A new material layer above the chosen one: brushed metal, wood, stone \
                     or a coat of paint, laid on from every side of the object so it needs \
                     no particular UVs. Choose which and its colours in its settings"
                ),
                crate::text!("Add a material layer"),
            ),
            Self::ColourChange => (
                crate::text!("+ Colour change"),
                crate::text!(
                    "A new layer above the chosen one that changes the colours of everything \
                     under it and never the paint itself: warmer, stronger, darker, or one \
                     colour into another. Clip it to change only the layer below it"
                ),
                crate::text!("Add a colour change"),
            ),
            Self::Dirt => (
                crate::text!("+ Dirt"),
                crate::text!(
                    "Rough, dark grime in the creases and over the lower part of the \
                     object, through a Dirt smart mask"
                ),
                crate::text!("Add dirt"),
            ),
            Self::Wear => (
                crate::text!("+ Wear"),
                crate::text!(
                    "Bare, shiny metal showing through on worn, chipped edges, through \
                     a Wear smart mask. Put it above the paint it wears through"
                ),
                crate::text!("Add wear"),
            ),
            Self::Rust => (
                crate::text!("+ Rust"),
                crate::text!(
                    "Rough orange-brown rust spreading from edges and creases, with \
                     streaks running down, through a Rust smart mask"
                ),
                crate::text!("Add rust"),
            ),
        }
    }

    /// Why it can't be added to `set` now, if it can't.
    pub(crate) fn not_now(self, set: Option<&TextureSet>) -> Option<&'static str> {
        (Self::REALISM.contains(&self) && !set.is_some_and(|s| s.realism)).then_some(crate::text!(
            "It lays roughness and metal, so it needs the realism channels: tick Realism \
             channels, further down in ··· under the layers, first"
        ))
    }

    /// The layer, for a texture `size` pixels across.
    pub(crate) fn make(self, size: u32) -> Option<Layer> {
        match self {
            Self::Paint => Some(Layer::paint(tr("Paint"), paint::Image::new(size)?)),
            Self::Fill => Some(Layer::fill(tr("Fill"), [128, 128, 128, 255])),
            Self::Group => Some(Layer::group(tr("Group"), Vec::new())),
            Self::Gradient => Some(presets::gradient_layer(paint::Image::new(size)?)),
            Self::LightAndShade => presets::light_and_shade(size),
            Self::EdgeHighlight => presets::edge_highlight(size),
            Self::Material => {
                // Named by its kind, as from the shelf.
                let kind = paint::MaterialKind::Metal;
                let image = paint::Image::new(size)?;
                let mut layer = Layer::paint(super::material_kind_name(kind), image);
                layer.material = Some(paint::MaterialFill::of(kind));
                Some(layer)
            }
            Self::ColourChange => Some(Layer::change(
                tr(super::change_rows::COLOUR_CHANGE),
                paint::ColourChange::default(),
            )),
            Self::Dirt => presets::realism_mask_layer(SmartKind::Dirt, size),
            Self::Wear => presets::realism_mask_layer(SmartKind::Wear, size),
            Self::Rust => presets::realism_mask_layer(SmartKind::Rust, size),
        }
    }

    /// `set` with it above the chosen layer (`active`), chosen.
    pub(super) fn added(self, set: &TextureSet, active: Option<&[usize]>) -> Option<Change> {
        let layer = self.make(set.size)?;
        added(set, active, layer, self.info().2)
    }
}

/// `set` with `layer` above the chosen one (`active`), chosen, as the undo
/// step `label`.
fn added(
    set: &TextureSet,
    active: Option<&[usize]>,
    layer: Layer,
    label: &'static str,
) -> Option<Change> {
    let mut set = set.clone();
    // Made on the shape: a gradient, light and shade, or a smart mask.
    let remake = layer.is_made() || layer.mask.as_ref().is_some_and(|m| m.smart.is_some());
    let path = set.insert_layer(layer, active)?;
    Some(Change::Set {
        set,
        label,
        key: None,
        choose: Some(path),
        remake,
    })
}

/// Something to do with the chosen layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayerOp {
    ShowOnly,
    Up,
    Down,
    Duplicate,
    MergeDown,
    Group,
    Ungroup,
    WhiteMask,
    BlackMask,
    SmartMask,
    RemoveMask,
    Delete,
}

impl LayerOp {
    /// The kinds of mask to give a layer without one.
    pub(crate) const MASKS: [Self; 3] = [Self::WhiteMask, Self::BlackMask, Self::SmartMask];

    /// Those for `layer`, as ··· lists them (Copy to material goes after
    /// Duplicate).
    fn of(layer: &Layer) -> Vec<Self> {
        let mut out = vec![Self::ShowOnly, Self::Up, Self::Down, Self::Duplicate];
        out.push(Self::MergeDown);
        out.push(if layer.children().is_some() {
            Self::Ungroup
        } else {
            Self::Group
        });
        // (Its mask is among its settings, under the list.)
        out.push(Self::Delete);
        out
    }

    /// Its entry, what it does, and its undo step.
    pub(crate) fn info(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::ShowOnly => (
                SHOW_ONLY_LABEL,
                crate::text!(
                    "Hide the other layers for now, to look at this one or paint on it. They \
                     stay as they are, and exports still have them. Alt + click on the layer's \
                     eye does the same"
                ),
                "",
            ),
            Self::Up => (
                crate::text!("Up"),
                crate::text!(
                    "Move the chosen layer up one place: over the one above it, into an open \
                     group, or out of its own"
                ),
                crate::text!("Move a paint layer"),
            ),
            Self::Down => (
                crate::text!("Down"),
                crate::text!(
                    "Move the chosen layer down one place: under the one below it, into an \
                     open group, or out of its own"
                ),
                crate::text!("Move a paint layer"),
            ),
            Self::Duplicate => (
                crate::text!("Duplicate"),
                crate::text!("A copy of the chosen layer just above it"),
                crate::text!("Duplicate a paint layer"),
            ),
            Self::MergeDown => (
                crate::text!("Merge down"),
                crate::text!(
                    "Mix the chosen layer into the one under it, as you see them, into one \
                     paint layer"
                ),
                crate::text!("Merge paint layers"),
            ),
            Self::Group => (
                crate::text!("Group"),
                crate::text!("Put the chosen layer in a new group"),
                crate::text!("Group a paint layer"),
            ),
            Self::Ungroup => (
                crate::text!("Ungroup"),
                crate::text!("Take the group's layers out of it and remove the group"),
                crate::text!("Ungroup paint layers"),
            ),
            Self::WhiteMask => (
                crate::text!("Add white mask"),
                crate::text!("A mask that shows all of the layer: paint black on it to hide parts"),
                crate::text!("Add a mask"),
            ),
            Self::BlackMask => (
                crate::text!("Add black mask"),
                crate::text!(
                    "A mask that hides all of the layer: paint white on it, or fill \
                     polygons, to show parts"
                ),
                crate::text!("Add a mask"),
            ),
            Self::SmartMask => (
                crate::text!("Add smart mask"),
                crate::text!(
                    "A mask made from the shape: the layer shows on its outer edges to \
                     start with. Choose edges, cavities, facing up or height in its \
                     settings, and break it up with noise"
                ),
                crate::text!("Add a smart mask"),
            ),
            Self::RemoveMask => (
                crate::text!("Remove mask"),
                crate::text!("Remove the chosen layer's mask: all of the layer shows again"),
                super::REMOVE_MASK_LABEL,
            ),
            Self::Delete => (
                crate::text!("Delete"),
                crate::text!("Delete the chosen layer"),
                super::DELETE_LABEL,
            ),
        }
    }

    /// Why it can't be done with the layer at `path` of `set`, if it can't.
    pub(crate) fn not_now(self, set: &TextureSet, path: &[usize]) -> Option<&'static str> {
        let layer = set.layer(path)?;
        let room = set.layer_count() < paint::set::MAX_LAYERS;
        let why = match self {
            // (Quick: Merge down's try would mix two whole layers every
            // frame, decision 0188.)
            Self::Up if !set.can_step(path, true) => crate::text!("It is at the top already"),
            Self::Down if !set.can_step(path, false) => crate::text!("It is at the bottom already"),
            Self::MergeDown => return set.merge_stop(path).map(merge_words),
            Self::Duplicate if set.layer_count() + layer.count() > paint::set::MAX_LAYERS => {
                crate::text!("The material has as many layers as it can hold")
            }
            Self::Group if !room => {
                crate::text!("The material has as many layers as it can hold")
            }
            Self::Group if path.len() + layer.depth() + 1 > paint::set::MAX_DEPTH => {
                crate::text!("It is in as many groups as a layer can be")
            }
            Self::Ungroup if layer.children().is_none_or(Vec::is_empty) => {
                crate::text!("The group is empty")
            }
            Self::Delete if set.layer_count() <= layer.count() => {
                crate::text!("It is the only layer, so it stays. Its eye hides it")
            }
            _ => return None,
        };
        Some(why)
    }

    /// What it does to the layer at `path` of `set`; `None` when it can't.
    pub(super) fn change(self, set: &TextureSet, path: &[usize], alone: bool) -> Option<Change> {
        if self == Self::ShowOnly {
            return Some(Change::Alone((!alone).then(|| path.to_vec())));
        }
        let mut set = set.clone();
        let mut remake = false;
        let choose: LayerPath = match self {
            Self::ShowOnly => return None,
            Self::Up | Self::Down => {
                let path = set.move_layer(path, self == Self::Up)?;
                return Some(Change::Moved(set, path));
            }
            Self::Duplicate => {
                // A copy with a smart mask is made on the shape as the first
                // was (decision 0195).
                remake = set
                    .layer(path)
                    .and_then(|l| l.mask.as_ref())
                    .is_some_and(|m| m.smart.is_some());
                set.duplicate_layer(path)?
            }
            Self::MergeDown => {
                let merged = set.merged(path).ok()?;
                if let Some(changes) = merged.changes {
                    return Some(Change::AskToMerge(
                        Box::new(merged.set),
                        merged.path,
                        changes,
                    ));
                }
                set = merged.set;
                merged.path
            }
            Self::Group => set.group_layer(path, tr("Group"))?,
            Self::Ungroup => set.ungroup(path)?,
            Self::WhiteMask => add_mask(&mut set, path, true)?,
            Self::BlackMask => add_mask(&mut set, path, false)?,
            Self::SmartMask => {
                remake = true;
                add_smart_mask(&mut set, path)?
            }
            Self::RemoveMask => remove_mask(&mut set, path)?,
            Self::Delete => delete_layer(&mut set, path)?,
        };
        Some(Change::Set {
            set,
            label: self.info().2,
            key: None,
            choose: Some(choose),
            remake,
        })
    }
}

/// Why a layer can't be merged down at all (decision 0358).
fn merge_words(why: paint::MergeStop) -> &'static str {
    match why {
        paint::MergeStop::NothingUnder => {
            crate::text!("There is no layer under it to merge into")
        }
        paint::MergeStop::IntoAChange => crate::text!(
            "The layer under it is a colour change, which holds no paint to merge into"
        ),
    }
}

/// An entry as wide as the menu, so that a click anywhere on its row counts,
/// greyed with the reason when it can't be used. Whether it was clicked.
fn entry(ui: &mut Ui, text: &str, hint: &str, not_now: Option<&str>) -> bool {
    let response = ui
        .add_enabled(not_now.is_none(), egui::Button::new(text))
        .on_hover_text(hint);
    match not_now {
        Some(why) => response.greyed_because(why).clicked(),
        None => response.clicked(),
    }
}

/// A menu's small heading.
fn heading(ui: &mut Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).small().color(theme::TEXT_WEAK));
}

impl PaintLayersPanel {
    /// The buttons under the list (decision 0227): the paint, fill and
    /// group adds, and ··· with the rest (the other kinds of layer, what
    /// can be done to the chosen one, the realism channels and presets).
    pub(super) fn footer(
        &mut self,
        ui: &mut Ui,
        parts: &Parts<'_>,
        out: &mut Vec<Change>,
    ) -> Option<presets::PresetAsk> {
        let mut asked = None;
        ui.horizontal_wrapped(|ui| {
            crate::focus::together(ui);
            for new in NewLayer::COMMON {
                let (text, hint, _) = new.info();
                if ui.button(tr(text)).on_hover_text(tr(hint)).clicked() {
                    out.extend(new.added(parts.set, parts.active));
                }
            }
            // It stays open for Up and Down, to go on moving; the others
            // close it themselves.
            let stays = MenuConfig::new().close_behavior(PopupCloseBehavior::CloseOnClickOutside);
            let button = ui.button(tr(MORE_LABEL));
            let button = crate::focus::call(button, tr(MORE_NAME));
            crate::focus::tell_menu(&button);
            // Beside the panel, not over it: moving a layer shows in the
            // list.
            let beside = egui::Rect::from_x_y_ranges(
                ui.clip_rect().left() - 8.0..=button.rect.right(),
                button.rect.y_range(),
            );
            Popup::menu(&button)
                .anchor(beside)
                .align(RectAlign::LEFT_START)
                .align_alternatives(&[
                    RectAlign::LEFT,
                    RectAlign::LEFT_END,
                    RectAlign::RIGHT_START,
                    RectAlign::BOTTOM_START,
                ])
                .close_behavior(stays.close_behavior)
                .info(
                    UiStackInfo::new(UiKind::Menu)
                        .with_tag_value(MenuConfig::MENU_CONFIG_TAG, stays),
                )
                .show_with_keys(|ui| asked = self.more_menu(ui, parts, out));
            button.on_hover_text(tr(
                "More: other kinds of layer (gradient, light and shade, edge highlight, \
                 material, colour change, a picture, a decal), moving, copying, grouping and deleting the \
                 chosen layer, the realism channels and presets",
            ));
        });
        asked
    }

    /// The ··· menu.
    fn more_menu(
        &mut self,
        ui: &mut Ui,
        parts: &Parts<'_>,
        out: &mut Vec<Change>,
    ) -> Option<presets::PresetAsk> {
        let set = parts.set;
        ui.set_min_width(220.0);
        // As tall as it is, scrolling only in a window too low for it.
        let most = (ui.ctx().content_rect().height() - 24.0).max(200.0);
        ui.set_max_height(most);
        crate::fitting::side_scroll("paint_more_menu")
            .auto_shrink([true, true])
            .max_height(most)
            .show_in_sight(ui, |ui| {
                self.add_entries(ui, parts, out);
                if let Some(path) = parts.active
                    && let Some(layer) = set.layer(path)
                {
                    ui.separator();
                    heading(ui, crate::trf!("{} {}", tr("Layer"), layer.name));
                    self.layer_entries(ui, parts, (path, layer), out);
                }
                ui.separator();
                let before = out.len();
                super::realism_row(ui, set, out);
                ui.separator();
                let asked = presets::presets_row(ui, set, parts.active.is_some());
                if out.len() > before || asked.is_some() {
                    ui.close();
                }
                asked
            })
            .inner
    }

    /// The kinds of layer to add that have no button of their own.
    fn add_entries(&mut self, ui: &mut Ui, parts: &Parts<'_>, out: &mut Vec<Change>) {
        let set = parts.set;
        heading(ui, tr("Add"));
        let mut add = |ui: &mut Ui, new: NewLayer| {
            let (text, hint, _) = new.info();
            if entry(ui, tr(text), tr(hint), new.not_now(Some(set)).map(tr)) {
                out.extend(new.added(set, parts.active));
                ui.close();
            }
        };
        for new in NewLayer::MORE {
            add(ui, new);
        }
        // The realism masks (decision 0209), greyed until the channels they
        // lay are there.
        for new in NewLayer::REALISM {
            add(ui, new);
        }
        // A graph fill (decision 0261): one of the project's material
        // graphs, worked out on the model.
        graph_entries(ui, parts, out);
        if entry(
            ui,
            tr(PICTURE_LABEL),
            tr(
                "Bring in a picture file (PNG, JPEG, TGA and others) as a new layer above the \
                 chosen one, stretched over the whole texture",
            ),
            None,
        ) {
            self.picture_asked = Some(parts.material.to_string());
            ui.close();
        }
        if entry(ui, tr(DECAL_LABEL), tr(DECAL_HINT), None) {
            self.decal_asked = true;
            ui.close();
        }
    }

    /// What can be done to the chosen layer.
    fn layer_entries(
        &mut self,
        ui: &mut Ui,
        parts: &Parts<'_>,
        (path, layer): (&[usize], &Layer),
        out: &mut Vec<Change>,
    ) {
        let set = parts.set;
        let alone = (self.alone.as_ref())
            .is_some_and(|a| a.material == parts.material && a.path.as_slice() == path);
        for op in LayerOp::of(layer) {
            let (text, hint, _) = op.info();
            let text = if op == LayerOp::ShowOnly && alone {
                tr("Show all layers")
            } else {
                tr(text)
            };
            let not_now = op.not_now(set, path).map(tr);
            if entry(ui, text, tr(hint), not_now) {
                out.extend(op.change(set, path, alone));
                if !matches!(op, LayerOp::Up | LayerOp::Down) {
                    ui.close();
                }
            }
            if op == LayerOp::Duplicate {
                copy_entries(ui, parts, (path, layer), out);
            }
        }
    }

    /// Adds `new` to the material shown, as its entry does (command
    /// search).
    pub(crate) fn add_new(
        &mut self,
        ctx: &egui::Context,
        doc: &mut scene::Document,
        new: NewLayer,
        note: &mut Option<String>,
    ) {
        self.search_change(ctx, doc, note, |set, active| new.added(set, active));
    }

    /// Does `op` to the chosen layer, as its entry does (command search).
    pub(crate) fn do_op(
        &mut self,
        ctx: &egui::Context,
        doc: &mut scene::Document,
        op: LayerOp,
        note: &mut Option<String>,
    ) {
        let alone = self.alone.is_some();
        self.search_change(ctx, doc, note, |set, active| op.change(set, active?, alone));
    }

    /// Locks the chosen layer's see-through part, or unlocks it (command
    /// search).
    pub(crate) fn toggle_lock(
        &mut self,
        ctx: &egui::Context,
        doc: &mut scene::Document,
        note: &mut Option<String>,
    ) {
        self.search_change(ctx, doc, note, |set, active| {
            let mut set = set.clone();
            let layer = set.layer_mut(active?)?;
            layer.locked = !layer.locked;
            Some(Change::Set {
                set,
                label: super::LOCK_STEP,
                key: None,
                choose: None,
                remake: false,
            })
        });
    }

    /// Turns the realism channels on or off (command search).
    pub(crate) fn toggle_realism(
        &mut self,
        ctx: &egui::Context,
        doc: &mut scene::Document,
        note: &mut Option<String>,
    ) {
        self.search_change(ctx, doc, note, |set, _| {
            Some(super::with_realism(set, !set.realism))
        });
    }

    fn search_change(
        &mut self,
        ctx: &egui::Context,
        doc: &mut scene::Document,
        note: &mut Option<String>,
        change: impl FnOnce(&TextureSet, Option<&[usize]>) -> Option<Change>,
    ) {
        let Some((material, set, active)) = self.shown_set(doc) else {
            *note = Some(tr("Select an object to paint first.").to_string());
            return;
        };
        if let Some(change) = change(&set, active.as_deref()) {
            self.apply(ctx, doc, &material, vec![change], note);
        }
    }
}

/// + Graph fill: the project's graphs, one entry each.
fn graph_entries(ui: &mut Ui, parts: &Parts<'_>, out: &mut Vec<Change>) {
    crate::focus::menu_button(ui, tr(GRAPH_FILL_MENU), |ui| {
        ui.set_min_width(200.0);
        if parts.cards.is_empty() {
            entry(
                ui,
                tr("No graphs yet"),
                "",
                Some(tr(
                    "Make a material graph in the Material mode first (the palette's Material), \
                     then lay it on here",
                )),
            );
        }
        for graph in parts.cards {
            let hint = if graph.follows_model {
                tr(
                    "A new graph fill above the chosen layer, running this graph on the model: it follows the model's edges, crevices and the like",
                )
            } else {
                tr(
                    "A new graph fill above the chosen layer, running this graph: its material laid over the object at its real-world size",
                )
            };
            if entry(ui, &graph.name, hint, None) {
                let layer = graph_layer(&graph.name, graph.id, parts.set.size);
                let label = crate::text!("Add a graph fill");
                out.extend(layer.and_then(|layer| added(parts.set, parts.active, layer, label)));
                ui.close();
            }
        }
    })
    .response
    .on_hover_text(tr(
        "A new layer made by one of the project's material graphs, worked out on the model: \
         graphs using the From the model boxes follow its edges and crevices",
    ));
}

/// Copy to material: the project's other materials, one entry each.
fn copy_entries(
    ui: &mut Ui,
    parts: &Parts<'_>,
    (path, layer): (&[usize], &Layer),
    out: &mut Vec<Change>,
) {
    let not_now = if layer.seam_blend.is_some() {
        Some(tr(
            "A Seam blend layer belongs to this material's seams: mark the other material's \
             seams with Blend seams instead",
        ))
    } else if parts.others.is_empty() {
        Some(tr(
            "There is no other material: give another part one of its own first (Attributes → \
             Materials)",
        ))
    } else {
        None
    };
    if not_now.is_some() {
        entry(ui, tr(COPY_TO_LABEL), "", not_now);
        return;
    }
    crate::focus::menu_button(ui, tr(COPY_TO_LABEL), |ui| {
        ui.set_min_width(160.0);
        for other in parts.others {
            if entry(
                ui,
                other,
                &crate::trf!("Put a copy on top of the layers of {}", other),
                None,
            ) {
                out.push(Change::CopyTo(path.to_vec(), other.clone()));
                ui.close();
            }
        }
    })
    .response
    .on_hover_text(tr(
        "Put a copy of the chosen layer on top of another material's layers, paint, masks and \
         all. Paint lands at the same places of the texture; gradients, smart masks and the \
         like are made again on that material's shapes",
    ));
}
