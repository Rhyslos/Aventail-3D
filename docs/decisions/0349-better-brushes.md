# 0349. Better brushes: flat ones, pictures as tips, dabs that vary

- **Status:** Accepted
- **Date:** 2026-12-27

Does what [0184](0184-brush-feel.md) and [0185](0185-brush-bar-and-tips.md) promised (turning the brush with Ctrl + left drag), what [0308](0308-sculpt-pens-strokes-alphas.md) left for the first picture tip (sharing sculpting's pictures), and the grain setting [0337](0337-strokes-follow-the-hand.md) left for later.

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M3) found that every brush was round, in one of five shapes drawn in code, and laid the same dab again and again. Leaves, chips, rivets, cloth and the plain flat strokes hand-painted textures are blocked in with had to be painted by hand, one by one.

## Options

**Where a moved dab goes.** Dabs scattered beside the stroke must still lie on the shape, whole and unstretched.

1. *Throw it at the shape from the camera* at its new spot on screen. Simple, but on a turned side the scatter is squeezed, and round an outline it misses.
2. *Lay out the surface round the stroke wide enough to reach it.* The right place, but the work grows with the square of how far dabs scatter.
3. *Walk there* (chosen): from the stroke straight on along the surface, over each edge as over a fold in paper. The right place, for next to nothing, however far.

**Whether to keep each dab as it came out, or what it came from.** Kept as they came out, dabs need their own angle, size and colour each. Kept as they were before varying, with the brush's settings (chosen), a stroke is as small as before, and the same dabs come out again because each is worked out from the stroke's number and its own.

**Dabs in different colours.** A stroke doesn't pile up: each spot keeps the strongest dab. With one colour that is right; with several it left jagged edges where a later leaf met an earlier one. So a stroke whose colours vary keeps its own colour at each spot, and the last dab lies on top.

## Decision

**A brush has a form** (`paint::Form`), whatever its tip:

- **Roundness** lowers the tip: 20% is a flat brush. **Angle** turns it.
- **Turns** says where the tip's top points: **With the stroke** (the standard, so a flat brush paints as wide as it is), **Stays as it is** (up the view: thick and thin lines, as with a broad pen), or **With the pen** (where the pen leans; with a mouse, with the stroke). Bristle and Dry brush always followed the stroke; it is one setting for every tip now.
- **Varies from dab to dab:** size, angle, place, strength, hue, saturation and lightness, each 0 as standard. Size and strength only go down from the brush's own, so the ring shows the largest dab. Colours change as a Colour change layer's do ([0348](0348-colour-change-layers.md)), so none goes flat.
- **Grain** for Chalk and Dry brush: how coarse, and how much of it shows.

**Two tips more:** **Square**, and **Picture**.

**A picture as a tip** is one of sculpting's alphas, in the same library: what is added in one mode is there in the other. White lays paint, black none. It lies on the surface as the dab does, so it runs on across UV seams and is never blurred there. Small pictures are drawn out along smooth curves first, and read from smaller copies where a texel covers more than one of their pixels. Hardness under 100% fades it towards its rim.

- Eight shapes made in code join sculpting's seven: Leaf, Chip, Rivet, Crack, Grass, Weave, Splatter and Stipple.
- The shelf's **Tips** tab shows them all, with **Add…** for one's own.
- Taking up a picture from a round brush sets its dabs apart, or they would run into a line.

**Ctrl + left drag up and down turns the brush.** The drag does one thing, by which way it sets off: sideways still changes the flow. The angle shows beside the brush. The project lead chose this drag in the painter's first plan, and again on 26 December.

**The ring is the brush's own outline** on the surface, worked out as the paint is; a picture's is drawn round it without its hollows. Before a stroke has a way, it lies the way the mouse goes.

**Everything works the same** with the mouse and a pen, mirror painting (the other side is a true mirror image), masks, the lock, the eraser, the UV Editor, a Painted box, and the realism channels. Smudge, Blur and Blend take the tip's shape; what a smudge carries stays in one piece, so its dabs vary only in angle and strength.

**The shelf has 14 brushes that lay paint** and the 7 that change it. New: Block-in, Flat, Soft shading, Edges, Splatter (in Spatter's place), Chips, Leaves, Rivets and Fabric. Each card shows a stroke painted with the brush itself. Grass, cracks, stipple and the rest are one click away on the Tips tab, so the shelf stays short enough to look over.

**The brush turns steadily.** A mouse goes in steps of whole pixels, so its way jumps about, and a wide flat brush left notches along every curve. Square, flattened and picture tips turn over about half the brush's radius instead of at once. Bristle and Dry brush turn as they did.

**Kept:** with each stroke its form, with the project each picture used once (format 122), in a kept brush everything (one from before opens as the plain brush it was), and in a brush file the person's own pictures too (preset format 3, only for files that need it).

**Old strokes, and brushes with nothing of this set, come out as before to the pixel:** they go the way they went, and a test holds them to it.

## Choices, each easy to change

1. **Fourteen ready brushes.** Splatter replaces Spatter on the shelf; the Spatter shape is still in the Shape list.
2. **A drag turns or changes the flow, never both.**
3. **With the stroke is the standard way to turn.**
4. **Size and strength only go down.**
5. **A picture taken out of the library** leaves the strokes painted with it alone. Brushes kept with it paint round, and the status bar names them.

## Left out

- **Dropping a picture file on the window.** The app takes no dropped files at all yet; it is a piece of work of its own, for every kind of file.
- **Turning with a pen's own twist.** Few pens tell it, and the app doesn't read it.
- **Vertex colours** take no notice of the brush's form, as they never did of its tip.
- **Fabric is a strip,** woven band by band. On the outside of a tight bend the bands open a little. To cover an area evenly, use a material layer.

## Consequences

- `paint` depends on `sculpt` (both layer 1) for the pictures.
- A stamp over a box's corner has a fold where the two ways round the corner meet, as before.
- Nobody has tried it with a real pen, or on a real graphics card.

## What it costs

Measured with 4096 px, 20 layers, two cores and no graphics card:

| Brush | First dab | Slowest frame | Average frame | Allowed |
| --- | --- | --- | --- | --- |
| Hard round, 60 points | 168 ms | 41 ms | 10 ms | 250 / 100 ms |
| A leaf of 200 points, one after another | 288 ms | 1 ms | 1 ms | 500 / 250 ms |
| The same, 10% apart | 273 ms | 151 ms | 11 ms | 500 / 250 ms |
| Leaves of 60 points, scattered, in many colours | 99 ms | 127 ms | 13 ms | 250 / 200 ms |

A round brush of 200 points takes 227 ms for its first dab. The slowest
frames are those that lay a whole new leaf: most of the time goes to mixing
the layers under it, not to the picture.
