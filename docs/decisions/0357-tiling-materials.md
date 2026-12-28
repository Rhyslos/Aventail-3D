# 0357. Painting a texture that tiles

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on painting flat in the UV Editor ([0180](0180-painting-in-the-uv-editor.md)) and on the wrapping dabs of Painted boxes ([0282](0282-painted-box.md)). Makes one exception to paint that follows the model ([0189](0189-paint-follows-the-model.md)).

## Problem

A floor or a wall repeats one texture. Painted on the Paint page, a stroke stopped at the texture's edge and at the UV pieces, so a seam showed where it repeated. Strokes that go on at the other side existed only in the Material page's Painted box, which has no layers (M10 of the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)).

## Options

1. A **Tile** button in the UV Editor.
2. **A setting on the material**, in Paint layers, that stays on for it. The project lead chose this one on 28 December 2026: "i think perhaps a material setting is better".

## Decision

**Tiling texture** is a tick beside the material's name in Paint layers. It is off as standard, saved with the project (format 127), and one undo step.

While it is on:

- **In the UV Editor, the whole texture is painted**, whatever UV pieces lie there. A stroke past one side comes in on the other. Dabs, straight lines, clean shapes, clone and the effect brushes all wrap, on every layer, on masks and in the realism channels. The fill tools fill the whole texture.
- **The texture shows three by three**, the copies dimmed. A stroke may begin in a copy.
- **The paint stays where it is when UVs change.** Scaling a floor's UVs up is how the texture comes to repeat more often. Paint that followed its polygons would shrink with them and be spoilt.
- **Strokes keep that they were painted so**, and are painted again crisply at another texture size.

Strokes on the model land as they always did. The UVs decide where, and beyond the square the texture repeats already ([0202](0202-paint-trim-sheets-live.md)).

## Left out

- Wrapping for strokes on the model across the texture's edge, where the model itself has none.
- Layers made from the shape, such as gradients and smart masks: they follow the shape, so they don't tile. A graph fill does, as its graph tiles.
- **Stay on** ([0354](0354-paint-only-here.md)) in the UV Editor: with all of the texture painted there are no pieces to stay on.
- Kept materials (preset files) don't carry the tick.

## Consequences

- On a character the tick would let paint land between its pieces, so it is off until ticked.
- Ticked after painting, it changes no paint: a seam that is there stays until it is painted over.
