//! Better brushes (decision 0349) in the real workbench: flat and turned
//! brushes, pictures as tips, dabs that vary, the shelf's Tips tab, and
//! everything about them kept.

use super::brushing_tests::{on_screen, painting, stroke};
use super::paint_layers_tests::{painting_the_cube, press, set};
use super::tests::State;
use super::uv_brushing_tests::{cube_surface, on_editor, painting_in_the_editor};
use crate::PenState;
use crate::attributes::BrushSettings;
use crate::brush_bar::{BrushPreset, built_in};
use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::kittest::Queryable;
use fileio::preset::TipRef;
use glam::{Vec2, Vec3};
use paint::{Form, Grain, Image, Tip, Turns, Vary};
use sculpt::alpha::Made;

type H = egui_kittest::Harness<'static, State>;

fn brush(harness: &mut H) -> &mut BrushSettings {
    &mut harness.state_mut().workbench.attributes.brush
}

fn layer(harness: &H) -> Image {
    let set = set(harness);
    set.layers.last().unwrap().image().unwrap().clone()
}

fn painted(image: &Image) -> usize {
    let n = image.size();
    (0..n * n)
        .filter(|i| image.pixel(i % n, i / n)[3] > 0)
        .count()
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

const LEAF: TipRef = TipRef::Made(7);

/// A form with something of everything.
fn everything() -> Form {
    Form {
        roundness: 0.6,
        angle: 25.0,
        turns: Turns::Stroke,
        vary: Vary::from_array([0.5, 0.5, 0.4, 0.3, 0.05, 0.1, 0.2]),
        grain: Grain {
            coarse: 1.5,
            much: 0.6,
        },
        grow: None,
    }
}

fn across(harness: &mut H, z: f32) {
    let from = on_screen(harness, Vec3::new(-28.0, -50.0, z));
    let to = on_screen(harness, Vec3::new(20.0, -50.0, z + 9.0));
    stroke(harness, from, to, Modifiers::NONE, PointerButton::Primary);
}

#[test]
fn ctrl_and_a_left_drag_up_turns_the_brush_and_sideways_still_changes_the_flow() {
    assert_eq!(Made::Leaf.index(), 7);
    let mut harness = painting();
    brush(&mut harness).brush.form.roundness = 0.3;
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    let drag = |h: &mut H, by: egui::Vec2| {
        stroke(h, at, at + by, Modifiers::COMMAND, PointerButton::Primary);
    };
    let now = |h: &mut H| {
        let b = brush(h).brush;
        (b.form.angle, b.flow, b.radius, b.hardness)
    };
    let before = now(&mut harness);
    // Up by 90 points, a little sideways: a quarter less than a right angle.
    drag(&mut harness, vec2(20.0, -90.0));
    let turned = now(&mut harness);
    assert_eq!(turned.0, 45.0);
    assert_eq!(
        (turned.1, turned.2, turned.3),
        (before.1, before.2, before.3)
    );
    drag(&mut harness, vec2(0.0, 30.0));
    assert_eq!(now(&mut harness).0, 30.0);
    // Sideways, a little up: the flow, and no turn.
    drag(&mut harness, vec2(-60.0, 20.0));
    let less = now(&mut harness);
    assert_eq!(less.0, 30.0);
    assert!((less.1 - (before.1 - 0.2)).abs() < 1e-3, "{}", less.1);
    // Nothing is painted, and past half a turn it goes on round.
    let doc = harness.state().workbench.document();
    assert!(doc.scene().paint().is_empty());
    brush(&mut harness).brush.form.angle = 170.0;
    drag(&mut harness, vec2(0.0, -60.0));
    assert_eq!(now(&mut harness).0, -160.0);
}

#[test]
fn turning_a_round_brush_says_why_nothing_happens() {
    let mut harness = painting();
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    let up = at - vec2(0.0, 80.0);
    stroke(
        &mut harness,
        at,
        up,
        Modifiers::COMMAND,
        PointerButton::Primary,
    );
    assert_eq!(brush(&mut harness).brush.form.angle, 0.0);
    assert!(note(&harness).contains("round"), "{}", note(&harness));
}

#[test]
fn the_uv_editor_turns_it_too_and_the_angle_is_said_meanwhile() {
    let mut harness = painting_in_the_editor();
    brush(&mut harness).brush.tip = Tip::Square;
    let at = on_editor(&harness, Vec2::splat(0.5));
    harness.event(Event::ModifiersChanged(Modifiers::COMMAND));
    harness.event(Event::PointerMoved(at));
    harness.step();
    let press = |pressed, pos| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::COMMAND,
    };
    harness.event(press(true, at));
    harness.step();
    for i in 1..=10 {
        harness.event(Event::PointerMoved(at - vec2(0.0, i as f32 * 6.0)));
        harness.step();
    }
    harness.step();
    assert_eq!(brush(&mut harness).brush.form.angle, 30.0);
    assert!(says(&harness, "30°"));
    harness.event(press(false, at - vec2(0.0, 60.0)));
    harness.step();
    harness.event(Event::ModifiersChanged(Modifiers::NONE));
    harness.run();
    assert!(!says(&harness, "30°") || harness.query_by_label("Brush angle").is_some());
}

/// Whether `text` is drawn anywhere.
fn says(harness: &H, text: &str) -> bool {
    fn within(shape: &egui::Shape, text: &str) -> bool {
        match shape {
            egui::Shape::Text(t) => t.galley.text() == text,
            egui::Shape::Vec(all) => all.iter().any(|s| within(s, text)),
            _ => false,
        }
    }
    (harness.output().shapes.iter()).any(|s| within(&s.shape, text))
}

/// Paints two strokes with `change`d brush and gives what they made, and the
/// same painted again from what was kept.
fn painted_and_again(change: impl Fn(&mut BrushSettings)) -> (Image, Image) {
    let mut harness = painting();
    {
        let settings = brush(&mut harness);
        settings.brush.radius = 22.0;
        settings.brush.hardness = 0.95;
        settings.brush.spacing = 0.3;
        settings.brush.flow = 0.9;
        change(settings);
    }
    harness.run();
    for z in [38.0, 60.0] {
        let mut pen = PenState {
            pressure: 0.8,
            tilt: Some([0.2, -0.6]),
            eraser: false,
        };
        (harness.state_mut().workbench).set_tablet_readings(vec![pen], Some(pen));
        across(&mut harness, z);
        pen.pressure = 0.0;
        (harness.state_mut().workbench).set_tablet_readings(vec![pen], Some(pen));
        harness.run();
    }
    let was = layer(&harness);
    let strokes = set(&harness).layers.last().unwrap().strokes.clone();
    assert_eq!(strokes.len(), 2);
    let surface = paint::PaintSurface::of(&mesh::PrimitiveKind::Cube.standard().mesh());
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let again = paint::resize::repaint(&strokes, was.size(), &shape).unwrap();
    (was, again)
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

#[test]
fn formed_strokes_are_kept_whole_whatever_they_turn_with() {
    for tip in [Tip::Round, Tip::Square, Tip::DryBrush, Tip::Picture] {
        for turns in Turns::ALL {
            for mirror in [false, true] {
                let (was, again) = painted_and_again(|s| {
                    s.brush.tip = tip;
                    s.brush.form = Form {
                        turns,
                        ..everything()
                    };
                    s.mirror_on = mirror;
                });
                assert!(painted(&was) > 400, "{tip:?} {turns:?}");
                let off = share_apart(&was, &again);
                assert!(off < 0.02, "{tip:?} {turns:?} {mirror}: {off}");
            }
        }
    }
}

#[test]
fn a_formed_stroke_in_the_uv_editor_is_kept_too() {
    let mut harness = painting_in_the_editor();
    {
        let settings = brush(&mut harness);
        settings.brush.tip = Tip::Picture;
        settings.picture = Some(LEAF);
        settings.brush.radius = 14.0;
        settings.brush.spacing = 0.7;
        settings.brush.form = everything();
        settings.mirror_on = true;
    }
    harness.run();
    let t = cube_surface(&harness).triangles()[0];
    let middle = (t.uvs[0] + t.uvs[1] + t.uvs[2]) / 3.0;
    let from = on_editor(&harness, middle);
    let to = from + vec2(24.0, 14.0);
    stroke(
        &mut harness,
        from,
        to,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let was = layer(&harness);
    assert!(painted(&was) > 200, "{}", painted(&was));
    let strokes = set(&harness).layers.last().unwrap().strokes.clone();
    let surface = cube_surface(&harness);
    let shape = paint::follow::Shape {
        id: 1,
        surface: &surface,
        slots: &[0],
    };
    let again = paint::resize::repaint(&strokes, was.size(), &shape).unwrap();
    assert!(share_apart(&was, &again) < 0.01);
}

#[test]
fn a_flat_brush_waits_until_it_knows_the_way_and_a_tap_still_paints() {
    let mut harness = painting();
    let settings = brush(&mut harness);
    settings.brush.tip = Tip::Square;
    settings.brush.form.roundness = 0.2;
    settings.brush.radius = 20.0;
    harness.run();
    // Straight up: every dab lies level, the first too.
    let from = on_screen(&harness, Vec3::new(0.0, -50.0, 40.0));
    let to = on_screen(&harness, Vec3::new(0.0, -50.0, 60.0));
    stroke(
        &mut harness,
        from,
        to,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let dabs = set(&harness).layers[0].strokes[0].dabs.clone();
    assert!(dabs.len() > 3);
    for dab in &dabs {
        assert!(dab.way.dot(Vec3::Z) > 0.99, "{}", dab.way);
    }
    // A tap lays one dab.
    let at = on_screen(&harness, Vec3::new(20.0, -50.0, 40.0));
    stroke(
        &mut harness,
        at,
        at,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    assert_eq!(set(&harness).layers[0].strokes[1].dabs.len(), 1);
}

#[test]
fn undo_and_the_same_stroke_again_give_the_same_dabs() {
    let mut harness = painting();
    {
        let settings = brush(&mut harness);
        settings.brush.tip = Tip::Picture;
        settings.brush.form = everything();
        settings.brush.spacing = 0.5;
    }
    across(&mut harness, 40.0);
    let first = layer(&harness);
    harness.state_mut().workbench.document_mut().undo();
    harness.run();
    across(&mut harness, 40.0);
    assert!(layer(&harness) == first);
}

#[test]
fn a_formed_brush_paints_masks_erases_and_minds_the_lock() {
    let mut harness = painting_the_cube();
    across(&mut harness, 40.0);
    let whole = painted(&layer(&harness));
    {
        let settings = brush(&mut harness);
        settings.brush.tip = Tip::Picture;
        settings.brush.form = everything();
        settings.brush.spacing = 0.4;
        settings.brush.kind = paint::BrushKind::Erase;
    }
    across(&mut harness, 40.0);
    let n = layer(&harness);
    let left = |image: &Image| -> u64 {
        let size = image.size();
        (0..size * size)
            .map(|i| u64::from(image.pixel(i % size, i / size)[3]))
            .sum()
    };
    assert!(left(&n) < whole as u64 * 250, "some of it is gone");
    // Locked, a stroke of many colours changes no texel's coverage.
    harness.state_mut().workbench.document_mut().undo();
    press(&mut harness, crate::paint_layers::LOCK_LABEL);
    brush(&mut harness).brush.kind = paint::BrushKind::Paint;
    brush(&mut harness).brush.color = [40, 160, 60, 255];
    let before = layer(&harness);
    across(&mut harness, 40.0);
    let after = layer(&harness);
    assert_eq!(left(&before), left(&after));
    assert!(before != after);
    press(&mut harness, crate::paint_layers::LOCK_LABEL);
    // On a mask.
    press(&mut harness, "Add black mask");
    across(&mut harness, 40.0);
    let set = set(&harness);
    let mask = set.layers[0].mask.as_ref().expect("a mask");
    assert!(painted(&mask.image) > 100);
    assert_eq!(mask.strokes[0].form, everything());
    assert_eq!(
        mask.strokes[0].picture.as_ref().unwrap().made(),
        Some(Made::Leaf)
    );
}

#[test]
fn the_tips_tab_stamps_a_picture_and_the_paint_tab_shows_its_rows() {
    let mut harness = painting_the_cube();
    // Closed and quiet until asked for: a newcomer sees no wall of sliders.
    assert!(harness.query_by_label("Size varies").is_none());
    assert!(harness.query_by_label("Brush roundness").is_some());
    press(&mut harness, crate::colour_shelf::TIPS_TAB);
    press(&mut harness, "Tip Leaf");
    let settings = *brush(&mut harness);
    assert_eq!(
        (settings.brush.tip, settings.picture),
        (Tip::Picture, Some(LEAF))
    );
    assert!(settings.brush.spacing >= 0.6, "leaves, not a line");
    // Another picture keeps the spacing one has chosen.
    brush(&mut harness).brush.spacing = 0.25;
    press(&mut harness, "Tip Chip");
    assert_eq!(brush(&mut harness).brush.spacing, 0.25);
    assert_eq!(
        brush(&mut harness).picture,
        Some(TipRef::Made(Made::Chip.index()))
    );
    press(&mut harness, "Varies from dab to dab");
    assert!(harness.query_by_label("Size varies").is_some());
    assert!(harness.query_by_label("Hue varies").is_some());
    // The eraser lays no colour: nothing about colours.
    harness.key_press(egui::Key::Num2);
    harness.run();
    assert!(harness.query_by_label("Hue varies").is_none());
    assert!(harness.query_by_label("Size varies").is_some());
    // Grain is there for the brushes that have it.
    assert!(harness.query_by_label("Brush grain amount").is_none());
    brush(&mut harness).brush.tip = Tip::Chalk;
    harness.run();
    assert!(harness.query_by_label("Brush grain amount").is_some());
}

#[test]
fn a_kept_brush_remembers_everything_and_old_ones_stay_plain() {
    let mut harness = painting();
    let settings = brush(&mut harness);
    settings.brush.tip = Tip::Picture;
    settings.picture = Some(TipRef::Made(Made::Grass.index()));
    settings.brush.form = everything();
    let mine = BrushPreset::of("Meadow", settings);
    assert!(mine.is_valid());
    let text = serde_json::to_string(&mine).unwrap();
    let back: BrushPreset = serde_json::from_str(&text).unwrap();
    // Taking up a plain one leaves nothing of it.
    let plain = built_in().into_iter().find(|b| b.name == "Hard round");
    plain.unwrap().apply(settings);
    assert_eq!(settings.brush.form, Form::default());
    back.apply(settings);
    assert_eq!(settings.brush.form, everything());
    assert_eq!(settings.picture, Some(TipRef::Made(Made::Grass.index())));
    assert!(back.matches(settings));
    settings.brush.form.angle = 26.0;
    assert!(!back.matches(settings));
    settings.brush.form.angle = 25.0;
    settings.picture = Some(LEAF);
    assert!(!back.matches(settings));
    // As a version from before kept it.
    let old = r#"{"name":"Old","tip":1,"hardness":0.5,"spacing":0.1,"flow":0.9,
        "size_pressure":0.1,"flow_pressure":null,"kind":0,"alignment":1,
        "size_curve":1,"flow_curve":1}"#;
    let old: BrushPreset = serde_json::from_str(old).unwrap();
    assert!(old.is_valid());
    old.apply(settings);
    assert_eq!(settings.brush.form, Form::default());
    assert_eq!(settings.brush.tip, Tip::Chalk);
    assert!(old.matches(settings));
    // Damaged ones are left out.
    let mut bad = mine.clone();
    bad.form.as_mut().unwrap().roundness = 9.0;
    assert!(!bad.is_valid());
    let mut bad = mine.clone();
    bad.picture = None;
    assert!(!bad.is_valid());
    let mut bad = mine;
    bad.picture = Some(TipRef::Made(99));
    assert!(!bad.is_valid());
}

#[test]
fn every_ready_brush_paints_and_looks_its_own() {
    let mut looks = std::collections::HashSet::new();
    let all = built_in();
    assert_eq!(all.len(), 21, "as many as people can take in");
    for preset in all {
        assert!(preset.is_valid(), "{}", preset.name);
        if preset.kind() != paint::BrushKind::Paint {
            continue;
        }
        let mut harness = painting();
        let settings = brush(&mut harness);
        settings.brush.radius = 16.0;
        settings.brush.color = [120, 150, 70, 255];
        preset.apply(settings);
        assert!(preset.matches(settings), "{}", preset.name);
        across(&mut harness, 45.0);
        let image = layer(&harness);
        assert!(painted(&image) > 200, "{}", preset.name);
        let tiles: Vec<_> = image.tiles().iter().flatten().cloned().collect();
        assert!(looks.insert(tiles), "{} looks like another", preset.name);
    }
}

#[test]
fn a_picture_of_ones_own_is_brought_in_kept_and_missed() {
    let dir = std::env::temp_dir().join(format!("brush-tips-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let picture = dir.join("moss.png");
    image::GrayImage::from_fn(40, 30, |x, y| image::Luma([((x * y) % 256) as u8]))
        .save(&picture)
        .unwrap();
    let library = dir.join("library");
    let mut harness = painting_the_cube();
    harness.state_mut().workbench.info.alpha_library = Some(library.clone());
    harness.state_mut().workbench.attributes.sculpt.own_alphas = None;
    harness.run();
    harness.state_mut().workbench.bring_in_alpha(&picture);
    harness.run();
    let settings = *brush(&mut harness);
    assert_eq!(settings.brush.tip, Tip::Picture);
    assert!(matches!(settings.picture, Some(TipRef::Own(_))));
    assert!(harness.query_by_label("Tip moss").is_some(), "on the shelf");
    across(&mut harness, 40.0);
    let kept = set(&harness).layers[0].strokes[0].picture.clone();
    assert_eq!(kept.unwrap().name(), "moss");
    // Sculpting has it too.
    let own = harness
        .state()
        .workbench
        .attributes
        .sculpt
        .own_alphas
        .clone();
    assert_eq!(own.unwrap().len(), 1);
    // A brush kept with it, taken to another computer in a file.
    let mine = BrushPreset::of("Moss", brush(&mut harness));
    harness.state_mut().workbench.saved_brushes.push(mine);
    let (_, text) = harness
        .state()
        .workbench
        .preset_file(crate::paint_layers::presets::PresetKind::Brushes)
        .unwrap();
    let mut other = painting_the_cube();
    let elsewhere = dir.join("elsewhere");
    other.state_mut().workbench.info.alpha_library = Some(elsewhere.clone());
    other.state_mut().workbench.attributes.sculpt.own_alphas = None;
    let bench = &mut other.state_mut().workbench;
    bench.load_preset(std::path::Path::new("mine.paintpreset"), text.as_bytes());
    let loaded = bench.saved_brushes().last().unwrap().clone();
    loaded.apply(brush(&mut other));
    other.run();
    across(&mut other, 40.0);
    assert!(layer(&other) == layer(&harness), "the same strokes there");
    assert!(elsewhere.join("moss.png").exists(), "kept there too");
    // Loaded again, it isn't there twice.
    let bench = &mut other.state_mut().workbench;
    bench.load_preset(std::path::Path::new("mine.paintpreset"), text.as_bytes());
    assert_eq!(
        bench.attributes.sculpt.own_alphas.as_ref().unwrap().len(),
        1
    );
    assert_eq!(bench.saved_brushes().len(), 1);
    // Taken out: which brushes miss it is said, they paint round, and the
    // strokes keep theirs.
    harness.state_mut().workbench.forget_alpha("moss");
    assert!(note(&harness).contains("Moss"), "{}", note(&harness));
    harness.state_mut().workbench.attributes.tip_picture = None;
    harness.run();
    assert!(
        note(&harness).contains("paints round"),
        "{}",
        note(&harness)
    );
    across(&mut harness, 60.0);
    let strokes = &set(&harness).layers[0].strokes;
    assert!(strokes[0].picture.is_some() && strokes[1].picture.is_none());
    // A file that is no picture says so.
    let junk = dir.join("junk.png");
    std::fs::write(&junk, b"nothing").unwrap();
    harness.state_mut().workbench.bring_in_alpha(&junk);
    assert!(note(&harness).contains("junk"), "{}", note(&harness));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_painted_box_takes_the_brushes_form() {
    use super::box_painting_tests::{at, view_page};
    let mut harness = view_page();
    {
        let settings = brush(&mut harness);
        settings.brush.tip = Tip::Picture;
        settings.picture = Some(LEAF);
        settings.brush.form = everything();
        settings.brush.radius = 18.0;
        settings.brush.spacing = 0.6;
    }
    harness.run();
    let (a, b): (Pos2, Pos2) = (
        at(&mut harness, Vec2::new(0.3, 0.5)),
        at(&mut harness, Vec2::new(0.7, 0.55)),
    );
    stroke(&mut harness, a, b, Modifiers::NONE, PointerButton::Primary);
    let tap = at(&mut harness, Vec2::new(0.5, 0.2));
    stroke(
        &mut harness,
        tap,
        tap,
        Modifiers::NONE,
        PointerButton::Primary,
    );
    let bench = &mut harness.state_mut().workbench;
    let document = bench.document().clone();
    let image = bench.material().painting_image(&document).unwrap();
    assert!(painted(&image) > 300);
    // The tap painted its one dab.
    let n = image.size();
    let up: usize = (0..n)
        .flat_map(|x| (n / 10..n * 3 / 10).map(move |y| (x, y)))
        .filter(|(x, y)| image.pixel(*x, *y)[3] > 0)
        .count();
    assert!(up > 20, "{up}");
}

#[test]
fn the_cursor_has_the_brushs_shape() {
    let mut harness = painting();
    {
        let settings = brush(&mut harness);
        settings.brush.tip = Tip::Square;
        settings.brush.radius = 15.0;
        settings.brush.form.roundness = 0.25;
        settings.brush.form.turns = Turns::Fixed;
    }
    let at = on_screen(&harness, Vec3::new(0.0, -50.0, 50.0));
    harness.event(Event::PointerMoved(at));
    harness.run();
    let ring = harness.state().workbench.viewport.paint_ring().cloned();
    let edge: Vec<Vec3> = ring.expect("a ring").edge.concat();
    let far = |of: fn(&Vec3) -> f32| {
        let (low, high) = edge
            .iter()
            .map(of)
            .fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        high - low
    };
    // Lying level: four times as wide as high.
    let (wide, high) = (far(|p| p.x), far(|p| p.z));
    assert!((wide / high - 4.0).abs() < 0.4, "{wide} by {high}");
    // A plain brush's is the circle it was.
    brush(&mut harness).brush.form = Form::default();
    brush(&mut harness).brush.tip = Tip::Round;
    harness.event(Event::PointerMoved(at + vec2(1.0, 0.0)));
    harness.run();
    let ring = harness.state().workbench.viewport.paint_ring().cloned();
    let edge: Vec<Vec3> = ring.unwrap().edge.concat();
    let middle = edge.iter().sum::<Vec3>() / edge.len() as f32;
    let radii: Vec<f32> = edge.iter().map(|p| p.distance(middle)).collect();
    let most = radii.iter().copied().fold(0.0, f32::max);
    assert!(radii.iter().all(|r| *r > most * 0.9));
}

/// The ways of a stroke's dabs, after the first ones, for a mouse that goes
/// up a slope pixel by pixel from `from`: two along, one along and up.
fn ways_up_a_staircase(harness: &mut H, from: Pos2) -> Vec<Vec3> {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let mut at = from;
    harness.event(Event::PointerMoved(at));
    harness.step();
    harness.event(button(at, true));
    harness.step();
    for n in 0..66 {
        at += vec2(1.0, if n % 3 == 2 { -1.0 } else { 0.0 });
        harness.event(Event::PointerMoved(at));
        harness.step();
    }
    harness.event(button(at, false));
    harness.step();
    harness.step();
    let set = set(harness);
    let stroke = set.layers.last().unwrap().strokes.last().unwrap();
    let from = stroke.dabs.len() / 2;
    stroke.dabs[from..].iter().map(|d| d.way).collect()
}

#[test]
fn a_wide_flat_brush_takes_no_notice_of_the_mouses_pixels() {
    let spread = |ways: &[Vec3]| {
        let middle = ways.iter().copied().sum::<Vec3>().normalize();
        let off = |w: &Vec3| w.angle_between(middle).to_degrees();
        ways.iter().map(off).fold(0.0, f32::max)
    };
    let flat = |s: &mut BrushSettings| {
        s.brush.tip = Tip::Square;
        s.brush.radius = 20.0;
        s.brush.spacing = 0.03;
    };
    for alignment in [paint::Alignment::Wrap, paint::Alignment::Camera] {
        let mut harness = painting();
        // Near enough for the stroke to stay on the cube's front.
        let near = crate::viewport::Frame::Selected;
        harness.state_mut().workbench.viewport.frame(near);
        harness.run_steps(60);
        flat(brush(&mut harness));
        brush(&mut harness).brush.alignment = alignment;
        let from = on_screen(&harness, Vec3::new(-25.0, -50.0, 40.0));
        let ways = ways_up_a_staircase(&mut harness, from);
        assert!(ways.len() > 10);
        assert!(spread(&ways) < 6.0, "{alignment:?}: {}", spread(&ways));
        if alignment == paint::Alignment::Camera {
            continue;
        }
        // Bristle's own stripes go as they always did.
        brush(&mut harness).brush.tip = Tip::Bristle;
        let ways = ways_up_a_staircase(&mut harness, from);
        assert!(spread(&ways) > 15.0, "{}", spread(&ways));
    }
    let mut harness = painting_in_the_editor();
    flat(brush(&mut harness));
    let from = on_editor(&harness, Vec2::new(0.3, 0.5));
    let ways = ways_up_a_staircase(&mut harness, from);
    assert!(spread(&ways) < 6.0, "in the UV Editor: {}", spread(&ways));
}
