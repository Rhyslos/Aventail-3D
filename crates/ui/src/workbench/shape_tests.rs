//! The Shapes tool (decision 0350): shapes drawn, waiting with their
//! handles, laid and dropped, in the 3D view and in the UV Editor.

use super::brushing_tests::{on_screen, painting, stroke};
use super::heavy_check::H;
use super::line_tests::{click, hover, note, strokes};
use super::modelling_tests::ctrl_wheel;
use super::uv_brushing_tests::{cube_surface, on_editor, painting_in_the_editor};
use crate::attributes::{PaintTool, ShapeKind, ShapeLays};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use glam::{Vec2, Vec3};
use paint::{BrushKind, Figure, FigureKind, Image};

const NONE: Modifiers = Modifiers::NONE;

/// The Shapes tool taken up, drawing `kind`.
fn with(mut harness: H, kind: ShapeKind) -> H {
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    brush.choose_shapes(Some(kind));
    harness.run();
    harness
}

fn drag(harness: &mut H, from: Pos2, to: Pos2) {
    stroke(harness, from, to, NONE, PointerButton::Primary);
}

fn front(harness: &H, x: f32, z: f32) -> Pos2 {
    on_screen(harness, Vec3::new(x, -50.0, z))
}

fn figure(harness: &H) -> Figure {
    let shaping = &harness.state().workbench.brushing.shaping;
    shaping.figure().expect("a shape waits").clone()
}

/// How many undo steps there are but the two making the scene.
fn steps(harness: &H) -> usize {
    harness.state().workbench.document().undo_steps() - 2
}

fn waits(harness: &H) -> bool {
    harness.state().workbench.brushing.shaping.waits()
}

fn enter(harness: &mut H) {
    harness.key_press(Key::Enter);
    harness.run();
}

/// What the views show, and what is in the project.
fn shown(harness: &H) -> Option<Image> {
    let drawing = &harness.state().workbench.drawing.summary().drawing;
    drawing.textures.first().map(|t| t.image.clone())
}

fn layer(harness: &H) -> Image {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default").expect("painted");
    set.layers[0].image().unwrap().clone()
}

/// How much paint a layer holds, in texels.
fn much(image: &Image) -> f64 {
    let n = image.size();
    (0..n * n)
        .map(|i| f64::from(image.pixel(i % n, i / n)[3]) / 255.0)
        .sum()
}

#[test]
fn a_rectangle_waits_is_shown_as_paint_and_is_laid_with_enter_in_one_step() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    assert!(waits(&harness));
    let bench = &harness.state().workbench;
    assert_eq!(steps(&harness), 0, "nothing in the project");
    assert!(bench.document().scene().paint().set("Default").is_none());
    let before = shown(&harness).expect("a bare model shows it too");
    let sketch = bench.viewport.sketch().unwrap();
    assert_eq!(sketch.spots.len(), 9, "eight sizes and a turn");
    enter(&mut harness);
    assert!(!waits(&harness));
    let bench = &harness.state().workbench;
    assert_eq!(steps(&harness), 1);
    assert_eq!(bench.document().undo_label(), Some("Paint a shape"));
    assert_eq!(shown(&harness), Some(before), "what was shown is laid");
    let kept = strokes(&harness);
    assert_eq!((kept.len(), kept[0].figures.len()), (1, 1));
    assert!(kept[0].figures[0].view.is_some() && kept[0].dabs.is_empty());
    assert!(much(&layer(&harness)) > 100.0);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    harness.run();
    let doc = harness.state().workbench.document();
    assert!(doc.scene().paint().set("Default").is_none(), "one undo");
}

#[test]
fn esc_delete_and_undo_drop_it_and_leave_the_project_alone() {
    for (key, keys) in [
        (Key::Escape, NONE),
        (Key::Delete, NONE),
        (Key::Backspace, NONE),
        (Key::Z, Modifiers::COMMAND),
    ] {
        let mut harness = with(painting(), ShapeKind::Ellipse);
        let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
        click(&mut harness, a, NONE);
        assert!(!waits(&harness), "a click draws nothing");
        drag(&mut harness, a, b);
        assert!(waits(&harness));
        harness.key_press_modifiers(keys, key);
        harness.run();
        assert!(!waits(&harness), "{key:?}");
        let bench = &harness.state().workbench;
        assert_eq!(steps(&harness), 0);
        assert_eq!(bench.mode, crate::palette::Mode::Paint, "still painting");
        assert!(bench.viewport.sketch().is_none());
        assert_eq!(shown(&harness), None);
    }
}

#[test]
fn the_handles_size_turn_and_move_it() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 15.0, 45.0));
    drag(&mut harness, a, b);
    let was = figure(&harness);
    let middle = a + (b - a) * 0.5;
    // The right side pulled: the left stays.
    let right = egui::pos2(b.x, middle.y);
    drag(&mut harness, right, right + egui::vec2(20.0, 7.0));
    let now = figure(&harness);
    assert!((now.half.x - was.half.x - 10.0).abs() < 0.2, "{now:?}");
    assert!((now.half.y - was.half.y).abs() < 1e-3);
    let left = |f: &Figure| f.centre.x - f.half.x;
    assert!((left(&now) - left(&was)).abs() < 0.1);
    // Its inside: it goes along.
    let inside = middle + egui::vec2(4.0, 3.0);
    drag(&mut harness, inside, inside + egui::vec2(-15.0, 9.0));
    let moved = figure(&harness);
    assert!((moved.centre - now.centre).distance(Vec2::new(-15.0, 9.0)) < 0.1);
    assert_eq!(moved.half, now.half);
    // The handle above it, pulled a quarter of the way round.
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect().min;
    let at = |p: Vec2| view + egui::vec2(p.x, p.y);
    let far = moved.half.y + 26.0;
    let top = at(moved.centre - Vec2::new(0.0, far));
    drag(&mut harness, top, at(moved.centre + Vec2::new(far, 1.0)));
    let turned = figure(&harness);
    assert_eq!(
        turned.turn,
        std::f32::consts::FRAC_PI_2,
        "it stops at a quarter"
    );
    assert_eq!(turned.half, moved.half);
    // It is laid as it is.
    enter(&mut harness);
    assert_eq!(strokes(&harness)[0].figures[0].figure, turned);
}

#[test]
fn from_the_middle_and_with_even_sides() {
    let mut harness = with(painting(), ShapeKind::Ellipse);
    {
        let shape = &mut harness.state_mut().workbench.attributes.brush.shape;
        (shape.from_middle, shape.even) = (true, true);
    }
    let middle = front(&harness, 0.0, 50.0);
    drag(&mut harness, middle, middle + egui::vec2(30.0, 12.0));
    let round = figure(&harness);
    assert!((round.half - Vec2::splat(30.0)).length() < 0.1, "{round:?}");
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect().min;
    let at = view + egui::vec2(round.centre.x, round.centre.y);
    assert!(at.distance(middle) < 0.1);
    // Pulled by one side: still round.
    drag(
        &mut harness,
        middle + egui::vec2(30.0, 0.0),
        middle + egui::vec2(45.0, 0.0),
    );
    let bigger = figure(&harness);
    assert!(
        (bigger.half - Vec2::splat(45.0)).length() < 0.2,
        "{bigger:?}"
    );
    assert!(bigger.centre.distance(round.centre) < 1e-3);
}

#[test]
fn a_row_grows_by_ctrl_wheel_until_its_end_is_pulled_somewhere() {
    let mut harness = with(painting(), ShapeKind::Ellipse);
    let a = front(&harness, -35.0, 60.0);
    drag(&mut harness, a, a + egui::vec2(12.0, 12.0));
    ctrl_wheel(&mut harness, a, true);
    let two = figure(&harness);
    ctrl_wheel(&mut harness, a, true);
    let row = figure(&harness);
    assert_eq!(row.copies, 3);
    // The third goes on past the second.
    assert_eq!((two.copies, two.step), (2, row.step));
    // The last one pulled to the other side.
    let view = harness.get_by_label(crate::VIEWPORT_LABEL).rect().min;
    let place = |f: &Figure, n: u32| {
        let p = f.place(Vec2::ZERO, n);
        view + egui::vec2(p.x, p.y)
    };
    let end = front(&harness, 30.0, 55.0);
    drag(&mut harness, place(&row, 2), end);
    let long = figure(&harness);
    assert!(place(&long, 2).distance(end) < 0.5);
    assert_eq!(long.centre, row.centre);
    // More of them: both ends stay.
    ctrl_wheel(&mut harness, a, true);
    let four = figure(&harness);
    assert_eq!(four.copies, 4);
    assert!(place(&four, 3).distance(end) < 0.5);
    enter(&mut harness);
    // Four patches of paint, as big as each other.
    let kept = &strokes(&harness)[0].figures[0].figure;
    assert_eq!(kept.copies, 4);
    // Down to one, never none.
    for _ in 0..6 {
        ctrl_wheel(&mut harness, a, false);
    }
    let copies = harness.state().workbench.attributes.brush.shape.copies;
    assert_eq!(copies, 1);
}

#[test]
fn a_polygon_is_clicked_and_a_lasso_drawn() {
    let mut harness = with(painting(), ShapeKind::Polygon);
    let corners = [(-25.0, 40.0), (0.0, 75.0), (25.0, 40.0)].map(|(x, z)| front(&harness, x, z));
    for at in corners {
        click(&mut harness, at, NONE);
    }
    assert!(!waits(&harness));
    // One too many, taken back.
    let extra = front(&harness, 0.0, 30.0);
    click(&mut harness, extra, NONE);
    harness.key_press(Key::Backspace);
    harness.run();
    click(&mut harness, corners[0], NONE);
    assert!(waits(&harness), "clicked its first corner again");
    let FigureKind::Polygon(kept) = &figure(&harness).kind else {
        panic!("a polygon")
    };
    assert_eq!(kept.len(), 3);
    enter(&mut harness);
    assert_eq!(strokes(&harness).len(), 1);
    // Enter closes one too.
    for at in corners {
        click(&mut harness, at, NONE);
    }
    enter(&mut harness);
    assert!(waits(&harness));
    harness.key_press(Key::Escape);
    harness.run();

    let mut harness = with(harness, ShapeKind::Lasso);
    let middle = front(&harness, 0.0, 50.0);
    let round = |i: i32| middle + egui::Vec2::angled(i as f32 * 0.1) * 30.0;
    harness.event(Event::PointerMoved(round(0)));
    harness.step();
    let press = |h: &mut H, at: Pos2, pressed: bool| {
        h.event(Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: NONE,
        });
        h.step();
    };
    press(&mut harness, round(0), true);
    for i in 1..=60 {
        harness.event(Event::PointerMoved(round(i)));
        if i % 3 == 0 {
            harness.step();
        }
    }
    press(&mut harness, round(60), false);
    harness.run();
    let lasso = figure(&harness);
    assert!((lasso.half - Vec2::splat(30.0)).length() < 1.0, "{lasso:?}");
    let FigureKind::Polygon(line) = &lasso.kind else {
        panic!("a polygon")
    };
    assert!((12..60).contains(&line.len()), "simpler: {}", line.len());
    enter(&mut harness);
    assert_eq!(strokes(&harness).len(), 2);
}

#[test]
fn an_outline_is_the_brush_s_own_and_both_uses_two_colours() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    {
        let brush = &mut harness.state_mut().workbench.attributes.brush;
        brush.shape.lays = ShapeLays::Both;
        brush.brush.radius = 4.0;
        brush.brush.color = [200, 30, 30, 255];
        brush.second_color = [20, 40, 220, 255];
    }
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    enter(&mut harness);
    let kept = strokes(&harness);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].color, [200, 30, 30, 255]);
    assert_eq!(kept[1].color, [20, 40, 220, 255]);
    assert!(kept[0].figures.len() == 1 && kept[0].dabs.is_empty());
    assert!(kept[1].figures.is_empty() && kept[1].dabs.len() > 20);
    // Its dabs go round it: near each corner and along each side.
    for (x, z) in [(-25.0, 70.0), (20.0, 70.0), (20.0, 40.0), (-25.0, 40.0)] {
        let near = |d: &paint::DabRecord| (d.at.x - x).hypot(d.at.z - z) < 4.0;
        assert!(kept[1].dabs.iter().any(near), "{x} {z}");
    }
    assert_eq!(steps(&harness), 1);
    // Only the outline: one stroke.
    let shape = &mut harness.state_mut().workbench.attributes.brush.shape;
    shape.lays = ShapeLays::Outline;
    drag(&mut harness, a, b);
    enter(&mut harness);
    assert_eq!(strokes(&harness).len(), 3);
}

#[test]
fn it_paints_what_a_stroke_would() {
    let shape = |harness: &mut H| {
        let (a, b) = (front(harness, -25.0, 70.0), front(harness, 20.0, 40.0));
        drag(harness, a, b);
        enter(harness);
    };
    // Mirrored: a second one, through the reflected view.
    let mut harness = with(painting(), ShapeKind::Rectangle);
    harness.state_mut().workbench.attributes.brush.mirror_on = true;
    let (a, b) = (front(&harness, -40.0, 70.0), front(&harness, -20.0, 40.0));
    drag(&mut harness, a, b);
    enter(&mut harness);
    assert_eq!(strokes(&harness)[0].figures.len(), 2);
    let both = much(&layer(&harness));

    let mut harness = with(painting(), ShapeKind::Rectangle);
    drag(&mut harness, a, b);
    enter(&mut harness);
    let one = much(&layer(&harness));
    assert!((both / one - 2.0).abs() < 0.03, "{both} {one}");

    // Erasing takes the same away again.
    harness.state_mut().workbench.attributes.brush.brush.kind = BrushKind::Erase;
    drag(&mut harness, a, b);
    enter(&mut harness);
    assert!(much(&layer(&harness)) < one * 0.06);
    assert_eq!(
        harness.state().workbench.document().undo_label(),
        Some("Erase a shape")
    );

    // A locked layer keeps what is see-through: nothing is painted there.
    let mut harness = with(painting(), ShapeKind::Rectangle);
    shape(&mut harness);
    let full = much(&layer(&harness));
    {
        let bench = &mut harness.state_mut().workbench;
        let set = bench.document().scene().paint().set("Default").unwrap();
        let mut set = (**set).clone();
        set.layers[0].locked = true;
        bench
            .document_mut()
            .execute(scene::Command::SetTextureSet {
                material: "Default".into(),
                set: Some(set),
            })
            .unwrap();
        bench.attributes.brush.brush.color = [1, 2, 3, 255];
        bench.attributes.brush.shape.kind = ShapeKind::Ellipse;
    }
    harness.run();
    let (a, b) = (front(&harness, -45.0, 90.0), front(&harness, 45.0, 10.0));
    drag(&mut harness, a, b);
    enter(&mut harness);
    assert!((much(&layer(&harness)) - full).abs() < 1.0);
    assert!(strokes(&harness)[1].locked);
}

#[test]
fn it_paints_a_mask_and_the_realism_channels() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    enter(&mut harness);
    {
        let bench = &mut harness.state_mut().workbench;
        let set = bench.document().scene().paint().set("Default").unwrap();
        let mut set = (**set).clone();
        set.realism = true;
        set.layers[0].mask = paint::Mask::new(set.size, false);
        bench
            .document_mut()
            .execute(scene::Command::SetTextureSet {
                material: "Default".into(),
                set: Some(set),
            })
            .unwrap();
    }
    harness.run();
    drag(&mut harness, a, b);
    enter(&mut harness);
    let read = |h: &H| {
        let doc = h.state().workbench.document();
        doc.scene().paint().set("Default").unwrap().layers[0].clone()
    };
    let rough = read(&harness);
    let Some(paint::ChannelPart::Paint(image)) = rough.channels.get(paint::Channel::Roughness)
    else {
        panic!("roughness painted")
    };
    assert!(much(image) > 100.0);
    // The mask chosen: the shape goes on that.
    let bench = &mut harness.state_mut().workbench;
    bench.paint_layers.choose("Default", vec![0], true);
    harness.run();
    drag(&mut harness, a, b);
    enter(&mut harness);
    let masked = read(&harness);
    assert_eq!(masked.strokes.len(), rough.strokes.len());
    assert_eq!(masked.mask.unwrap().strokes.len(), 1);
}

#[test]
fn it_waits_where_it_is_while_the_view_is_turned() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    let before = shown(&harness);
    let was = figure(&harness);
    let navigator = harness.state_mut().workbench.viewport.navigator_mut();
    let size = Vec2::new(900.0, 600.0);
    navigator.drag(tools::DragKind::Orbit, Vec2::new(90.0, -30.0), size);
    harness.run();
    harness.run();
    assert_eq!(figure(&harness), was);
    assert_eq!(shown(&harness), before, "the same paint");
    // Its middle is taken hold of where it is now, and follows the mouse on
    // its own flat.
    let bench = &harness.state().workbench;
    let sketch = bench.viewport.sketch().unwrap();
    let Some((crate::shape_handles::Shown::World(top), ..)) = sketch.spots.first() else {
        panic!("handles")
    };
    let at = on_screen(&harness, *top);
    hover(&mut harness, at, NONE);
    let lit = harness.state().workbench.viewport.sketch().unwrap();
    assert_eq!(lit.spots.iter().filter(|s| s.2).count(), 1);
    enter(&mut harness);
    assert_eq!(shown(&harness), before);
}

#[test]
fn another_tool_or_the_next_shape_lays_the_one_that_waits() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -48.0, 95.0), front(&harness, -30.0, 80.0));
    let (c, d) = (front(&harness, 20.0, 35.0), front(&harness, 45.0, 8.0));
    drag(&mut harness, a, b);
    drag(&mut harness, c, d);
    assert_eq!(strokes(&harness).len(), 1, "{}", note(&harness));
    assert!(waits(&harness), "and the next waits");
    // The smudge brush taken up: laid as it was shown.
    harness.key_press(Key::Num5);
    harness.run();
    assert!(!waits(&harness));
    let kept = strokes(&harness);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[1].kind, BrushKind::Paint);
    let brush = harness.state().workbench.attributes.brush;
    assert_eq!(
        (brush.tool, brush.brush.kind),
        (PaintTool::Brush, BrushKind::Smudge)
    );
}

#[test]
fn a_shape_in_the_uv_editor_lies_flat_on_the_texture() {
    let mut harness = with(painting_in_the_editor(), ShapeKind::Ellipse);
    let t = cube_surface(&harness).triangles()[0];
    let middle = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let a = on_editor(&harness, middle);
    drag(
        &mut harness,
        a - egui::vec2(12.0, 8.0),
        a + egui::vec2(12.0, 8.0),
    );
    assert!(waits(&harness), "{}", note(&harness));
    assert!(harness.state().workbench.uv_editor.sketch().is_some());
    let round = figure(&harness);
    assert!((round.centre - Vec2::new(middle.x, 1.0 - middle.y)).length() < 1e-3);
    enter(&mut harness);
    let kept = strokes(&harness);
    assert!(kept[0].figures[0].view.is_none());
    let size = layer(&harness).size() as f32;
    let area = std::f32::consts::PI * round.half.x * round.half.y * size * size;
    let painted = much(&layer(&harness)) as f32;
    assert!((painted / area - 1.0).abs() < 0.05, "{painted} {area}");
}

#[test]
fn a_shape_beside_the_model_says_so_and_waits() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let at = rect.right_top() + egui::vec2(-60.0, 130.0);
    drag(&mut harness, at, at + egui::vec2(30.0, 30.0));
    assert!(
        note(&harness).contains("beside the model"),
        "{}",
        note(&harness)
    );
    enter(&mut harness);
    assert!(waits(&harness));
    assert_eq!(steps(&harness), 0);
}

#[test]
fn a_new_texture_size_lays_shapes_and_lines_again_crisp() {
    let mut harness = with(painting(), ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    enter(&mut harness);
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    doc.set_selection([cube]);
    let set = doc.scene().paint().set("Default").unwrap().clone();
    let surface = cube_surface(&harness);
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let bigger = paint::resize::resized(&set, set.size * 4, &[shape]).unwrap();
    let image = bigger.layers[0].image().unwrap();
    let ratio = much(image) / much(set.layers[0].image().unwrap()) / 16.0;
    assert!((ratio - 1.0).abs() < 0.01, "{ratio}");
    // Its edge is still a texel wide: hardly any texel is part covered.
    let n = image.size();
    let part = (0..n * n)
        .filter(|i| (6..250).contains(&image.pixel(i % n, i / n)[3]))
        .count() as f64;
    assert!(part / much(image).sqrt() < 8.0, "{part}");
}

#[test]
fn command_search_and_the_buttons_find_every_kind() {
    let mut harness = painting();
    for kind in ShapeKind::ALL {
        let name = format!("Paint shape: {}", kind.name());
        let mut entries = Vec::new();
        harness.state().workbench.paint_entries(&mut entries);
        let entry = entries.iter().find(|e| e.name == name).expect("an entry");
        let crate::command_search::SearchAction::Paint(what) = entry.action else {
            panic!("a paint entry")
        };
        let ctx = harness.ctx.clone();
        harness.state_mut().workbench.run_paint_entry(what, &ctx);
        harness.run();
        let brush = harness.state().workbench.attributes.brush;
        assert_eq!((brush.tool, brush.shape.kind), (PaintTool::Shapes, kind));
    }
    // The buttons of the bar lay and drop it.
    let mut harness = with(harness, ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    for (button, count) in [("Drop it", 0), ("Lay it", 1)] {
        drag(&mut harness, a, b);
        let bar = harness.get_by_label("Brush bar").rect();
        harness
            .query_all_by_label(button)
            .find(|n| bar.contains_rect(n.rect()))
            .expect("in the bar")
            .click();
        harness.run();
        assert!(!waits(&harness), "{button}: {}", note(&harness));
        assert_eq!(steps(&harness), count);
    }
}

/// Presses, drags, keys and settings in any order: never a panic, and
/// nothing in the project but what was laid.
#[test]
fn fuzz_shapes_and_lines_in_any_order() {
    let mut harness = painting();
    let rect = harness.get_by_label(crate::VIEWPORT_LABEL).rect();
    let mut n = 11u32;
    let mut next = move |most: u32| {
        n = n.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (n >> 9) % most
    };
    for _ in 0..160 {
        let mut spot = || {
            let t = egui::vec2(next(1000) as f32, next(1000) as f32) / 1000.0;
            rect.lerp_inside(egui::vec2(0.1, 0.15) + t * 0.75)
        };
        let (a, b) = (spot(), spot());
        match next(12) {
            0..=3 => drag(&mut harness, a, b),
            4 => click(&mut harness, a, NONE),
            5 => click(&mut harness, a, Modifiers::SHIFT),
            6 => enter(&mut harness),
            7 => {
                let key = [Key::Escape, Key::Backspace, Key::Num1, Key::Num4][next(4) as usize];
                harness.key_press(key);
                harness.run();
                harness.state_mut().workbench.mode = crate::palette::Mode::Paint;
            }
            8 => ctrl_wheel(&mut harness, a, next(2) == 0),
            9 => {
                harness.key_press_modifiers(Modifiers::COMMAND, Key::Z);
                harness.run();
            }
            10 => {
                let kind = ShapeKind::ALL[next(4) as usize];
                let brush = &mut harness.state_mut().workbench.attributes.brush;
                brush.choose_shapes(Some(kind));
                brush.shape.lays = ShapeLays::ALL[next(3) as usize];
                brush.shape.corner = next(5) as f32 / 4.0;
                brush.shape.soft = next(5) as f32 / 4.0;
                brush.shape.even = next(2) == 0;
                brush.shape.from_middle = next(2) == 0;
                brush.mirror_on = next(4) == 0;
                harness.run();
            }
            _ => hover(&mut harness, a, Modifiers::SHIFT),
        }
        let doc = harness.state().workbench.document();
        if let Some(set) = doc.scene().paint().set("Default") {
            assert!(set.is_valid());
        }
    }
}

/// Found in round 8: a shape waiting on a bare object showed on every other
/// one with the standard material too, until it was laid (decision 0232
/// gives the object its own then).
#[test]
fn a_waiting_shape_shows_only_on_the_object_it_lies_on() {
    let mut harness = painting();
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    let ball = scene::PrimitiveKind::Sphere.standard();
    doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(ball)))
        .unwrap();
    let ball = doc.selection()[0];
    // Out of the way of the cube's front.
    let aside = scene::Transform {
        position: Vec3::new(0.0, 400.0, 0.0),
        ..Default::default()
    };
    doc.execute(scene::Command::SetTransforms(vec![(ball, aside)]))
        .unwrap();
    let mut harness = with(harness, ShapeKind::Rectangle);
    let (a, b) = (front(&harness, -25.0, 70.0), front(&harness, 20.0, 40.0));
    drag(&mut harness, a, b);
    assert!(waits(&harness));
    let painted = |harness: &H, id| {
        let drawing = &harness.state().workbench.drawing.summary().drawing;
        let item = drawing.items.iter().find(|i| i.id == id).unwrap();
        let key = item.textures.first().copied().unwrap_or(0);
        let texture = drawing.textures.iter().find(|t| t.key == key);
        let red = |t: &crate::PaintedTexture| {
            let n = t.image.size();
            let first = t.image.pixel(0, 0);
            (0..n * n).any(|i| t.image.pixel(i % n, i / n)[..3] != first[..3])
        };
        texture.is_some_and(red)
    };
    assert!(painted(&harness, cube));
    assert!(!painted(&harness, ball), "the ball stays bare");
    enter(&mut harness);
    assert!(painted(&harness, cube) && !painted(&harness, ball));
}
