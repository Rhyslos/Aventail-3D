# 0354. Paint only here: strokes that stay on a piece, a part or the selection

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on trim rows ([0202](0202-paint-trim-sheets-live.md)), which keep a stroke to one strip of the texture, and on mirror painting ([0187](0187-mirror-painting.md)).

## Problem

A stroke along a strap also landed on the wood beside it. The way round was a black mask on every layer, filled polygon by polygon, or clipping. The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M6) asked for a way to say "only here".

## Options

1. **A list in the Paint tab** (chosen by the project lead on 28 December 2026).
2. **A button in the brush bar:** quicker to reach, but that bar is full already in a small window.

## Decision

**Stay on**, under **Paint on** in the Paint tab, for the brushes, the fill tools and the Shapes tool:

- **Everything** (the standard): as before.
- **This UV piece:** the piece the stroke begins on.
- **This part:** the polygons that hang together with the one it begins on, point by point, such as one plank of a crate built as one object.
- **Selected polygons:** what is selected in the Polygons mode, which stays selected on the Paint page. With none selected nothing is painted, and the status bar says why.

**It is a rule about texels, not triangles.** A texel belongs to the triangle its middle lies on. One that only an edge runs through belongs to the area too, unless its middle lies on something else. So paint ends exactly where the area does, also between two polygons of one UV piece, and pieces lying on each other on the texture can each be painted.

**With mirror painting** the other side stays on its own piece or part.

**A stroke doesn't keep what it stayed on.** When the texture's size changes, the paint is painted again wherever that gives what is there, and resized as a picture where it doesn't ([0335](0335-paint-is-never-lost.md)), as for stencils.

## Consequences

- The first stroke on a shape has to find its pieces or parts, once until the shape changes. On heavy shapes that is measured at the end of this phase.
- Two objects sharing a texture and lying on the same place of it still show each other's paint: that is what sharing a place means.
- Vertex colours don't have the list. They belong to corners, not to a texture.
