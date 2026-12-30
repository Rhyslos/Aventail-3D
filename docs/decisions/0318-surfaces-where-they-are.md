# 0318. Surfaces are drawn where they are; only the lines' depth is pushed back

- **Status:** Accepted
- **Date:** 2026-12-23
- **Added to by:** [0365](0365-dangers-first.md): shapes that touch are drawn a 64th of a pixel apart, and depth runs from 1 near to 0 far

## Problem

The project lead, on 2026-12-23: "the way spheres and the sculpts render, it looks a bit 'odd', like the edge goes outside the shape when it tries to smooth it."

Drawn large and compared pixel by pixel with what each shape truly covers, the pictures showed that nothing was drawn *outside* any shape. What was wrong was the last pixel or two *inside* the outline, in every look and every mode:

- **Specks and notches along the outline** of round shapes: pixels far lighter or darker than their neighbours (30 to 140 levels of 255).
- **A dark, ragged band** just inside the outline with cavity on (the standard), 60 to 100 levels darker, 2 to 4 pixels wide: a fringe like a comb on a rounded cube, a dotted rim on a ball. Beside the smoothed outline, it reads as an edge that has come loose from the shape.
- **A thin line along the far edges of boxes**, in the colour of the box's inside.
- **The selection's outline ran in stairs**, and painted over the shape's own smoothed edge.

The cause of the first three is one number. An object's edges lie on its faces at exactly the same depth, and are a pixel or more wide, so the faces were drawn pushed slightly back, by an amount that grows with how steeply a face slopes away (a depth bias of 4 steps and twice the slope). That keeps edges cleanly on top. But both sides of every face are drawn ([decision 0013](0013-viewport-rendering.md): flat and open shapes must show from behind). Along a shape's outline a face is seen nearly edge-on, so its slope and its push are very large, while the face behind it, on the far side of the shape, is pushed less. For a pixel or two the far side comes out in front: the *inside* of the shape shows through. It is lit from the other side and a fifth darker (as insides are), and cavity reads the jump from the front's facing to the back's as a deep crease and darkens it.

The selection's outline is a separate, smaller fault: it treated a pixel as either selected or not, so every pixel the shape's edge runs through was painted over whole.

## Options

1. **Surfaces drawn where they are; the push only in a depth of the lines' own (chosen).** Surfaces are drawn unpushed, so what is in front is in front. When a frame has edges, dots or the overlay, the surfaces are drawn once more as depth alone, pushed back as before, and the lines are hidden behind that. Exact for every shape; costs a second, cheap drawing of the surfaces in frames that have lines.
2. **Push the lines towards the camera instead of the faces back** (as some programs do). No second drawing. Rejected: a line doesn't know the slope of the face under it, so a fixed pull either leaves lines half hidden on steep faces or lets the far side's lines show through thin shapes.
3. **Leave out the inside of closed shapes.** No cost. Rejected: it changes what is seen from inside a shape (a room), needs to know whether the camera is inside, and does nothing for open shapes.
4. **Keep the push and teach cavity to ignore the jump.** Rejected: it hides the dark band and leaves the wrong pixels.
5. **Push the faces back only in frames with lines.** Half of option 1 at no cost. Rejected: the fault would stay in the Points, Edges and Polygons modes and with Edges on, and come and go with the switch.

## Decision

- **Surfaces are drawn exactly where they are.** The surfaces' pipeline has no depth bias, and the pipeline table refuses one on anything that draws the picture's surfaces (`PipelineSpec::check`).
- **Lines get a depth of their own.** A frame with objects' edges, dots or the overlay draws the surfaces (and outline shells) again after the screen effects, as depth alone and pushed back by the same amount as before (`FACES_BEHIND_LINES`), in a pass of its own (the `BehindLines` stage); the edges, dots and overlay are hidden behind that depth. A frame without them draws its surfaces once, as before. Alpha cards' cut-away parts are left out of that depth as they are out of the picture.
- **The ground's axis lines** lie exactly where a shape lying on the ground has a face. They are brought towards the camera by the ground's own slope instead (worked out per point in `axis_vs`), so they still draw cleanly over a plane on the ground.
- **The selection's outline follows the smoothed edge.** It is a band its width in pixels from the shape's true edge: each pixel gets as much of the outline's colour as the band covers of it, worked out from how much of the pixel (and of its neighbours) the selected surface covers. It joins the shape without a step and ends as softly.
- Nothing else about the look changes: the lights, the rim, cavity and the matcaps are as they were.

## Consequences

- Round shapes, sculpts and boxes have clean outlines in every look, with or without cavity, edges and the selection.
- Fifteen of the nineteen reference pictures changed, each only along the outlines of its shapes, and were made again; two close pictures of a round outline were added, with tests that count what cavity darkens along a ball's outline (hundreds of pixels before, none now) and that nothing is drawn outside what a shape covers.
- **Cost.** A frame with edges, dots or the overlay sends its surfaces' triangles twice (the second time without colouring anything) and has one more pass. Frames without them (Object mode with Edges off, Sculpt mode) cost what they did. The frame budgets of the reference scenes with lines were raised by exactly that.
- **For the viewport overhaul's milestone 4** (keeping the surfaces while only the overlay changes): the depth to keep for the lines is the pushed one, made when a frame first has lines.
- A face seen from a shape's inside (the camera in a room) still shows as before.
- What is still there, on purpose: cavity darkens the line where one shape passes in front of another, and the standard ball's outline shows its 24 sides.
