//! What each panel shows. For now, most panels are placeholders that say
//! what will appear in them and when.

use crate::icons::{self, Icon};
use crate::text::tr;
use crate::theme;
use crate::workbench::AppInfo;
use egui::{Color32, Mesh, Rect, RichText, Sense, Ui};

/// Height of a panel's own menu line, in logical pixels.
pub(crate) const MENU_LINE_HEIGHT: f32 = 26.0;

/// A panel's own menu line, along its top: a menu icon, the menus that
/// `add_menus` draws, and a search icon on the right, as in the approved
/// mockup.
pub(crate) fn menu_line_with(ui: &mut Ui, add_menus: impl FnMut(&mut Ui)) {
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), MENU_LINE_HEIGHT),
        Sense::hover(),
    );
    ui.painter().hline(
        rect.x_range(),
        rect.bottom() - 0.5,
        egui::Stroke::new(1.0, Color32::from_rgb(0x1e, 0x1e, 0x1e)),
    );
    let mut line = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(6.0, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    line.spacing_mut().item_spacing.x = 0.0;
    let (icon, _) = line.allocate_exact_size(egui::vec2(20.0, 20.0), Sense::hover());
    icons::paint(
        line.painter(),
        Rect::from_center_size(icon.center(), egui::vec2(14.0, 14.0)),
        Icon::Menu,
        theme::TEXT_WEAK,
    );
    let room = line.available_width();
    menus_in(&mut line, room, add_menus);
}

/// A panel's menus in one row, `room` wide: closer together when they
/// don't fit, and the last ones behind » when that isn't enough, so none is
/// cut off in a narrow panel. Returns how wide they came out.
pub(crate) fn menus_in(line: &mut Ui, room: f32, mut add_menus: impl FnMut(&mut Ui)) -> f32 {
    // How wide they are is only known once drawn, so the frame before
    // decides.
    let wide = line.id().with("menus_width");
    let tight = line
        .data(|d| d.get_temp::<f32>(wide))
        .is_some_and(|width| width > room);
    let (padding, gap) = if tight { (3.0, 1.0) } else { (7.0, 4.0) };
    line.spacing_mut().button_padding = egui::vec2(padding, 2.0);
    let width = egui::MenuBar::new()
        .config(crate::dialog::menu_config())
        .ui(line, |ui| {
            ui.spacing_mut().item_spacing.x = gap;
            // (All on the line while they are looser, to see how wide that
            // is; what has no room goes behind » once they are tight.)
            let room = if tight { room } else { f32::INFINITY };
            crate::focus::one_stop(ui, "menus", |ui| {
                crate::overflow::menus(ui, room, &mut add_menus)
            })
        })
        .inner;
    if !tight {
        line.data_mut(|d| d.insert_temp(wide, width));
        if width > room {
            line.ctx().request_discard("menus_width");
        }
    }
    width
}

/// A heading and an explanation, centred, for panels with nothing in them.
pub(crate) fn placeholder(ui: &mut Ui, heading: &str, text: &str) {
    ui.add_space(12.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(heading).strong());
        ui.add_space(4.0);
        ui.label(RichText::new(text).weak());
    });
}

/// A rectangle filled with a top-to-bottom colour gradient.
pub(crate) fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

/// The About box.
pub(crate) fn about_contents(ui: &mut Ui, info: &AppInfo) {
    ui.vertical_centered(|ui| {
        ui.heading(&info.name);
        ui.label(crate::trf!("Version {}", info.full_version()));
        ui.add_space(8.0);
        ui.label(tr("A calm, tool-rich 3D modeller for game assets."));
        ui.add_space(8.0);
        ui.label(tr(
            "Created by Rhyslos, built with AI assistance (Claude by Anthropic).",
        ));
        ui.label(tr(
            "Free software under the GNU General Public License v3.0 or later.",
        ));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn gradient_runs_from_top_colour_to_bottom_colour() {
        let (top, bottom) = (Color32::from_gray(80), Color32::from_gray(40));
        let rect = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 50.0));
        let mesh = vertical_gradient(rect, top, bottom);
        assert_eq!(mesh.vertices.len(), 4);
        assert_eq!(mesh.indices.len(), 6);
        for v in &mesh.vertices {
            let expected = if v.pos.y == 0.0 { top } else { bottom };
            assert_eq!(v.color, expected);
        }
    }
}
