//! Leaves that grow from the stroke (decision 0351) in the real workbench:
//! on the model, in the UV Editor, mirrored, along lines and round shapes,
//! with a pen, painted again from what is kept, and the settings for them.

use super::brushing_tests::{on_screen, painting, stroke};
use super::line_tests::{click, hover, strokes};
use super::paint_layers_tests::press;
use super::tests::State;
use super::uv_brushing_tests::{cube_surface, on_editor, painting_in_the_editor};
use crate::PenState;
use crate::attributes::BrushSettings;
use crate::brush_bar::built_in;
use egui::{Event, Modifiers, PointerButton, vec2};
use egui_kittest::kittest::Queryable;
use glam::{Vec2, Vec3};
use paint::{BrushKind, Form, Grow, Image, Side, Sprout, StrokeRecord, Tip, Vary};
use sculpt::alpha::Made;
use std::sync::Arc;

type H = egui_kittest::Harness<'static, State>;

fn brush(harness: &mut H) -> &mut BrushSettings {
    &mut harness.state_mut().workbench.attributes.brush
}

/// Takes the ready brush Leaves, small enough for a stroke on the cube.
fn take_leaves(harness: &mut H) {
    let settings = brush(harness);
    let leaves = built_in().into_iter().find(|b| b.name == "Leaves").unwrap();
    leaves.apply(settings);
    settings.brush.radius = 11.0;
    settings.brush.color = [70, 130, 60, 255];
    harness.run();
}

fn layer(harness: &H) -> Image {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default").unwrap();
    set.layers[0].image().unwrap().clone()
}

fn share_apart(a: &Image, b: &Image) -> f32 {
    let n = a.size();
    let (mut off, mut all) = (0u32, 0u32);
    for i in 0..n * n {
        let (p, q) = (a.pixel(i % n, i / n), b.pixel(i % n, i / n));
        all += u32::from(p[3] > 0 || q[3] > 0);
        off += u32::from((0..4).any(|c| p[c].abs_diff(q[c]) > 24));
    }
    off as f32 / all.max(1) as f32
}

/// The cube's own surface.
fn cube() -> paint::PaintSurface {
    paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh())
}

/// The strokes painted again at `size`.
fn again(harness: &H, size: u32) -> Image {
    let surface = cube();
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    paint::resize::repaint(&strokes(harness), size, &shape).unwrap()
}

fn across(harness: &mut H) {
    let from = on_screen(harness, Vec3::new(-30.0, -50.0, 40.0));
    let to = on_screen(harness, Vec3::new(30.0, -50.0, 60.0));
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

fn count(stroke: &StrokeRecord, sprout: Sprout) -> usize {
    let own = stroke.dabs.iter().filter(|d| !d.mirrored);
    own.filter(|d| d.sprout == sprout).count()
}

#[test]
fn leaves_grow_from_both_sides_of_a_stroke_with_their_feet_on_it() {
    let mut harness = painting();
    take_leaves(&mut harness);
    across(&mut harness);
    let laid = Arc::clone(&strokes(&harness)[0]);
    assert!(laid.dabs.len() > 7, "{}", laid.dabs.len());
    let (left, right) = (count(&laid, Sprout::Left), count(&laid, Sprout::Right));
    assert!(left.abs_diff(right) <= 1 && left > 2, "{left} {right}");
    assert!(count(&laid, Sprout::Over) > 0);
    assert_eq!(
        (count(&laid, Sprout::End), count(&laid, Sprout::None)),
        (1, 0)
    );
    // Each foot on the line stroked, the last at its end.
    for dab in &laid.dabs {
        let t = (dab.at.x + 30.0) / 60.0;
        assert!((dab.at.z - 40.0 - 20.0 * t).abs() < 0.5, "{}", dab.at);
    }
    let last = laid.dabs.last().unwrap();
    assert_eq!(last.sprout, Sprout::End);
    let end = Vec3::new(30.0, -50.0, 60.0);
    assert!(last.at.distance(end) < 1.0, "{}", last.at);
    assert!(last.way.dot(Vec3::new(3.0, 0.0, 1.0).normalize()) > 0.99);
    // One undo step for all of it.
    harness.state_mut().workbench.document_mut().undo();
    harness.run();
    assert!(strokes(&harness).is_empty());
}

#[test]
fn what_is_kept_paints_the_same_leaves_again_at_any_size() {
    for alignment in paint::Alignment::ALL {
        for mirror in [false, true] {
            let mut harness = painting();
            take_leaves(&mut harness);
            let settings = brush(&mut harness);
            settings.brush.alignment = alignment;
            settings.mirror_on = mirror;
            across(&mut harness);
            let was = layer(&harness);
            let what = format!("{alignment:?} {mirror}");
            let off = share_apart(&was, &again(&harness, was.size()));
            // (Seen from the camera, a dab beside the stroke comes back a hair
            // smaller or larger, scattered ones as well: it is seen straight
            // on then. Changing the texture's size takes those spots from the
            // picture.)
            let most = match alignment {
                paint::Alignment::Camera => 0.12,
                _ => 0.02,
            };
            assert!(off < most, "{what}: {off}");
            // Twice as fine: paint in the same places.
            let fine = again(&harness, was.size() * 2);
            let (mut both, mut one) = (0u32, 0u32);
            for y in 0..was.size() {
                for x in 0..was.size() {
                    let a = was.pixel(x, y)[3] > 200;
                    let b = fine.pixel(x * 2 + 1, y * 2 + 1)[3] > 200;
                    both += u32::from(a && b);
                    one += u32::from(a != b);
                }
            }
            assert!(both > 300 && one * 6 < both, "{what}: {one} of {both}");
            let laid = Arc::clone(&strokes(&harness)[0]);
            assert_eq!(laid.dabs.iter().any(|d| d.mirrored), mirror, "{what}");
        }
    }
}

#[test]
fn the_other_side_has_the_same_leaves_the_other_way_round() {
    let mut harness = painting();
    take_leaves(&mut harness);
    brush(&mut harness).mirror_on = true;
    // Up the right half of the front; the mirror is across X.
    let from = on_screen(&harness, Vec3::new(22.0, -50.0, 20.0));
    let to = on_screen(&harness, Vec3::new(22.0, -50.0, 75.0));
    stroke(
        &mut harness,
        from,
        to,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let laid = Arc::clone(&strokes(&harness)[0]);
    for pair in laid.dabs.chunks(2) {
        assert_eq!(pair[0].sprout, pair[1].sprout);
        assert!((pair[0].at.x + pair[1].at.x).abs() < 1e-2);
    }
    // What is painted is its own mirror image on the shape.
    let surface = cube();
    let image = layer(&harness);
    let n = image.size() as f32;
    let paint_at = |x: f32, z: f32| {
        let (t, w) = surface.closest(Vec3::new(x, -50.0, z), &[0]).unwrap();
        let t = &surface.triangles()[t];
        let uv = t.uvs[0] * w[0] + t.uvs[1] * w[1] + t.uvs[2] * w[2];
        image.pixel((uv.x * n) as u32, ((1.0 - uv.y) * n) as u32)[3]
    };
    let (mut same, mut other) = (0, 0);
    for i in 0..80 {
        for j in 0..90 {
            let (x, z) = (1.0 + i as f32 * 0.6, 5.0 + j as f32);
            let (a, b) = (paint_at(x, z) > 127, paint_at(-x, z) > 127);
            same += u32::from(a && b);
            other += u32::from(a != b);
        }
    }
    assert!(same > 200 && other * 8 < same, "{other} beside {same}");
}

#[test]
fn a_tap_is_one_leaf_and_a_shaky_one_too() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    // Come from the left: it points right.
    hover(&mut harness, at - vec2(40.0, 0.0), Modifiers::NONE);
    for n in 1..=10 {
        hover(
            &mut harness,
            at - vec2(40.0 - 4.0 * n as f32, 0.0),
            Modifiers::NONE,
        );
    }
    click(&mut harness, at, Modifiers::NONE);
    stroke(
        &mut harness,
        at,
        at + vec2(4.0, 1.0),
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let laid = strokes(&harness);
    for one in &laid {
        assert_eq!(one.dabs.len(), 1);
        assert_eq!(one.dabs[0].sprout, Sprout::End);
    }
    assert!(laid[0].dabs[0].way.x > 0.9, "{}", laid[0].dabs[0].way);
}

#[test]
fn a_line_of_leaves_is_shown_as_it_is_laid_and_ends_in_one_leaf() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let a = on_screen(&harness, Vec3::new(-30.0, -50.0, 40.0));
    let b = on_screen(&harness, Vec3::new(30.0, -50.0, 60.0));
    click(&mut harness, a, Modifiers::NONE);
    hover(&mut harness, b, Modifiers::SHIFT);
    let picture = |h: &H| {
        let drawing = &h.state().workbench.drawing.summary().drawing;
        drawing.textures[0].image.clone()
    };
    assert!(harness.state().workbench.brushing.trial.is_shown());
    let shown = picture(&harness);
    click(&mut harness, b, Modifiers::SHIFT);
    assert_eq!(picture(&harness), shown);
    let line = Arc::clone(&strokes(&harness)[1]);
    assert_eq!(count(&line, Sprout::End), 1);
    assert_eq!(line.dabs.last().unwrap().sprout, Sprout::End);
    assert!(count(&line, Sprout::Left) > 1 && count(&line, Sprout::Right) > 1);
    for dab in &line.dabs {
        let t = (dab.at.x + 30.0) / 60.0;
        assert!((dab.at.z - 40.0 - 20.0 * t).abs() < 0.7, "{}", dab.at);
    }
    let was = layer(&harness);
    assert!(share_apart(&was, &again(&harness, was.size())) < 0.02);
}

#[test]
fn leaves_grow_in_the_uv_editor() {
    for mirror in [false, true] {
        let mut harness = painting_in_the_editor();
        take_leaves(&mut harness);
        brush(&mut harness).brush.radius = 12.0;
        brush(&mut harness).mirror_on = mirror;
        let t = cube_surface(&harness).triangles()[0];
        let middle = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
        let from = on_editor(&harness, middle);
        let to = from + vec2(40.0, 18.0);
        stroke(
            &mut harness,
            from,
            to,
            Modifiers::NONE,
            PointerButton::Primary,
        );
        let laid = Arc::clone(&strokes(&harness)[0]);
        assert_eq!(count(&laid, Sprout::End), 1);
        assert!(count(&laid, Sprout::Left) > 0 && count(&laid, Sprout::Right) > 0);
        let way = laid.dabs[0].way.truncate();
        for dab in laid.dabs.iter().filter(|d| !d.mirrored) {
            let by = dab.at.truncate() - middle;
            assert!(by.perp_dot(Vec2::new(way.x, -way.y)).abs() < 0.004, "{by}");
        }
        let was = layer(&harness);
        assert!(share_apart(&was, &again(&harness, was.size())) < 0.01);
    }
}

#[test]
fn a_pen_makes_leaves_smaller_and_their_feet_stay() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let settings = brush(&mut harness);
    settings.size_pressure.on = true;
    settings.size_pressure.least = 0.2;
    settings.brush.form.vary = Vary::default();
    let pen = |pressure: f32| PenState {
        pressure,
        tilt: None,
        eraser: false,
    };
    for pressure in [0.9, 0.2] {
        let hand = pen(pressure);
        let bench = &mut harness.state_mut().workbench;
        bench.set_tablet_readings(vec![hand], Some(hand));
        across(&mut harness);
        let up = pen(0.0);
        let bench = &mut harness.state_mut().workbench;
        bench.set_tablet_readings(vec![up], Some(up));
        harness.run();
    }
    let laid = strokes(&harness);
    let radius = |s: &StrokeRecord| s.dabs[1].radius;
    assert!(radius(&laid[1]) < radius(&laid[0]) * 0.75);
    for stroke in &laid {
        for dab in &stroke.dabs {
            let t = (dab.at.x + 30.0) / 60.0;
            assert!((dab.at.z - 40.0 - 20.0 * t).abs() < 0.5, "{}", dab.at);
        }
        // Lifted, the last leaf isn't a speck.
        let last = stroke.dabs.last().unwrap();
        assert_eq!(last.sprout, Sprout::End);
        assert!(last.radius > radius(stroke) * 0.5, "{}", last.radius);
    }
}

#[test]
fn leaves_erase_and_grow_along_a_smoothed_stroke() {
    let mut harness = painting();
    across(&mut harness);
    let whole = layer(&harness);
    take_leaves(&mut harness);
    let settings = brush(&mut harness);
    settings.brush.kind = BrushKind::Erase;
    settings.smoothing_on = true;
    across(&mut harness);
    let left = layer(&harness);
    assert_ne!(whole, left);
    let laid = Arc::clone(&strokes(&harness)[1]);
    assert_eq!(laid.kind, BrushKind::Erase);
    let last = laid.dabs.last().unwrap();
    assert_eq!((last.sprout, count(&laid, Sprout::End)), (Sprout::End, 1));
    assert!(
        last.at.distance(Vec3::new(30.0, -50.0, 60.0)) < 1.5,
        "{}",
        last.at
    );
}

#[test]
fn a_shape_drawn_round_with_leaves_has_no_end() {
    use crate::attributes::PaintTool;
    let mut harness = painting();
    take_leaves(&mut harness);
    let settings = brush(&mut harness);
    settings.tool = PaintTool::Shapes;
    settings.shape.lays = crate::attributes::ShapeLays::Outline;
    harness.run();
    let from = on_screen(&harness, Vec3::new(-28.0, -50.0, 25.0));
    let to = on_screen(&harness, Vec3::new(28.0, -50.0, 75.0));
    stroke(
        &mut harness,
        from,
        to,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    harness.key_press(egui::Key::Enter);
    harness.run();
    let laid = strokes(&harness);
    let round = laid.last().expect("the outline is laid");
    assert!(round.dabs.len() > 12, "{}", round.dabs.len());
    assert_eq!(count(round, Sprout::End), 0);
    assert!(count(round, Sprout::Over) > 0);
}

#[test]
fn ctrl_and_a_left_drag_changes_how_far_they_lean() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    let drag = |h: &mut H, by: f32| {
        let to = at + vec2(0.0, by);
        stroke(h, at, to, Modifiers::COMMAND, PointerButton::Primary);
    };
    let lean = |h: &mut H| brush(h).brush.form.grow.unwrap().lean;
    drag(&mut harness, -40.0);
    assert_eq!(lean(&mut harness), 70.0);
    drag(&mut harness, 100.0);
    assert_eq!(lean(&mut harness), 20.0);
    // No further than straight out, nor back.
    drag(&mut harness, -200.0);
    assert_eq!(lean(&mut harness), 90.0);
    assert_eq!(brush(&mut harness).brush.form.angle, 0.0);
}

#[test]
fn the_settings_are_there_for_pictures_only_and_closed_until_opened() {
    let mut harness = super::paint_layers_tests::painting_the_cube();
    assert!(harness.query_by_label("Growing").is_none(), "a round brush");
    take_leaves(&mut harness);
    assert!(harness.query_by_label("Growing").is_some());
    assert!(harness.query_by_label("Growing lean").is_none(), "closed");
    // The way it lies is the growing section's to say.
    assert!(harness.query_by_label("Brush angle").is_none());
    press(&mut harness, "Growing");
    for name in ["Growing side", "Growing lean", "Growing on top"] {
        assert!(harness.query_by_label(name).is_some(), "{name}");
    }
    // Off: the scattered leaves as they were before there was any growing.
    press(&mut harness, "Growing from the stroke");
    assert!(harness.query_by_label("Growing lean").is_none());
    assert!(harness.query_by_label("Brush angle").is_some());
    let scattered = Form {
        vary: Vary {
            size: 0.4,
            angle: 0.4,
            place: 0.45,
            hue: 0.04,
            saturation: 0.12,
            lightness: 0.14,
            ..Vary::default()
        },
        ..Form::default()
    };
    assert_eq!(brush(&mut harness).brush.form, scattered);
    across(&mut harness);
    let laid = strokes(&harness);
    let last = laid.last().unwrap();
    assert!(last.dabs.iter().all(|d| d.sprout == Sprout::None));
    // And on again.
    press(&mut harness, "Growing from the stroke");
    assert_eq!(brush(&mut harness).brush.form.grow, Some(Grow::default()));
}

#[test]
fn pictures_of_what_doesnt_grow_lie_on_the_stroke_again() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let settings = brush(&mut harness);
    settings.brush.form.grow = Some(Grow {
        side: Side::Left,
        ..Grow::default()
    });
    let of = |made: Made| fileio::preset::TipRef::Made(made.index());
    settings.take_picture(of(Made::Grass));
    assert!(settings.brush.form.grow.is_some());
    settings.take_picture(fileio::preset::TipRef::Own(12));
    assert!(settings.brush.form.grow.is_some());
    settings.take_picture(of(Made::Rivet));
    assert!(settings.brush.form.grow.is_none());
    assert_eq!(settings.brush.tip, Tip::Picture);
}

#[test]
fn the_ring_shows_a_leaf_on_each_side_from_the_pointer() {
    let mut harness = painting();
    take_leaves(&mut harness);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    let mut ring = |side: Side| {
        let grow = Grow {
            side,
            ..Grow::default()
        };
        brush(&mut harness).brush.form.grow = Some(grow);
        harness.event(Event::PointerMoved(at - vec2(30.0, 0.0)));
        harness.step();
        for n in 0..6 {
            let on = at - vec2(30.0 - 6.0 * n as f32, 0.0);
            harness.event(Event::PointerMoved(on));
            harness.step();
        }
        harness.run();
        harness
            .state()
            .workbench
            .viewport
            .paint_ring()
            .cloned()
            .unwrap()
    };
    let (both, left, right) = (ring(Side::Both), ring(Side::Left), ring(Side::Right));
    let spread = |r: &crate::viewport::PaintRing| {
        let points = r.edge.iter().flatten().map(|p| p.z - r.middle.z);
        points.fold((0.0f32, 0.0f32), |(lo, hi), z| (lo.min(z), hi.max(z)))
    };
    let ((_, up), (down, _)) = (spread(&left), spread(&right));
    assert!(up > 3.0 && down < -3.0, "{up} {down}");
    assert!(spread(&left).0 > down * 0.4 && spread(&right).1 < up * 0.4);
    let (lo, hi) = spread(&both);
    assert!(
        (lo - down).abs() < 0.8 && (hi - up).abs() < 0.8,
        "{lo} {hi}"
    );
}

#[test]
fn leaves_grow_on_a_mask_too() {
    let mut harness = super::paint_layers_tests::painting_the_cube();
    across(&mut harness);
    press(&mut harness, "Add black mask");
    take_leaves(&mut harness);
    across(&mut harness);
    let doc = harness.state().workbench.document();
    let set = Arc::clone(doc.scene().paint().set("Default").unwrap());
    let mask = set.layers[0].mask.as_ref().expect("a mask");
    let laid = mask.strokes.last().unwrap();
    assert_eq!(count(laid, Sprout::End), 1);
    assert!(count(laid, Sprout::Left) > 1 && count(laid, Sprout::Right) > 1);
    let shape = cube();
    let shape = paint::follow::Shape {
        id: 1,
        surface: &shape,
        slots: &[0],
    };
    let again = paint::resize::repaint(&mask.strokes, mask.image.size(), &shape).unwrap();
    let n = again.size();
    let white = (0..n * n).filter(|i| again.pixel(i % n, i / n)[3] > 200);
    let (mut on, mut all) = (0, 0);
    for i in white {
        all += 1;
        on += u32::from(mask.image.pixel(i % n, i / n)[0] > 40);
    }
    assert!(all > 300 && on * 10 > all * 9, "{on} of {all}");
}
