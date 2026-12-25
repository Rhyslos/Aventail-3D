# 0322. A normal map's green is up in exported glTF

- **Status:** Accepted
- **Date:** 2026-12-25
- **Replaces part of:** [0073](0073-mikktspace-tangents.md) (which UVs the tangents are worked out on)

## Problem

The December 2026 review (C1) found that every normal map read upside down in Godot: raised bumps were lit from below, as if sunk. A glTF reader finds "up the picture" on a surface as `cross(normal, tangent) * w`, and glTF's normal maps are green up. The tangents were worked out by MikkTSpace on the UVs as the file holds them, whose V counts *down*, and its W written as it came. So "up" pointed down the picture, on every triangle of every shape. The tests had only checked that W is 1 or -1.

## Options

1. **Work the tangents out with V up (chosen).** The same tangents the baker already uses (`bake::maps::tangents`), so a map is read as it was baked.
2. **Turn W over when writing.** The same numbers by another road, with a sign to explain.
3. **Turn the green of the maps inside a glTF over.** Against what glTF says, and maps from other programs would still be read upside down.

## Decision

- glTF tangents are MikkTSpace on the file's triangles and normals and on UVs with **V up**. The file's UVs are written with V down, as glTF wants.
- **The way is tested, not only the sign's size:** on every shape, on mirrored, turned and upside-down UVs, on mirrored objects, and with a painted dome read back from the file, whose normals must lean away from its top. The baker's tangents and the exported ones are compared corner by corner.
- **Godot is asked too:** `tools/gltf-check/check-scenes.gd` (run on every pull request) checks each triangle Godot imported, and `godot-bump.glb` holds a painted dome to look at.

![A painted dome in Godot 4.7.2 lit from above, before and after, its bumps made 12 times stronger to see; the right one is mirrored](../reviews/2026-12-25-godot-bump.png)

## Consequences

- Normal maps, painted or baked here or in Substance Painter, are lit the right way up in Godot. Models exported before need exporting again.
- A program that works MikkTSpace out again from the file's own UVs gets W the other way round, and turns it over itself (Godot, three.js and glTF-Transform do, read in their source by the review).
- Anyone who turned green over in Godot to make up for it must turn it back.
