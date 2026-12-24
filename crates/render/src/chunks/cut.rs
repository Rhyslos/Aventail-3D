//! Cutting a heavy mesh into chunks: its triangles grouped by place, its
//! edges grouped with them, and the table of which vertices each chunk
//! uses.

use super::{Chunk, Chunking, NONE, SHARED, Table};
use crate::streams::HotVertex;
use glam::Vec3;
use std::ops::Range;

/// From this many triangles, a split's two halves are sorted on a thread
/// each.
const SPLIT_PER_THREAD: usize = 100_000;

/// A triangle while the chunks are made: where its middle is, and its
/// number in the list.
#[derive(Debug, Clone, Copy)]
pub(super) struct Placed {
    pub(super) at: [f32; 3],
    pub(super) triangle: u32,
}

/// Puts `items` in the order of `chunks` chunks grouped by place: split
/// in two across the direction they spread furthest in, each half split
/// again, until every part is one chunk, whose triangles then keep the
/// order they had. Triangles in the same place keep their order too
/// (what is drawn first stays first). The same on any number of cores.
pub(super) fn split(items: &mut [Placed], chunks: usize, threads: usize) {
    split_from(items, chunks, threads, SPLIT_PER_THREAD);
}

/// [`split`], its halves on a thread each from `per_thread` triangles a
/// thread.
pub(super) fn split_from(items: &mut [Placed], chunks: usize, threads: usize, per_thread: usize) {
    if chunks <= 1 || items.len() <= 1 {
        items.sort_unstable_by_key(|p| p.triangle);
        return;
    }
    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for item in items.iter() {
        min = min.min(Vec3::from(item.at));
        max = max.max(Vec3::from(item.at));
    }
    let spread = (max - min).to_array();
    let axis = (0..3).fold(0, |widest, axis| {
        if spread[axis] > spread[widest] {
            axis
        } else {
            widest
        }
    });
    let mid = left_share(items.len(), chunks);
    if mid > 0 && mid < items.len() {
        items.select_nth_unstable_by(mid, |a, b| {
            a.at[axis]
                .total_cmp(&b.at[axis])
                .then(a.triangle.cmp(&b.triangle))
        });
    }
    let count = items.len();
    let (left, right) = items.split_at_mut(mid);
    let (left_chunks, right_chunks) = (chunks / 2, chunks - chunks / 2);
    if threads > 1 && count >= 2 * per_thread {
        std::thread::scope(|scope| {
            scope.spawn(|| split_from(left, left_chunks, threads / 2, per_thread));
            split_from(right, right_chunks, threads - threads / 2, per_thread);
        });
    } else {
        split_from(left, left_chunks, 1, per_thread);
        split_from(right, right_chunks, 1, per_thread);
    }
}

/// How many of `count` triangles the first half of `chunks` chunks takes.
fn left_share(count: usize, chunks: usize) -> usize {
    (count as u128 * (chunks / 2) as u128 / chunks.max(1) as u128) as usize
}

/// The sizes of the chunks [`split`] makes of `count` triangles, in order.
pub(super) fn split_sizes(count: usize, chunks: usize, out: &mut Vec<usize>) {
    if chunks <= 1 || count <= 1 {
        out.push(count);
        return;
    }
    let mid = left_share(count, chunks);
    split_sizes(mid, chunks / 2, out);
    split_sizes(count - mid, chunks - chunks / 2, out);
}

/// Puts `triangles` in chunk order inside each slot's part and gives the
/// chunks (their edges and boxes still to come).
pub(super) fn chunk_triangles(
    hot: &[HotVertex],
    triangles: &mut Vec<u32>,
    slot_ranges: &[(u32, Range<u32>)],
    chunking: Chunking,
) -> Vec<Chunk> {
    let count = triangles.len() / 3;
    let place = |v: u32| {
        hot.get(v as usize)
            .map_or(Vec3::ZERO, |h| h.position.into())
    };
    // Each triangle's middle, a share of them on every core.
    let mut placed = vec![
        Placed {
            at: [0.0; 3],
            triangle: 0
        };
        count
    ];
    let list_as_made: &[u32] = triangles;
    mesh::parallel::each_part_mut(&mut placed, SPLIT_PER_THREAD, |first, part| {
        for (i, item) in part.iter_mut().enumerate() {
            let t = first + i;
            let corners = &list_as_made[t * 3..t * 3 + 3];
            let middle = (place(corners[0]) + place(corners[1]) + place(corners[2])) / 3.0;
            *item = Placed {
                at: middle.to_array(),
                triangle: t as u32,
            };
        }
    });
    let per_chunk = chunking.chunk_triangles.max(1);
    let threads = mesh::parallel::cores();
    // Each slot's part on its own, so a painted surface still draws
    // each slot's triangles together (decision 0177). Without slots (a
    // mesh of only edges and points has none) there is one part.
    let whole = [(0, 0..triangles.len() as u32)];
    let parts = if slot_ranges.is_empty() {
        &whole[..]
    } else {
        slot_ranges
    };
    let mut list = Vec::with_capacity(count / per_chunk + parts.len());
    for (_, part) in parts {
        let (first, end) = (part.start as usize / 3, part.end as usize / 3);
        let Some(items) = placed.get_mut(first..end) else {
            continue;
        };
        let chunks = items.len().div_ceil(per_chunk);
        split(items, chunks, threads);
        let mut sizes = Vec::with_capacity(chunks);
        split_sizes(end - first, chunks, &mut sizes);
        let mut start = first;
        for size in sizes.into_iter().filter(|s| *s > 0) {
            list.push(Chunk {
                triangles: (start * 3) as u32..((start + size) * 3) as u32,
                edges: 0..0,
                bounds: None,
            });
            start += size;
        }
    }
    // The triangles in their new order, a share of them on every core.
    let mut new = vec![0u32; count * 3];
    mesh::parallel::each_part_mut(&mut new, 3 * SPLIT_PER_THREAD, |first, part| {
        // A part may start inside a triangle: each number on its own.
        for (i, vertex) in part.iter_mut().enumerate() {
            let at = first + i;
            let from = placed[at / 3].triangle as usize * 3 + at % 3;
            *vertex = list_as_made[from];
        }
    });
    *triangles = new;
    list
}

/// Groups `edges` by chunk (each edge with the first chunk whose
/// triangles use one of its ends, in the order the edges were in; those
/// of no chunk in a last chunk of their own, with every vertex nothing
/// else uses), sets each chunk's part of them in `list`, and gives the
/// table of which vertices each chunk uses.
pub(super) fn group_edges(
    vertex_count: usize,
    triangles: &[u32],
    edges: &mut Vec<u32>,
    list: &mut Vec<Chunk>,
) -> Table {
    let first = first_users(vertex_count, triangles, list);
    // The last chunk has no triangles: what no other chunk uses.
    let rest = list.len();
    let starts = edges_by_chunk(&first, edges, rest);
    let end = list.last().map_or(0, |c| c.triangles.end);
    list.push(Chunk {
        triangles: end..end,
        edges: 0..0,
        bounds: None,
    });
    for (c, chunk) in list.iter_mut().enumerate() {
        chunk.edges = starts[c]..starts[c + 1];
    }
    let (mut table, uses) = vertices_by_chunk(vertex_count, triangles, edges, list);
    // Nothing left over: no last chunk.
    if table.vertices_of(rest).is_empty() {
        list.pop();
        table.starts.pop();
    }
    users_by_vertex(&mut table, &uses, list.len());
    table
}

/// The first chunk whose triangles use each vertex ([`NONE`] for a
/// vertex no triangle uses).
fn first_users(vertex_count: usize, triangles: &[u32], list: &[Chunk]) -> Vec<u32> {
    let mut first = vec![NONE; vertex_count];
    for (c, chunk) in list.iter().enumerate() {
        let range = chunk.triangles.start as usize..chunk.triangles.end as usize;
        for v in triangles.get(range).unwrap_or_default() {
            if let Some(slot) = first.get_mut(*v as usize)
                && *slot == NONE
            {
                *slot = c as u32;
            }
        }
    }
    first
}

/// Puts `edges` in chunk order, each with the chunk `first` gives one
/// of its ends (chunk `rest` for an edge of no chunk), keeping their
/// order inside a chunk; gives where each chunk's edges start, with the
/// end of the last.
fn edges_by_chunk(first: &[u32], edges: &mut Vec<u32>, rest: usize) -> Vec<u32> {
    let chunk_at = |v: u32| first.get(v as usize).copied().unwrap_or(NONE);
    let home = |edge: &[u32]| match (chunk_at(edge[0]), chunk_at(edge[1])) {
        (NONE, NONE) => rest,
        (NONE, c) | (c, _) => c as usize,
    };
    let mut starts = vec![0u32; rest + 2];
    for edge in edges.chunks_exact(2) {
        starts[home(edge) + 1] += 2;
    }
    for c in 0..=rest {
        starts[c + 1] += starts[c];
    }
    let mut grouped = vec![0u32; edges.len() / 2 * 2];
    let mut next = starts.clone();
    for edge in edges.chunks_exact(2) {
        let at = &mut next[home(edge)];
        grouped[*at as usize..*at as usize + 2].copy_from_slice(edge);
        *at += 2;
    }
    *edges = grouped;
    starts
}

/// Each chunk's vertices, once each: its triangles', then its edges'
/// ends, and for the last chunk every vertex nothing else uses. Gives
/// the table with those lists, and how many chunks use each vertex.
fn vertices_by_chunk(
    vertex_count: usize,
    triangles: &[u32],
    edges: &[u32],
    list: &[Chunk],
) -> (Table, Vec<u32>) {
    let mut table = Table {
        starts: Vec::with_capacity(list.len() + 1),
        ..Table::default()
    };
    let mut stamp = vec![NONE; vertex_count];
    let mut uses = vec![0u32; vertex_count];
    for (c, chunk) in list.iter().enumerate() {
        table.starts.push(table.vertices.len() as u32);
        let own = |range: &Range<u32>| range.start as usize..range.end as usize;
        let of_triangles = triangles.get(own(&chunk.triangles)).unwrap_or_default();
        let of_edges = edges.get(own(&chunk.edges)).unwrap_or_default();
        for v in of_triangles.iter().chain(of_edges) {
            if let Some(slot) = stamp.get_mut(*v as usize)
                && *slot != c as u32
            {
                *slot = c as u32;
                uses[*v as usize] += 1;
                table.vertices.push(*v);
            }
        }
        if c + 1 == list.len() {
            for (v, used) in uses.iter_mut().enumerate() {
                if *used == 0 {
                    *used = 1;
                    table.vertices.push(v as u32);
                }
            }
        }
    }
    table.starts.push(table.vertices.len() as u32);
    (table, uses)
}

/// Fills in which chunks use each vertex: the one, or a list for those
/// on the border between chunks. `uses` says how many use each.
fn users_by_vertex(table: &mut Table, uses: &[u32], chunks: usize) {
    table.vertex_chunk = vec![NONE; uses.len()];
    for (v, used) in uses.iter().enumerate() {
        if *used > 1 {
            table.vertex_chunk[v] = SHARED | table.shared.len() as u32;
            // How many are filled in so far, then room for them.
            table.shared.push(0);
            table
                .shared
                .extend(std::iter::repeat_n(NONE, *used as usize));
        }
    }
    for c in 0..chunks {
        let range = table.starts[c] as usize..table.starts[c + 1] as usize;
        for i in range {
            let v = table.vertices[i] as usize;
            let entry = table.vertex_chunk[v];
            if entry != NONE && entry & SHARED != 0 {
                let at = (entry & !SHARED) as usize;
                let filled = table.shared[at] as usize;
                table.shared[at + 1 + filled] = c as u32;
                table.shared[at] += 1;
            } else {
                table.vertex_chunk[v] = c as u32;
            }
        }
    }
}
