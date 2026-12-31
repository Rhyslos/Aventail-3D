//! Delete and Backspace on the Material, Paint and Sculpt pages act on the
//! chosen box or layer wherever the mouse is, and never on the object
//! (decision 0332).

use super::material_mode_tests::{NOISE, box_at, click, empty_spot, page};
use super::paint_layers_tests::{names, painting_the_cube};
use super::sculpt_tests::{sculpt_stroke, sculpting};
use super::tests::State;
use super::*;
use egui::{Event, Modifiers, Pos2};

type H = egui_kittest::Harness<'static, State>;

fn objects(harness: &H) -> usize {
    harness.state().workbench.document().scene().walk().len()
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

/// Rests the mouse at `at` and presses `key`.
fn press_over(harness: &mut H, at: Pos2, key: Key) {
    harness.event(Event::PointerMoved(at));
    harness.run_steps(2);
    harness.key_press(key);
    harness.run_steps(3);
}

/// Over the right-hand column, where the settings are.
fn beside(harness: &H) -> Pos2 {
    harness.ctx.content_rect().right_center() - egui::vec2(60.0, -40.0)
}

/// How many boxes the shown graph has.
fn boxes(harness: &H) -> usize {
    let workbench = &harness.state().workbench;
    let graphs = workbench.document().scene().graphs();
    graphs
        .get(workbench.material.graph.unwrap())
        .unwrap()
        .boxes()
        .count()
}

#[test]
fn on_the_material_page_delete_takes_the_box_wherever_the_mouse_is() {
    for key in [Key::Delete, Key::Backspace] {
        let mut harness = page();
        harness
            .state_mut()
            .workbench
            .document_mut()
            .execute(Command::Create(ObjectKind::Primitive(
                scene::PrimitiveKind::Cube.standard(),
            )))
            .unwrap();
        harness.run();
        let before = boxes(&harness);
        let (title, _) = box_at(&mut harness, NOISE);
        click(
            &mut harness,
            title.left_top() + egui::vec2(20.0, 6.0),
            Modifiers::NONE,
        );
        let at = beside(&harness);
        press_over(&mut harness, at, key);
        assert_eq!(boxes(&harness), before - 1, "{key:?}");
        assert_eq!(objects(&harness), 1, "the cube stays");
        // With nothing chosen: nothing, and why.
        press_over(&mut harness, at, key);
        assert_eq!((boxes(&harness), objects(&harness)), (before - 1, 1));
        assert!(
            note(&harness).contains("No box is chosen")
                || note(&harness).contains("Select boxes first"),
            "{}",
            note(&harness)
        );
        // Over the canvas too.
        let spot = empty_spot(&mut harness);
        press_over(&mut harness, spot, key);
        assert_eq!((boxes(&harness), objects(&harness)), (before - 1, 1));
    }
}

#[test]
fn on_the_paint_page_delete_takes_the_chosen_layer_and_says_so() {
    for key in [Key::Delete, Key::Backspace] {
        let mut harness = painting_the_cube();
        let at = beside(&harness);
        press_over(&mut harness, at, key);
        assert_eq!(objects(&harness), 1, "no layer: the cube stays");
        assert!(
            note(&harness).contains("no paint layer"),
            "{}",
            note(&harness)
        );
        for _ in 0..2 {
            use egui_kittest::kittest::Queryable;
            harness.get_by_label("+ Paint").click();
            harness.run();
        }
        let layers = names(&harness);
        assert_eq!(layers.len(), 2);
        // Over the 3D view, over the panel: the same.
        press_over(&mut harness, Pos2::new(200.0, 400.0), key);
        assert_eq!(names(&harness).len(), 1);
        assert!(
            note(&harness).starts_with("Deleted the layer"),
            "{}",
            note(&harness)
        );
        assert_eq!(objects(&harness), 1);
        // One step to undo.
        assert!(
            harness
                .state_mut()
                .workbench
                .document_mut()
                .undo()
                .is_some()
        );
        assert_eq!(names(&harness), layers);
        assert!(
            harness
                .state_mut()
                .workbench
                .document_mut()
                .redo()
                .is_some()
        );
        harness.run();
        // The only layer stays, and why is said.
        press_over(&mut harness, at, key);
        assert_eq!(names(&harness).len(), 1);
        assert!(
            note(&harness).contains("the only layer"),
            "{}",
            note(&harness)
        );
        assert_eq!(objects(&harness), 1);
    }
}

#[test]
fn a_chosen_mask_goes_before_its_layer() {
    let mut harness = painting_the_cube();
    {
        use egui_kittest::kittest::Queryable;
        for _ in 0..2 {
            harness.get_by_label("+ Paint").click();
            harness.run();
        }
    }
    let workbench = &mut harness.state_mut().workbench;
    let material = workbench
        .paint_layers
        .material(&workbench.document)
        .unwrap();
    let set = workbench.document.scene().paint().set(&material).unwrap();
    let mut masked = (**set).clone();
    let path = workbench.paint_layers.active(&material, set).unwrap();
    let size = masked.size;
    masked.layer_mut(&path).unwrap().mask = paint::Mask::new(size, true);
    workbench
        .document
        .execute(Command::SetTextureSet {
            material: material.clone(),
            set: Some(masked),
        })
        .unwrap();
    workbench.paint_layers.choose(&material, path.clone(), true);
    harness.run();
    let at = beside(&harness);
    let has_mask = |harness: &H| {
        let scene = harness.state().workbench.document().scene();
        let set = scene.paint().set(&material).unwrap();
        set.layer(&path).is_some_and(|l| l.mask.is_some())
    };
    assert!(has_mask(&harness));
    press_over(&mut harness, at, Key::Delete);
    assert!(!has_mask(&harness));
    assert_eq!(names(&harness).len(), 2, "its layer stays");
    press_over(&mut harness, at, Key::Delete);
    assert_eq!(names(&harness).len(), 1);
}

#[test]
fn on_the_sculpt_page_delete_takes_the_layer_clicked_in_edit_layers() {
    use egui_kittest::kittest::Queryable;
    let mut harness = sculpting();
    sculpt_stroke(&mut harness, Modifiers::NONE);
    let layers = |harness: &H| {
        let doc = harness.state().workbench.document();
        let id = doc.selection()[0];
        doc.scene().object(id).unwrap().stack.layers().len()
    };
    let before = layers(&harness);
    assert!(before >= 1);
    let at = beside(&harness);
    for key in [Key::Delete, Key::Backspace] {
        press_over(&mut harness, at, key);
        assert_eq!((layers(&harness), objects(&harness)), (before, 1));
        assert!(
            note(&harness).contains("No edit layer is chosen"),
            "{}",
            note(&harness)
        );
    }
    let row = harness
        .get_all_by_label("Sculpt")
        .filter(|n| n.rect().min.x > 900.0 && n.rect().min.y < 400.0)
        .max_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y))
        .expect("the Sculpt layer's row")
        .rect()
        .center();
    click(&mut harness, row, Modifiers::NONE);
    press_over(&mut harness, at, Key::Delete);
    assert_eq!((layers(&harness), objects(&harness)), (before - 1, 1));
}

#[test]
fn everywhere_else_delete_deletes_as_before() {
    let mut harness = super::tests::fresh();
    let cube = harness.state().workbench.document().scene().walk()[0].0;
    harness
        .state_mut()
        .workbench
        .document_mut()
        .set_selection([cube]);
    harness.run();
    harness.key_press(Key::Delete);
    harness.run();
    assert_eq!(objects(&harness), 0);
}
