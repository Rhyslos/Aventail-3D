# 0350. Clean lines and shapes

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on the straight lines of [0184](0184-brush-feel.md) and the strokes kept with a layer ([0333](0333-even-strokes.md)). Ctrl + wheel for the number of copies follows [0048](0048-ctrl-wheel-changes-a-tools-count.md).

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M4) found that Shift + click drew a line nobody could see beforehand, that it left a dot once the view had been turned, and that there was no way to paint a clean rectangle, circle or outline: planks, panels, bands, rivets and badges had to be drawn by hand.

## Options

**What the preview is.** An outline of the line or shape is quick to draw but says little of a soft or grainy brush. So the preview is the paint itself (chosen): a stroke laid on a copy of its layer that only the views show. Laying it hands over that very paint, so what was shown is what is laid.

**What level and upright mean.** Tried on a door seen straight on and aslant, a leaning door, a chest, a shield and a ball, each with a star of lines both ways (*Level and upright, as built against the view*, kept with the painter's pictures):

1. *As the view has it:* level and upright on the screen. On a door seen aslant, such lines cut across the planks.
2. *As the surface has it* (chosen): along the object's own axes, the two that lie most along the surface there. The lines ran along the planks on the door seen aslant and the leaning one, and along the hem on the chest's front and lid. Seen straight on, the two are the same.

On the ball and the shield there was little between them. The weak spot of the chosen way: near the top of a ball, seen almost edge-on, several ways fall together on the screen. The turned chest told little, as its place was partly hidden.

**How a shape lies on the model.** Wrapped round it like a sticker, or cast from the view like a slide projector (chosen, as planned): what is drawn is what is seen, over edges and seams. Stickers are the next milestone's.

## Decision

**Straight lines**

- **Shift held** after a stroke or a dot shows the line to the pointer as the brush will lay it. **Shift + click** paints it, and the next goes on from its end.
- **The end is a place on the object.** It holds when the view is turned, moved or zoomed, and when the object is moved. The line goes over the surface between the two places as seen now. Undo gives the end before back.
- **When it can't be painted, nothing is,** and the status bar says why: the end can't be seen, the pointer is on another object, or off the model.
- **Ctrl + Shift + click** keeps the line level, upright or at 45 degrees, whichever is nearest, and a word beside the pointer says which. On sides that face up or down they are called along and across. In the UV Editor they are the texture's own.
- A line has a dab at each end, its gaps stretched or squeezed a little to fit. A mouse's line is as wide all along; a pen's goes from how hard it pressed at the last end to how hard it presses now.

**Shapes**

- One tool in the tool row, **Shapes**, without a key: **Rectangle** (corners as round as wanted), **Ellipse**, **Polygon** (click its corners) and **Lasso**. Command search finds each.
- **Filled**, **Outline** drawn with the brush, or **Both**: the fill in the brush's colour, the outline in the second colour, one undo step.
- Drawn from corner to corner, or from the middle; with even sides if wanted; its edge as soft as wanted.
- **It waits with handles** to move, size and turn it, shown as the paint it will be, until **Enter** or **Lay it**. **Esc** drops it. The view may be turned meanwhile: the shape stays where it was put.
- **Copies in a row,** by the number or Ctrl + wheel. The row goes on with the same gap; once its end was pulled somewhere, more copies lie closer.
- On the model it is cast from the view; in the UV Editor it lies flat. It goes where a stroke goes: a layer or its mask, the realism channels, the lock, mirror painting, and it can erase.
- **Its edge is worked out, not drawn:** how much of each texel the shape covers. So it is one texel wide at any size, and runs on over UV seams.

**Kept:** each shape as numbers with its stroke (format 123). A new texture size, or going back to an unwrap, paints it again cleanly.

**Old strokes come out as before.** 960 strokes (5 tips, 4 alignments, 6 kinds of brush, through or not, on a cube and a ball, slow and fast) made with the pointer in the app before the brush milestone and after this one were the same to the byte.

**The ring on dense shapes.** A big brush on a shape of 200 000 triangles spent about 140 ms a frame on its ring alone, in code from before this milestone. From 20 000 triangles on, the ring is now worked out beside the interface, and the last one goes with the pointer meanwhile.

## Choices, each easy to change

1. **Level and upright go by the surface**, not by the view.
2. **Shapes has no key.** None was asked for.
3. **Both** takes the second colour for the outline.
4. **A shape waits** instead of being laid as the button is let go.
5. **While the pointer moves,** a line that takes over 25 ms to paint shows with fewer dabs; standing still, it is the true one. A click only ever lays the true one.

## Left out

- **Lines and shapes on vertex colours.** Shapes say so in the status bar.
- **Clone and Blend seams** show no paint beforehand, only the thin line.
- **A Painted box** in a material graph has its straight lines as before: no line shown beforehand, no locked ways, no shapes.
- **Shapes that wrap round a surface:** the next milestone's movable decals.

## Consequences

- A shape cast from the view isn't a rectangle on a wall seen aslant. Look at the wall straight on, or draw in the UV Editor.
- What another object hid from a shape isn't kept: painted again at another size, it can come out where that object stood in front.
- Before it is laid on an object with no paint of its own yet, a shape shows on that object alone, though others share the standard material. (Mended in the overhaul's last round; at first it showed on all of them.)
- Paint goes about a texel past the edge of a UV piece, as strokes do. So a circle over a cube's edges covered 4% more at 128 pixels than at 1024, 3.3% more at 256 and 0.9% more at 512. On one flat side it was the same within 0.03%.
- Realism channels are still resized as pictures.
- Nobody has tried it with a real pen, or on a real graphics card.

## What it costs

Measured in the heavy painting check with 4096 px, 20 layers, two cores and no graphics card. The limits for lines and for shapes as big as the model were set **after** measuring.

| Lines | On a cube | On 200 000 triangles | Allowed |
| --- | --- | --- | --- |
| 40 points wide: painted while the pointer moves | 77 ms | 184 ms | 300 ms |
| The true one there once the pointer stands still | 229 ms | 443 ms | 700 ms |
| 200 points wide: painted while the pointer moves | 335 ms | 510 ms | 800 ms |
| The true one there once the pointer stands still | 611 ms | 898 ms | 1400 ms |
| Slowest frame meanwhile | 19 ms | 19 ms | 50 ms |

| Shapes | On a cube | On 200 000 triangles | Allowed |
| --- | --- | --- | --- |
| A third as wide as the model: slowest frame | 19 ms | 33 ms | 50 ms |
| As big as the model: slowest frame | 52 ms | 42 ms | 150 ms |
| Laid | 33 ms | 16 ms | 500 ms |
| Undone | 75 ms | 71 ms | 150 ms |

A thin line follows the pointer in every frame; the paint comes after it by the times above.
