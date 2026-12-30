//! Whether marks stand out from what is behind them, worked out from the
//! colours; how they come out on a screen is measured on pictures
//! (here, and for the renderer in its `tests/marks.rs`).

use super::*;
use crate::theme::{Accent, contrast, tint};

/// Colours behind marks: every shade of grey, skin, grass and clean
/// strong colours.
fn grounds() -> Vec<Color32> {
    let mut all: Vec<Color32> = (0..=255).map(Color32::from_gray).collect();
    for [r, g, b] in [
        [224, 172, 135],
        [92, 58, 40],
        [96, 140, 60],
        [255, 0, 0],
        [0, 255, 0],
        [0, 0, 255],
        [255, 255, 0],
        [0, 255, 255],
        [255, 0, 255],
        [255, 128, 0],
    ] {
        all.push(Color32::from_rgb(r, g, b));
    }
    all
}

/// `over` laid over `under`, as the interface mixes them.
fn laid(over: Color32, under: Color32) -> Color32 {
    under.blend(over)
}

/// How far a mark of `colour` stands out from `ground`: itself from the
/// ground, itself from its rim, or its rim from the ground, whichever is
/// most.
fn stands_out(colour: Color32, ground: Color32) -> f32 {
    let rim = laid(dark(), ground);
    let line = laid(colour, rim);
    [(line, ground), (line, rim), (rim, ground)]
        .into_iter()
        .map(|(a, b)| contrast(a, b))
        .fold(1.0, f32::max)
}

#[test]
fn every_mark_stands_out_on_every_ground() {
    let mut colours = tint::AXES.to_vec();
    for accent in Accent::ALL {
        colours.push(accent.colors().light);
    }
    colours.push(Color32::WHITE);
    colours.push(Color32::from_white_alpha(200));
    let mut weakest = (f32::MAX, Color32::WHITE, Color32::WHITE);
    let mut alone = 0;
    for colour in &colours {
        for ground in grounds() {
            let found = stands_out(*colour, ground);
            alone += usize::from(contrast(laid(*colour, ground), ground) < 3.0);
            if found < weakest.0 {
                weakest = (found, *colour, ground);
            }
        }
    }
    assert!(weakest.0 >= 3.0, "{weakest:?}");
    // The rims are what does it: without them hundreds of these fail.
    assert!(alone > colours.len() * 50, "{alone}");
}

#[test]
fn letters_and_words_can_be_read_over_anything() {
    for axis in tint::AXES {
        let found = contrast(lifted(axis), PLATE);
        assert!(found >= 4.5, "{found}");
    }
    for ground in [Color32::WHITE, Color32::from_gray(128), Color32::BLACK] {
        let plate = laid(plate_colour(), ground);
        for words in [theme::TEXT, theme::TEXT_WEAK, theme::TEXT_STRONG] {
            let found = contrast(words, plate);
            assert!(found >= 4.5, "{found} on {ground:?}");
        }
    }
}

#[test]
fn rims_are_thin_and_twice_as_wide_with_high_contrast() {
    for width in [0.0, 1.0, 1.5, 2.0, 4.5, 11.0] {
        let now = rim(width, false);
        assert!((1.0..=1.5).contains(&now));
        assert!((rim(width, true) - now * 2.0).abs() < 1e-6);
    }
    // As dark as the renderer draws them, which mixes light.
    let left = 1.0 - f32::from(dark().a()) / 255.0;
    assert!((left.powf(2.2) - LIGHT_LEFT).abs() < 0.01);
}

/// The two gizmos and a view's words drawn over `ground` by the GPU, as
/// light in each channel; `None` without a GPU.
fn drawn_over(ground: Color32) -> Option<image::RgbaImage> {
    if std::env::var_os("REQUIRE_GPU").is_none() {
        eprintln!("REQUIRE_GPU not set: pictures of marks skipped.");
        return None;
    }
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(300.0, 200.0))
        .wgpu()
        .build_ui(move |ui| {
            let painter = ui.ctx().layer_painter(egui::LayerId::background());
            let painter = painter.with_clip_rect(ui.ctx().content_rect());
            painter.rect_filled(ui.ctx().content_rect(), 0.0, ground);
            let mut marks = Marks::new(ui.ctx());
            for (axis, colour) in tint::AXES.into_iter().enumerate() {
                let y = 40.5 + axis as f32 * 40.0;
                let line = vec![Pos2::new(20.0, y), Pos2::new(120.0, y)];
                marks.line(line, Stroke::new(2.0, colour));
                marks.letter(Pos2::new(140.0, y), AXES[axis], colour);
                let ring = Pos2::new(220.0, y);
                marks.circle(ring, 14.0, Stroke::new(2.0, colour));
            }
            marks.paint(&painter);
            words(
                &painter,
                Pos2::new(20.0, 170.0),
                Align2::LEFT_TOP,
                "Default camera",
                FontId::proportional(12.0),
                theme::TEXT_WEAK,
            );
        });
    harness.run();
    Some(harness.render().expect("a picture"))
}

#[test]
fn reference_marks_stand_out_in_pictures_and_letters_tell_axes_apart_in_greys() {
    let grounds = [
        Color32::WHITE,
        Color32::from_gray(180),
        Color32::from_gray(130),
        Color32::from_gray(60),
        Color32::BLACK,
        Color32::from_rgb(224, 172, 135),
        Color32::from_rgb(96, 140, 60),
    ];
    for ground in grounds {
        let Some(picture) = drawn_over(ground) else {
            return;
        };
        let scale = picture.width() as f32 / 300.0;
        let at = |x: f32, y: f32| {
            let [r, g, b, _] = picture.get_pixel((x * scale) as u32, (y * scale) as u32).0;
            Color32::from_rgb(r, g, b)
        };
        // Across each line and each ring: the most that two of the
        // colours there differ by, the ground among them.
        let most = |x: f32, y: f32| {
            let mut found: Vec<Color32> = (-16..=16).map(|i| at(x, y + i as f32 * 0.25)).collect();
            found.push(ground);
            let mut most = 1.0_f32;
            for a in &found {
                for b in &found {
                    most = most.max(contrast(*a, *b));
                }
            }
            most
        };
        let letter = |y: f32| -> Vec<bool> {
            let spots = (-5..=5).flat_map(|j| (-4..=4).map(move |i| (i, j)));
            spots
                .map(|(i, j)| contrast(at(140.5 + i as f32, y + j as f32), PLATE) > 3.0)
                .collect()
        };
        for (axis, name) in AXES.iter().enumerate() {
            let y = 40.5 + axis as f32 * 40.0;
            for (what, x, y) in [("line", 70.0, y), ("ring", 220.0, y - 14.0)] {
                let found = most(x, y);
                assert!(found >= 3.0, "{what} {axis} on {ground:?}: {found}");
            }
            // By the letters' own shapes, whatever their colours.
            for (other, other_name) in AXES.iter().enumerate().take(axis) {
                let there = letter(40.5 + other as f32 * 40.0);
                let here = letter(y);
                let differ = here.iter().zip(&there).filter(|(a, b)| a != b).count();
                assert!(differ >= 8, "{name} and {other_name}: {differ}");
            }
        }
        // The words: light on dark, whatever is behind.
        let row: Vec<Color32> = (80..440)
            .flat_map(|x| (168..190).map(move |y| (x, y)))
            .map(|(x, y)| at(x as f32 * 0.25, y as f32))
            .collect();
        let read = row.iter().map(|c| contrast(*c, at(17.0, 176.0)));
        let read = read.fold(1.0, f32::max);
        assert!(read >= 4.5, "words on {ground:?}: {read}");
    }
}
