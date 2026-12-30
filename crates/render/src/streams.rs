//! A mesh's vertices as two streams (the viewport overhaul,
//! [decision 0316](../../../docs/decisions/0316-viewport-overhaul-plan.md)).
//!
//! What moves with the points, a vertex's place and shading direction, is
//! the *hot* stream ([`HotVertex`], 24 bytes); what stays while they move,
//! its material, UV and colour, is the *cold* one ([`ColdVertex`], 16
//! bytes). The two are separate buffers on the GPU, read side by side, so
//! a sculpting dab uploads 24 bytes a vertex and a mask change 16, never
//! all 40. The edges' strips read places from the hot stream alone
//! (decision 0221).

use bytemuck::{Pod, Zeroable};
use std::ops::Range;

/// The part of a vertex that changes when points move, in the mesh's own
/// space.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct HotVertex {
    /// Position in centimetres.
    pub position: [f32; 3],
    /// The shading direction; unit length.
    pub normal: [f32; 3],
}

/// The part of a vertex that stays while points move.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct ColdVertex {
    /// The material slot of the polygons it belongs to: its colour comes
    /// from the object's palette ([`crate::MeshDraw::palette`]). Above
    /// its 6 bits is how its polygon lies (`layers`): its layer and its
    /// true facing, 0 for nearly all; [`Self::slot`] is the slot alone.
    pub material: u32,
    /// Its UV (decision 0102): vertices split where the UVs do.
    pub uv: [f32; 2],
    /// Its vertex colour (decision 0205), sRGB bytes with alpha: white
    /// where never painted. Vertices split where the colours do. The
    /// alpha holds a sculpting mask while one is shown (decision 0310).
    pub colour: [u8; 4],
}

impl HotVertex {
    /// How the surfaces' shaders read the stream: place and shading
    /// direction.
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<HotVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3],
    };

    /// The places alone, for the one-pixel edges.
    pub(crate) const PLACE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<HotVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
    };

    /// The same stream read once per drawn point (each a small square).
    pub(crate) const POINT_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<HotVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &wgpu::vertex_attr_array![0 => Float32x3],
    };
}

impl ColdVertex {
    /// How many bits of `material` hold the slot; those above, how its
    /// polygon lies.
    pub(crate) const SLOT_BITS: u32 = 6;

    /// Its material slot alone.
    pub fn slot(&self) -> u32 {
        self.material & ((1 << Self::SLOT_BITS) - 1)
    }

    /// How the shaders read the stream, beside [`HotVertex::LAYOUT`].
    pub(crate) const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ColdVertex>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![2 => Uint32, 3 => Float32x2, 4 => Unorm8x4],
    };
}

/// The vertices of a mesh that changed, as ranges of each stream to
/// upload ([`crate::ViewportRenderer::update_mesh`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VertexUpdate {
    /// Ranges of the hot stream: places and shading directions.
    pub hot: Vec<Range<usize>>,
    /// Ranges of the cold stream: materials, UVs and colours.
    pub cold: Vec<Range<usize>>,
}

impl VertexUpdate {
    /// How many vertices of the hot stream are uploaded.
    pub fn hot_vertices(&self) -> usize {
        self.hot.iter().map(ExactSizeIterator::len).sum()
    }

    /// How many vertices of the cold stream are uploaded.
    pub fn cold_vertices(&self) -> usize {
        self.cold.iter().map(ExactSizeIterator::len).sum()
    }

    /// The bytes uploaded.
    pub fn bytes(&self) -> u64 {
        (self.hot_vertices() * std::mem::size_of::<HotVertex>()
            + self.cold_vertices() * std::mem::size_of::<ColdVertex>()) as u64
    }

    /// Whether nothing changed.
    pub fn is_empty(&self) -> bool {
        self.hot.is_empty() && self.cold.is_empty()
    }
}

/// What one more range costs to upload, in bytes copied: two ranges with
/// a smaller gap than this between them are uploaded as one, unchanged
/// vertices and all. Measured (the viewport overhaul's plan, milestone
/// 2): a range costs about as much as copying this many bytes.
pub(crate) const RANGE_COST_BYTES: usize = 4096;

/// The vertices that changed, marked in a list of bits and read back in
/// order as ranges: quicker than sorting the hundreds of thousands a
/// sculpting dab touches (decision 0313). The chunks a dab reached are
/// marked the same way.
#[derive(Debug)]
pub(crate) struct Marks {
    words: Vec<u64>,
    count: usize,
}

impl Marks {
    /// No vertex of `count` marked.
    pub(crate) fn new(count: usize) -> Self {
        Self {
            words: vec![0; count.div_ceil(64)],
            count,
        }
    }

    /// Marks vertex `i` (one past the end is passed over); says whether
    /// it wasn't marked before.
    pub(crate) fn set(&mut self, i: usize) -> bool {
        if i < self.count
            && let Some(word) = self.words.get_mut(i / 64)
        {
            let new = *word & (1 << (i % 64)) == 0;
            *word |= 1 << (i % 64);
            return new;
        }
        false
    }

    /// Whether vertex `i` is marked.
    pub(crate) fn is_set(&self, i: usize) -> bool {
        self.words
            .get(i / 64)
            .is_some_and(|word| word & (1 << (i % 64)) != 0)
    }

    /// Calls `each` with every marked number, in order.
    #[cfg(test)]
    pub(crate) fn each(&self, mut each: impl FnMut(usize)) {
        for (w, word) in self.words.iter().enumerate() {
            let mut word = *word;
            while word != 0 {
                each(w * 64 + word.trailing_zeros() as usize);
                word &= word - 1;
            }
        }
    }

    /// The marked vertices as ranges of a stream of `stride` bytes a
    /// vertex, joined where the gap between two costs less to upload than
    /// another range would ([`RANGE_COST_BYTES`]).
    pub(crate) fn ranges(&self, stride: usize) -> Vec<Range<usize>> {
        let gap = RANGE_COST_BYTES / stride.max(1);
        let mut out: Vec<Range<usize>> = Vec::new();
        for (w, word) in self.words.iter().enumerate() {
            let mut word = *word;
            while word != 0 {
                let i = w * 64 + word.trailing_zeros() as usize;
                word &= word - 1;
                match out.last_mut() {
                    Some(last) if i <= last.end + gap => last.end = i + 1,
                    _ => out.push(i..i + 1),
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_streams_are_six_and_four_numbers_a_vertex() {
        // `VERTEX_FLOATS` in viewport.wgsl (decision 0221): the edges'
        // strips read the hot stream as storage, a place first.
        assert_eq!(std::mem::size_of::<HotVertex>(), 6 * 4);
        assert_eq!(std::mem::offset_of!(HotVertex, position), 0);
        assert_eq!(std::mem::size_of::<ColdVertex>(), 4 * 4);
        // Together they are what one vertex record was: no more GPU
        // memory than before.
        assert_eq!(
            std::mem::size_of::<HotVertex>() + std::mem::size_of::<ColdVertex>(),
            40
        );
    }

    #[test]
    fn the_shader_reads_the_hot_stream_at_its_size() {
        let source = crate::SHADER_SOURCE;
        let floats = std::mem::size_of::<HotVertex>() / 4;
        assert!(
            source.contains(&format!("const VERTEX_FLOATS: u32 = {floats}u;")),
            "viewport.wgsl's VERTEX_FLOATS must be {floats}"
        );
    }

    fn marks(of: &[usize], count: usize) -> Marks {
        let mut marks = Marks::new(count);
        for i in of {
            marks.set(*i);
        }
        marks
    }

    #[test]
    fn ranges_join_where_a_gap_costs_less_than_another_upload() {
        let hot = std::mem::size_of::<HotVertex>();
        let gap = RANGE_COST_BYTES / hot;
        // Marked out of order and twice: each once, in order.
        // As many unchanged vertices between two runs as a range costs:
        // one range. One more: two.
        let near = marks(&[5, 3, 4, 3, 6 + gap], 1000);
        assert_eq!(near.ranges(hot), vec![3..7 + gap]);
        let far = marks(&[3, 4, 5, 7 + gap], 1000);
        assert_eq!(far.ranges(hot), vec![3..6, 7 + gap..8 + gap]);
        // The cold stream's vertices are smaller, so a wider gap is
        // cheaper than another range there.
        let cold = std::mem::size_of::<ColdVertex>();
        assert_eq!(far.ranges(cold), vec![3..8 + gap]);
        assert!(RANGE_COST_BYTES / cold > gap);
        // Nothing marked, a mark past the end, the first and last vertex.
        assert!(marks(&[], 100).ranges(hot).is_empty());
        assert!(marks(&[100, 5000], 100).ranges(hot).is_empty());
        assert_eq!(marks(&[0, 999], 1000).ranges(hot), vec![0..1, 999..1000]);
        assert!(Marks::new(0).ranges(hot).is_empty());
    }

    #[test]
    fn marks_are_read_back_in_order_each_once() {
        let mut some = marks(&[70, 3, 64, 3, 199, 200], 200);
        let mut read = Vec::new();
        some.each(|i| read.push(i));
        assert_eq!(read, [3, 64, 70, 199], "200 is past the end");
        assert!(some.is_set(64) && !some.is_set(65) && !some.is_set(200));
        assert!(!some.is_set(5000));
        // Marking says whether it is new.
        assert!(some.set(65));
        assert!(!some.set(65));
        assert!(!some.set(200), "past the end: nothing marked");
        assert!(some.is_set(65));
    }

    #[test]
    fn an_update_counts_its_vertices_and_bytes() {
        let update = VertexUpdate {
            hot: vec![0..10, 20..25],
            cold: vec![3..4, 8..10],
        };
        assert_eq!(update.hot_vertices(), 15);
        assert_eq!(update.cold_vertices(), 3);
        assert_eq!(update.bytes(), 15 * 24 + 3 * 16);
        assert!(!update.is_empty());
        assert!(VertexUpdate::default().is_empty());
    }
}
