# 0356. Touching up a smart mask by hand

- **Status:** Accepted
- **Date:** 2026-12-28

Changes one thing in [0195](0195-smart-masks.md), which said a smart mask isn't painted on. Builds on painted masks ([0182](0182-masks-and-polygon-fill.md)).

## Problem

A smart mask is made from the shape: its edges, creases, height. One wrong highlight could only be painted over from above, and a stroke with the smart mask chosen went on the layer instead of the mask, without a word (M9 of the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)).

## Options

1. **Paint on it as on any mask,** once its picture is chosen in Paint layers (chosen by the project lead on 28 December 2026).
2. A **Touch up** button to press first.

## Decision

- **A smart mask has two halves:** what is made from its settings, and what was painted on it, laid over that. Strokes change only the second, so they stay when the mask is made again: another slider, another kind, a changed shape, a new unwrap, another texture size.
- **White shows the layer, black hides it,** as on any mask, and **Invert mask** turns the two together. **The eraser** takes a touch-up away and the made mask shows again.
- **Clear touch-ups**, under the mask's settings, takes them all away in one step.
- The layer's line in the list says **smart mask, touched up**.
- Touch-ups move with their polygons when UVs change, as all paint does, while the made half is made anew.
- Both halves are saved (format 127).

## Consequences

- With a smart mask's picture chosen, a stroke now changes the mask. To paint on the layer, choose the layer.
- Smudge, blur and the other brushes that change paint work on the touch-ups only, not on the made half.
- Presets keep a smart mask's settings, not its touch-ups, which belong to one shape.
