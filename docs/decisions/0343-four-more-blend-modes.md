# 0343. Four more blend modes

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

The painter had eight ways to mix a layer. Hand painters' write-ups finish with a copy on Soft light, and glints and single-sided shading want the others (M13 in the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)).

## Decision

- **Soft light, Darken, Lighten and Colour dodge**, by the formulas of the W3C's *Compositing and Blending*, which the other eight follow already. A test works each formula out on its own and compares the two over the whole range, to within half a level.
- **One sum for all** ([0334](0334-paint-has-one-colour-everywhere.md)): the views, the UV Editor, previews, colour picking, merging and the export all mix through `Blend::mix`, so they agree.
- **New numbers at the end** (8 to 11) in files: project format 119, so that an older app says the file is from a newer one instead of mixing the layer wrongly.
- **The list groups what does alike:** Normal; darker (Darken, Multiply, Subtract); lighter (Lighten, Screen, Colour dodge, Add); contrast (Overlay, Soft light); colour (Colour, Hue).

## Consequences

- Soft light here is the W3C's. Some programs use an older formula that differs by a few levels in the darks.
