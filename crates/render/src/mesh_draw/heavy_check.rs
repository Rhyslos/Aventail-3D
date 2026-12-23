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
    let (front, middle) = (Vec3::new(0.0, -100.0, 100.0), Vec3::new(0.0, 0.0, 100.0));
    let dab: Vec<(VertexId, Vec3)> = mesh
        .vertices()
        .filter(|(_, p)| p.distance(front) < 52.0)
        .map(|(v, p)| {
            let out = (p - middle).normalize_or_zero();
            (v, p + out * (1.0 - p.distance(front) / 52.0))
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
    let start = Instant::now();
    let found = dabbed.moved_since(&after).expect("same faces");
    let finding = start.elapsed();
    let big = geometry.moved(&dabbed, &found);
    let dab_took = start.elapsed();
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
    row(
        "  the stroke's next dabs, on average",
        later / LATER_DABS,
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
    assert!(ok, "a step missed its target (marked SLOW above)");
}
