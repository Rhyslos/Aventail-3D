# 0336. What stands in front blocks the brush

- **Status:** Accepted
- **Date:** 2026-12-26

## Problem

A stroke knew only the object it began on. Painting across a cube with a small block in front of it laid paint on the cube behind the block, unseen until the block was moved (R13 in the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)). And a press on some things that lie over the view, such as the gaps in the look row, went through to the model behind (B22).

## Decision

- **Everything shown with a surface blocks the brush**, whatever it is and whether it can be painted or not: the middle of the brush, and each texel under its rim. The depth picture a stroke asks (`paint::DepthMap::among`) now holds the other shapes too.
- **What doesn't block:** hidden objects and polygons, and what is drawn only as lines (cutters, lattice cages, curves).
- **Paint through** and views that show shapes as wires paint through other objects as well, as they do through the shape itself. That is how to paint behind something without hiding it.
- **Mirror painting's other side** isn't blocked by other objects: it can lie where the camera can't look at all.
- **No press on anything lying over the view paints.** A button, a row, a window or a list in front of the view keeps its press, gaps between buttons included. A press on the bare view beside an open list still closes the list and paints, as it did.
- No keys or mouse actions.

## Consequences

- To paint a table under a cup, hide the cup, or tick Paint through.
- The depth picture is made once for a view and kept until the camera or a shape changes: 5 ms with 20 000 polygons in front, 19 ms with 131 000, at the start of a stroke only.
