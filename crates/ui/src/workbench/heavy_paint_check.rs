//! The heavy painting check (Phase 11 milestone 10, decision 0188): a 4K
//! texture set of 20 layers on the cube, painted in the real interface,
//! timing what a person does against the targets: the first frame, brush
//! strokes small and large, undo and redo, and how much memory the history
//! keeps.
//!
//! Not part of the normal test run: `tools/heavy/heavy-check.sh` runs it
//! with the heavy-mesh check (release build). `HEAVY_TEXTURE` sets the
//! texture size (4096 as standard) and `HEAVY_LAYERS` the layer count (20).
//! For profiling, `HEAVY_REPEAT=radius:count` paints that many strokes of
//! that radius after the first frame, and nothing else.
//!
//! The targets allow for a two-core machine: a stroke's start mixes the
//! layers under the newly reached tiles and a brush as big as the object
//! reaches millions of texels at once; more cores make both quicker.

use super::brushing_tests::painting;
use super::heavy_check::{H, Report, on_screen, pointer, step};
use egui::Modifiers;
use egui_kittest::kittest::Queryable;
use glam::{Vec2, Vec3};
use paint::{Image, TextureSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A texture set of `layers` paint layers, `size` pixels across, each
/// painted over a quarter of its tiles (a different quarter each, so
/// every tile has paint in some layer), as a well-worked texture would be.
fn worked_set(size: u32, layers: usize) -> TextureSet {
    let mut set = TextureSet::new(size).expect("a texture size");
    for n in 0..layers {
        let path = set
            .add_paint_layer(&format!("Layer {n}"), None)
            .expect("room for the layer");
        let image: &mut Image = set
            .layer_mut(&path)
            .and_then(|l| l.image_mut())
            .expect("a paint layer");
        for index in 0..image.tile_count() {
            if (index + n) % 4 != 0 {
                continue;
            }
            // Half see-through, so every layer shows in the mix.
            let shade = (n * 12 % 256) as u8;
            let tile: Vec<u8> =
                [shade, 255 - shade, (index % 256) as u8, 128].repeat(paint::TILE_BYTES / 4);
            image.set_tile(index, Some(Arc::new(tile)));
        }
    }
    set
}

/// Paints on layer `index` from now on.
fn choose_layer(harness: &mut H, index: usize) {
    let bench = &mut harness.state_mut().workbench;
    bench.paint_layers.choose("Default", vec![index], false);
    step(harness);
}

/// Goes on until all of a stroke's paint is there (decision 0361), at a
/// screen's pace: frames without a pause would take the processor from the
/// paint, as no screen asks of the app.
fn catch_up(harness: &mut H) {
    const FRAME: Duration = Duration::from_micros(16_667);
    while harness.state().workbench.laying_paint() {
        let begun = Instant::now();
        step(harness);
        if harness.state().workbench.laying_paint() {
            std::thread::sleep(FRAME.saturating_sub(begun.elapsed()));
        }
    }
}

/// A stroke across the cube's front with a brush of `radius` points,
/// timing its start, each frame of it and its end against `target_ms`.
fn timed_stroke(
    harness: &mut H,
    report: &mut Report,
    radius: f32,
    what: [&'static str; 3],
    targets_ms: [u64; 3],
) {
    let from = on_screen(harness, Vec3::new(-40.0, -50.0, 50.0));
    let to = on_screen(harness, Vec3::new(40.0, -50.0, 50.0));
    harness.state_mut().workbench.attributes.brush.brush.radius = radius;
    pointer(harness, from, None, Modifiers::NONE);
    step(harness);
    report.frames(harness, what[0], targets_ms[0], 1, |h, _| {
        pointer(h, from, Some(true), Modifiers::NONE);
    });
    report.frames(harness, what[1], targets_ms[1], 20, |h, i| {
        let t = (i + 1) as f32 / 20.0;
        pointer(h, from + (to - from) * t, None, Modifiers::NONE);
    });
    let let_go = Instant::now();
    report.frames(harness, what[2], targets_ms[2], 1, |h, _| {
        pointer(h, to, Some(false), Modifiers::NONE);
    });
    catch_up(harness);
    report.record("Its end is there after", let_go.elapsed(), targets_ms[1]);
    step(harness);
}

/// The same with a brush that follows the stroke, whose first dab waits
/// until the stroke has gone somewhere: its start is its first
/// [`WAITING`] frames, one of which shows that dab.
fn timed_following_stroke(
    harness: &mut H,
    report: &mut Report,
    radius: f32,
    what: [&'static str; 3],
    targets_ms: [u64; 3],
) {
    let from = on_screen(harness, Vec3::new(-40.0, -50.0, 50.0));
    let to = on_screen(harness, Vec3::new(40.0, -50.0, 50.0));
    let along = |i: usize| from + (to - from) * (i as f32 / 20.0);
    harness.state_mut().workbench.attributes.brush.brush.radius = radius;
    pointer(harness, from, None, Modifiers::NONE);
    step(harness);
    pointer(harness, from, Some(true), Modifiers::NONE);
    step(harness);
    report.frames(harness, what[0], targets_ms[0], WAITING, |h, i| {
        pointer(h, along(i + 1), None, Modifiers::NONE);
    });
    report.frames(harness, what[1], targets_ms[1], 20 - WAITING, |h, i| {
        pointer(h, along(WAITING + i + 1), None, Modifiers::NONE);
    });
    let let_go = Instant::now();
    report.frames(harness, what[2], targets_ms[2], 1, |h, _| {
        pointer(h, to, Some(false), Modifiers::NONE);
    });
    catch_up(harness);
    report.record("Its end is there after", let_go.elapsed(), targets_ms[1]);
    step(harness);
}

/// The heavy painting check. Prints a table and fails if a target is
/// missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn heavy_paint_check() {
    let size: u32 = std::env::var("HEAVY_TEXTURE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4096);
    let layers: usize = std::env::var("HEAVY_LAYERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20);
    let mut report = Report::default();
    let mut harness = painting();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    let set = report.once(
        "Make the test texture set (not timed against users)",
        60_000,
        || worked_set(size, layers),
    );
    {
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection([cube]);
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(scene::Command::SetTexture(texture)).unwrap();
        doc.execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(set),
        })
        .unwrap();
    }
    report.frames(
        &mut harness,
        "First frame showing it (mixing every layer)",
        3_000,
        1,
        |_, _| {},
    );
    // For profiling: HEAVY_REPEAT=radius:count strokes, and nothing else.
    if let Some((radius, count)) = std::env::var("HEAVY_REPEAT").ok().and_then(|v| {
        let (r, n) = v.split_once(':')?;
        Some((r.parse::<f32>().ok()?, n.parse::<usize>().ok()?))
    }) {
        for _ in 0..count {
            timed_stroke(
                &mut harness,
                &mut report,
                radius,
                ["Start", "Each frame", "End"],
                [100, 50, 50],
            );
        }
        report.print_titled("Repeated strokes (profiling)");
        return;
    }
    // The history from here on: the set itself is one big step.
    let history_before = harness.state().workbench.document().history_memory();
    report.frames(
        &mut harness,
        "A frame where nothing changes",
        16,
        10,
        |_, _| {},
    );

    // A stroke across the cube's front: small, then large.
    timed_stroke(
        &mut harness,
        &mut report,
        20.0,
        [
            "Start a stroke (20-point brush)",
            "Paint with it (each frame)",
            "Finish the stroke",
        ],
        [100, 50, 50],
    );
    timed_stroke(
        &mut harness,
        &mut report,
        200.0,
        [
            "Start a stroke (200 points: the whole cube)",
            "Paint with it (each frame)",
            "Finish the stroke",
        ],
        [500, 150, 50],
    );
    for what in [
        ["Undo a stroke", "Redo it"],
        ["Undo a stroke on the lowest layer", "Redo that"],
    ] {
        report.frames(&mut harness, what[0], 150, 1, |h, _| {
            h.state_mut().workbench.document_mut().undo();
        });
        report.frames(&mut harness, what[1], 150, 1, |h, _| {
            h.state_mut().workbench.document_mut().redo();
        });
        if what[0] != "Undo a stroke" {
            break;
        }
        // The same strokes on the lowest layer, under all the others (the
        // painter's review found only the top one was checked, R8).
        choose_layer(&mut harness, 0);
        timed_stroke(
            &mut harness,
            &mut report,
            60.0,
            [
                "Start a stroke on the lowest layer (60 points)",
                "Paint there (each frame)",
                "Finish that stroke",
            ],
            [250, 100, 50],
        );
        timed_stroke(
            &mut harness,
            &mut report,
            200.0,
            [
                "Start a stroke there (200 points)",
                "Paint there with it (each frame)",
                "Finish that one",
            ],
            [500, 150, 50],
        );
        // (What waited for the next frames.)
        for _ in 0..40 {
            step(&mut harness);
        }
    }
    choose_layer(&mut harness, layers - 1);

    // The history after many strokes: only the tiles each touched.
    for i in 0..20 {
        let y = 20.0 + i as f32 * 3.0;
        let a = on_screen(&harness, Vec3::new(-40.0, -50.0, y));
        let b = on_screen(&harness, Vec3::new(40.0, -50.0, y));
        harness.state_mut().workbench.attributes.brush.brush.radius = 10.0;
        pointer(&mut harness, a, None, Modifiers::NONE);
        step(&mut harness);
        pointer(&mut harness, a, Some(true), Modifiers::NONE);
        step(&mut harness);
        pointer(&mut harness, b, None, Modifiers::NONE);
        step(&mut harness);
        pointer(&mut harness, b, Some(false), Modifiers::NONE);
        step(&mut harness);
    }
    let history = harness.state().workbench.document().history_memory() - history_before;
    let layer_bytes = (size as usize).pow(2) * 4;
    let ok = report.print_titled(&format!(
        "Heavy painting check: a {size} px texture set of {layers} layers"
    ));
    println!(
        "The history's growth over 24 strokes: {:.0} MB (one full layer is {:.0} MB)",
        history as f64 / 1e6,
        layer_bytes as f64 / 1e6
    );
    // Each stroke keeps only the tiles it touched: far less than a layer
    // a stroke, though two of them went over the whole cube.
    assert!(
        history < layer_bytes * 3,
        "the history keeps too much: {history} bytes"
    );
    assert!(ok, "some steps missed their targets (marked SLOW)");
}

/// The layer list with 200 layers (decision 0340): dragging one through it
/// must stay as smooth as with a few. Prints a table and fails if a target
/// is missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn a_layer_is_dragged_among_200_smoothly() {
    const COUNT: usize = 200;
    let size = 4096;
    let mut report = Report::default();
    let mut harness = painting();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    // Each painted over a quarter of its tiles; the tiles themselves are
    // shared, or they would take gigabytes.
    let mut set = worked_set(size, 4);
    let four = set.layers.clone();
    set.layers = (0..COUNT)
        .map(|n| {
            let mut layer = four[n % 4].clone();
            layer.name = format!("L{n}");
            layer
        })
        .collect();
    {
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection([cube]);
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(scene::Command::SetTexture(texture)).unwrap();
        doc.execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(set),
        })
        .unwrap();
    }
    let settle = |h: &mut H| {
        step(h);
        while h.state().workbench.drawing.busy() {
            std::thread::sleep(Duration::from_millis(20));
            step(h);
        }
    };
    settle(&mut harness);
    let row = |h: &H, name: &str| h.get_by_label(&format!("Layer {name}")).rect().center();
    report.frames(
        &mut harness,
        "A frame with 200 layers listed",
        16,
        10,
        |_, _| {},
    );
    // Down the rows seen, held near the end so that the list scrolls, and
    // back up.
    let from = row(&harness, "L199");
    let far = from + egui::vec2(0.0, 250.0);
    pointer(&mut harness, from, None, Modifiers::NONE);
    step(&mut harness);
    pointer(&mut harness, from, Some(true), Modifiers::NONE);
    step(&mut harness);
    report.frames(
        &mut harness,
        "Drag a layer down them (each frame)",
        16,
        60,
        |h, i| {
            let t = (i as f32 / 20.0).min(1.0);
            pointer(h, from + (far - from) * t, None, Modifiers::NONE);
        },
    );
    let to = row(&harness, "L195") + egui::vec2(0.0, 10.0);
    pointer(&mut harness, to, None, Modifiers::NONE);
    step(&mut harness);
    report.frames(&mut harness, "Let it go", 150, 1, |h, _| {
        pointer(h, to, Some(false), Modifiers::NONE);
    });
    let layers = |h: &H| {
        let scene = h.state().workbench.document().scene();
        scene.paint().set("Default").unwrap().layers.clone()
    };
    let moved = layers(&harness);
    let at = moved.iter().position(|l| l.name == "L199").unwrap();
    assert!(at < COUNT - 1, "it was moved, to {at}");
    settle(&mut harness);
    // The eye of a row in sight (the list has been scrolled), and again.
    let eye = |h: &H, n: usize| h.get_by_label(&format!("Hide L{n}")).rect().center();
    let at = (0..COUNT)
        .filter(|n| *n != COUNT - 1)
        .map(|n| eye(&harness, n))
        .find(|at| (from.y..far.y).contains(&at.y))
        .expect("a row in sight");
    for (what, shown_alone) in [("Show only one of them", true), ("Show all again", false)] {
        pointer(&mut harness, at, None, Modifiers::ALT);
        step(&mut harness);
        pointer(&mut harness, at, Some(true), Modifiers::ALT);
        step(&mut harness);
        report.frames(&mut harness, what, 150, 2, |h, i| {
            if i == 0 {
                pointer(h, at, Some(false), Modifiers::ALT);
            }
        });
        settle(&mut harness);
        let alone = harness.state().workbench.paint_layers.alone().is_some();
        assert_eq!(alone, shown_alone, "{what}");
    }
    let ok = report.print_titled("Heavy painting check: 200 layers of 4096 px in the list");
    assert!(ok, "some steps missed their targets (marked SLOW)");
}

/// A texture set as a finished painting is: a base with fine grain all over,
/// and `layers` - 1 layers of soft, grainy paint over a third of it each.
fn finished_set(size: u32, layers: usize) -> TextureSet {
    let mut set = TextureSet::new(size).expect("a texture size");
    let across = size.div_ceil(paint::TILE);
    for n in 0..layers {
        let mut image = Image::new(size).expect("a texture size");
        for index in 0..image.tile_count() as u32 {
            let (tx, ty) = (index % across, index / across);
            if n > 0 && !(tx / 3 + ty / 3 + n as u32).is_multiple_of(3) {
                continue;
            }
            let mut tile = Vec::with_capacity(paint::TILE_BYTES);
            for y in 0..paint::TILE {
                for x in 0..paint::TILE {
                    let (px, py) = (tx * paint::TILE + x, ty * paint::TILE + y);
                    let mut noise = px.wrapping_mul(0x9e37_79b9) ^ py.wrapping_mul(0x85eb_ca6b);
                    noise = (noise ^ (noise >> 15)).wrapping_mul(0x2c1b_3c6d + n as u32);
                    let grain = (noise >> 28) as u8;
                    let shade = (px as f32 * 0.01 + n as f32).sin() * 60.0 + 120.0;
                    let alpha = match n {
                        0 => 255,
                        _ => ((py as f32 * 0.02).sin() * 100.0 + 150.0).min(255.0) as u8,
                    };
                    let v = shade as u8 + grain;
                    tile.extend_from_slice(&[v, v / 2 + 20, 90 + grain, alpha]);
                }
            }
            image.set_tile(index as usize, Some(Arc::new(tile)));
        }
        set.layers
            .push(paint::Layer::paint(format!("Layer {n}"), image));
    }
    set
}

/// A Colour change on a finished painting (decision 0348), over it all and
/// under it all: its slider dragged, its eye, and painting beneath it.
/// Prints a table and fails if a target is missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn a_colour_change_shows_at_once_on_a_big_painting() {
    use egui::accesskit::Role;
    let number = |name: &str, standard: usize| {
        let read = std::env::var(name).ok().and_then(|v| v.parse().ok());
        read.unwrap_or(standard)
    };
    let size = number("HEAVY_TEXTURE", 4096) as u32;
    let layers = number("HEAVY_LAYERS", 20);
    let mut report = Report::default();
    let mut harness = painting();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    let painting = finished_set(size, layers);
    {
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection([cube]);
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(scene::Command::SetTexture(texture)).unwrap();
    }
    let settle = |h: &mut H| {
        step(h);
        while h.state().workbench.drawing.busy() {
            std::thread::sleep(Duration::from_millis(5));
            step(h);
        }
    };
    // Beside the same painting without one, whose top layer's opacity is
    // dragged instead.
    for (at, slider, what) in [
        (
            None,
            "Opacity",
            [
                "Without one: start dragging the top layer's opacity",
                "Drag it (each frame)",
                "Let it go, until it shows exactly",
                "Hide the layer with its eye",
                "Show it again",
                "Start a stroke on the lowest layer (60 points)",
                "Paint there (each frame)",
                "Finish the stroke",
            ],
        ),
        (
            Some(layers),
            "Warmth",
            [
                "Over it all: start dragging Warmth",
                "Drag it (each frame)",
                "Let it go, until it shows exactly",
                "Hide it with its eye",
                "Show it again",
                "Start a stroke on the lowest layer (60 points)",
                "Paint there (each frame)",
                "Finish the stroke",
            ],
        ),
        (
            Some(1),
            "Warmth",
            [
                "Under the rest: start dragging Warmth",
                "Drag it (each frame)",
                "Let it go, until it shows exactly",
                "Hide it with its eye",
                "Show it again",
                "Start a stroke on the lowest layer (60 points)",
                "Paint there (each frame)",
                "Finish the stroke",
            ],
        ),
    ] {
        let mut set = painting.clone();
        // (Something done already, so that no texel goes the short way.)
        let start = paint::ColourLook::Stronger.on(&paint::ColourChange::default());
        if let Some(at) = at {
            set.layers.insert(at, paint::Layer::change("Warmer", start));
        }
        let chosen = at.unwrap_or(layers - 1);
        let name = set.layers[chosen].name.clone();
        let doc = harness.state_mut().workbench.document_mut();
        doc.execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(set),
        })
        .unwrap();
        choose_layer(&mut harness, chosen);
        settle(&mut harness);
        let row = |h: &H| {
            let row = h.get_by_label(slider).rect().center().y;
            h.query_all_by_role(Role::Slider)
                .map(|n| n.rect())
                .find(|r| r.y_range().contains(row))
                .expect("the slider")
        };
        // (It scrolls to a place over some frames.)
        let bring = |h: &mut H, label: &str| {
            h.get_by_label(label).scroll_to_me();
            for _ in 0..40 {
                step(h);
            }
        };
        bring(&mut harness, slider);
        let bar = row(&harness);
        // From the middle, or, for the opacity, from its end.
        let (from, way) = match at {
            Some(_) => (bar.center(), 1.0),
            None => (bar.right_center() - egui::vec2(8.0, 0.0), -1.0),
        };
        let layer_now = |h: &H| {
            let scene = h.state().workbench.document().scene();
            scene.paint().set("Default").unwrap().layers[chosen].clone()
        };
        let before = layer_now(&harness);
        pointer(&mut harness, from, None, Modifiers::NONE);
        step(&mut harness);
        pointer(&mut harness, from, Some(true), Modifiers::NONE);
        step(&mut harness);
        let to = |i: usize| from + egui::vec2(bar.width() * 0.015 * way * (i + 4) as f32, 0.0);
        // The first frames make the painting's small copy.
        report.frames(&mut harness, what[0], 250, 4, |h, i| {
            pointer(h, to(i), None, Modifiers::NONE);
        });
        // (The layer's small copy can come later: it covers a part.)
        let target = if at.is_some() { 60 } else { 250 };
        report.frames(&mut harness, what[1], target, 20, |h, i| {
            pointer(h, to(i + 4), None, Modifiers::NONE);
        });
        pointer(&mut harness, to(23), Some(false), Modifiers::NONE);
        step(&mut harness);
        assert_ne!(layer_now(&harness), before, "{slider} was dragged");
        report.once(what[2], 2_000, || settle(&mut harness));
        for (eye, what) in [("Hide", what[3]), ("Show", what[4])] {
            let eye = format!("{eye} {name}");
            bring(&mut harness, &eye);
            let at = harness.get_by_label(&eye).rect().center();
            pointer(&mut harness, at, None, Modifiers::NONE);
            step(&mut harness);
            pointer(&mut harness, at, Some(true), Modifiers::NONE);
            step(&mut harness);
            report.frames(&mut harness, what, 250, 2, |h, i| {
                if i == 0 {
                    pointer(h, at, Some(false), Modifiers::NONE);
                }
            });
            settle(&mut harness);
        }
        choose_layer(&mut harness, 0);
        timed_stroke(
            &mut harness,
            &mut report,
            60.0,
            [what[5], what[6], what[7]],
            [500, 200, 50],
        );
        settle(&mut harness);
    }
    let ok = report.print_titled(&format!(
        "Heavy painting check: a Colour change on a {size} px painting of {layers} layers"
    ));
    assert!(ok, "some steps missed their targets (marked SLOW)");
}

/// Unwrap History with a finished painting (decision 0346): the window's
/// part of keeping a version, putting it away beside it, and a project with
/// ten of them. Prints a table and fails if a target is missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn versions_of_a_finished_painting_are_kept_beside_the_work() {
    use std::time::{Duration, Instant};
    let number = |name: &str, standard: usize| {
        let read = std::env::var(name).ok().and_then(|v| v.parse().ok());
        read.unwrap_or(standard)
    };
    let size = number("HISTORY_TEXTURE", 2048) as u32;
    let layers = number("HISTORY_LAYERS", 10);
    let mut report = Report::default();
    let mut harness = painting();
    // As the app does: nothing is waited for.
    crate::background::ANSWER_WAIT.set(Duration::ZERO);
    harness.state_mut().workbench.long_work.patience = Duration::from_millis(50);
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    {
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection([cube]);
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(scene::Command::SetTexture(texture)).unwrap();
        doc.execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(finished_set(size, layers)),
        })
        .unwrap();
    }
    let settle = |h: &mut H| {
        step(h);
        while h.state().workbench.drawing.busy() || h.state().workbench.long_work.busy() {
            std::thread::sleep(Duration::from_millis(5));
            step(h);
        }
        step(h);
    };
    settle(&mut harness);
    let saved = |h: &H| {
        let start = Instant::now();
        let bytes = fileio::project::to_bytes(h.state().workbench.document()).unwrap();
        (bytes.len(), start.elapsed())
    };
    let (without, took) = saved(&harness);
    report.record("Save it without versions", took, 60_000);
    let mut keeping = Duration::ZERO;
    let mut away = Duration::ZERO;
    let mut frame = Duration::ZERO;
    // (The first may lie as it did already.)
    for i in 0..=scene::MAX_AUTOMATIC as u32 {
        let w = &mut harness.state_mut().workbench;
        w.uv_settings.padding = 4 + (i % 2) * 60;
        w.run_pack();
        while harness.state().workbench.long_work.busy() {
            std::thread::sleep(Duration::from_millis(5));
            let ctx = harness.ctx.clone();
            harness.state_mut().workbench.poll_long_work(&ctx);
        }
        let w = &mut harness.state_mut().workbench;
        let newest = |w: &crate::Workbench| w.document().scene().versions().last().map(|v| v.id);
        let was = newest(w);
        let start = Instant::now();
        w.watch_unwrap();
        keeping = keeping.max(start.elapsed());
        let now = newest(w);
        assert!(now != was || i == 0, "{i}: {now:?}");
        let list = w.document().scene().versions().to_vec();
        // Timed on its own every other time, else beside the frames.
        if let Some((last, others)) = list.split_last().filter(|_| i % 2 == 1) {
            let start = Instant::now();
            last.put_away(others);
            away = away.max(start.elapsed());
        }
        loop {
            let one = Instant::now();
            step(&mut harness);
            frame = frame.max(one.elapsed());
            let w = &harness.state().workbench;
            let mut versions = w.document().scene().versions().iter();
            if versions.all(scene::UvVersion::is_put_away)
                && !w.drawing.busy()
                && !w.long_work.busy()
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
    report.record("Keep a version (the window's part)", keeping, 5);
    report.record("The slowest frame while its paint moves", frame, 150);
    report.record("Put one away, on another thread", away, 30_000);
    let doc = harness.state().workbench.document();
    let list = doc.scene().versions();
    let taken = scene::versions::bytes_taken(list);
    let count = list.len();
    let (with, took) = saved(&harness);
    report.record("Save it with its versions", took, 60_000);
    let bytes = fileio::project::to_bytes(harness.state().workbench.document()).unwrap();
    report.once("Open it", 60_000, || {
        fileio::project::from_bytes(&bytes).unwrap()
    });
    let ok = report.print_titled(&format!(
        "Unwrap History: a {size} px painting of {layers} layers"
    ));
    println!(
        "The project: {:.1} MB without versions, {:.1} MB with {count} ({:.1} MB of versions, {:.1} \
         MB each)",
        without as f64 / 1e6,
        with as f64 / 1e6,
        taken as f64 / 1e6,
        taken as f64 / 1e6 / count.max(1) as f64
    );
    crate::background::ANSWER_WAIT.set(Duration::from_secs(600));
    assert!(ok, "some steps missed their targets (marked SLOW)");
}

/// Pictures as tips and dabs that vary on a big painting (decision 0349): a
/// 200-point leaf, and leaves of 60 points in colours of their own, scattered
/// two widths wide and growing from the stroke (decision 0351), beside the
/// round brush of the same size. Prints a table and fails if a target is
/// missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn picture_tips_and_scatter_keep_up_on_a_big_painting() {
    use crate::brush_bar::built_in;
    let number = |name: &str, standard: usize| {
        let read = std::env::var(name).ok().and_then(|v| v.parse().ok());
        read.unwrap_or(standard)
    };
    let size = number("HEAVY_TEXTURE", 4096) as u32;
    let layers = number("HEAVY_LAYERS", 20);
    let mut report = Report::default();
    let mut harness = painting();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    harness.state_mut().workbench.brushing.trial.as_the_app_does = true;
    {
        let doc = harness.state_mut().workbench.document_mut();
        doc.set_selection([cube]);
        let mut texture = doc.scene().texture();
        texture.size = size;
        doc.execute(scene::Command::SetTexture(texture)).unwrap();
        doc.execute(scene::Command::SetTextureSet {
            material: "Default".into(),
            set: Some(worked_set(size, layers)),
        })
        .unwrap();
    }
    // (All mixed before a stroke begins: what is still mixed beside it would
    // take the processor from its paint.)
    let settle = |h: &mut H| {
        for _ in 0..40 {
            step(h);
        }
        while h.state().workbench.drawing.busy() {
            std::thread::sleep(Duration::from_millis(10));
            step(h);
        }
    };
    settle(&mut harness);
    let take = |h: &mut H, name: &str, change: &dyn Fn(&mut crate::attributes::BrushSettings)| {
        let settings = &mut h.state_mut().workbench.attributes.brush;
        let preset = built_in().into_iter().find(|b| b.name == name);
        preset.expect("a ready brush").apply(settings);
        change(settings);
        settle(h);
    };
    take(&mut harness, "Hard round", &|_| {});
    timed_stroke(
        &mut harness,
        &mut report,
        60.0,
        [
            "Hard round, 60 points: start",
            "Paint with it (each frame)",
            "Finish",
        ],
        [250, 100, 50],
    );
    take(&mut harness, "Leaves", &|s| {
        s.brush.form = Default::default();
    });
    timed_following_stroke(
        &mut harness,
        &mut report,
        200.0,
        [
            "A leaf of 200 points: its first dab",
            "Paint with it (each frame)",
            "Finish",
        ],
        PICTURE_MS,
    );
    // Close together: every texel read again and again.
    take(&mut harness, "Leaves", &|s| {
        s.brush.form = Default::default();
        s.brush.spacing = 0.1;
    });
    timed_following_stroke(
        &mut harness,
        &mut report,
        200.0,
        [
            "The same, 10% apart: its first dab",
            "Paint with it (each frame)",
            "Finish",
        ],
        PICTURE_MS,
    );
    take(&mut harness, "Leaves", &|s| {
        s.brush.form.grow = None;
        s.brush.form.vary.place = paint::Vary::MOST_PLACE;
        s.brush.spacing = 0.15;
    });
    timed_following_stroke(
        &mut harness,
        &mut report,
        60.0,
        [
            "Scattered leaves of 60 points: the first",
            "Paint with them (each frame)",
            "Finish",
        ],
        SCATTER_MS,
    );
    // The same, growing from the stroke (decision 0351): the last frame lays
    // those that waited to lie on top, and the leaf at the end.
    take(&mut harness, "Leaves", &|s| s.brush.spacing = 0.15);
    timed_following_stroke(
        &mut harness,
        &mut report,
        60.0,
        [
            "Growing leaves of 60 points: the first",
            "Paint with them (each frame)",
            "Finish",
        ],
        SCATTER_MS,
    );
    report.frames(&mut harness, "Undo that", 150, 1, |h, _| {
        h.state_mut().workbench.document_mut().undo();
    });
    let ok = report.print_titled(&format!(
        "Heavy painting check: picture tips and scatter, {size} px, {layers} layers"
    ));
    assert!(ok, "some steps missed their targets (marked SLOW)");
}

/// How many frames a brush that follows the stroke has to show its first
/// dab.
const WAITING: usize = 4;
/// What a 200-point picture tip may take on a two-core machine: its start,
/// each frame and its end. Every leaf lands on texels the stroke hasn't
/// touched yet, so a frame that lays one costs up to half a start.
const PICTURE_MS: [u64; 3] = [500, 250, 50];
/// And leaves of 60 points scattered wide, for the same reason.
const SCATTER_MS: [u64; 3] = [250, 200, 50];

/// How long a frame may take while a line or a shape follows the pointer:
/// as with a small brush, and, as big as the model, as with a big one.
const SHOWN_MS: [u64; 2] = [50, 150];

/// How long the paint of a line may take on its own thread while the
/// pointer moves, and how long until the true one is there once it stands
/// still: 40 points wide and 200. (Measured on two cores: 77 and 229 ms, 335
/// and 611 on the cube; 184 and 443, 510 and 898 on the ball.)
const LINE_MS: [(u64, u64); 2] = [(300, 700), (800, 1400)];

/// Lines and shapes shown before they are painted, and laid, on a big
/// painting (decision 0350): on the cube, and on a ball of 200 000 triangles.
/// Prints a table for each and fails if a target is missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn lines_and_shapes_follow_the_pointer_on_a_big_painting() {
    use crate::attributes::{PaintTool, ShapeKind, ShapeLays};
    let number = |name: &str, standard: usize| {
        let read = std::env::var(name).ok().and_then(|v| v.parse().ok());
        read.unwrap_or(standard)
    };
    let size = number("HEAVY_TEXTURE", 4096) as u32;
    let layers = number("HEAVY_LAYERS", 20);
    let mut fine = true;
    for ball in [false, true] {
        let mut report = Report::default();
        let mut harness = painting();
        let cube = harness.state().workbench.document().scene().walk()[0].0;
        (harness.state_mut().workbench.drawing).mix_as_the_app_does();
        harness.state_mut().workbench.brushing.trial.as_the_app_does = true;
        {
            let doc = harness.state_mut().workbench.document_mut();
            let mut texture = doc.scene().texture();
            texture.size = size;
            doc.execute(scene::Command::SetTexture(texture)).unwrap();
            if ball {
                doc.set_selection([cube]);
                let shape = mesh::Primitive::Sphere(mesh::SphereParams {
                    radius: 50.0,
                    sides: 448,
                    rings: 224,
                });
                doc.execute(scene::Command::Delete(vec![cube])).unwrap();
                doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(shape)))
                    .unwrap();
            }
            let id = doc.scene().walk()[0].0;
            doc.set_selection([id]);
            doc.execute(scene::Command::SetTextureSet {
                material: "Default".into(),
                set: Some(worked_set(size, layers)),
            })
            .unwrap();
        }
        let settle = |h: &mut H| {
            step(h);
            for _ in 0..400 {
                if !h.state().workbench.drawing.busy() && !h.state().workbench.brushing.trial.busy()
                {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
                step(h);
            }
            step(h);
        };
        settle(&mut harness);
        // On the front of either: half a metre up, 40 cm to each side.
        let deep = if ball { 0.0 } else { -50.0 };
        let middle = on_screen(&harness, Vec3::new(0.0, deep, 50.0));
        let side = on_screen(&harness, Vec3::new(38.0, deep, 50.0));
        let far = (side - middle).length();
        let at = |x: f32, y: f32| middle + egui::vec2(x, y) * far;
        let click = |h: &mut H, p: egui::Pos2, keys: Modifiers| {
            pointer(h, p, None, keys);
            step(h);
            pointer(h, p, Some(true), keys);
            step(h);
            pointer(h, p, Some(false), keys);
            settle(h);
        };
        // (Once for the shape's own preparations, not timed here.)
        harness.state_mut().workbench.attributes.brush.brush.radius = 20.0;
        click(&mut harness, at(-0.9, 0.0), Modifiers::NONE);
        click(&mut harness, at(-0.9, 0.0), Modifiers::NONE);
        for ((radius, limits), what) in [
            (
                (20.0, LINE_MS[0]),
                [
                    "Shift held, a line of 20 points shown (each frame)",
                    "From the pointer standing still to its line seen",
                    "Click: it is painted",
                ],
            ),
            (
                (100.0, LINE_MS[1]),
                [
                    "The same with 100 points (each frame)",
                    "From the pointer standing still to its line seen",
                    "Click: it is painted",
                ],
            ),
        ] {
            harness.state_mut().workbench.attributes.brush.brush.radius = radius;
            let to = |i: usize| at(0.9, (i as f32 * 0.35).sin() * 0.6);
            harness.event(egui::Event::ModifiersChanged(Modifiers::SHIFT));
            pointer(&mut harness, to(0), None, Modifiers::SHIFT);
            settle(&mut harness);
            report.frames(&mut harness, what[0], SHOWN_MS[0], 30, |h, i| {
                pointer(h, to(i), None, Modifiers::SHIFT);
            });
            let stood = std::time::Instant::now();
            loop {
                let trial = &harness.state().workbench.brushing.trial;
                if trial.is_shown() && !trial.busy() {
                    break;
                }
                assert!(stood.elapsed().as_secs() < 60, "{}: never seen", what[0]);
                step(&mut harness);
            }
            let took = stood.elapsed();
            let trial = &harness.state().workbench.brushing.trial;
            report.record(
                "Painting it while the pointer moves",
                trial.rough_took,
                limits.0,
            );
            report.record(what[1], took, limits.1);
            settle(&mut harness);
            report.frames(&mut harness, what[2], 500, 2, |h, i| {
                pointer(h, to(29), Some(i == 0), Modifiers::SHIFT);
            });
            harness.event(egui::Event::ModifiersChanged(Modifiers::NONE));
            pointer(&mut harness, at(-0.9, 0.0), None, Modifiers::NONE);
            settle(&mut harness);
        }
        let undo = |h: &mut H, report: &mut Report| {
            report.frames(h, "Undo it", 150, 1, |h, _| {
                h.state_mut().workbench.document_mut().undo();
            });
        };
        undo(&mut harness, &mut report);
        settle(&mut harness);
        for (kind, lays, reach, what) in [
            (
                ShapeKind::Rectangle,
                ShapeLays::Filled,
                0.4,
                [
                    "A rectangle a third as wide drawn (each frame)",
                    "Turned and moved (each frame)",
                    "Enter: it is laid",
                ],
            ),
            (
                ShapeKind::Ellipse,
                ShapeLays::Filled,
                1.4,
                [
                    "An ellipse as big as the model drawn (each frame)",
                    "Turned and moved (each frame)",
                    "Enter: it is laid",
                ],
            ),
            (
                ShapeKind::Rectangle,
                ShapeLays::Both,
                1.0,
                [
                    "A big one with its outline drawn (each frame)",
                    "Turned and moved (each frame)",
                    "Enter: it is laid",
                ],
            ),
        ] {
            let brush = &mut harness.state_mut().workbench.attributes.brush;
            brush.choose_shapes(Some(kind));
            brush.shape.lays = lays;
            let shown = SHOWN_MS[usize::from(reach >= 1.0)];
            brush.brush.radius = 12.0;
            pointer(&mut harness, at(-reach, -reach), None, Modifiers::NONE);
            settle(&mut harness);
            pointer(
                &mut harness,
                at(-reach, -reach),
                Some(true),
                Modifiers::NONE,
            );
            step(&mut harness);
            report.frames(&mut harness, what[0], shown, 30, |h, i| {
                let t = (i + 1) as f32 / 30.0;
                let to = -reach + 2.0 * reach * t;
                pointer(h, at(to, to), None, Modifiers::NONE);
            });
            pointer(&mut harness, at(reach, reach), Some(false), Modifiers::NONE);
            settle(&mut harness);
            pointer(&mut harness, middle, None, Modifiers::NONE);
            step(&mut harness);
            pointer(&mut harness, middle, Some(true), Modifiers::NONE);
            step(&mut harness);
            report.frames(&mut harness, what[1], shown, 30, |h, i| {
                let by = Vec2::from_angle(i as f32 * 0.3) * 0.1;
                pointer(h, at(by.x, by.y), None, Modifiers::NONE);
            });
            pointer(&mut harness, middle, Some(false), Modifiers::NONE);
            step(&mut harness);
            // At once, whether its paint is ready or not.
            report.frames(&mut harness, what[2], 500, 1, |h, _| {
                h.key_press(egui::Key::Enter);
            });
            let waits = harness.state().workbench.brushing.shaping.waits();
            assert!(!waits, "{}", what[2]);
            settle(&mut harness);
            undo(&mut harness, &mut report);
            settle(&mut harness);
        }
        harness.state_mut().workbench.attributes.brush.tool = PaintTool::Brush;
        fine &= report.print_titled(&format!(
            "Lines and shapes: a {size} px painting of {layers} layers, on {}",
            if ball {
                "a ball of 200 000 triangles"
            } else {
                "the cube"
            }
        ));
    }
    assert!(fine, "some steps missed their targets (marked SLOW)");
}

/// What rounds 7 to 10 of the painter's overhaul left to measure on a dense
/// shape, a ball of 200 000 triangles under a 4096 px painting: growing
/// leaves with their outline (decision 0351), a big brush through a stencil
/// and a decal as big as the ball dragged over it (0353), strokes that stay
/// on a piece, a part or the selection (0354), touching up a smart mask
/// (0356). Prints a table and fails if a target is missed.
#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn stencils_decals_and_areas_keep_up_on_a_dense_ball() {
    use crate::attributes::{PictureFor, StayOn};
    let number = |name: &str, standard: usize| {
        let read = std::env::var(name).ok().and_then(|v| v.parse().ok());
        read.unwrap_or(standard)
    };
    let size = number("HEAVY_TEXTURE", 4096) as u32;
    let layers = number("HEAVY_LAYERS", 20);
    let mut report = Report::default();
    let mut harness = painting();
    (harness.state_mut().workbench.drawing).mix_as_the_app_does();
    harness.state_mut().workbench.brushing.trial.as_the_app_does = true;
    let doc = harness.state_mut().workbench.document_mut();
    let cube = doc.scene().walk()[0].0;
    let mut texture = doc.scene().texture();
    texture.size = size;
    doc.execute(scene::Command::SetTexture(texture)).unwrap();
    doc.set_selection([cube]);
    doc.execute(scene::Command::Delete(vec![cube])).unwrap();
    let ball = mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 448,
        rings: 224,
    });
    doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(ball)))
        .unwrap();
    let id = doc.scene().walk()[0].0;
    doc.set_selection([id]);
    doc.execute(scene::Command::SetTextureSet {
        material: "Default".into(),
        set: Some(worked_set(size, layers)),
    })
    .unwrap();
    let settle = |h: &mut H| {
        for _ in 0..600 {
            step(h);
            let bench = &h.state().workbench;
            if !bench.drawing.busy() && !bench.making.behind() && !bench.brushing.preparing.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        step(h);
    };
    settle(&mut harness);
    let middle = on_screen(&harness, Vec3::new(0.0, 0.0, 50.0));
    let side = on_screen(&harness, Vec3::new(38.0, 0.0, 50.0));
    let far = (side - middle).length();
    let at = move |x: f32, y: f32| middle + egui::vec2(x, y) * far;
    // A stroke of 20 frames: its start (4 frames, for brushes that wait for
    // a way), its frames and its end. No frame waits long for the paint, so
    // how long a person does is timed as well: until the first dab is there,
    // and until the end is after letting go (decision 0361).
    let stroke = |h: &mut H, report: &mut Report, what: [&'static str; 3], limits: [u64; 3]| {
        let behind = |h: &H| h.state().workbench.laying_paint();
        pointer(h, at(-0.7, 0.0), None, Modifiers::NONE);
        settle(h);
        let undone = h.state().workbench.document().undo_steps();
        let begun = Instant::now();
        let mut there = None;
        report.frames(h, what[0], limits[0], WAITING, |h, i| {
            // (Brushes that wait for a way have nothing to show yet.)
            let painted = h.state().workbench.document().undo_steps() > undone;
            if painted && !behind(h) && there.is_none() {
                there = Some(begun.elapsed());
            }
            let pressed = (i == 0).then_some(true);
            pointer(h, at(-0.7 + 0.07 * i as f32, 0.0), pressed, Modifiers::NONE);
        });
        let there = there.unwrap_or_else(|| {
            catch_up(h);
            begun.elapsed()
        });
        report.record("Its first dab is there after", there, limits[0]);
        report.frames(h, what[1], limits[1], 20 - WAITING, |h, i| {
            let x = -0.7 + 0.07 * (i + WAITING) as f32;
            pointer(h, at(x, 0.0), None, Modifiers::NONE);
        });
        let let_go = Instant::now();
        report.frames(h, what[2], limits[2], 1, |h, _| {
            pointer(h, at(0.7, 0.0), Some(false), Modifiers::NONE);
        });
        catch_up(h);
        report.record("Its end is there after", let_go.elapsed(), limits[1]);
        settle(h);
        let steps = h.state().workbench.document().undo_steps();
        assert_eq!(steps, undone + 1, "a stroke is one step: {}", what[0]);
    };
    let hard = |h: &mut H, radius: f32| {
        let settings = &mut h.state_mut().workbench.attributes.brush;
        let mut brushes = crate::brush_bar::built_in().into_iter();
        let preset = brushes.find(|b| b.name == "Hard round");
        preset.expect("a ready brush").apply(settings);
        settings.brush.radius = radius;
    };
    hard(&mut harness, 60.0);
    // (Once for the shape's own preparations, not timed here.)
    stroke(
        &mut harness,
        &mut Report::default(),
        ["", "", ""],
        [9999; 3],
    );
    let names = |a, b, c| [a, b, c];
    let plain = names("Hard round, 60 points: start", "Each frame", "Finish");
    stroke(&mut harness, &mut report, plain, [250, 100, 50]);
    for (on, what) in [
        (
            StayOn::Part,
            names(
                "Staying on the part, the first time",
                "Each frame",
                "Finish",
            ),
        ),
        (
            StayOn::Piece,
            names("On the UV piece, the first time", "Each frame", "Finish"),
        ),
        (
            StayOn::Piece,
            names("On the UV piece again", "Each frame", "Finish"),
        ),
    ] {
        harness.state_mut().workbench.attributes.brush.stay_on = on;
        // The first has to find what belongs together.
        let start = if what[0].contains("first") { 1000 } else { 250 };
        stroke(&mut harness, &mut report, what, [start, 100, 50]);
    }
    harness.state_mut().workbench.attributes.brush.stay_on = StayOn::Everything;

    // Growing leaves, with the brush's outline in sight.
    let settings = &mut harness.state_mut().workbench.attributes.brush;
    let mut brushes = crate::brush_bar::built_in().into_iter();
    let leaves = brushes.find(|b| b.name == "Leaves");
    leaves.expect("a ready brush").apply(settings);
    settings.brush.radius = 100.0;
    settle(&mut harness);
    report.frames(
        &mut harness,
        "Leaves of 100 points held over it",
        50,
        20,
        |h, i| {
            pointer(h, at(-0.6 + 0.05 * i as f32, 0.2), None, Modifiers::NONE);
        },
    );
    let growing = names(
        "Growing leaves of 100 points: the first",
        "Each frame",
        "Finish",
    );
    stroke(&mut harness, &mut report, growing, PICTURE_MS);

    // Through a stencil, with a brush nearly as big as the ball.
    let picture = |side: u32| {
        let pixels = (0..side * side).flat_map(|i| {
            let on = (i % side / 64 + i / side / 64).is_multiple_of(2);
            let v = if on { 255 } else { 20 };
            [v, v, v, 255]
        });
        fileio::image_file::ReadImage {
            width: side,
            height: side,
            rgba: pixels.collect(),
        }
    };
    hard(&mut harness, 200.0);
    let big = names("Hard round, 200 points: start", "Each frame", "Finish");
    stroke(&mut harness, &mut report, big, [500, 250, 50]);
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Stencil;
    bench.set_stencil("squares.png", &picture(1024));
    bench.attributes.projection.placing = false;
    settle(&mut harness);
    let through = names("The same through a stencil: start", "Each frame", "Finish");
    stroke(&mut harness, &mut report, through, [600, 300, 50]);
    harness.state_mut().workbench.attributes.projection.through = false;

    // A decal over most of the ball, slid about on it.
    // (Its pixels are made beside what goes on when they take long, so when
    // it is there is timed as well.)
    let bench = &mut harness.state_mut().workbench;
    bench.attributes.picture_for = PictureFor::Decal;
    bench.wait_as_the_app_does();
    let until_made = |h: &mut H, report: &mut Report, begun: Instant| {
        while h.state().workbench.making.behind() {
            std::thread::sleep(Duration::from_millis(5));
            step(h);
        }
        report.record("It is there after", begun.elapsed(), 1000);
    };
    let begun = Instant::now();
    report.frames(&mut harness, "A decal is laid", 500, 1, |h, _| {
        h.state_mut()
            .workbench
            .set_stencil("squares.png", &picture(1024));
    });
    until_made(&mut harness, &mut report, begun);
    settle(&mut harness);
    // (It lies in the middle of the view: pressed beside it, the drag would
    // be a stroke of the brush.)
    let on_it = harness.get_by_label(crate::VIEWPORT_LABEL).rect().center();
    let slid = move |i: usize| {
        let by = Vec2::from_angle(i as f32 * 0.25) * 0.15 - Vec2::X * 0.15;
        on_it + egui::vec2(by.x, by.y) * far
    };
    report.frames(
        &mut harness,
        "Dragged over the ball (each frame)",
        100,
        30,
        |h, i| {
            let pressed = (i == 0).then_some(true);
            pointer(h, slid(i), pressed, Modifiers::NONE);
        },
    );
    let held = harness.state().workbench.held_decal().is_some();
    assert!(held, "the decal is what is dragged");
    let begun = Instant::now();
    report.frames(&mut harness, "Let go", 500, 1, |h, _| {
        pointer(h, slid(30), Some(false), Modifiers::NONE);
    });
    until_made(&mut harness, &mut report, begun);
    let doc = harness.state().workbench.document();
    let set = doc.scene().paint().set("Default").unwrap();
    let decals = set.layers.iter().filter(|l| l.decal.is_some()).count();
    assert_eq!(decals, 1, "a decal was laid and dragged");
    let ok = report.print_titled(&format!(
        "Heavy painting check: stencils, decals and areas, {size} px, {layers} layers, on a \
         ball of 200 000 triangles"
    ));
    assert!(ok, "some steps missed their targets (marked SLOW)");
}
