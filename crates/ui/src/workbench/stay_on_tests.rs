//! Painting only here (decision 0354): strokes that stay on the UV piece or
//! the part they begin on, or on the selected polygons.

use super::brushing_tests::{on_screen, painted_pixels, stroke};
use super::heavy_check::H;
use super::line_tests::note;
use super::paint_layers_tests::{painting_the_cube, set};
use super::uv_brushing_tests::{cube_surface, on_editor, painting_in_the_editor};
use crate::attributes::StayOn;
use egui::{Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable;
use glam::Vec3;
use scene::{Element, ElementSelection, FaceId};
use std::collections::BTreeSet;

/// The polygons with paint in their middle.
fn painted_polygons(harness: &H) -> BTreeSet<u32> {
    let set = set(harness);
    let image = set.layers.last().unwrap().image().unwrap().clone();
    let surface = cube_surface(harness);
    let n = image.size() as f32;
    let painted = surface.triangles().iter().filter(|t| {
        // (Anywhere on it: a stroke across an edge doesn't reach middles.)
        (1..20)
            .flat_map(|i| (1..20 - i).map(move |j| (i, j)))
            .any(|(i, j)| {
                let (v, w) = (i as f32 / 20.0, j as f32 / 20.0);
                let uv = t.uvs[0] * (1.0 - v - w) + t.uvs[1] * v + t.uvs[2] * w;
                image.pixel((uv.x * n) as u32, ((1.0 - uv.y) * n) as u32)[3] > 0
            })
    });
    painted.map(|t| t.face).collect()
}

/// A stroke from the cube's front over its edge onto the top.
fn over_the_edge(harness: &mut H) {
    let from = on_screen(harness, Vec3::new(0.0, -50.0, 80.0));
    let to = on_screen(harness, Vec3::new(0.0, -20.0, 100.0));
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

fn stay_on(harness: &mut H, choice: StayOn) {
    harness.state_mut().workbench.attributes.brush.stay_on = choice;
    harness.run();
}

#[test]
fn a_stroke_stays_on_the_piece_it_began_on() {
    let mut harness = painting_the_cube();
    over_the_edge(&mut harness);
    let free = painted_polygons(&harness);
    assert!(free.len() >= 2, "it goes over the edge: {free:?}");
    let undo = |h: &mut H| h.state_mut().workbench.document_mut().undo().unwrap();
    undo(&mut harness);
    stay_on(&mut harness, StayOn::Piece);
    over_the_edge(&mut harness);
    let kept = painted_polygons(&harness);
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert!(kept.is_subset(&free));
    undo(&mut harness);
    // A cube hangs together: as a part it is all of it.
    stay_on(&mut harness, StayOn::Part);
    over_the_edge(&mut harness);
    assert_eq!(painted_polygons(&harness), free);
}

#[test]
fn with_mirror_painting_the_other_side_stays_on_its_own_piece() {
    let mut harness = painting_the_cube();
    stay_on(&mut harness, StayOn::Piece);
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    // Across Y: the front's other side is the back.
    (brush.mirror_on, brush.mirror_axis) = (true, crate::attributes::MirrorAxis::Y);
    over_the_edge(&mut harness);
    let kept = painted_polygons(&harness);
    assert_eq!(kept.len(), 2, "front and back: {kept:?}");
}

#[test]
fn strokes_stay_on_the_selected_polygons() {
    let mut harness = painting_the_cube();
    stay_on(&mut harness, StayOn::Selected);
    over_the_edge(&mut harness);
    assert_eq!(painted_pixels(&harness), 0);
    assert!(note(&harness).contains("No polygons are selected"));
    // The front is selected: what is painted beside it stays off.
    let surface = cube_surface(&harness);
    let front = (surface.triangles().iter())
        .find(|t| t.normal.y < -0.9)
        .unwrap()
        .face;
    let bench = &mut harness.state_mut().workbench;
    let id = bench.document().selection()[0];
    let chosen = ElementSelection::of([Element::Polygon(FaceId::from_raw(front))]);
    bench
        .document_mut()
        .select_elements([(id, chosen)], "Select 1 polygon", None);
    over_the_edge(&mut harness);
    assert_eq!(painted_polygons(&harness), BTreeSet::from([front]));
    // Fill the layer (8) fills just them.
    harness.key_press(Key::Num8);
    harness.run();
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert_eq!(painted_polygons(&harness), BTreeSet::from([front]));
    let size = set(&harness).size as usize;
    let filled = painted_pixels(&harness);
    assert!(
        filled > (size / 5).pow(2) && filled < (size / 2).pow(2),
        "{filled}"
    );
}

#[test]
fn it_holds_in_the_uv_editor_too() {
    let mut harness = painting_in_the_editor();
    // As big as the whole texture.
    harness.state_mut().workbench.attributes.brush.brush.radius = 400.0;
    stay_on(&mut harness, StayOn::Piece);
    let surface = cube_surface(&harness);
    let t = surface.triangles()[0];
    let inside = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let at = on_editor(&harness, inside);
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert_eq!(painted_polygons(&harness), BTreeSet::from([t.face]));
}

#[test]
fn the_list_is_in_the_paint_tab() {
    let mut harness = painting_the_cube();
    harness.get_by_label("Stay on").scroll_to_me();
    harness.run();
    let list = harness.get_by_value("Everything");
    list.click();
    harness.run();
    harness.get_by_label("This part").click();
    harness.run();
    let brush = harness.state().workbench.attributes.brush;
    assert_eq!(brush.stay_on, StayOn::Part);
}
