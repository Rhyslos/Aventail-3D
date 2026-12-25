# bake

**Layer 1 · Core**

Maps baked from a shape itself, for the texture painter: position, normals, occlusion, curvature, ID and thickness.

## Purpose

Maps baked from a shape itself, for the texture painter ([decision 0192](../../docs/decisions/0192-the-baker.md)): position, normals, occlusion (ambient occlusion), curvature, ID and thickness, each a `paint::Image` the size of the texture set, worked out for every texel the shape's polygons cover. No high-detail shape is needed: everything comes from the shape's own polygons.

## Must never

- Know about scenes, undo, files, the GPU or UI
- Bake outside the polygons of the slots asked for, or panic on a shape with no triangles
- Hold the window up: callers bake on another thread, and the work here is shared over the cores

## Depends on

`mesh`, `paint`, `matgraph` (graph fills), `words`, `glam`.

## Status

- `bake(sources, kind, settings)`: `Source` (a `paint::PaintSurface`, its slots on the texture set, the size), `BakeKind` (`ALL`), `BakeSettings` (rays a texel, reach and edge width as shares of the shape's size). Texels are shared out over the cores (`mesh::parallel::in_parallel`); uncovered texels stay see-through.
- `texels` finds the covered texels (as painting does, 0.75 texel past each edge so seams stay covered) with their place, facing and slot, their smooth **shading** normal (blended from `PaintSurface::shading`) and a **lifted** start for rays toward the light (onto the curve the shading suggests, so round low-poly shapes don't shadow themselves in steps).
- `Rays` (`rays.rs`): a bounding volume hierarchy over the triangles; `hit`, `openness` (cosine-spread rays out over the surface; the share that meet nothing within the reach) and `thinness` (rays in through the surface; how far before they leave).
- `curvature.rs`: folded edges (two triangles meeting at more than about 9°), light along outer ones and dark along inner ones, fading over the edge width; flat and gently curved surfaces mid-grey. An edge shaded smoothly across (the same shading normal on both sides) counts only if sharper than 60°, so a smooth cylinder's facets aren't edges but its rims are.
- `gradient` (decision 0194): a gradient fill's pixels, `paint::Gradient` laid along each object's own box on the texels it covers, or each part's or UV piece's (`groups`, decision 0199).
- Texels past the square are made where the texture repeats (`texels::covered`, decision 0202).
- `material` (decision 0210): a material layer's colour, roughness and metal (`MadeMaterial`), its 2D pattern laid on from X, Y and Z by facing.
- `smart_mask` (decision 0195): a smart mask's pixels from the shape (curvature for edges and cavities, facing, height; wear, dirt and rust from curvature, height and extra noise, [decision 0209](../../docs/decisions/0209-wear-dirt-and-rust-masks.md)), with 3D value noise and a smoothstep border; see-through off the polygons.
- `lighting` (decision 0196): a light-and-shade layer's pixels: each texel lit by how its shading normal faces the sun, shadows by rays toward it (`Rays`), light to shade colours.
- `each_texel`: the loop the made layers share, over the cores, saying how far it is and stopping when asked (`mesh::watch`, [decision 0330](../../docs/decisions/0330-long-work-in-the-background.md)); a stopped layer is `None`.
- `id_colour`: a clear colour per material slot (hues a golden-ratio turn apart).

Tests in `src/tests.rs`: position and normals, occlusion open on a lone cube and dark where two boxes meet, curvature on edges and grey on faces, light and edges smooth round an eight-sided cylinder, ID colours, thin against thick, rays, uncovered texels and an empty shape.
- **Progress** ([decision 0218](../../docs/decisions/0218-review-fixes.md)): `Progress` (texels done of total, a cancel switch) and `bake_watched`; `bake` is `bake_watched` unwatched.
- `player` ([decision 0247](../../docs/decisions/0247-player-view-uvs.md)): how the player sees a shape: `PlayerKind`, `PlayerView` (`cameras`), `player_view` (per polygon, `Seen`: the share of cameras that see it and screen pixels a metre from the nearest), with `Rays::of_triangles`.
- `maps` ([decision 0250](../../docs/decisions/0250-the-baker.md)): the baker's maps (`MapKind`, `MapSettings`, `High`, `tangents` with MikkTSpace, `bake_map`): normal and height from a high shape by rays from a cage (`Rays::nearest`), the rest through the painter's bakes.
- **The cage painted** ([decision 0251](../../docs/decisions/0251-high-to-low.md)): `maps::cage_pushes` and `bake_map_caged` read each point's extra push.
- **Problems** ([decision 0252](../../docs/decisions/0252-live-bake-preview.md)): `maps::problem_map` (`Problem`: missed, another part, skewed; `Problems` counts and shares).
- **Vertex colours** ([decision 0253](../../docs/decisions/0253-bakes-for-the-pipeline.md)): `maps::bake_corners` and `bakes_to_points`; Colour ID per polygon, so it doesn't bleed across material borders.
- **Graph fills** ([decision 0261](../../docs/decisions/0261-graphs-in-the-painter.md)): `graph_fill`: `model_maps` (only the maps a graph's From the model boxes read, as `matgraph` greys over the whole texture square, worked out as the baker and smart masks do; texels off the polygons take their neighbours' values `SPREAD` texels out, then a neutral one; `ModelBake` keeps which texels are covered; cancelled through `Progress`) and `graph_fill` (`Evaluator::material_on_model` with the repeats and the layer's Tiling, decision 0270, then `MadeGraph`: colour, roughness, metal and height on the covered texels). Tests in `graph_fill/tests.rs` (moss settling on top of a cube).
