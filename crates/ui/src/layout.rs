//! The arrangement of panels: the default, and checks on saved arrangements.

use crate::panel::Panel;
use crate::text::tr;
use egui_dock::{DockState, Node, NodeIndex, SurfaceIndex};

/// Share of the window width given to the viewport column (the right
/// column with Attributes and Objects gets the rest).
const MAIN_AREA_WIDTH: f32 = 0.75;
/// Share of the right column given to Attributes (Objects gets the rest).
const ATTRIBUTES_HEIGHT: f32 = 0.6;
/// Share of the right column given to Objects and the Paint layers in
/// the Paint layout (Attributes and the Paint tab get the rest).
const PAINT_LAYERS_HEIGHT: f32 = 0.45;
/// Share of the Paint layout's view column given to the views (the brush
/// bar gets the rest).
const PAINT_VIEW_HEIGHT: f32 = 0.8;
/// Share of the window width given to the node canvas in the Material
/// layout (the preview and Attributes get the rest).
const MATERIAL_AREA_WIDTH: f32 = 0.72;
/// Share of the Material layout's right column given to the preview.
const PREVIEW_HEIGHT: f32 = 0.42;
/// How far down the Material layout's canvas the shelf starts (decision
/// 0263): the canvas keeps most of the height.
const MATERIAL_SHELF_AT: f32 = 0.8;
/// Share of the viewport column given to the viewport (Coordinates gets the
/// rest) until the window's real size is known; see [`fit_coordinates`].
const VIEWPORT_HEIGHT: f32 = 0.85;

/// The height Coordinates needs to show all its rows, tab bar included, in
/// logical pixels. The standard layout gives it exactly this, so no empty
/// space is left under the last row; and more in a panel so narrow that the
/// fields take two lines or three ([`coordinates_wanted`]).
pub const COORDINATES_HEIGHT: f32 = 64.0;

/// The smallest a panel can be dragged to, in logical pixels: a tab bar
/// and a little room.
pub const MIN_PANEL_SIZE: f32 = 60.0;

/// The standard arrangement from DESIGN.md §5.1, with the right column
/// swapped as the project lead prefers (Attributes on top):
///
/// ```text
/// ┌─────────────────────────────┬──────────────┐
/// │                             │  Attributes  │
/// │          Viewport           │              │
/// │                             ├──────────────┤
/// ├─────────────────────────────┤   Objects    │
/// │         Coordinates         │              │
/// └─────────────────────────────┴──────────────┘
/// ```
///
/// Levels is a tab beside Attributes (decision 0165); Edit layers is a
/// tab beside Objects once a layer is added (decisions 0091 and 0126).
pub fn default_layout() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Viewport]);
    let tree = dock.main_surface_mut();
    let [main_area, right_column] = tree.split_right(
        NodeIndex::root(),
        MAIN_AREA_WIDTH,
        vec![Panel::Attributes, Panel::Levels],
    );
    tree.split_below(right_column, ATTRIBUTES_HEIGHT, vec![Panel::Objects]);
    tree.split_below(main_area, VIEWPORT_HEIGHT, vec![Panel::Coordinates]);
    dock
}

/// The UV Edit layout (decision 0096): the viewport and the UV Editor side
/// by side, Coordinates under them, and the right column as in the
/// standard layout.
///
/// ```text
/// ┌──────────────┬──────────────┬──────────────┐
/// │              │              │  Attributes  │
/// │   Viewport   │  UV Editor   ├──────────────┤
/// │              │              │   Objects    │
/// ├──────────────┴──────────────┤              │
/// │         Coordinates         │              │
/// └─────────────────────────────┴──────────────┘
/// ```
pub fn uv_edit_layout() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Viewport]);
    let tree = dock.main_surface_mut();
    let [main_area, right_column] = tree.split_right(
        NodeIndex::root(),
        MAIN_AREA_WIDTH,
        vec![Panel::Attributes, Panel::UvSettings],
    );
    tree.split_below(right_column, ATTRIBUTES_HEIGHT, vec![Panel::Objects]);
    let [view, _] = tree.split_below(main_area, VIEWPORT_HEIGHT, vec![Panel::Coordinates]);
    tree.split_right(view, 0.5, vec![Panel::UvEditor]);
    dock
}

/// The view panel that carries the modifiers palette ([decision
/// 0176](../../../docs/decisions/0176-modifiers-palette-beside-attributes.md)):
/// the one whose right edge is nearest the Attributes panel, so the
/// palette always sits beside Attributes and never between two views.
/// That is the viewport in the standard layout and the UV Editor in UV
/// Edit, or wherever the person has dragged them. Before the panels have
/// been laid out once, the UV Editor when it is showing.
pub fn modifiers_palette_host(dock: &DockState<Panel>) -> Panel {
    let surface = dock.main_surface();
    // A panel's place, if it is the tab showing in its group (or, with
    // `any_tab`, whichever tab of its group is showing).
    let place = |panel: Panel, any_tab: bool| {
        let (node, tab) = dock.find_main_surface_tab(&panel)?;
        let leaf = surface.leaf(node).ok()?;
        (any_tab || leaf.active == tab).then_some(leaf.rect)
    };
    let Some(uv_editor) = place(Panel::UvEditor, false) else {
        return Panel::Viewport;
    };
    let viewport = place(Panel::Viewport, false);
    // Levels or UV settings may be in front of Attributes: its group is
    // where it is all the same.
    let attributes = place(Panel::Attributes, true);
    match (viewport, attributes) {
        (Some(viewport), Some(attributes))
            if [viewport, uv_editor, attributes]
                .iter()
                .all(|r| r.is_finite()) =>
        {
            let gap = |r: egui::Rect| (attributes.left() - r.right()).abs();
            if gap(viewport) < gap(uv_editor) {
                Panel::Viewport
            } else {
                Panel::UvEditor
            }
        }
        _ => Panel::UvEditor,
    }
}

/// Shows the UV Editor beside the viewport, or puts it away. Returns
/// whether it is shown now.
pub fn toggle_uv_editor(dock: &mut DockState<Panel>) -> bool {
    if let Some(path) = dock.find_tab(&Panel::UvEditor) {
        dock.remove_tab(path);
        return false;
    }
    let beside = dock
        .find_main_surface_tab(&Panel::Viewport)
        .map(|(node, _)| node)
        .unwrap_or(NodeIndex::root());
    dock.main_surface_mut()
        .split_right(beside, 0.5, vec![Panel::UvEditor]);
    true
}

/// The Paint layout (decision 0181, mockup A of the texture painter's
/// plan): the viewport and the UV Editor side by side, the brush bar
/// under them in Coordinates' place (Coordinates a tab behind it,
/// decision 0185), and on the right the brush's settings (the Paint tab,
/// in front of Attributes, decision 0213) over the Paint layers, with
/// Objects beside them.
///
/// ```text
/// ┌──────────────┬──────────────┬──────────────┐
/// │              │              │ Paint (Attr.)│
/// │   Viewport   │  UV Editor   ├──────────────┤
/// │              │              │ Paint layers │
/// ├──────────────┴──────────────┤  (Objects)   │
/// │   Brushes (Coordinates)     │              │
/// └─────────────────────────────┴──────────────┘
/// ```
pub fn paint_layout() -> DockState<Panel> {
    brush_page_layout(Panel::PaintLayers, Panel::Paint, Some(Panel::UvEditor))
}

/// The arrangement the Paint and Sculpt layouts share (decisions 0227 and
/// 0311): on the right, Objects and the `layers` on top (the layers in
/// front), Attributes and the brush's `tab` under them (the tab in
/// front); the view over the shelf (Coordinates a tab behind it), with
/// `beside_view` to the view's right when given.
fn brush_page_layout(layers: Panel, tab: Panel, beside_view: Option<Panel>) -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::Viewport]);
    let tree = dock.main_surface_mut();
    let [main_area, right_column] = tree.split_right(
        NodeIndex::root(),
        MAIN_AREA_WIDTH,
        vec![Panel::Objects, layers],
    );
    if let Node::Leaf(leaf) = &mut tree[right_column] {
        leaf.active = egui_dock::TabIndex(1);
    }
    let [_, under] = tree.split_below(
        right_column,
        PAINT_LAYERS_HEIGHT,
        vec![Panel::Attributes, tab],
    );
    // The brush's tab in front: painting or sculpting is what the layout
    // is for.
    if let Node::Leaf(leaf) = &mut tree[under] {
        leaf.active = egui_dock::TabIndex(1);
    }
    let [view, _] = tree.split_below(
        main_area,
        PAINT_VIEW_HEIGHT,
        vec![Panel::Brushes, Panel::Coordinates],
    );
    if let Some(panel) = beside_view {
        tree.split_right(view, 0.5, vec![panel]);
    }
    dock
}

/// The Material layout (decision 0258):
///
/// ```text
/// ┌─────────────────────────────┬──────────────┐
/// │ Material graph | Viewport   │   Preview    │
/// │                             ├──────────────┤
/// │        (the canvas)         │ Attributes | │
/// │                             │ Objects | …  │
/// └─────────────────────────────┴──────────────┘
/// ```
///
/// The canvas takes the main area, with the viewport a tab behind it;
/// the preview sits beside it, over Attributes (the chosen box's
/// settings), with Objects and Coordinates as tabs beside Attributes.
pub fn material_layout() -> DockState<Panel> {
    let mut dock = DockState::new(vec![Panel::MaterialGraph, Panel::Viewport]);
    let tree = dock.main_surface_mut();
    let [canvas, right_column] = tree.split_right(
        NodeIndex::root(),
        MATERIAL_AREA_WIDTH,
        vec![Panel::MaterialPreview],
    );
    // The shelf under the canvas: your own boxes (decision 0263).
    tree.split_below(canvas, MATERIAL_SHELF_AT, vec![Panel::Brushes]);
    tree.split_below(
        right_column,
        PREVIEW_HEIGHT,
        vec![Panel::Attributes, Panel::Objects, Panel::Coordinates],
    );
    dock
}

/// The Sculpt layout (decision 0304), arranged as the Paint layout
/// (decision 0311, the project lead's request): Edit layers (where the
/// Sculpt layer shows) on top with Objects beside it, the Sculpt tab under
/// them in front of Attributes, and the shelf of brushes under the view,
/// in front of Coordinates. The brush bar floats over the view's top.
///
/// ```text
/// ┌─────────────────────────────┬──────────────┐
/// │                             │ Objects |    │
/// │          Viewport           │ Edit layers  │
/// │                             ├──────────────┤
/// ├─────────────────────────────┤ Attributes | │
/// │ Shelf | Coordinates         │ Sculpt       │
/// └─────────────────────────────┴──────────────┘
/// ```
pub fn sculpt_layout() -> DockState<Panel> {
    brush_page_layout(Panel::EditLayers, Panel::Sculpt, None)
}

/// Uses a saved Sculpt layout if it is complete and has the Sculpt tab
/// and the shelf, otherwise the Sculpt layout. One saved before decision
/// 0311 (the Sculpt tab over Objects and Edit layers) is replaced by the
/// new arrangement once, as old Paint layouts were.
pub fn restore_sculpt_layout(saved: Option<DockState<Panel>>) -> DockState<Panel> {
    match saved {
        Some(mut dock) if no_repeats(&dock) => {
            add_later_panels(&mut dock);
            if is_complete(&dock)
                && !layers_under_attributes(&dock, Panel::EditLayers)
                && dock.find_tab(&Panel::Sculpt).is_some()
                && dock.find_tab(&Panel::Brushes).is_some()
            {
                dock
            } else {
                sculpt_layout()
            }
        }
        _ => sculpt_layout(),
    }
}

/// Uses a saved Material layout if it is complete and has the canvas and
/// the preview, otherwise the Material layout.
pub fn restore_material_layout(saved: Option<DockState<Panel>>) -> DockState<Panel> {
    match saved {
        Some(mut dock) if no_repeats(&dock) => {
            add_later_panels(&mut dock);
            if is_complete(&dock)
                && dock.find_tab(&Panel::MaterialGraph).is_some()
                && dock.find_tab(&Panel::MaterialPreview).is_some()
                // Saved before the shelf joined it (decision 0263).
                && dock.find_tab(&Panel::Brushes).is_some()
            {
                dock
            } else {
                material_layout()
            }
        }
        _ => material_layout(),
    }
}

/// Whether a saved Paint or Sculpt layout still has the arrangement from
/// before decisions 0227 and 0311: its `layers` (the Paint layers or Edit
/// layers) under Attributes in the same column.
fn layers_under_attributes(dock: &DockState<Panel>, layers: Panel) -> bool {
    let (Some(layers), Some(attributes)) =
        (dock.find_tab(&layers), dock.find_tab(&Panel::Attributes))
    else {
        return false;
    };
    layers.surface == attributes.surface
        && layers.node.is_right()
        && attributes.node.is_left()
        && layers.node.parent() == attributes.node.parent()
}

/// Uses a saved Paint layout if it is complete and has the UV Editor and
/// the Paint layers, otherwise the Paint layout. One with the Paint
/// layers still under Attributes (from before decision 0227) is replaced
/// by the new arrangement once. One saved before the
/// Paint tab (decision 0213) gets it beside Attributes, in front.
pub fn restore_paint_layout(saved: Option<DockState<Panel>>) -> DockState<Panel> {
    match saved {
        Some(mut dock) if no_repeats(&dock) => {
            add_later_panels(&mut dock);
            if add_beside_attributes(&mut dock, Panel::Paint)
                && let Some(path) = dock.find_tab(&Panel::Paint)
            {
                let _ = dock.set_active_tab(path);
            }
            if is_complete(&dock)
                && !layers_under_attributes(&dock, Panel::PaintLayers)
                && dock.find_tab(&Panel::UvEditor).is_some()
                && dock.find_tab(&Panel::PaintLayers).is_some()
                && dock.find_tab(&Panel::Brushes).is_some()
            {
                dock
            } else {
                paint_layout()
            }
        }
        _ => paint_layout(),
    }
}

/// Uses a saved UV Edit layout if it is complete and has the UV Editor,
/// otherwise the standard UV Edit layout.
pub fn restore_uv_layout(saved: Option<DockState<Panel>>) -> DockState<Panel> {
    match saved {
        Some(mut dock) if no_repeats(&dock) => {
            add_later_panels(&mut dock);
            if is_complete(&dock) && dock.find_tab(&Panel::UvEditor).is_some() {
                dock
            } else {
                uv_edit_layout()
            }
        }
        _ => uv_edit_layout(),
    }
}

/// Adds the panels a saved layout from an earlier version doesn't have
/// ([`Panel::ADDED_LATER`]) as tabs beside Objects (or beside the first
/// panel found), leaving the tab that was showing in front. Returns
/// whether any was added.
pub fn add_later_panels(dock: &mut DockState<Panel>) -> bool {
    let mut added = false;
    for panel in Panel::ADDED_LATER {
        if dock.find_tab(&panel).is_some() {
            continue;
        }
        let beside = dock
            .find_tab(&Panel::Objects)
            .or_else(|| dock.find_tab_from(|p| *p != Panel::Viewport))
            .or_else(|| dock.find_tab(&Panel::Viewport));
        let Some(beside) = beside else {
            continue;
        };
        if let Ok(leaf) = dock.leaf_mut(beside.node_path()) {
            let showing = leaf.active;
            leaf.append_tab(panel);
            leaf.active = showing;
            added = true;
        }
    }
    added
}

/// Brings `panel`'s tab to the front of its group, adding it beside
/// Objects first if the layout doesn't have it (Edit layers, decision
/// 0126).
pub fn show_tab(dock: &mut DockState<Panel>, panel: Panel) {
    if dock.find_tab(&panel).is_none() {
        add_beside_objects(dock, panel);
    }
    if let Some(path) = dock.find_tab(&panel) {
        let _ = dock.set_active_tab(path);
    }
}

/// Adds `panel` as a tab beside Objects (or the first panel found),
/// leaving the tab that was showing in front. Returns whether it was
/// added.
pub fn add_beside_objects(dock: &mut DockState<Panel>, panel: Panel) -> bool {
    if dock.find_tab(&panel).is_some() {
        return false;
    }
    let beside = dock
        .find_tab(&Panel::Objects)
        .or_else(|| dock.find_tab_from(|p| *p != Panel::Viewport))
        .or_else(|| dock.find_tab(&Panel::Viewport));
    let Some(beside) = beside else {
        return false;
    };
    match dock.leaf_mut(beside.node_path()) {
        Ok(leaf) => {
            let showing = leaf.active;
            leaf.append_tab(panel);
            leaf.active = showing;
            true
        }
        Err(_) => false,
    }
}

/// Adds `panel` as a tab beside Attributes (or beside Objects, or the
/// first panel found), leaving the tab that was showing in front. Returns
/// whether it was added (decision 0165: the Levels panel).
pub fn add_beside_attributes(dock: &mut DockState<Panel>, panel: Panel) -> bool {
    if dock.find_tab(&panel).is_some() {
        return false;
    }
    let Some(beside) = dock.find_tab(&Panel::Attributes) else {
        return add_beside_objects(dock, panel);
    };
    match dock.leaf_mut(beside.node_path()) {
        Ok(leaf) => {
            let showing = leaf.active;
            leaf.append_tab(panel);
            leaf.active = showing;
            true
        }
        Err(_) => false,
    }
}

/// Brings `panel`'s tab to the front, adding it beside Coordinates first
/// (or beside Objects, when there is no Coordinates) if the layout doesn't
/// have it: the Scripts panel (decision 0301).
pub fn show_beside_coordinates(dock: &mut DockState<Panel>, panel: Panel) {
    if dock.find_tab(&panel).is_none() {
        let added = dock.find_tab(&Panel::Coordinates).is_some_and(|beside| {
            match dock.leaf_mut(beside.node_path()) {
                Ok(leaf) => {
                    leaf.append_tab(panel);
                    true
                }
                Err(_) => false,
            }
        });
        if !added {
            add_beside_objects(dock, panel);
        }
    }
    if let Some(path) = dock.find_tab(&panel) {
        let _ = dock.set_active_tab(path);
    }
    if panel == Panel::Scripts {
        make_room_for_scripts(dock);
    }
}

/// Brings the Levels panel to the front, adding it beside Attributes
/// first if the layout doesn't have it (decision 0165).
pub fn show_levels(dock: &mut DockState<Panel>) {
    add_beside_attributes(dock, Panel::Levels);
    if let Some(path) = dock.find_tab(&Panel::Levels) {
        let _ = dock.set_active_tab(path);
    }
}

/// Hides the viewport's tab, because the viewport's own menu line takes
/// its place, as in the approved mockup; while `painting`, the UV
/// Editor's too, which then writes its name in itself (decision 0225).
/// Run every frame, so it also applies to saved layouts. If the user has
/// stacked another panel with either, that group keeps its tabs, so no
/// panel is ever hidden.
pub fn hide_viewport_tab(dock: &mut DockState<Panel>, painting: bool) {
    for (_, leaf) in dock.iter_leaves_mut() {
        leaf.tab_bar_hidden =
            leaf.tabs == [Panel::Viewport] || (painting && leaf.tabs == [Panel::UvEditor]);
    }
}

/// Gives Coordinates exactly [`COORDINATES_HEIGHT`] when it sits directly
/// below another panel, as in the standard layout.
///
/// Splits are stored as shares of the space, so the right share depends on
/// the window's height; it is set once the panels have been drawn and their
/// sizes are known. Returns `true` if the split was adjusted, `false` if
/// Coordinates is elsewhere (the user's own arrangement is left alone) or
/// the sizes are not known yet.
pub fn fit_coordinates(dock: &mut DockState<Panel>) -> bool {
    let Some(split) = coordinates_split_mut(dock) else {
        return false;
    };
    let (height, wanted) = (split.rect.height(), wanted_in(split));
    if !height.is_finite() || height < wanted + MIN_PANEL_SIZE {
        return false;
    }
    split.fraction = 1.0 - wanted / height;
    true
}

/// The height Coordinates needs under another panel for all its lines; what
/// it needs for one when it isn't there or the sizes aren't known.
pub fn coordinates_wanted(dock: &mut DockState<Panel>) -> f32 {
    coordinates_split_mut(dock).map_or(COORDINATES_HEIGHT, |split| wanted_in(split))
}

fn wanted_in(split: &egui_dock::SplitNode) -> f32 {
    let width = split.rect.width() - crate::theme::panel_margin().sum().x;
    match width.is_finite() && width > 0.0 {
        true => COORDINATES_HEIGHT + crate::coordinates::more_height(width),
        false => COORDINATES_HEIGHT,
    }
}

/// How tall Coordinates is now, when it sits directly below another
/// panel and the sizes are known.
pub fn coordinates_height(dock: &mut DockState<Panel>) -> Option<f32> {
    let split = coordinates_split_mut(dock)?;
    let height = split.rect.height();
    let now = height * (1.0 - split.fraction);
    (height.is_finite() && now > 0.0).then_some(now)
}

/// The split that holds Coordinates under another panel, as in the
/// standard layout; `None` when it's elsewhere.
fn coordinates_split_mut(dock: &mut DockState<Panel>) -> Option<&mut egui_dock::SplitNode> {
    let path = dock.find_tab(&Panel::Coordinates)?;
    // Sharing its place with another panel (the brush bar in the Paint
    // layout, Attributes in the Material layout), it isn't the slim band:
    // leave its height alone.
    if dock
        .leaf(path.node_path())
        .is_ok_and(|leaf| leaf.tabs.len() > 1)
    {
        return None;
    }
    split_above_mut(dock, path.node_path())
}

/// The split that holds `node` under another panel; `None` when it's
/// elsewhere.
fn split_above_mut(
    dock: &mut DockState<Panel>,
    node: egui_dock::NodePath,
) -> Option<&mut egui_dock::SplitNode> {
    if node.surface != SurfaceIndex::main() || !node.node.is_right() {
        return None;
    }
    let parent = node.node.parent()?;
    let Node::Vertical(split) = &mut dock.main_surface_mut()[parent] else {
        return None;
    };
    Some(split)
}

/// How the panels lie in a window too small for them side by side (decision
/// 0370).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fold {
    /// They have room: as the person has them.
    #[default]
    No,
    /// The view, and all other panels in one place beside it. With `both`,
    /// the 3D view and the UV Editor still stand side by side.
    Side {
        /// Whether there is room for two views.
        both: bool,
    },
    /// One place for them all, the view too.
    One,
}

impl Fold {
    /// What a window of `size` points has room for. (An ordinary window at
    /// 100% always has room: it can't be made smaller than 960 x 600.)
    pub fn for_window(size: egui::Vec2) -> Self {
        /// Under this width a view and the panels beside it are both too
        /// narrow to use.
        const ONE: f32 = 620.0;
        const WIDE: f32 = 880.0;
        const TALL: f32 = 540.0;
        if size.x < ONE {
            Self::One
        } else if size.x < WIDE || size.y < TALL {
            Self::Side {
                both: size.x >= WIDE,
            }
        } else {
            Self::No
        }
    }
}

/// How wide the panels beside the view are in a window `width` wide.
fn side_width(width: f32) -> f32 {
    (width * 0.4).clamp(250.0, 290.0)
}

/// `dock` with its panels folded together as `how` says, in a window `width`
/// wide. In front are the view, and the panel in front of Attributes' group:
/// the brush's in the Paint and Sculpt layouts.
pub fn folded(dock: &DockState<Panel>, how: Fold, width: f32) -> DockState<Panel> {
    let is_view = |panel: &Panel| {
        matches!(
            panel,
            Panel::Viewport | Panel::UvEditor | Panel::MaterialGraph
        )
    };
    let mut groups: Vec<(&[Panel], Option<Panel>)> = dock
        .iter_leaves()
        .map(|(_, leaf)| (leaf.tabs(), leaf.tabs().get(leaf.active.0).copied()))
        .collect();
    // The view's group first, then Attributes', and last what lies along the
    // bottom.
    groups.sort_by_key(|(tabs, _)| {
        let has = |panels: &[Panel]| tabs.iter().any(|t| panels.contains(t));
        match () {
            () if tabs.iter().any(is_view) => 0,
            () if has(&[Panel::Attributes]) => 1,
            () if has(&[Panel::Coordinates, Panel::Brushes, Panel::Scripts]) => 3,
            () => 2,
        }
    });
    let mut views = Vec::new();
    let mut rest = Vec::new();
    for panel in groups.iter().flat_map(|(tabs, _)| tabs.iter()) {
        match is_view(panel) {
            true => views.push(*panel),
            false => rest.push(*panel),
        }
    }
    // The 3D view before the UV Editor beside it.
    let view = groups
        .iter()
        .filter_map(|(_, front)| *front)
        .filter(is_view)
        .min_by_key(|panel| *panel == Panel::UvEditor);
    let side = groups
        .iter()
        .filter(|(tabs, _)| tabs.contains(&Panel::Attributes))
        .find_map(|(_, front)| front.filter(|panel| !is_view(panel)));
    let small = match how {
        _ if views.is_empty() || rest.is_empty() => {
            DockState::new(views.into_iter().chain(rest).collect())
        }
        Fold::One | Fold::No => {
            let all = views.into_iter().chain(rest).collect();
            return with_front(DockState::new(all), view);
        }
        Fold::Side { both } => {
            let beside = both && views.len() == 2 && views.contains(&Panel::UvEditor);
            if beside {
                views.retain(|panel| *panel != Panel::UvEditor);
            }
            let mut small = DockState::new(views);
            let tree = small.main_surface_mut();
            let share = 1.0 - side_width(width) / width.max(1.0);
            let [main, _] = tree.split_right(NodeIndex::root(), share, rest);
            if beside {
                tree.split_right(main, 0.5, vec![Panel::UvEditor]);
            }
            small
        }
    };
    with_front(small, view.into_iter().chain(side))
}

/// `dock` with the panels `front` in front of their groups: the last one, of
/// two in one group.
pub fn with_front(
    mut dock: DockState<Panel>,
    front: impl IntoIterator<Item = Panel>,
) -> DockState<Panel> {
    for panel in front {
        if let Some(path) = dock.find_tab(&panel) {
            let _ = dock.set_active_tab(path);
        }
    }
    dock
}

/// Gives the panels beside the view their width again, in a window that is
/// `width` wide now.
pub fn fit_side(small: &mut DockState<Panel>, width: f32) {
    if let Node::Horizontal(split) = &mut small.main_surface_mut()[NodeIndex::root()] {
        split.fraction = 1.0 - side_width(width) / width.max(1.0);
    }
}

/// Carries over to the arrangement `kept` what was done while its panels
/// were folded together in `small`: which are in front, and which were shown
/// or put away. Returns the panels shown if there was any of that.
pub fn carry_over(kept: &mut DockState<Panel>, small: &DockState<Panel>) -> Option<Vec<Panel>> {
    let mut put_away = false;
    let mut shown = Vec::new();
    let there: Vec<Panel> = small.iter_all_tabs().map(|(_, panel)| *panel).collect();
    let gone: Vec<Panel> = (kept.iter_all_tabs())
        .map(|(_, panel)| *panel)
        .filter(|panel| !there.contains(panel))
        .collect();
    for panel in gone {
        if let Some(path) = kept.find_tab(&panel) {
            kept.remove_tab(path);
            put_away = true;
        }
    }
    for panel in there {
        if kept.find_tab(&panel).is_some() {
            continue;
        }
        match panel {
            Panel::UvEditor => {
                toggle_uv_editor(kept);
            }
            Panel::Levels => {
                add_beside_attributes(kept, panel);
            }
            Panel::Scripts => show_beside_coordinates(kept, panel),
            _ => {
                add_beside_objects(kept, panel);
            }
        }
        shown.push(panel);
    }
    for (_, leaf) in small.iter_leaves() {
        if let Some(panel) = leaf.tabs().get(leaf.active.0)
            && let Some(path) = kept.find_tab(panel)
        {
            let _ = kept.set_active_tab(path);
        }
    }
    (put_away || !shown.is_empty()).then_some(shown)
}

/// The panels in front of their groups.
pub fn in_front(dock: &DockState<Panel>) -> Vec<Panel> {
    dock.iter_leaves()
        .filter_map(|(_, leaf)| leaf.tabs().get(leaf.active.0).copied())
        .collect()
}

/// How tall the band holding the Scripts panel is made when it's shown
/// (decision 0303): room for the editor, the output and the console line.
pub const SCRIPTS_HEIGHT: f32 = 320.0;

/// Makes the band holding the Scripts panel at least [`SCRIPTS_HEIGHT`]
/// tall (at most under half the column), when it sits under another
/// panel and the sizes are known: beside Coordinates, the band is
/// otherwise only Coordinates' slim height. A band already taller is
/// left alone.
pub fn make_room_for_scripts(dock: &mut DockState<Panel>) {
    let Some(path) = dock.find_tab(&Panel::Scripts) else {
        return;
    };
    let Some(split) = split_above_mut(dock, path.node_path()) else {
        return;
    };
    let height = split.rect.height();
    if !height.is_finite() || height <= 0.0 {
        return;
    }
    let wanted = SCRIPTS_HEIGHT.min(height * 0.45);
    if height * (1.0 - split.fraction) < wanted {
        split.fraction = 1.0 - wanted / height;
    }
}

/// True if no panel appears twice.
fn no_repeats(dock: &DockState<Panel>) -> bool {
    let mut seen = Vec::new();
    dock.iter_all_tabs().all(|(_, panel)| {
        let new = !seen.contains(panel);
        seen.push(*panel);
        new
    })
}

/// True if every panel always in a layout appears exactly once, and no
/// panel appears twice (an optional one may be left out).
///
/// A saved layout could be damaged or come from a version with different
/// panels; such layouts are replaced by the default.
pub fn is_complete(dock: &DockState<Panel>) -> bool {
    let mut seen = Vec::new();
    for (_, panel) in dock.iter_all_tabs() {
        if seen.contains(panel) {
            return false;
        }
        seen.push(*panel);
    }
    Panel::ALL.iter().all(|p| seen.contains(p))
}

/// Uses a saved layout if it is complete, otherwise the default.
/// Returns a note for the status bar when the saved layout was not usable.
pub fn restore_or_default(saved: Option<DockState<Panel>>) -> (DockState<Panel>, Option<String>) {
    match saved {
        None => (default_layout(), None),
        Some(mut dock) if no_repeats(&dock) => {
            add_later_panels(&mut dock);
            if is_complete(&dock) {
                (dock, None)
            } else {
                (
                    default_layout(),
                    Some(
                        tr("The saved panel layout was incomplete, so the standard layout is used.")
                            .into(),
                    ),
                )
            }
        }
        Some(_) => (
            default_layout(),
            Some(
                tr("The saved panel layout was incomplete, so the standard layout is used.").into(),
            ),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Which panels share a leaf (tab group).
    fn leaves(dock: &DockState<Panel>) -> Vec<Vec<Panel>> {
        dock.main_surface()
            .iter()
            .filter_map(|node| node.tabs().map(|tabs| tabs.to_vec()))
            .collect()
    }

    #[test]
    fn default_layout_has_every_panel_once() {
        assert!(is_complete(&default_layout()));
    }

    #[test]
    fn default_layout_gives_each_panel_its_own_area() {
        let mut groups = leaves(&default_layout());
        groups.sort_by_key(|g| g.first().map(|p| p.title()));
        assert_eq!(
            groups,
            vec![
                vec![Panel::Attributes, Panel::Levels],
                vec![Panel::Coordinates],
                vec![Panel::Objects],
                vec![Panel::Viewport],
            ]
        );
    }

    /// The split above Coordinates in the standard layout.
    fn coordinates_split(dock: &mut DockState<Panel>) -> &mut egui_dock::SplitNode {
        let node = dock.find_tab(&Panel::Coordinates).unwrap().node_path().node;
        match &mut dock.main_surface_mut()[node.parent().unwrap()] {
            Node::Vertical(split) => split,
            _ => panic!("Coordinates should sit below the viewport"),
        }
    }

    #[test]
    fn coordinates_get_exactly_their_height_once_sizes_are_known() {
        let mut dock = default_layout();
        // Before the first frame, sizes are unknown: nothing changes.
        assert!(!fit_coordinates(&mut dock));
        coordinates_split(&mut dock).rect =
            egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1000.0, 800.0));
        assert!(fit_coordinates(&mut dock));
        let fraction = coordinates_split(&mut dock).fraction;
        assert!((800.0 * (1.0 - fraction) - COORDINATES_HEIGHT).abs() < 0.01);
    }

    #[test]
    fn folded_together_every_panel_is_there_once_and_the_view_in_front() {
        for (dock, front) in [
            (default_layout(), Panel::Attributes),
            (uv_edit_layout(), Panel::Attributes),
            (paint_layout(), Panel::Paint),
            (sculpt_layout(), Panel::Sculpt),
            (material_layout(), Panel::Attributes),
        ] {
            let count = dock.iter_all_tabs().count();
            let view = match dock.find_tab(&Panel::MaterialGraph) {
                Some(_) => Panel::MaterialGraph,
                None => Panel::Viewport,
            };
            for how in [
                Fold::Side { both: false },
                Fold::Side { both: true },
                Fold::One,
            ] {
                let small = folded(&dock, how, 683.0);
                assert!(no_repeats(&small), "{how:?}");
                assert_eq!(small.iter_all_tabs().count(), count, "{how:?}");
                let shown = in_front(&small);
                assert!(shown.contains(&view), "{how:?}: {shown:?}");
                match how {
                    Fold::One => assert_eq!(shown.len(), 1),
                    _ => assert!(shown.contains(&front), "{how:?}: {shown:?}"),
                }
                // Folded and laid out again, nothing has changed.
                let mut kept = dock.clone();
                assert_eq!(carry_over(&mut kept, &small), None);
                let panels = |dock: &DockState<Panel>| -> Vec<Vec<Panel>> { leaves(dock) };
                assert_eq!(panels(&kept), panels(&dock));
            }
        }
    }

    #[test]
    fn two_views_stay_side_by_side_where_there_is_room_for_two() {
        let small = folded(&paint_layout(), Fold::Side { both: true }, 911.0);
        assert!(in_front(&small).contains(&Panel::UvEditor));
        assert_eq!(small.iter_leaves().count(), 3);
        let small = folded(&paint_layout(), Fold::Side { both: false }, 683.0);
        assert_eq!(small.iter_leaves().count(), 2);
    }

    #[test]
    fn an_arrangement_of_any_kind_can_be_folded() {
        // Only the view, only panels, and everything in one group.
        for dock in [
            DockState::new(vec![Panel::Viewport]),
            DockState::new(vec![Panel::Objects, Panel::Attributes]),
            DockState::new(vec![Panel::Objects, Panel::Viewport, Panel::Attributes]),
        ] {
            for how in [Fold::Side { both: true }, Fold::One] {
                let mut small = folded(&dock, how, 700.0);
                assert_eq!(small.iter_all_tabs().count(), dock.iter_all_tabs().count());
                fit_side(&mut small, 640.0);
                assert_eq!(carry_over(&mut dock.clone(), &small), None);
            }
        }
    }

    #[test]
    fn coordinates_get_a_line_more_in_a_narrow_window() {
        let mut dock = default_layout();
        let place = |dock: &mut DockState<Panel>, width: f32| {
            coordinates_split(dock).rect =
                egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width, 500.0));
            assert!(fit_coordinates(dock));
            coordinates_height(dock).unwrap()
        };
        assert!((place(&mut dock, 1000.0) - COORDINATES_HEIGHT).abs() < 0.01);
        let two = place(&mut dock, 680.0);
        assert!(two > COORDINATES_HEIGHT + 20.0 && two < 100.0, "{two}");
        assert!(place(&mut dock, 400.0) > two);
    }

    #[test]
    fn a_tiny_window_keeps_the_viewport_usable() {
        let mut dock = default_layout();
        coordinates_split(&mut dock).rect = egui::Rect::from_min_size(
            egui::pos2(0.0, 0.0),
            egui::vec2(1000.0, COORDINATES_HEIGHT + MIN_PANEL_SIZE - 1.0),
        );
        assert!(!fit_coordinates(&mut dock));
    }

    /// Gives the leaf holding `panel` the place `rect`, as a frame would.
    fn place(dock: &mut DockState<Panel>, panel: Panel, rect: egui::Rect) {
        let (node, _) = dock.find_main_surface_tab(&panel).unwrap();
        if let Node::Leaf(leaf) = &mut dock.main_surface_mut()[node] {
            leaf.rect = rect;
        }
    }

    fn columns(left: f32, right: f32) -> egui::Rect {
        egui::Rect::from_min_max(egui::pos2(left, 0.0), egui::pos2(right, 600.0))
    }

    #[test]
    fn the_modifiers_palette_sits_beside_attributes() {
        // Standard: no UV Editor, so the viewport carries it.
        assert_eq!(modifiers_palette_host(&default_layout()), Panel::Viewport);
        // UV Edit, before the first frame: the UV Editor, which is the view
        // beside Attributes there.
        let mut dock = uv_edit_layout();
        assert_eq!(modifiers_palette_host(&dock), Panel::UvEditor);
        // Laid out: viewport, UV Editor, then Attributes.
        place(&mut dock, Panel::Viewport, columns(0.0, 400.0));
        place(&mut dock, Panel::UvEditor, columns(400.0, 800.0));
        place(&mut dock, Panel::Attributes, columns(800.0, 1000.0));
        assert_eq!(modifiers_palette_host(&dock), Panel::UvEditor);
        // The person dragged the UV Editor to the left of the viewport: the
        // viewport is now beside Attributes and carries it.
        place(&mut dock, Panel::UvEditor, columns(0.0, 400.0));
        place(&mut dock, Panel::Viewport, columns(400.0, 800.0));
        assert_eq!(modifiers_palette_host(&dock), Panel::Viewport);
    }

    #[test]
    fn a_hidden_uv_editor_leaves_the_palette_on_the_viewport() {
        // The UV Editor as a tab behind the viewport: not showing.
        let mut dock = DockState::new(vec![Panel::Viewport, Panel::UvEditor]);
        assert_eq!(modifiers_palette_host(&dock), Panel::Viewport);
        // In front instead: the viewport is hidden, so the UV Editor
        // carries the palette.
        let (node, tab) = dock.find_main_surface_tab(&Panel::UvEditor).unwrap();
        if let Node::Leaf(leaf) = &mut dock.main_surface_mut()[node] {
            leaf.active = tab;
        }
        assert_eq!(modifiers_palette_host(&dock), Panel::UvEditor);
    }

    #[test]
    fn coordinates_moved_elsewhere_are_left_alone() {
        // The user stacked every panel as tabs in one group.
        let mut dock = DockState::new(Panel::ALL.to_vec());
        assert!(!fit_coordinates(&mut dock));
    }

    fn hidden_tabs(dock: &DockState<Panel>) -> Vec<Vec<Panel>> {
        dock.iter_leaves()
            .filter(|(_, leaf)| leaf.tab_bar_hidden)
            .map(|(_, leaf)| leaf.tabs.clone())
            .collect()
    }

    #[test]
    fn only_the_viewport_loses_its_tab() {
        let mut dock = default_layout();
        hide_viewport_tab(&mut dock, false);
        assert_eq!(hidden_tabs(&dock), vec![vec![Panel::Viewport]]);
    }

    #[test]
    fn a_viewport_sharing_its_group_keeps_its_tabs() {
        let mut dock = DockState::new(vec![Panel::Viewport, Panel::Objects]);
        hide_viewport_tab(&mut dock, false);
        assert!(hidden_tabs(&dock).is_empty());
    }

    #[test]
    fn default_layout_has_no_floating_windows() {
        assert_eq!(default_layout().iter_surfaces().count(), 1);
    }

    #[test]
    fn missing_panel_is_incomplete() {
        let dock = DockState::new(vec![Panel::Viewport, Panel::Objects]);
        assert!(!is_complete(&dock));
    }

    #[test]
    fn duplicate_panel_is_incomplete() {
        let mut dock = default_layout();
        dock.main_surface_mut()
            .split_right(NodeIndex::root(), 0.5, vec![Panel::Objects]);
        assert!(!is_complete(&dock));
    }

    #[test]
    fn restore_keeps_a_complete_saved_layout() {
        // A user's own arrangement: two groups instead of four, but every
        // panel still present exactly once.
        let mut saved = DockState::new(vec![Panel::Viewport, Panel::Coordinates]);
        saved.main_surface_mut().split_left(
            NodeIndex::root(),
            0.3,
            vec![Panel::Objects, Panel::Attributes, Panel::EditLayers],
        );
        let (dock, note) = restore_or_default(Some(saved));
        assert!(note.is_none());
        assert_eq!(leaves(&dock).len(), 2);
    }

    #[test]
    fn edit_layers_stays_out_until_shown_then_sits_beside_objects() {
        // Decision 0126: no Edit layers tab in the standard layout.
        let mut dock = default_layout();
        assert!(dock.find_tab(&Panel::EditLayers).is_none());
        show_tab(&mut dock, Panel::EditLayers);
        assert!(is_complete(&dock));
        let (_, leaf) = dock
            .iter_leaves()
            .find(|(_, l)| l.tabs.contains(&Panel::Objects))
            .unwrap();
        assert_eq!(leaf.tabs, vec![Panel::Objects, Panel::EditLayers]);
        // A saved layout that has it keeps it.
        let (restored, note) = restore_or_default(Some(dock.clone()));
        assert!(note.is_none());
        assert!(restored.find_tab(&Panel::EditLayers).is_some());
    }

    #[test]
    fn a_layout_saved_without_edit_layers_is_used_as_it_is() {
        // The standard layout as saved by an earlier version.
        let mut saved = DockState::new(vec![Panel::Viewport]);
        let tree = saved.main_surface_mut();
        let [main_area, right] = tree.split_right(NodeIndex::root(), 0.75, vec![Panel::Attributes]);
        tree.split_below(right, 0.6, vec![Panel::Objects]);
        tree.split_below(main_area, 0.85, vec![Panel::Coordinates]);
        let (dock, note) = restore_or_default(Some(saved));
        assert!(note.is_none());
        assert!(is_complete(&dock));
        let (_, leaf) = dock
            .iter_leaves()
            .find(|(_, l)| l.tabs.contains(&Panel::Objects))
            .unwrap();
        assert_eq!(leaf.tabs, vec![Panel::Objects]);
    }

    #[test]
    fn show_tab_brings_a_panel_to_the_front() {
        let mut dock = default_layout();
        show_tab(&mut dock, Panel::EditLayers);
        let (_, leaf) = dock
            .iter_leaves()
            .find(|(_, l)| l.tabs.contains(&Panel::EditLayers))
            .unwrap();
        assert_eq!(leaf.tabs[leaf.active.0], Panel::EditLayers);
    }

    #[test]
    fn restore_replaces_a_broken_layout_with_a_note() {
        let broken = DockState::new(vec![Panel::Objects]);
        let (dock, note) = restore_or_default(Some(broken));
        assert!(is_complete(&dock));
        assert!(note.is_some_and(|n| n.contains("standard layout")));
    }

    #[test]
    fn restore_without_a_saved_layout_is_silent() {
        let (dock, note) = restore_or_default(None);
        assert!(is_complete(&dock));
        assert!(note.is_none());
    }

    #[test]
    fn layout_survives_saving_and_loading() {
        // eframe stores the layout as RON text between sessions.
        let original = default_layout();
        let text = ron::to_string(&original).unwrap();
        let loaded: DockState<Panel> = ron::from_str(&text).unwrap();
        assert!(is_complete(&loaded));
        assert_eq!(leaves(&loaded), leaves(&original));
    }

    #[test]
    fn damaged_saved_text_does_not_load() {
        assert!(ron::from_str::<DockState<Panel>>("(surfaces: [garbage").is_err());
    }

    /// The tabs of `panel`'s group, and the one in front.
    fn group_of(dock: &DockState<Panel>, panel: Panel) -> (Vec<Panel>, Panel) {
        let path = dock.find_tab(&panel).unwrap();
        let leaf = dock.leaf(path.node_path()).unwrap();
        (leaf.tabs.clone(), leaf.tabs[leaf.active.0])
    }

    #[test]
    fn the_paint_layout_has_the_paint_tab_in_front_of_attributes() {
        let dock = paint_layout();
        let (tabs, front) = group_of(&dock, Panel::Paint);
        assert_eq!(tabs, vec![Panel::Attributes, Panel::Paint]);
        assert_eq!(front, Panel::Paint);
        assert!(no_repeats(&dock) && is_complete(&dock));
    }

    #[test]
    fn an_older_saved_paint_layout_gets_the_paint_tab_in_front() {
        // The Paint layout as saved before decision 0213.
        let mut old = paint_layout();
        let path = old.find_tab(&Panel::Paint).unwrap();
        old.remove_tab(path);
        assert!(old.find_tab(&Panel::Paint).is_none());
        let text = ron::to_string(&old).unwrap();
        let saved: DockState<Panel> = ron::from_str(&text).unwrap();
        let restored = restore_paint_layout(Some(saved));
        let (tabs, front) = group_of(&restored, Panel::Paint);
        assert!(tabs.contains(&Panel::Attributes));
        assert_eq!(front, Panel::Paint);
        // A layout that has it is left as it is, its front tab too.
        let mut chosen = paint_layout();
        let attributes = chosen.find_tab(&Panel::Attributes).unwrap();
        let _ = chosen.set_active_tab(attributes);
        let restored = restore_paint_layout(Some(chosen));
        assert_eq!(group_of(&restored, Panel::Paint).1, Panel::Attributes);
    }

    #[test]
    fn the_material_layout_has_the_canvas_in_front_and_every_panel() {
        let dock = material_layout();
        assert!(is_complete(&dock));
        let (group, front) = group_of(&dock, Panel::MaterialGraph);
        assert_eq!(front, Panel::MaterialGraph);
        assert!(group.contains(&Panel::Viewport), "the viewport behind it");
        let (_, front) = group_of(&dock, Panel::Attributes);
        assert_eq!(front, Panel::Attributes, "the box's settings in front");
        assert!(dock.find_tab(&Panel::MaterialPreview).is_some());
        // Coordinates shares its place, so it isn't squeezed to a band.
        let mut dock = dock;
        assert!(coordinates_split_mut(&mut dock).is_none());
    }

    #[test]
    fn a_saved_material_layout_is_kept_or_replaced() {
        let mut saved = material_layout();
        let path = saved.find_tab(&Panel::MaterialPreview).unwrap();
        saved.remove_tab(path);
        let restored = restore_material_layout(Some(saved));
        assert!(restored.find_tab(&Panel::MaterialPreview).is_some());
        let text = ron::to_string(&material_layout()).unwrap();
        let back: DockState<Panel> = ron::from_str(&text).unwrap();
        let kept = restore_material_layout(Some(back));
        assert!(kept.find_tab(&Panel::MaterialGraph).is_some());
        assert!(
            restore_material_layout(None)
                .find_tab(&Panel::MaterialGraph)
                .is_some()
        );
    }

    /// The Sculpt layout as saved before decision 0311: the Sculpt tab in
    /// front of Attributes, over Objects and Edit layers.
    fn sculpt_layout_before_0311() -> DockState<Panel> {
        let mut dock = DockState::new(vec![Panel::Viewport]);
        let tree = dock.main_surface_mut();
        let [main_area, right_column] = tree.split_right(
            NodeIndex::root(),
            MAIN_AREA_WIDTH,
            vec![Panel::Sculpt, Panel::Attributes],
        );
        tree.split_below(
            right_column,
            ATTRIBUTES_HEIGHT,
            vec![Panel::Objects, Panel::EditLayers],
        );
        tree.split_below(
            main_area,
            PAINT_VIEW_HEIGHT,
            vec![Panel::Brushes, Panel::Coordinates],
        );
        dock
    }

    #[test]
    fn the_sculpt_layout_is_arranged_as_the_paint_layout() {
        let dock = sculpt_layout();
        assert!(no_repeats(&dock) && is_complete(&dock));
        let (tabs, front) = group_of(&dock, Panel::EditLayers);
        assert_eq!(tabs, vec![Panel::Objects, Panel::EditLayers]);
        assert_eq!(front, Panel::EditLayers);
        let (tabs, front) = group_of(&dock, Panel::Sculpt);
        assert_eq!(tabs, vec![Panel::Attributes, Panel::Sculpt]);
        assert_eq!(front, Panel::Sculpt);
        let (tabs, front) = group_of(&dock, Panel::Brushes);
        assert_eq!(tabs, vec![Panel::Brushes, Panel::Coordinates]);
        assert_eq!(front, Panel::Brushes);
        // No UV Editor beside the view.
        assert!(dock.find_tab(&Panel::UvEditor).is_none());
        // The same places as the Paint layout's.
        let paint = paint_layout();
        let place = |d: &DockState<Panel>, p: Panel| d.find_tab(&p).unwrap().node_path();
        assert_eq!(
            place(&dock, Panel::Sculpt),
            place(&paint, Panel::Paint),
            "the brush's tab where the Paint tab is"
        );
        assert_eq!(
            place(&dock, Panel::EditLayers),
            place(&paint, Panel::PaintLayers)
        );
    }

    #[test]
    fn a_sculpt_layout_saved_before_0311_opens_in_the_new_arrangement() {
        let text = ron::to_string(&sculpt_layout_before_0311()).unwrap();
        let saved: DockState<Panel> = ron::from_str(&text).unwrap();
        let restored = restore_sculpt_layout(Some(saved));
        assert_eq!(
            group_of(&restored, Panel::Sculpt),
            (vec![Panel::Attributes, Panel::Sculpt], Panel::Sculpt)
        );
        assert_eq!(group_of(&restored, Panel::EditLayers).1, Panel::EditLayers);
    }

    #[test]
    fn a_saved_sculpt_layout_in_the_new_arrangement_is_kept() {
        // Attributes brought to the front, and saved: kept as it is.
        let mut chosen = sculpt_layout();
        let attributes = chosen.find_tab(&Panel::Attributes).unwrap();
        let _ = chosen.set_active_tab(attributes);
        let text = ron::to_string(&chosen).unwrap();
        let restored = restore_sculpt_layout(Some(ron::from_str(&text).unwrap()));
        assert_eq!(group_of(&restored, Panel::Sculpt).1, Panel::Attributes);
        // Broken or missing: the Sculpt layout.
        let mut broken = sculpt_layout();
        let path = broken.find_tab(&Panel::Sculpt).unwrap();
        broken.remove_tab(path);
        let restored = restore_sculpt_layout(Some(broken));
        assert_eq!(group_of(&restored, Panel::Sculpt).1, Panel::Sculpt);
        assert!(
            restore_sculpt_layout(None)
                .find_tab(&Panel::Sculpt)
                .is_some()
        );
    }

    #[test]
    fn the_paint_panel_survives_saving() {
        let text = ron::to_string(&Panel::Paint).unwrap();
        assert_eq!(ron::from_str::<Panel>(&text).unwrap(), Panel::Paint);
    }
}
