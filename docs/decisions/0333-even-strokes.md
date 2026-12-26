# 0333. Even strokes: paint laid along the surface

- **Status:** Accepted
- **Date:** 2026-12-26

## Problem

The project lead asked for an overhaul of the texture painter, first of all how paint lands: "if you look at the model from the side and apply paint, it stretches the paint far down one side... it makes painting uniform shapes difficult once the angle changes, or you aren't looking straight on."

The standard alignment, Camera ([0179](0179-the-round-brush.md), [0217](0217-alignment-and-size-space.md)), throws each dab at the surface like a projector: seen 78° from straight on, a round dab came out nearly five times as long as it is high. **Wrap** laid it round on the surface, but was only a setting, and at steep angles its strokes fell apart into beads (dabs were spaced across the screen) and faded away. A review of the painter's feel the same day found more in the way of Wrap as the standard: paint going through onto hidden parts seen from a few metres, paint stopping polygon by polygon near a round shape's outline, bristles starting sideways, a brush painting nothing with its middle just off the shape, flat dabs leaning beside a bevel, and a cursor that was always a circle facing the screen.

## Options

How far a place is from a dab's middle, for Wrap:

1. **Straight through space** (as it was). Quick, and close enough on soft curves. But round a box's edge a dab reaches too far (6 cm from the edge, a 16 cm dab went 15 cm down the other side instead of 10), and it comes through thin plates and jumps from one finger to the next.
2. **Along the edges of the mesh** (as Displace's falloff). Fine on dense meshes, wrong on light ones: a box has only its corners.
3. **By laying the surface out flat, triangle by triangle, from the one under the brush** (chosen). Exact on flat, folded and rolled surfaces however few polygons they have, within 2% on a ball past a quarter of the way round, and it gives each place's direction too, which tips need. It costs a look at each triangle under the dab, which had to be looked at anyway.

## Decision

- **Wrap is the standard** for painting on the model, as in Substance Painter. The brush's settings aren't kept between sessions, so everyone gets it; a kept brush or preset file that names an alignment keeps that one, and one kept before alignments takes the one in use, as before. The Paint tab lists Wrap, Planar, Camera, UV.
- **Along the surface** (`paint::wrap`, `paint::links`): triangles touch where their edges lie at the very same places, so paint crosses a shape split along its seams but not a gap between two parts. A triangle can be laid out more than one way (round either side of a box's corner) and each place takes the shortest. Where the surface spans more than a full turn round a corner, or at an open shape's rim, the way bends there. With **Paint through** ticked, Wrap still measures straight through space: it is meant to reach what lies behind.
- **Dabs are spaced along the surface** (`paint::trail`) for Wrap and Planar, in texels for UV, and still across the screen for Camera. The mouse's way is followed on the shape closely enough that the straight line between two looks is as good as the way along it; a jump to another part doesn't count, and the stroke goes on there at once. Spacing follows the brush's size where it is, pressure included. It works move by move, so several places of the mouse in one frame need nothing more.
- **Full strength wherever it is seen.** Dabs laid on the surface (Wrap, Planar and UV) take no less on turned surfaces until about 85° from straight on, and nothing from about 88°. Camera keeps its fade. The fade goes by the smooth shading of the surface rather than polygon by polygon, in every alignment. Not to 90°: near a round shape's outline some facets face the camera and some don't, and the paint would end in steps.
- **Hidden parts** (`DepthMap`): compared by distance on the model, give or take one spot of the map as wide as it is there, not in the graphics card's depth, whose slack grew with the square of the distance (2.6 m at the opening view, 50 cm always in flat views). A triangle no longer hides a strip beside it.
- **The brush's rim paints** when its middle is off the shape: the middle then lies on the flat of the nearest surface carried on past its edge, at most three times as far out as it is on screen.
- **Tips** follow the stroke's way on the surface, not on screen. Bristle and Dry brush wait for three points of movement before their first dab, so it lies the right way; a tap lays it on letting go.
- **Planar's facing** is that of the triangle under the brush, averaged with its neighbours only where they are small beside the dab.
- **Mirror painting** reflects the way of the stroke with the dab, and both dabs share a number, so tips that scatter match.
- **The cursor** is the dab's real outline on the surface (`stroke::Outline`, worked out by the same code as the paint), with where full strength ends inside it and the mirrored one dashed. Off the shape, or with Camera, it is the circle it was. Sculpt mode's ring is a flat circle leaning with the surface under the mouse: right for sculpting, whose reach is a ball, but not for paint, which bends round an edge and stops at a gap, so they stay two.
- **Vertex colours** are spaced and, with Wrap, measured the same way.
- **Strokes remember which way they were laid** (`Laying`, project format 117), and each dab the way it went for the tips that need it. Strokes from before are painted again exactly as they were.
- No keys or mouse actions.

## Consequences

- A dab has the same size and roundness from every angle to 84°, within 2%, and a stroke the same width and edge.
- Bristle, dry brush and spatter strokes can now be painted again when the texture's size changes; they used to come back blurred, because the way they went wasn't kept.
- Finding what is under the mouse goes through the shape's grid instead of trying every triangle: far quicker on dense shapes.
- A dab doesn't cross from one part of an object onto another that pokes through it until the brush's middle does. Camera does, for those who want it.
- On a shape with a sharp outward corner (a box's), a stamp's picture has a fold where the two ways round the corner meet; there is no way to lay it flat without one.

## What it costs

A whole stroke 60 cm long on the two-core test machine (release build, three runs each, everything in one go; the app shares it over many frames). Before is the standard then (Camera), now is Wrap; seen from 78° the old stroke had a fifth of the dabs.

| Shape | Texture | Brush | Straight on: before | now | From 78°: before | now |
|---|---|---|---|---|---|---|
| Box | 2048 | 12 points | 2 to 5 ms | 2 ms | 8 to 9 ms | 1 ms |
| Box | 2048 | 60 points | 9 to 12 ms | 4 to 5 ms | 31 to 49 ms | 4 ms |
| Box | 4096 | 12 points | 6 to 8 ms | 4 to 5 ms | 28 to 31 ms | 4 ms |
| Box | 4096 | 60 points | 24 to 38 ms | 16 to 22 ms | 138 to 142 ms | 15 to 28 ms |
| Ball, 80 000 polygons | 2048 | 12 points | 179 to 204 ms | 8 to 9 ms | 55 to 63 ms | 3 to 4 ms |
| Ball, 80 000 polygons | 2048 | 60 points | 345 to 492 ms | 26 to 36 ms | 168 to 238 ms | 10 to 11 ms |
| Ball, 80 000 polygons | 4096 | 12 points | 227 to 285 ms | 15 to 18 ms | 77 to 117 ms | 6 to 7 ms |
| Ball, 80 000 polygons | 4096 | 60 points | 682 to 950 ms | 65 to 69 ms | 324 to 415 ms | 23 to 33 ms |

A stroke over a side turned far away has more dabs, as it is longer than it looks. The worst case, one jump of the mouse of 600 points across a wall seen from 80° on a 4096 texture, makes 3 900 dabs of a 5-point brush (45 ms) or 330 of a 60-point one (380 ms); from 60° the same jumps take 8 and 17 ms.
