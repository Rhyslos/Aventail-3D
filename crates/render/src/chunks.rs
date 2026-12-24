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
//! and edges use, each vertex knows which chunks use it, and each box
//! knows which vertex is furthest out on each of its sides. For each
//! moved vertex, its new place is taken into a box for each of its
//! chunks (a sculpting dab's on every core, as their shading is worked
//! out). A side of a chunk's old box whose holder stayed still stands,
//! and a side the moved vertices now reach or pass is theirs, so most new
//! boxes are told exactly without reading anything else.
//!
//! Where a side's holder moved inwards, the side may have drawn in, and
//! only the chunk's vertices that stayed can tell. A small move reads
//! them at once. A sculpting dab has no time to (reading them costs a
//! millisecond or two of its fifteen): the box is left as it was on that
//! side, a little too big and never too small, and the chunk is noted as
//! *loose* until [`Chunks::settle`] fits it again, which the app does
//! once the shape is next shown unchanged.

use crate::streams::HotVertex;
use cut::{chunk_triangles, group_edges};
use fit::Fitting;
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
    /// For each chunk, the vertex furthest out on each side of its box:
    /// while that one stays where it is, so does the side.
    holders: Vec<[u32; 6]>,
    /// The chunks whose box may be bigger than it need be since a big
    /// move, until [`Self::settle`] fits them again.
    loose: Vec<bool>,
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
        let mut holders = Vec::with_capacity(list.len());
        for (c, chunk) in list.iter_mut().enumerate() {
            let fitting = Fitting::of(hot, table.vertices_of(c).iter().copied());
            chunk.bounds = fitting.bounds();
            holders.push(fitting.holders);
        }
        let mut chunks = Self {
            list,
            bounds: None,
            table: Some(table),
            loose: vec![false; holders.len()],
            holders,
        };
        chunks.bounds = chunks.box_of_all();
        chunks
    }

    /// One chunk holding everything: a light mesh.
    fn whole(hot: &[HotVertex], triangles: usize, edges: usize) -> Self {
        if hot.is_empty() {
            return Self::default();
        }
        let fitting = Fitting::of(hot, 0..hot.len() as u32);
        let bounds = fitting.bounds();
        Self {
            list: vec![Chunk {
                triangles: 0..u32::try_from(triangles).unwrap_or(u32::MAX),
                edges: 0..u32::try_from(edges).unwrap_or(u32::MAX),
                bounds,
            }],
            bounds,
            table: None,
            holders: vec![fitting.holders],
            loose: vec![false],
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

    /// The bytes the chunks take in the computer's memory.
    pub fn memory_bytes(&self) -> u64 {
        let table = self.table.as_ref().map_or(0, |t| {
            (t.starts.len() + t.vertices.len() + t.vertex_chunk.len() + t.shared.len()) * 4
        });
        (self.list.len() * std::mem::size_of::<Chunk>() + self.holders.len() * 24 + table) as u64
    }
}

mod cut;
mod fit;

pub(crate) use fit::Refit;

#[cfg(test)]
mod tests;
