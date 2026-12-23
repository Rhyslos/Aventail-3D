//! A mesh's triangles and edges in chunks, each with a box round it (the
//! viewport overhaul, milestone 3,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)).
//!
//! A frame draws only the chunks whose box is in view, and a pick only
//! those the line under the mouse crosses (see `cull`). A light mesh is
//! one chunk: its box is the object's. A mesh of [`Chunking::STANDARD`]'s
//! 200 000 triangles or more has its triangles grouped by place into
//! chunks of about 16 000, each material slot's part on its own, and its
//! edges grouped with them.
//!
//! The boxes follow moved points ([`Chunks::moved`] and
//! [`Chunks::refit`]): a chunk keeps the list of vertices its triangles
//! and edges use, and each vertex knows which chunks use it. As a
//! sculpting dab's vertices are written, each is taken into the new box
//! of its chunks; then only the vertices that stayed, in the chunks the
//! dab reached partly, are read again. The boxes come out exactly as
//! working them out afresh gives.

use crate::streams::{HotVertex, Marks};
use glam::Vec3;
use mesh::Bounds;
use std::ops::Range;

/// How a mesh is cut into chunks. [`Chunking::STANDARD`] is what the app
/// uses; the numbers are here for tests and tuning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chunking {
    /// A mesh of at least this many triangles is drawn in chunks; a
    /// lighter one is a single chunk, its triangles and edges left in the
    /// order they were made.
    pub from_triangles: usize,
    /// How many triangles a chunk holds at most.
    pub chunk_triangles: usize,
}

impl Chunking {
    /// Chunks of at most 16 000 triangles, for meshes of 200 000 or more.
    pub const STANDARD: Self = Self {
        from_triangles: 200_000,
        chunk_triangles: 16_000,
    };

    /// Never in chunks, however heavy.
    pub const WHOLE: Self = Self {
        from_triangles: usize::MAX,
        chunk_triangles: usize::MAX,
    };
}

impl Default for Chunking {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// One chunk of a mesh: a run of its triangles and of its edges, and the
/// box round every vertex they use, in the mesh's own space.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    /// Its part of the triangle list, in vertex numbers (three a
    /// triangle).
    pub triangles: Range<u32>,
    /// Its part of the edge list, in vertex numbers (two an edge).
    pub edges: Range<u32>,
    /// The box round its vertices. `None` when one of them isn't a real
    /// position: such a chunk is never left out.
    pub bounds: Option<Bounds>,
}

/// No chunk, in the tables below.
const NONE: u32 = u32::MAX;
/// Set on a vertex's entry when more than one chunk uses it: the rest of
/// the entry is then where its chunks are listed.
const SHARED: u32 = 1 << 31;
/// From this many triangles, a split's two halves are sorted on a thread
/// each.
const SPLIT_PER_THREAD: usize = 100_000;

/// Which vertices each chunk uses, and which chunks use each vertex.
#[derive(Debug, Clone, Default)]
struct Table {
    /// Where each chunk's vertices start in `vertices` (one more entry
    /// than there are chunks).
    starts: Vec<u32>,
    /// The vertices of each chunk's triangles and edges, each once.
    vertices: Vec<u32>,
    /// The chunk using each vertex, or [`SHARED`] with where its chunks
    /// are in `shared`.
    vertex_chunk: Vec<u32>,
    /// For each vertex several chunks use: how many, then which.
    shared: Vec<u32>,
}

impl Table {
    fn vertices_of(&self, chunk: usize) -> &[u32] {
        let range = self
            .starts
            .get(chunk)
            .zip(self.starts.get(chunk + 1))
            .map(|(a, b)| *a as usize..*b as usize);
        range.and_then(|r| self.vertices.get(r)).unwrap_or_default()
    }

    /// Calls `each` with every chunk using `vertex`.
    fn chunks_of(&self, vertex: u32, mut each: impl FnMut(u32)) {
        let Some(&entry) = self.vertex_chunk.get(vertex as usize) else {
            return;
        };
        if entry == NONE {
            return;
        }
        if entry & SHARED == 0 {
            return each(entry);
        }
        let at = (entry & !SHARED) as usize;
        let count = self.shared.get(at).copied().unwrap_or(0) as usize;
        for chunk in self.shared.get(at + 1..at + 1 + count).unwrap_or_default() {
            each(*chunk);
        }
    }
}

/// A mesh's chunks, in the order their triangles are drawn.
#[derive(Debug, Clone, Default)]
pub struct Chunks {
    list: Vec<Chunk>,
    /// The box round every vertex of the mesh; `None` without vertices or
    /// when one isn't a real position.
    bounds: Option<Bounds>,
    /// `None` for a mesh in one chunk, which uses every vertex.
    table: Option<Table>,
}

/// From this many chunks a core, a dab's chunks are fitted again on
/// several.
const REFIT_PER_THREAD: usize = 8;

/// A chunk's new box while points move: the box round the moved
/// vertices taken in so far.
#[derive(Debug, Clone, Copy)]
struct Fitting {
    min: [f32; 3],
    max: [f32; 3],
    /// The largest of the numbers' bits without their signs: past
    /// infinity's for a number that isn't real.
    largest: u32,
    /// How many vertices were taken in.
    count: u32,
}

impl Default for Fitting {
    fn default() -> Self {
        Self {
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            largest: 0,
            count: 0,
        }
    }
}

impl Fitting {
    /// Takes a vertex at `place` in. Written out number by number: a
    /// sculpting dab takes in hundreds of thousands, every frame.
    fn take(&mut self, place: [f32; 3]) {
        for (axis, x) in place.into_iter().enumerate() {
            if x < self.min[axis] {
                self.min[axis] = x;
            }
            if x > self.max[axis] {
                self.max[axis] = x;
            }
            self.largest = self.largest.max(x.to_bits() & 0x7fff_ffff);
        }
        self.count += 1;
    }

    /// The box: `None` with nothing taken in, or a place that isn't real.
    fn bounds(&self) -> Option<Bounds> {
        (self.count > 0 && self.largest < f32::INFINITY.to_bits()).then_some(Bounds {
            min: self.min.into(),
            max: self.max.into(),
        })
    }
}

/// The new boxes of a mesh's chunks while its points move
/// ([`Chunks::moved`], then [`Chunks::refit`]).
#[derive(Debug)]
pub(crate) struct Refit {
    boxes: Vec<Fitting>,
}

/// The box round `points`; `None` without any, or when one isn't a real
/// position.
fn box_round(points: impl Iterator<Item = [f32; 3]>) -> Option<Bounds> {
    let mut fitting = Fitting::default();
    for point in points {
        fitting.take(point);
    }
    fitting.bounds()
}

/// A triangle while the chunks are made: where its middle is, and its
/// number in the list.
#[derive(Debug, Clone, Copy)]
struct Placed {
    at: [f32; 3],
    triangle: u32,
}

/// Puts `items` in the order of `chunks` chunks grouped by place: split
/// in two across the direction they spread furthest in, each half split
/// again, until every part is one chunk, whose triangles then keep the
/// order they had. Triangles in the same place keep their order too
/// (what is drawn first stays first). The same on any number of cores.
fn split(items: &mut [Placed], chunks: usize, threads: usize) {
    split_from(items, chunks, threads, SPLIT_PER_THREAD);
}

/// [`split`], its halves on a thread each from `per_thread` triangles a
/// thread.
fn split_from(items: &mut [Placed], chunks: usize, threads: usize, per_thread: usize) {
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
fn split_sizes(count: usize, chunks: usize, out: &mut Vec<usize>) {
    if chunks <= 1 || count <= 1 {
        out.push(count);
        return;
    }
    let mid = left_share(count, chunks);
    split_sizes(mid, chunks / 2, out);
    split_sizes(count - mid, chunks - chunks / 2, out);
}

impl Chunks {
    /// The chunks of a mesh with vertices `hot`, `triangles` (grouped by
    /// material slot as `slot_ranges` says) and `edges`. A mesh heavy
    /// enough for `chunking` has its triangles put in chunk order inside
    /// each slot's part, and its edges grouped by chunk; a lighter one
    /// keeps both lists as they are.
    pub(crate) fn build(
        hot: &[HotVertex],
        triangles: &mut Vec<u32>,
        slot_ranges: &[(u32, Range<u32>)],
        edges: &mut Vec<u32>,
        chunking: Chunking,
    ) -> Self {
        let count = triangles.len() / 3;
        if count < chunking.from_triangles.max(1) {
            return Self::whole(hot, triangles.len(), edges.len());
        }
        let mut list = chunk_triangles(hot, triangles, slot_ranges, chunking);
        let table = group_edges(hot.len(), triangles, edges, &mut list);
        for (c, chunk) in list.iter_mut().enumerate() {
            chunk.bounds = box_of(hot, table.vertices_of(c));
        }
        let mut chunks = Self {
            list,
            bounds: None,
            table: Some(table),
        };
        chunks.bounds = chunks.box_of_all();
        chunks
    }

    /// One chunk holding everything: a light mesh.
    fn whole(hot: &[HotVertex], triangles: usize, edges: usize) -> Self {
        if hot.is_empty() {
            return Self::default();
        }
        let bounds = box_round(hot.iter().map(|v| v.position));
        Self {
            list: vec![Chunk {
                triangles: 0..u32::try_from(triangles).unwrap_or(u32::MAX),
                edges: 0..u32::try_from(edges).unwrap_or(u32::MAX),
                bounds,
            }],
            bounds,
            table: None,
        }
    }

    /// The chunks, in the order their triangles are drawn.
    pub fn list(&self) -> &[Chunk] {
        &self.list
    }

    /// The box round every vertex of the mesh, in its own space: `None`
    /// without vertices, or when one isn't a real position.
    pub fn bounds(&self) -> Option<Bounds> {
        self.bounds
    }

    /// Whether the mesh is cut into chunks by place (a heavy one), not
    /// kept whole.
    pub fn by_place(&self) -> bool {
        self.table.is_some()
    }

    /// The box round every chunk: the mesh's.
    fn box_of_all(&self) -> Option<Bounds> {
        let mut all: Option<Bounds> = None;
        for (c, chunk) in self.list.iter().enumerate() {
            // A chunk without vertices has no box and nothing to draw.
            let empty = self
                .table
                .as_ref()
                .is_some_and(|t| t.vertices_of(c).is_empty());
            if empty {
                continue;
            }
            let bounds = chunk.bounds?;
            all = Some(all.map_or(bounds, |a| a.union(bounds)));
        }
        all
    }

    /// A box a chunk for [`Self::moved`] to gather moved vertices in.
    pub(crate) fn refitting(&self) -> Refit {
        Refit {
            boxes: vec![Fitting::default(); self.list.len()],
        }
    }

    /// Takes `vertex`, moved to `place`, into the new boxes of the chunks
    /// using it. Call it once for each moved vertex, while its new place
    /// is at hand.
    pub(crate) fn moved(&self, refit: &mut Refit, vertex: u32, place: [f32; 3]) {
        match &self.table {
            Some(table) => table.chunks_of(vertex, |chunk| {
                if let Some(fitting) = refit.boxes.get_mut(chunk as usize) {
                    fitting.take(place);
                }
            }),
            None => {
                if let Some(fitting) = refit.boxes.first_mut() {
                    fitting.take(place);
                }
            }
        }
    }

    /// Fits the boxes of the chunks with moved vertices again, and the
    /// mesh's from them: exactly what building them afresh gives. `hot`
    /// holds every vertex's place now and `moved` marks those given to
    /// [`Self::moved`]. A chunk whose vertices all moved has its new box
    /// already; in the others only the vertices that stayed are read, a
    /// share of the chunks on every core.
    pub(crate) fn refit(&mut self, hot: &[HotVertex], moved: &Marks, refit: Refit) {
        let table = self.table.as_ref();
        // The chunks to fit again, with how many vertices each uses.
        let reached: Vec<(usize, Fitting, usize)> = refit
            .boxes
            .into_iter()
            .enumerate()
            .filter(|(_, fitting)| fitting.count > 0)
            .map(|(c, fitting)| {
                let uses = table.map_or(hot.len(), |t| t.vertices_of(c).len());
                (c, fitting, uses)
            })
            .collect();
        if reached.is_empty() {
            return;
        }
        // The vertices that stayed, in the chunks not wholly moved.
        let stayed = |c: usize, fitting: &mut Fitting| match table {
            Some(table) => {
                for v in table.vertices_of(c) {
                    if !moved.is_set(*v as usize) {
                        fitting.take(hot.get(*v as usize).map_or([f32::NAN; 3], |h| h.position));
                    }
                }
            }
            None => {
                for (v, vertex) in hot.iter().enumerate() {
                    if !moved.is_set(v) {
                        fitting.take(vertex.position);
                    }
                }
            }
        };
        let fitted: Vec<(usize, Option<Bounds>)> =
            mesh::parallel::in_parallel_from(reached.len(), REFIT_PER_THREAD, |range| {
                reached[range]
                    .iter()
                    .map(|(c, fitting, uses)| {
                        let mut fitting = *fitting;
                        if (fitting.count as usize) < *uses {
                            stayed(*c, &mut fitting);
                        }
                        (*c, fitting.bounds())
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect();
        for (c, bounds) in fitted {
            if let Some(chunk) = self.list.get_mut(c) {
                chunk.bounds = bounds;
            }
        }
        self.bounds = match table {
            Some(_) => self.box_of_all(),
            None => self.list.first().and_then(|chunk| chunk.bounds),
        };
    }

    /// Every chunk's box and the mesh's, worked out from `hot` alone: what
    /// [`Self::refit`] must have kept them at. For tests.
    #[cfg(test)]
    pub(crate) fn boxes_afresh(&self, hot: &[HotVertex]) -> (Vec<Option<Bounds>>, Option<Bounds>) {
        let whole = box_round(hot.iter().map(|v| v.position));
        let boxes = match &self.table {
            Some(table) => (0..self.list.len())
                .map(|c| box_of(hot, table.vertices_of(c)))
                .collect(),
            None => self.list.iter().map(|_| whole).collect(),
        };
        (boxes, whole)
    }

    /// Calls `each` with every chunk using `vertex`.
    #[cfg(test)]
    pub(crate) fn each_chunk_of(&self, vertex: u32, mut each: impl FnMut(usize)) {
        match &self.table {
            Some(table) => table.chunks_of(vertex, |chunk| each(chunk as usize)),
            None => each(0),
        }
    }

    /// The bytes the chunks take in the computer's memory.
    pub fn memory_bytes(&self) -> u64 {
        let table = self.table.as_ref().map_or(0, |t| {
            (t.starts.len() + t.vertices.len() + t.vertex_chunk.len() + t.shared.len()) * 4
        });
        (self.list.len() * std::mem::size_of::<Chunk>() + table) as u64
    }
}

/// The box round the `vertices` of `hot`: `None` without any, or when
/// one isn't there or isn't a real position.
fn box_of(hot: &[HotVertex], vertices: &[u32]) -> Option<Bounds> {
    box_round(
        vertices
            .iter()
            .map(|v| hot.get(*v as usize).map_or([f32::NAN; 3], |h| h.position)),
    )
}

/// Puts `triangles` in chunk order inside each slot's part and gives the
/// chunks (their edges and boxes still to come).
fn chunk_triangles(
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
fn group_edges(
    vertex_count: usize,
    triangles: &[u32],
    edges: &mut Vec<u32>,
    list: &mut Vec<Chunk>,
) -> Table {
    // The first chunk whose triangles use each vertex.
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
    // The last chunk has no triangles: what no other chunk uses.
    let rest = list.len();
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
    let end = list.last().map_or(0, |c| c.triangles.end);
    list.push(Chunk {
        triangles: end..end,
        edges: 0..0,
        bounds: None,
    });
    for (c, chunk) in list.iter_mut().enumerate() {
        chunk.edges = starts[c]..starts[c + 1];
    }
    // Each chunk's vertices, once each: its triangles', then its edges'
    // ends, and for the last chunk every vertex nothing else uses.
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
        if c == rest {
            for (v, used) in uses.iter_mut().enumerate() {
                if *used == 0 {
                    *used = 1;
                    table.vertices.push(v as u32);
                }
            }
        }
    }
    table.starts.push(table.vertices.len() as u32);
    // Nothing left over: no last chunk.
    if table.vertices_of(rest).is_empty() {
        list.pop();
        table.starts.pop();
    }
    // Which chunks use each vertex: the one, or a list for those on the
    // border between chunks.
    table.vertex_chunk = vec![NONE; vertex_count];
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
    for c in 0..list.len() {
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
    table
}

#[cfg(test)]
mod tests;
