//! The Unwrap History panel ([decision 0346](../../../../docs/decisions/0346-unwrap-history.md)),
//! at the side of the UV Editor: the versions of the unwrap, newest first,
//! each with a small picture, its name, when it was kept and by whom.
//!
//! Clicking a version only looks at it, beside the unwrap now
//! ([`super::comparing`]); **Now**, the first in the list, or **Stop
//! looking** ends that. **Go back to this** and **Keep this one** act on the
//! one chosen. What they do is asked of the workbench
//! ([`HistoryAsk`]), which knows the painting and what may change now.

use super::UvEditor;
use super::comparing::{Comparing, Way};
use super::shape::UvShape;
use crate::background::Task;
use crate::focus::{self, InSight, WhyNot};
use crate::number_field::NumberSlider;
use crate::text::tr;
use crate::theme;
use crate::workbench::unwrap_history::{HistoryAsk, changed_since, seconds_now};
use egui::{Align, Color32, ColorImage, Layout, Pos2, Rect, RichText, Sense, Ui, pos2, vec2};
use mesh::Mesh;
use paint::kept::SMALL;
use scene::{Document, ObjectId, UvVersion};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

/// The panel's name, and its button in the UV Editor's menu line.
pub(crate) const HISTORY_TITLE: &str = crate::text!("Unwrap History");
/// The first in the list: how it is now.
pub(crate) const NOW: &str = crate::text!("Now");
/// The panel's buttons.
pub(crate) const GO_BACK: &str = crate::text!("Go back to this");
pub(crate) const KEEP_THIS: &str = crate::text!("Keep this one");
pub(crate) const STOP_LOOKING: &str = crate::text!("Stop looking");
pub(crate) const SIDE_BY_SIDE: &str = crate::text!("Side by side");
pub(crate) const ON_TOP: &str = crate::text!("On top");
pub(crate) const BAKE_AGAIN: &str = crate::text!("Bake again");

/// How wide the panel is, at least and at most.
const WIDTH: std::ops::RangeInclusive<f32> = 228.0..=264.0;

/// An editor at least this wide has the panel at its right; a narrower one
/// below.
const BESIDE_FROM: f32 = 460.0;

/// A small picture's side in the list.
const PICTURE: f32 = 48.0;

/// The panel's state.
#[derive(Default)]
pub(crate) struct HistoryPanel {
    /// Whether it is shown.
    pub(crate) open: bool,
    /// The version looked at, if any.
    pub(super) comparing: Option<Comparing>,
    /// What was asked for, for the workbench.
    ask: Option<HistoryAsk>,
    /// Baked maps that no longer fit the unwrap, in words, filled in by the
    /// workbench.
    pub(crate) stale_bakes: Option<String>,
    /// How many versions made by themselves are kept, and 0 when none are
    /// (Settings → UVs), filled in by the workbench.
    pub(crate) kept_most: usize,
    /// The versions' small pictures.
    pictures: Pictures,
    /// How many bytes the versions take, and what that was worked out for.
    taken: Option<((u64, usize), usize)>,
    /// How tall the part under the list was last.
    below: f32,
}

/// Where a small picture comes from: a version, or the unwrap at a
/// revision.
type Of = (Option<u64>, u64);

#[derive(Default)]
struct Pictures {
    made: HashMap<Option<u64>, (u64, egui::TextureHandle)>,
    making: Option<(Of, Task<ColorImage>)>,
}

impl std::fmt::Debug for HistoryPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryPanel")
            .field("open", &self.open)
            .field("comparing", &self.comparing)
            .field("ask", &self.ask)
            .finish()
    }
}

impl Clone for HistoryPanel {
    /// A copy (another tab's) starts without what is being worked out.
    fn clone(&self) -> Self {
        Self {
            open: self.open,
            comparing: self.comparing.clone(),
            stale_bakes: self.stale_bakes.clone(),
            ..Self::default()
        }
    }
}

impl HistoryPanel {
    /// What was asked for, once.
    pub(crate) fn take_ask(&mut self) -> Option<HistoryAsk> {
        self.ask.take()
    }

    /// Asks the workbench for something, as the panel's buttons do.
    pub(crate) fn ask(&mut self, what: HistoryAsk) {
        self.ask = Some(what);
    }

    /// How it is looked at, for tests.
    #[cfg(test)]
    pub(crate) fn comparing(&self) -> Option<&Comparing> {
        self.comparing.as_ref()
    }

    /// The version looked at.
    pub(crate) fn looking_at(&self) -> Option<u64> {
        self.comparing.as_ref().map(|c| c.id)
    }

    /// Looks at version `id`, as it was last looked at another.
    pub(crate) fn look_at(&mut self, id: u64) {
        match &mut self.comparing {
            Some(comparing) if comparing.id == id => {}
            Some(comparing) => comparing.turn_to(id),
            None => self.comparing = Some(Comparing::of(id)),
        }
    }

    /// Back to the unwrap now, on its own.
    pub(crate) fn stop_looking(&mut self) {
        self.comparing = None;
    }

    /// Lets go of its pictures; they are made again when next shown.
    pub(super) fn forget_pictures(&mut self) {
        self.pictures = Pictures::default();
        if let Some(comparing) = &mut self.comparing {
            comparing.forget_pictures();
        }
    }
}

impl UvEditor {
    /// The Unwrap History panel's state.
    pub(crate) fn history_mut(&mut self) -> &mut HistoryPanel {
        &mut self.history
    }

    /// Opens the Unwrap History panel, or closes it and stops looking.
    pub(crate) fn open_history(&mut self, open: bool) {
        self.history.open = open;
        if !open {
            self.history.stop_looking();
        }
    }

    /// The Unwrap History panel's state, to read.
    pub(crate) fn history(&self) -> &HistoryPanel {
        &self.history
    }

    /// `full` split into what is left for the editor and the panel, while
    /// that is open.
    pub(super) fn split_for_history(&self, full: Rect) -> (Rect, Option<Rect>) {
        if !self.history.open || full.width() < 1.0 || full.height() < 1.0 {
            return (full, None);
        }
        if full.width() >= BESIDE_FROM {
            let width = (full.width() * 0.36).clamp(*WIDTH.start(), *WIDTH.end());
            let (editor, panel) = full.split_left_right_at_x(full.right() - width);
            (editor, Some(panel))
        } else {
            let (editor, panel) = full.split_top_bottom_at_y(full.top() + full.height() * 0.5);
            (editor, Some(panel))
        }
    }

    /// Draws the panel in `rect`.
    pub(super) fn show_history(&mut self, ui: &mut Ui, rect: Rect, doc: &Document) {
        ui.painter().rect_filled(rect, 0.0, theme::PANEL);
        ui.painter().rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, theme::BORDER),
            egui::StrokeKind::Inside,
        );
        let builder = egui::UiBuilder::new()
            .id_salt("unwrap history")
            .max_rect(rect.shrink(8.0))
            .layout(Layout::top_down(Align::Min));
        let mut inside = ui.new_child(builder);
        inside.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ui = &mut inside;
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr(HISTORY_TITLE)).strong());
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let close = ui.small_button("×");
                if focus::call(close, tr("Close Unwrap History"))
                    .on_hover_text(tr("Close Unwrap History"))
                    .clicked()
                {
                    self.open_history(false);
                }
            });
        });
        if let Some(words) = self.history.stale_bakes.clone()
            && stale_bakes(ui, &words)
        {
            self.history.ask(HistoryAsk::BakeAgain);
        }
        // The list first, so that its rows stay where they are when one is
        // clicked; what can be done with it below, with the room it took
        // last.
        let room = ui.available_height();
        let list = (room - self.history.below - 12.0).max(room * 0.3);
        self.list(ui, doc, list);
        ui.separator();
        let top = ui.cursor().top();
        self.chosen(ui, doc);
        self.history.below = ui.min_rect().bottom() - top;
    }

    /// What is looked at, and what can be done with it.
    fn chosen(&mut self, ui: &mut Ui, doc: &Document) {
        let versions = doc.scene().versions();
        let looking = self.history.looking_at();
        let version = looking.and_then(|id| versions.iter().find(|v| v.id == id));
        let Some(version) = version else {
            // Gone meanwhile (deleted, or undone): nothing to look at.
            self.history.stop_looking();
            ui.label(tr("This is how it is now. Click a version to look at it."));
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled(false, egui::Button::new(tr(GO_BACK)))
                    .greyed_because(tr("Click a version in the list first"));
                if ui
                    .button(tr(KEEP_THIS))
                    .on_hover_text(tr(
                        "Keep the unwrap and the painting as they are now, until you delete them",
                    ))
                    .clicked()
                {
                    self.history.ask(HistoryAsk::KeepNow);
                }
            });
            return;
        };
        ui.label(
            RichText::new(crate::trf!("Only looking at “{}”", version.name))
                .color(theme::HISTORY_TEXT)
                .strong(),
        );
        let mut stop = false;
        let mut fit = None;
        if let Some(comparing) = &mut self.history.comparing {
            fit = comparing.fit();
            ui.horizontal(|ui| {
                ui.selectable_value(&mut comparing.way, Way::SideBySide, tr(SIDE_BY_SIDE));
                ui.selectable_value(&mut comparing.way, Way::OnTop, tr(ON_TOP));
            });
            if comparing.way == Way::OnTop {
                ui.horizontal(|ui| {
                    ui.label(tr("Then"));
                    let room = (ui.available_width() - 40.0).max(40.0);
                    ui.spacing_mut().slider_width = room;
                    let slider = NumberSlider::new(&mut comparing.now_shows, 0.0..=1.0);
                    ui.add(slider.without_number())
                        .on_hover_text(tr("Fades from how it was then to how it is now"));
                    ui.label(tr(NOW));
                });
            }
        }
        ui.horizontal_wrapped(|ui| {
            if crate::dialog::main_button(ui, tr(GO_BACK))
                .on_hover_text(tr("Bring this unwrap back; asks what to do with the paint"))
                .clicked()
            {
                self.history.ask(HistoryAsk::GoBack(version.id));
            }
            let keep = ui.add_enabled(!version.by_hand, egui::Button::new(tr(KEEP_THIS)));
            if keep
                .on_hover_text(tr("It stays then until you delete it"))
                .greyed_because(tr("You keep this one already"))
                .clicked()
            {
                self.history.ask(HistoryAsk::Keep(version.id));
            }
            stop = ui.button(tr(STOP_LOOKING)).clicked();
        });
        let small = |ui: &mut Ui, text: String| {
            ui.label(RichText::new(text).small().color(theme::TEXT_WEAK));
        };
        small(
            ui,
            tr("Outlined pieces have moved. Click a piece to light it in both.").to_string(),
        );
        if let Some(fit) = fit {
            let said = changed_since(&fit, false);
            if fit.known == 0 {
                small(
                    ui,
                    tr("The model was made anew since: none of its polygons are left.").into(),
                );
            } else if !said.is_empty() {
                small(ui, said);
            }
        }
        if version.paint.is_empty() {
            small(ui, tr("This version has no painting.").to_string());
        }
        if stop {
            self.history.stop_looking();
        }
    }

    /// The list: Now, then the versions, newest first, in `height` at most.
    fn list(&mut self, ui: &mut Ui, doc: &Document, height: f32) {
        let versions = doc.scene().versions();
        self.make_pictures(ui.ctx(), doc);
        let looking = self.history.looking_at();
        let taken = self.taken(doc);
        let now = seconds_now();
        egui::ScrollArea::vertical()
            .id_salt("unwrap history list")
            .auto_shrink([false, true])
            .max_height(height)
            .show_in_sight(ui, |ui| {
                focus::tell_rows(ui, tr("Kept unwraps"), false, false);
                let row = Row {
                    id: None,
                    name: tr(NOW),
                    about: tr("how it is now").to_string(),
                    chosen: looking.is_none(),
                    by_hand: false,
                };
                if self.row(ui, &row).is_some() {
                    self.history.stop_looking();
                }
                for version in versions.iter().rev() {
                    let row = Row {
                        id: Some(version.id),
                        name: &version.name,
                        about: about(version, now),
                        chosen: looking == Some(version.id),
                        by_hand: version.by_hand,
                    };
                    match self.row(ui, &row) {
                        Some(Clicked::Row) => self.history.look_at(version.id),
                        Some(Clicked::Delete) => {
                            self.history.ask(HistoryAsk::Delete(version.id));
                        }
                        Some(Clicked::Renamed(name)) => {
                            self.history.ask(HistoryAsk::Rename(version.id, name));
                        }
                        None => {}
                    }
                }
                self.list_note(ui, versions, taken);
            });
    }

    /// Under the list: how many are kept, and how much room they take.
    fn list_note(&mut self, ui: &mut Ui, versions: &[UvVersion], taken: usize) {
        let weak = |text: String| RichText::new(text).small().color(theme::TEXT_WEAK);
        ui.add_space(4.0);
        if versions.is_empty() {
            if self.history.kept_most == 0 {
                ui.label(weak(
                    tr(
                        "Nothing yet, and nothing is kept by itself: that is off in Settings → \
                         UVs. Keep this one keeps how the unwrap is now.",
                    )
                    .into(),
                ));
                return;
            }
            ui.label(weak(
                tr(
                    "Nothing yet. Each time you unwrap, pack or lay pieces out anew, how it was \
                     before is kept here.",
                )
                .into(),
            ));
            return;
        }
        ui.label(weak(if self.history.kept_most == 0 {
            crate::trf!(
                "No more are kept by themselves: that is off in Settings → UVs. What you keep \
                 stays until you delete it. In the project: {}.",
                size_words(taken)
            )
        } else {
            crate::trf!(
                "The {} newest made by themselves stay, and fewer when they are big. What you keep \
             stays until you delete it. In the project: {}.",
                self.history.kept_most,
                size_words(taken)
            )
        }));
        let automatic = versions.iter().filter(|v| !v.by_hand).count();
        if automatic > 1
            && ui
                .small_button(tr("Delete those made by themselves"))
                .on_hover_text(tr("Those you keep stay. The unwrap doesn't change"))
                .clicked()
        {
            self.history.ask(HistoryAsk::DeleteAutomatic);
        }
    }

    /// How many bytes the versions take, worked out when they change or
    /// are put away.
    fn taken(&mut self, doc: &Document) -> usize {
        let versions = doc.scene().versions();
        let away = versions.iter().filter(|v| v.is_put_away()).count();
        let key = (doc.revision(), away);
        match self.history.taken {
            Some((of, taken)) if of == key => taken,
            _ => {
                let taken = scene::versions::bytes_taken(versions);
                self.history.taken = Some((key, taken));
                taken
            }
        }
    }

    /// One row of the list, and what was clicked in it.
    fn row(&mut self, ui: &mut Ui, row: &Row<'_>) -> Option<Clicked> {
        let size = vec2(ui.available_width(), PICTURE + 8.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                true,
                row.chosen,
                format!("{}, {}", row.name, row.about),
            )
        });
        focus::tell_option(&response, row.chosen);
        let painter = ui.painter_at(rect);
        let fill = if row.chosen {
            theme::HISTORY_CHOSEN
        } else if response.hovered() {
            theme::FIELD
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, 4.0, fill);
        let picture = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(PICTURE, PICTURE));
        painter.rect_filled(picture, 2.0, theme::UV_SQUARE);
        if let Some((_, handle)) = self.history.pictures.made.get(&row.id) {
            let whole = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter.image(handle.id(), picture, whole, Color32::WHITE);
        }
        let mut clicked = response.clicked().then_some(Clicked::Row);
        let words = Rect::from_min_max(
            pos2(picture.right() + 8.0, rect.top() + 6.0),
            pos2(rect.right() - 24.0, rect.bottom() - 4.0),
        );
        let builder = egui::UiBuilder::new()
            .id_salt(("version", row.id))
            .max_rect(words)
            .layout(Layout::top_down(Align::Min));
        let mut inside = ui.new_child(builder);
        inside.spacing_mut().item_spacing.y = 2.0;
        // The name of one kept by hand can be changed while it is chosen.
        if row.chosen && row.by_hand {
            let mut name = row.name.to_string();
            let field = egui::TextEdit::singleline(&mut name).char_limit(40);
            let field = inside.add(field.desired_width(f32::INFINITY));
            if field.changed() && !name.trim().is_empty() {
                clicked = Some(Clicked::Renamed(name));
            }
        } else {
            let name = RichText::new(row.name).strong();
            inside.add(egui::Label::new(name).truncate().selectable(false));
        }
        let about = RichText::new(&row.about).small().color(theme::TEXT_WEAK);
        inside.add(egui::Label::new(about).wrap().selectable(false));
        if row.id.is_some() {
            let at = Rect::from_min_size(
                pos2(rect.right() - 22.0, rect.top() + 4.0),
                vec2(18.0, 18.0),
            );
            // (`Ui::put` would have the next row start under the button.)
            let mut corner = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt(("delete", row.id))
                    .max_rect(at),
            );
            let delete = corner.add(egui::Button::new("×").small().frame(false));
            let delete = focus::call(delete, crate::trf!("Delete {}", row.name)).on_hover_text(
                crate::trf!("Delete “{}”. The unwrap doesn't change", row.name),
            );
            if delete.clicked() {
                clicked = Some(Clicked::Delete);
            }
        }
        clicked
    }

    /// Makes the small pictures that aren't there yet, one at a time, away
    /// from the interface thread.
    fn make_pictures(&mut self, ctx: &egui::Context, doc: &Document) {
        let versions = doc.scene().versions();
        let pictures = &mut self.history.pictures;
        pictures
            .made
            .retain(|id, _| id.is_none_or(|id| versions.iter().any(|v| v.id == id)));
        if let Some((of, task)) = &pictures.making {
            let Some(done) = task.finished(crate::background::waits(Duration::ZERO)) else {
                ctx.request_repaint_after(Duration::from_millis(50));
                return;
            };
            if let Ok(picture) = done {
                let options = egui::TextureOptions::LINEAR;
                let handle = ctx.load_texture("version", picture, options);
                pictures.made.insert(of.0, (of.1, handle));
            }
            pictures.making = None;
            ctx.request_repaint();
        }
        // Not while something is being dragged: Now changes every frame.
        if ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        let there = |of: Of| pictures.made.get(&of.0).is_some_and(|(r, _)| *r == of.1);
        let now: Of = (None, doc.revision());
        let missing = versions.iter().rev().find(|v| !there((Some(v.id), 0)));
        if !there(now) {
            let (shapes, paint) = self.as_it_is(doc);
            let work = move || small_picture(&shapes, paint.map(|(set, c)| (small_of(&set), c)));
            self.history.pictures.making = Some((now, Task::start(work)));
        } else if let Some(version) = missing {
            let scene = doc.scene();
            let shapes: Vec<(scene::KeptObject, Option<Arc<Mesh>>)> = version
                .objects
                .iter()
                .map(|o| (o.clone(), scene.evaluated(o.id).map(|e| e.mesh)))
                .collect();
            let paint = version.paint.first().map(|p| {
                let colour = colour_of(doc, &p.material);
                (Arc::clone(&p.paint), colour)
            });
            let work = move || {
                let shapes: Vec<Arc<Mesh>> = shapes
                    .iter()
                    .filter_map(|(o, now)| o.mesh_beside(now.as_deref()))
                    .collect();
                small_picture(&shapes, paint.map(|(p, c)| (p.small(), c)))
            };
            self.history.pictures.making = Some(((Some(version.id), 0), Task::start(work)));
        }
    }

    /// The shapes and painting shown now, for the picture of it.
    #[allow(clippy::type_complexity)]
    fn as_it_is(
        &self,
        doc: &Document,
    ) -> (Vec<Arc<Mesh>>, Option<(Arc<paint::TextureSet>, [f32; 3])>) {
        let scene = doc.scene();
        let shown = super::shown_objects(doc);
        let shapes = shown
            .iter()
            .filter_map(|id| Some(scene.evaluated(*id)?.mesh));
        let material = self.shown_material(doc);
        let paint = material.and_then(|(name, colour)| {
            let set = scene.paint().set(&name)?;
            Some((Arc::clone(set), colour))
        });
        (shapes.collect(), paint)
    }
}

/// The colour of `material` in `doc`, grey when nothing has it.
pub(super) fn colour_of(doc: &Document, material: &str) -> [f32; 3] {
    let scene = doc.scene();
    let ids = scene.walk().into_iter().map(|(id, _)| id);
    ids.flat_map(|id: ObjectId| scene.material_list(id))
        .find(|m| m.name == material)
        .map_or(scene::Material::standard().color, |m| m.color)
}

fn small_of(set: &paint::TextureSet) -> Option<paint::Image> {
    paint::kept::small(set)
}

/// A row of the list.
struct Row<'a> {
    /// The version, or none for how it is now.
    id: Option<u64>,
    name: &'a str,
    about: String,
    chosen: bool,
    by_hand: bool,
}

/// What was clicked in a row.
enum Clicked {
    Row,
    Delete,
    Renamed(String),
}

/// When a version was kept, and by whom.
fn about(version: &UvVersion, now: Option<u64>) -> String {
    let by = if version.by_hand {
        tr("kept by you")
    } else {
        tr("made by itself")
    };
    match version.when.zip(now) {
        Some((when, now)) => crate::trf!("{}, {}", ago(now.saturating_sub(when)), by),
        None => by.to_string(),
    }
}

/// "5 min ago", from a number of seconds.
fn ago(seconds: u64) -> String {
    let (minute, hour, day) = (60, 3600, 86400);
    match seconds {
        s if s < minute => tr("just now").to_string(),
        s if s < hour => crate::trf!("{} min ago", s / minute),
        s if s < 2 * hour => tr("1 hour ago").to_string(),
        s if s < day => crate::trf!("{} hours ago", s / hour),
        s if s < 2 * day => tr("yesterday").to_string(),
        s => crate::trf!("{} days ago", s / day),
    }
}

/// A number of bytes in words.
fn size_words(bytes: usize) -> String {
    let kilobytes = bytes as f64 / 1024.0;
    if kilobytes < 1000.0 {
        crate::trf!("{} KB", kilobytes.ceil())
    } else {
        crate::trf!("{:.1} MB", kilobytes / 1024.0)
    }
}

/// The note that baked maps no longer fit, with the button that bakes them
/// again. Whether it was clicked.
pub(crate) fn stale_bakes(ui: &mut Ui, words: &str) -> bool {
    let mut clicked = false;
    egui::Frame::new()
        .fill(theme::FIELD)
        .stroke(egui::Stroke::new(1.0, theme::WARNING))
        .corner_radius(4.0)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.label(RichText::new(words).color(theme::WARNING));
            clicked = ui.button(tr(BAKE_AGAIN)).clicked();
        });
    ui.add_space(4.0);
    clicked
}

/// The picture of an unwrap in the list: its pieces with the painting in
/// them, `paint` mixed small over the material's colour, and their borders.
fn small_picture(
    shapes: &[Arc<Mesh>],
    paint: Option<(Option<paint::Image>, [f32; 3])>,
) -> ColorImage {
    let size = SMALL as usize;
    let mut out = ColorImage::filled([size, size], theme::UV_SQUARE);
    let mut cover = paint::Coverage::new(SMALL);
    let shapes: Vec<UvShape> = shapes
        .iter()
        .filter_map(|m| UvShape::of(Arc::clone(m)))
        .collect();
    for shape in &shapes {
        for (_, corners) in &shape.polygons {
            for k in 1..corners.len().saturating_sub(1) {
                cover.add([corners[0].1, corners[k].1, corners[k + 1].1]);
            }
        }
    }
    let over = paint.map(|(image, colour)| (image, paint::laid::Base::of(colour)));
    for y in 0..size {
        for x in 0..size {
            if !cover.at(x as i64, y as i64) {
                continue;
            }
            out[(x, y)] = match &over {
                Some((image, base)) => {
                    let texel = image.as_ref().map(|i| i.pixel(x as u32, y as u32));
                    let [r, g, b] = base.under(texel.unwrap_or_default());
                    Color32::from_rgb(r, g, b)
                }
                None => theme::HISTORY_PIECE,
            };
        }
    }
    for shape in &shapes {
        for (line, _, border) in &shape.edges {
            if *border {
                draw_line(&mut out, *line);
            }
        }
    }
    out
}

/// A line between two places on the texture, a pixel wide.
fn draw_line(image: &mut ColorImage, [a, b]: [glam::Vec2; 2]) {
    let side = image.width() as f32;
    let at = |p: glam::Vec2| glam::Vec2::new(p.x * side, (1.0 - p.y) * side);
    let (a, b) = (at(a), at(b));
    let steps = (b - a).abs().max_element().ceil();
    if !(0.0..=side * 4.0).contains(&steps) {
        return;
    }
    for i in 0..=steps as usize {
        let p = a.lerp(b, i as f32 / steps.max(1.0));
        let (x, y) = (p.x.clamp(-1.0, side), p.y.clamp(-1.0, side));
        if x >= 0.0 && y >= 0.0 && x < side && y < side {
            image[(x as usize, y as usize)] = theme::UV_BORDER;
        }
    }
}

#[cfg(test)]
mod tests;
