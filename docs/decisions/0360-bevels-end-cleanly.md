# 0360. Bevels end cleanly

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on [0040](0040-bevel.md), [0085](0085-bevel-control.md) and [0141](0141-improved-bevel.md) (bevels), and [0156](0156-game-bevel.md) (plain edges between bevelled ones).

## Problem

The project lead bevelled the upright edges of a shape whose flat side has edges running across it, and found thin triangles left at both ends of every bevel, inside and outside the corner, to clean up by hand each time.

Where a lone bevelled edge ended at a point and the side beyond it was a single polygon, that polygon took the bevel's end, as it should. With two or more polygons there, the old corner point stayed, because the edges across the side still ended at it, and a polygon filled the space between it and the bevel's end. On an outward corner the point stuck out past the bevel as a spike, with the filling polygon folded back under it. On an inward corner a thin flat polygon was left.

## Options

1. **The edges across the side end on the bevel (chosen).** The point goes, and the side's polygons share the bevel's end between them. This is what cleaning up by hand comes to.
2. *Slide those edges too*, and fill the space with one polygon. No spike, but still a thin many-sided polygon at every end.
3. *Join the side's polygons into one.* Clean, but it takes away edges that were put there on purpose.

## Decision

- **Which bevel point an edge across the side goes to** is decided by how far round the side it lies: an edge halfway round goes to the middle of the bevel's end. Several edges keep their order. No points and no polygons are added besides the bevel's own strips.
- **With an odd number of segments** there is no middle point, so an edge down the middle goes to one of the two nearest, and leans a little.
- **Only where the side is flat,** to within 25 degrees. Where a bevel stops partway along a sharp edge, the point is a corner of the shape and stays, as before.
- **Stop at neighbours** counts those edges too: a wide bevel doesn't cut past their far ends.
- **Between several bevelled edges**, plain edges now slide out of the corner in the Bevel tool as they did in Live bevel (0156).
- **Weld points leaves two points apart where joining them would make a polygon touch itself.** Such a polygon was dropped, and left a hole.
- **Bevels already in projects keep their shape** (`BevelOptions::clean_ends`, off for those) until one of their settings is changed, as in 0141. Projects are saved in file format 126.
- **Live bevel** is worked out anew each time and has no recorded edits after it that count on its points, so it ends cleanly at once, in older projects too (as 0156 did).

## Measured

4,000 random bevels of random edges on every ready-made shape, compared by how many edges came out with a hole beside them, shared by three polygons or facing the wrong way: 505 bevels had any, where 1,182 had before, and none came out worse. With the standard settings for stopping and welding, 194 of 1,540, where 491 had.

## Consequences

- A bevelled part no longer needs cleaning up at its ends.
- A side's polygons beside a bevel have more corners than before: they take the bevel's end points between them, as a single polygon always did.
- The Groove tool keeps its bevel as it was.
