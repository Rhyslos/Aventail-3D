//! Tests for the UV Editor's numbers, warnings and measuring texts
//! (decision 0115).

use super::*;
use scene::PrimitiveKind;
use std::sync::Arc;

fn shape(kind: PrimitiveKind) -> UvShape {
    UvShape::of(Arc::new(kind.standard().mesh())).unwrap()
}

#[test]
fn each_piece_gets_its_box_density_and_stretch() {
    let cube = shape(PrimitiveKind::Cube);
    let numbers = piece_numbers(&cube);
    assert_eq!(numbers.len(), 6);
    let first = &numbers[0].density.unwrap();
    for n in &numbers {
        assert!(n.max.x > n.min.x && n.max.y > n.min.y);
        // A cube's sides are laid out at the same density, unstretched.
        assert!((n.density.unwrap() - first).abs() < first * 0.01);
        assert!((n.stretch - 1.0).abs() < 0.01, "{}", n.stretch);
    }
}

#[test]
fn the_numbers_read_plainly() {
    let texture = scene::TextureSettings::default();
    let n = PieceNumbers {
        min: Vec2::ZERO,
        max: Vec2::new(0.25, 0.125),
        density: Some(texture.uv_per_unit()),
        stretch: 1.0,
    };
    let text = numbers_text(&n, texture);
    let size = texture.size as f32;
    assert!(
        text.starts_with(&format!("{} × {} px", size / 4.0, size / 8.0)),
        "{text}"
    );
    assert!(
        text.contains(&format!("{} px/m", texture.density.round())),
        "{text}"
    );
    assert!(!text.contains("stretched"));
    let stretched = numbers_text(
        &PieceNumbers {
            stretch: 1.5,
            density: None,
            ..n
        },
        texture,
    );
    assert!(stretched.contains("stretched 1.5×"), "{stretched}");
    assert!(!stretched.contains("px/m"));
}

#[test]
fn measures_and_warnings_read_plainly() {
    assert_eq!(
        measure_text(127.6, 12.34),
        "128 px · 12.3 cm on the surface"
    );
    assert_eq!(measure_text(40.0, 0.0), "40 px · not over a piece");
    let counts = |overlapping, mirrored, outside| WarningCounts {
        overlapping,
        mirrored,
        outside,
    };
    assert_eq!(warning_text(counts(0, 0, 0)), None);
    assert_eq!(
        warning_text(counts(1, 0, 0)).unwrap(),
        "1 piece overlapping"
    );
    assert_eq!(
        warning_text(counts(2, 3, 0)).unwrap(),
        "2 pieces overlapping · 3 pieces mirrored"
    );
    assert_eq!(
        warning_text(counts(0, 0, 1)).unwrap(),
        "1 piece outside the square"
    );
    assert_eq!(
        warning_text(counts(1, 1, 2)).unwrap(),
        "1 piece overlapping · 1 piece mirrored · 2 pieces outside the square"
    );
}

#[test]
fn switches_start_off() {
    let mut editor = UvEditor::default();
    assert!(!editor.piece_numbers() && !editor.measuring());
    editor.set_piece_numbers(true);
    editor.set_measuring(true);
    assert!(editor.piece_numbers() && editor.measuring());
    assert!(editor.measured().is_none());
    editor.set_measuring(false);
    assert!(!editor.measuring());
}

/// A document with two cubes, one named material each, and their UVs as
/// the editor shows them.
fn two_cubes(editor: &mut UvEditor) -> (Document, Vec<ObjectId>) {
    let mut doc = Document::new();
    let mut ids = Vec::new();
    for name in ["Wood", "Stone"] {
        doc.execute(scene::Command::Create(scene::ObjectKind::Primitive(
            PrimitiveKind::Cube.standard(),
        )))
        .unwrap();
        let id = doc.selection()[0];
        name_material(&mut doc, id, name);
        // Pieces exactly on one another share pixels on purpose.
        let cube = mesh::CubeParams {
            size: glam::Vec3::new(40.0, 70.0, 30.0 + 50.0 * ids.len() as f32),
            ..Default::default()
        };
        doc.execute(scene::Command::SetPrimitive {
            ids: vec![id],
            primitive: scene::Primitive::Cube(cube),
        })
        .unwrap();
        ids.push(id);
    }
    doc.set_selection(ids.clone());
    assert_eq!(editor.shapes(&doc).len(), 2);
    (doc, ids)
}

fn name_material(doc: &mut Document, id: ObjectId, name: &str) {
    doc.execute(scene::Command::SetMaterials {
        id,
        materials: vec![scene::Material {
            name: name.into(),
            ..scene::Material::standard()
        }],
    })
    .unwrap();
}

/// Shares what it can while the document changes elsewhere, and tells how
/// many pieces overlap.
fn overlapping(editor: &mut UvEditor, doc: &Document, groups: TextureGroups) -> usize {
    let shapes = editor.shapes(doc);
    let each = editor.warnings(doc, &shapes, groups);
    WarningCounts::of(each.values().map(Arc::as_ref)).overlapping
}

#[test]
fn a_change_that_moves_no_uvs_works_nothing_out_again() {
    // Regression (P6 of the December 2026 review): every frame of a brush
    // stroke worked the warnings out again and copied every UV.
    let mut editor = UvEditor::default();
    let (mut doc, ids) = two_cubes(&mut editor);
    let groups = TextureGroups {
        per_material: true,
        per_object: false,
    };
    let shapes = editor.shapes(&doc);
    let first = editor.warnings(&doc, &shapes, groups);
    let revision = doc.revision();
    doc.execute(scene::Command::SetTextureSet {
        material: "Wood".into(),
        set: Some(paint::TextureSet::new(1024).unwrap()),
    })
    .unwrap();
    doc.execute(scene::Command::Rename {
        id: ids[0],
        name: "Crate".into(),
    })
    .unwrap();
    assert!(doc.revision() > revision);
    let again = editor.shapes(&doc);
    for ((_, a), (_, b)) in shapes.iter().zip(&again) {
        assert!(Arc::ptr_eq(a, b), "the same UVs, not a copy");
    }
    assert!(Arc::ptr_eq(&first, &editor.warnings(&doc, &again, groups)));
}

#[test]
fn the_warnings_follow_everything_they_are_made_from() {
    let mut editor = UvEditor::default();
    let (mut doc, ids) = two_cubes(&mut editor);
    let by_material = TextureGroups {
        per_material: true,
        per_object: false,
    };
    // Two cubes lie on the same spots: on one texture they overlap.
    assert_eq!(overlapping(&mut editor, &doc, by_material), 0);
    assert!(overlapping(&mut editor, &doc, TextureGroups::default()) > 0);
    assert_eq!(overlapping(&mut editor, &doc, by_material), 0);
    // A material's name.
    name_material(&mut doc, ids[1], "Wood");
    assert!(overlapping(&mut editor, &doc, by_material) > 0);
    // What is shown.
    doc.set_selection([ids[0]]);
    assert_eq!(overlapping(&mut editor, &doc, by_material), 0);
    // A shape's UVs, moved half onto each other and back.
    let mesh = doc.scene().evaluated(ids[0]).unwrap().mesh;
    let square = [(0.1, 0.1), (0.4, 0.1), (0.4, 0.4), (0.1, 0.4)];
    let corners = mesh
        .faces()
        .enumerate()
        .flat_map(|(n, (f, list))| {
            let aside = Vec2::splat(n as f32 * 0.05);
            let at = square.map(|(x, y)| Vec2::new(x, y) + aside);
            list.iter().zip(at).map(move |(v, uv)| (f, *v, uv))
        })
        .collect();
    doc.execute(scene::Command::Record {
        id: ids[0],
        operation: scene::Operation::SetUvs {
            corners,
            anchors: None,
        },
    })
    .unwrap();
    assert!(overlapping(&mut editor, &doc, by_material) > 0);
    doc.undo();
    assert_eq!(overlapping(&mut editor, &doc, by_material), 0);
    // The trim sheet's rows: a piece above a row's edge isn't "outside"
    // there, so what is outside is worked out again.
    let shapes = editor.shapes(&doc);
    let before = editor.warnings(&doc, &shapes, by_material);
    let mut trim = doc.scene().trim().clone();
    trim.rows.push(scene::TrimRow {
        name: "Edge".into(),
        bottom: 0.0,
        top: 0.5,
    });
    doc.execute(scene::Command::SetTrim(trim)).unwrap();
    assert!(!Arc::ptr_eq(
        &before,
        &editor.warnings(&doc, &shapes, by_material)
    ));
}

#[test]
fn over_paint_every_line_has_a_dark_rim() {
    // The pale lines of the pieces can't be seen on a pale texture
    // (decision 0334 shows it over the material's own colour).
    let cube = shape(PrimitiveKind::Cube);
    let view = View {
        rect: Rect::from_min_size(Pos2::ZERO, vec2(500.0, 400.0)),
        centre: Vec2::splat(0.5),
        zoom: 300.0,
        painting: true,
        on_paint: true,
    };
    let over = super::super::painting::shape_lines(&cube, view);
    let dark = |m: &egui::Mesh| m.vertices.iter().all(|v| v.color.r() == 0);
    // Under everything else: first.
    assert_eq!(over[0].vertices.len(), cube.edges.len() * 4);
    assert!(dark(&over[0]) && over[0].vertices[0].color.a() > 100);
    let bare = View {
        on_paint: false,
        ..view
    };
    let without = super::super::painting::shape_lines(&cube, bare);
    assert!(without[0].is_empty());
    assert_eq!(over[1..], without[1..]);
}

#[test]
fn the_lines_are_drawn_again_only_for_another_shape_or_view() {
    let id = ObjectId::from_raw(1);
    let (cube, ball) = (
        Arc::new(shape(PrimitiveKind::Cube)),
        Arc::new(shape(PrimitiveKind::Sphere)),
    );
    let view = View {
        rect: Rect::from_min_size(Pos2::ZERO, vec2(500.0, 400.0)),
        centre: Vec2::splat(0.5),
        zoom: 300.0,
        painting: false,
        on_paint: false,
    };
    let mut kept: super::super::kept::Kept<()> = Default::default();
    let mut made = 0;
    let mut draw = |id, shape: &Arc<UvShape>, view| {
        kept.get(id, shape, view, (), || {
            made += 1;
            vec![egui::Mesh::default()]
        });
        made
    };
    assert_eq!(draw(id, &cube, view), 1);
    assert_eq!(draw(id, &cube, view), 1);
    assert_eq!(
        draw(ObjectId::from_raw(2), &cube, view),
        2,
        "another object"
    );
    assert_eq!(draw(id, &ball, view), 3, "another shape");
    let other_views = [
        View {
            zoom: 301.0,
            ..view
        },
        View {
            centre: Vec2::ZERO,
            ..view
        },
        View {
            rect: view.rect.expand(1.0),
            ..view
        },
        View {
            painting: true,
            ..view
        },
        View {
            on_paint: true,
            ..view
        },
    ];
    for (n, other) in other_views.into_iter().enumerate() {
        assert_eq!(draw(id, &ball, other), 4 + n, "{other:?}");
    }
    kept.keep_only(|shown| shown != id);
    assert!(kept.last(id).is_none());
}
