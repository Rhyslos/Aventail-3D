//! Pictures of brushes for the shelf's cards, the brush list and the Paint
//! tab ([decision 0349](../../../docs/decisions/0349-better-brushes.md)):
//! each painted with the brush itself (`paint::tip_preview`), made once and
//! kept until it hasn't been wanted for a while.

use egui::{ColorImage, TextureHandle, TextureId, TextureOptions, Vec2, vec2};
use fileio::preset::TipRef;
use paint::{Brush, TipPicture};
use sculpt::Alpha;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

/// How big a brush card's picture is, in points.
pub(crate) const CARD_PICTURE: Vec2 = vec2(68.0, crate::shelf_cards::PICTURE);

/// How many pictures are kept before they are made anew: far more than the
/// shelf shows, as every step of a slider makes one of the tip.
const MOST: usize = 400;

/// The colour brushes are shown in, and that of those whose dabs have
/// colours of their own, which grey wouldn't show.
const GREY: [u8; 4] = [226, 226, 226, 255];
const GREEN: [u8; 4] = [128, 158, 74, 255];

/// Which picture of a brush.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Which {
    Stroke,
    Dab,
}

/// The pictures made so far.
#[derive(Clone, Default)]
pub(crate) struct BrushPictures {
    made: HashMap<(Which, u64), TextureHandle>,
    /// The tips' pictures, ready to paint with.
    tips: HashMap<u64, Arc<TipPicture>>,
}

impl std::fmt::Debug for BrushPictures {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BrushPictures")
            .field("made", &self.made.len())
            .finish_non_exhaustive()
    }
}

/// A number for all that shows of `brush` and its picture.
fn look(brush: &Brush, picture: Option<&Alpha>) -> u64 {
    let form = &brush.form;
    let mut hash = DefaultHasher::new();
    brush.tip.hash(&mut hash);
    form.turns.hash(&mut hash);
    picture.map(Alpha::key).hash(&mut hash);
    let grow = brush.growing();
    grow.map(|g| g.side).hash(&mut hash);
    let numbers = [
        brush.hardness,
        brush.spacing,
        brush.flow,
        form.roundness,
        form.angle,
        form.grain.coarse,
        form.grain.much,
        grow.map_or(0.0, |g| g.lean),
        grow.map_or(0.0, |g| g.over),
    ];
    for v in numbers.into_iter().chain(form.vary.to_array()) {
        ((v * 1000.0).round() as i32).hash(&mut hash);
    }
    hash.finish()
}

impl BrushPictures {
    /// Lets go of them; they are made again when next shown.
    pub(crate) fn forget(&mut self) {
        self.made.clear();
        self.tips.clear();
    }

    /// `picture` ready to paint with, found among the `own` pictures or
    /// those made in code.
    fn tip(&mut self, picture: Option<TipRef>, own: &[Arc<Alpha>]) -> Option<Arc<TipPicture>> {
        let alpha = picture?.find(own)?;
        let tip = self
            .tips
            .entry(alpha.key())
            .or_insert_with(|| Arc::new(TipPicture::new(alpha)));
        Some(Arc::clone(tip))
    }

    fn picture(
        &mut self,
        ctx: &egui::Context,
        which: Which,
        brush: &Brush,
        (picture, own): (Option<TipRef>, &[Arc<Alpha>]),
    ) -> TextureId {
        let picture = picture.filter(|_| brush.tip == paint::Tip::Picture);
        let tip = self.tip(picture, own);
        let key = (which, look(brush, tip.as_ref().map(|t| &**t.alpha())));
        if let Some(made) = self.made.get(&key) {
            return made.id();
        }
        if self.made.len() >= MOST {
            self.made.clear();
        }
        let colours = brush.form.vary.has_colours() && which == Which::Stroke;
        let brush = Brush {
            color: if colours { GREEN } else { GREY },
            ..*brush
        };
        // Twice as many pixels as points, for sharp screens.
        let (pixels, size) = match which {
            Which::Stroke => {
                let size = [CARD_PICTURE.x as u32 * 2, CARD_PICTURE.y as u32 * 2];
                let shown = (size[0], size[1]);
                (
                    paint::tip_preview::stroke(&brush, tip.as_ref(), shown),
                    size,
                )
            }
            Which::Dab => (paint::tip_preview::dab(&brush, tip.as_ref(), 88), [88, 88]),
        };
        let size = size.map(|v| v as usize);
        let made = ctx.load_texture(
            format!("brush_picture_{which:?}_{}", key.1),
            ColorImage::from_rgba_unmultiplied(size, &pixels),
            TextureOptions::LINEAR,
        );
        let id = made.id();
        self.made.insert(key, made);
        id
    }

    /// A sample stroke of `brush`, [`CARD_PICTURE`] big.
    pub(crate) fn stroke(
        &mut self,
        ctx: &egui::Context,
        brush: &Brush,
        picture: (Option<TipRef>, &[Arc<Alpha>]),
    ) -> TextureId {
        self.picture(ctx, Which::Stroke, brush, picture)
    }

    /// One dab of `brush`, square, its angle as set.
    pub(crate) fn dab(
        &mut self,
        ctx: &egui::Context,
        brush: &Brush,
        picture: (Option<TipRef>, &[Arc<Alpha>]),
    ) -> TextureId {
        // (Its flow and spacing say nothing about one dab.)
        let brush = Brush {
            flow: 1.0,
            spacing: 0.1,
            ..*brush
        };
        self.picture(ctx, Which::Dab, &brush, picture)
    }
}

/// Draws the whole of picture `id` in `rect`.
pub(crate) fn draw(painter: &egui::Painter, id: TextureId, rect: egui::Rect) {
    let whole = egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0));
    painter.image(id, rect, whole, egui::Color32::WHITE);
}
