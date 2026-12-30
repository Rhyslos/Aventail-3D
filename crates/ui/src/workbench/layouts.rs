//! The window's layouts: the standard one, the UV Edit one, the Paint
//! one and the Material one, the switch between them on the right of the
//! menu bar (beside the project's name: the layout buttons of
//! `layout_buttons.rs`, or the small text tabs drawn here), and keeping the docked panels fitted as the window
//! changes size.

use super::Workbench;
use crate::focus::WhyNot;
use crate::layout::{default_layout, fit_coordinates};
use crate::palette::Mode;
use crate::panel::Panel;
use crate::text::tr;
use crate::theme;
use crate::transforming::Tool;
use crate::viewport::LayoutSwitch;
use egui::Ui;
use egui_dock::DockState;

/// The layouts the tabs on the right of the menu bar switch between
/// (decision 0096): each keeps its own arrangement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum LayoutChoice {
    /// The standard arrangement.
    #[default]
    Standard,
    /// The viewport and the UV Editor side by side, in the UV mode.
    UvEdit,
    /// The viewport and the UV Editor side by side with the Paint layers,
    /// in Paint mode (decision 0181).
    Paint,
    /// The node canvas with the preview and Attributes, in the Material
    /// mode (decision 0258).
    Material,
    /// The viewport with the sculpting shelf and the Sculpt tab, in Sculpt
    /// mode (decision 0304).
    Sculpt,
}

/// Each layout's arrangement while another is in use. The slot of the
/// layout in use holds nothing that matters: its arrangement is the
/// workbench's `dock`.
#[derive(Debug)]
pub(super) struct KeptLayouts {
    standard: DockState<Panel>,
    uv_edit: DockState<Panel>,
    paint: DockState<Panel>,
    material: DockState<Panel>,
    sculpt: DockState<Panel>,
}

impl Default for KeptLayouts {
    fn default() -> Self {
        Self {
            standard: LayoutChoice::Standard.fresh(),
            uv_edit: LayoutChoice::UvEdit.fresh(),
            paint: LayoutChoice::Paint.fresh(),
            material: LayoutChoice::Material.fresh(),
            sculpt: LayoutChoice::Sculpt.fresh(),
        }
    }
}

impl KeptLayouts {
    fn get(&self, choice: LayoutChoice) -> &DockState<Panel> {
        match choice {
            LayoutChoice::Standard => &self.standard,
            LayoutChoice::UvEdit => &self.uv_edit,
            LayoutChoice::Paint => &self.paint,
            LayoutChoice::Material => &self.material,
            LayoutChoice::Sculpt => &self.sculpt,
        }
    }

    fn get_mut(&mut self, choice: LayoutChoice) -> &mut DockState<Panel> {
        match choice {
            LayoutChoice::Standard => &mut self.standard,
            LayoutChoice::UvEdit => &mut self.uv_edit,
            LayoutChoice::Paint => &mut self.paint,
            LayoutChoice::Material => &mut self.material,
            LayoutChoice::Sculpt => &mut self.sculpt,
        }
    }
}

impl LayoutChoice {
    /// Whether the layout belongs to a mode of its own (Paint, Material,
    /// Sculpt), so that leaving the mode leaves it.
    fn is_a_modes_own(self) -> bool {
        matches!(self, Self::Paint | Self::Material | Self::Sculpt)
    }

    /// The layout as first laid out.
    fn fresh(self) -> DockState<Panel> {
        match self {
            Self::Standard => default_layout(),
            Self::UvEdit => crate::layout::uv_edit_layout(),
            Self::Paint => crate::layout::paint_layout(),
            Self::Material => crate::layout::material_layout(),
            Self::Sculpt => crate::layout::sculpt_layout(),
        }
    }
}

/// The layout tabs, left to right: a layout's name, the layout (or, for
/// one not built yet, when it arrives) and what it is for.
pub(super) fn layouts() -> [(
    &'static str,
    Result<LayoutChoice, &'static str>,
    &'static str,
); 5] {
    [
        (
            tr("Standard"),
            Ok(LayoutChoice::Standard),
            tr("The standard layout"),
        ),
        (
            tr("Sculpt"),
            Ok(LayoutChoice::Sculpt),
            tr("The viewport with the sculpting brushes, in Sculpt mode"),
        ),
        (
            tr("UV Edit"),
            Ok(LayoutChoice::UvEdit),
            tr("The viewport and the UV Editor side by side, in the UV mode"),
        ),
        (
            tr("Paint"),
            Ok(LayoutChoice::Paint),
            tr("The viewport and the UV Editor side by side with the Paint layers, in Paint mode"),
        ),
        (
            tr("Material"),
            Ok(LayoutChoice::Material),
            tr("The material graph's canvas with its preview, in the Material mode"),
        ),
    ]
}

impl Workbench {
    /// Layout `choice`'s arrangement, in use or kept.
    fn dock_of(&self, choice: LayoutChoice) -> &DockState<Panel> {
        if choice == self.layout_choice {
            // (While a small window has them folded together, as they are
            // in a larger one.)
            return match &self.folded {
                Some(folded) => &folded.kept,
                None => &self.dock,
            };
        }
        self.other_docks.get(choice)
    }

    /// Gives layout `choice` the arrangement `dock`.
    fn set_dock(&mut self, choice: LayoutChoice, dock: DockState<Panel>) {
        if choice == self.layout_choice {
            self.folded = None;
            self.dock = dock;
        } else {
            *self.other_docks.get_mut(choice) = dock;
        }
    }

    /// The standard panel layout, for saving between sessions.
    pub fn layout(&self) -> &DockState<Panel> {
        self.dock_of(LayoutChoice::Standard)
    }

    /// The UV Edit layout, for saving between sessions (decision 0096).
    pub fn uv_layout(&self) -> &DockState<Panel> {
        self.dock_of(LayoutChoice::UvEdit)
    }

    /// The Paint layout, for saving between sessions (decision 0181).
    pub fn paint_layout(&self) -> &DockState<Panel> {
        self.dock_of(LayoutChoice::Paint)
    }

    /// The Material layout, for saving between sessions (decision 0258).
    pub fn material_layout(&self) -> &DockState<Panel> {
        self.dock_of(LayoutChoice::Material)
    }

    /// Gives the workbench the Material layout saved last session, if
    /// any.
    pub fn with_material_layout(mut self, saved: Option<DockState<Panel>>) -> Self {
        let restored = crate::layout::restore_material_layout(saved);
        self.set_dock(LayoutChoice::Material, restored);
        self
    }

    /// Gives the workbench the UV Edit layout saved last session, if any.
    pub fn with_uv_layout(mut self, saved: Option<DockState<Panel>>) -> Self {
        let restored = crate::layout::restore_uv_layout(saved);
        self.set_dock(LayoutChoice::UvEdit, restored);
        self
    }

    /// The person's own brushes, for saving between sessions (decision
    /// 0185).
    pub fn saved_brushes(&self) -> &[crate::brush_bar::BrushPreset] {
        &self.saved_brushes
    }

    /// Deletes your own brush at place `at`; the status bar offers it back.
    pub(super) fn delete_brush(&mut self, at: usize) {
        if at >= self.saved_brushes.len() {
            return;
        }
        let brush = self.saved_brushes.remove(at);
        self.note = Some(crate::trf!("Deleted the brush {}.", brush.name));
        self.deleted_for_now(super::deleted::TakenOut::Brush(at, brush));
    }

    /// Gives the workbench the brushes kept last session; any out of
    /// range are left out.
    pub fn with_saved_brushes(mut self, saved: Vec<crate::brush_bar::BrushPreset>) -> Self {
        self.saved_brushes = saved
            .into_iter()
            .filter(crate::brush_bar::BrushPreset::is_valid)
            .take(crate::brush_bar::MAX_SAVED)
            .collect();
        self
    }

    /// The colours painted with lately, newest first, for saving between
    /// sessions (decision 0213).
    pub fn used_colours(&self) -> &[[u8; 3]] {
        &self.used_colours
    }

    /// Gives the workbench the colours used lately last session (at most
    /// sixteen).
    pub fn with_used_colours(mut self, used: Vec<[u8; 3]>) -> Self {
        self.used_colours = used;
        self.used_colours.truncate(crate::colour_shelf::USED_KEPT);
        self
    }

    /// The Sculpt layout, for saving between sessions (decision 0304).
    pub fn sculpt_layout(&self) -> &DockState<Panel> {
        self.dock_of(LayoutChoice::Sculpt)
    }

    /// Gives the workbench the Sculpt layout saved last session, if any.
    pub fn with_sculpt_layout(mut self, saved: Option<DockState<Panel>>) -> Self {
        let restored = crate::layout::restore_sculpt_layout(saved);
        self.set_dock(LayoutChoice::Sculpt, restored);
        self
    }

    /// Gives the workbench the Paint layout saved last session, if any.
    pub fn with_paint_layout(mut self, saved: Option<DockState<Panel>>) -> Self {
        let restored = crate::layout::restore_paint_layout(saved);
        self.set_dock(LayoutChoice::Paint, restored);
        self
    }

    /// The layout in use.
    pub fn layout_choice(&self) -> LayoutChoice {
        self.layout_choice
    }

    /// Switches to `choice`, each layout keeping its own arrangement. The
    /// UV Edit layout works in the UV mode (unless editing points, edges
    /// or polygons); leaving it leaves the UV mode. The Paint layout works
    /// in Paint mode, and the Material layout in the Material mode;
    /// leaving either leaves its mode.
    pub fn switch_layout(&mut self, choice: LayoutChoice) {
        if choice == self.layout_choice {
            return;
        }
        self.swap_layout(choice);
        match choice {
            LayoutChoice::UvEdit
                if matches!(
                    self.mode,
                    Mode::Model | Mode::Object | Mode::Sculpt | Mode::Paint | Mode::Material
                ) =>
            {
                if self.tool.has_settings() {
                    self.set_tool(Tool::Select);
                }
                self.mode = Mode::Uv;
            }
            LayoutChoice::Standard
                if matches!(
                    self.mode,
                    Mode::Uv | Mode::Sculpt | Mode::Paint | Mode::Material
                ) =>
            {
                self.mode = Mode::Model;
            }
            LayoutChoice::Paint => self.mode = Mode::Paint,
            LayoutChoice::Material => self.mode = Mode::Material,
            LayoutChoice::Sculpt => {
                if self.tool.has_settings() {
                    self.set_tool(Tool::Select);
                }
                self.mode = Mode::Sculpt;
            }
            _ => {}
        }
    }

    /// Lays out `choice`'s panels, kept as they were left, leaving the
    /// mode as it is (Paint mode's own switches, decision 0181).
    pub(super) fn swap_layout(&mut self, choice: LayoutChoice) {
        if choice == self.layout_choice {
            return;
        }
        if choice.is_a_modes_own() && !self.layout_choice.is_a_modes_own() {
            self.layout_before_page = Some(self.layout_choice);
        }
        self.with_own_arrangement(|w| {
            std::mem::swap(&mut w.dock, w.other_docks.get_mut(w.layout_choice));
            std::mem::swap(&mut w.dock, w.other_docks.get_mut(choice));
            w.layout_choice = choice;
        });
        self.fit_pending = true;
    }

    /// Leaving the mode whose own layout is `page`: the new mode's own
    /// layout, else the layout in use before (however the page was entered:
    /// by its mode or by its layout button), else the one that suits the
    /// new mode.
    pub(super) fn leave_page(&mut self, page: LayoutChoice) {
        if self.layout_choice != page {
            return;
        }
        let back = match self.mode {
            Mode::Paint => LayoutChoice::Paint,
            Mode::Sculpt => LayoutChoice::Sculpt,
            Mode::Material => LayoutChoice::Material,
            mode => self.layout_before_page.take().unwrap_or(match mode {
                Mode::Uv => LayoutChoice::UvEdit,
                _ => LayoutChoice::Standard,
            }),
        };
        self.swap_layout(back);
    }

    /// Shows the UV Editor in this layout, or puts it away (Window menu).
    pub fn toggle_uv_editor(&mut self) {
        let shown = crate::layout::toggle_uv_editor(&mut self.dock);
        self.note = Some(if shown {
            tr("UV Editor shown beside the viewport. Window → UV Editor puts it away.").into()
        } else {
            tr("UV Editor put away. Window → UV Editor brings it back.").into()
        });
    }

    /// Puts every panel back in its standard place (View → Reset panel layout).
    pub fn reset_layout(&mut self) {
        self.with_own_arrangement(|w| w.dock = w.layout_choice.fresh());
        self.fit_pending = true;
        self.note = Some(tr("Panel layout reset to the standard arrangement.").into());
    }

    /// Gives Coordinates exactly the height it needs (decision 0126's slim
    /// band): on a new layout's first frame; again whenever the window's
    /// size changes, until the user drags the band to a size of their own;
    /// and once at start for a saved band far taller than needed.
    pub(super) fn keep_coordinates_fitted(&mut self, ctx: &egui::Context) {
        if self.folded.is_some() {
            // There is no band while the panels share one place.
            self.last_screen = Some(ctx.content_rect().size());
            return;
        }
        let now = crate::layout::coordinates_height(&mut self.dock);
        let wanted = crate::layout::coordinates_wanted(&mut self.dock);
        let slim = |h: f32| h <= wanted * 1.6;
        // Another interface size (decision 0362): a slim band stays one,
        // also one from a saved layout. Its share of the window's height
        // would make it tall, or leave it tall when the size goes back.
        let scale = ctx.zoom_factor();
        let scaled = self.last_scale.replace(scale).is_some_and(|s| s != scale);
        if scaled && self.coordinates_last.is_some_and(slim) {
            self.coordinates_fitted = true;
        }
        let fitted = (self.coordinates_fitted) && now.is_some_and(|h| (h - wanted).abs() > 0.5);
        let too_tall = self.coordinates_checked.is_none() && now.is_some_and(|h| !slim(h));
        if now.is_some() && self.coordinates_checked.is_none() {
            self.coordinates_checked = now;
        }
        // Still the fitted size the user hasn't dragged away from? Only the
        // mouse drags: in a very low window the panels' least sizes move
        // the band too.
        let mouse = ctx.input(|i| i.pointer.any_down() || i.pointer.any_released());
        let dragged = self.coordinates_fitted
            && mouse
            && !scaled
            && self
                .coordinates_last
                .zip(now)
                .is_some_and(|(last, h)| (last - h).abs() > 0.5 && !self.window_resized(ctx));
        if dragged {
            self.coordinates_fitted = false;
        }
        if (self.fit_pending || too_tall || (fitted && !dragged)) && fit_coordinates(&mut self.dock)
        {
            self.fit_pending = false;
            self.coordinates_fitted = true;
            ctx.request_repaint();
        }
        self.coordinates_last = crate::layout::coordinates_height(&mut self.dock);
        self.last_screen = Some(ctx.content_rect().size());
    }

    /// Whether the window's size changed since last frame.
    fn window_resized(&self, ctx: &egui::Context) -> bool {
        self.last_screen
            .is_some_and(|size| size != ctx.content_rect().size())
    }
}

/// Room the project tabs (or the project's name) keep in the menu bar
/// beside the layout buttons, which leave out their names for it.
pub(super) const TABS_ROOM: f32 = 150.0;

/// The layout switch on the right of the menu bar, beside the project's
/// name: the layout buttons (the standard, decision 0265) or the small
/// text tabs, as `style` says. Returns the layout clicked.
///
/// In a tab (decision 0266) the scene tabs take the project's name's
/// place, filling the room between the menus and the layouts, unless
/// they have a row of their own.
pub(super) fn layout_switch(
    ui: &mut Ui,
    project: &str,
    unsaved: bool,
    current: LayoutChoice,
    style: LayoutSwitch,
    tabs: Option<&mut crate::scene_tabs::TabStrip>,
) -> Option<LayoutChoice> {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 16.0;
        let all = layouts();
        let picked = match style {
            LayoutSwitch::Buttons => {
                ui.add_space(2.0);
                let entries = all.iter().collect::<Vec<_>>();
                let rest = if tabs.as_ref().is_some_and(|strip| {
                    strip.placement != crate::viewport::TabPlacement::InMenuBar
                }) {
                    0.0
                } else {
                    TABS_ROOM
                };
                super::layout_buttons::layout_buttons(ui, &entries, current, rest)
            }
            LayoutSwitch::SmallTabs => {
                ui.add_space(6.0);
                let tabs = all.iter().rev().collect::<Vec<_>>();
                layout_tab_labels(ui, &tabs, current)
            }
        };
        ui.add_space(12.0);
        match tabs {
            None => project_badge(ui, project, unsaved),
            Some(strip) if strip.placement == crate::viewport::TabPlacement::InMenuBar => {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add_space(12.0);
                    crate::scene_tabs::strip::show(ui, strip);
                });
            }
            // On their own row: they name the project there.
            Some(_) => {}
        }
        crate::focus::read_backwards(ui);
        picked
    })
    .inner
}

/// The project's name in the menu bar, with a badge in the accent colour
/// while there are unsaved changes: easier to see than a mark in the
/// window's title, which the system draws.
fn project_badge(ui: &mut Ui, project: &str, unsaved: bool) {
    ui.spacing_mut().item_spacing.x = 6.0;
    if unsaved {
        let accent = theme::accent(ui.ctx()).colors();
        let text = egui::RichText::new(tr("Unsaved"))
            .small()
            .strong()
            .color(theme::TEXT_STRONG);
        let galley = egui::WidgetText::from(text).into_galley(
            ui,
            Some(egui::TextWrapMode::Extend),
            f32::INFINITY,
            egui::TextStyle::Small,
        );
        let size = galley.size() + egui::vec2(12.0, 4.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter().rect_filled(rect, size.y / 2.0, accent.fill);
        ui.painter().galley(
            rect.center() - galley.size() / 2.0,
            galley,
            theme::TEXT_STRONG,
        );
        response
            .on_hover_text(crate::trf!(
                "Changes since the last save. {} saves.",
                ui.ctx().format_shortcut(&crate::SAVE_SHORTCUT)
            ))
            .widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, tr("Unsaved changes"))
            });
    }
    ui.add(
        egui::Label::new(egui::RichText::new(project).color(theme::TEXT_WEAK))
            .selectable(false)
            .truncate(),
    )
    .on_hover_text(tr("The project open now"));
}

/// The small layout tabs (`LayoutSwitch::SmallTabs`), right to left.
/// Returns the one clicked.
fn layout_tab_labels(
    ui: &mut Ui,
    tabs: &[&(&str, Result<LayoutChoice, &str>, &str)],
    current: LayoutChoice,
) -> Option<LayoutChoice> {
    let mut picked = None;
    for (name, layout, help) in tabs.iter().copied() {
        match layout {
            Ok(choice) if *choice == current => {
                let accent = theme::accent(ui.ctx()).colors();
                let response = ui.add(
                    egui::Label::new(egui::RichText::new(*name).color(theme::TEXT_STRONG))
                        .selectable(false)
                        .sense(egui::Sense::click()),
                );
                let rect = response.rect;
                ui.painter().hline(
                    rect.x_range(),
                    rect.bottom() + 3.0,
                    egui::Stroke::new(2.0, accent.light),
                );
                response
                    .on_hover_text(crate::trf!("{} (in use)", help))
                    .widget_info(|| {
                        egui::WidgetInfo::selected(egui::WidgetType::Button, true, true, *name)
                    });
            }
            Ok(choice) => {
                let response = ui.add(
                    egui::Label::new(egui::RichText::new(*name).color(theme::TEXT_WEAK))
                        .selectable(false)
                        .sense(egui::Sense::click()),
                );
                response.widget_info(|| {
                    egui::WidgetInfo::selected(egui::WidgetType::Button, true, false, *name)
                });
                if response.on_hover_text(*help).clicked() {
                    picked = Some(*choice);
                }
            }
            Err(when) => {
                ui.add_enabled(false, egui::Label::new(*name).selectable(false))
                    .greyed_because(*when);
            }
        }
    }
    picked
}
