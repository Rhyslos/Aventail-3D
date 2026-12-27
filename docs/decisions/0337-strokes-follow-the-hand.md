# 0337. Strokes that follow the hand

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) found brushes that didn't do what the hand did (B3 to B6, B8 to B12, B15, B17, B18, B24, B25):

- **Smudge wiped:** it carried one colour, so five passes over stripes left a plain bar.
- **Blend and Blur** worked in texels, so at 2048 pixels they hardly did anything, whatever the brush's size; Blend read every third texel only and left a weave.
- **Edges and thin strokes** were decided by each texel's middle: hard edges had steps, and a brush thinner than a texel painted dashes.
- **Weak paint stopped short of its colour**, because each stroke's change was rounded to a whole level: at 5% flow, up to 9 levels short for ever.
- **Chalk's and Dry brush's grain** was two texels wide, so at 1024 and up it was gone or dust.
- **Fast strokes** used only the last place the mouse was in each picture, and came out as straight pieces.
- **Smoothing** left the stroke up to 60 points short of where the hand let go.
- **Pens:** a stroke could end in a full-size blob or a tap come out tiny, because the pressure read belonged to another moment; and a pen lying near the tablet made the mouse paint at a tenth of its size. The pen's tilt was read and never used.
- **A projected picture** was read pixel by pixel: blocky when enlarged, full of patterns when shrunk.
- **Paint showed one picture after the mouse.**
- **A kept brush** forgot its pressure curve, and taking up one that comes with the app turned the pen's pressure back on.

## Decision

**What lies under a dab, in the dab's own frame.** Smudge, Blend and Blur gather it on a small picture as wide as the brush (`paint::stroke::effects`), at most 64 cells across. So they do the same on every texture size, go with the brush's size, and on the model work across UV seams. In the UV Editor, and with Alignment UV, each UV piece has a picture of its own, as [0335](0335-paint-is-never-lost.md) has it.

- **Smudge** carries that picture along and mixes it with what comes under it. **Flow** is how long it holds on to what it carries. The first dab only takes up; a click changes nothing.
- **Blur** softens over a tenth of the brush's radius, **Blend** over a quarter (and never less than about a texel), each place once a stroke. They read the average of every texel, so they add no pattern.

**Edges as wide as a texel at least.** A hard edge falls over one texel, and a brush thinner than a texel lays as much less.

**Weak paint moves some texels by a whole level** where the change is too small for all of them: as many as make it up on average, others each stroke. Nothing is random: it goes by the texel and the stroke's own number.

**Grain belongs to the shape** (`paint::grain`): a noise through the object's own space, about a sixth of the brush's radius wide, in steps of two so that brushes of about the same size share the same paper, and never under two texels. It is the same on both sides of each axis, so mirror painting matches. Chalk catches on it.

**Dry brush runs dry along the stroke.** Each of its bristles skips and picks up again by how far the stroke has gone, measured in the brush's radius, so its streaks and gaps are many times longer along the stroke than across it, on bends and at every texture size. (With the grain the gaps came out as blocks.) Bristles get places and widths of their own each stroke.

**The hand** (`ui::viewport::brush::hand`):

- Every place the pointer was counts, in order. Places more than 6 points apart are joined by a bend that leaves each the way it came; corners stay corners.
- A stroke belongs to whichever began it. A pen's is one where the tablet told of pressure, or the system's touch did. If the pen is near and its pressure hasn't come yet, the press waits one picture to tell. The pen keeps its last pressure until the stroke ends.
- The app reads every state the tablet kept since the last picture and shares them out over the places the pointer went to. A tap is as strong as it was pressed at most; a pen standing still and pressed harder paints more.
- **Tilt:** Bristle and Dry brush press the bristles on the side the pen leans to and lift those on the other, from about 36° over; Dry brush also skips more. A pen held as for writing paints as an upright one.
- **Smoothing** goes on to the pointer when the button is let go. Meanwhile the brush is drawn where it paints, with its string to the pointer.
- The brush is read and its paint laid **before** the views are drawn, where they were last drawn, so it shows in the same picture. All a picture's places are laid together, as one change.

**A projected picture** is read between its pixels, from smaller copies where a texel covers more than one.

**Kept brushes** remember the pressure curves. The brushes that come with the app leave the pen's settings alone. A card is lit only when the alignment and the pen's settings are its own too.

**Old strokes stay as they were painted.** All of this goes by a third way of laying strokes (`Laying::Fine`), kept with each stroke with its grain, its number and the pen's lean (project format 118). A test holds strokes of the two older ways to what the code before this gave.

No new keys, mouse actions or settings.

## Choices, each easy to change

1. **How far Blur and Blend soften:** 10% and 25% of the radius.
2. **Grain without a setting of its own.** The review suggested one; round 7 (better brushes) is the place for it.
3. **What tilt does,** and that it starts only from about 36°.
4. **The built-in brushes leave the pen alone.** They used to turn pressure on size on.
5. **Smudge works across seams on the model** now, as it goes by the surface.

## Consequences

- Clone still copies on the texture, and Smudge and Clone still don't mirror.
- Chalk looks rougher at 1024 pixels and up than it did, and a little softer at 512. Dry brush has more and finer hairs, with clean gaps instead of dust.
- A mouse pressed while a pen lies near the tablet starts painting one picture later.
- Nobody has tried this with a real pen yet: the tablet's part is Windows code, tested up to where the tablet hands over its readings.
