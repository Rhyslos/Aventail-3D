//! Tests of a mesh's chunks: nothing lost or doubled when triangles and
//! edges are grouped, boxes that hold what they should, and boxes that
//! follow moved points exactly.

use super::cut::{Placed, split_from, split_sizes};
use super::fit::{box_round, box_without_reading};
use super::*;
use crate::MeshGeometry;
use crate::streams::Marks;
use glam::Vec3;
use mesh::{Mesh, PrimitiveKind, VertexId};
use std::sync::Arc;

/// Chunks of `chunk_triangles` for any mesh, however light.
fn small(chunk_triangles: usize) -> Chunking {
    Chunking {
        from_triangles: 0,
        chunk_triangles,
    }
}

fn chunked(mesh: &Mesh, chunk_triangles: usize) -> MeshGeometry {
    MeshGeometry::shaded_in_chunks(mesh, mesh::Hardness::Marked, small(chunk_triangles))
}

fn whole(mesh: &Mesh) -> MeshGeometry {
    MeshGeometry::shaded_in_chunks(mesh, mesh::Hardness::Marked, Chunking::WHOLE)
}

/// A ball of about 9 000 triangles.
fn ball() -> Mesh {
    mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 50.0,
        sides: 96,
        rings: 48,
    })
    .mesh()
}

/// A list of triangles (or edges), each with its vertices in order, the
/// list itself sorted: the same triangles whatever order they come in.
fn sorted<const N: usize>(list: &[u32]) -> Vec<[u32; N]> {
    let mut out: Vec<[u32; N]> = list
        .chunks_exact(N)
        .map(|c| std::array::from_fn(|i| c[i]))
        .collect();
    out.sort_unstable();
    out
}

fn place(geometry: &MeshGeometry, vertex: u32) -> Vec3 {
    Vec3::from(geometry.hot[vertex as usize].position)
}

/// Everything that must hold for any geometry's chunks.
fn assert_sound(geometry: &MeshGeometry) {
    let chunks = geometry.chunks();
    let list = chunks.list();
    // The chunks' triangles follow each other and take the whole list;
    // so do their edges.
    let (mut triangle, mut edge) = (0, 0);
    for chunk in list {
        assert_eq!(chunk.triangles.start, triangle);
        assert_eq!(chunk.edges.start, edge);
        assert_eq!(chunk.triangles.len() % 3, 0, "whole triangles");
        assert_eq!(chunk.edges.len() % 2, 0, "whole edges");
        (triangle, edge) = (chunk.triangles.end, chunk.edges.end);
    }
    assert_eq!(triangle as usize, geometry.triangles.len());
    assert_eq!(edge as usize, geometry.edges.len());
    // Every chunk's box holds every vertex its triangles and edges use.
    for chunk in list {
        let own = |range: &Range<u32>| range.start as usize..range.end as usize;
        let used = geometry.triangles[own(&chunk.triangles)]
            .iter()
            .chain(&geometry.edges[own(&chunk.edges)]);
        for v in used {
            let bounds = chunk.bounds.expect("real positions");
            assert!(
                bounds.contains(place(geometry, *v)),
                "{v} outside its chunk"
            );
        }
    }
    let all = Bounds::around(geometry.hot.iter().map(|v| Vec3::from(v.position)));
    let (boxes, whole) = chunks.boxes_afresh(&geometry.hot);
    assert_eq!(whole, all);
    let kept: Vec<Option<Bounds>> = list.iter().map(|c| c.bounds).collect();
    if chunks.loose() == 0 {
        // The boxes are what working them out afresh gives, and the
        // mesh's holds every vertex and is no bigger than needed.
        assert_eq!(kept, boxes);
        assert_eq!(chunks.bounds(), all);
    } else {
        // Loose since a big move: never smaller than afresh.
        let holds = |kept: Option<Bounds>, fresh: Option<Bounds>| match (kept, fresh) {
            (Some(kept), Some(fresh)) => kept.contains(fresh.min) && kept.contains(fresh.max),
            (None, _) => true,
            (Some(_), None) => false,
        };
        for (kept, fresh) in kept.iter().zip(&boxes) {
            assert!(holds(*kept, *fresh), "{kept:?} against {fresh:?}");
        }
        assert!(holds(chunks.bounds(), all));
    }
    // Each vertex knows exactly the chunks that use it.
    if let Some(table) = &chunks.table {
        let mut users = vec![Vec::new(); geometry.vertex_count()];
        for c in 0..list.len() {
            for v in table.vertices_of(c) {
                users[*v as usize].push(c as u32);
            }
        }
        for (v, users) in users.iter().enumerate() {
            assert!(!users.is_empty(), "vertex {v} is in no chunk");
            let mut told = Vec::new();
            table.chunks_of(v as u32, |c| told.push(c));
            assert_eq!(&told, users, "vertex {v}");
        }
    }
}

#[test]
fn a_light_mesh_is_one_chunk_with_its_lists_as_they_were() {
    let ball = ball();
    let geometry = MeshGeometry::new(&ball);
    assert_sound(&geometry);
    let chunks = geometry.chunks();
    assert!(!chunks.by_place());
    assert_eq!(chunks.list().len(), 1);
    assert_eq!(
        chunks.list()[0].triangles,
        0..geometry.triangles.len() as u32
    );
    assert_eq!(chunks.list()[0].edges, 0..geometry.edges.len() as u32);
    assert_eq!(chunks.list()[0].bounds, chunks.bounds());
    assert_eq!(chunks.bounds(), ball.bounds());
    // The standard cut starts at 200 000 triangles, in chunks of 16 000.
    assert_eq!(Chunking::default(), Chunking::STANDARD);
    assert_eq!(Chunking::STANDARD.from_triangles, 200_000);
    assert_eq!(Chunking::STANDARD.chunk_triangles, 16_000);
    // Cutting it changes neither the vertices nor which triangles and
    // edges there are, only their order.
    let cut = chunked(&ball, 500);
    assert_eq!(cut.hot, geometry.hot);
    assert_eq!(cut.cold, geometry.cold);
    assert_eq!(
        sorted::<3>(&cut.triangles),
        sorted::<3>(&geometry.triangles)
    );
    assert_eq!(sorted::<2>(&cut.edges), sorted::<2>(&geometry.edges));
    assert_ne!(cut.triangles, geometry.triangles);
}

#[test]
fn a_heavy_mesh_is_cut_into_chunks_by_place() {
    let ball = ball();
    let geometry = chunked(&ball, 500);
    assert_sound(&geometry);
    let chunks = geometry.chunks();
    assert!(chunks.by_place());
    let triangles = geometry.triangles.len() / 3;
    let with_triangles: Vec<&Chunk> = chunks
        .list()
        .iter()
        .filter(|c| !c.triangles.is_empty())
        .collect();
    assert_eq!(with_triangles.len(), triangles.div_ceil(500));
    for chunk in &with_triangles {
        let count = chunk.triangles.len() / 3;
        assert!((200..=500).contains(&count), "{count} triangles");
    }
    // Grouped by place: a chunk covers a small part of the ball, not a
    // band right round it. All the boxes together are far smaller than
    // as many boxes round the whole ball.
    let widest = |b: &Bounds| b.size().max_element();
    let across = widest(&chunks.bounds().unwrap());
    for chunk in &with_triangles {
        let wide = widest(&chunk.bounds.unwrap());
        assert!(wide < across * 0.8, "{wide} of {across}");
    }
    // Left in the order they were made, the same chunks would each be a
    // band right round the ball.
    let bands = MeshGeometry::shaded_in_chunks(&ball, mesh::Hardness::Marked, Chunking::WHOLE);
    let band = Bounds::around(
        bands.triangles[12_000..13_500]
            .iter()
            .map(|v| place(&bands, *v)),
    );
    assert!(widest(&band.unwrap()) > across * 0.95);
    // Inside a chunk the triangles keep the order they had.
    let order: std::collections::HashMap<[u32; 3], usize> = whole(&ball)
        .triangles
        .chunks_exact(3)
        .enumerate()
        .map(|(i, t)| ([t[0], t[1], t[2]], i))
        .collect();
    for chunk in &with_triangles {
        let own = chunk.triangles.start as usize..chunk.triangles.end as usize;
        let was: Vec<usize> = geometry.triangles[own]
            .chunks_exact(3)
            .map(|t| order[&[t[0], t[1], t[2]]])
            .collect();
        assert!(was.windows(2).all(|pair| pair[0] < pair[1]));
    }
}

#[test]
fn chunks_stay_inside_each_material_slots_part() {
    let mut ball = ball();
    let centre = ball.bounds().unwrap().centre();
    let upper: Vec<mesh::FaceId> = ball
        .faces()
        .filter(|(_, corners)| ball.position(corners[0]).unwrap().z > centre.z)
        .map(|(f, _)| f)
        .collect();
    mesh::material::set_material(&mut ball, &upper, 3);
    let geometry = chunked(&ball, 300);
    assert_sound(&geometry);
    assert_eq!(geometry.slot_ranges.len(), 2);
    for chunk in geometry.chunks().list() {
        if chunk.triangles.is_empty() {
            continue;
        }
        let inside = geometry.slot_ranges.iter().filter(|(_, range)| {
            range.start <= chunk.triangles.start && chunk.triangles.end <= range.end
        });
        assert_eq!(inside.count(), 1, "{:?}", chunk.triangles);
    }
    // Each slot's part still holds only its own material's triangles.
    for (slot, range) in &geometry.slot_ranges {
        let own = &geometry.triangles[range.start as usize..range.end as usize];
        assert!(
            own.iter()
                .all(|v| geometry.cold[*v as usize].material == *slot)
        );
    }
}

#[test]
fn one_triangle_and_everything_in_one_chunk() {
    let mut one = Mesh::new();
    let corners: Vec<VertexId> = [Vec3::ZERO, Vec3::X * 10.0, Vec3::Y * 10.0]
        .into_iter()
        .map(|p| one.add_vertex(p).unwrap())
        .collect();
    one.add_face(&corners).unwrap();
    for chunking in [Chunking::STANDARD, small(1), small(16_000)] {
        let geometry = MeshGeometry::shaded_in_chunks(&one, mesh::Hardness::Marked, chunking);
        assert_sound(&geometry);
        assert_eq!(geometry.chunks().list().len(), 1, "{chunking:?}");
        assert_eq!(geometry.chunks().list()[0].triangles, 0..3);
        assert_eq!(geometry.chunks().list()[0].edges, 0..6);
        assert_eq!(geometry.triangles.len(), 3);
    }
    // A mesh cut by place whose triangles all fit one chunk.
    let ball = ball();
    let geometry = chunked(&ball, 1_000_000);
    assert_sound(&geometry);
    assert!(geometry.chunks().by_place());
    assert_eq!(geometry.chunks().list().len(), 1);
    assert_eq!(geometry.triangles, whole(&ball).triangles, "order kept");
    assert_eq!(geometry.edges, whole(&ball).edges);
    // A chunk a triangle.
    let cube = PrimitiveKind::Cube.standard().mesh();
    let geometry = chunked(&cube, 1);
    assert_sound(&geometry);
    assert_eq!(geometry.chunks().list().len(), 12);
    // A chunk size of nothing counts as one.
    assert_eq!(chunked(&cube, 0).chunks().list().len(), 12);
}

#[test]
fn nothing_to_draw_has_no_chunks_and_loose_parts_get_their_own() {
    let empty = chunked(&Mesh::new(), 4);
    assert!(empty.chunks().list().is_empty());
    assert_eq!(empty.chunks().bounds(), None);
    assert_eq!(MeshGeometry::new(&Mesh::new()).chunks().list().len(), 0);
    // Points alone: one chunk, nothing to draw in it, boxed for the dots.
    let mut points = Mesh::new();
    points.add_vertex(Vec3::new(1.0, 2.0, 3.0)).unwrap();
    points.add_vertex(Vec3::new(-4.0, 0.0, 9.0)).unwrap();
    for geometry in [chunked(&points, 4), MeshGeometry::new(&points)] {
        assert_sound(&geometry);
        assert_eq!(geometry.chunks().list().len(), 1);
        assert!(geometry.chunks().list()[0].triangles.is_empty());
        assert_eq!(geometry.chunks().bounds(), points.bounds());
    }
    // A cube with a point far off that no polygon uses: the cube's chunks
    // don't reach for it, a last chunk without triangles holds it, and
    // the mesh's box does.
    let mut cube = PrimitiveKind::Cube.standard().mesh();
    let far = Vec3::new(900.0, 0.0, 0.0);
    cube.add_vertex(far).unwrap();
    let geometry = chunked(&cube, 4);
    assert_sound(&geometry);
    let list = geometry.chunks().list();
    let last = list.last().unwrap();
    assert!(last.triangles.is_empty() && last.edges.is_empty());
    assert_eq!(last.bounds, Bounds::new(far, far));
    for chunk in &list[..list.len() - 1] {
        assert!(!chunk.bounds.unwrap().contains(far));
    }
    assert!(geometry.chunks().bounds().unwrap().contains(far));
}

#[test]
fn triangles_in_the_same_place_keep_their_order() {
    // Two balls in one mesh at exactly the same place: every triangle of
    // the first is drawn before its twin of the second, in chunks as
    // without them, so the same one shows.
    let one = ball();
    let mut both = Mesh::new();
    for _ in 0..2 {
        let points: Vec<VertexId> = one
            .vertices()
            .map(|(_, p)| both.add_vertex(p).unwrap())
            .collect();
        let number: std::collections::HashMap<VertexId, usize> = one
            .vertices()
            .enumerate()
            .map(|(i, (v, _))| (v, i))
            .collect();
        for (_, corners) in one.faces() {
            let own: Vec<VertexId> = corners.iter().map(|v| points[number[v]]).collect();
            both.add_face(&own).unwrap();
        }
    }
    for size in [1, 7, 100, 3000] {
        let geometry = chunked(&both, size);
        assert_sound(&geometry);
        let half = geometry.vertex_count() as u32 / 2;
        // Where each triangle of the first ball is in the list.
        let mut first = std::collections::HashMap::new();
        for (i, t) in geometry.triangles.chunks_exact(3).enumerate() {
            if t[0] < half {
                first.insert([t[0], t[1], t[2]], i);
            }
        }
        let mut twins = 0;
        for (i, t) in geometry.triangles.chunks_exact(3).enumerate() {
            if t[0] >= half {
                let twin = [t[0] - half, t[1] - half, t[2] - half];
                assert!(first[&twin] < i, "chunks of {size}");
                twins += 1;
            }
        }
        assert_eq!(twins, geometry.triangles.len() / 6);
    }
}

#[test]
fn the_chunks_are_the_same_on_any_number_of_cores() {
    // Triangles' middles scattered by a fixed rule, some at the same
    // place, split on one thread and on many.
    let mut seed = 12345u32;
    let mut next = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    let placed: Vec<Placed> = (0..20_000)
        .map(|i| Placed {
            at: if i % 50 == 0 {
                [0.5; 3]
            } else {
                [next() * 100.0, next() * 10.0, next()]
            },
            triangle: i,
        })
        .collect();
    let split_on = |threads: usize| {
        let mut items = placed.clone();
        split_from(&mut items, 37, threads, 500);
        items.iter().map(|p| p.triangle).collect::<Vec<u32>>()
    };
    let alone = split_on(1);
    for threads in [2, 3, 4, 7, 32] {
        assert_eq!(split_on(threads), alone, "{threads} threads");
    }
    let mut sizes = Vec::new();
    split_sizes(placed.len(), 37, &mut sizes);
    assert_eq!(sizes.len(), 37);
    assert_eq!(sizes.iter().sum::<usize>(), placed.len());
    assert!(sizes.iter().all(|s| *s <= placed.len().div_ceil(37)));
    // A whole geometry too, with the work shared as on other computers.
    let ball = ball();
    let alone = mesh::parallel::with_cores(1, || chunked(&ball, 300));
    for cores in [2, 4, 32] {
        let shared = mesh::parallel::with_cores(cores, || chunked(&ball, 300));
        assert_eq!(shared.triangles, alone.triangles);
        assert_eq!(shared.edges, alone.edges);
        assert_eq!(shared.chunks().list(), alone.chunks().list());
    }
}

/// `mesh` with every point within `reach` of `middle` moved by `by`
/// (each by its own amount), and the points that moved.
fn pushed(
    mesh: &Mesh,
    middle: Vec3,
    reach: f32,
    by: impl Fn(Vec3) -> Vec3,
) -> (Mesh, Vec<VertexId>) {
    let moves: Vec<(VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(middle) < reach)
        .map(|(v, p)| (v, p + by(p)))
        .collect();
    let mut after = mesh.clone();
    after.set_positions(&moves);
    let moved = moves.iter().map(|(v, _)| *v).collect();
    (after, moved)
}

/// A move of the points round a place: from where (off the middle), how
/// far it reaches, and how far each point goes.
type Step = (Vec3, f32, fn(Vec3) -> Vec3);

fn boxes(geometry: &MeshGeometry) -> (Vec<Option<Bounds>>, Option<Bounds>) {
    let chunks = geometry.chunks();
    (
        chunks.list().iter().map(|c| c.bounds).collect(),
        chunks.bounds(),
    )
}

#[test]
fn boxes_follow_moved_points_and_go_back_with_them() {
    let ball = ball();
    let centre = ball.bounds().unwrap().centre();
    for mut geometry in [chunked(&ball, 300), whole(&ball), MeshGeometry::new(&ball)] {
        let start = boxes(&geometry);
        let mut shown = ball.clone();
        // Pushed out, pulled in (boxes must shrink too), dragged
        // sideways, and one point alone.
        let steps: [Step; 4] = [
            (Vec3::new(50.0, 0.0, 0.0), 30.0, |_| Vec3::X * 9.0),
            (Vec3::new(50.0, 0.0, 0.0), 45.0, |_| Vec3::X * -20.0),
            (Vec3::new(0.0, 0.0, 50.0), 25.0, |p| {
                Vec3::new(p.z, -p.x, 3.0) * 0.2
            }),
            (Vec3::new(0.0, -50.0, 0.0), 4.0, |_| {
                Vec3::new(0.0, -70.0, 0.0)
            }),
        ];
        for (from, reach, by) in steps {
            let (next, moved) = pushed(&shown, centre + from, reach, by);
            assert!(!moved.is_empty());
            let before = boxes(&geometry);
            geometry.moved(&next, &moved);
            assert_sound(&geometry);
            assert_ne!(boxes(&geometry), before, "the boxes moved");
            shown = next;
        }
        // A mask changes no box.
        let shade = vec![200u8; ball.point_slot_count()];
        let before = boxes(&geometry);
        geometry.shade_points(&shown, &shade, None);
        assert_eq!(boxes(&geometry), before);
        // Undo back to the start: the boxes it started with, exactly.
        let back = ball.moved_since(&shown).unwrap();
        geometry.moved(&ball, &back);
        assert_sound(&geometry);
        assert_eq!(boxes(&geometry), start);
        // Nothing moved: nothing changes.
        geometry.moved(&ball, &[]);
        assert_eq!(boxes(&geometry), start);
    }
}

#[test]
fn a_box_is_told_without_reading_only_when_it_surely_can_be() {
    let bounds = |min: f32, max: f32| Bounds {
        min: Vec3::splat(min),
        max: Vec3::splat(max),
    };
    let old = bounds(0.0, 10.0);
    // Vertex 1 holds every low side of the old box and vertex 2 every
    // high side; vertices 5 and 6 are the moved ones.
    let holders = [1, 1, 1, 2, 2, 2];
    let moved_to = |low: f32, high: f32| {
        let mut now = Fitting::default();
        now.take(5, [low; 3]);
        now.take(6, [high; 3]);
        now
    };
    let marks = |moved: &[usize]| {
        let mut marks = Marks::new(10);
        for v in moved {
            marks.set(*v);
        }
        marks
    };
    let told =
        |now: &Fitting, moved: &[usize]| box_without_reading(old, &holders, now, &marks(moved));
    // The holders stayed: every side still stands, wherever the moved
    // ones went inside the box.
    assert_eq!(told(&moved_to(4.0, 5.0), &[5, 6]), Some((old, holders)));
    // They went further out: the sides are theirs now.
    assert_eq!(
        told(&moved_to(-2.0, 14.0), &[5, 6]),
        Some((bounds(-2.0, 14.0), [5, 5, 5, 6, 6, 6]))
    );
    // The high side's holder moved and the moved ones reach as far, or
    // further: theirs.
    assert_eq!(
        told(&moved_to(3.0, 10.0), &[2, 5, 6]),
        Some((old, [1, 1, 1, 6, 6, 6]))
    );
    assert_eq!(
        told(&moved_to(3.0, 12.0), &[2, 5, 6]),
        Some((bounds(0.0, 12.0), [1, 1, 1, 6, 6, 6]))
    );
    // A side's holder moved and the moved ones no longer reach it: what
    // stayed may or may not, so it can't be told.
    assert_eq!(told(&moved_to(3.0, 9.5), &[2, 5, 6]), None);
    assert_eq!(told(&moved_to(0.5, 6.0), &[1, 5, 6]), None);
    // A box with no holder known is read.
    let unknown = box_without_reading(old, &[NONE; 6], &moved_to(4.0, 5.0), &marks(&[5]));
    assert_eq!(unknown, None);
}

#[test]
fn random_moves_never_leave_a_box_wrong() {
    // Hundreds of moves of all kinds on a ball in chunks and on a whole
    // one: out, in, sideways, flattened onto a plane (many vertices at
    // one height, on a box's side), gathered into one point, and back to
    // where they started. After each the boxes are what working them
    // out afresh gives.
    let ball = ball();
    let centre = ball.bounds().unwrap().centre();
    let mut seed = 99u32;
    let mut roll = move || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / (1 << 24) as f32
    };
    // Fitted exactly at once (as a small move is), and left loose where
    // that would mean reading (as a sculpting dab is), settled every few
    // rounds.
    let ways = [
        (usize::MAX, chunked(&ball, 150)),
        (usize::MAX, whole(&ball)),
    ];
    let loosely = [(0, chunked(&ball, 150)), (0, whole(&ball))];
    let (mut left_loose, mut told) = (0, 0);
    for (exact_up_to, mut geometry) in ways.into_iter().chain(loosely) {
        let mut shown = ball.clone();
        for round in 0..150 {
            let way = Vec3::new(roll() - 0.5, roll() - 0.5, roll() - 0.5).normalize_or(Vec3::X);
            let (middle, reach) = (centre + way * 50.0, 5.0 + roll() * 60.0);
            let amount = (roll() - 0.5) * 30.0;
            let next = match round % 6 {
                0 => {
                    pushed(&shown, middle, reach, |p| {
                        (p - centre).normalize_or_zero() * amount
                    })
                    .0
                }
                1 => pushed(&shown, middle, reach, |_| way * amount).0,
                // Flattened onto the plane through the middle.
                2 => pushed(&shown, middle, reach, |p| -way * (p - middle).dot(way)).0,
                // Gathered into the middle.
                3 => pushed(&shown, middle, reach, |p| middle - p).0,
                // Moved nowhere.
                4 => pushed(&shown, middle, reach, |_| Vec3::ZERO).0,
                // Back to the start.
                _ => ball.clone(),
            };
            let moved = next.moved_since(&shown).unwrap();
            geometry.moved_exact_up_to(&next, &moved, exact_up_to);
            assert_sound(&geometry);
            if geometry.chunks().loose() > 0 {
                left_loose += 1;
                assert_eq!(exact_up_to, 0, "an exact move leaves nothing loose");
            } else if !moved.is_empty() {
                told += 1;
            }
            if round % 5 == 4 || exact_up_to != 0 {
                let loose = geometry.chunks().loose() > 0;
                assert_eq!(geometry.settle_boxes(), loose);
                let chunks = geometry.chunks();
                assert_eq!(
                    boxes(&geometry),
                    chunks.boxes_afresh(&geometry.hot),
                    "round {round}"
                );
                assert_eq!(chunks.bounds(), next.bounds(), "round {round}");
                assert_eq!(chunks.loose(), 0);
            }
            shown = next;
        }
    }
    // Both happen often: moves whose boxes are told exactly without
    // reading, and moves that leave some loose.
    assert!(
        left_loose > 40 && told > 200,
        "{left_loose} loose, {told} told"
    );
}

#[test]
fn a_big_move_leaves_boxes_loose_never_too_small_until_settled() {
    let ball = ball();
    let centre = ball.bounds().unwrap().centre();
    let start = chunked(&ball, 150);
    let mut geometry = start.clone();
    // Pushed out: the moved vertices reach further on the sides they
    // held, which is told without reading anything; the sides facing the
    // middle of the ball may have drawn in.
    let (out, moved) = pushed(&ball, centre + Vec3::X * 50.0, 40.0, |p| (p - centre) * 0.2);
    geometry.moved_exact_up_to(&out, &moved, 0);
    assert_sound(&geometry);
    let loose = geometry.chunks().loose();
    assert!(loose > 0, "some sides may have drawn in");
    assert!(loose < geometry.chunks().list().len() / 2, "{loose}");
    // The same move fitted exactly at once leaves none loose, and its
    // boxes are inside the loose ones.
    let mut exact = start.clone();
    exact.moved_exact_up_to(&out, &moved, usize::MAX);
    assert_eq!(exact.chunks().loose(), 0);
    assert_sound(&exact);
    assert_ne!(boxes(&geometry), boxes(&exact));
    // Back again, loosely: every box still holds its vertices, though
    // the reached ones are bigger than at the start.
    let back = ball.moved_since(&out).unwrap();
    geometry.moved_exact_up_to(&ball, &back, 0);
    assert_sound(&geometry);
    assert!(geometry.chunks().loose() >= loose);
    assert_ne!(boxes(&geometry), boxes(&start));
    // Settled: exactly the boxes it started with, and nothing left to do.
    assert!(geometry.settle_boxes());
    assert_eq!(boxes(&geometry), boxes(&start));
    assert_eq!(geometry.chunks().loose(), 0);
    assert!(!geometry.settle_boxes());
    assert!(!MeshGeometry::new(&Mesh::new()).settle_boxes());
    // A light mesh's one box is loose and settled the same way.
    let mut light = whole(&ball);
    let lights = boxes(&light);
    light.moved_exact_up_to(&out, &moved, 0);
    light.moved_exact_up_to(&ball, &back, 0);
    assert_sound(&light);
    assert_eq!(light.chunks().loose(), 1);
    assert!(light.settle_boxes());
    assert_eq!(boxes(&light), lights);
    // The standard: a move of a few points is exact at once.
    let mut standard = start.clone();
    standard.moved(&out, &moved);
    assert!(moved.len() < 4096);
    assert_eq!(standard.chunks().loose(), 0);
    assert_eq!(boxes(&standard), boxes(&exact));
}

#[test]
fn only_the_chunks_a_move_reaches_are_fitted_again() {
    let ball = ball();
    let mut geometry = chunked(&ball, 300);
    let centre = ball.bounds().unwrap().centre();
    let before = boxes(&geometry).0;
    let (next, moved) = pushed(&ball, centre + Vec3::X * 50.0, 12.0, |_| Vec3::X * 5.0);
    geometry.moved(&next, &moved);
    let after = boxes(&geometry).0;
    let changed = before.iter().zip(&after).filter(|(a, b)| a != b).count();
    assert!((1..=6).contains(&changed), "{changed} of {}", after.len());
    assert_sound(&geometry);
}

#[test]
fn boxes_follow_loose_points_and_wire_edges() {
    // A cube with a point no polygon uses: moved far away, the box of
    // its chunk and of the mesh go with it.
    let mut cube = PrimitiveKind::Cube.standard().mesh();
    let loose = cube.add_vertex(Vec3::new(0.0, 0.0, 300.0)).unwrap();
    for mut geometry in [chunked(&cube, 4), MeshGeometry::new(&cube)] {
        let mut after = cube.clone();
        after.set_position(loose, Vec3::new(700.0, -20.0, 5.0));
        geometry.moved(&after, &[loose]);
        assert_sound(&geometry);
        assert!(
            geometry
                .chunks()
                .bounds()
                .unwrap()
                .contains(Vec3::new(700.0, -20.0, 5.0))
        );
        assert!(
            !geometry
                .chunks()
                .bounds()
                .unwrap()
                .contains(Vec3::new(0.0, 0.0, 300.0))
        );
    }
}

#[test]
fn a_position_that_is_not_a_number_is_never_boxed() {
    let cube = PrimitiveKind::Cube.standard().mesh();
    let corner = cube.vertices().next().unwrap().0;
    for broken in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        for mut geometry in [chunked(&cube, 2), MeshGeometry::new(&cube)] {
            let mut after = cube.clone();
            after.set_position(corner, Vec3::new(0.0, broken, 0.0));
            geometry.moved(&after, &[corner]);
            let chunks = geometry.chunks();
            // No box for the mesh, nor for the chunks using the corner:
            // they are always drawn. The others keep theirs.
            assert_eq!(chunks.bounds(), None, "{broken}");
            let unboxed = chunks.list().iter().filter(|c| c.bounds.is_none()).count();
            assert!(unboxed >= 1);
            if chunks.by_place() {
                assert!(unboxed < chunks.list().len());
            }
            // Brought back, so are the boxes.
            geometry.moved(&cube, &[corner]);
            assert_sound(&geometry);
        }
    }
    assert_eq!(box_round(std::iter::empty()), None);
    assert_eq!(
        box_round([[1.0, 2.0, 3.0]].into_iter()),
        Bounds::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(1.0, 2.0, 3.0))
    );
}

#[test]
fn boxes_are_right_after_every_brush_and_after_undoing_its_stroke() {
    // A real stroke of each sculpting brush on a ball drawn in chunks:
    // after every dab the boxes are what working them out afresh gives,
    // and after the stroke is taken back they are the boxes it started
    // with.
    let ball = Arc::new(ball());
    let centre = ball.bounds().unwrap().centre();
    let start = chunked(&ball, 300);
    // Each brush's stroke twice: its boxes fitted exactly at once, and
    // left loose as a big dab's are, then settled.
    let ways = [usize::MAX, 0];
    for (kind, exact_up_to) in sculpt::BrushKind::ALL
        .into_iter()
        .flat_map(|kind| ways.map(|way| (kind, way)))
    {
        let mut geometry = start.clone();
        let mut live = sculpt::LiveSculpt::new(Arc::clone(&ball), None);
        let mut shown = Arc::clone(&ball);
        let mut moved_any = false;
        for step in 0..4 {
            let at = centre + Vec3::new(50.0, step as f32 * 4.0, 0.0);
            live.dab(&sculpt::Dab {
                kind,
                centre: at,
                radius: 22.0,
                strength: 1.0,
                falloff: sculpt::Falloff::Smooth,
                invert: step == 3,
            });
            let next = live.shape();
            let moved = next.moved_since(&shown).expect("a dab keeps the polygons");
            moved_any |= !moved.is_empty();
            geometry.moved_exact_up_to(&next, &moved, exact_up_to);
            assert_sound(&geometry);
            if exact_up_to != 0 {
                assert_eq!(geometry.chunks().loose(), 0);
            }
            shown = next;
        }
        // The mask brush moves nothing; every other brush does.
        assert_eq!(moved_any, kind != sculpt::BrushKind::Mask, "{kind:?}");
        live.cancel();
        let back = live.shape();
        let moved = back.moved_since(&shown).expect("the same polygons");
        geometry.moved_exact_up_to(&back, &moved, exact_up_to);
        assert_sound(&geometry);
        geometry.settle_boxes();
        assert_sound(&geometry);
        assert_eq!(boxes(&geometry), boxes(&start), "{kind:?}");
        assert_eq!(geometry.hot, start.hot, "{kind:?}");
    }
}

#[test]
fn a_new_shape_gets_new_chunks() {
    // A remesh or a change of level is a new mesh: its geometry is built
    // afresh, with chunks of its own.
    let ball = ball();
    let before = chunked(&ball, 300);
    let denser = mesh::Primitive::Sphere(mesh::SphereParams {
        radius: 80.0,
        sides: 128,
        rings: 64,
    })
    .mesh();
    let after = chunked(&denser, 300);
    assert_sound(&after);
    assert!(after.chunks().list().len() > before.chunks().list().len());
    assert_eq!(after.chunks().bounds(), denser.bounds());
    // Forgetting the index lists once uploaded keeps the chunks working.
    let mut kept = after.clone();
    kept.forget_indices();
    let centre = denser.bounds().unwrap().centre();
    let (next, moved) = pushed(&denser, centre + Vec3::Z * 80.0, 30.0, |_| Vec3::Z * 10.0);
    kept.moved(&next, &moved);
    let (fresh, whole) = kept.chunks().boxes_afresh(&kept.hot);
    assert_eq!(boxes(&kept), (fresh, whole));
    assert_eq!(kept.chunks().bounds(), next.bounds());
    assert!(kept.chunks().memory_bytes() > 0);
}
