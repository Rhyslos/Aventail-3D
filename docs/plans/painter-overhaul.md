# The texture painter's overhaul

Asked for by the project lead on 26 December 2026, after the whole-app review: "The texture painter, do a review and overhaul of that one next". His answers: what should get better is how the brushes feel, missing tools, and speed and reliability; the page keeps its layout and is polished; he paints with both mouse and pen. What annoyed him most was paint stretching on surfaces turned from the camera.

Three reviewers went through it: brush feel (B1 to B26), what is missing (M1 to M20), speed and reliability (R1 to R18). Two are the same in both (B19 = R2, B21 and part of R3). The findings are in [the review](../reviews/2026-12-26-texture-painter-review.md).

## Rounds, one pull request each, one after the other

| # | Round | Holds |
|---|---|---|
| 1 | Paint lands evenly on the model | Done, pull request 382: B1, B2, B7, B13, B14, B16, B23; decision 0333 |
| 2 | True colours, and no lost paint | Done, pull request 383: R1 to R7, R10, R13, R15, R18, B19 to B22, B26; decisions 0334 to 0336 |
| 3 | Strokes that follow the hand, mouse and pen | Done, pull request 384: B3 to B6, B8 to B12, B15, B17, B18, B24, B25; decision 0337 |
| 3b | Quick strokes, big paintings | Done, pull request 385: R8, R9, R11, R12, R14, R16, R17; the heavy painting check's one missed limit; the export's standard padding; decisions 0338 and 0339 |
| 4 | Layers, and hidden things made easy to find | Done, pull request 386: M1, M8, M11 to M20; decisions 0340 to 0344 |
| 5 | Unwrap History: versions of the unwrap and its paint | Built, pull request 388, see below; decisions 0346 and 0347 |
| 6 | Change colours at the end | Built, pull request 389: M2, see below; decision 0348 |
| 7 | Better brushes | Done, pull request 390: M3, see below; decision 0349 |
| 8 | Clean lines and shapes | Built, pull request 391: M4, see below; decision 0350 |
| 9 | Stencils and movable decals | Built, pull request 394: stencils (below) and M5, see below; decision 0353 |
| 10 | Smaller additions | Built, pull request 396: M6, M7, M9, M10, see below; decisions 0354 to 0357. The eyedropper on any screen, pull request 397, decision 0359. The mends found on the way and the end of the phase, pull request 398, see below; decision 0358 |

## What the project lead chose (26 December 2026)

- All four bigger tools (rounds 6 to 9) and all four smaller additions (round 10).
- **Mouse actions he said yes to:**
  - Dragging layers in the list, to reorder them or drop them into a group.
  - Alt + click on a layer's eye shows only that layer; again shows all.
  - Ctrl + Shift + click paints a line locked to level, upright or 45 degrees, beside today's Shift + click.
  - Dragging the projected picture on the view: move, turn and size.
- From the first plan, chosen then and still to come: Ctrl + left drag up and down turns the brush.
- Any other key or mouse action is asked first.

## Asked for later the same day

His words: "If it's not added, I also want stencils, the option to save a painted material and compare the unwrap layers if you change them, like a version control kind of thing."

- **Stencils** (round 9). Today the Stencils tab only holds the projection brush's picture, which paints its own colours. Missing: a stencil as a mask, a picture laid over the view that any brush paints through (light parts let paint through, dark parts stop it; turned round with a switch), placed with the same drags as the projected picture.
- **Versions** (round 5). Today: snapshots of the unwrap, taken by hand in the UV Editor (decision 0114), with outlines to compare and Restore. He wants, by his answers to questions:
  - a version kept by itself each time the unwrap changes in a big way (unwrap, pack, layout tools), beside those taken by hand;
  - a version holds the painting as it looked then as well as the unwrap;
  - two versions side by side, with what changed marked, "so you can see how the unwrap changes what's painted and where it is".
- **The name is Unwrap History**, not snapshots (his words, 26 December: "I wanna rework how the snapshots work, because the menus are confusing and also I like Unwrap History instead of snapshots"). A panel replaces the Snapshots menu: a list of versions, newest first, each with a small picture, a plain name ("Before Pack"), when, and whether it was made by itself or kept by him; choosing one shows it beside the unwrap now, side by side or on top, moved pieces outlined, a clicked piece lit in both; **Go back to this**, **Keep this one**. No Update button. A sketch was shown to him on 26 December. **Settled on 27 December:** Go back to this asks each time whether to bring back only the unwrap and keep today's paint, or the old painting too.
- **The paint stays with its pieces.** "When you move tiles, the model isn't affected... better than destroying the painted model because you had to re-unwrap and reorganize." This exists (decisions 0189 and 0190); round 5 proves it holds for every way of changing the unwrap, says plainly when something couldn't be kept or a bake needs doing again, and mends what doesn't.
- Saving a painted material for other models or as a tiling surface isn't wanted now: the saved material he meant is the version.

## Changing colours at the end (round 6, 27 December 2026)

A kind of layer, **Colour change**, that changes the colours under it and never the paint ([decision 0348](../decisions/0348-colour-change-layers.md)): sliders, one colour into another picked on the model, dark to light as a run of colours, six ready looks.

Choices to review:

1. The name **Colour change**, rather than *adjustment layer*.
2. The brush lays the colour chosen under one, and the app says how it will look.
3. Clipped to a layer with a blend mode, it changes that layer's own colours.
4. It never changes the bare material, or the realism channels, the glow's colour included.
5. Sharpening is left out: it needs the pixels round each one and the edges of the UV pieces, so it belongs in the finished picture, for every view and the export alike.

## Better brushes (round 7, 27 December 2026)

Flat and square brushes that turn, pictures as tips, dabs that vary, grain as a setting, and a shelf of ready brushes for hand painting ([decision 0349](../decisions/0349-better-brushes.md)). The drag he chose in the first plan is in: Ctrl + left drag up and down turns the brush.

Choices to review:

1. **Fourteen brushes that lay paint** on the shelf, beside the seven that change it. Splatter takes Spatter's place. Grass, cracks, stipple and sculpting's seven are on the Tips tab.
2. **A Ctrl + left drag turns the brush or changes the flow, never both**, by which way it sets off.
3. **Brushes turn with the stroke** as standard; they can stay as they are, or go with a leaning pen.
4. **Random size and strength only go down** from the brush's own.
5. **Taking up a picture from a round brush sets its dabs apart** (60% at least), or they would run into a line.

Left out: dropping a picture file on the window (the app takes no dropped files yet), and turning by a pen's own twist.

## Clean lines and shapes (round 8, 28 December 2026)

Straight lines seen before the click, also after the view was turned, or kept level, upright or at 45 degrees; and a Shapes tool for rectangles, ellipses, polygons and freehand shapes that wait with handles ([decision 0350](../decisions/0350-clean-lines-and-shapes.md)). Ctrl + Shift + click is the one new mouse action, chosen on 26 December.

Choices to review:

1. **Level and upright go by the surface**, along the object's own axes, not by the screen: on a door seen aslant, the lines run along its planks.
2. **The Shapes tool has no key.** It has a button in the tool row, and command search finds each shape.
3. **Both** fills with the brush's colour and draws the outline in the second colour.
4. **A shape waits** with handles until Enter; it isn't laid when the button is let go.
5. **More copies make a row longer**, until its last one was dragged somewhere; then they lie closer.

Left out: shapes on vertex colours, and shapes that wrap round a surface like a sticker (round 9's movable decals). A shape is cast from the view, so on a wall seen aslant it isn't a true rectangle.

## Leaves that grow (between rounds 8 and 9, 28 December 2026)

Asked for by the project lead on 27 December: leaves grow outward from the branch by their stalks, leaning the way it goes, and some lie on top of it ([decision 0351](../decisions/0351-leaves-that-grow.md), pull request 392). No new keys or mouse actions; Ctrl + left drag up and down, which turns other brushes, changes how far leaves lean.

Choices to review:

1. **A leaf on top shows up a moment late**, about a leaf's length behind the mouse: it waits for those it lies over.
2. **The last leaf is an extra one** at the stroke's end. A tap is that one leaf.
3. **While growing, angle varies an eighth of a turn at most and place only the gaps.** So switching growing off gives the scattered Leaves brush exactly as it was.
4. **Choosing rivets, cloth, stones and the like as the tip switches growing off.**

Left out: setting the foot of one's own picture (it is held by the bottom), and growing with Smudge.

To measure at the end of the phase ([decision 0352](../decisions/0352-faster-rounds.md)): the brush's outline on heavy shapes, as it works out two leaves instead of one, and growing leaves on a big painting (a case of its own in the heavy painting check).

## Stencils and movable decals (round 9, 28 December 2026)

Built as [decision 0353](../decisions/0353-stencils-and-decals.md) says. **The project lead said yes to both ways of placing** on 28 December ("Yeah good picks"): a button, **Move, turn, size**, takes out the handles of the picture over the view, on by itself when a picture is chosen and ended by Enter, Esc or the button; and a decal's handles show whenever its layer is chosen, dragged straight over the surface. No new keys.

Choices to review:

1. **Projection and stencils share one picture** and one place.
2. **Outside its picture a stencil stops all paint,** also when it is turned round.
3. **One decal to a layer.** Several are several layers.
4. **Laid across**, for things built of separate parts, such as a crate's planks: a decal wrapped round stays on the part it lies on.
5. **A press on a decal whose layer is chosen moves it.** Enter first, to paint over it.
6. **Lay as a decal** on the Stencils tab: the picture over the view becomes a decal where it lies.

Left out: several decals on a layer, handles in the UV Editor, a decal over two materials, a stencil kept with its strokes, one picture for projection and another as a stencil at once, decals in preset files.

**For round 10**, places likely to be slow on heavy models (measured since, see [the end of the phase](#the-mends-and-the-end-of-the-phase-28-december-2026)):

- **Dragging a decal over a dense model.** Each frame asks where the pointer meets the model and where the decal lies. Its pixels are worked out on a thread, one after another: the surface under it laid out flat, triangle by triangle, then every texel under it. A decal as big as the model on 200 000 triangles at 4096 pixels is the case to measure.
- **The first decal on a dense shape** also works out which triangles touch, as the first wrapped dab does.
- **A stencil** is read for every texel of every dab, twice over between its sizes: a brush as big as the model at 4096 pixels.

## Smaller additions (round 10, 28 December 2026)

Built as decisions [0354](../decisions/0354-paint-only-here.md), [0355](../decisions/0355-a-reference-picture.md), [0356](../decisions/0356-touching-up-smart-masks.md) and [0357](../decisions/0357-tiling-materials.md) say. **The project lead chose how each works** on 28 December: "Yup all 4 looks good, the first option for each. As for 4. i think perhaps a material setting is better". No new keys. The mouse actions on the reference picture (click, drag, its inner corner) are his choice.

Choices to review:

1. **A tiling texture's paint stays where it is when its UVs change,** where all other paint follows its polygons: scaling a floor's UVs is how the texture comes to repeat.
2. **On a tiling texture the fill tools fill all of it,** the polygon fill too.
3. **Where the reference picture lies** is the app's setting, not the project's, and moving it is no undo step.
4. **A part** is polygons that share points. An object of loose planks has as many parts as planks.
5. **Stay on** goes back to Everything when the app is started anew, so that nobody wonders why the brush stops.

Left out: several reference pictures, wrapping for strokes on the model across the texture's edge, and Tiling texture in kept materials.

He also asked, the same day, for the colour picker to take **any colour on any screen**, outside the app too. That needs a call to Windows, so it has a pull request of its own (397, [decision 0359](../decisions/0359-colours-from-any-screen.md)).

## The mends and the end of the phase (28 December 2026)

Mended:

- **Merge down is never a dead end** ([decision 0358](../decisions/0358-merging-keeps-the-look.md)): it keeps the look wherever it can, and where it can't it says what will look different and asks, with Merge anyway and Cancel.
- **A shape waiting to be painted showed on every object** with the same material. Now it shows on the one it is laid on.

Not mended:

- **Ctrl + wheel counting two steps a notch.** Seen on a virtual screen, not found in the code for Windows: Windows gives one line a notch, and the app counts one step a line. To be tried on a real mouse.
- **The first click on the shelf after starting,** missed once in 9 starts in round 8: taken in 6 of 6 starts now, so not found.
- **Sharpening the finished picture** in exports: not asked for.
- **Packing's gap of 16 pixels:** the project lead's answer is still open.

### Measured on a dense shape

A ball of 200 000 triangles, a 4096-pixel texture set of 20 layers, on two processor cores without a graphics card (`stencils_decals_and_areas_keep_up_on_a_dense_ball` in the heavy painting check). The limits were written down before measuring and stay as they were, so the rows that miss them are marked SLOW in the check until they are mended.

| Step | Slowest | Average | Limit | |
|---|---|---|---|---|
| Hard round, 60 points: start | 349.2 ms | 98.4 ms | 250 ms | SLOW |
| Each frame | 171.5 ms | 31.3 ms | 100 ms | SLOW |
| Finish | 6.8 ms | 6.8 ms | 50 ms | ok |
| Staying on the part, the first time | 437.9 ms | 121.4 ms | 1000 ms | ok |
| Each frame | 171.9 ms | 30.3 ms | 100 ms | SLOW |
| Finish | 7.9 ms | 7.9 ms | 50 ms | ok |
| On the UV piece, the first time | 447.3 ms | 122.3 ms | 1000 ms | ok |
| Each frame | 172.0 ms | 29.2 ms | 100 ms | SLOW |
| Finish | 7.4 ms | 7.4 ms | 50 ms | ok |
| On the UV piece again | 360.7 ms | 101.2 ms | 250 ms | SLOW |
| Each frame | 171.7 ms | 29.9 ms | 100 ms | SLOW |
| Finish | 7.8 ms | 7.8 ms | 50 ms | ok |
| Leaves of 100 points held over it | 1.4 ms | 1.3 ms | 50 ms | ok |
| Growing leaves of 100 points: the first | 3.8 ms | 1.9 ms | 500 ms | ok |
| Each frame | 389.9 ms | 25.7 ms | 250 ms | SLOW |
| Finish | 359.1 ms | 359.1 ms | 50 ms | SLOW |
| Hard round, 200 points: start | 473.1 ms | 130.9 ms | 500 ms | ok |
| Each frame | 1.2 ms | 1.0 ms | 250 ms | ok |
| Finish | 202.9 ms | 202.9 ms | 50 ms | SLOW |
| The same through a stencil: start | 827.7 ms | 220.6 ms | 600 ms | SLOW |
| Each frame | 2.1 ms | 1.3 ms | 300 ms | ok |
| Finish | 516.4 ms | 516.4 ms | 50 ms | SLOW |
| A decal is laid | 482.3 ms | 482.3 ms | 500 ms | ok |
| Dragged over the ball (each frame) | 453.5 ms | 16.4 ms | 100 ms | SLOW |
| Let go | 15.1 ms | 15.1 ms | 500 ms | ok |

What it says:

- **Staying on a part or UV piece** costs a tenth of a second or so once, and nothing in the frames after.
- **The leaves' outline** on the shape costs about a millisecond a frame.
- **The first frame of a drag** is the slow one for a decal. The frames after it are quick, as the decal is worked out on a thread; it can show up a little later than the mouse.
- **A stencil** adds about a third of a second to the first dab of a brush nearly as big as the ball: it is read for every texel under it. Left so.
- **The plain brush** misses what was hoped for on this ball too, with nothing of rounds 9 and 10 in use.

### The whole heavy-mesh check

Run once, on 28 December, on the same two cores: everything within its limit but the rows above and these.

| Step | Slowest | Limit | |
|---|---|---|---|
| Hard round, 60 points: start | 309 ms | 250 ms | It varies: 163 ms when its case was run again alone. In round 8 it was 325, 170 and 162 ms |
| Growing leaves of 60 points: Finish | 127 ms | 50 ms | 176 ms alone. Letting go lays the leaves that were held back to lie on top, and the last one, all in that frame. It is how growing works, so it stays |
| Entering Sculpt mode | 685 ms | 100 ms | Sculpting's, not the painter's: see [Phase 17's plan](phase-17.md#findings-for-the-sculpting-overhaul) |
| A symmetric sculpting stroke: start, frames | 65 and 35 ms | 60 and 33 ms | The same |

## Export padding (27 December 2026)

The standard padding round UV pieces in exported textures goes from 8 to 16 pixels, so seams stay closed from far away. He said yes on 27 December. A padding someone chose themselves stays. Goes with round 3's second pull request.

## Rules for every round

- Mouse and pen both. The page's layout stays; new settings go where their kind already lives.
- Strokes in old projects stay as they were painted.
- Before-and-after pictures for the project lead, looked at by the builder first.
- The findings' own test code and pictures are kept by the main session and used for before and after.
- Left out on purpose: paint that drips, text, editable paths, several texture tiles per material (UDIM), Photoshop brush files, warping, the timelapse.
