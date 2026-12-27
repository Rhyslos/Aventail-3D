//! Strokes that follow the hand (decision 0337), in the real workbench:
//! every place the mouse was, the pen that began the stroke, smoothing's
//! last stretch, and paint showing in the same picture.

use super::brushing_tests::{on_screen, painting, stroke};
use super::tests::State;
use crate::PenState;
use egui::{Event, Modifiers, PointerButton, Pos2, TouchPhase, vec2};
use glam::Vec3;
use paint::{DabRecord, Image, Tip};

type H = egui_kittest::Harness<'static, State>;

fn started(radius: f32) -> H {
    let mut harness = painting();
    let brush = &mut harness.state_mut().workbench.attributes.brush;
    brush.brush.radius = radius;
    brush.brush.hardness = 0.95;
    harness.run();
    harness
}

/// An event of the next frame (with `Harness::event`, each has a frame of
/// its own).
fn tell(harness: &mut H, event: Event) {
    harness.input_mut().events.push(event);
}

fn button(harness: &mut H, pos: Pos2, pressed: bool) {
    tell(
        harness,
        Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        },
    );
}

/// Presses at the path's first place, goes along it with `each` places a
/// frame, and lets go at its end.
fn along(harness: &mut H, path: &[Pos2], each: usize) {
    tell(harness, Event::PointerMoved(path[0]));
    harness.step();
    button(harness, path[0], true);
    harness.step();
    for places in path[1..].chunks(each) {
        for at in places {
            tell(harness, Event::PointerMoved(*at));
        }
        harness.step();
    }
    button(harness, path[path.len() - 1], false);
    harness.run();
}

fn layer(harness: &H) -> Image {
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default").unwrap();
    set.layers.last().unwrap().image().unwrap().clone()
}

/// The last stroke's dabs, and none if nothing was painted.
fn dabs(harness: &H) -> Vec<DabRecord> {
    let doc = harness.state().workbench.document();
    doc.scene()
        .paint()
        .set("Default")
        .and_then(|set| set.layers.last()?.strokes.last().map(|s| s.dabs.clone()))
        .unwrap_or_default()
}

fn pen(pressure: f32) -> PenState {
    PenState {
        pressure,
        tilt: None,
        eraser: false,
    }
}

/// How the tablet tells: every reading since the last frame, and the last.
fn tells(harness: &mut H, pressures: &[f32]) {
    let readings: Vec<PenState> = pressures.iter().map(|p| pen(*p)).collect();
    let now = readings.last().copied();
    let bench = &mut harness.state_mut().workbench;
    bench.set_tablet_readings(readings, now);
}

/// How many texels are painted in one and not in the other.
fn apart(a: &Image, b: &Image) -> (usize, usize) {
    let n = a.size();
    let mut out = (0, 0);
    for i in 0..n * n {
        let (p, q) = (
            a.pixel(i % n, i / n)[3] > 127,
            b.pixel(i % n, i / n)[3] > 127,
        );
        out.0 += usize::from(p != q);
        out.1 += usize::from(p || q);
    }
    out
}

/// Three loops over the cube's front.
fn coil(harness: &H, places: usize) -> Vec<Pos2> {
    (0..=places)
        .map(|i| {
            let a = i as f32 / places as f32;
            let t = a * 3.0 * std::f32::consts::TAU;
            let at = Vec3::new(
                -20.0 + 40.0 * a + 14.0 * t.sin(),
                -50.0,
                50.0 + 20.0 * t.cos(),
            );
            on_screen(harness, at)
        })
        .collect()
}

#[test]
fn a_fast_stroke_goes_through_every_place_the_mouse_was() {
    let paint = |each: usize| {
        let mut harness = started(6.0);
        let path = coil(&harness, 360);
        along(&mut harness, &path, each);
        layer(&harness)
    };
    let slow = paint(1);
    // (Only the last place of each picture used to count: the loops came
    // out as triangles.)
    for each in [12, 40] {
        let (off, all) = apart(&slow, &paint(each));
        assert!(off * 100 < all, "{each} a frame: {off} of {all} texels");
    }
}

#[test]
fn places_far_apart_are_joined_by_a_bend() {
    let paint = |places: usize| {
        let mut harness = started(6.0);
        let path = coil(&harness, places);
        along(&mut harness, &path, 1);
        layer(&harness)
    };
    let (off, all) = apart(&paint(360), &paint(36));
    assert!(off * 8 < all, "{off} of {all} texels");
}

#[test]
fn smoothing_ends_where_the_hand_let_go() {
    for smoothing in [0.3, 1.0] {
        let mut harness = started(9.0);
        let brush = &mut harness.state_mut().workbench.attributes.brush;
        (brush.smoothing_on, brush.smoothing) = (true, smoothing);
        let (a, b) = (
            on_screen(&harness, Vec3::new(-35.0, -50.0, 50.0)),
            on_screen(&harness, Vec3::new(35.0, -50.0, 50.0)),
        );
        let path: Vec<Pos2> = (0..=20).map(|i| a + (b - a) * (i as f32 / 20.0)).collect();
        // While it is drawn, the brush is behind, and shown there.
        tell(&mut harness, Event::PointerMoved(a));
        harness.step();
        button(&mut harness, a, true);
        for at in &path {
            tell(&mut harness, Event::PointerMoved(*at));
            harness.step();
        }
        let ring = harness.state().workbench.viewport.paint_ring().unwrap();
        assert!(ring.middle.x < 34.0, "{}", ring.middle.x);
        assert!(dabs(&harness).is_empty());
        button(&mut harness, b, false);
        harness.run();
        let last = dabs(&harness).last().unwrap().at;
        assert!((last.x - 35.0).abs() < 1.5, "{smoothing}: {last}");
        // And the next stroke starts under the hand again.
        let ring = harness.state().workbench.viewport.paint_ring().unwrap();
        assert!((ring.middle.x - 35.0).abs() < 0.5);
    }
}

#[test]
fn a_pen_lifted_as_it_moves_leaves_no_blob() {
    let touch = |phase, pos, force| Event::Touch {
        device_id: egui::TouchDeviceId(1),
        id: egui::TouchId(1),
        phase,
        pos,
        force,
    };
    let mut harness = started(40.0);
    let path: Vec<Pos2> = (0..=20)
        .map(|i| on_screen(&harness, Vec3::new(-35.0 + 3.0 * i as f32, -50.0, 50.0)))
        .collect();
    tell(&mut harness, touch(TouchPhase::Start, path[0], Some(0.3)));
    tell(&mut harness, Event::PointerMoved(path[0]));
    button(&mut harness, path[0], true);
    harness.step();
    for at in &path[1..20] {
        tell(&mut harness, touch(TouchPhase::Move, *at, Some(0.3)));
        tell(&mut harness, Event::PointerMoved(*at));
        harness.step();
    }
    // Its last move and its lift in one frame.
    tell(&mut harness, touch(TouchPhase::Move, path[20], Some(0.05)));
    tell(&mut harness, Event::PointerMoved(path[20]));
    tell(&mut harness, touch(TouchPhase::End, path[20], None));
    button(&mut harness, path[20], false);
    tell(&mut harness, Event::PointerGone);
    harness.run();
    let dabs = dabs(&harness);
    let most = dabs.iter().map(|d| d.radius).fold(0.0, f32::max);
    let last = dabs.last().unwrap();
    assert!((last.at.x - 25.0).abs() < 4.0);
    assert!(most <= dabs[0].radius * 1.01, "{most} {}", dabs[0].radius);
}

/// A dab's radius for a mouse, at the cube's front.
fn mouse_radius() -> f32 {
    let mut harness = started(40.0);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    dabs(&harness)[0].radius
}

#[test]
fn a_tap_is_as_big_as_the_pen_was_pressed() {
    let full = mouse_radius();
    // Press and lift in one slow frame: by its end the pressure is gone.
    let mut harness = started(40.0);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    tells(&mut harness, &[0.0]);
    tell(&mut harness, Event::PointerMoved(at));
    harness.step();
    tells(&mut harness, &[0.0, 0.2, 0.6, 0.8, 0.3, 0.0]);
    button(&mut harness, at, true);
    button(&mut harness, at, false);
    harness.run();
    let most = dabs(&harness).iter().map(|d| d.radius).fold(0.0, f32::max);
    let share = (harness.state().workbench.attributes.brush.size_pressure).share(Some(0.8));
    assert!(
        (most - full * share).abs() < full * 0.02,
        "{most} of {full}"
    );
}

#[test]
fn a_pen_resting_in_range_leaves_the_mouse_alone() {
    let full = mouse_radius();
    let mut harness = started(40.0);
    let path: Vec<Pos2> = (0..=10)
        .map(|i| on_screen(&harness, Vec3::new(-20.0 + 4.0 * i as f32, -50.0, 50.0)))
        .collect();
    tells(&mut harness, &[0.0]);
    along(&mut harness, &path, 1);
    let dabs = dabs(&harness);
    assert!(dabs.len() > 3);
    assert!(dabs.iter().all(|d| (d.radius - full).abs() < full * 0.05));
    assert!((dabs.last().unwrap().at.x - 20.0).abs() < 7.0);
}

#[test]
fn a_press_told_of_before_its_pressure_is_still_the_pens() {
    let full = mouse_radius();
    let mut harness = started(40.0);
    let at = |x: f32, h: &H| on_screen(h, Vec3::new(x, -50.0, 50.0));
    let (a, b) = (at(0.0, &harness), at(12.0, &harness));
    tells(&mut harness, &[0.0]);
    tell(&mut harness, Event::PointerMoved(a));
    harness.step();
    button(&mut harness, a, true);
    harness.step();
    assert!(dabs(&harness).is_empty());
    tells(&mut harness, &[0.2, 0.25, 0.3]);
    tell(&mut harness, Event::PointerMoved(b));
    harness.step();
    tells(&mut harness, &[0.1, 0.0]);
    button(&mut harness, b, false);
    harness.run();
    let dabs = dabs(&harness);
    assert!(dabs.len() > 1);
    assert!(dabs.iter().all(|d| d.radius < full * 0.5), "{dabs:?}");
}

#[test]
fn each_pressure_goes_with_its_own_place() {
    let mut harness = started(30.0);
    let path: Vec<Pos2> = (0..=16)
        .map(|i| on_screen(&harness, Vec3::new(-32.0 + 4.0 * i as f32, -50.0, 50.0)))
        .collect();
    tell(&mut harness, Event::PointerMoved(path[0]));
    harness.step();
    // The whole stroke in one frame, pressed hardest half way.
    let rise = (1..=8).map(|i| i as f32 / 8.0);
    let presses: Vec<f32> = rise.clone().chain(rise.rev()).chain([0.0]).collect();
    tells(&mut harness, &presses);
    button(&mut harness, path[0], true);
    path[1..]
        .iter()
        .for_each(|p| tell(&mut harness, Event::PointerMoved(*p)));
    button(&mut harness, path[16], false);
    harness.run();
    let dabs = dabs(&harness);
    let widest = dabs
        .iter()
        .max_by(|a, b| a.radius.total_cmp(&b.radius))
        .unwrap();
    assert!(widest.at.x.abs() < 8.0, "{}", widest.at.x);
    assert!(dabs[0].radius < widest.radius * 0.4);
    assert!(dabs.last().unwrap().radius < widest.radius * 0.5);
}

#[test]
fn a_pen_standing_still_and_pressed_harder_paints_more() {
    let mut harness = started(40.0);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    tells(&mut harness, &[0.0]);
    tell(&mut harness, Event::PointerMoved(at));
    harness.step();
    tells(&mut harness, &[0.2]);
    button(&mut harness, at, true);
    harness.step();
    for pressure in [0.4, 0.9, 0.5] {
        tells(&mut harness, &[pressure]);
        harness.step();
    }
    tells(&mut harness, &[0.0]);
    button(&mut harness, at, false);
    harness.run();
    let dabs = dabs(&harness);
    assert_eq!(dabs.len(), 3, "{dabs:?}");
    assert!(dabs.windows(2).all(|d| d[1].radius > d[0].radius * 1.2));
}

/// The mix the views are given now, at the cube's front.
fn shown(harness: &H) -> usize {
    let (_, textures) = harness.state().workbench.drawn();
    let of = |t: &crate::PaintedTexture| {
        let image = &t.image;
        let n = image.size();
        let colour = image.pixel(0, 0);
        (0..n * n)
            .filter(|i| image.pixel(i % n, i / n)[..3] != colour[..3])
            .count()
    };
    textures.iter().map(of).sum()
}

/// The painter's review (B24): paint showed a picture after the mouse.
#[test]
fn paint_shows_in_the_picture_the_mouse_moved_in() {
    let mut harness = started(20.0);
    let at = |x: f32, h: &H| on_screen(h, Vec3::new(x, -50.0, 50.0));
    let (a, b) = (at(-20.0, &harness), at(20.0, &harness));
    tell(&mut harness, Event::PointerMoved(a));
    harness.step();
    assert_eq!(shown(&harness), 0);
    button(&mut harness, a, true);
    harness.step();
    let one = shown(&harness);
    assert!(one > 0);
    tell(&mut harness, Event::PointerMoved(b));
    harness.step();
    let two = shown(&harness);
    assert!(two * 2 > one * 3, "{one} {two}");
    // And nothing is left for the next.
    harness.step();
    assert_eq!(shown(&harness), two);
    button(&mut harness, b, false);
    harness.run();
}

/// What is kept of a stroke paints it again exactly.
#[test]
fn a_kept_stroke_painted_again_is_the_same() {
    for tip in Tip::ALL {
        let mut harness = started(24.0);
        {
            let brush = &mut harness.state_mut().workbench.attributes.brush;
            brush.brush.tip = tip;
            brush.brush.flow = 0.8;
            brush.mirror_on = true;
        }
        for z in [40.0, 60.0] {
            let mut lean = pen(0.8);
            lean.tilt = Some([0.1, -0.65]);
            (harness.state_mut().workbench).set_tablet_readings(vec![lean], Some(lean));
            let from = on_screen(&harness, Vec3::new(-30.0, -50.0, z));
            let to = on_screen(&harness, Vec3::new(-8.0, -50.0, z + 12.0));
            stroke(
                &mut harness,
                from,
                to,
                Modifiers::NONE,
                PointerButton::Primary,
            );
        }
        let doc = harness.state().workbench.document();
        let set = doc.scene().paint().set("Default").unwrap();
        let (surface, was) = (
            paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh()),
            layer(&harness),
        );
        let shape = paint::follow::Shape {
            id: 1,
            surface: &surface,
            slots: &[0],
        };
        let strokes = &set.layers.last().unwrap().strokes;
        assert_eq!(strokes.len(), 2);
        let again = paint::resize::repaint(strokes, was.size(), &shape).unwrap();
        let n = was.size();
        let off = (0..n * n).filter(|i| {
            let (p, q) = (was.pixel(i % n, i / n), again.pixel(i % n, i / n));
            (0..4).any(|c| p[c].abs_diff(q[c]) > 8)
        });
        let (off, all) = (off.count(), apart(&was, &was).1.max(1));
        assert!(off * 200 < all, "{tip:?}: {off} of {all} texels");
    }
}

/// The realism of the pointer telling the same place again and again: no
/// dabs, and no new undo steps.
#[test]
fn a_mouse_standing_still_paints_nothing_more() {
    let mut harness = started(20.0);
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    tell(&mut harness, Event::PointerMoved(at));
    harness.step();
    button(&mut harness, at, true);
    for _ in 0..5 {
        tell(&mut harness, Event::PointerMoved(at + vec2(0.0, 0.0)));
        harness.step();
    }
    button(&mut harness, at, false);
    harness.run();
    assert_eq!(dabs(&harness).len(), 1);
}
