//! Brushes that look at all that lies under them ([decision 0337](../../../../docs/decisions/0337-strokes-follow-the-hand.md)):
//! Smudge, which drags it along, and Blur and Blend, which soften it.
//!
//! What lies under a dab is gathered on a [`Sheet`]: a small picture in
//! the dab's own frame, as wide as the brush, however many texels that is.
//! So these brushes work alike on every size of texture, go with the
//! brush's size, and on the model work across UV seams (the frame lies on
//! the surface), while on the texture each UV piece has a sheet of its own.

use super::{Band, StrokeCanvas, TEXELS_A_THREAD, premultiplied, settle, straight};
use crate::brush::{Brush, BrushKind};
use crate::form::Stamp;
use crate::tip::{Tip, TipDab, TipTexel};
use crate::{Image, PieceMap, TILE};
use glam::{Vec2, Vec4};
use std::ops::Range;

/// How far blur and blend soften, as a share of the brush's radius.
const BLUR_SHARE: f32 = 0.1;
const BLEND_SHARE: f32 = 0.25;

/// The least they do, in texels, for the smallest brushes.
const BLUR_TEXELS: f32 = 0.9;
const BLEND_TEXELS: f32 = 1.6;

/// How many cells of a sheet blur's reach spans: enough for the softened
/// picture to be read smoothly between them.
const CELLS_A_REACH: f32 = 2.5;

/// The most cells across a sheet.
const MOST_CELLS: f32 = 64.0;

/// How far `kind` softens, in radii of a brush `texels` texels in radius;
/// `None` for the brushes that don't.
pub(super) fn softening(kind: BrushKind, texels: f32) -> Option<f32> {
    let (share, least) = match kind {
        BrushKind::Blur => (BLUR_SHARE, BLUR_TEXELS),
        BrushKind::Blend => (BLEND_SHARE, BLEND_TEXELS),
        _ => return None,
    };
    // (Nothing is softened further than the brush is wide.)
    Some(share.max((least / texels.max(1e-6)).min(1.0)))
}

/// Whether `kind` is one of these brushes.
pub(crate) fn looks_under(kind: BrushKind) -> bool {
    matches!(kind, BrushKind::Smudge | BrushKind::Blur | BrushKind::Blend)
}

/// How far from its middle a dab of `brush` looks, in its radii.
pub(crate) fn looks_to(brush: &Brush, texels: f32) -> f32 {
    brush.spread() + softening(brush.kind, texels).map_or(0.0, |s| s * 2.0)
}

/// A texel under a dab.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Under {
    pub(crate) x: u32,
    pub(crate) y: u32,
    /// Where it lies from the dab's middle, in the dab's radii.
    pub(crate) place: Vec2,
    /// How much of the dab it can take, 0 to 1: less near the outline.
    pub(crate) share: f32,
    /// Where it is on screen, and how many points across; `None` on the
    /// texture.
    pub(crate) screen: Option<(Vec2, f32)>,
}

/// The texels under a dab.
pub(crate) trait Texels: Sync {
    /// Each in the texel rows `rows`, every `stride`th of them both ways.
    fn each(&self, rows: Range<u32>, stride: u32, found: &mut dyn FnMut(Under));
    /// The first and last row, and about how many texels there are.
    fn extent(&self) -> Option<((u32, u32), u64)>;
}

/// A dab of one of these brushes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct EffectDab {
    /// Its radius in texels.
    pub(crate) texels: f32,
    /// The pen's pressure on its strength, 0 to 1.
    pub(crate) strength: f32,
    /// Whether it is mirror painting's other side.
    pub(crate) mirrored: bool,
    /// Whether it lies on the texture, where each UV piece is on its own.
    pub(crate) by_piece: bool,
    /// How its tip lies, measured in its radii, and how much further it is
    /// turned than the brush.
    pub(crate) tip: TipDab,
    pub(crate) turn: f32,
}

/// What lies under a dab, in cells across it: colour multiplied by its
/// coverage, and how much was gathered there.
#[derive(Debug, Clone)]
pub(super) struct Sheet {
    across: usize,
    /// How far its edges lie from the middle, in the dab's radii.
    reach: f32,
    cells: Vec<(Vec4, f32)>,
}

impl Sheet {
    fn new(across: f32, reach: f32) -> Self {
        let across = across.ceil().clamp(4.0, MOST_CELLS) as usize;
        Self {
            across,
            reach,
            cells: vec![(Vec4::ZERO, 0.0); across * across],
        }
    }

    /// The four cells round `place`, and how much each counts there.
    #[inline]
    fn round(&self, place: Vec2) -> [(usize, f32); 4] {
        let last = self.across as f32 - 1.0;
        let p = ((place / self.reach * 0.5 + 0.5) * self.across as f32 - 0.5)
            .clamp(Vec2::ZERO, Vec2::splat(last));
        let (x, y) = (p.x as usize, p.y as usize);
        let (tx, ty) = (p.x - x as f32, p.y - y as f32);
        let (x1, y1) = ((x + 1).min(self.across - 1), (y + 1).min(self.across - 1));
        let at = |x: usize, y: usize| y * self.across + x;
        [
            (at(x, y), (1.0 - tx) * (1.0 - ty)),
            (at(x1, y), tx * (1.0 - ty)),
            (at(x, y1), (1.0 - tx) * ty),
            (at(x1, y1), tx * ty),
        ]
    }

    fn add(&mut self, place: Vec2, colour: Vec4) {
        for (cell, share) in self.round(place) {
            let cell = &mut self.cells[cell];
            cell.0 += colour * share;
            cell.1 += share;
        }
    }

    /// The colour at `place`, if anything was gathered about there.
    #[inline]
    fn read(&self, place: Vec2) -> Option<Vec4> {
        let mut sum = Vec4::ZERO;
        let mut count = 0.0;
        for (cell, share) in self.round(place) {
            let (colour, gathered) = self.cells[cell];
            sum += colour * share;
            count += gathered * share;
        }
        (count > 1e-4).then(|| sum / count)
    }

    fn join(&mut self, other: &Sheet) {
        for (a, b) in self.cells.iter_mut().zip(&other.cells) {
            a.0 += b.0;
            a.1 += b.1;
        }
    }

    /// Every cell that holds something counted once.
    fn evened(mut self) -> Self {
        for (colour, count) in &mut self.cells {
            if *count > 1e-6 {
                *colour /= *count;
                *count = 1.0;
            }
        }
        self
    }

    /// Softened by `by` (in the dab's radii).
    fn softened(mut self, by: f32) -> Self {
        let n = self.across;
        let cells = by / (2.0 * self.reach) * n as f32;
        let far = ((cells * 2.6).ceil() as usize).clamp(1, n);
        let shares: Vec<f32> = (0..=far)
            .map(|i| (-0.5 * (i as f32 / cells.max(1e-3)).powi(2)).exp())
            .collect();
        let mut out = vec![(Vec4::ZERO, 0.0f32); n * n];
        // Along the rows, then along the columns.
        for step in [1, n] {
            let other = n + 1 - step;
            for line in 0..n {
                for i in 0..n {
                    let mut sum = (Vec4::ZERO, 0.0);
                    for j in i.saturating_sub(far)..=(i + far).min(n - 1) {
                        let share = shares[i.abs_diff(j)];
                        let cell = self.cells[line * other + j * step];
                        sum.0 += cell.0 * share;
                        sum.1 += cell.1 * share;
                    }
                    out[line * other + i * step] = sum;
                }
            }
            std::mem::swap(&mut self.cells, &mut out);
        }
        self
    }

    /// The same picture in `across` cells.
    fn resampled(&self, across: f32) -> Self {
        let mut out = Self::new(across, self.reach);
        let n = out.across;
        for (i, cell) in out.cells.iter_mut().enumerate() {
            let middle = Vec2::new((i % n) as f32, (i / n) as f32) + 0.5;
            let place = (middle / n as f32 * 2.0 - 1.0) * self.reach;
            if let Some(colour) = self.read(place) {
                *cell = (colour, 1.0);
            }
        }
        out
    }
}

/// Sheets by UV piece (0: the model's surface, whose pieces share one).
pub(super) type Sheets = Vec<(u32, Sheet)>;

fn sheet_of(sheets: &Sheets, piece: u32) -> Option<&Sheet> {
    sheets.iter().find(|s| s.0 == piece).map(|s| &s.1)
}

/// What a smudge carries: for the dab, and for mirror painting's other.
pub(super) type Carried = [Sheets; 2];

/// The average of the `side` × `side` texels round (`x`, `y`), those on its
/// own UV piece, colour multiplied by coverage.
fn block(image: &Image, pieces: Option<&PieceMap>, (x, y): (u32, u32), side: u32) -> Vec4 {
    if side <= 1 {
        return premultiplied(image.pixel(x, y));
    }
    let piece = |x, y| pieces.map_or(0, |p| p.at(x, y));
    let here = piece(x, y);
    let from = |v: u32| v.saturating_sub(side / 2);
    let to = |v: u32| (from(v) + side).min(image.size());
    let mut sum = Vec4::ZERO;
    let mut count = 0.0;
    for v in from(y)..to(y) {
        for u in from(x)..to(x) {
            if piece(u, v) == here {
                sum += premultiplied(image.pixel(u, v));
                count += 1.0;
            }
        }
    }
    if count > 0.0 { sum / count } else { sum }
}

/// Rows `first` to `last` shared out in `parts`, whole tiles each, and
/// covering every row of `tile_rows` tiles.
fn shares(first: u32, last: u32, parts: u32, tile_rows: u32) -> Vec<u32> {
    let (top, bottom) = (first / TILE, last / TILE + 1);
    let mut bounds = vec![0];
    bounds.extend((1..parts).map(|k| top + (bottom - top) * k / parts));
    bounds.push(tile_rows);
    bounds
}

/// Lays a dab of Smudge, Blur or Blend over `texels`.
pub(crate) fn lay(
    canvas: &mut StrokeCanvas,
    brush: &Brush,
    dab: &EffectDab,
    texels: &impl Texels,
    cores: usize,
) {
    let Some(((first, last), count)) = texels.extent() else {
        return;
    };
    let tile_rows = canvas.image().tiles_across();
    let parts = (cores as u32)
        .min((count / TEXELS_A_THREAD) as u32)
        .min(last / TILE - first / TILE + 1)
        .max(1);
    let bounds = shares(first, last, parts, tile_rows);
    let soft = softening(brush.kind, dab.texels);
    let reach = looks_to(brush, dab.texels) + 1.0 / dab.texels.max(0.5);
    let across = match soft {
        Some(by) => 2.0 * reach / by * CELLS_A_REACH,
        None => 2.0 * reach * dab.texels,
    };
    // Smudge drags what the stroke itself has laid; the others soften the
    // layer as it was, so that a stroke crossing itself does it once.
    let from = if soft.is_some() {
        &canvas.base
    } else {
        &canvas.out
    };
    let pieces = canvas.pieces.clone();
    let pieces = pieces.as_deref();
    // A round, square or picture tip has its shape here too; the others'
    // hairs and grain have nothing to say to what is there already.
    let shaped = Brush {
        tip: match brush.tip {
            tip @ (Tip::Square | Tip::Picture) => tip,
            _ => Tip::Round,
        },
        ..*brush
    };
    let picture = canvas.tip.clone();
    let texel = 1.0 / dab.texels.max(1e-6);
    let stamp = Stamp::new(&shaped, dab.tip, dab.turn, picture.as_deref(), texel);
    let of_piece = pieces.filter(|_| dab.by_piece);
    let key = |x: u32, y: u32| of_piece.map_or(0, |p| p.at(x, y));
    // Read every so many texels, each the average of those round it, so
    // that nothing fine between them is missed or turned into a pattern.
    let cell = 2.0 * reach * dab.texels / Sheet::new(across, reach).across as f32;
    let stride = ((cell * 0.5) as u32).clamp(1, 16);
    let gather = |rows: Range<u32>| {
        let mut sheets: Sheets = Vec::new();
        texels.each(rows, stride, &mut |t| {
            let piece = key(t.x, t.y);
            let colour = block(from, pieces, (t.x, t.y), stride);
            let at = match sheets.iter().position(|s| s.0 == piece) {
                Some(at) => at,
                None => {
                    sheets.push((piece, Sheet::new(across, reach)));
                    sheets.len() - 1
                }
            };
            sheets[at].1.add(t.place, colour);
        });
        sheets
    };
    let rows = |pair: &[u32]| pair[0] * TILE..pair[1] * TILE;
    let gathered = if parts == 1 {
        gather(0..tile_rows * TILE)
    } else {
        std::thread::scope(|scope| {
            let gather = &gather;
            let work: Vec<_> = bounds
                .windows(2)
                .map(|pair| {
                    let rows = rows(pair);
                    scope.spawn(move || gather(rows))
                })
                .collect();
            let mut all: Sheets = Vec::new();
            for part in work.into_iter().filter_map(|w| w.join().ok()) {
                for (piece, sheet) in part {
                    match all.iter_mut().find(|s| s.0 == piece) {
                        Some(there) => there.1.join(&sheet),
                        None => all.push((piece, sheet)),
                    }
                }
            }
            all
        })
    };
    let gathered = gathered.into_iter().map(|(p, sheet)| (p, sheet.evened()));
    let how = match soft {
        Some(by) => How::Soften(gathered.map(|(p, s)| (p, s.softened(by))).collect()),
        None => {
            // How much of what it carries it keeps at each dab: what is
            // carried then falls behind by the rest of the way it goes,
            // however close the dabs lie.
            let kept = (brush.flow * dab.strength).clamp(0.0, 1.0);
            let gone = (brush.step() / brush.radius.max(1e-6)).clamp(1e-3, 4.0);
            let carried = &mut canvas.carried[usize::from(dab.mirrored)];
            let before = std::mem::take(carried);
            *carried = pick_up(before.clone(), gathered.collect(), kept);
            // The first dab has nothing to drag yet.
            if before.is_empty() || kept <= 0.0 {
                return;
            }
            How::Drag(carried.clone(), gone)
        }
    };
    canvas.dabs += 1;
    let number = canvas.dabs as f32;
    let lay = |band: &mut Band<'_>| {
        let rows = band.rows.clone();
        texels.each(rows, 1, &mut |t| {
            let texel = TipTexel {
                offset: t.place,
                size: texel,
                round: 0.0,
                of_grain: 0.0,
            };
            let much = stamp.lays(&texel, || 0.5) * t.share;
            // (Through a stencil, if there is one.)
            let much = much * band.lets((t.x, t.y), t.screen);
            if much <= 0.0 {
                return;
            }
            let sheet = |sheets: &Sheets| {
                sheet_of(sheets, key(t.x, t.y)).and_then(|sheet| sheet.read(t.place))
            };
            match &how {
                How::Soften(sheets) => {
                    let much = much * dab.strength.clamp(0.0, 1.0);
                    if band.covered(t.x, t.y) < much
                        && let Some(soft) = sheet(sheets)
                    {
                        band.soften((t.x, t.y), soft, much, brush);
                    }
                }
                How::Drag(sheets, gone) => {
                    // As much over the whole way as the brush is strong
                    // there, however close its dabs lie.
                    let much = 1.0 - (1.0 - much.min(1.0)).powf(*gone);
                    if let Some(carried) = sheet(sheets) {
                        band.drag((t.x, t.y), carried, much, number);
                    }
                }
            }
        });
    };
    if parts == 1 {
        lay(&mut canvas.band(0..tile_rows));
        return;
    }
    let bands = canvas.bands(&bounds);
    std::thread::scope(|scope| {
        for mut band in bands {
            let lay = &lay;
            scope.spawn(move || lay(&mut band));
        }
    });
}

/// What a dab does with what it gathered.
enum How {
    /// Each texel towards what lies round it.
    Soften(Sheets),
    /// Each towards what the brush carries, over this much of a radius.
    Drag(Sheets, f32),
}

/// What a smudge carries on: `kept` of what it carried, and the rest of
/// what lies under it now. Where either has nothing, the other's.
fn pick_up(carried: Sheets, under: Sheets, kept: f32) -> Sheets {
    let mut out = carried;
    for (piece, under) in under {
        let Some((_, sheet)) = out.iter_mut().find(|s| s.0 == piece) else {
            out.push((piece, under));
            continue;
        };
        // A pen pressed harder sees finer.
        if under.across > sheet.across {
            *sheet = sheet.resampled(under.across as f32);
        }
        let same = under.across == sheet.across;
        let n = sheet.across;
        let reach = sheet.reach;
        for (i, cell) in sheet.cells.iter_mut().enumerate() {
            let there = if same {
                let (colour, count) = under.cells[i];
                (count > 0.0).then_some(colour)
            } else {
                let middle = Vec2::new((i % n) as f32, (i / n) as f32) + 0.5;
                under.read((middle / n as f32 * 2.0 - 1.0) * reach)
            };
            if let Some(colour) = there {
                *cell = if cell.1 > 0.0 {
                    (colour + (cell.0 - colour) * kept, 1.0)
                } else {
                    (colour, 1.0)
                };
            }
        }
    }
    out
}

impl Band<'_> {
    /// Texel `at` covered by `much`, towards `soft` from what the layer
    /// was, unless the stroke covered it as much already.
    fn soften(&mut self, at: (u32, u32), soft: Vec4, much: f32, brush: &Brush) {
        let Some((tile, i)) = self.place(at) else {
            return;
        };
        let was = self.base.pixel(at.0, at.1);
        let Some(base) = self.under(was) else {
            return;
        };
        let cover = self.cover_of(tile);
        if much <= cover[i] {
            return;
        }
        cover[i] = much;
        let to = premultiplied(base).lerp(soft, much * brush.flow.clamp(0.0, 1.0));
        let to = settle(was, self.kept(was, straight(to)), self.noise(at));
        self.set(tile, i, to);
    }

    /// Texel `at` moved by `much` towards what dab `number` drags along,
    /// once a dab.
    fn drag(&mut self, at: (u32, u32), carried: Vec4, much: f32, number: f32) {
        let Some((tile, i)) = self.place(at) else {
            return;
        };
        let now = self.tiles[tile].as_ref().map_or([0; 4], |t| {
            [t[i * 4], t[i * 4 + 1], t[i * 4 + 2], t[i * 4 + 3]]
        });
        let Some(under) = self.under(now) else {
            return;
        };
        let cover = self.cover_of(tile);
        if cover[i] == number {
            return;
        }
        cover[i] = number;
        let to = premultiplied(under).lerp(carried, much);
        // (Dithered afresh each dab, or it would lean one way.)
        let noise = super::noise(self.noise(at), number as u32, 0);
        self.set(tile, i, settle(now, self.kept(now, straight(to)), noise));
    }
}

#[cfg(test)]
mod tests;
