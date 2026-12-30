# 0361. Big dabs on heavy models don't stop the window

- **Status:** Accepted
- **Date:** 2026-12-30

Adds to [0188](0188-speed-with-big-textures.md), [0333](0333-even-strokes.md) and [0338](0338-quick-strokes-big-paintings.md). Changes nothing about how paint looks.

## Problem

On a ball of 200 000 triangles under a 4096-pixel texture, the window stood still as the pen touched down and again as it was lifted. The heavy check at the end of the painter's overhaul (28 December 2026) had 14 painting rows over their limits. What took the time, found with a profiler:

- **The surface was laid out flat again for every dab.** A 60-point brush on that ball reaches half of its triangles, a 200-point one all of them.
- **Every texel under a dab was looked at, one by one,** also where the stroke already had all the paint it could take, and where a leaf's picture is empty. The last dab of a stroke often changes hardly anything, but cost nearly as much as the first.
- **A stencil was read for every texel, at every dab.**
- **All of it was done in the frame that brought the dab,** the last ones in the frame of the release.

## Options

1. **Raise the limits.** Never.
2. **Paint coarsely first and exactly later.** Quick, but the paint would change after it is laid.
3. **Leave out work that can't change anything, and do the rest beside the window** (chosen).

## Decision

**Less work, with the same paint to the byte:**

- A triangle that has had all it can take of a stroke is left out of the stroke's later dabs, before they are worked out. How much a texel takes, by how it is turned and what hides it, is the same for a whole stroke, so only a stronger dab adds to it. The same goes for blocks of texels, and for triangles under a stencil whose pixels are wider than a texel.
- Where a triangle surely lies in the dab's full part, in sight, and under one colour of the stencil if there is one, it is filled without looking at each texel. A triangle bigger than 48 texels is looked at in blocks of 32, so models of few big triangles gain as much.
- Where a tip's picture is surely empty, the triangle is skipped.
- How the triangles of a dense shape fold over onto each other is kept for the next dabs and strokes (shapes of up to a million triangles, 40 bytes each).
- A dab's triangles are made ready on all of the processor's cores, and its rows are shared out in more parts than there are cores, so that none stands idle beside a busier one.

**The rest beside the window:**

- The stroke's canvases go to a thread with the dabs a frame brought. A frame waits **30 ms** for them, so ordinary strokes show in the same frame as before. What takes longer shows in the first frame after it is done; frames wait only 10 ms for paint that is late already, and 4 ms once the stroke is let go of. Dabs found meanwhile are laid after, in order.
- **A stroke that was let go of** ends when its last paint is there. Anything but moving the pointer (a press, a key, the wheel) first waits for it. So undo takes back the whole stroke, in one step.
- The seam blend brush, strokes in the UV Editor, and fills stay as they were. Lines and shapes had a thread of their own already.

**The heavy check times both:** how long a frame takes, and how long until the paint is there. The new rows have the limits the old ones had.

**Pictures made in code** (the leaf, the chip, the bark …) are made on a thread as the app starts. They were made on the interface thread when Sculpt or Paint mode first showed them, and there are 15 of them instead of 7 since [0349](0349-better-brushes.md).

## Consequences

- On a slow computer the paint of a very big dab can lag behind the pointer. The window doesn't stop.
- What is sure of a triangle must be sure. A test paints 160 random strokes (shapes, views, brushes, stencils, locks) both ways, looking at every texel and not, and compares every byte.
- Whoever adds something that changes how much paint a texel takes from one dab to the next must keep it out of `Spent` (`crates/paint/src/stroke/sure.rs`).
- A stencil with much fine detail still has to be read once for every texel under the first dab.
