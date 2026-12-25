//! A window opened in place of one whose graphics card was lost: nothing
//! may still point at a picture the old window held (S19).

use super::tests::{State, harness_for, info};
use super::*;
use egui_kittest::Harness;

/// The pictures egui holds that aren't its own: letters and lines.
fn held(harness: &Harness<'static, State>) -> Vec<String> {
    let textures = harness.ctx.tex_manager();
    let textures = textures.read();
    let mut names: Vec<String> = textures
        .allocated()
        .filter(|(id, _)| **id != egui::TextureId::default())
        .map(|(_, meta)| meta.name.clone())
        .collect();
    names.sort();
    names
}

/// The workbench after a look at each page, with a picture to project, a
/// painting's bakes and the pages' own pictures made.
fn well_used() -> Harness<'static, State> {
    let mut harness = harness_for(Workbench::new(info(), None));
    harness.run_steps(3);
    let bench = &mut harness.state_mut().workbench;
    let cube = scene::PrimitiveKind::Cube.standard();
    let create = scene::Command::Create(scene::ObjectKind::Primitive(cube));
    bench.document_mut().execute(create).unwrap();
    let picture = fileio::image_file::ReadImage {
        width: 4,
        height: 4,
        rgba: vec![200; 64],
    };
    bench.set_stencil("wall.png", &picture);
    for mode in [
        Mode::Uv,
        Mode::Paint,
        Mode::Material,
        Mode::Sculpt,
        Mode::Model,
    ] {
        harness.state_mut().workbench.mode = mode;
        harness.run_steps(6);
    }
    harness.state_mut().workbench.material.starters_open = true;
    harness.state_mut().workbench.mode = Mode::Material;
    harness.run_steps(6);
    harness
}

#[test]
fn no_picture_of_the_old_window_is_kept_and_each_is_made_again() {
    let mut harness = well_used();
    let before = held(&harness);
    assert!(before.len() > 5, "{before:?}");
    assert!(before.iter().any(|n| n.starts_with("stencil_")));
    let bench = &mut harness.state_mut().workbench;
    let revision = bench.document.revision();
    bench.forget_pictures();
    assert!(!bench.is_asleep());
    assert_eq!(bench.document.revision(), revision);
    // Whatever is left lives in the old window's own memory, which goes
    // with it.
    harness.ctx.data_mut(|data| data.clear());
    assert_eq!(held(&harness), Vec::<String>::new());
    // The same workbench goes on in another window.
    let bench = std::mem::replace(
        &mut harness.state_mut().workbench,
        Workbench::new(info(), None),
    );
    let mut harness = harness_for(bench);
    harness.run_steps(6);
    harness.state_mut().workbench.mode = Mode::Paint;
    harness.run_steps(6);
    let after = held(&harness);
    assert!(
        after.iter().any(|n| n.starts_with("stencil_")),
        "the picture projected is shown again: {after:?}"
    );
}
