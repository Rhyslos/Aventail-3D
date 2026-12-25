//! Putting vertices on the graphics card without ever asking it for more
//! than it can hold.
//!
//! wgpu treats a buffer over the card's limit, or one that memory ran out
//! for, as a mistake that ends the program, and a big shape must never do
//! that (the review of December 2026). So every buffer whose size depends
//! on the scene is made here: [`fits`] is asked first, and [`buffer`]
//! answers `None` when it can't be had, also when the memory ran out or the
//! device is lost. A list that can be drawn a part at a time is cut into
//! [`Pieces`], each within the limit.

use std::ops::Range;
use std::task::{Context, Poll, Waker};

/// The most bytes one piece of a list takes, whatever the card allows:
/// one very big buffer is harder to find room for than a few big ones.
const PIECE_BYTES: u64 = 256 << 20;

/// Whether `device` allows a buffer of `bytes`.
pub(crate) fn fits(device: &wgpu::Device, bytes: u64) -> bool {
    bytes <= device.limits().max_buffer_size
}

/// A buffer holding `contents`, or `None` when the card can't have it: it
/// is over the limit, there is no memory left for it, or the device is
/// lost. Also `None` for no contents, or contents whose length isn't a
/// multiple of four bytes (no list here has one).
pub(crate) fn buffer(
    device: &wgpu::Device,
    label: &str,
    contents: &[u8],
    usage: wgpu::BufferUsages,
) -> Option<wgpu::Buffer> {
    let size = contents.len() as u64;
    if contents.is_empty() || !size.is_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT) {
        return None;
    }
    if !fits(device, size) {
        return None;
    }
    let made = quietly(device, || {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage,
            mapped_at_creation: true,
        })
    })?;
    // On a lost device a buffer is made, but can't be written.
    let mut mapped = made.get_mapped_range_mut(..).ok()?;
    mapped.slice(..).copy_from_slice(contents);
    drop(mapped);
    made.unmap();
    Some(made)
}

/// What `make` makes, or `None` if the card had no memory left for it.
/// Without this, wgpu hands running out of memory to its error handler,
/// whose standard answer is to end the program.
pub(crate) fn quietly<T>(device: &wgpu::Device, make: impl FnOnce() -> T) -> Option<T> {
    let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let made = make();
    let answer = std::pin::pin!(scope.pop());
    // Outside a browser the answer is there at once.
    match answer.poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(None) => Some(made),
        Poll::Ready(Some(_)) | Poll::Pending => None,
    }
}

/// How `count` items of `stride` bytes are cut into pieces of at most
/// `limit` bytes, never inside a group of `group` items (a triangle's
/// three corners). Empty when not even one group fits.
fn cut(count: usize, stride: usize, group: usize, limit: u64) -> Vec<Range<usize>> {
    let group = group.max(1);
    let group_bytes = (stride.max(1) * group) as u64;
    let groups = usize::try_from(limit / group_bytes).unwrap_or(usize::MAX);
    let Some(piece) = groups.checked_mul(group).filter(|p| *p > 0) else {
        return Vec::new();
    };
    (0..count)
        .step_by(piece)
        .map(|start| start..(start + piece).min(count))
        .collect()
}

/// Vertices on the graphics card, with how many there are.
#[derive(Debug)]
pub(crate) struct GpuBuffer {
    pub(crate) buffer: wgpu::Buffer,
    pub(crate) count: u32,
}

/// A list on the graphics card in as many buffers as it takes, drawn one
/// after the other.
#[derive(Debug, Default)]
pub(crate) struct Pieces {
    pub(crate) list: Vec<GpuBuffer>,
    /// Whether some of it isn't there: the card had no room for it.
    pub(crate) cut_short: bool,
}

impl Pieces {
    /// `data` on the graphics card, cut only between groups of `group`.
    /// Where memory runs out the rest is left out, and
    /// [`Self::cut_short`] says so.
    pub(crate) fn new<T: bytemuck::Pod>(
        device: &wgpu::Device,
        label: &str,
        data: &[T],
        group: usize,
    ) -> Self {
        let limit = device.limits().max_buffer_size.min(PIECE_BYTES);
        let mut out = Self::default();
        let mut reached = 0;
        for range in cut(data.len(), std::mem::size_of::<T>(), group, limit) {
            let bytes = bytemuck::cast_slice(&data[range.clone()]);
            let Some(buffer) = buffer(device, label, bytes, wgpu::BufferUsages::VERTEX) else {
                break;
            };
            reached = range.end;
            out.list.push(GpuBuffer {
                buffer,
                count: u32::try_from(range.len()).unwrap_or(u32::MAX),
            });
        }
        out.cut_short = reached < data.len();
        out
    }

    /// Whether there is nothing to draw.
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The bytes it takes on the graphics card.
    pub(crate) fn bytes(&self) -> u64 {
        self.list.iter().map(|piece| piece.buffer.size()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_is_cut_between_groups_and_nothing_is_lost() {
        // 28 bytes a corner, three corners a triangle: 84 bytes, so eleven
        // triangles in 1 000 bytes.
        let pieces = cut(100 * 3, 28, 3, 1_000);
        assert_eq!(pieces[0], 0..33);
        assert_eq!(pieces.last(), Some(&(297..300)));
        let mut next = 0;
        for piece in &pieces {
            assert_eq!(piece.start, next);
            assert_eq!(piece.start % 3, 0);
            assert!(piece.len() * 28 <= 1_000);
            next = piece.end;
        }
        assert_eq!(next, 300);
    }

    #[test]
    fn a_list_that_fits_is_one_piece_and_edges_are_exact() {
        assert_eq!(cut(10, 4, 1, 40), vec![0..10]);
        assert_eq!(cut(10, 4, 1, 39), vec![0..9, 9..10]);
        assert_eq!(cut(0, 4, 1, 40), Vec::<Range<usize>>::new());
        // Not even one group fits: nothing, not an endless list.
        assert_eq!(cut(9, 4, 3, 11), Vec::<Range<usize>>::new());
        assert_eq!(cut(5, 4, 1, u64::MAX), vec![0..5]);
    }
}
