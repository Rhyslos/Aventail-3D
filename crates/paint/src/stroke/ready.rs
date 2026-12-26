//! Dabs worked out once and painted on several images: the colour's and
//! the realism channels' ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)).

use super::{
    Band, DabJob, Frame, Piece, StrokeCanvas, TEXELS_A_THREAD, along, frame_of, paint_piece,
    pieces_of,
};
use crate::brush::{Alignment, Laying};
use crate::wrap::{Laid, Unfolder};

/// Fewer triangles than this under a frame's dabs aren't worth starting
/// threads for.
const TRIANGLES_A_THREAD: usize = 2_000;

/// A dab with what it reaches.
pub(super) struct Ready<'a> {
    pub(super) job: &'a DabJob<'a>,
    pub(super) pieces: Vec<Piece>,
    /// The ways to the pieces laid along the surface.
    pub(super) ways: Vec<Laid>,
    pub(super) frame: Frame,
    /// Which way the stroke goes in the frame, in radians.
    pub(super) angle: f32,
}

/// Dabs worked out for textures of one size, to paint on one or more.
pub struct ReadyDabs<'a> {
    dabs: Vec<Ready<'a>>,
    size: u32,
    cores: usize,
}

impl std::fmt::Debug for ReadyDabs<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadyDabs")
            .field("dabs", &self.dabs.len())
            .field("size", &self.size)
            .finish()
    }
}

pub(super) fn ready<'a>(job: &'a DabJob<'a>, size: f32, unfolder: &mut Unfolder) -> Ready<'a> {
    let brush = &job.brush;
    // Painting through reaches what lies behind too, which the surface
    // doesn't lead to: measured straight through space.
    if job.laying == Laying::Along && brush.alignment == Alignment::Wrap && !brush.through {
        let (pieces, ways) = along::pieces_along(job, size, unfolder).unwrap_or_default();
        return Ready {
            job,
            pieces,
            ways,
            frame: Frame::Along,
            // Across is along the stroke already, if its way is known.
            angle: if job.dab.way == glam::Vec3::ZERO {
                job.dab.angle
            } else {
                0.0
            },
        };
    }
    let pieces = pieces_of(job, size);
    let (frame, angle) = frame_of(job, &pieces);
    Ready {
        job,
        pieces,
        ways: Vec::new(),
        frame,
        angle,
    }
}

impl<'a> ReadyDabs<'a> {
    /// Works out where `jobs` land on a texture `size` texels across.
    pub fn new(jobs: &'a [DabJob<'a>], size: u32) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self::on(jobs, size, cores)
    }

    /// [`Self::new`], on at most `cores` threads.
    pub(super) fn on(jobs: &'a [DabJob<'a>], size: u32, cores: usize) -> Self {
        let s = size as f32;
        let mut unfolder = Unfolder::default();
        let mut dabs = Vec::with_capacity(jobs.len());
        let Some((first, rest)) = jobs.split_first() else {
            return Self { dabs, size, cores };
        };
        dabs.push(ready(first, s, &mut unfolder));
        // The first tells how much there is to work out for the others.
        let work = dabs[0].pieces.len() * rest.len();
        let threads = cores.min(work / TRIANGLES_A_THREAD).min(rest.len()).max(1);
        if threads == 1 {
            dabs.extend(rest.iter().map(|job| ready(job, s, &mut unfolder)));
        } else {
            let share = rest.len().div_ceil(threads);
            std::thread::scope(|scope| {
                let working: Vec<_> = rest
                    .chunks(share)
                    .map(|jobs| {
                        scope.spawn(move || {
                            let mut unfolder = Unfolder::default();
                            jobs.iter()
                                .map(|job| ready(job, s, &mut unfolder))
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                for (jobs, work) in rest.chunks(share).zip(working) {
                    match work.join() {
                        Ok(done) => dabs.extend(done),
                        // One that went wrong is worked out here, where a
                        // panic is dealt with as any other.
                        Err(_) => dabs.extend(jobs.iter().map(|j| ready(j, s, &mut unfolder))),
                    }
                }
            });
        }
        Self { dabs, size, cores }
    }

    /// Paints them on `canvas`, in order, in `color` in place of each
    /// brush's own if given. Big ones are shared out over the processor's
    /// cores, each core painting all the dabs on its own rows of tiles, so
    /// threads are started once a frame rather than once a dab (decision
    /// 0188). Nothing for a canvas of another size.
    pub fn paint(&self, canvas: &mut StrokeCanvas, color: Option<[u8; 4]>) {
        if canvas.image().size() != self.size {
            return;
        }
        let all = || self.dabs.iter().flat_map(|d| &d.pieces);
        let Some(first_row) = all().map(|p| p.rows.0).min() else {
            return;
        };
        let last_row = all().map(|p| p.rows.1).max().unwrap_or(first_row);
        let texels: u64 = all()
            .map(|p| u64::from(p.columns.1 - p.columns.0 + 1) * u64::from(p.rows.1 - p.rows.0 + 1))
            .sum();
        let tile_rows = canvas.image().tiles_across();
        let (top, bottom) = (first_row / crate::TILE, last_row / crate::TILE + 1);
        let threads = self
            .cores
            .min((texels / TEXELS_A_THREAD) as usize)
            .min((bottom - top) as usize)
            .max(1);
        let paint_all = |band: &mut Band<'_>| {
            for ready in &self.dabs {
                let mut brush = ready.job.brush;
                brush.color = color.unwrap_or(brush.color);
                for piece in &ready.pieces {
                    paint_piece(band, piece, ready, &brush);
                }
            }
        };
        if threads == 1 {
            paint_all(&mut canvas.band(0..tile_rows));
            return;
        }
        // Rows of tiles shared out evenly over the rows the dabs reach.
        let mut bounds = vec![0];
        for k in 1..threads as u32 {
            bounds.push(top + (bottom - top) * k / threads as u32);
        }
        bounds.push(tile_rows);
        let bands = canvas.bands(&bounds);
        let paint_all = &paint_all;
        std::thread::scope(|scope| {
            for mut band in bands {
                scope.spawn(move || paint_all(&mut band));
            }
        });
    }
}
