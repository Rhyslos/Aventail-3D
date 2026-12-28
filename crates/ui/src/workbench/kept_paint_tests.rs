//! The paint stays with its pieces (decisions 0189, 0190 and 0346): a
//! pattern is painted on two shapes sharing a texture, in every kind of
//! layer, then the unwrap is changed in every way there is, and the look of
//! the model compared before and after. Where a way can't keep it (pieces
//! laid over each other), the status bar must say so.

use super::auto_unwrap::AutoSteps;
use super::modelling_tests::H;
use super::recipes::Kept;
use super::tests::fresh;
use super::unwrapping::{UnwrapWay, UvTool};
use super::*;
use glam::{Vec2, Vec3};
use paint::{Channel, ChannelPart, Composite, Image, Layer, Mask, PaintSurface, TextureSet};
use scene::{Element, ElementSelection, ObjectId, Primitive};
use std::sync::Arc;

const SIZE: u32 = 512;
pub(super) const WOOD: &str = "Wood";

/// Colours that change slowly over a shape, so a look at a place says
/// where on which shape it is.
fn pattern(at: Vec3, which: u32) -> [u8; 4] {
    let wave = |v: f32, by: f32| (128.0 + 110.0 * (v * 0.055 + by).sin()) as u8;
    let by = which as f32 * 2.1;
    [
        wave(at.x + at.y * 0.4, by),
        wave(at.y - at.z * 0.3, by + 1.0),
        wave(at.z, by + 2.0),
        255,
    ]
}

/// `shapes` painted with [`pattern`] through their UVs.
fn painted(shapes: &[(u32, Arc<PaintSurface>)], which: u32) -> Image {
    let mut out = Image::new(SIZE).unwrap();
    for (n, surface) in shapes {
        for t in surface.triangles() {
            let texel = t.uvs.map(|uv| Vec2::new(uv.x, 1.0 - uv.y) * SIZE as f32);
            paint::coverage::covered_rows(SIZE, texel, |y, xs| {
                for x in xs {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    let area = (texel[1] - texel[0]).perp_dot(texel[2] - texel[0]);
                    let b = (p - texel[0]).perp_dot(texel[2] - texel[0]) / area;
                    let c = (texel[1] - texel[0]).perp_dot(p - texel[0]) / area;
                    let at = t.points[0] * (1.0 - b - c) + t.points[1] * b + t.points[2] * c;
                    out.set_pixel(x, y, pattern(at, which + n * 5));
                }
            });
        }
    }
    out
}

fn with_alpha(mut image: Image, alpha: u8) -> Image {
    for y in 0..image.size() {
        for x in 0..image.size() {
            let p = image.pixel(x, y);
            if p[3] > 0 {
                image.set_pixel(x, y, [p[0], p[1], p[2], alpha]);
            }
        }
    }
    image
}

/// A cube and a cylinder on one texture, side by side, both selected, with
/// every kind of layer painted.
pub(super) fn painted_pair() -> (H, [ObjectId; 2]) {
    let mut harness = fresh();
    let w = &mut harness.state_mut().workbench;
    let mut texture = w.document().scene().texture();
    texture.size = SIZE;
    w.document_mut()
        .execute(scene::Command::SetTexture(texture))
        .unwrap();
    let first = w.document().scene().walk()[0].0;
    w.document_mut()
        .execute(scene::Command::Delete(vec![first]))
        .unwrap();
    let mut ids = Vec::new();
    for shape in [
        Primitive::Cube(mesh::CubeParams {
            segments: [2, 2, 2],
            ..Default::default()
        }),
        scene::PrimitiveKind::Cylinder.standard(),
    ] {
        w.document_mut()
            .execute(scene::Command::Create(scene::ObjectKind::Primitive(shape)))
            .unwrap();
        ids.push(w.document().selection()[0]);
    }
    let mut wood = scene::Material::standard();
    wood.name = WOOD.into();
    for id in &ids {
        w.document_mut()
            .execute(scene::Command::SetMaterials {
                id: *id,
                materials: vec![wood.clone()],
            })
            .unwrap();
    }
    w.document_mut().set_selection(ids.clone());
    w.uv_settings.padding = 8;
    harness.run();
    harness.state_mut().workbench.run_pack();
    harness.run();
    let shapes: Vec<(u32, Arc<PaintSurface>)> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            let doc = harness.state().workbench.document();
            let mesh = doc.scene().evaluated(*id).unwrap().mesh;
            (n as u32, Arc::new(PaintSurface::of(&mesh)))
        })
        .collect();
    let mut set = TextureSet::new(SIZE).unwrap();
    set.realism = true;
    let mut base = Layer::paint("Base", painted(&shapes, 0));
    base.channels.roughness = Some(ChannelPart::Paint(painted(&shapes, 1)));
    let mut inside = Layer::paint("Inside", with_alpha(painted(&shapes, 2), 120));
    inside.mask = Some(Mask {
        image: painted(&shapes, 3),
        white: false,
        inverted: false,
        strokes: Vec::new(),
        smart: None,
        touch: None,
    });
    let mut clipped = Layer::paint("Clipped", painted(&shapes, 4));
    clipped.clipped = true;
    clipped.opacity = 0.4;
    clipped.blend = paint::Blend::Multiply;
    let mut fill = Layer::fill("Fill", [220, 40, 40, 255]);
    fill.opacity = 0.3;
    fill.mask = inside.mask.clone();
    // Colours changed where a painted mask says (decision 0348).
    let mut change = Layer::change(
        "Change",
        paint::ColourLook::Stronger.on(&paint::ColourChange::default()),
    );
    change.mask = Some(Mask {
        image: painted(&shapes, 5),
        ..Mask::new(SIZE, true).unwrap()
    });
    let group = Layer::group("Group", vec![inside, clipped]);
    set.layers = vec![base, group, fill, change];
    harness
        .state_mut()
        .workbench
        .document_mut()
        .execute(scene::Command::SetTextureSet {
            material: WOOD.into(),
            set: Some(set),
        })
        .unwrap();
    harness.run();
    harness.run();
    (harness, [ids[0], ids[1]])
}

/// Places on the shapes to look at, well inside their polygons.
pub(super) fn spots(harness: &H) -> Vec<(ObjectId, Vec3)> {
    let w = &harness.state().workbench;
    let mut out = Vec::new();
    for (_, _, shapes) in w.following.last_seen() {
        for shape in shapes {
            let mut shape = shape.clone();
            for t in shape.surface().triangles() {
                for [a, b, c] in [[0.34, 0.33, 0.33], [0.6, 0.2, 0.2], [0.2, 0.2, 0.6]] {
                    let p = &t.points;
                    out.push((shape.id, p[0] * a + p[1] * b + p[2] * c));
                }
            }
        }
    }
    assert!(out.len() > 100);
    out
}

pub(super) fn set_of(harness: &H) -> Arc<TextureSet> {
    let doc = harness.state().workbench.document();
    Arc::clone(doc.scene().paint().set(WOOD).unwrap())
}

/// The colour, and roughness, `image` has at `uv`, read as a renderer
/// reads it.
fn read(image: &Image, uv: Vec2) -> [f32; 4] {
    let size = image.size() as f32;
    let at = Vec2::new(uv.x, 1.0 - uv.y) * size - 0.5;
    let (low, part) = (at.floor(), at - at.floor());
    let mut out = [0.0; 4];
    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let weight = (if dx == 0 { 1.0 - part.x } else { part.x })
            * (if dy == 0 { 1.0 - part.y } else { part.y });
        let wrap = |v: f32| (v as i64).rem_euclid(size as i64) as u32;
        let p = image.pixel(wrap(low.x + dx as f32), wrap(low.y + dy as f32));
        for (o, c) in out.iter_mut().zip(p) {
            *o += f32::from(c) * weight;
        }
    }
    out
}

/// What the model shows at `spots`: colour, then roughness.
pub(super) fn look(harness: &H, spots: &[(ObjectId, Vec3)]) -> Vec<[f32; 8]> {
    let w = &harness.state().workbench;
    let set = set_of(harness);
    let colour = Composite::of(&set).unwrap();
    let rough = Composite::of(&paint::channel::channel_view(&set, Channel::Roughness)).unwrap();
    let (_, _, shapes) = w.following.last_seen().find(|(m, ..)| *m == WOOD).unwrap();
    let mut shapes: Vec<_> = shapes.clone();
    let surfaces: Vec<_> = shapes
        .iter_mut()
        .map(|s| (s.id, s.surface(), s.slots.clone()))
        .collect();
    spots
        .iter()
        .map(|(id, at)| {
            let (_, surface, slots) = surfaces.iter().find(|(i, ..)| i == id).unwrap();
            let (n, w) = surface.closest(*at, slots).unwrap();
            let uvs = &surface.triangles()[n].uvs;
            let uv = uvs[0] * w[0] + uvs[1] * w[1] + uvs[2] * w[2];
            let (a, b) = (read(colour.image(), uv), read(rough.image(), uv));
            [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]]
        })
        .collect()
}

/// How far apart two looks are: at 19 places of 20, and at the worst.
pub(super) fn apart(a: &[[f32; 8]], b: &[[f32; 8]]) -> (f32, f32) {
    let mut each: Vec<f32> = a
        .iter()
        .zip(b)
        .map(|(a, b)| {
            a.iter()
                .zip(b)
                .map(|(x, y)| (x - y).abs())
                .fold(0.0, f32::max)
        })
        .collect();
    each.sort_by(f32::total_cmp);
    (each[each.len() * 19 / 20], each[each.len() - 1])
}

fn note(harness: &H) -> String {
    harness.state().workbench.note.clone().unwrap_or_default()
}

/// What the status bar says when paint couldn't be kept as it was.
fn says_so(note: &str) -> bool {
    note.contains("couldn't be kept") || note.contains("softer")
}

type Way = (&'static str, fn(&mut Workbench, [ObjectId; 2]));

fn unwrap_with(w: &mut Workbench, way: UnwrapWay) {
    w.uv_settings.unwrap_method = way;
    w.run_uv_tool(UvTool::Unwrap);
}

/// Selects some edges inside the first shape's sides, in the Edges mode.
fn some_edges(w: &mut Workbench, id: ObjectId, seams: bool) {
    w.mode = crate::palette::Mode::Edges;
    let mesh = w.document().scene().evaluated(id).unwrap().mesh;
    let edges = mesh.topology().edges().filter(|e| {
        mesh.topology().edge_uses(*e).len() == 2 && mesh::uvs::is_seam(&mesh, *e) == seams
    });
    let edges: Vec<Element> = edges.take(3).map(Element::Edge).collect();
    w.document_mut()
        .select_elements([(id, ElementSelection::of(edges))], "Select", None);
}

/// Selects the polygons of some pieces of the first shape.
fn some_pieces(w: &mut Workbench, id: ObjectId, count: usize) {
    w.mode = crate::palette::Mode::Polygons;
    let mesh = w.document().scene().evaluated(id).unwrap().mesh;
    let pieces = mesh::uvs::islands(&mesh).into_iter().take(count);
    let faces: Vec<Element> = pieces.flatten().map(Element::Polygon).collect();
    w.document_mut()
        .select_elements([(id, ElementSelection::of(faces))], "Select", None);
}

fn project(w: &mut Workbench, kind: scene::Projection) {
    w.start_projection(kind, false);
    w.finish_projection();
}

fn add_modifier(w: &mut Workbench, id: ObjectId, kind: scene::ModifierKind) {
    let command = scene::Command::AddModifier {
        ids: vec![id],
        kind,
    };
    w.document_mut().execute(command).unwrap();
}

/// Every way to change where pieces lie.
const WAYS: &[Way] = &[
    ("unwrap, conformal", |w, _| {
        unwrap_with(w, UnwrapWay::KeepShapes)
    }),
    ("unwrap, by angles", |w, _| {
        unwrap_with(w, UnwrapWay::AngleBased)
    }),
    ("unwrap, keeping sizes", |w, _| {
        unwrap_with(w, UnwrapWay::KeepSizes)
    }),
    ("unwrap, automatic", |w, _| {
        unwrap_with(w, UnwrapWay::Automatic)
    }),
    ("unwrap, strips straight", |w, _| {
        w.uv_settings.straighten_strips = true;
        unwrap_with(w, UnwrapWay::Automatic);
    }),
    ("unwrap one of the two", |w, [first, _]| {
        w.document_mut().set_selection([first]);
        unwrap_with(w, UnwrapWay::KeepShapes);
    }),
    ("pack one of the two", |w, [_, second]| {
        w.document_mut().set_selection([second]);
        w.uv_settings.padding = 4;
        w.run_pack();
    }),
    ("auto-unwrap one of the two", |w, [first, _]| {
        w.document_mut().set_selection([first]);
        w.run_auto_unwrap();
    }),
    ("unfold across", |w, _| {
        w.run_uv_tool(UvTool::Unfold(scene::UnfoldAxis::Across))
    }),
    ("unfold up", |w, _| {
        w.run_uv_tool(UvTool::Unfold(scene::UnfoldAxis::Up))
    }),
    ("straighten", |w, _| w.run_uv_tool(UvTool::Straighten)),
    ("relax", |w, _| w.run_uv_tool(UvTool::Relax)),
    ("pack tight", |w, _| {
        w.uv_settings.padding = 2;
        w.run_pack();
    }),
    ("pack unturned", |w, _| {
        w.uv_settings.rotate = false;
        w.uv_settings.padding = 24;
        w.run_pack();
    }),
    ("pack into a part", |w, _| {
        w.uv_settings.pack_region = Some([0.1, 0.1, 0.95, 0.95]);
        w.run_pack();
    }),
    ("pack stacked", |w, _| {
        w.uv_settings.stack = true;
        w.run_pack();
    }),
    ("pack each on its own", |w, _| {
        w.uv_settings.per_object = true;
        w.run_pack();
    }),
    ("the same density", |w, _| w.run_texel_density(false)),
    ("the project's density", |w, _| w.run_texel_density(true)),
    ("put on a trim row", |w, _| {
        let rows = scene::trim::TrimSheet::even(3);
        w.document_mut()
            .execute(scene::Command::SetTrim(rows))
            .unwrap();
        w.run_put_on_trim(1);
    }),
    ("project flat", |w, _| project(w, scene::Projection::Planar)),
    ("project from a box", |w, _| {
        project(w, scene::Projection::Box)
    }),
    ("project round", |w, _| {
        project(w, scene::Projection::Cylinder)
    }),
    ("project from a ball", |w, _| {
        project(w, scene::Projection::Sphere)
    }),
    ("align with the world", |w, _| w.run_world_aligned()),
    ("cut", |w, [cube, _]| {
        some_edges(w, cube, false);
        w.run_cut();
    }),
    ("stitch", |w, [cube, _]| {
        some_edges(w, cube, true);
        w.run_stitch();
    }),
    ("orient by an edge", |w, [_, cylinder]| {
        some_edges(w, cylinder, false);
        w.run_orient();
    }),
    ("align", |w, [cube, _]| {
        some_pieces(w, cube, 3);
        w.run_align(uv::pieces::Align::Left);
    }),
    ("spread", |w, [cube, _]| {
        some_pieces(w, cube, 4);
        w.run_align(uv::pieces::Align::SpreadAcross);
    }),
    ("copy to like pieces", |w, [cube, _]| {
        some_pieces(w, cube, 3);
        w.run_copy_uvs();
    }),
    ("auto-unwrap", |w, _| w.run_auto_unwrap()),
    ("a recipe", |w, _| {
        w.uv_settings.auto_steps = AutoSteps::default();
        w.keep_recipe(Kept::Project, "Mine");
        w.apply_recipe(Kept::Project, "Mine");
    }),
    ("another UV set", |w, _| {
        w.run_uv_set(mesh::uv_sets::SetChange::Add("Second".into()));
        w.run_uv_set(mesh::uv_sets::SetChange::MakeActive("Second".into()));
        w.run_pack();
    }),
    ("lightmap UVs beside", |w, _| w.run_make_lightmap()),
    ("moved by hand", |w, [cube, _]| {
        let mesh = w.document().scene().evaluated(cube).unwrap().mesh;
        let faces = mesh::uvs::islands(&mesh).swap_remove(0);
        let operation = scene::Operation::TransformUvs {
            faces,
            points: Vec::new(),
            transform: glam::Affine2::from_translation(Vec2::new(1.0, 1.0)),
            anchors: None,
        };
        let command = scene::Command::Record {
            id: cube,
            operation,
        };
        w.document_mut().execute(command).unwrap();
    }),
    ("a script's changes", |w, [cube, cylinder]| {
        let changes = [cube, cylinder].map(|id| {
            let mesh = w.document().scene().evaluated(id).unwrap().mesh;
            let faces = mesh.faces().map(|(f, _)| f).collect();
            let options = uv::UnwrapOptions::plain(true);
            let operation = scene::Operation::Unwrap {
                faces,
                options,
                anchors: None,
            };
            scene::Change::Command(scene::Command::Record { id, operation })
        });
        w.document_mut()
            .execute_batch(changes, "Run a script")
            .unwrap();
    }),
    ("subdivided", |w, [cube, _]| {
        add_modifier(w, cube, scene::ModifierKind::Subdivide(Default::default()));
    }),
    ("beveled live", |w, [cube, _]| {
        add_modifier(w, cube, scene::ModifierKind::LiveBevel(Default::default()));
    }),
    ("triangulated", |w, [_, cylinder]| {
        add_modifier(
            w,
            cylinder,
            scene::ModifierKind::Triangulate(Default::default()),
        );
    }),
    ("a bigger texture", |w, _| texture_size(w, SIZE * 2)),
    ("a smaller texture", |w, _| texture_size(w, SIZE / 2)),
];

fn texture_size(w: &mut Workbench, size: u32) {
    let mut texture = w.document().scene().texture();
    texture.size = size;
    w.document_mut()
        .execute(scene::Command::SetTexture(texture))
        .unwrap();
}

/// Those where pieces end up on each other, or off the texture and back on
/// it over others: the paint can't be kept, and the app says so.
const LAID_OVER: &[&str] = &[
    "pack stacked",
    "pack each on its own",
    "project flat",
    "project from a box",
    "project round",
    "project from a ball",
    "align with the world",
    "the project's density",
    "put on a trim row",
    "align",
    "spread",
    "copy to like pieces",
    "stitch",
    "orient by an edge",
    "unfold across",
    "unfold up",
];

#[test]
fn the_paint_stays_with_its_pieces_however_the_unwrap_changes() {
    let (mut harness, ids) = painted_pair();
    let places = spots(&harness);
    let before = look(&harness, &places);
    let painting = set_of(&harness);
    let settings = harness.state().workbench.uv_settings;
    let mut wrong = Vec::new();
    for (name, way) in WAYS {
        let w = &mut harness.state_mut().workbench;
        w.note = None;
        let steps = w.document().undo_steps();
        way(w, ids);
        for _ in 0..4 {
            harness.run();
        }
        let after = look(&harness, &places);
        let (most, worst) = apart(&before, &after);
        let kept = most <= 14.0 && worst <= 60.0;
        let said = note(&harness);
        println!("{name}: {most:.0} apart, {worst:.0} at worst; “{said}”");
        if !kept && !says_so(&said) {
            wrong.push(format!(
                "{name}: {most:.0} apart ({worst:.0}), and nothing said"
            ));
        }
        if !kept && !LAID_OVER.contains(name) {
            wrong.push(format!(
                "{name}: {most:.0} apart ({worst:.0}): it should be kept"
            ));
        }
        // Undone, everything is as it was, texel for texel.
        let w = &mut harness.state_mut().workbench;
        w.uv_settings = settings;
        w.mode = crate::palette::Mode::Model;
        while w.document().undo_steps() > steps {
            w.document_mut().undo().unwrap();
        }
        w.document_mut().set_selection(ids);
        harness.run();
        harness.run();
        assert_eq!(*set_of(&harness), *painting, "{name}, undone");
        assert_eq!(look(&harness, &places), before, "{name}, undone");
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn one_change_after_another_keeps_the_paint_and_going_back_loses_nothing() {
    let (mut harness, _) = painted_pair();
    let places = spots(&harness);
    let before = look(&harness, &places);
    let painting = set_of(&harness);
    let steps: [fn(&mut Workbench); 5] = [
        |w| unwrap_with(w, UnwrapWay::Automatic),
        |w| w.run_pack(),
        |w| w.run_uv_tool(UvTool::Straighten),
        |w| w.run_uv_tool(UvTool::Relax),
        |w| w.run_pack(),
    ];
    for step in steps {
        step(&mut harness.state_mut().workbench);
        harness.run();
        harness.run();
    }
    let (most, _) = apart(&before, &look(&harness, &places));
    assert!(most <= 24.0, "five moves later: {most}");
    // The first version kept by itself has it all as it was.
    let w = &harness.state().workbench;
    let list = w.document().scene().versions();
    let first = list.iter().find(|v| !v.paint.is_empty()).unwrap().clone();
    let kept = first.paint.iter().find(|p| p.material == WOOD).unwrap();
    assert_eq!(*kept.paint.whole().unwrap(), *painting);
    let id = first.id;
    let w = &mut harness.state_mut().workbench;
    w.go_back(id, super::unwrap_history::Bring::Painting);
    harness.run();
    harness.run();
    assert_eq!(*set_of(&harness), *painting, "texel for texel");
    assert_eq!(look(&harness, &places), before);
}
