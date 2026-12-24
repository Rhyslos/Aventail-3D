//! Part of the heavy-mesh check (DESIGN.md §4.8): turning a shape of
//! millions of polygons into GPU geometry, and updating it after a move,
//! a big sculpting dab and a mask. Run with `tools/heavy/heavy-check.sh`.

use super::*;
use std::time::{Duration, Instant};

/// How many more dabs of the same stroke are timed after the first.
const LATER_DABS: u32 = 4;

/// Every point of `mesh` within 52 cm of the front of the heavy ball
/// pushed out a little: a big sculpting dab (decision 0313), as a brush
/// with about 140 000 points in reach does on the heavy shape.
fn big_dab(mesh: &Mesh) -> Mesh {
    big_dab_by(mesh, 1.0)
}

/// The same dab pushing `by` centimetres at its middle: in, when
/// negative.
fn big_dab_by(mesh: &Mesh, by: f32) -> Mesh {
    let (front, middle) = (Vec3::new(0.0, -100.0, 100.0), Vec3::new(0.0, 0.0, 100.0));
    let dab: Vec<(VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(front) < 52.0)
        .map(|(v, p)| {
            let out = (p - middle).normalize_or_zero();
            (v, p + out * by * (1.0 - p.distance(front) / 52.0))
        })
        .collect();
    let mut dabbed = mesh.clone();
    dabbed.set_positions(&dab);
    dabbed
}

fn row(what: &str, took: Duration, target: Option<u128>) -> bool {
    let ok = target.is_none_or(|t| took.as_millis() <= t);
    println!(
        "{:<58} {:>8.1}ms {:>10} {:>10}  {}",
        what,
        took.as_secs_f64() * 1000.0,
        "",
        target.map_or(String::new(), |t| format!("{t}ms")),
        match (target, ok) {
            (None, _) => "",
            (_, true) => "ok",
            (_, false) => "SLOW",
        }
    );
    ok
}

#[test]
#[ignore = "heavy: run with tools/heavy/heavy-check.sh"]
fn heavy_geometry_check() {
    let polygons: usize = std::env::var("HEAVY_POLYGONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3_000_000);
    let mesh = mesh::samples::heavy_ball(polygons, 100.0);
    // Shaded by angle, as the app draws it while Automatic hard edges
    // is on (the standard, decision 0064).
    let start = Instant::now();
    let mut geometry = MeshGeometry::shaded(&mesh, mesh::Hardness::ByAngle(30.0));
    let built = start.elapsed();
    let mut after = mesh.clone();
    let moved: Vec<VertexId> = mesh.faces().nth(polygons / 2).unwrap().1.to_vec();
    for v in &moved {
        let p = after.position(*v).unwrap();
        after.set_position(*v, p + Vec3::Z * 5.0);
    }
    let start = Instant::now();
    let found = after.moved_since(&mesh).expect("same faces");
    // Whether an edge turned sharp or soft doesn't matter here: a heavy
    // shape follows the move at once and is rebuilt in the background.
    let small = geometry.moved(&after, &found);
    let updated = start.elapsed();
    // A big sculpting dab, followed as the app follows a stroke each
    // frame: the points that moved are found, then the drawing is brought
    // up to date round them (shaded by angle: whether edges turned sharp
    // or soft is checked once the stroke stops).
    let dabbed = big_dab(&after);
    // Kept to fit the chunks' boxes once more, on their own, below.
    let mut chunks_before = geometry.chunks.clone();
    let start = Instant::now();
    let found = dabbed.moved_since(&after).expect("same faces");
    let finding = start.elapsed();
    let big = geometry.moved(&dabbed, &found);
    let dab_took = start.elapsed();
    // What of that is fitting the boxes of the chunks the dab reached
    // again (milestone 3 of the viewport overhaul): done once more, the
    // same way.
    let fitted: Vec<Option<mesh::Bounds>> =
        geometry.chunks.list().iter().map(|c| c.bounds).collect();
    let before = fitted.len();
    let start = Instant::now();
    let mut marks = Marks::new(geometry.hot.len());
    let mut refit = chunks_before.refitting();
    for range in &big.hot {
        for vertex in range.clone() {
            marks.set(vertex);
            chunks_before.moved(&mut refit, vertex as u32, geometry.hot[vertex].position);
        }
    }
    chunks_before.refit(&geometry.hot, &marks, &refit, false);
    let refitted = start.elapsed();
    let again = chunks_before.list().iter().map(|c| c.bounds);
    assert!(again.eq(fitted.iter().copied()), "fitted the same again");
    let loose = geometry.chunks().loose();
    let mut touched = Marks::new(before);
    for range in &big.hot {
        for vertex in range.clone() {
            geometry.chunks.each_chunk_of(vertex as u32, |c| {
                touched.set(c);
            });
        }
    }
    let mut reached = 0;
    touched.each(|_| reached += 1);
    let start = Instant::now();
    let follows = geometry.can_follow(&after, &dabbed, &found);
    let checked = start.elapsed();
    // The stroke's next dabs, each pushing the same points a little
    // further: what a frame costs once the stroke is under way.
    let mut shown = dabbed;
    let mut later = Duration::ZERO;
    for _ in 0..LATER_DABS {
        let next = big_dab(&shown);
        let start = Instant::now();
        let found = next.moved_since(&shown).expect("same faces");
        geometry.moved(&next, &found);
        later += start.elapsed();
        shown = next;
    }
    // A dab that digs in: the chunks' boxes draw in, so more of them
    // are left loose (the viewport overhaul, milestone 3).
    let dug = big_dab_by(&shown, -1.0);
    let start = Instant::now();
    let found_dug = dug.moved_since(&shown).expect("same faces");
    geometry.moved(&dug, &found_dug);
    let dug_took = start.elapsed();
    let shown = dug;
    // The mask over half the shape changing (decision 0310): every
    // point's shade.
    let shade: Vec<u8> = shown
        .point_slots()
        .map(|p| if p.is_some_and(|p| p.x < 0.0) { 255 } else { 0 })
        .collect();
    let start = Instant::now();
    let changed: Vec<VertexId> = (0..shade.len() as u32)
        .filter(|i| shade[*i as usize] != 0)
        .map(VertexId::from_raw)
        .collect();
    let mask = geometry.shade_points(&shown, &shade, Some(&changed));
    let masked = start.elapsed();
    let vertex = std::mem::size_of::<HotVertex>() + std::mem::size_of::<ColdVertex>();
    let bytes: usize =
        geometry.vertex_count() * vertex + (geometry.triangles.len() + geometry.edges.len()) * 4;
    println!();
    println!("Heavy-mesh check, drawing: {polygons} polygons");
    let mut ok = true;
    ok &= row(
        "Turn it into GPU geometry (once per new shape)",
        built,
        Some(3000),
    );
    ok &= row(
        "Update it after moving a polygon (each drag frame)",
        updated,
        Some(10),
    );
    ok &= row(
        "Update it after a big sculpting dab (each dab frame)",
        dab_took,
        Some(15),
    );
    row("  of which finding the points that moved", finding, None);
    ok &= row(
        "  of which fitting its chunks' boxes again",
        refitted,
        Some(2),
    );
    row(
        "  the stroke's next dabs, on average",
        later / LATER_DABS,
        None,
    );
    row(
        "  a dab that digs in (more boxes left loose)",
        dug_took,
        None,
    );
    ok &= row(
        "Check its shading once the stroke stops (heavy shapes)",
        checked,
        Some(100),
    );
    ok &= row("Shade a mask over half of it", masked, Some(25));
    let megabytes = |bytes: u64| bytes as f64 / 1e6;
    println!(
        "GPU memory for it: about {} MB; {} vertices updated; the dab moved {} points, \
         {} vertices updated{}",
        bytes / 1_000_000,
        small.hot_vertices(),
        found.len(),
        big.hot_vertices(),
        if follows {
            ""
        } else {
            " (edges turned sharp: rebuilt in the background)"
        }
    );
    println!(
        "The dab uploads {} ranges, {:.1} MB (places and shading only; {:.1} MB with one \
         stream); the mask uploads {:.1} MB ({:.1} MB with one stream)",
        big.hot.len(),
        megabytes(big.bytes()),
        megabytes((big.hot_vertices() * vertex) as u64),
        megabytes(mask.bytes()),
        megabytes((mask.cold_vertices() * vertex) as u64),
    );
    println!(
        "It is drawn in {} chunks ({:.1} MB kept for them); the dab reached {reached} and left \
         {loose} loose, the stroke {} in all",
        geometry.chunks().list().len(),
        megabytes(geometry.chunks().memory_bytes()),
        geometry.chunks().loose(),
    );
    // Once the stroke stops and the shape is shown unchanged again: the
    // boxes its dabs left loose fitted exactly.
    let start = Instant::now();
    assert!(geometry.settle_boxes());
    row(
        "Fit its loose boxes again once the stroke stops",
        start.elapsed(),
        None,
    );
    let (boxes, whole) = geometry.chunks.boxes_afresh(&geometry.hot);
    let settled = geometry.chunks.list().iter().map(|c| c.bounds);
    assert!(settled.eq(boxes), "exact once settled");
    assert_eq!(geometry.chunks.bounds(), whole);
    // Without chunks, to see what cutting it into them costs.
    let start = Instant::now();
    let whole =
        MeshGeometry::shaded_in_chunks(&mesh, mesh::Hardness::ByAngle(30.0), Chunking::WHOLE);
    row(
        "Turn it into GPU geometry without chunks (to compare)",
        start.elapsed(),
        None,
    );
    assert_eq!(whole.triangles.len(), geometry.triangles.len());
    drop(whole);
    // Its simplified copy for drawing it from afar (the viewport
    // overhaul, milestone 4): made on another thread once the shape has
    // stayed still, from the shape as the stroke left it, then handed to
    // the renderer, which reads each of its vertices from the full
    // shape's on the window's thread.
    let shown = std::sync::Arc::new(shown);
    let job = geometry
        .simplifying(&shown)
        .expect("heavy enough for a copy");
    let start = Instant::now();
    let copy = job.run().expect("a copy worth having");
    ok &= row(
        "Make its simplified copy for afar (background)",
        start.elapsed(),
        Some(1000),
    );
    let start = Instant::now();
    let read = copy.vertices(&geometry).expect("its own geometry");
    ok &= row(
        "Read the copy's vertices to upload it (window's thread)",
        start.elapsed(),
        Some(10),
    );
    assert_eq!(read.0.len(), copy.vertex_count());
    println!(
        "The copy has {} of its {} triangles ({:.1}%) and {} vertices: {:.1} MB more \
         on the graphics card (at most 35 MB); it is drawn where its edges are under {} pixels apart",
        copy.triangle_count(),
        copy.full_triangles,
        copy.triangle_count() as f64 * 100.0 / copy.full_triangles as f64,
        copy.vertex_count(),
        megabytes(copy.gpu_bytes()),
        crate::SIMPLIFIED_BELOW,
    );
    ok &= megabytes(copy.gpu_bytes()) <= 35.0;
    assert!(ok, "a step missed its target (marked SLOW above)");
}
