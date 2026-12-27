//! Colour changes in the mix ([decision 0348](../../../../docs/decisions/0348-colour-change-layers.md)).
//!
//! One that isn't clipped changes every colour mixed so far, by its mask
//! and opacity. One that is clipped changes only what the layer it is
//! clipped to, and those clipped between, give the mix: of each texel's
//! colour, the part that came with them ([`MixState::lay_changed`]). So a
//! change that changes nothing leaves the mix exactly as it was, and the
//! soft edge of a changed layer has no rim of the colours round it.

use super::{Blend, Input, MixState, Pixels, Source, lay_all};
use crate::colour_change::Table;
use crate::set::{Content, Layer};
use glam::Vec4;
use std::sync::Arc;

/// About how many layers are laid on in the time one takes.
pub(super) const AS_LAYERS: usize = 7;

/// The tables of the Colour changes among `layers`, worked out for those
/// nobody has. While they are held on to, mixing finds them ready.
pub(super) fn tables(layers: &[Layer]) -> Vec<Arc<Table>> {
    let mut out = Vec::new();
    for layer in layers.iter().filter(|l| l.visible && l.opacity > 0.0) {
        match &layer.content {
            Content::Change(change) if !change.settings().is_neutral() => out.push(change.table()),
            Content::Group(children) => out.extend(tables(children)),
            _ => {}
        }
    }
    out
}

/// `inputs` in runs: a layer and those clipped to it.
pub(super) fn chains(inputs: &[Input]) -> impl Iterator<Item = &[Input]> {
    inputs.chunk_by(|_, next| next.clipped)
}

/// Where to mix from when, of a tile's layers `old`, the one numbered
/// `first` is the first that `new` has otherwise: there, or at the layer it
/// is clipped to if a Colour change is clipped to that one, before or now.
/// (What that changes was laid on already.)
pub(super) fn from(old: &[Input], new: &[Layer], first: usize) -> usize {
    fn of<T>(
        list: &[T],
        first: usize,
        clipped: impl Fn(&T) -> bool,
        changes: impl Fn(&T) -> bool,
    ) -> usize {
        if !list.get(first).is_some_and(&clipped) {
            return first;
        }
        let base = list[..first].iter().rposition(|l| !clipped(l)).unwrap_or(0);
        let mut chain = list[base + 1..].iter().take_while(|l| clipped(l));
        if chain.any(changes) { base } else { first }
    }
    let was = of(
        old,
        first,
        |i| i.clipped,
        |i| matches!(i.source, Source::Change(_)),
    );
    let is = of(new, first, |l| l.clipped, |l| l.colour_change().is_some());
    was.min(is)
}

impl Input {
    /// Whether it changes the colours under it now.
    pub(super) fn changes_colours(&self) -> bool {
        matches!(&self.source, Source::Change(c) if !c.settings().is_neutral())
            && self.visible
            && self.opacity() > 0.0
    }

    /// Whether it is laid on, rather than being there for those clipped to
    /// it alone.
    pub(super) fn lays(&self) -> bool {
        !self.stencil && !matches!(self.source, Source::Change(_))
    }
}

impl MixState {
    /// Changes the colours mixed so far by `input`, a Colour change, where
    /// it and what it is clipped to show; with `others`, only the part of
    /// each that isn't theirs.
    pub(super) fn change(&mut self, input: &Input, others: Option<&[Vec4]>) {
        let Source::Change(change) = &input.source else {
            return;
        };
        let table = change.table();
        let becomes = |colour| changed(&table, colour, input.blend);
        let opacity = input.opacity();
        // One clipped to another Colour change works where that does. (What
        // a layer with paint covers is in the share already.)
        let through = (self.base.as_ref()).filter(|_| input.clipped && others.is_none());
        let all = |out: Vec4, _: usize| out;
        let theirs = |others: &'_ [Vec4]| {
            let others = others.to_vec();
            move |out: Vec4, i: usize| out - others[i]
        };
        // (Each on its own, so that the usual ones ask nothing of a texel
        // that is the same for all.)
        match (through, others, input.mask.is_some()) {
            (Some(base), ..) => {
                let opacity = opacity * self.base_opacity;
                let strength = |i: usize| opacity * input.masked(i) * base.covers(i);
                change_each(&mut self.out, all, strength, becomes);
            }
            (None, None, false) => change_each(&mut self.out, all, |_| opacity, becomes),
            (None, None, true) => {
                change_each(&mut self.out, all, |i| opacity * input.masked(i), becomes);
            }
            (None, Some(others), false) => {
                change_each(&mut self.out, theirs(others), |_| opacity, becomes);
            }
            (None, Some(others), true) => {
                let strength = |i: usize| opacity * input.masked(i);
                change_each(&mut self.out, theirs(others), strength, becomes);
            }
        }
    }

    /// Lays `chain` on: a layer, and those clipped to it, of which some
    /// change its colours.
    ///
    /// Laid as Normal, what they change is what shows of the layer and those
    /// clipped to it so far. A layer with a blend mode shows what is under
    /// it too, so its own colours are changed, before it is laid on: a blue
    /// shadow turned green, not the wood it falls on.
    pub(super) fn lay_changed(&mut self, chain: &[Input]) {
        let Some((base, clipped)) = chain.split_first() else {
            return;
        };
        if !base.lays() && !base.stencil {
            // Clipped to a Colour change.
            self.lay_one(base);
            for input in clipped {
                if input.changes_colours() {
                    self.change(input, None);
                } else {
                    self.lay_one(input);
                }
            }
            return;
        }
        let shows = base.visible && base.opacity() > 0.0;
        self.base = if shows { base.pixels() } else { None };
        self.base_opacity = base.opacity();
        let Some(pixels) = self.base.clone() else {
            return;
        };
        if base.blend != Blend::Normal {
            let mut own = MixState::new();
            lay_all(&mut own.out, &pixels, |_| 1.0, Blend::Normal);
            for input in clipped.iter().filter(|i| i.changes_colours()) {
                own.change(input, None);
            }
            if base.lays() {
                let own = Pixels::Mixed(Arc::new(own.out));
                lay_all(&mut self.out, &own, |_| base.opacity(), base.blend);
            }
            for input in clipped.iter().filter(|i| i.lays()) {
                self.lay_one(input);
            }
            return;
        }
        // What the others have in each texel: less and less as more is laid
        // over it.
        let mut others = self.out.clone();
        if base.lays() {
            let opacity = base.opacity();
            lay_all(&mut self.out, &pixels, |_| opacity, Blend::Normal);
            for (i, other) in others.iter_mut().enumerate() {
                *other *= 1.0 - pixels.covers(i) * opacity;
            }
        }
        for input in clipped {
            if input.changes_colours() {
                self.change(input, Some(&others));
            } else if input.lays() && input.visible {
                let opacity = input.opacity() * base.opacity();
                let Some(over) = input.pixels().filter(|_| opacity > 0.0) else {
                    continue;
                };
                let through = |i: usize| opacity * pixels.covers(i);
                lay_all(&mut self.out, &over, through, input.blend);
                for (i, other) in others.iter_mut().enumerate() {
                    *other *= 1.0 - over.covers(i) * through(i);
                }
            }
        }
    }
}

/// Changes the colour of each texel of `out`, or of the `share` of it that is
/// to change, as much as `strength` says of its place, into what it
/// `becomes`.
#[inline]
fn change_each(
    out: &mut [Vec4],
    share: impl Fn(Vec4, usize) -> Vec4,
    strength: impl Fn(usize) -> f32,
    becomes: impl Fn(Vec4) -> Vec4,
) {
    let mut last = (Vec4::ZERO, Vec4::ZERO);
    for (i, out) in out.iter_mut().enumerate() {
        let part = share(*out, i);
        if part.w <= 1e-4 {
            continue;
        }
        let colour = if part.w == 1.0 { part } else { part / part.w };
        // (Flat paint is the same colour again and again.)
        if colour != last.0 {
            last = (colour, becomes(colour));
        }
        *out += (last.1 - colour) * (part.w * strength(i));
    }
}

/// What `colour` (0 to 255, its fourth number 1) becomes, mixed with what it
/// was by `blend`.
#[inline]
fn changed(table: &Table, colour: Vec4, blend: Blend) -> Vec4 {
    let to = table.read(colour);
    if blend == Blend::Normal {
        return to;
    }
    let level = |c: Vec4| (c.truncate() / 255.0).to_array();
    let mixed = blend.mix(level(to), level(colour));
    (glam::Vec3::from(mixed) * 255.0).extend(1.0)
}

#[cfg(test)]
mod tests;
