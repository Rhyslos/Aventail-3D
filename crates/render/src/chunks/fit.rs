//! Keeping the chunks' boxes right while points move: each moved vertex
//! taken into a box for its chunks, a new box told from that where it
//! can be, and the rest read at once or left loose until settled (see
//! the module above).

use super::{Chunks, NONE};
use crate::streams::{HotVertex, Marks};
use mesh::Bounds;

/// From this many chunks a core, the chunks whose vertices must be read
/// to fit their boxes again are shared between the cores.
const REFIT_PER_THREAD: usize = 6;

/// A box being fitted round vertices taken in one by one, with which
/// vertex is furthest out on each of its six sides.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fitting {
    min: [f32; 3],
    max: [f32; 3],
    /// The vertex at each of `min`'s numbers, then at each of `max`'s.
    pub(super) holders: [u32; 6],
    /// The largest of the numbers' bits without their signs: past
    /// infinity's for a number that isn't real.
    largest: u32,
    /// Whether any vertex was taken in.
    any: bool,
}

impl Default for Fitting {
    fn default() -> Self {
        Self {
            min: [f32::INFINITY; 3],
            max: [f32::NEG_INFINITY; 3],
            holders: [NONE; 6],
            largest: 0,
            any: false,
        }
    }
}

impl Fitting {
    /// Takes `vertex` at `place` in. Written out number by number: a
    /// sculpting dab takes in hundreds of thousands, every frame.
    pub(super) fn take(&mut self, vertex: u32, place: [f32; 3]) {
        for (axis, x) in place.into_iter().enumerate() {
            if x < self.min[axis] {
                self.min[axis] = x;
                self.holders[axis] = vertex;
            }
            if x > self.max[axis] {
                self.max[axis] = x;
                self.holders[3 + axis] = vertex;
            }
            self.largest = self.largest.max(x.to_bits() & 0x7fff_ffff);
        }
        self.any = true;
    }

    /// Takes in everything `other` took in.
    fn join(&mut self, other: &Self) {
        for axis in 0..3 {
            if other.min[axis] < self.min[axis] {
                self.min[axis] = other.min[axis];
                self.holders[axis] = other.holders[axis];
            }
            if other.max[axis] > self.max[axis] {
                self.max[axis] = other.max[axis];
                self.holders[3 + axis] = other.holders[3 + axis];
            }
        }
        self.largest = self.largest.max(other.largest);
        self.any |= other.any;
    }

    /// The box: `None` with nothing taken in, or a place that isn't real.
    pub(super) fn bounds(&self) -> Option<Bounds> {
        (self.any && self.largest < f32::INFINITY.to_bits()).then_some(Bounds {
            min: self.min.into(),
            max: self.max.into(),
        })
    }

    /// The box round the `vertices` of `hot`; one that isn't there can't
    /// be boxed.
    pub(super) fn of(hot: &[HotVertex], vertices: impl Iterator<Item = u32>) -> Self {
        let mut fitting = Self::default();
        for v in vertices {
            fitting.take(v, hot.get(v as usize).map_or([f32::NAN; 3], |h| h.position));
        }
        fitting
    }
}

/// What a move does to the boxes of a mesh's chunks: for each chunk, the
/// box round where its moved vertices are now, gathered by
/// [`Chunks::moved`] and settled by [`Chunks::refit`].
#[derive(Debug, Clone)]
pub(crate) struct Refit {
    now: Vec<Fitting>,
}

impl Refit {
    /// Takes in everything `other` gathered (the cores each gather their
    /// share of a dab's vertices).
    pub(crate) fn join(&mut self, other: &Self) {
        for (mine, theirs) in self.now.iter_mut().zip(&other.now) {
            mine.join(theirs);
        }
    }
}

/// A chunk's box after some of its vertices moved, with the vertex
/// furthest out on each side, told without reading the vertices that
/// stayed where that can be done: `old` is its box before, `holders` the
/// vertex that was furthest out on each side, `now` the box round where
/// the moved vertices are, and `moved` marks them. On each side, either
/// the moved ones reach at least as far as the side was (then they hold
/// it), or the vertex that held it stayed (and still holds it). `None`
/// when a side's holder moved and the moved ones no longer reach it: the
/// side may have drawn in, and the vertices that stayed must be read.
pub(super) fn box_without_reading(
    old: Bounds,
    holders: &[u32; 6],
    now: &Fitting,
    moved: &Marks,
) -> Option<(Bounds, [u32; 6])> {
    let (old_min, old_max) = (old.min.to_array(), old.max.to_array());
    let (mut min, mut max, mut held) = (old_min, old_max, *holders);
    let stayed = |holder: u32| holder != NONE && !moved.is_set(holder as usize);
    for axis in 0..3 {
        if now.min[axis] <= old_min[axis] {
            (min[axis], held[axis]) = (now.min[axis], now.holders[axis]);
        } else if !stayed(holders[axis]) {
            return None;
        }
        if now.max[axis] >= old_max[axis] {
            (max[axis], held[3 + axis]) = (now.max[axis], now.holders[3 + axis]);
        } else if !stayed(holders[3 + axis]) {
            return None;
        }
    }
    let bounds = Bounds {
        min: min.into(),
        max: max.into(),
    };
    Some((bounds, held))
}

/// The box round `points`; `None` without any, or when one isn't a real
/// position.
#[cfg(test)]
pub(super) fn box_round(points: impl Iterator<Item = [f32; 3]>) -> Option<Bounds> {
    let mut fitting = Fitting::default();
    for point in points {
        fitting.take(NONE, point);
    }
    fitting.bounds()
}

impl Chunks {
    /// Somewhere for [`Self::moved`] to gather what a move does to the
    /// chunks' boxes.
    pub(crate) fn refitting(&self) -> Refit {
        Refit {
            now: vec![Fitting::default(); self.list.len()],
        }
    }

    /// Takes `vertex`, now at `place`, into what `refit` gathers for the
    /// chunks using it. Call it for each moved vertex.
    pub(crate) fn moved(&self, refit: &mut Refit, vertex: u32, place: [f32; 3]) {
        let mut take = |chunk: usize| {
            if let Some(fitting) = refit.now.get_mut(chunk) {
                fitting.take(vertex, place);
            }
        };
        match &self.table {
            Some(table) => table.chunks_of(vertex, |chunk| take(chunk as usize)),
            None => take(0),
        }
    }

    /// Brings the boxes of the chunks with moved vertices up to date, and
    /// the mesh's from them. `hot` holds every vertex's place now and
    /// `moved` marks those given to [`Self::moved`].
    ///
    /// Most boxes are told exactly from what `refit` gathered alone
    /// ([`box_without_reading`]). Where a side may have drawn in, the
    /// chunk's vertices that stayed would have to be read: with `exact`
    /// they are, at once (a small move); without (a sculpting dab, which
    /// has no time for it) the box is only made bigger where the moved
    /// vertices reach further, and the chunk is noted as loose until
    /// [`Self::settle`] fits it again. A box is never smaller than what
    /// it holds.
    pub(crate) fn refit(&mut self, hot: &[HotVertex], moved: &Marks, refit: &Refit, exact: bool) {
        // The chunks whose vertices that stayed are read, each with the
        // box round its moved ones.
        let mut to_read: Vec<(usize, Fitting)> = Vec::new();
        let mut any = false;
        for (c, now) in refit.now.iter().enumerate() {
            let (Some(chunk), Some(holders), Some(loose)) = (
                self.list.get_mut(c),
                self.holders.get_mut(c),
                self.loose.get_mut(c),
            ) else {
                continue;
            };
            if !now.any {
                continue;
            }
            any = true;
            // (A loose box's sides aren't held by anything: not told.)
            let told = match (chunk.bounds, now.bounds()) {
                (Some(old), Some(_)) if !*loose => box_without_reading(old, holders, now, moved),
                _ => None,
            };
            match told {
                Some((bounds, held)) => (chunk.bounds, *holders) = (Some(bounds), held),
                None if exact => to_read.push((c, *now)),
                None => {
                    chunk.bounds = match (chunk.bounds, now.bounds()) {
                        (Some(old), Some(now)) => Some(old.union(now)),
                        _ => None,
                    };
                    *loose = true;
                }
            }
        }
        if !any {
            return;
        }
        let table = self.table.as_ref();
        let fitted: Vec<(usize, Fitting)> =
            mesh::parallel::in_parallel_from(to_read.len(), REFIT_PER_THREAD, |range| {
                to_read[range]
                    .iter()
                    .map(|(c, now)| {
                        let stayed = |v: &u32| !moved.is_set(*v as usize);
                        let mut fitting = match table {
                            Some(table) => {
                                let own = table.vertices_of(*c).iter().copied();
                                Fitting::of(hot, own.filter(stayed))
                            }
                            None => Fitting::of(hot, (0..hot.len() as u32).filter(stayed)),
                        };
                        fitting.join(now);
                        (*c, fitting)
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect();
        self.fitted(fitted);
    }

    /// Takes over the boxes worked out for some chunks, exactly, and
    /// works the mesh's out from every chunk's.
    fn fitted(&mut self, fitted: Vec<(usize, Fitting)>) {
        for (c, fitting) in fitted {
            if let (Some(chunk), Some(holders), Some(loose)) = (
                self.list.get_mut(c),
                self.holders.get_mut(c),
                self.loose.get_mut(c),
            ) {
                (chunk.bounds, *holders, *loose) = (fitting.bounds(), fitting.holders, false);
            }
        }
        self.bounds = match self.table {
            Some(_) => self.box_of_all(),
            None => self.list.first().and_then(|chunk| chunk.bounds),
        };
    }

    /// How many chunks' boxes may be bigger than they need be, since a
    /// big move: never smaller, so nothing in view is left out, but more
    /// than needed may be drawn until they are fitted again
    /// ([`crate::MeshGeometry::settle_boxes`]).
    pub fn loose(&self) -> usize {
        self.loose.iter().filter(|loose| **loose).count()
    }

    /// Fits every loose chunk's box again from `hot`, every vertex's
    /// place, a share of them on every core: exactly what building them
    /// afresh gives. Says whether there were any.
    pub(crate) fn settle(&mut self, hot: &[HotVertex]) -> bool {
        let loose: Vec<usize> = (0..self.list.len())
            .filter(|c| self.loose.get(*c).copied().unwrap_or(false))
            .collect();
        if loose.is_empty() {
            return false;
        }
        let table = self.table.as_ref();
        let fitted: Vec<(usize, Fitting)> =
            mesh::parallel::in_parallel_from(loose.len(), REFIT_PER_THREAD, |range| {
                loose[range]
                    .iter()
                    .map(|c| {
                        let fitting = match table {
                            Some(table) => Fitting::of(hot, table.vertices_of(*c).iter().copied()),
                            None => Fitting::of(hot, 0..hot.len() as u32),
                        };
                        (*c, fitting)
                    })
                    .collect::<Vec<_>>()
            })
            .into_iter()
            .flatten()
            .collect();
        self.fitted(fitted);
        true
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

    /// Whether `other` has the same boxes, the same vertex holding each
    /// side of each, and the same chunks loose.
    #[cfg(test)]
    pub(crate) fn same_fit(&self, other: &Self) -> bool {
        self.list == other.list
            && self.bounds == other.bounds
            && self.holders == other.holders
            && self.loose == other.loose
    }

    /// Calls `each` with every chunk using `vertex`.
    #[cfg(test)]
    pub(crate) fn each_chunk_of(&self, vertex: u32, mut each: impl FnMut(usize)) {
        match &self.table {
            Some(table) => table.chunks_of(vertex, |chunk| each(chunk as usize)),
            None => each(0),
        }
    }
}

/// The box round the `vertices` of `hot`: `None` without any, or when
/// one isn't there or isn't a real position.
#[cfg(test)]
fn box_of(hot: &[HotVertex], vertices: &[u32]) -> Option<Bounds> {
    box_round(
        vertices
            .iter()
            .map(|v| hot.get(*v as usize).map_or([f32::NAN; 3], |h| h.position)),
    )
}
