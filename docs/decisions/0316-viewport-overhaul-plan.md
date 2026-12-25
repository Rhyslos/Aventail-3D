# 0316. The viewport overhaul planned

- **Status:** Accepted (the project lead answered the four questions on 2026-12-23; the plan's other choices wait for their review)
- **Date:** 2026-12-23
- **Follows:** [0013](0013-viewport-rendering.md) and [0014](0014-studio-look-and-accent.md) (the renderer and its soft studio look), [0035](0035-heavy-meshes.md) (heavy shapes), [0065](0065-cavity.md) (cavity), [0220](0220-edges-switch.md) (the selection outline), [0221](0221-sizes-in-points.md) (edges as strips), [0230](0230-viewport-looks.md) (viewport looks), [0231](0231-steady-frame-rate.md) (the same picture shown again), [0313](0313-sculpting-speed.md) (sculpting speed)
- **Number:** 0314 and 0315 are left free for paused branches that may need them.

## Problem

The project lead asked on 2026-12-23 for an overhaul of how the viewport renderer works, aiming at speed, looks and cleaner structure, and chose to fold the drawing part of the paused sculpting speed fix (branch `sculpt/heavy-check-misses`) into it.

Measured on the build machine (two cores, Mesa's software Vulkan driver standing in for a graphics card, release builds):
- The drawing's update after a big sculpting dab takes 47 ms against its 15 ms target. Nearly all of that is working out normals, each polygon's facing four times over.
- Nothing is skipped for being off screen or too small: the heavy test shape costs 300 ms of the software driver's frame behind the camera, and 1 s a few pixels across, against 1.3 s in full view.
- Hovering in the Points, Edges and Polygons modes draws every surface again.
- Each view's images take 76 bytes a pixel.

The structure makes changes costly: a pipeline is set up in six places, one function decides the whole frame, settings live both in each frame and on the renderer, the Material previews compile everything again, and there are no reference pictures to prove a rework changed nothing.

## Options

For each big change the plan compares two or three ways by fast, smooth and robust: frame structure, culling, simpler drawing of heavy shapes, GPU-driven drawing, following moved points, smoothing edges, cavity and the outline, redrawing only what changed, and what the software driver CI uses allows. See [the plan](../plans/viewport-overhaul.md#competing-approaches).

## Decision

The working plan is [docs/plans/viewport-overhaul.md](../plans/viewport-overhaul.md): six milestones, one pull request each, structure and speed first, looks last.

1. **Stages, one table of pipelines, and reference pictures.** Nothing you can see changes.
2. **The drawing keeps up with sculpting:** each moved polygon worked out once, a vertex buffer split into hot and cold streams; target 15 ms.
3. **Draw only what can be seen:** objects and chunks of heavy meshes outside the view skipped, and picking culled.
4. **Simpler drawing from afar, and redrawing only the overlay.**
5. **Smoother edges and one screen-effects stage,** with a Smoothing setting.
6. **New looks:** soft corners (off as standard), better matcaps, glow in the painted previews. The round ground shadows stay as they are (the project lead, 2026-12-23).

The approaches recommended are a fixed list of stages (not a render graph), culling on the processor, a simplified copy swapped only where it can't be seen, draws recorded on the processor, normals kept on the processor, and 4× multisampling kept with smooth coverage on lines.

The soft studio look stays the standard: the first four milestones are checked against reference pictures of today's drawing, and every new look is a choice. **No keys or mouse actions are added.** Until the project lead answers, the plan's recommended choices stand ([0028](0028-ask-about-controls.md)).

## Consequences

- The project lead answered the four questions on 2026-12-23: keep the round shadows; soft corners built, off as standard; simpler drawing only from afar; a Smoothing setting, Automatic as standard.
- The paused branch's `mesh::reshade_moved` comes in with milestone 2, unless the sculpting fix merges it first.
- CI checks frame cost by counting (`FrameStats` budgets), not timing, since the software driver has no GPU timestamps; reference pictures need blessing again on purpose when a Mesa update moves them past their tolerance.
- Simplified copies and kept surfaces cost memory on heavy views; a smaller facing image gives back more than that on every view.
- Timings in the plan are the software driver's and compare frames only; drawing speed on real graphics cards is still checked by hand with the heavy test shape.
- Milestone 1 (2026-12-23) built the stages, the table of pipelines (shared per window by the app), placements per view, `FrameStats` and eighteen reference pictures of the old drawing, which the new one matches. Its facing image is 8 bits a channel rather than the planned 10 (no banding, and the 10-bit one drew 5% slower on the software driver); see the plan's choices 16 and 23 to 28.
- Milestone 2 (2026-12-23) split a mesh's vertices into hot and cold streams (places and shading; materials, UVs and colours), reworked the merged sculpting fix's `reshade_moved` so each turned polygon is added straight to its points' sums on every core, and uploads changed ranges through one staging buffer. The drawing's update after a big dab meets its 15 ms on the two-core build machine (13.3 to 13.9 ms, was 30.6 to 32.0), so keeping facings between frames wasn't needed (it wouldn't have helped: every polygon in a dab's reach turns). See the plan's choices 29 to 36.
- Milestone 3 (2026-12-24) leaves out what a view doesn't show: each object's box is tested against the view on the processor, meshes of 200 000 triangles or more are drawn in chunks of 16 000 grouped by place (their boxes following sculpting within a dab's time), and a pick draws only what the pixel under the mouse can show. Nothing in view is left out: every test scene is the same picture, to the last pixel, with and without it, and twenty-seven reference pictures match. See the plan's choices 39 to 50.
- Milestone 4 (2026-12-24) keeps a heavy view's surfaces once it is at rest, so that hovering and selecting points, edges and polygons draws only what lies over them, and gives meshes of 200 000 triangles or more a simplified copy for drawing from afar. Two things changed from the plan as written, both for the project lead's "only where it can't be seen". The copy is drawn where **its own** edges are under a pixel and a half apart, not the full shape's (three times further away): with the plan's number the copy's triangles showed, and from the new distance the copy is as near the true picture, drawn with 64 samples a pixel, as the full shape's own drawing. And surfaces are kept only once a view is at rest, so that orbiting pays nothing for it. The renderer checks for itself that kept surfaces still stand; a copy is dropped the moment its shape changes and made again in the background. See the plan's choices 52 to 67.
- Milestone 5 (2026-12-24) is the first to change the picture on purpose: lines that fade their own sides, a backdrop without steps and highlights that roll off, in every look but Classic, which stays exactly as it was; the Smoothing setting; and cavity and the outline in one draw over what the objects cover. Samples a pixel belong to a view's images, and pipelines are kept for both numbers of them, so changing the setting while the app runs only makes the images again. With 4×, a heavy shape's edges cost the software driver about a fifth more; Automatic is Off there. See the plan's choices 69 to 79. (Milestone 6 won that fifth back.)
- Milestone 6 (2026-12-24) completes the plan: soft corners, off as standard, worked out from the depth image at half size; the matcaps looked up in pictures drawn in code, with studio clay and warm skin beside the three; and glow round painted glow in the Realistic and Godot previews. With soft corners off, thirty-four of the thirty-five earlier reference pictures match without being made again (the matcaps' own is the other). Milestone 5's slower edges came from a `discard` in their shader, and are as quick as before it with the same picture. See the plan's choices 80 to 94.
