//! Layers made from their settings away from the interface thread
//! (decision 0330): what is right while they are made, whatever else the
//! person does; and heavy shapes got ready to paint on there.

use super::paint_layers_tests::painting_the_cube;
use super::tests::State;
use super::*;
use crate::objects::DocRequest;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use paint::{Content, Layer, TextureSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn set(harness: &H) -> Arc<TextureSet> {
    let scene = harness.state().workbench.document.scene();
    Arc::clone(scene.paint().set("Default").unwrap())
}

fn behind(harness: &H) -> bool {
    harness.state().workbench.making.behind()
}

fn until_made(harness: &mut H, gate: &AtomicBool) {
    gate.store(true, Relaxed);
    let start = Instant::now();
    harness.step();
    while behind(harness) {
        assert!(start.elapsed().as_secs() < 120, "never made");
        std::thread::sleep(Duration::from_millis(2));
        harness.step();
    }
    harness.step();
}

fn put(harness: &mut H, set: TextureSet) {
    let command = Command::SetTextureSet {
        material: "Default".into(),
        set: Some(set),
    };
    bench(harness).document.execute(command).unwrap();
}

/// Changes the layers as the panel does, and asks for them to be made.
fn change(harness: &mut H, how: impl FnOnce(&mut TextureSet)) {
    let mut now = (*set(harness)).clone();
    how(&mut now);
    put(harness, now);
    let asks = &mut bench(harness).paint_layers.gradients_to_make;
    asks.push("Default".into());
}

fn go(harness: &mut H, request: DocRequest) {
    bench(harness).carry_out(vec![request]);
    harness.step();
    harness.step();
}

/// One of every made layer (one in a group), on the cube at 128 px.
fn with_made_layers() -> (H, usize) {
    let mut harness = painting_the_cube();
    let doc = &mut bench(&mut harness).document;
    let mut texture = doc.scene().texture();
    texture.size = 128;
    doc.execute(Command::SetTexture(texture)).unwrap();
    let blank = || paint::Image::new(128).unwrap();
    let mut layers = Vec::new();
    let mut light = Layer::paint("Light", blank());
    light.lighting = Some(paint::Lighting::default());
    layers.push(light);
    let mut gradient = Layer::paint("Gradient", blank());
    gradient.gradient = Some(paint::Gradient::default());
    layers.push(Layer::group("Group", vec![gradient]));
    let mut material = Layer::paint("Material", blank());
    material.material = Some(paint::MaterialFill::of(paint::MaterialKind::ALL[0]));
    layers.push(material);
    let mut masked = Layer::fill("Masked", [200, 10, 10, 255]);
    masked.mask = Some(paint::Mask {
        image: blank(),
        white: true,
        inverted: false,
        strokes: Vec::new(),
        smart: Some(paint::SmartMask::of(paint::SmartKind::Edges)),
        touch: None,
    });
    layers.push(masked);
    layers.push(Layer::paint("Paint", blank()));
    let mut all = TextureSet::new(128).unwrap();
    all.realism = true;
    all.layers = layers;
    put(&mut harness, all);
    change(&mut harness, |_| {});
    harness.run_steps(4);
    assert!(!behind(&harness));
    let made = harness.state().workbench.making.made;
    (harness, made)
}

/// What the layers should show, made the plain way.
fn made_afresh(harness: &H) -> TextureSet {
    let mut out = (*set(harness)).clone();
    let scene = harness.state().workbench.document.scene();
    let id = scene.walk()[0].0;
    let hardness = scene.object(id).unwrap().hardness;
    let mesh = scene.evaluated(id).unwrap().mesh;
    let surface = paint::PaintSurface::shaded(&mesh, hardness);
    let source = [bake::Source {
        surface: &surface,
        slots: &[0],
        size: out.size,
    }];
    let light = out.layers[0].lighting.unwrap();
    out.layers[0].content = Content::Paint(bake::lighting(&source, &light).unwrap());
    if let Content::Group(children) = &mut out.layers[1].content {
        let gradient = children[0].gradient.unwrap();
        children[0].content = Content::Paint(bake::gradient(&source, &gradient).unwrap());
    }
    let made = bake::material(&source, &out.layers[2].material.unwrap()).unwrap();
    out.layers[2].content = Content::Paint(made.colour);
    out.layers[2].channels.roughness = Some(paint::ChannelPart::Paint(made.roughness));
    out.layers[2].channels.metal = Some(paint::ChannelPart::Paint(made.metal));
    let mask = out.layers[3].mask.as_mut().unwrap();
    mask.image = bake::smart_mask(&source, &mask.smart.unwrap()).unwrap();
    out
}

fn turn_the_sun(set: &mut TextureSet, around: f32) {
    let light = set.layers[0].lighting.as_mut().unwrap();
    light.around = around;
    light.height = 20.0;
}

#[test]
fn every_made_layer_comes_out_as_made_the_plain_way_and_alone() {
    let (mut harness, made) = with_made_layers();
    assert_eq!(made, 4);
    assert!(*set(&harness) == made_afresh(&harness));
    let steps = harness.state().workbench.document.undo_steps();
    // One setting changed: only that layer is made, in its own step.
    let before = set(&harness);
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(3);
    assert_eq!(harness.state().workbench.making.made, made + 1);
    assert!(*set(&harness) == made_afresh(&harness));
    assert!(set(&harness).layers[0] != before.layers[0]);
    let doc = &harness.state().workbench.document;
    assert_eq!(doc.undo_steps(), steps + 1);
    let after = set(&harness);
    go(&mut harness, DocRequest::Undo);
    assert!(set(&harness) == before);
    go(&mut harness, DocRequest::Redo);
    assert!(set(&harness) == after);
    assert_eq!(harness.state().workbench.making.made, made + 1);
}

#[test]
fn everything_goes_on_while_a_layer_is_made() {
    let (mut harness, made) = with_made_layers();
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(3);
    assert!(behind(&harness));
    // Painting on another layer: both are there in the end.
    let mut painted = (*set(&harness)).clone();
    let image = painted.layers[4].image_mut().unwrap();
    image.set_pixel(5, 5, [1, 2, 3, 255]);
    put(&mut harness, painted);
    harness.run_steps(2);
    until_made(&mut harness, &gate);
    let done = set(&harness);
    assert_eq!(done.layers[4].image().unwrap().pixel(5, 5), [1, 2, 3, 255]);
    assert!(*done == made_afresh(&harness));
    assert_eq!(harness.state().workbench.making.made, made + 1, "once");
    // Undoing the stroke leaves the layer made for its setting.
    go(&mut harness, DocRequest::Undo);
    let before_stroke = set(&harness);
    assert_eq!(before_stroke.layers[4].image().unwrap().pixel(5, 5), [0; 4]);
    assert!(*before_stroke == made_afresh(&harness));
    assert_eq!(harness.state().workbench.making.made, made + 1);
    // And the setting too, to what was there before it.
    go(&mut harness, DocRequest::Undo);
    assert!(*set(&harness) == made_afresh(&harness));
}

/// The mouse at `at`, its left button pressed or let go (or neither).
fn mouse(harness: &mut H, at: egui::Pos2, pressed: Option<bool>) {
    harness.event(egui::Event::PointerMoved(at));
    if let Some(pressed) = pressed {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.step();
}

#[test]
fn a_layer_that_is_finished_during_a_stroke_on_another_stays() {
    // The painter's review (R1): the stroke's next move gave back the whole
    // set as it was when it began, and the finished layer was blank for
    // good.
    let (mut harness, made) = with_made_layers();
    let bench_now = bench(&mut harness);
    bench_now.mode = crate::palette::Mode::Paint;
    bench_now.paint_layers.choose("Default", vec![4], false);
    harness.run();
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(2);
    assert!(behind(&harness));
    let spot = |h: &H, x: f32| super::brushing_tests::on_screen(h, glam::Vec3::new(x, -50.0, 50.0));
    let (a, b) = (spot(&harness, -30.0), spot(&harness, 30.0));
    let unmade = set(&harness);
    mouse(&mut harness, a, Some(true));
    mouse(&mut harness, a + (b - a) * 0.3, None);
    assert!(behind(&harness), "still being made");
    until_made(&mut harness, &gate);
    let finished = set(&harness);
    assert!(finished.layers[0] != unmade.layers[0]);
    // The stroke goes on and ends; both are there.
    mouse(&mut harness, b, None);
    assert!(set(&harness).layers[0] == finished.layers[0], "still there");
    mouse(&mut harness, b, Some(false));
    harness.run();
    let done = set(&harness);
    assert!(*done == made_afresh(&harness));
    assert_eq!(
        done.layers[4].strokes.len(),
        unmade.layers[4].strokes.len() + 1
    );
    assert!(done.layers[4].image() != finished.layers[4].image());
    assert_eq!(harness.state().workbench.making.made, made + 1);
    // One undo takes the stroke alone back, the next the setting.
    go(&mut harness, DocRequest::Undo);
    let before_stroke = set(&harness);
    assert!(before_stroke.layers[4] == unmade.layers[4]);
    assert!(*before_stroke == made_afresh(&harness));
}

#[test]
fn a_stroke_whose_layer_goes_away_ends_and_changes_nothing_else() {
    let (mut harness, _) = with_made_layers();
    let bench_now = bench(&mut harness);
    bench_now.mode = crate::palette::Mode::Paint;
    bench_now.paint_layers.choose("Default", vec![4], false);
    harness.run();
    let spot = |h: &H, x: f32| super::brushing_tests::on_screen(h, glam::Vec3::new(x, -50.0, 50.0));
    let (a, b) = (spot(&harness, -30.0), spot(&harness, 30.0));
    mouse(&mut harness, a, Some(true));
    // Moved under another: the stroke finds it there.
    change(&mut harness, |set| {
        set.move_layer(&[4], false).unwrap();
    });
    let moved = set(&harness);
    mouse(&mut harness, a + (b - a) * 0.3, None);
    let now = set(&harness);
    assert!(
        now.layers[4] == moved.layers[4],
        "the one that took its place"
    );
    assert!(now.layers[3].image() != moved.layers[3].image());
    // Deleted: nothing more is painted, and the status bar says so.
    change(&mut harness, |set| {
        set.remove_layer(&[3]);
    });
    let without = set(&harness);
    mouse(&mut harness, b, None);
    mouse(&mut harness, b, Some(false));
    assert!(*set(&harness) == *without);
    let note = harness.state().workbench.note.clone().unwrap_or_default();
    assert!(note.contains("The stroke stopped"), "{note}");
}

#[test]
fn a_newer_setting_takes_the_place_of_the_last() {
    let (mut harness, made) = with_made_layers();
    let gate = bench(&mut harness).gate_long_work();
    for around in [50.0, 100.0, 150.0] {
        change(&mut harness, |set| turn_the_sun(set, around));
        harness.run_steps(2);
        assert!(behind(&harness));
    }
    until_made(&mut harness, &gate);
    let done = set(&harness);
    assert_eq!(done.layers[0].lighting.unwrap().around, 150.0);
    assert!(*done == made_afresh(&harness));
    assert_eq!(harness.state().workbench.making.made, made + 1);
    // Back at the one before, which was never made: it is now.
    go(&mut harness, DocRequest::Undo);
    until_made(&mut harness, &gate);
    let before = set(&harness);
    assert_eq!(before.layers[0].lighting.unwrap().around, 100.0);
    assert!(*before == made_afresh(&harness));
}

#[test]
fn undone_before_it_is_made_nothing_is() {
    let (mut harness, made) = with_made_layers();
    let before = set(&harness);
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(2);
    go(&mut harness, DocRequest::Undo);
    assert!(!behind(&harness));
    assert!(harness.state().workbench.making.work().is_none());
    assert!(Arc::ptr_eq(&set(&harness), &before));
    go(&mut harness, DocRequest::Redo);
    assert!(behind(&harness));
    until_made(&mut harness, &gate);
    assert!(*set(&harness) == made_afresh(&harness));
    assert_eq!(harness.state().workbench.making.made, made + 1);
}

#[test]
fn stop_and_a_fault_leave_the_layer_as_it_shows() {
    let (mut harness, made) = with_made_layers();
    let _gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(2);
    let unmade = set(&harness);
    std::thread::sleep(Duration::from_millis(300));
    harness.step();
    harness.get_by_label("Making the paint layers from their settings…");
    harness.get_by_label("Stop").click();
    harness.run_steps(5);
    assert!(!behind(&harness));
    assert!(Arc::ptr_eq(&set(&harness), &unmade));
    assert_eq!(harness.state().workbench.making.made, made);
    // A fault: said once, and not tried every frame.
    let work = &mut bench(&mut harness).long_work;
    work.first.gate = None;
    work.first.fault = true;
    work.patience = Duration::from_secs(60);
    change(&mut harness, |set| turn_the_sun(set, 120.0));
    harness.run_steps(2);
    let note = harness.state().workbench.note.clone().unwrap_or_default();
    assert!(note.contains("Couldn't make the paint layers"), "{note}");
    bench(&mut harness).note = None;
    harness.run_steps(5);
    assert_eq!(harness.state().workbench.note, None);
    // The next change makes it.
    bench(&mut harness).long_work.first.fault = false;
    change(&mut harness, |set| turn_the_sun(set, 130.0));
    harness.run_steps(3);
    assert!(*set(&harness) == made_afresh(&harness));
}

#[test]
fn a_changed_shape_or_a_deleted_one_ends_what_was_made_for_it() {
    let (mut harness, _) = with_made_layers();
    let cube = harness.state().workbench.document.scene().walk()[0].0;
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(2);
    let params = mesh::CubeParams {
        size: glam::Vec3::new(100.0, 60.0, 140.0),
        ..Default::default()
    };
    let doc = &mut bench(&mut harness).document;
    doc.execute(Command::SetPrimitive {
        ids: vec![cube],
        primitive: scene::Primitive::Cube(params),
    })
    .unwrap();
    harness.run_steps(2);
    until_made(&mut harness, &gate);
    let start = Instant::now();
    while harness.state().workbench.paint_is_behind() {
        assert!(start.elapsed().as_secs() < 60);
        harness.step();
    }
    assert!(*set(&harness) == made_afresh(&harness), "on the new shape");
    // Deleted meanwhile: nothing is left to make, and nothing waits.
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 10.0));
    harness.run_steps(2);
    let doc = &mut bench(&mut harness).document;
    doc.execute(Command::Delete(vec![cube])).unwrap();
    until_made(&mut harness, &gate);
    assert!(!harness.state().workbench.paint_is_behind());
}

#[test]
fn saves_wait_for_made_layers_and_another_project_ends_them() {
    let (mut harness, _) = with_made_layers();
    let gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 100.0));
    harness.run_steps(2);
    let save = WorkbenchAction::Save {
        path: Some("a.avtl".into()),
    };
    bench(&mut harness).queued.push(save.clone());
    harness.run_steps(3);
    assert!(!harness.state().actions.contains(&save));
    until_made(&mut harness, &gate);
    harness.run_steps(3);
    assert!(harness.state().actions.contains(&save));
    let _gate = bench(&mut harness).gate_long_work();
    change(&mut harness, |set| turn_the_sun(set, 10.0));
    harness.run_steps(2);
    bench(&mut harness).replace_document(Document::new());
    harness.run_steps(2);
    assert!(!harness.state().workbench.paint_is_behind());
}

#[test]
fn a_change_whose_paint_hasnt_followed_yet_is_only_half_in() {
    let (mut harness, _) = with_made_layers();
    assert!(!harness.state().workbench.paint_is_behind());
    let button = |harness: &mut H, down: bool| {
        harness.event(egui::Event::PointerButton {
            pos: egui::pos2(700.0, 500.0),
            button: egui::PointerButton::Middle,
            pressed: down,
            modifiers: egui::Modifiers::NONE,
        });
        harness.step();
    };
    button(&mut harness, true);
    let doc = &mut bench(&mut harness).document;
    let cube = doc.scene().walk()[0].0;
    let params = mesh::CubeParams {
        segments: [2, 2, 2],
        ..Default::default()
    };
    doc.execute(Command::SetPrimitive {
        ids: vec![cube],
        primitive: scene::Primitive::Cube(params),
    })
    .unwrap();
    harness.run_steps(2);
    assert!(harness.state().workbench.paint_is_behind(), "still held");
    button(&mut harness, false);
    harness.run_steps(3);
    assert!(!harness.state().workbench.paint_is_behind());
}

#[test]
fn a_heavy_shape_is_got_ready_to_paint_without_holding_the_window_up() {
    let mut harness = painting_the_cube();
    let ball = mesh::samples::heavy_ball(20_000, 50.0);
    let mut ball = ball;
    let corners = ball.face_layout().1.len();
    let uvs = (0..corners).map(|i| glam::Vec2::new((i % 97) as f32 / 97.0, 0.5));
    assert!(mesh::uvs::set_uvs(&mut ball, uvs.collect()));
    let doc = &mut bench(&mut harness).document;
    let cube = doc.scene().walk()[0].0;
    doc.execute(Command::Delete(vec![cube])).unwrap();
    let object = ObjectKind::Mesh(Arc::new(ball));
    doc.execute(Command::Create(object)).unwrap();
    harness.run_steps(3);
    bench(&mut harness).brushing.preparing.heavy_from = 1_000;
    let at = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    harness.event(egui::Event::PointerMoved(at));
    harness.step();
    harness.step();
    let w = &harness.state().workbench;
    assert!(w.brushing.preparing.busy() || !w.brushing.surfaces.is_empty());
    let start = Instant::now();
    while harness.state().workbench.brushing.surfaces.is_empty() {
        assert!(start.elapsed().as_secs() < 60, "never ready");
        std::thread::sleep(Duration::from_millis(2));
        harness.step();
    }
    harness.step();
    assert!(!harness.state().workbench.brushing.preparing.busy());
    let kept = harness.state().workbench.brushing.surfaces.values();
    let (mesh, hardness, surface) = kept.last().unwrap().clone();
    let plain = paint::PaintSurface::shaded(&mesh, hardness);
    assert_eq!(surface.triangles(), plain.triangles());
}
