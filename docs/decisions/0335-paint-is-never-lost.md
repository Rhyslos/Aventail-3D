# 0335. Paint is never lost

- **Status:** Accepted
- **Date:** 2026-12-26

Changes how a texture's size is changed ([0191](0191-texture-size-without-blur.md)) and how paint follows moved UVs ([0189](0189-paint-follows-the-model.md)), and does what [0178](0178-textures-on-materials.md) left for later: paint comes along with a renamed material.

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) found six ways to lose paint, or get paint nobody laid, without a word said:

- **R1.** A stroke gave the project the whole texture set back as it was when the stroke began. A layer that finished being made meanwhile (light and shade, a gradient, a smart mask, a material) went blank for good.
- **R6.** Paint belongs to a material by its name, so renaming a painted material left the model bare.
- **R4.** At a new texture size a whole layer was painted again from its strokes when those gave 99% of it. The other 1% was lost: parts hidden while painting got paint, small details that had been moved went.
- **R5, R18.** Blur, Blend and Smudge counted the nothing beside a UV piece as see-through paint, so every seam they crossed opened; and they brought in the neighbouring piece's colours.
- **R7.** UVs outside the square show the texture repeated, and take paint in the 3D view. Moved into the square, they came out bare.
- **R15.** The UV Editor couldn't paint such a piece, and didn't say so.

It matters twice over for what is planned: Unwrap History, whose versions keep the paint on its pieces ([the overhaul's round 5](../plans/painter-overhaul.md)) build on paint that follows without loss.

## Decision

- **A stroke changes its own layer and nothing else** (`brushing::own_layer`). Each frame it puts only the painted layer's picture, channels or mask into the texture set as it is then. If that layer is gone or changed under it, the stroke stops and the status bar says so.
- **A renamed material keeps its paint** (`Command::RenameMaterial`), in the same undo step:
  - Nothing else has the old name: the paint moves to the new one.
  - Something else has it: that keeps the paint, and the renamed material gets a copy. Renaming to stop two objects sharing paint works as before, and now starts from the paint so far.
  - **The new name is painted already: ask.** *Keep its own paint* (the main button, Enter) gives it the nearest free name; *Share that paint* gives it the name typed and shows that painting, its own kept under the old name; *Cancel* (Esc). Two paintings are never merged and neither is thrown away.
  - The status bar says what became of the paint, and names the shapes that show it too.
- **A new texture size goes texel by texel.** The strokes are painted again at the old size as before, and each texel is compared. Where they give what the layer shows, the new size is painted from the strokes, crisp; everywhere else that part is resized as a picture. Paint never lands where there was none.
- **Paint is read only from where there is paint to read** (`paint::reading`): resizing and moving take the texels the UV pieces cover, not the empty ones beside them, so edges stay as strong as they were. The texture goes on past its edges, as in the views and in games.
- **Blur, Blend and Smudge stay on the UV piece under them** (`paint::PieceMap`). Blending across a seam stays the job of the seam blend brush ([0294](0294-seam-blend-brush.md)).
- **Pieces outside the square** keep their paint when they are moved in or out, and can be painted, filled and picked from in the UV Editor, where they lie.
- **The undo memory counts all of it** (R10): a stroke with four realism channels was counted as a third of what it keeps, so the limit in Settings could be passed threefold.
- The file format stays 117: nothing new is saved.

## Consequences

- Strokes seen straight from the camera (the Camera alignment) and spattered ones often don't come back texel for texel, and those texels are now resized as a picture: a little softer than before when enlarging, but never wrong. Wrap, Planar and UV strokes come back almost whole.
- Blur no longer softens the difference between two sides of a seam. It never did that well: it opened the seam.
- Scripts have no way to rename a material today; one added later goes through the same command.
- Not cured here: a new size still can't be stopped once begun (R14), and paint of deleted objects stays in the file (R16). Both are for round 3.
