//! Dabs worked out once and painted on several images: the colour's and
//! the realism channels' ([decision 0333](../../../../docs/decisions/0333-even-strokes.md)).

use super::effects::{self, EffectDab, Texels, Under};
use super::sure::{Full, Sure, spread};
use super::{
    Band, DabJob, Frame, Piece, StrokeCanvas, TEXELS_A_THREAD, along, frame_of, paint_piece,
    pieces_of, varied, visit,
};
use crate::brush::{Alignment, BrushKind};
use crate::form::tinted;
use crate::tip::TipDab;
use crate::wrap::{Laid, Unfolder, facing_of, land};
use glam::Vec3;
use std::sync::Mutex;

/// Fewer triangles than this under a frame's dabs aren't worth starting
/// threads for.
const TRIANGLES_A_THREAD: usize = 2_000;

/// What a dab is worked out with.
#[derive(Clone, Copy, Default)]
pub(super) struct With<'a> {
    /// The canvases it is only laid on, if it is.
    canvases: &'a [&'a StrokeCanvas],
    /// How strong a dab each of the shape's triangles has had all of, on
    /// each of those, and how strong this one is.
    spent: &'a [&'a [f32]],
    strength: f32,
    /// Its full part, if its tip has one.
    pub(super) full: Option<Full>,
    /// How many threads it may take.
    pub(super) cores: usize,
}

impl With<'_> {
    /// Whether nothing more can be laid on any triangle of `target` with a
    /// place within `reach` of `centre`: along the surface it is never
    /// nearer than straight there. (Given up when many triangles are left,
    /// wherever they lie.)
    pub(super) fn is_spent(&self, target: &super::Target<'_>, centre: Vec3, reach: f32) -> bool {
        const LEFT: usize = 2_000;
        let triangles = target.surface.triangles();
        if self.spent.is_empty() || !centre.is_finite() || !reach.is_finite() {
            return false;
        }
        let mut left = (0..triangles.len()).filter(|i| !self.left_out(*i));
        for i in left.by_ref().take(LEFT) {
            let t = &triangles[i];
            // (Nothing is painted on one of another material, or of no area.)
            if t.normal == Vec3::ZERO || !target.slots.contains(&t.slot) {
                continue;
            }
            let world = t.points.map(|p| target.model.transform_point3(p));
            let (place, _) = crate::surface::closest_on_triangle(centre, &world);
            let far = place.distance(centre);
            if far.is_nan() || far <= reach * 1.001 {
                return false;
            }
        }
        left.next().is_none()
    }

    /// Whether nothing more can be laid on a triangle.
    pub(super) fn left_out(&self, triangle: usize) -> bool {
        let done = |by: &&[f32]| by.get(triangle).is_some_and(|by| *by >= self.strength);
        !self.spent.is_empty() && self.spent.iter().all(done)
    }
}

/// A dab with what it reaches.
pub(super) struct Ready<'a> {
    /// The dab as it is laid, varied from the others of its stroke.
    pub(super) job: DabJob<'a>,
    pub(super) pieces: Vec<Piece>,
    /// The triangles turned away all over, of one laid along the surface.
    pub(super) away: Vec<u32>,
    /// The ways to the pieces laid along the surface.
    pub(super) ways: Vec<Laid>,
    pub(super) frame: Frame,
    /// Which way the stroke goes in the frame, in radians.
    pub(super) angle: f32,
    /// Whether it lies the other way round there (its down is up).
    pub(super) flipped: bool,
    /// How much further its tip is turned than the brush's, in radians, and
    /// the colour it lays (0 to 255 each).
    pub(super) turn: f32,
    pub(super) color: [f32; 4],
    /// Its full part, if its tip has one and it is laid along the surface.
    pub(super) full: Option<Full>,
    /// How far the dab reaches from its middle, in the world.
    pub(super) reach: f32,
    /// From the world into the shape's own space, and how much smaller
    /// things are there.
    pub(super) inverse: glam::Mat4,
    pub(super) shrunk: f32,
    /// How far places go on screen for how far they move ([`spread`]).
    pub(super) spread: f32,
}

impl Texels for Ready<'_> {
    fn each(&self, rows: std::ops::Range<u32>, stride: u32, mut found: &mut dyn FnMut(Under)) {
        let found = &mut found;
        let points = self.points();
        for piece in &self.pieces {
            let rows = (rows.clone(), stride);
            visit(
                found,
                rows,
                (piece, Sure::default()),
                self,
                |_, _, _| false,
                |found, t| {
                    found(Under {
                        x: t.x,
                        y: t.y,
                        place: t.offset / t.radius.max(1e-9),
                        share: t.share,
                        screen: Some((t.screen, piece.texel_size * points)),
                    });
                },
            );
        }
    }

    fn extent(&self) -> Option<((u32, u32), u64)> {
        let first = self.pieces.iter().map(|p| p.rows.0).min()?;
        let last = self.pieces.iter().map(|p| p.rows.1).max()?;
        Some(((first, last), self.pieces.iter().map(texels_in).sum()))
    }
}

/// About how many texels a dab goes over on `piece`.
fn texels_in(p: &Piece) -> u64 {
    u64::from(p.columns.1 - p.columns.0 + 1) * u64::from(p.rows.1 - p.rows.0 + 1)
}

impl Ready<'_> {
    /// How many screen points a world unit is where the dab lies.
    pub(super) fn points(&self) -> f32 {
        self.job.dab.radius / self.job.dab.world_radius.max(1e-9)
    }

    /// How its tip lies, its radius `radius` in the units of a texel's
    /// offset.
    pub(super) fn tip(&self, radius: f32) -> TipDab {
        let (brush, dab) = (&self.job.brush, &self.job.dab);
        TipDab {
            radius,
            turn: self.angle.sin_cos(),
            seed: dab.seed,
            stroke: brush.seed,
            lean: dab.lean,
            gone: dab.gone,
            flipped: self.flipped && brush.has_form(),
        }
    }

    /// Its radius in texels, on average over what it reaches.
    fn texels(&self) -> f32 {
        let (mut sum, mut count) = (0.0f64, 0.0f64);
        for p in &self.pieces {
            let much = texels_in(p) as f64;
            sum += f64::from(p.texel_size) * much;
            count += much;
        }
        self.job.dab.world_radius / ((sum / count.max(1.0)) as f32).max(1e-9)
    }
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

/// Which way `way`, along the shape in the world, goes in `job`'s frame, in
/// radians: for a smudge, whose frame keeps its way up, so that what it
/// carries does.
fn angle_in(job: &DabJob<'_>, frame: &Frame, way: Vec3) -> f32 {
    let (target, dab) = (&job.target, &job.dab);
    let axes = match *frame {
        Frame::Surface { across, down, .. } => Some((across, down)),
        Frame::Along => {
            let toward = target.view.toward_camera(dab.world);
            land(
                target.surface,
                target.model,
                dab.world,
                dab.world_radius,
                toward,
            )
            .and_then(|(triangle, _)| {
                let world = target.surface.triangles()[triangle]
                    .points
                    .map(|p| target.model.transform_point3(p));
                along::axes(job, facing_of(&world, target.model))
            })
        }
        Frame::Camera | Frame::Uv { .. } => None,
    };
    axes.map_or(dab.angle, |(across, down)| {
        way.dot(down).atan2(way.dot(across))
    })
}

pub(super) fn ready<'a>(
    job: &DabJob<'a>,
    size: f32,
    unfolder: &mut Unfolder,
    with: With<'_>,
) -> Ready<'a> {
    let (mut job, by) = varied::varied(job);
    let drags = job.brush.kind == BrushKind::Smudge && job.dab.way != Vec3::ZERO;
    let way = job.dab.way;
    if drags {
        job.dab.way = Vec3::ZERO;
    }
    let job = &job;
    let brush = &job.brush;
    let color = if super::has_tints(brush) {
        tinted(brush.color, by.colour)
    } else {
        brush.color.map(f32::from)
    };
    // Painting through reaches what lies behind too, which the surface
    // doesn't lead to: measured straight through space.
    let inverse = job.target.model.inverse();
    let shrunk = inverse.transform_vector3(Vec3::ONE).length() / 3f32.sqrt();
    let mut out = Ready {
        job: *job,
        pieces: Vec::new(),
        away: Vec::new(),
        ways: Vec::new(),
        frame: Frame::Along,
        // Across is along the stroke already, if its way is known.
        angle: if job.dab.way == Vec3::ZERO {
            job.dab.angle
        } else {
            0.0
        },
        flipped: false,
        turn: by.turn,
        color,
        full: None,
        reach: 0.0,
        inverse,
        shrunk,
        spread: spread(job.target.view),
    };
    if job.laying.is_along() && brush.alignment == Alignment::Wrap && !brush.through {
        let spent: Option<Vec<&[f32]>> = (with.canvases.iter()).map(|c| c.spent_for(job)).collect();
        out.full = Full::of_dab(job, by.turn);
        let with = With {
            spent: spent.as_deref().unwrap_or_default(),
            strength: job.dab.strength.clamp(0.0, 1.0),
            full: out.full,
            ..with
        };
        let along = along::pieces_along(job, size, unfolder, &with).unwrap_or_default();
        (out.pieces, out.ways) = (along.pieces, along.ways);
        (out.away, out.reach) = (along.away, along.reach);
    } else {
        (out.pieces, out.reach) = pieces_of(job, size);
        (out.frame, out.angle, out.flipped) = frame_of(job, &out.pieces);
    }
    if drags {
        out.angle = angle_in(job, &out.frame, way);
    }
    out
}

impl<'a> ReadyDabs<'a> {
    /// Works out where `jobs` land on a texture `size` texels across.
    pub fn new(jobs: &'a [DabJob<'a>], size: u32) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self::on(jobs, size, (cores, &[]))
    }

    /// [`Self::new`] for `canvases` alone, all of one size: what the strokes
    /// on all of them can't change any more is left out.
    pub fn for_canvases(jobs: &'a [DabJob<'a>], canvases: &[&StrokeCanvas]) -> Self {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let size = canvases.first().map_or(0, |c| c.image().size());
        let fit = canvases.iter().all(|c| c.image().size() == size);
        Self::on(jobs, size, (cores, if fit { canvases } else { &[] }))
    }

    /// [`Self::for_canvases`] on textures `size` texels across, on at most
    /// `cores` threads.
    pub(super) fn on(
        jobs: &'a [DabJob<'a>],
        size: u32,
        (cores, canvases): (usize, &[&StrokeCanvas]),
    ) -> Self {
        let with = |cores: usize| With {
            canvases,
            cores,
            ..With::default()
        };
        let s = size as f32;
        let mut unfolder = Unfolder::default();
        let mut dabs = Vec::with_capacity(jobs.len());
        let Some((first, rest)) = jobs.split_first() else {
            return Self { dabs, size, cores };
        };
        dabs.push(ready(first, s, &mut unfolder, with(cores)));
        // The first tells how much there is to work out for the others.
        let work = dabs[0].pieces.len() * rest.len();
        let threads = cores.min(work / TRIANGLES_A_THREAD).min(rest.len()).max(1);
        if threads == 1 {
            dabs.extend(
                rest.iter()
                    .map(|job| ready(job, s, &mut unfolder, with(cores))),
            );
        } else {
            let share = rest.len().div_ceil(threads);
            std::thread::scope(|scope| {
                let working: Vec<_> = rest
                    .chunks(share)
                    .map(|jobs| {
                        scope.spawn(move || {
                            let mut unfolder = Unfolder::default();
                            jobs.iter()
                                .map(|job| ready(job, s, &mut unfolder, with(1)))
                                .collect::<Vec<_>>()
                        })
                    })
                    .collect();
                for (jobs, work) in rest.chunks(share).zip(working) {
                    match work.join() {
                        Ok(done) => dabs.extend(done),
                        // One that went wrong is worked out here, where a
                        // panic is dealt with as any other.
                        Err(_) => dabs
                            .extend(jobs.iter().map(|j| ready(j, s, &mut unfolder, with(cores)))),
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
        // Those that look at all that lies under them go one by one: each
        // takes up what the last one laid.
        let mut plain = true;
        for ready in &self.dabs {
            let (brush, dab) = (&ready.job.brush, &ready.job.dab);
            if effects::looks_under(brush.kind) {
                plain = false;
                let effect = EffectDab {
                    texels: ready.texels(),
                    strength: dab.strength,
                    mirrored: dab.mirrored,
                    by_piece: matches!(ready.frame, Frame::Uv { .. }),
                    tip: ready.tip(1.0),
                    turn: ready.turn,
                };
                effects::lay(canvas, brush, &effect, ready, self.cores);
            }
        }
        if !plain {
            return;
        }
        if color.is_none() {
            for ready in &self.dabs {
                canvas.ready_for(&ready.job.brush);
            }
        }
        let all = || self.dabs.iter().flat_map(|d| &d.pieces);
        let Some(first) = all().map(|p| p.rows.0).min() else {
            return;
        };
        let last = all().map(|p| p.rows.1).max().unwrap_or(first);
        let texels: u64 = all().map(texels_in).sum();
        shared_out(canvas, (first, last), (texels, self.cores), &|band| {
            band.count_covered();
            for ready in &self.dabs {
                let brush = &ready.job.brush;
                let color = color.map_or(ready.color, |c| c.map(f32::from));
                let here = band.rows.clone();
                let reached = |p: &&Piece| p.rows.1 >= here.start && p.rows.0 < here.end;
                for piece in ready.pieces.iter().filter(reached) {
                    paint_piece(band, piece, ready, (brush, color));
                }
            }
        });
        self.dabs.iter().for_each(|ready| canvas.spend(ready));
    }
}

/// How many shares of the rows there are for each thread.
const SHARES: u32 = 4;

/// Runs `paint` over the rows of `canvas` from `first` to `last`, where
/// about `texels` are gone over: on up to `cores` threads, each with rows
/// of tiles of its own.
pub(super) fn shared_out(
    canvas: &mut StrokeCanvas,
    (first, last): (u32, u32),
    (texels, cores): (u64, usize),
    paint: &(dyn Fn(&mut Band<'_>) + Sync),
) {
    let tile_rows = canvas.image().tiles_across();
    let (top, bottom) = (first / crate::TILE, last / crate::TILE + 1);
    let threads = cores
        .min((texels / TEXELS_A_THREAD) as usize)
        .min((bottom - top) as usize)
        .max(1);
    if threads == 1 {
        paint(&mut canvas.band(0..tile_rows));
        return;
    }
    // Rows of tiles shared out evenly over the rows reached, a few times
    // more than there are threads: some hold much more to do than others,
    // and whoever is done takes the next.
    let shares = (threads as u32 * SHARES).min(bottom - top);
    let mut bounds = vec![0];
    for k in 1..shares {
        bounds.push(top + (bottom - top) * k / shares);
    }
    bounds.push(tile_rows);
    let bands = Mutex::new(canvas.bands(&bounds).into_iter());
    let next = || bands.lock().ok().and_then(|mut bands| bands.next());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(mut band) = next() {
                    paint(&mut band);
                }
            });
        }
    });
}
