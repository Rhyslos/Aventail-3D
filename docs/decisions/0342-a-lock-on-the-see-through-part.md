# 0342. A lock on a layer's see-through part

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

Recolouring a painted detail meant painting round its soft edges, or an extra layer clipped to it, which can't change a soft edge in place (M8 in the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)).

## Decision

- **Lock see-through part**, a switch among a paint layer's settings (`Layer::locked`). Strokes, polygon fills and the bucket then change the colours of what is painted there, never how much is there.
- **The colour mixes as on opaque paint** (`StrokeCanvas::lock`): half flow over a texel that is only a tenth there moves it half way to the brush's colour. The usual sum would have taken it nearly all the way.
- **Every brush:** Smudge, Blur, Blend, Hue shift, Clone, Projection and Seam blend move colours and leave the rest. The eraser does nothing and says so; so does a stroke that met no paint at all.
- **A layer's roughness, metal, glow and height are pictures of their own**, each keeping its own see-through part. Its mask isn't locked.
- **Each stroke remembers that it was locked** (`StrokeRecord::locked`), so that a new texture size paints it again as it was.
- **Saved** with the layer and its strokes (project format 119, with [0343](0343-four-more-blend-modes.md)). Older files open with nothing locked. A preset is kept unlocked, as it holds no paint.
- Merging down keeps the lower layer's lock.
- Not on fills, groups and layers made from their settings: no stroke lands on them.

No key for it.

## Consequences

- To give paint that is there its first roughness, unlock the layer: with nothing in that channel yet there is nothing for a locked stroke to change.
