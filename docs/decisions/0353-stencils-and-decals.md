# 0353. Stencils, and decals that can still be moved

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on projection ([0186](0186-effect-brushes-projection-clone.md)), dabs laid along the surface ([0333](0333-even-strokes.md)), layers made from their settings ([0194](0194-gradient-fills.md)) and the handles of clean shapes ([0350](0350-clean-lines-and-shapes.md)).

## Problem

The project lead asked for stencils. The shelf had a tab of that name, but it only held the projection brush's picture, which paints its own colours. The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M5) found that this picture could be placed only by typing numbers and not turned at all, and that a label or a crest, once painted, could never be moved again.

## Options

**How the picture is placed.** The project lead chose the first of each pair on 28 December 2026:

1. A button, **Move, turn, size**, takes out the handles a shape has, and the brush waits meanwhile (chosen). Or hold S and drag, as Substance Painter does: S is the Scale tool here, and holding a key is awkward with a pen.
2. A decal's handles show whenever its layer is chosen (chosen). Or only after a button.

**How a decal lies on the model.**

1. *Cast from the view*, as projection and shapes are: it stretches on surfaces turned away, and moving it would mean aiming the view again.
2. *Wrapped*: the surface round its middle is laid out flat, as a dab laid along the surface is, and the picture read from that (chosen). It bends over edges and round curves and keeps its size.

Wrapping goes only where the surface goes on, so on a crate built of separate planks a label would stay on one. For that a decal can be **laid across** instead: flat over gaps, stopping where the surface turns away.

## Decision

**One picture over the views** serves projection and stencils, with one place. It can be turned now.

**Stencils**

- **Paint through a picture**, in the Paint tab's **Stencil** section, the shelf's Stencils tab and command search. Light parts let the paint through and dark parts stop it, greys in between. See-through parts and everything beside the picture stop it. **Turned round** swaps light and dark.
- Every brush goes through it, and so do straight lines, clean shapes, masks and the realism channels. The polygon fill, the bucket and vertex colours don't.
- The stencil is part of a stroke, as the view is: each texel takes as much of the stroke as the picture lets through where that texel is seen.

**Moving the picture:** drag it, its corners, or the round knob above it. **Enter**, **Esc** or the button again: done. The handles are out by themselves when a picture has just been chosen, and it then fits the view.

**Decals**

- **A decal is a layer** (`Layer::decal`), one to a layer: its picture, the object, its place, facing and turn in the object's own space, and its size in centimetres. Its pixels are made from those, as a gradient's are, and made again when the shape, the unwrap or the texture's size changes. Opacity, blend modes, masks, clipping and duplicating come with being a layer.
- **+ Decal…** in the layers' ··· lays one in the middle of the view. **Lay as a decal** on the Stencils tab lays the picture over the view just where it lies.
- **Drag it** to slide it over the surface, a corner to size it, a side to stretch it, the knob to turn it. One undo step a drag; until the button is let go only the views show it. A press beside it goes to the brush. **Enter** or **Esc** puts the handles away, and choosing its layer brings them back.
- What stands upright stays upright as it slides round a shape.
- **On a stretched object** it isn't stretched when it is laid; stretch the object after, and it goes along, as paint does.

**Kept** in project format 125, each picture once, however many decals show it, at most 2048 pixels across.

**Old paintings and strokes are not touched.** A stroke without a stencil goes the way it went.

## Left out

- **Several decals on one layer**, and handles in the UV Editor: a decal is moved on the model.
- **A decal over two materials:** it is cut where the other material begins, since each has its own texture.
- **A stencil kept with its strokes.** Paint laid through one is resized as a picture where it isn't what the bare stroke would give.
- **Moving the picture in the UV Editor,** where it covers the whole texture square, as projection's always did.
- **A picture for projection and another as a stencil at once.**
- **Decals in saved styles and materials** (preset files), and in vertex colours.

## Consequences

- With a decal's layer chosen, a press on the decal moves it instead of painting on it.
- When the shape under a decal moves away, the decal lies on the nearest place, which may not be where one would have put it.
- Copied to another material, a decal becomes plain paint.
- An older app can't open format 125, as with every new format.
