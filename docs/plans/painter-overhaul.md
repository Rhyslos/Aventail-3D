# The texture painter's overhaul

Asked for by the project lead on 26 December 2026, after the whole-app review: "The texture painter, do a review and overhaul of that one next". His answers: what should get better is how the brushes feel, missing tools, and speed and reliability; the page keeps its layout and is polished; he paints with both mouse and pen. What annoyed him most was paint stretching on surfaces turned from the camera.

Three reviewers went through it: brush feel (B1 to B26), what is missing (M1 to M20), speed and reliability (R1 to R18). Two are the same in both (B19 = R2, B21 and part of R3). The findings are in [the review](../reviews/2026-12-26-texture-painter-review.md).

## Rounds, one pull request each, one after the other

| # | Round | Holds |
|---|---|---|
| 1 | Paint lands evenly on the model | Done, pull request 382: B1, B2, B7, B13, B14, B16, B23; decision 0333 |
| 2 | True colours, and no lost paint | R1 to R7, R10, R13, R15, B19 to B22 |
| 3 | Strokes that follow the hand, mouse and pen | B3 to B6, B8 to B12, the other B findings; R8, R9, R11, R12, R14 and what is left of R; the heavy painting check's one missed limit |
| 4 | Layers, and hidden things made easy to find | M1, M8, M11 to M20 |
| 5 | Change colours at the end | M2 |
| 6 | Better brushes | M3 |
| 7 | Clean lines and shapes | M4 |
| 8 | Movable decals | M5 |
| 9 | Smaller additions | M6, M7, M9, M10 |

## What the project lead chose (26 December 2026)

- All four bigger tools (rounds 5 to 8) and all four smaller additions (round 9).
- **Mouse actions he said yes to:**
  - Dragging layers in the list, to reorder them or drop them into a group.
  - Alt + click on a layer's eye shows only that layer; again shows all.
  - Ctrl + Shift + click paints a line locked to level, upright or 45 degrees, beside today's Shift + click.
  - Dragging the projected picture on the view: move, turn and size.
- From the first plan, chosen then and still to come: Ctrl + left drag up and down turns the brush.
- Any other key or mouse action is asked first.

## Rules for every round

- Mouse and pen both. The page's layout stays; new settings go where their kind already lives.
- Strokes in old projects stay as they were painted.
- Before-and-after pictures for the project lead, looked at by the builder first.
- The findings' own test code and pictures are kept by the main session and used for before and after.
- Left out on purpose: paint that drips, text, editable paths, several texture tiles per material (UDIM), Photoshop brush files, warping, the timelapse.
