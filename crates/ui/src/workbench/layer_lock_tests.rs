//! Painting on a layer whose see-through part is locked (decision 0342).

use super::layer_dragging_tests::give;
use super::paint_layers_tests::{paint_front, painting_the_cube, press, set};
use crate::paint_layers::LOCK_LABEL;
use egui::Key;
use egui_kittest::kittest::Queryable;
use paint::{BrushKind, Channel, Image, Layer, TextureSet};

type H = egui_kittest::Harness<'static, super::tests::State>;

fn image(harness: &H) -> Image {
    set(harness).layers[0].image().unwrap().clone()
}

/// How many texels hold paint, and how many are red.
fn count(image: &Image) -> (usize, usize) {
    let size = image.size();
    let all = (0..size * size).map(|i| image.pixel(i % size, i / size));
    let painted: Vec<[u8; 4]> = all.filter(|p| p[3] > 0).collect();
    let red = painted.iter().filter(|p| p[0] > 200 && p[1] < 60).count();
    (painted.len(), red)
}

fn alphas(image: &Image) -> Vec<u8> {
    let size = image.size();
    (0..size * size)
        .map(|i| image.pixel(i % size, i / size)[3])
        .collect()
}

/// A thin green stroke, then the lock and a big red brush.
fn locked() -> H {
    let mut harness = painting_the_cube();
    let brush = &mut harness.state_mut().workbench.attributes.brush.brush;
    brush.color = [20, 200, 20, 255];
    brush.radius = 10.0;
    paint_front(&mut harness);
    press(&mut harness, LOCK_LABEL);
    assert!(set(&harness).layers[0].locked);
    let brush = &mut harness.state_mut().workbench.attributes.brush.brush;
    brush.color = [230, 20, 20, 255];
    brush.radius = 40.0;
    harness
}

#[test]
fn a_stroke_recolours_what_is_there_and_nothing_else() {
    let mut harness = locked();
    let before = image(&harness);
    paint_front(&mut harness);
    let after = image(&harness);
    assert_eq!(alphas(&before), alphas(&after));
    let (painted, red) = count(&after);
    assert!(red > painted / 2, "{red} of {painted}");
    assert!(set(&harness).layers[0].strokes.last().unwrap().locked);
    harness.state_mut().workbench.document_mut().undo().unwrap();
    assert_eq!(image(&harness), before, "one undo step");
    // Unlocked, the same stroke reaches past it.
    press(&mut harness, LOCK_LABEL);
    paint_front(&mut harness);
    assert!(count(&image(&harness)).0 > painted * 2);
}

#[test]
fn filling_keeps_to_the_paint_too() {
    let mut harness = locked();
    let before = image(&harness);
    // The bucket: the whole layer.
    harness.key_press(Key::Num8);
    harness.run();
    paint_front(&mut harness);
    let after = image(&harness);
    assert_eq!(alphas(&before), alphas(&after));
    let (painted, red) = count(&after);
    assert!(red > painted * 9 / 10, "{red} of {painted}");
}

#[test]
fn the_eraser_and_strokes_beside_the_paint_say_why_nothing_happens() {
    let mut harness = locked();
    let note = |h: &H| h.state().workbench.note.clone().unwrap_or_default();
    let before = set(&harness);
    harness.state_mut().workbench.attributes.brush.brush.kind = BrushKind::Erase;
    paint_front(&mut harness);
    assert_eq!(set(&harness), before);
    assert!(note(&harness).starts_with("Nothing erased: the see-through part of Paint"));
    // A layer with nothing on it.
    let mut empty = TextureSet::new(64).unwrap();
    empty.layers = vec![Layer::paint("Empty", Image::new(64).unwrap())];
    empty.layers[0].locked = true;
    give(&mut harness, empty);
    harness.state_mut().workbench.attributes.brush.brush.kind = BrushKind::Paint;
    paint_front(&mut harness);
    // (Painting gives the texture the project's size first.)
    let after = set(&harness).layers;
    assert!(after.len() == 1 && after[0].strokes.is_empty() && image(&harness).is_empty());
    assert!(note(&harness).starts_with("Nothing changed: this layer has no paint there"));
}

#[test]
fn the_mask_and_the_channels_go_by_what_is_theirs() {
    let mut harness = locked();
    // Its mask is another picture: not locked.
    press(&mut harness, "Add black mask");
    paint_front(&mut harness);
    let painted = set(&harness);
    assert!(!painted.layers[0].mask.as_ref().unwrap().image.is_empty());
    // A channel keeps its own see-through part: with nothing in it yet,
    // it stays empty.
    let mut realistic = painted;
    realistic.realism = true;
    realistic.layers[0].mask = None;
    give(&mut harness, realistic);
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    brush.channels[usize::from(Channel::Metal.index())].0 = true;
    paint_front(&mut harness);
    let after = set(&harness);
    let metal = after.layers[0].channels.get(Channel::Metal);
    assert!(metal.is_none_or(|m| m.image().is_none_or(Image::is_empty)));
    assert!(
        count(after.layers[0].image().unwrap()).1 > 0,
        "its colour did"
    );
}

#[test]
fn only_layers_that_take_paint_have_the_switch_and_the_list_says_it() {
    let mut harness = locked();
    assert!(harness.query_by_label(LOCK_LABEL).is_some());
    press(&mut harness, "+ Fill");
    assert!(harness.query_by_label(LOCK_LABEL).is_none());
    let kind = crate::paint_layers::kind_text(&set(&harness).layers[0]);
    assert_eq!(kind, "Paint · locked");
}
