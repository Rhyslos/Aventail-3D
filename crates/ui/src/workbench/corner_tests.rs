//! The corner of the status bar says what is so now (F-719), and what was
//! just made and where (F-728).

use super::tests::{State, empty, fresh};
use super::*;
use egui::Key;
use egui_kittest::Harness;
use scene::PrimitiveKind;

type H = Harness<'static, State>;

fn bench(harness: &mut H) -> &mut Workbench {
    &mut harness.state_mut().workbench
}

fn note(harness: &H) -> Option<String> {
    harness.state().workbench.note.clone()
}

fn make(harness: &mut H, kind: PrimitiveKind) {
    let mut requests = Vec::new();
    let shape = crate::shape_picker::Shape::Primitive(kind);
    bench(harness).create_shape(shape, &mut requests);
    bench(harness).carry_out(requests);
    harness.run();
}

#[test]
fn a_tools_hint_goes_with_the_mode_and_the_layout() {
    let mut harness = fresh();
    harness.key_press(Key::W);
    harness.run();
    assert!(note(&harness).unwrap().contains("drag the gizmo"));
    // In the material graph there is no gizmo to drag.
    bench(&mut harness).switch_layout(LayoutChoice::Material);
    harness.run();
    assert_eq!(note(&harness), None);
    // A tool that brings its own mode along keeps its hint.
    let mut harness = fresh();
    bench(&mut harness).mode = Mode::Edges;
    bench(&mut harness).set_tool(crate::Tool::LoopCut);
    harness.run();
    assert!(note(&harness).unwrap().starts_with("Loop cut"));
    // An answer or a mistake isn't a hint: it stays.
    bench(&mut harness).set_note("Saved chair.avtl.".into());
    bench(&mut harness).mode = Mode::Model;
    harness.run();
    assert_eq!(note(&harness).as_deref(), Some("Saved chair.avtl."));
}

#[test]
fn a_new_shape_is_said_and_where_it_is_when_it_cant_be_seen() {
    let mut harness = empty();
    make(&mut harness, PrimitiveKind::Cube);
    assert_eq!(note(&harness).as_deref(), Some("Cube made. W moves it."));
    make(&mut harness, PrimitiveKind::Cylinder);
    let inside = Some("Cylinder made, inside Cube. W moves it.");
    assert_eq!(note(&harness).as_deref(), inside);
    // One that stands out of it is in sight.
    let scene = bench(&mut harness).document.scene();
    let named = |id: &scene::ObjectId| scene.object(*id).unwrap().name == "Cube";
    let cube = scene
        .walk()
        .into_iter()
        .map(|(id, _)| id)
        .find(named)
        .unwrap();
    let mut transform = bench(&mut harness)
        .document
        .scene()
        .object(cube)
        .unwrap()
        .transform;
    transform.position.x += 5_000.0;
    let away = Command::SetTransforms(vec![(cube, transform)]);
    bench(&mut harness).document.execute(away).unwrap();
    make(&mut harness, PrimitiveKind::Cone);
    let made = note(&harness).unwrap();
    assert!(
        made.starts_with("Cone made") && !made.contains("Cube"),
        "{made}"
    );
    // A group holds nothing yet: nothing is said to be there.
    let group = crate::objects::DocRequest::Run(Command::Create(ObjectKind::Group));
    bench(&mut harness).carry_out(vec![group]);
    assert_eq!(note(&harness), None);
}
