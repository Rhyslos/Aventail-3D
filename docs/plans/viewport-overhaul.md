# The viewport overhaul: faster, cleaner, better looking

The working plan for overhauling how the viewport draws ([decision 0316](../decisions/0316-viewport-overhaul-plan.md)). The project lead asked on 2026-12-23: "Do an overhaul of how the viewport renderer works. Improve it." Asked what to aim for, they chose all three of **speed**, **looks** and **cleaner structure**. They also chose to fold the drawing part of the paused sculpting speed fix (branch `sculpt/heavy-check-misses`) into this work.

**Complete:** all six milestones are built (2026-12-23 and 24). What is left is the project lead's review of the choices, and trying the new looks and the speed on a real graphics card. The plan was written by Claude; **every choice is listed under [Choices to review](#choices-to-review)**, and the few marked **Ask now** go to the project lead before the milestone that needs them. Until they're answered, the recommended options stand ([decision 0028](../decisions/0028-ask-about-controls.md)), and each milestone's pull request says so at the top.

**The look stays the look.** The project lead approved a deliberately soft studio look after the first version "felt like Blender" ([decisions 0013](../decisions/0013-viewport-rendering.md) and [0014](../decisions/0014-studio-look-and-accent.md)), then chose the viewport looks ([0230](../decisions/0230-viewport-looks.md)). The first four milestones change nothing you can see, and reference pictures check that. The new looks in milestones 5 and 6 are offered as choices, and the soft look stays the standard unless the project lead chooses otherwise.

**No new keys or mouse actions** anywhere in this plan. The new switches live in Settings → Viewport and the view's Display menu (and the Show list on the Paint and Sculpt pages), next to the switches already there.

Update this plan as milestones are built: tick them off here and in the [progress tracker](../PROGRESS.md), write each one's "What it built", and change a milestone's plan when its design changes.

## Contents

- [What's there now](#whats-there-now)
- [Where the time goes today](#where-the-time-goes-today)
- [Competing approaches](#competing-approaches)
- [Looks to offer](#looks-to-offer)
- [Milestones](#milestones)
- [Choices to review](#choices-to-review)
- [Risks](#risks)

## What's there now

The renderer (`crates/render`) draws each view into an image of its own, which the app shows in egui ([decision 0013](../decisions/0013-viewport-rendering.md)). The app (`crates/app/src/gpu.rs`, `GpuViewport`) owns one renderer per scene tab, shared by the tab's four views, plus up to two more for the Material mode's previews. The interface describes each view in a `ViewportView` (camera, size, look, switches, and the shared `SceneDrawing` and `ComponentOverlay`), and `ViewportView::same_picture` lets a view that asks for an unchanged picture get the last one back ([decision 0231](../decisions/0231-steady-frame-rate.md)).

**A frame**, when something changed, is three render passes recorded by one function (`ViewportRenderer::render`):

1. **Surfaces.** Into a 4× multisampled colour image, a 4× multisampled *facing image* (which way the surface faces at each pixel, in half floats; [decision 0065](../decisions/0065-cavity.md)) and the depth image: the backdrop over the whole view (`sky_fs`), every object's faces (one draw per object, or one per material slot when painted), and outline shells ([decision 0201](../decisions/0201-outlines.md)). The facing image is smoothed into a plain one at the end of the pass.
2. **Cavity and the selection outline** (only when on): one triangle over the whole view for each ([decisions 0065](../decisions/0065-cavity.md), [0220](../decisions/0220-edges-switch.md)), reading the plain facing image.
3. **Lines.** The grid (a big square on the ground, which also lays the soft shadows, [decision 0230](../decisions/0230-viewport-looks.md)), the axes, objects' edges as strips read from storage ([decision 0221](../decisions/0221-sizes-in-points.md)) or one-pixel lines for meshes too big for storage, the overlay's tints, every point as a dot, the overlay's points and lines, and helpers drawn on top. The colour image is smoothed into the finished one at the end.

**Heavy shapes** ([decision 0035](../decisions/0035-heavy-meshes.md)) are built for drawing on another thread from 50 000 polygons. They stay on the GPU in their own space, and after a move only the vertices around the moved points are worked out again and uploaded (`MeshGeometry::moved`, [decision 0313](../decisions/0313-sculpting-speed.md)). Dense edges and points fade, and aren't drawn at all once they'd be too dense to see (`leave_out_dense`).

**What's not there:** nothing is skipped for being off screen or too small to see; every changed frame draws everything; the whole frame is drawn again when only the overlay changed (hovering in the Points, Edges and Polygons modes); and the only way to tell what a frame costs is to time it.

### Structural pain points

- **Adding a pipeline touches six places.** `PipelineKind` is matched separately for its shader names, its blending, its depth, whether it writes the facing image, whether it's per object, and which layout it uses (`pipelines.rs`, `ViewportRenderer::new`). The renderer holds 17 pipeline fields by hand.
- **One long function decides the frame.** `render` hard-codes the pass order and every condition (`show_faces`, "any selected draw", `show_grid || shadow_count > 0`). A new effect means threading it through all three passes.
- **Settings live in two places.** Some arrive with each frame (`FrameParams`). Others stick to the renderer (`set_show_faces`, `set_show_cavity`, `set_show_grid`, `set_edge_width`, `set_selection_outline`), so the app must set them all again before each of the four views. The same goes for the placements (`set_draws`): there is one buffer per renderer, overwritten for each view, which only works because each view submits its work at once.
- **The facing image does three jobs** in one half-float picture: the facing for cavity, "a surface is here" (w ≥ 0.99) and "it is selected" (w = 2). A fourth job (ambient occlusion) has no room.
- **Per-object data is packed by number:** surface modes 0 to 11, `marks.x` as "1 selected plus 2 cut out", and a palette of 64 colours (256 of the object's 480 bytes) sent with every draw.
- **Two ways to draw faces.** The old test shape (`Shape`, `FaceVertex`, the `Faces` and `PickDepth` pipelines, `face_vs`, `face_fs`) is kept only for tests, and picking repeats the face-drawing loop.
- **The Material previews build everything again:** each is a whole `GpuViewport`, compiling the same shader and 17 pipelines a second and third time.
- **No reference pictures.** The GPU tests check single pixels ("the top is lighter than the side"), so a look can drift without a test failing, and a rework of the frame can't prove it changed nothing.
- **The shader is one file of 1 191 lines** with every look and mode in it.
- **DESIGN.md §4.6 is out of date:** it promises an ID buffer for picking points, edges and polygons, which the app never needed (they're picked on the processor; the GPU only answers depth).

## Where the time goes today

Measured on 2026-12-23 on the project's build machine, with release builds and nothing else running. The machine has two cores and no graphics card, so Mesa's software Vulkan driver, *lavapipe*, stands in for one. **Lavapipe does the graphics card's work on the processor, so its timings are not a real GPU's.** Use them to compare one frame with another and to see what kind of work dominates, never as frame rates to expect. The measurements were throwaway timing code, not kept in the repository; milestone 1 adds the counts and timings below as tests. The interface side of the heavy-mesh check (`ui`'s `heavy_mesh_check`) wasn't run for this plan: the machine was handed over to the sculpting speed fix's timings. Milestone 1 runs it.

### What the adapter offers (lavapipe, as CI has)

| | lavapipe |
|---|---|
| Multisampling | 4× |
| Largest storage buffer the shaders may read | 134 MB (128 MiB, wgpu's standard limit) |
| Largest buffer | 268 MB |
| Compute | yes (256 invocations a workgroup), 8 storage buffers per stage |
| Indirect drawing with a first instance, multi-draw with a count | no |
| GPU timestamps | no |

### Processor side

| Step | Measured | Target today |
|---|---|---|
| Turn the 3-million-polygon heavy shape into GPU geometry (background) | 2 353 ms | 3 000 ms |
| Update it after moving a polygon | 0.3 ms | 10 ms |
| **Update it after a big sculpting dab** (135 000 points) | **47.3 ms** (49 to 65 ms in other runs) | **15 ms: missed** |
| … of which: working out the shading normals of 136 579 points | 44 to 49 ms on one core (the app shares it between two) | |
| … of which: finding the points whose shading changes | 4 to 6.5 ms | |
| … and before it, finding what moved (`moved_since`) | 2.6 to 3.2 ms | |
| … and after it, uploading 418 ranges, 5 MB (`write_buffer`, on the window's thread) | 5.6 to 6.4 ms | |
| Check its shading once the stroke stops | 62.1 ms | 100 ms |
| Shade a mask over half of it | 48.6 ms | 50 ms (close) |
| Upload the heavy shape | 162 to 205 ms | |
| Its GPU memory | about 240 MB | |
| `set_draws` for 200 objects / 1 000 objects | 0.08 to 0.11 / 0.43 to 0.56 ms | |
| Recording a frame's commands | 0.2 to 1.6 ms | |

The dab's update is the one big processor cost. Each point's normal is worked out from its four polygons, so every polygon's facing is worked out four times. The paused branch's `mesh::reshade_moved` works each polygon out once; it's tested bit for bit against the old way, but has never been timed.

### Graphics side

A frame's work, counted from the code (a 1280 × 800 view, 4× multisampling):

| | Count |
|---|---|
| Render passes | 2, or 3 with cavity or the selection outline |
| Draws over the whole view | backdrop, grid square (most of the view), cavity, selection outline: up to 4 |
| Smoothing multisampled images into plain ones | 2 (colour and facing) |
| Draws per object | faces (1, or one per material slot when painted), outline shell, edges, points: up to 4, each setting its bind group |
| Images per view | colour 4 × 4 bytes, facing 4 × 8, depth 4 × 4, finished colour 4, finished facing 8: **76 bytes a pixel**, so 77 MB for 1280 × 800, 158 MB for 1920 × 1080 and 630 MB for a 4K view |
| Per-object data | 480 bytes (512 with the GPU's alignment), 256 of them the palette |

Frame times on lavapipe (each the average of five frames):

| Scene | 1280 × 800, 4× smoothing | 1280 × 800, no smoothing | 640 × 400, 4× |
|---|---|---|---|
| Empty: backdrop and grid | 83.7 ms | 23.6 ms | 25.6 ms |
| Empty: backdrop only | 61.7 ms | 10.2 ms | 16.6 ms |
| 200 objects of 5 000 polygons | 1 103 ms | 385 ms | 936 ms |
| … with edges | 2 618 ms | 1 348 ms | 2 475 ms |
| Heavy shape, 3 million polygons, shaded | 1 316 ms | 691 ms | 1 280 ms |
| … with cavity | 1 262 ms | 760 ms | 1 307 ms |
| … with cavity and the selection outline | 1 256 ms | 827 ms | 1 286 ms |
| … with edges (strips, faint) | 4 554 ms | 3 704 ms | 5 424 ms |
| … with every point as a dot | 4 183 ms | 2 510 ms | 4 116 ms |
| … with a matcap | 1 513 ms | 747 ms | 1 298 ms |
| **… behind the camera** (nothing of it on screen) | **300 ms** | 264 ms | 279 ms |
| **… far away** (a few pixels across) | **1 003 ms** | 905 ms | 562 ms |

What this shows, as far as lavapipe can:

- **Vertex work is about a quarter of a heavy frame, and it's paid even when the shape can't be seen** (300 ms with it behind the camera). Skipping what's off screen saves all of it.
- **Tiny triangles cost nearly as much as big ones.** A few pixels across, the shape still takes 0.9 to 1 s: the cost is the six million triangles, not the pixels. Only drawing fewer triangles from afar helps.
- **Edges and dots are the heaviest parts.** Each adds 2 to 3 s for 6 million edges or 3 million points (`leave_out_dense` already leaves them out from afar).
- **Cavity and the selection outline cost little** next to the surfaces (lost in the noise). The backdrop and grid cost 10 to 24 ms without smoothing.
- **Multisampling costs lavapipe five or six times over on whole-view work**, and twice on a heavy frame. A real graphics card does it in hardware for much less, but software drivers (and CI) pay this.

**On a real weak laptop GPU**, as an estimate and not a measurement: an Intel UHD 620 class chip draws about a billion triangles a second at best and shares 25 to 35 GB/s of memory with the processor. The heavy shape's 6 million triangles then take about 6 to 12 ms a frame, its edges as 12 million strip triangles another 12 to 25 ms, and a 1080p view's 4× images are about 160 MB of memory traffic a frame. Orbiting the heavy shape on such a laptop runs at about 30 to 60 frames a second today; culling and simpler drawing from afar are what keep it smooth.

## Competing approaches

For each big change, two or three ways compared, judged by **fast** (what it saves), **smooth** (no hitches, no popping) and **robust** (works on every driver CI and users have, and is easy to test). One is recommended; the choice is listed under [Choices to review](#choices-to-review).

### 1. How a frame is put together

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **A render graph**: passes declare what they read and write; the graph orders them, makes their images and leaves out what's unused | same | same | flexible, but a system of its own to test: general machinery for a frame of four to six passes |
| **A fixed list of stages** (recommended): `Backdrop`, `Surfaces`, `ScreenEffects`, `Lines`, `Overlay`, `OnTop`, each a small type with `enabled(&FrameSetup)` and `record(…)`, run in order by one loop; pipelines made from one table of `PipelineSpec`s (shader, blending, depth, targets, layout), so a new pipeline is one entry | same | same | simple to read and test (each stage on its own, the order in one list); the order is fixed in code, which is what a modelling viewport wants |
| **Keep the one function** | same | same | every new effect touches the whole function |

Recommended: **a fixed list of stages and a table of pipelines.** With it come:
- all of a view's settings in one `FrameSetup` (today's `FrameParams` plus the switches now set on the renderer);
- placements kept per view, so the four views could share one submit later;
- the pipelines made once per device and shared by the Material previews (`Arc<Pipelines>`);
- the old test shape's face path removed (tests use object meshes).

### 2. Skipping what's off screen (culling)

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **Per object**: each object's box tested against the view before drawing | saves all of an off-screen object (300 ms of lavapipe's heavy frame) | no change | exact and simple; the boxes exist (`Mesh::bounds`) |
| **Per chunk as well** (recommended): heavy meshes' triangles grouped by place into chunks of about 16 000 (about 375 for the heavy shape), each with a box refitted when a dab moves its points; only chunks in view are drawn, with neighbours joined into one draw | also saves the part of a heavy shape that's off screen when you zoom in on it | no change | the boxes are worked out on the processor, where the moved points already are; chunks stay inside each material slot's part, so painted surfaces keep working |
| **On the GPU**: a compute pass tests chunks and writes the draws (indirect drawing) | fastest for huge scenes | same | needs indirect drawing with a first instance and multi-draw with a count, which lavapipe lacks, so CI couldn't test it |

Recommended: **per object, and per chunk for meshes of 200 000 triangles or more**, on the processor. Picking is culled the same way: only objects (and chunks) whose box is crossed by the ray under the mouse are drawn into the pick image, so a cursor-point orbit on the heavy shape no longer draws all of it. Faces stay drawn from both sides (open shapes must show from behind), so there's no back-face culling.

### 3. Simpler drawing for heavy shapes (level of detail)

The app already has game LODs for export ([manual: levels of detail](../manual/levels-of-detail.md)). This is different: a **simplified drawing** used only on screen. Its user-facing name avoids "LOD" to keep the two apart.

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **None**: rely on culling | nothing gained from afar (1 s of lavapipe's frame at a few pixels) | no popping | nothing to go wrong |
| **A simplified copy, swapped by size on screen** (recommended): for a mesh of 200 000 triangles or more, a copy with about an eighth of the triangles (points merged on a grid, which works for any shape) is built in the background after the shape settles. It's drawn when the shape's edges would be under about 1.5 pixels apart on screen (the spacing `leave_out_dense` already works out); otherwise, and always while its points are moving, the full shape is drawn | about 8× fewer triangles whenever the shape is small on screen | the swap happens only where triangles are smaller than a pixel, so it can't be seen; a stale copy is never shown | simple, tested by pictures; costs memory (about an eighth more) |
| **A hierarchy of clusters** that changes detail across the shape (as some game engines do) | best | best | far too much machinery for a modelling viewport, and GPU-driven drawing that CI can't test |

Recommended: **a simplified copy swapped by size on screen.** There's also a choice for the project lead: whether it may stand in for the full shape **while the view moves** too. That makes orbiting faster on weak laptops, but the shape looks rougher for a moment. Recommended: no.

### 4. Drawing driven by the GPU

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **Draws recorded on the processor** (recommended, as now) | recording a frame is 0.2 to 1.6 ms and `set_draws` 0.5 ms for 1 000 objects: not where the time goes | same | works on every driver |
| **Object data in one storage buffer**, read by the draw's instance number | fewer bind-group changes | same | storage in vertex shaders is missing on some old GPUs |
| **Indirect, GPU-written draws** | only matters for tens of thousands of objects | same | lavapipe lacks the features, so CI can't test it |

Recommended: **keep recording draws on the processor**, and write the uniform buffer only when a view's draws change. Game-asset scenes have tens to hundreds of objects.

### 5. How the drawing follows moved points

The big dab's update takes 47 ms against its 15 ms target, almost all of it working out normals.

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **Each moved polygon once, on the processor** (recommended): the paused branch's `mesh::reshade_moved` looks at each polygon that turned once (its facing and corner angles), then each point adds up its polygons. The vertex buffer is split into two streams: *hot* (position and normal, 24 bytes) and *cold* (material, UV, colour, 16 bytes). A dab then uploads 24 bytes a vertex instead of 40, in joined ranges | about a quarter of the normal work and two-fifths less to upload; expected about 10 to 15 ms on two cores | same | exact, tested bit for bit against the old way; the normals stay the processor's, the same ones export uses |
| **Keep facings between frames** on the processor, updating only polygons that turned | a little faster again | same | memory for 6 million facings (72 MB) that must never go stale (undo, remesh, masks) |
| **Normals on the GPU** in a compute pass: upload only the moved positions and work facings and normals out there | fastest on a real GPU (the upload is 12 bytes a point) | same | needs adjacency lists on the GPU (about 100 MB for the heavy shape); normals can differ from the processor's in the last bits; on lavapipe the work is the processor's anyway, so CI shows no gain |

Recommended: **each moved polygon once, with hot and cold streams.** If that can't reach 15 ms on two cores, the next step is keeping facings between frames, and only then (as a recorded choice) changing the target. The GPU way stays a later option for much bigger meshes. The edge strips read positions from the hot stream only.

### 6. Smoothing edges (anti-aliasing)

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **4× multisampling** (as now) | cheap on real GPUs (done in hardware), five or six times the cost on software drivers; four times the memory for the images | clean edges of shapes and lines, nothing shimmers | exact, and works with lines hidden behind surfaces |
| **A smoothing pass after drawing** (FXAA, SMAA) on single-sample images | the least memory | softens thin lines and the grid, which then shimmer | simple |
| **Smoothing over time** (TAA) | cheap | ghosts behind moving points and dragged gizmos | needs motion data |

Recommended: **keep 4× multisampling as the standard**, and add to it:
- **Smooth coverage on strips and dots:** their shaders fade their last pixel by how much of it they cover. Edges and the overlay's lines and points then look smooth with any smoothing, and better than now with 4×.
- **A Smoothing setting** (Settings → Viewport → Smoothing: Automatic, 4×, Off). Automatic is 4×, except on a software driver (where it costs five times as much), which gets Off.
- **A smaller facing image:** `Rgb10a2Unorm` (10 bits for each direction, and 2 bits for "surface" and "selected") instead of half floats. That saves 20 bytes a pixel (76 → 56; a 1080p view 158 → 116 MB), with reference pictures checking that cavity is unchanged.

### 7. Cavity and the selection outline

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **One triangle over the whole view for each** (as now) | each reads the facing image at every pixel of the view | fine | works |
| **One screen-effects stage** (recommended): cavity, the selection outline and (later) soft corners in one shader reading the facing and depth images once, cut to the part of the view the objects cover (a scissor round their boxes on screen) | half the whole-view passes, and nothing for empty parts of the view | same | the same pictures, checked by reference pictures |
| **Cavity from the mesh's curvature**, worked out per point | no screen pass | the same at every zoom (but crease lines no longer follow screen pixels) | curvature must follow every dab: a heavy cost for sculpting |

Recommended: **one screen-effects stage, cut to what the objects cover.** The facing image's flags get clear names (`SURFACE`, `SELECTED`).

### 8. Drawing again only what changed

| Way | Fast | Smooth | Robust |
|---|---|---|---|
| **The whole picture again, or the last picture** (as now) | a hover frame on the heavy shape draws all 6 million triangles again | fine | simple |
| **Keep the surfaces, draw only the lines and overlay** (recommended): after the surfaces and screen effects, a copy of the multisampled colour is kept and the depth stored. When a view differs from its last picture only in its overlay, edges or points (hovering, selecting elements, the Edges switch), the copy is put back and only the lines and overlay are drawn | a hover frame becomes a copy plus the line stages: on lavapipe from 1.3 s to about a tenth of a second, on a real GPU a millisecond or two | no change | `ViewportView` gains `same_surfaces` beside `same_picture`, every field named once in one of them; the copy costs 16 bytes a pixel and is kept only for heavy views (a million triangles or more) |
| **Only the part of the view that changed** (scissored redraws) | best for tiny changes | same | the grid, fading lines and perspective make "what changed" hard to know exactly, and stale pixels easy to leave |

Recommended: **keep the surfaces and draw only the lines and overlay**, used when the scene's surfaces are heavy (a million triangles or more), which is where it matters.

### 9. What lavapipe and CI allow

CI runs the GPU tests on lavapipe, as this machine does. Lavapipe allows storage buffers in vertex shaders (up to 134 MB), compute and 4× multisampling, but not indirect drawing with a first instance, multi-draw with a count or GPU timestamps. So:

- **Nothing in the plan needs indirect or GPU-driven drawing.** Nothing in milestones 1 to 6 uses compute (it stays possible for normals later).
- **Frame cost is counted, not timed, in CI.** Each frame fills a `FrameStats`: passes, draws, triangles and vertices sent, whole-view passes, pixels × samples drawn, and bytes uploaded. Tests check budgets on it, such as "a heavy shape behind the camera sends no triangles" and "a hover-only frame sends no surface triangles". Lavapipe timings are printed by an ignored check, `render`'s `frame_cost_check`, run with the heavy-mesh check.
- **Reference pictures:** small (256 × 160) pictures of fixed scenes, drawn with lavapipe and compared with stored PNGs. Each pixel must be within 3 levels, with at most 0.5% of pixels further off, since Mesa versions differ slightly. They're stored in `crates/render/tests/pictures/` (with its README), made again on purpose with `BLESS_PICTURES=1`, and looked at before committing. The `image` crate already in the workspace reads and writes them.
- **The storage limit:** a mesh whose hot stream is over the limit (about 5.5 million points at 24 bytes) keeps one-pixel edges, as now. The split raises today's limit (3.3 million points at 40 bytes).

## Looks to offer

Each look is a choice with a recommended option, its cost on a weak laptop GPU (an Intel UHD 620 class chip at 1080p, estimated), whether it's on as standard, and where its switch lives. **None adds keys or mouse actions.** The soft studio look stays the standard, and the Classic look ([0230](../decisions/0230-viewport-looks.md)) stays exactly as it is, with every new look off.

| Look | What you'd see | Recommended | Cost (weak laptop, 1080p) | On as standard | Switch |
|---|---|---|---|---|---|
| **Soft corners** (screen-space ambient occlusion) | a gentle darkening where surfaces meet and in deep folds, so pieces sit together and sculpted forms read | build it, at half resolution, soft and faint | about 1 to 2 ms a frame | **Ask now** (recommended: off, one click away) | Display → Soft corners, beside Cavity; the Show list on the Paint and Sculpt pages |
| **Baked soft corners for sculpts** (per point) | the same, worked out once on the sculpt | **leave out** | seconds of background work for a heavy sculpt after every stroke | – | – |
| **Shaped soft shadows** on the ground | each object's real outline as a very soft shadow under it, in place of today's round patches | **leave out**: the project lead chose to keep the round patches (2026-12-23) | about 1 ms when objects change | answered: no | – |
| **Shadows on the objects themselves** | objects darkening each other and themselves | **leave out**: hard to keep soft, fights the studio look, needs care against flicker | 2 to 4 ms | – | – |
| **Smoother edges and wireframe** | edges, overlay lines and dots with smooth sides at every zoom and slope | build it (part of approach 6) | nothing measurable | on | nothing to switch; Settings → Viewport → Smoothing for the 4× |
| **No banding in the backdrop** | the smooth grey gradient without visible steps | build it: a faint, fixed noise below one colour level | nothing measurable | on | none |
| **A gentle highlight roll-off** (tone mapping) | very bright spots (white materials under the key light and shine) fading softly to white instead of flattening | build it in the lit looks, per pixel, leaving mid-tones as they are | nothing measurable | on in Default, Studio, Dusk and Custom; off in Classic | none (Classic is the way back) |
| **Better matcaps** | matcaps drawn from pictures made in code at start-up instead of a formula, with a soft rim light and two more materials (a soft grey studio clay and a warm skin), so forms read better while sculpting | build it | nothing measurable | Clay stays the standard matcap | Sculpt mode's Look button (as now) |
| **Glow** (bloom) | painted glow spilling softly round itself, as engines show it | build it **only for the painted Realistic and Godot previews**, where glow maps are checked | about 1 to 2 ms, only in those previews | on in those previews | the preview's list (as now) |
| **Depth of field** | the background blurred | **leave out**: it blurs what you're working on | – | – | – |

## Milestones

Six milestones, one pull request each, in this order: first the structure and the means to prove nothing changed, then speed, then looks built on both. Each has its reference pictures, its numbers and its tests. No milestone adds keys, mouse actions or file format changes (the new settings are saved with the view options, as the looks are).

Numbers are measured on the build machine (two cores, lavapipe), as above. The "lavapipe frame" rows compare frames; they never promise frame rates.

### Milestone 1: Stages, one table of pipelines, and reference pictures ✅

*Structure. Nothing you can see changes.*

- **Builds:**
  - the fixed list of stages and `FrameSetup` (every switch in one place, per view);
  - the table of `PipelineSpec`s, with pipelines made once per device and shared with the Material previews;
  - placements kept per view;
  - the old test shape's face path and `PickDepth` removed;
  - the facing image as `Rgb10a2Unorm` with named flags;
  - `FrameStats` and its budgets;
  - the reference-picture harness, with about fifteen scenes blessed from today's drawing *before* the rework (every look, cavity, the selection outline, edges, points, the overlay, painted, checker, stretch, matcaps, the mask, outlines, a flat view, an empty view), so the rework is checked against them;
  - `frame_cost_check` (ignored, printed with the heavy-mesh check), and the interface's heavy-mesh check run;
  - a start-up check for storage in vertex shaders, falling back to one-pixel edges;
  - DESIGN.md §4.6 corrected.
- **Tests:** the reference pictures (normal); each stage's `enabled` for every combination of switches (edge); an empty scene, a scene of only cutters and a zero-sized view (edge); a broken `PipelineSpec` refused with a plain message in debug builds (failure); `FrameStats` budgets for each scene (regression); every existing GPU test passing unchanged; making a Material preview builds no new pipelines (regression); edges drawn as one-pixel lines when storage in vertex shaders is missing (failure).
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | A 1280 × 800 view's images | 77 MB | 57 MB or less |
  | A 1920 × 1080 view's images | 158 MB | 116 MB or less |
  | Lavapipe frame, heavy shape shaded, 4× | 1 316 ms | no slower (within 5%) |
  | Lavapipe frame, empty view | 83.7 ms | no slower (within 5%) |
  | Opening a Material preview | builds its own shader and 17 pipelines | builds none |

- **You'll notice:** nothing should look different (the reference pictures prove it), a little less graphics memory, and the Material mode's preview opening a touch quicker.

#### What it built

- **Stages** (`render::stages`): `Backdrop`, `Surfaces`, `ScreenEffects`, `Lines`, `Overlay` and `OnTop`, each a small type with `enabled(&FrameFacts)` and `record`, run in order by `record_frame`. Consecutive stages of one pass share a render pass; the screen-effects pass is begun only when cavity or the outline draws (so an empty scene with cavity on draws no pass over the view). `FrameFacts` is plain flags worked out from the frame, so every combination of switches is tested without a GPU (2 048 of them).
- **`FrameSetup`**: `FrameParams`, the view, and every switch (faces, cavity, grid, edge width, the selection's outline). The renderer's `set_show_faces`, `set_show_cavity`, `set_show_grid`, `set_edge_width` and `set_selection_outline` are gone; `render` takes a `FrameSetup` and returns a `FrameStats`.
- **One table of pipelines** (`render::pipelines::SPECS`, a `PipelineSpec` per `PipelineKind`), made by `Pipelines::new` into an `Arc`. `PipelineSpec::check` names what's wrong in plain words; a debug build stops on a broken entry. The app shares one set per window (`app::gpu::shared`, keyed by the window's render state): every scene tab and both Material previews draw with it, so a new tab or preview builds none. (A cache inside `render` keyed by the device was tried first: wgpu's device ids repeat between instances, so two test devices looked the same. Sharing is explicit instead, `ViewportRenderer::sharing`.) There are 14 pipelines now (16 before, which the plan counted as 17: the test shape's two are gone).
- **Placements per view:** one uniform buffer with a part per view, laid out again (and grown) only when a view needs more room; a view's placements are written only when they changed. Picking looks at the view drawn or placed last.
- **The old test shape is gone** (`Shape`, `FaceVertex`, `MeshInstance`, `CUBE_COLOR`, `TEST_CUBE_SIZE`, the `Faces` and `PickDepth` pipelines, `face_vs`, `face_fs`). The GPU tests' 2 m test cube is now an object mesh, placed by a small wrapper in the tests (`Renderer`) that also keeps the switches a test sets, so every existing GPU test kept its checks.
- **The facing image** is `Rgba8Unorm`, not `Rgb10a2Unorm` as planned (choice 16): the facing across the screen in red and green, `FACING_SELECTED` in blue (the facing towards the camera it held before was never read) and `FACING_SURFACE` in alpha, read by `facing_is_surface` and `facing_is_selected`. A smoothed pixel reads 1 only where its flag covers all its samples, as before. 8 bits keep the pictures within a level (a close, smooth ball with cavity included), and the 10-bit format drew the heavy shape 5% slower on lavapipe (it packs each sample), against 0 to 2% for 8 bits.
- **`FrameStats`**: passes, draws, vertices, triangles, one-pixel lines, draws over the whole view and the samples they cover, bytes uploaded since the last frame. Each reference scene has a budget (passes, draws, triangles, whole-view draws), today's counts.
- **Reference pictures** (`crates/render/tests/pictures.rs`, stored in `tests/pictures/` with a README): eighteen scenes, blessed from the old renderer before any rework (the first seventeen in the branch's first commit; `cavity_close` drawn by the old renderer afterwards). After the rework every picture matches exactly except `cavity` and `cavity_close`, at most 1 level off. A change that a person would see fails them (checked by making cavity's ridges twice as strong: 8% of pixels off, the test fails and saves the picture and its difference).
- **`frame_cost_check`** (`crates/render/tests/frame_cost.rs`, ignored, in `tools/heavy/heavy-check.sh`): the plan's table, timed on this machine's GPU, with each frame's counts.
- **Storage in vertex shaders** checked at start (`GpuSupport::of`, wgpu's `VERTEX_STORAGE`, and the device's limit): without it the strips' pipeline isn't made and every mesh's edges are one-pixel lines.
- **DESIGN.md §4.6** says what picking really does (points, edges and polygons on the processor; the GPU only reads depth) and how a frame is drawn.

**Measured** (2026-12-23, release builds, lavapipe on the build machine; old and new runs interleaved to cancel the machine's drift):

| What | Before | After | Target |
|---|---|---|---|
| A 1280 × 800 view's images | 77 MB | 57 MB (56 bytes a pixel) | 57 MB or less ✅ |
| A 1920 × 1080 view's images | 158 MB | 116 MB | 116 MB or less ✅ |
| Lavapipe frame, heavy shape shaded, 4× (average of 7 runs of 12 frames) | 2 050 ms | 2 090 ms (+1.9%) | within 5% ✅ |
| Lavapipe frame, empty view, 4× (average of 3 runs of 12 frames) | 82.0 ms | 70.8 ms | within 5% ✅ |
| Opening a Material preview or a new tab | its own shader and 16 pipelines | none | none ✅ |

Edges and dots drew no slower either (interleaved, 3 runs of 4 frames: the heavy shape's edges 6 460 → 6 150 ms, every point as a dot 7 410 → 6 790 ms). The heavy frame takes about 2 s here, not the 1.3 s measured for this plan: the camera of `frame_cost_check` is closer, so the shape covers more of the view. Compare rows of one run, never runs of different days.

### Milestone 2: The drawing keeps up with sculpting ✅

*Speed. Takes over the renderer part of the paused branch `sculpt/heavy-check-misses`.*

- **Builds:** `mesh::reshade_moved` from the paused branch, used by `MeshGeometry::moved`; the hot and cold vertex streams (the edge strips reading the hot one); upload ranges joined by what an upload costs; `moved_since` on every core; the mask shaded into the cold stream only. If the paused branch's sculpting part merges first with `reshade_moved`, this milestone takes only what's left; if not, it carries `reshade_moved` with its tests.
- **Tests:** `reshade_moved` bit for bit against the old way (both kinds of shading, hard edges, polygons of many corners, loose points, polygons with no area; from the branch); hot and cold streams giving the same pictures as one stream (reference pictures); a mesh past the storage limit keeping one-pixel edges (edge); undo, a remesh and a mask change after many dabs leaving nothing stale (regression); the heavy geometry check's new rows.
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | Update after a big sculpting dab (135 000 points) | 47.3 ms | **15 ms** |
  | Upload after it (window's thread) | 5.6 to 6.4 ms | 2 ms |
  | Shade a mask over half the heavy shape | 48.6 ms | 25 ms |
  | Turn the heavy shape into GPU geometry | 2 353 ms | 3 000 ms (unchanged) |
  | Its GPU memory | about 240 MB | 240 MB or less |

- **You'll notice:** big brushes on heavy sculpts stutter less. A big dab's frame was about 30 ms of sculpting plus 45 ms of drawing; it becomes about 30 plus 15.

#### What it built

- **Two vertex streams** (`render::streams`). A mesh's vertices are two buffers on the GPU, read side by side: the *hot* stream (`HotVertex`: place and shading direction, 24 bytes) and the *cold* one (`ColdVertex`: material, UV and colour, 16 bytes). `MeshGeometry` keeps them as `hot` and `cold` (`vertex(i)` puts a whole `MeshVertex` together for reading). Moving points changes only the hot stream and a mask only the cold one. The edges' strips read places from the hot stream as storage (the shader's `VERTEX_FLOATS` is 6), and one-pixel edges and dots read the hot stream alone; surfaces and picking read both. GPU memory is the same (24 + 16 bytes a vertex).
- **The storage limit raised:** only the hot stream must fit the GPU's storage limit for strips, so a mesh keeps wide edges up to about 5.5 million vertices on the usual 128 MiB limit (3.3 million with one 40-byte record). Tested on a device made with a small limit: a mesh exactly at it keeps its strips, one vertex past it gets one-pixel lines.
- **Each turned polygon once, straight into its points' sums** (`mesh::reshade_moved_in_parts`, which `reshade_moved` is now made from). The sculpting fix's `reshade_moved` (pull request 361, merged first) looked at each turned polygon once, kept its corner weights in blocks, and then had every point look its polygons' weights up again. Now the points whose shading changes are shared out between the cores; each core goes through the turned polygons in order, looks at each one with a corner among its points once, and adds its weights straight to those points' sums (a point's further smooth groups, at hard edges, are chained in the order met). A point's polygons are added in the order the point lists them, whatever the number of cores, so the normals are still bit for bit what working each point out alone gives. A point at the rim of the dab, with polygons that didn't turn, is worked out alone as before. The polygons that turned and the points they reach are marked on every core in lists of bits, joined afterwards.
- **`MeshGeometry::moved` in one pass:** the renderer's work for every new normal runs inside the reshading, on every core: each smooth group's vertex gets its point's place and its normal as one `HotVertex` (before, each moved point's vertices were found in a pass of their own). The changed vertices are marked in a list of bits as they are written, and the ranges read from it.
- **`Mesh::moved_since` on every core:** the chunks that aren't shared are listed, then compared a share each.
- **Uploads in one go** (`ViewportRenderer::update_mesh`, which now takes a `VertexUpdate`: ranges of each stream, and the device): every range is copied into one staging buffer and from there to its place, all in one submission. One `write_buffer` a range made wgpu create a staging buffer for each of a dab's 418 ranges, which cost more than the bytes. Ranges are joined where the gap between two is under 4 096 bytes (`RANGE_COST_BYTES`: about what another range costs), so a dab's runs of vertices stay apart and close ones become one.
- **The mask in the cold stream only** (`MeshGeometry::shade_points`): a few changed points' vertices are found as before; a mask over many points (an eighth of the shape or more) is shaded a vertex at a time on every core, from the point each vertex is at (`vertex_point`, 4 bytes a vertex kept on the processor, 12 MB for the heavy shape), and uploads the 16-byte stream instead of all 40.
- **Tests:** the streams hold for every corner what the mesh says (place, normal, material, UV, colour), whatever the shading; a dab's streams and ranges are the same bits on 1, 2, 3, 4, 7 and 32 cores, and so are the moved points found; many dabs, a mask and undo back to the start leave nothing stale in a copy that only gets the ranges the updates name; a mask over everything on any number of cores against shading point by point; loose points, points that aren't in the mesh and nothing moved; ranges joined by cost. In `mesh`: `reshade_moved` bit for bit against the old way as before, now also with points numbered all over the shape (every polygon's corners among several cores' points), the sums of several groups at a point, and the parts on any number of cores. On a GPU: a dab uploads exactly 24 bytes a changed vertex and a mask 16 (`FrameStats::uploaded_bytes`); a shape followed through dabs, a mask, undo and a dab after another shape replaced it draws as the same shape uploaded whole (surfaces, strips and dots); another shape under the same key ignores an update meant for the old one; the storage limit. The heavy geometry check's rows are below.
- **Reference pictures:** all eighteen match as before (sixteen exactly, the two cavity pictures within a level, as since milestone 1). A nineteenth, `vertex_colours` (two materials and corner colours on a cube and a ball, the colours doubling vertices on the smooth ball), was drawn by the one-stream renderer before the split and is matched exactly, since no other picture showed a second material or a corner's colour.

**Measured** (2026-12-23, release builds, the build machine with nothing else running, before and after interleaved, three runs each; the upload on lavapipe):

| What | Before | After | Target |
|---|---|---|---|
| Update after a big sculpting dab (134 913 points, 136 579 vertices) | 30.6 to 32.0 ms | **13.3 to 13.9 ms** | 15 ms ✅ |
| … of which finding the points that moved | 2.6 to 3.2 ms (measured for this plan) | 1.3 to 1.5 ms | |
| … the stroke's next dabs, on average | not measured | 12.4 to 13.3 ms | |
| Upload after it (window's thread; 418 ranges) | 5.6 to 6.4 ms, 5.5 MB | 1.6 ms, 3.3 MB | 2 ms ✅ |
| Shade a mask over half the heavy shape | 43.5 to 46.4 ms | 8.0 to 9.3 ms | 25 ms ✅ |
| Upload that mask (window's thread) | 120 MB | 6.9 to 8.9 ms, 48 MB | |
| Turn the heavy shape into GPU geometry | 1 662 to 1 684 ms | 1 666 to 1 694 ms | 3 000 ms ✅ |
| Its GPU memory | about 240 MB | about 240 MB | 240 MB or less ✅ |
| Check its shading once the stroke stops (not this milestone's) | 52.5 to 55.3 ms | 53.7 to 55.1 ms | 100 ms ✅ |

The "before" here is the sculpting fix as merged (pull request 361), on the same machine the same hour. It measured 48.7 ms when that fix was built and 21.5 ms on GitHub's runner: the build machine shares its processor with others and was busier then, so compare columns of one row, not these with earlier tables. Where the dab's 13 ms go on two cores: adding up the turned polygons about 8 ms (nearly all of it the arithmetic of 135 745 facings and 543 000 corner angles), finding what moved 1.3, marking the polygons and points 1.8, writing the vertices 0.8, the ranges 0.2. The upload's 1.6 ms is the average of a stroke's first five dabs; from the third on it is about 0.9 ms (the first staging buffers cost more to make).

**Keeping facings between frames (choice 14) wasn't needed, and wouldn't have helped here:** every polygon in a dab's reach turns on every dab, so there is nothing kept to reuse. The target stands at 15 ms.

### Between milestones: clean outlines ✅

*Looks. A fault found by the project lead, fixed on its own ([decision 0318](../decisions/0318-surfaces-where-they-are.md)).*

The project lead (2026-12-23): round shapes and sculpts look "odd, like the edge goes outside the shape when it tries to smooth it". Faces were pushed back by their slope so their own edges lie cleanly on them; with both sides of faces drawn, that let the inside of a shape show through for a pixel or two along its outline (specks; with cavity a dark ragged band). The first reference pictures had been drawn with it.

- **Built:** surfaces drawn exactly where they are; a `BehindLines` stage (pass `LineDepth`) that draws them again as depth alone, pushed back as before, only in frames with edges, dots or the overlay; the ground's axes brought forward by the ground's slope; the selection's outline following the smoothed edge; `tests/silhouette.rs`; two reference pictures (`round_outline`, `round_outline_wires`), and fifteen made again (each changed only along its shapes' outlines).
- **Cost:** frames without lines as before. A frame with edges, dots or the overlay sends its surfaces' triangles twice, the second time as depth alone. Measured on lavapipe, 3 million polygons, 1280 × 800, 4×: see the pull request.
- **For milestone 4:** the depth kept with the surfaces must be the lines' (pushed) one, made the first time a view has lines; whether a view has lines is then part of what `same_surfaces` compares.
- **For milestone 5:** the selection's outline already fades by coverage; the one screen-effects stage keeps `selected_share`.
- **Answered by the project lead (2026-12-24):** two questions of taste that came up with this fix. The standard sphere keeps its 24 sides and 12 rings ("Let's keep it at 24"), and the rim light stays as it is. Nothing was changed for either.

### Milestone 3: Draw only what can be seen ✅

*Speed.*

- **Builds:** objects outside the view skipped; heavy meshes in chunks with boxes refitted after dabs, and only the chunks in view drawn; picking drawing only what the ray under the mouse crosses; `FrameStats` counting what was skipped.
- **Tests:** an object just inside and just outside each edge of the view (edge); a mirrored and a scaled object's box (normal); chunk boxes after every brush and after undo match boxes worked out afresh (regression); a chunked painted mesh draws every material slot (normal); reference pictures unchanged; picking giving the same answers as before in every pick test (regression); a mesh with one triangle, and one with every triangle in one chunk (edge).
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | Lavapipe frame, heavy shape behind the camera | 300 ms | 15 ms |
  | Lavapipe frame, zoomed so a tenth of the heavy shape is in view | not measured (about the full 1 316 ms) | a third of the full frame or less |
  | Lavapipe pick on the heavy shape | about the 265 ms of its vertex work | 30 ms |
  | Refitting chunk boxes after a big dab | – | 2 ms |
  | Building the heavy shape's geometry, with chunks | 2 353 ms | 3 000 ms |

- **You'll notice:** heavy scenes stay smooth when what's heavy is off screen or you're zoomed in on part of it, and orbiting around the point under the mouse starts quicker on heavy shapes.

#### What it built

- **Each object's box tested against the view** (`render::cull`). Before a frame is recorded, the box round each placed object's vertices (in its own space, placed by its model matrix, so mirrored, scaled and turned placements are tested where they're drawn) is tested against the six sides of what the view shows. A box wholly past one side sends nothing: no surface, edges, dots or outline shell. A frame whose objects are all out of view draws as an empty one: no surfaces stage, and no pass over the view for cavity and the selection's outline.
- **Nothing in view is ever left out.** A box is taken as far as what's drawn round it reaches: half an edge's width and half a dot's size in pixels, an outline's width in the world. Then a pixel further (a vertex is snapped to a part of a pixel, and a one-pixel line is a pixel wide), and further still by more than the GPU's arithmetic can differ from the processor's (a share of the sizes of the numbers added up). A box that can't be tested (a position or a placement that isn't a number) is always drawn. Past the far end of a perspective view nothing is left out: depths crowd together there, closer than can safely be told apart, and nothing is ever 5 km away.
- **Heavy meshes in chunks** (`render::chunks`). A mesh of 200 000 triangles or more has its triangles grouped by place into chunks of at most 16 000 (375 for the heavy shape), each material slot's part on its own, and its edges grouped with them. The triangles are split in two across the direction they spread furthest in, each half split again, until every part is one chunk; inside a chunk they keep the order they had, and triangles in exactly the same place keep theirs, so what was drawn last is still drawn last. The split is the same on any number of cores. Each chunk has the box round the vertices its triangles and edges use; only the chunks in view are drawn, neighbours joined into one draw. A lighter mesh is one chunk, its triangles and edges in the order they were made, so everything light draws exactly as before. Every point as a dot, and the outline shell, go by the object's box (choice 39).
- **The boxes follow moved points, without costing a dab its time.** Each core gathers its moved vertices' new places for the boxes of their chunks while it works out their shading (`mesh::reshade_moved_in_parts` now makes each core's part with a function of the caller's). Each box remembers which vertex is furthest out on each of its six sides. A side whose holder stayed still stands, and a side the moved vertices now reach or pass is theirs: most new boxes are told exactly from that alone. Where a side's holder moved inwards the side may have drawn in, which only the chunk's vertices that stayed can tell. A move of up to 4 096 vertices (dragging points, edges or polygons, a small brush) reads them at once, so its boxes are exact. A sculpting dab has no time to (reading them cost one to two of its fifteen milliseconds on the build machine): the box is left as it was on that side, a little too big and never too small, and the chunk is noted as *loose* until it's fitted again exactly, which the app does when the shape is next shown unchanged (`MeshGeometry::settle_boxes`, 1.3 ms for a stroke's 26 chunks; choice 40). Undo, a mask, a remesh and a change of level need nothing special: undo is a move, a mask moves nothing, and a new shape is built afresh with chunks of its own.
- **Picking draws only what is under the mouse.** A pick's one-pixel image is tested the same way: only the objects, and the chunks of heavy ones, whose box the pixel's line of sight crosses are drawn, with a new vertex shader that reads places alone (`mesh_pick_vs`, the hot stream; choice 33 done). The answers are the same to the last bit.
- **`FrameStats` counts what was left out:** `culled_objects`, `culled_chunks` and `culled_triangles`. `FrameSetup::cull` (on as standard) turned off draws everything wherever it is, which must give the same picture: for comparing, and for ruling this out when something seems to be missing (choice 43). `ViewportRenderer::last_pick_stats` says what the last pick drew.
- **Tests.** Without a GPU: a box slid out through each edge of a perspective and a flat view a quarter of a centimetre at a time, in view all the way and left out between one and three pixels after its last corner; behind the camera and past the near end; six thousand boxes, turned, stretched and mirrored, seen by cameras all over (a third of them flat), none with any point in view ever left out; reach in pixels and in the world; boxes that can't be tested; chunks joined into runs; a pick's pixel. A mesh cut into chunks loses and doubles nothing; one triangle, everything in one chunk, no triangles at all, loose points; each slot's part on its own; the same chunks on 1 to 32 cores; boxes exact after moves of every kind (out, in, sideways, flattened onto a plane, gathered into a point, back to the start), after a real stroke of each of the fourteen sculpting brushes and after undoing it, fitted at once and left loose then settled; loose boxes never too small. On a GPU (`tests/culling.rs`): a scattered scene of chunked, mirrored and stretched shapes with wide edges, dots, outlines and the selection's outline from sixty cameras, each frame drawn with and without leaving out and the same to the last bit, with strips and with one-pixel lines; the heavy shape behind the camera sending no triangle; picks on a shape in chunks and whole giving the same point to the last bit from perspective and flat views and through mirrored placements; the boxes following a dab, undo and a settle on the GPU's side; a position that isn't a number. Deliberately breaking the margins, the box fitting and the holders' test each makes tests fail.
- **Reference pictures.** All nineteen matched as before (seventeen exactly, the two cavity pictures within a level, as since milestone 1). Eight more were drawn first by milestone 2's renderer, before anything was left out or cut into chunks, and were matched by the new one: `at_the_edges`, `mirrored_and_scaled`, `reaching_into_a_flat_view` (three cubes wholly outside a flat view whose 8-pixel edges, 12-pixel dots and 20 cm outline reach back in), `behind_the_camera`, `dense_whole` and `dense_close` (a ball of 201 600 triangles, in chunks), `painted_slots` (three material slots, each with its own texture) and `doubled_faces` (two balls in one mesh at the same place). Seven matched exactly; `dense_close` differed by one level in a few pixels, where see-through edges overlap and are now drawn in another order (choice 39). In five of them the light meshes are cut into small chunks. Every scene is also drawn with and without leaving out, and the two must be the same to the last bit: the slivers in `reaching_into_a_flat_view` are too few pixels for the pictures' tolerance to catch.
- **With the clean outlines merged in** (decision 0318 landed while this was built). The twenty-one pictures of `main` match exactly with leaving out on. The eight were made again on 2026-12-24 with the merged code, since the first drawing had the outline fault in it, and each was looked at beside its old one: only pixels along the shapes' outlines changed (the cubes' far edges, the balls' rims; 18 to 564 of 40 960 pixels, none in `reaching_into_a_flat_view`). Pictures are now made the plain way, with everything drawn and every mesh whole, and the test wants the drawing with leaving out the same as that within a level (choice 50). The lines' depth (`BehindLines`) is drawn from the chunks in view like the surfaces, and outline shells go by `seen.outline`. Whether that depth is drawn at all goes by the edges and dots *placed*, in view or not (choice 51).
- **Checks.** `frame_cost_check` gains the heavy shape seen close (a tenth of its triangles in view), a column of triangles left out and the time of a pick; the heavy geometry check gains the boxes after a dab, a dab that digs in, the chunks' count and memory, settling the loose boxes, and building without chunks to compare. CI's window job runs `tests/culling.rs` on lavapipe.

**Measured** (2026-12-24, release builds, lavapipe on the build machine with nothing else running, before and after in turn, three runs each; "before" is milestone 2). Both were measured before the clean outlines (decision 0318) were merged in. That fix sends surfaces a second time, as depth, only in frames with edges, dots or the overlay; this table's frames are shaded without any, and a dab's update and a pick don't go through it, so the rows stand. The machine was restarted since milestone 2 was measured and is less steady than it was, so compare columns of one row, never these with the tables above:

| What | Before | After | Target |
|---|---|---|---|
| Lavapipe frame, heavy shape behind the camera, 4× | 194 to 207 ms | 50 to 54 ms (an empty view: 57 to 58 ms) | 15 ms: read as "what an empty view costs" (choice 45) ✅ |
| … the same without smoothing | 158 to 175 ms | 11 to 14 ms (an empty view: 17 to 20 ms) | |
| Lavapipe frame, a tenth of the heavy shape in view, 4× | 381 to 437 ms | 284 to 343 ms (the full frame: 1 507 to 1 681 ms) | a third of the full frame or less ✅ (about a fifth) |
| … the same without smoothing | 223 to 263 ms | 97 to 131 ms | |
| Lavapipe pick on the heavy shape | 141 to 152 ms | 1.6 to 1.7 ms | 30 ms ✅ |
| Fitting the chunks' boxes after a big dab (done once more on its own) | – | 1.3 to 1.7 ms | 2 ms ✅ |
| Update after a big sculpting dab, 40 dabs a run: the quickest, and the middle one | 10.5 to 11.6 ms, 12.5 to 16.4 ms | 10.7 to 11.0 ms, 12.2 to 15.9 ms | 15 ms ✅ (no slower) |
| … the same dabs digging in | 10.6 to 11.5 ms, 12.3 to 15.9 ms | 10.8 to 11.7 ms, 12.6 to 16.3 ms | |
| Fitting a stroke's loose boxes again once it stops (26 chunks) | – | 1.3 ms | |
| Building the heavy shape's geometry, with chunks | 1 674 to 2 359 ms | 2 210 to 2 385 ms | 3 000 ms ✅ |
| Memory kept for its chunks (processor's) | – | 26.7 MB | |
| Lavapipe frame, heavy shape shaded (`frame_cost_check`'s view, which cuts off its top: 1.2 of its 6 million triangles left out), 4× | 1 522 to 1 694 ms | 1 507 to 1 681 ms | no slower ✅ |

What the numbers say:

- **Out of view costs nothing.** The frame with the heavy shape behind the camera is the empty view's frame: 3 triangles sent instead of 6 million. (It comes out a few milliseconds under the empty row: its camera looks along the ground, so the grid covers less of the picture.)
- **Zoomed in, the gain is the vertex work of what's out of view.** The plan expected the close view to cost about the full frame before; it was already a quarter of it, because a triangle outside the view only costs lavapipe its vertices, not its pixels. Leaving 5.4 of the 6 million triangles out saves that part: about 100 ms with smoothing, and more than half the frame without (where the pixels cost less). On a real graphics card the vertex work is most of such a frame.
- **A pick is nearly free now:** 48 000 triangles drawn (the chunks under the pixel, front and back) instead of 6 million.
- **The boxes cost a dab nothing measurable.** Each core gathers them while it works out the shading, and nothing is read again. The first version read the vertices that stayed in every chunk the dab reached, and cost 1.5 to 2 ms a dab; hence choice 40.
- **The heavy geometry check's single "big dab" row swings** between 13 and 23 ms on this machine today, before and after alike (14.4, 19.2, 23.3 before; 13.3, 19.8, 17.2 after), which is why the row above times forty dabs.
- **Cutting the heavy shape into chunks adds about half a second** to the two seconds it takes to build, in the background, once per new shape.

- **You'll notice:** as planned above. On the lead's machine, expect the gain when zoomed in on a heavy sculpt and when a heavy shape is off to the side; a heavy shape whole in view draws as fast as before.

### Milestone 4: Simpler drawing from afar, and redrawing only the overlay ✅

*Speed. Needs the answer to question 3.*

- **Builds:** the simplified copy of heavy meshes, built in the background once a shape settles (as the shading check is, [decision 0313](../decisions/0313-sculpting-speed.md)), swapped in by size on screen, never while points move or when stale; `ViewportView::same_surfaces` and the kept surfaces, so hovering and selecting elements in heavy views draws only the lines and overlay.
- **Tests:** a far heavy shape's reference picture the same with the copy as without, within tolerance (normal); the copy never drawn while points move, nor after an edit until it's made again (regression); a shape that simplifies to nothing (edge); `same_surfaces` and `same_picture` naming every `ViewportView` field between them, so a test fails when a new field is added to neither; a hover-only frame sending no surface triangles (`FrameStats`); the kept surfaces dropped on resize, a look change and sleep ([decision 0267](../decisions/0267-sleeping-tabs.md)); a failed multisampled copy at start falling back to whole frames (failure).
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | Lavapipe frame, heavy shape a few pixels across | 1 003 ms | 150 ms |
  | Lavapipe frame, hovering a polygon of the heavy shape | about 1 316 ms | 100 ms |
  | Building the simplified copy (background) | – | 1 s |
  | Its extra GPU memory | – | 35 MB or less |
  | Memory for the kept surfaces, 1280 × 800 | – | 17 MB, heavy views only |

- **You'll notice:** hovering and selecting points, edges and polygons on heavy shapes feels immediate, and a scene of many heavy pieces seen from afar stays smooth. Nothing looks different.

#### What it built

Two things, each with one rule above all others: **a kept picture is never shown stale, and a simplified copy is only drawn where it can't be seen.**

**Surfaces kept between frames** (`render::kept`).

- **What is kept.** A heavy view (a million surface triangles placed or more) at rest keeps a copy of its colour image as it is after the surfaces and the screen effects (the backdrop, the shapes, outline shells, cavity and the selection's outline), with all its samples, and leaves the depth image standing. A frame whose surfaces would come out the same copies that picture back and draws only what lies over it: the grid and soft shadows, the axes, edges, dots, the overlay and helpers on top. `FrameStats::surfaces_put_back` says so, and `surface_triangles` is 0.
- **Whether surfaces "would come out the same" isn't taken on trust.** With the copy, the renderer keeps a *print* of everything the surfaces were drawn from (`SurfacePrint`): what the shaders read of the frame (the camera, the image's size, the backdrop, the look and its lights, compared whole), which view, the switches, each placed object's surface (`SurfacePart`: its mesh, placement, faces, materials' colours, what its surface shows, outline, whether selected, whether drawn from a simplified copy), and how often the meshes, the outline shells, the painted textures and the checker image have changed. It puts the copy back only for a frame whose print is equal.
- **Forgetting something doesn't compile.** `FrameSetup` and `MeshDraw` are taken apart field by field where the print is made, so a new field has to be put with the surfaces or with what is drawn over them. What the renderer holds (meshes, shells, textures, the checker) is held in a `Watched`, which can be read freely but changed only through `change()`, which counts, or `change_unseen()`, which says in its name that no pixel changes (the boxes that what is in view is found by; binding the same textures again).
- **The app locks the same door a second time.** `ui`'s `ViewportView::same_surfaces` stands beside `same_picture`: every field named in both, only the overlay and the Edges switch left out of the first. When the view asks for anything else than it did last frame, or a heavy shape is on its way, the app tells the view's images so (`ViewportTarget::surfaces_changed`) whatever the renderer makes of it.
- **Not while the view moves** (choice 58). A frame is kept only when the frame before it had the same print. So orbiting, panning and sculpting cost nothing extra, and the first frame after the view comes to rest is drawn whole once more, with the copy; from the next on, only the lines.
- **The depth beside it** (choice 60) is the surfaces' own, or, in a frame with edges, dots or the overlay, the one pushed back for them (decision 0318). A frame that needs the other one draws the surfaces again as depth alone (stage `depth behind lines`, or the new `own depth again`, two pipelines without colour), which on lavapipe is 1.2 to 1.4 s of the 3 s a whole frame with a highlight takes on the heavy shape (worked out from the rows below); the copy stands. So on a shape with its edges shown, hovering never sends a surface triangle; on one without, the first highlight and its going each send them once, as depth.
- **A trial copy first** (choice 61). Some drivers have got copying multisampled images wrong. When the window's renderer is made, a tiny image is cleared to red, copied over a blue one and read back, without waiting; a copy that took only some of a pixel's samples comes back mixed. Until it is back and right, and for good if it comes out wrong, every frame is drawn whole.
- **Memory:** 16 bytes a pixel with 4× smoothing (4 without): 16.4 MB for a 1280 × 800 view, held only by heavy views that have come to rest, let go of when the view stops being heavy, is resized or its tab sleeps, and counted in `ViewportTarget::memory_bytes`.
- **A pick names its view** (`PickRequest::view`, `ui`'s `PickAsk::slot`), now that views hold different things (choices 25 and 44 closed).

**A simplified copy for afar** (`render::simplified`).

- **Where it is drawn** (choices 52 to 54). The plan's number, the full shape's edges a pixel and a half apart, turned out to show: the copy's triangles are then four and a half pixels across, a ridge wobbles and a rough surface turns coarser. So the measure is applied to what is drawn: the copy is used when **its own** edges would be under a pixel and a half apart, everywhere on the shape (measured where the shape's box is nearest the camera, and at the view's corner, where a perspective view stretches things most). The full shape's edges are then under half a pixel apart: smaller than the gaps between the four places a pixel is sampled at, so its own drawing is partly chance.
- **How "can't be seen" is measured.** Against the true picture, drawn with 64 samples a pixel, the copy is no further off than the full shape's own drawing with 4. `tests/far.rs` checks that right at the distance where the renderer switches (where the copy's triangles are at their biggest), for a smooth fluted ball, a cube with sharp edges and corners, and a ball rough down to single polygons: off the true picture by 3.7, 3.9 and 4.7 levels (of 255) in full, 3.5, 3.9 and 4.1 from the copy. With the plan's number the same measure fails (2.7 in full, 3.9 from the copy on the rough ball), and a test keeps that so.
- **Nothing is remembered about which drawing was used last.** A frame depends on the camera alone, so there is one distance where the drawing changes, the same from both sides, and a camera resting on it can't flicker.
- **Never on what is worked on or drawn on** (choice 57): an object whose points, edges or polygons are picked out (`MeshDraw::full_detail`, set by the app for a selected object in the Points, Edges and Polygons modes), with its edges or dots drawn, or with an outline shell, is always drawn in full; and what is under the mouse is always found on the full shape.
- **How it is made** (choice 55; `Simplifying::run`, on another thread). The shape's points are merged on a grid whose cells are three average edge lengths wide, which works for any shape, and only along the surface (two points in one cell become one only if edges inside that cell join them, so the two sides of a thin wall stay apart). Of each set of merged points the one is kept that strays least from the planes of the polygons round the set, measured with the decimator's error quadrics (`mesh::decimate::Quadric`, now public): a set on a hard edge keeps a point of the edge, a set at a corner keeps the corner. So **the copy's points are some of the shape's own points**, never moved. Each of its vertices stands for one of the full shape's vertices and takes its material, UV, colour and mask from it when the copy is uploaded; it faces as the surface merged into it does on average. Vertices the full shape keeps apart at one point (hard edges, seams, materials, colours) stay apart. The result is the same on any number of cores (it runs on one). About a seventh of the triangles.
- **The app's own decimator wasn't used** for it. It gives better shapes for the same count, and is what game levels of detail are made with, but takes about half a second for 100 000 triangles: half a minute for the heavy test shape, against half a second for merging on a grid.
- **It never goes stale** (choice 56): *dropped and made again*, not followed. The renderer lets go of a mesh's copy the moment its vertices change (`update_mesh`, `set_mesh`: a dab, a mask, undo, a remesh, another level) and takes one only for the shape it was made from (`mesh_version`, `set_simplified`: a copy that arrives late is refused). The app makes a new one on another thread once the shape has stayed still for 0.3 s, one shape at a time. Until it is ready the full shape is drawn, which by the measure above looks the same, so nothing pops. Following dabs in place would mean a second set of tables kept in step with every stroke, to speed up a view nobody is looking at closely while they sculpt.
- **Memory:** 27.8 MB on the graphics card for the heavy test shape (867 228 of its 6 million triangles), against the plan's 35.

**Counts** (`FrameStats`): `surface_triangles`, `simplified_objects`, `surfaces_put_back`, `surfaces_kept`, `copied_bytes`. **Switches** with no setting in the interface, as `cull` (choice 63): `FrameSetup::simplified_below` (`None` draws everything in full), `keep_surfaces`, `keep_from_triangles`.

**Tests.** Without a GPU: the plan a view follows (kept only at rest; the depth drawn again only when the other is needed; everything let go of when it may not keep); the print changing with each thing a surface shows and with none of what is drawn over it; `Watched`; the trial's verdict; every combination of the stages' facts (now with kept surfaces: 16 384); the copy of a dense ball (a closed shape stays closed, no point further than a cell from the copy), of a cube (all eight corners and every edge exactly kept, sides flat), of two sheets a tenth of a cell apart (never merged), with materials, UVs, colours and a mask, with custom normals; a shape that simplifies to nothing, one that keeps most of its triangles, places that aren't numbers; the same copy on 1 to 32 cores; how far apart edges are on screen. In `ui`: `same_surfaces` and `same_picture` naming every field between them, and thirty kinds of change each drawing the surfaces again. On a GPU (`tests/kept.rs`, `tests/far.rs`): the trial copy coming out right; ten scenes in which a frame that only changes the overlay draws no surface and is the same to the last bit as one drawn whole; the first highlight and its going drawing depth alone; **forty-five kinds of change to what the surfaces show, each drawing them again** and matching a renderer that never kept anything (the camera, the look and each of its lights, the backdrop, a placement, an object shown, hidden, selected, a material's colour, a matcap, a stroke of paint, another texture, the checker's image, an outline and its shell, moved points, a mask, another shape, the switches, a resize, a tab put to sleep and woken, the caller saying so); what lies over the surfaces changing without drawing them; a view in motion keeping nothing; a GPU that copies wrongly; each view keeping its own; the copy at the switch against the true picture; the plan's number caught by that measure; coming nearer and going away switching at the same place; what is worked on always in full; a copy gone the moment the shape changes and a stale one refused; picking the same to the last bit with and without a copy; materials, colours and the mask from afar. Breaking the guards on purpose (a stroke of paint not counted; the materials' colours left out of the print) makes the change test fail.

**Reference pictures.** All twenty-nine match as before, drawn as the app draws them, heavy meshes with their copies. One more, `far_heavy`: a ball of 201 600 triangles far away beside a cube, stored drawn in full; drawn from its copy it is within the pictures' tolerance (0.2% of pixels off by more than 3 levels, on the ball's rim).

**Measured** (2026-12-24, release builds, lavapipe on the build machine with nothing else running, before and after in turn, two runs each; "before" is milestone 3 with the clean outlines):

| What | Before | After | Target |
|---|---|---|---|
| Lavapipe frame, heavy shape a few pixels across, 4× | 607 to 700 ms | 237 to 274 ms | 150 ms: **missed** (below) |
| … the same without smoothing | 600 to 687 ms | 151 to 177 ms | |
| Lavapipe frame, heavy shape 175 pixels high, 4× | 2 026 to 2 091 ms | 391 to 444 ms | |
| … the same without smoothing | 1 086 to 1 129 ms | 198 to 218 ms | |
| Lavapipe frame, hovering a polygon of the heavy shape (no edges shown), 4× | 2 945 to 3 232 ms | 30 to 36 ms | 100 ms ✅ |
| … the same without smoothing | 1 242 to 1 471 ms | 8 to 10 ms | |
| … a polygon, zoomed in on a tenth of the shape, 4× | 461 ms | 22 to 23 ms | |
| … an edge, zoomed in, edges shown, 4× | 813 to 855 ms | 349 to 376 ms | |
| … a point, zoomed in, edges and dots shown, 4× | 1 565 to 1 953 ms | 1 324 to 1 404 ms | |
| … an edge, the whole shape in view with its edges, 4× | 5 951 to 5 996 ms | 2 899 to 3 066 ms | |
| Surface triangles sent by a hover frame (whole shape in view) | 9.5 million | none | none ✅ |
| Lavapipe frame, view moving, heavy shape with its edges, 4× | 6 133 to 6 531 ms | 5 508 to 6 064 ms | no change meant |
| Lavapipe frame, view moving, heavy shape shaded, 4× | 1 931 to 2 101 ms | 1 600 to 1 753 ms | no change meant |
| Building the simplified copy (background) | – | 500 to 680 ms | 1 s ✅ |
| Handing it to the graphics card, once (window's thread) | – | 15 ms, of which reading its vertices 7 to 9 | |
| Its extra GPU memory | – | 27.8 MB | 35 MB or less ✅ |
| Memory for the kept surfaces, 1280 × 800 | – | 16.4 MB, heavy views at rest only | 17 MB ✅ |
| Update after a big sculpting dab (five runs) | 16.1 to 21.7 ms | 18.9 to 26.1 ms | not this milestone's (below) |
| … the stroke's next dabs, on average | 17.2 to 19.8 ms | 16.3 to 20.5 ms | |

The rows a few pixels across, 175 pixels high and hovering compare the same program with the new drawing turned off and on (`FRAME_FULL=1`; `keep_surfaces` off), with milestone 3's own runs counted in where it has the row. The interface side of the heavy-mesh check is the same before and after, as it draws nothing: hovering over the heavy shape's polygons 1.0 to 1.2 ms a frame at worst, over its points 4.5 to 6.9 ms, clicking a polygon 2.8 to 4.6 ms.

What the numbers say:

- **Hovering no longer pays for the shape.** What is left of a hover frame is the copy, the grid and whatever lines are shown. Without edges that is a hundredth of what it was. With the whole shape's edges in view they are now nearly all of the frame (6 million strips), and zoomed in with dots shown the dots are: choice 64 says what would take those out too.
- **The clean outlines' extra cost is won back where the view rests.** A frame with edges sends its surfaces a second time as depth (decision 0318); over kept surfaces it sends them not at all, so hovering with edges shown takes half the time. While the view moves, a heavy shape with its edges shown costs what it did: its surfaces must be drawn, and it is never drawn from its copy.
- **The far-away target is missed with smoothing**: about 250 ms against 150. An empty view is 63 to 65 ms of that; the rest is the copy's 867 000 triangles. Without smoothing the frame comes close (151 to 177 ms). Putting the copy's vertices in the order they are drawn made no measurable difference. What would meet it is a second, still smaller copy for very far away (choice 68); at 175 pixels high, where a shape is still worth looking at, the gain is already nearly five times.
- **The big dab's row is over its 15 ms target on this machine today, before and after alike.** The machine is slower than when milestone 2 measured 13.3 to 13.9 ms (building the heavy shape's geometry takes 2.4 to 2.9 s today, the same before and after, against 1.7 then). Its code is untouched but for letting go of the copy, which is one small step on the window's thread. A single dab varies too much to rule out a millisecond; the average of a stroke's next dabs is the same.

- **You'll notice:** as planned above. Hovering and selecting on a heavy shape no longer waits for the shape to be drawn; on a shape shown without its edges the very first highlight still takes a moment longer than the ones after it. A heavy shape that is small on screen is drawn several times quicker. Nothing looks different.

### Milestone 5: Smoother edges and one screen-effects stage ✅

*Looks and structure. Needs the answer to question 4.*

- **Builds:** cavity and the selection outline in one screen-effects stage cut to what objects cover; smooth coverage on strips and dots; Settings → Viewport → Smoothing (Automatic, 4×, Off); no banding in the backdrop; the gentle highlight roll-off in the lit looks; the manual's Settings and "Seeing and checking" pages.
- **Tests:** reference pictures of edges at shallow slopes, dots, the overlay and the grid with and without 4× (normal); cavity and outline pictures unchanged within tolerance (regression); Classic's pictures exactly unchanged (regression); the setting saved and read, with an unknown value read as Automatic (round trip, fuzzed with the view options); a software driver choosing Off on Automatic (normal); the backdrop's steps under one level (normal).
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | Lavapipe frame, heavy shape, cavity and outline, 4× | 1 256 ms | no slower |
  | Lavapipe frame, empty view, Smoothing Automatic (Off on lavapipe) | 83.7 ms | 25 ms |
  | Whole-view passes in a frame with cavity and the outline | 4 | 3 |

- **You'll notice:** crisper, smoother edges and wireframe, no stripes in the backdrop's gradient, softer highlights on white materials, and a Smoothing setting for slow computers.

#### What it built

**Classic is drawn exactly as before**, and so is everything about the other looks that this list doesn't name. One switch in the renderer, `FrameLook::finish`, turns the finer finish on: every look but Classic has it (choice 69).

**Lines that smooth themselves** (`strip` and `strip_cover` in the shader).

- **Edges and the overlay's lines** give each pixel the share of it that the line covers, worked out in the fragment shader from the line itself. Four samples can only tell quarters of a pixel, so a thin line at a shallow slope ran as a row of beads; now it fades evenly from pixel to pixel at every slope, the same with and without 4×. The strips' triangles reach a little further to each side for it (0.9 of a pixel with 4×, so that every sample of a touched pixel is drawn; half a pixel without).
- **The ground's axes** are drawn the same way (choice 70); they were the GPU's own one-pixel lines, which without samples are plain stairs.
- **Dots already faded their last pixel** and are as they were (choice 71).
- **Edges under three pixels long on screen are left to the samples** with 4× (choice 79): too short to show a slope, and on a heavy shape there are millions of them.
- **An edge's ends aren't faded** (choice 72): they stop where the edge does, so edges end to end share the pixels at a joint without covering any twice.

**The Smoothing setting** (Settings → Viewport → Smoothing: Automatic, 4×, Off; `ui`'s `Smoothing`).

- **Automatic** is 4×, or Off when wgpu says the adapter is a processor (Mesa's lavapipe, Windows' own software driver).
- **Changing it while the app runs can leave nothing stale**, by how it is built rather than by care: the samples are a property of a view's *images*. A view whose images have another number of samples than its setting asks for gets new ones, and the surfaces it kept go with the old ones. The renderer draws with the pipelines that fit the image it is given: a set for each number of samples, made the first time one is drawn with, shared by every tab and preview and kept, so switching back builds nothing. The trial copy (milestone 4) is made for each number of samples on its own. Meshes, textures and placements don't depend on it. The Material preview follows the setting.
- It is saved with the view options; a value it doesn't know reads as Automatic, and the options beside it are kept.
- **With Off**, shapes' outlines and polygon tints have small steps, and the selection's outline follows the shape's; edges, lines, dots, the grid and the axes look as with 4×. Without samples the outline can't read how much of a pixel the shape covers, so it looks at every pixel within its reach (not in eight directions), and its outer side fades evenly.

**One screen-effects draw** (`effects_fs`). Cavity and the selection's outline read each pixel's facing once and are laid on together, over the part of the view that the surfaces' boxes cover (`cull::Volume::covers`, a rectangle; without cavity only the selected ones). It takes the same margins as leaving out does, and the test that draws every scene with and without leaving out holds it to the same picture, to the last bit. With nothing selected the outline isn't looked for.

**No banding in the backdrop.** Each pixel is nudged by a fixed amount of at most half a level, so a level gives way to the next pixel by pixel instead of along a line. Never more than a level off, the same every frame, and none in flat views, whose backdrop is one colour. (The depth image isn't read by this stage yet: soft corners, milestone 6, add that.)

**Highlights that roll off.** In the lit looks (plain, vertex colours, checker, and painted surfaces in Lit), light above 0.8 bends smoothly towards white instead of being cut off at it. **Everything up to there, level 231 of 255, is exactly as it was**, so the standard grey, and any material that isn't nearly white, look the same. A white material gets at most 8 levels darker, and shows its form where it was flat white (on a white cube and ball in Studio, 28 611 pixels of pure white before and none after).

**Tests.** On a GPU (`tests/smoothing.rs`): a line's pixels against what it truly covers of them, counted at 1 024 places a pixel, at seven slopes and two widths, with 4× and without (off by less than 0.04 on average); the same for edges; edges a pixel or two long exactly as before; a line running behind the camera; the backdrop's rows changing by under a level, and never a level off the old picture; white rolling off, and everything up to level 230 the same to the bit; one draw for the effects, over a tenth of the view or less for a small ball, the same picture as over the whole view; the outline's area with and without samples; one renderer drawing 4× and Off images in turn, with kept surfaces in each, always as a renderer that knows no other. In `app`, on a graphics device without a window (`gpu/smoothing_tests.rs`): two tabs of four views and two previews each, switched six times, every picture the same as a new tab's, two sets of pipelines made in all, and a tab put to sleep and woken under another setting. Without a GPU: the effects' area holding every point of four thousand boxes turned, mirrored and stretched; when lines fade their sides; the setting in the Settings window, in the views and the preview, shared between tabs, saved and read, with two thousand random words read as Automatic. Every scene of the reference pictures is now drawn with and without leaving out for both finishes and both numbers of samples.

**Reference pictures.** The twenty-two in the Classic look match without being made again, to the last level (`points` is off by 2 levels in 2 pixels, as since decision 0318). The eight in other looks were made again and looked at one by one: `standard_look`, `studio_look`, `dusk_look`, `outlines`, `round_outline`, `dense_whole` and `far_heavy` changed along the axes' lines (180 to 580 of 40 960 pixels by more than 3 levels) and nowhere else but the shine on `studio_look`'s ball (up to 8 levels); `round_outline_wires` along its edges too. Five are new: `smooth_lines`, `smooth_lines_off`, `smooth_wireframe`, `white_standard`, `white_studio`.

**Measured** (2026-12-24, release builds, lavapipe on the build machine with nothing else running, "before" is milestone 4, before and after in turn; the first three rows over seven runs of each, the others over two). The machine's own speed wandered by a third between runs, so compare the columns, not single numbers:

| What | Before | After | Target |
|---|---|---|---|
| Lavapipe frame, heavy shape, cavity and outline, 4× | 1 570 to 2 645 ms (middle one 1 940) | 1 570 to 2 192 ms (middle one 1 862) | no slower ✅ |
| Lavapipe frame, empty view, Smoothing Automatic | 62 to 89 ms (4×: there was no other) | 18.5 to 25.8 ms (Off; middle one 21.1) | 25 ms ✅ (one run of seven over, while the machine was slow: "before" took 89 then) |
| Whole-view draws in a frame with cavity and the outline | 4 | 3, the third only over what the objects cover | 3 ✅ |
| Lavapipe frame, empty view, 4× | 62 to 89 ms | 57 to 75 ms | |
| Lavapipe frame, heavy shape with its edges, 4× | 5 032 to 5 531 ms | 5 958 to 6 491 ms | none: **about a fifth slower** (below) |
| … the same without smoothing | 3 300 to 3 560 ms | 3 046 to 3 362 ms | |
| 200 objects of 5 000 polygons with edges, 4× | 2 520 to 2 803 ms | 2 912 to 3 062 ms | |
| … the same without smoothing | 1 427 to 1 601 ms | 1 449 to 1 652 ms | |
| Hovering an edge, edges shown, whole heavy shape in view, 4× | 2 529 to 2 569 ms | 3 383 to 3 795 ms | |
| Hovering an edge, edges shown, seen close, 4× | 309 to 348 ms | 419 to 468 ms | |
| Hovering a polygon of the heavy shape, 4× | 33 to 60 ms | 32 to 39 ms | |
| A 1280 × 800 view's images | 57 MB | 57 MB with 4×, 12 MB with Off | |

- **Heavy shapes with their edges shown drew slower with 4× on the software driver, and no longer do** (won back in milestone 6, choice 80). The first explanation written here, that a strip which fades its own sides is drawn nearly three times as wide, was only a small part of it. Nearly all of it was one word in the edges' shader: `discard`, for the pixels a line covers nothing of. A shader that may discard has to be run before a pixel's depth can be settled, so every hidden edge of a heavy shape was worked out in full. Without it the picture is the same, to the bit. The table's "after" column is as it was measured then; measured again against milestones 4 and 5 (milestone 6's table), a heavy shape with its edges costs what it did in milestone 4, and hovering an edge 5 to 11% more than then instead of a third to a half. On a real graphics card none of this is measured: worth trying with the heavy test shape and Edges on.

- **You'll notice:** wireframes, edges and the axes run evenly instead of in beads, most of all where a line is nearly level or upright; no stripes in the backdrop if your screen showed them; white materials keep their form in the light; and a Smoothing setting to try if the view feels slow.

### Milestone 6: New looks ✅

*Looks. Needs the answers to questions 1 and 2.*

- **Builds:** soft corners (Display → Soft corners and the Show list); the better matcaps; glow in the Realistic and Godot previews; the manual's pages and concepts (soft corners (off as standard), glow); the guide's pictures where they show the viewport.
- **Tests:** reference pictures of each look on and off, in each viewport look (normal); with soft corners off, exactly milestone 5's pictures (regression); the round shadows unchanged (regression); the settings saved and read (round trip, fuzz); soft corners on a heavy shape and at a tiny and a huge view size (edge).
- **Numbers:**

  | What | Today | Target |
  |---|---|---|
  | Lavapipe frame, Default look, heavy shape, soft corners on | – | at most 15% over the same frame with them off |

- **You'll notice:** soft corners (a switch, off as standard) that make pieces sit together, nicer matcaps for sculpting, and glow previews that look like the engine's.

#### What it built

**With soft corners off, everything but the matcaps and painted glow is drawn exactly as after milestone 5.** The thirty-four other reference pictures match without being made again, the twenty-one of them in the Classic look to the last bit but `points`, which is off by two levels in two pixels as before.

**Soft corners** (`render::soft`; Display → Soft corners, the Show list on the Paint and Sculpt pages, and Settings → Viewport → Viewport display).

- **How it's worked out.** After the surfaces are drawn, in three small steps at half the view's width and height: every other pixel's depth; how much rises over the surface at 16 spots round each of those places; and that averaged over blocks of four by four, along the surface and never across a shape's edge. The spots are turned and moved out differently in each pixel of a block, so averaging leaves nothing of the pattern. The screen-effects draw then lays the shade on, under cavity and the outline, each sample of a pixel taking it from its own surface.
- **No halo.** What is further in front than it is to the side shades nothing, so a ball far in front of a wall leaves the wall alone (a few dozen pixels of the outline itself differ by 3 or 4 levels, and a test allows none past it; without the guard a halo of 48 levels reaches 24 pixels out).
- **No flicker.** Nothing is random and nothing is carried from frame to frame. In a test that moves the camera a few millimetres at a time, the shade changes by under a level a frame on average and never by more than 4.
- **The same on screen for a coin and a castle** (choice 81), in any size of view from one pixel to 3 840 × 2 400 (tested), with 4× and without, in perspective and flat views.
- **Switched off it costs nothing:** the same passes, draws and memory as before, and the same picture to the bit. On, it holds a byte and a half a pixel (1.5 MB for a 1280 × 800 view).
- **Kept surfaces** (milestone 4) hold the shade, so hovering over a heavy shape works nothing out again.
- **What a pixel's facing says isn't trusted blindly.** Where a shape's outline runs through a pixel, the facing image holds an average of two surfaces, which first left small dashes along the back edges of boxes. It's checked against the depths round it.

**Better matcaps** (`render::matcaps`). Each is a picture of a small ball, 256 pixels across, lit in code from a few numbers: a broad light from the upper left that wraps round (red furthest in wax and skin), sky and ground, a weak fill, and a soft light along the far edge. The three there were turn further into shade than before, so forms read better, and keep their colours. **Studio clay** (soft grey) and **Warm skin** are new. Clay stays the standard.

**Glow** (`render::glow`), in the painted Realistic, Godot and Godot toon previews, on there with no switch. What surfaces give off is drawn alone at half size, hidden behind what is in front, halved again and again, the halves added back together, and laid over the picture so that nothing passes white. A frame with no glow map in such a preview does none of it.

**Milestone 5's slowdown won back** (choice 80; its "Measured" note above). The cause was a `discard` in the edges' shader. The same change made every point drawn as a dot quicker too.

**Tests.** On a GPU (`tests/looks.rs`): where soft corners shade and where they mustn't, in both kinds of view with and without samples; the backdrop untouched; a shape that only bulges left alone; no halo; steady as the view moves; views of 1 × 1, 2 × 3, 7 × 5, 700 × 3 pixels and eight times the usual size; off, on and off again leaving nothing behind; the round ground shadows unchanged; a heavy shape's kept surfaces with the shade, to the bit; glow in its three previews and in none of the other nine, not without a glow map, hidden behind what is in front, at any size and any strength, numbers that aren't included. Two more kinds of change that draw kept surfaces again (forty-seven). In `ui`: the switch in the Display menu, the Settings window and both Show lists, off in every paint preview but Lit, saved and read, off in older settings files, fuzzed with the view options; every matcap offered and drawn by its own picture. In `app`: the switch on the window's own renderer.

**Reference pictures.** Fifteen new, `matcaps` made again on purpose; fifty in all.

**Measured** (2026-12-24, release builds, lavapipe on the build machine with nothing else running, before and after in turn, ranges of all the runs):

| What | Milestone 4 | Milestone 5 | Now | Target |
|---|---|---|---|---|
| Lavapipe frame, heavy shape with its edges, 4× (three runs) | 5 995 to 6 612 ms | 7 165 to 7 889 ms | 6 150 to 6 492 ms | within about 5% of milestone 4 ✅ (1% more on average) |
| 200 objects of 5 000 polygons with edges, 4× (three runs) | 3 018 to 3 241 ms | 3 606 to 3 865 ms | 2 832 to 3 246 ms | the same ✅ (2% less) |
| Hovering an edge, edges shown, whole heavy shape in view, 4× (five or six runs; milestone 5 four) | 2 808 to 3 270 ms | 3 821 to 4 392 ms | 2 841 to 3 569 ms | the same: just met (5% more on average) |
| Hovering an edge, edges shown, seen close, 4× (as many) | 312 to 402 ms | 516 to 587 ms | 367 to 430 ms | the same: **missed** (11% more on average) |
| Heavy shape with every point as a dot, 4× (one run) | 6 852 ms | 6 874 ms | 5 636 ms | |
| Hovering a point, edges and dots shown, seen close, 4× (one run) | 1 329 ms | 1 595 ms | 1 090 ms | |

| What | Soft corners off | On | Target |
|---|---|---|---|
| Lavapipe frame, heavy shape with cavity, 4× (five runs) | 1 771 to 1 924 ms | 1 818 to 1 934 ms | at most 15% more ✅ (from none to 9% in a run, 2% on average) |
| … the same without smoothing | 730 to 839 ms | 736 to 815 ms | |
| A light scene of eight pieces, 4× (ten frames each, in turn) | 88 to 119 ms | 112 to 136 ms | none: about 22 ms more |
| … the same without smoothing | 31 to 41 ms | 45 to 57 ms | none: about 15 ms more |

| What | Without the spill | With it |
|---|---|---|
| Three light shapes with painted glow in Realistic, 4× (ten frames each, in turn) | 86 to 111 ms | 135 to 172 ms |
| … the same without smoothing | 34 to 43 ms | 71 to 84 ms |

- **Soft corners cost about the same whatever the scene** (they go by the pixels the shapes cover), so on a heavy shape they are lost in the noise, and on a light one they are a fifth of a frame that is quick anyway. So is glow, only while something glows in those previews.
- **Zoomed in, hovering an edge is still about a tenth slower than before milestone 5.** There the edges are long enough on screen to fade their sides, and those pixels are the price of the smooth lines. Timed side by side in one program, with nothing else different, the old and new edge shaders tied, so part of the tenth may be something else that changed since. It wasn't found, and no trade was made for it.
- **Not measured: a real graphics card.** Worth trying: a heavy shape with Edges on, and Soft corners on a weak laptop.
- The heavy check wasn't run in this milestone; it runs once after the merge.

- **You'll notice:** as planned above. Soft corners are plain to see at normal size where pieces stand together and in a sculpt's folds, and gentle everywhere else. The matcaps' deeper shade and rim show at once in Sculpt mode. Glow shows at once in the Realistic and Godot previews of anything with painted glow.

## Choices to review

Each item gives the question in plain words, what was chosen, the alternatives, and what changing it later would cost. **Ask now** marks the few for the project lead before the milestone that needs them (looks they'll see, defaults and settings); the rest are technical and stand unless someone objects.

1. **Answered by the project lead (2026-12-23). Shadows under objects.** Chosen: **keep the round patches** as they are; no shaped shadows. Alternatives offered: shaped soft shadows on the ground (the recommendation); shaped shadows that also fall on the objects themselves. *Cost to change later:* a milestone of its own (the shadow picture from the key light).
2. **Answered by the project lead (2026-12-23). Soft corners (ambient occlusion).** Chosen: **built, off as standard**, in Display → Soft corners and the Show list. Alternatives offered: on as standard in every look but Classic; on only in Sculpt mode; not built. *Cost:* small.
3. **Answered by the project lead (2026-12-23). Simpler drawing of heavy shapes while the view moves.** Chosen: **no**; the simplified copy is used only where it can't be seen (from afar). Alternatives offered: also while orbiting, panning and zooming; a setting. *Cost:* small.
4. **Answered by the project lead (2026-12-23). A Smoothing setting.** Chosen: **Settings → Viewport → Smoothing: Automatic (standard), 4×, Off**; Automatic is 4× except on software drivers. Alternatives offered: always 4× (as now, no setting); Automatic only, with no setting. *Cost:* small.
5. **The gentle highlight roll-off.** Chosen: on in Default, Studio, Dusk and Custom, off in Classic, with no switch. Alternatives: a switch; nowhere. *Cost:* small.
6. **Better matcaps.** Chosen: matcaps from pictures made in code at start-up, a soft rim, and two more (soft grey studio clay, warm skin); Clay stays the standard. Alternatives: keep today's three as they are; more. *Cost:* small.
7. **Glow (bloom).** Chosen: only in the painted Realistic and Godot previews, on there. Alternatives: a switch everywhere; not built. *Cost:* small.
8. **Left out:** shaped shadows (the project lead kept the round patches), baked soft corners for sculpts, shadows on the objects themselves, depth of field. *Cost:* each could be a milestone later.
9. **How a frame is put together.** Chosen: a fixed list of stages and a table of pipelines. Alternatives: a render graph; keep the one function. *Cost:* moderate (milestone 1's structure).
10. **Culling.** Chosen: per object, and per chunk of about 16 000 triangles for meshes of 200 000 or more, on the processor. Alternatives: per object only; on the GPU. *Cost:* small; the chunk size and threshold are constants.
11. **Simplified copies.** Chosen: an eighth of the triangles by merging points on a grid, built in the background once a shape settles, for meshes of 200 000 triangles or more, swapped in at 1.5 pixels between edges. Alternatives: none; several levels; a cluster hierarchy. *Cost:* small (constants); moderate (another method).
12. **Drawing on the processor.** Chosen: draws recorded on the processor, with uniform buffers. Alternatives: object data in storage; indirect, GPU-written draws. *Cost:* moderate.
13. **Following moved points.** Chosen: each moved polygon once on the processor (`reshade_moved`), with hot and cold streams. Alternatives: facings kept between frames; normals on the GPU. *Cost:* moderate. Built in milestone 2 (choice 29 says how).
14. **If the dab's 15 ms can't be met** after milestone 2: next keep facings between frames, and only then change the target, as a recorded choice. *Cost:* none until needed. Not needed: milestone 2 meets it (13.3 to 13.9 ms on the two-core build machine), and kept facings wouldn't have helped a dab, in which every polygon in reach turns.
15. **Smooth coverage on strips and dots**, with 4× multisampling kept. Alternatives: a smoothing pass after drawing; smoothing over time. *Cost:* small.
16. **The facing image** as `Rgba8Unorm`, the flags in blue and alpha (changed while building milestone 1: `Rgb10a2Unorm` was the plan, but it drew 5% slower on lavapipe, and 8 bits showed no banding, the pictures within a level). Alternatives: half floats, as before; `Rgb10a2Unorm`. *Cost:* small.
17. **Cavity and the outline** in one screen-effects stage cut to what objects cover. Alternatives: separate passes, as now; cavity from mesh curvature. *Cost:* small.
18. **Redrawing only the overlay** by keeping a copy of the surfaces, for views of a million triangles or more. Alternatives: always the whole frame; redrawing only the changed part of the view. *Cost:* small; the threshold is a constant.
19. **Frame cost counted, not timed, in CI** (`FrameStats` budgets), with lavapipe timings printed by an ignored check. Alternative: timing in CI (lavapipe offers no GPU timestamps, and runner timings wander). *Cost:* none.
20. **Reference pictures** at 256 × 160, each pixel within 3 levels and at most 0.5% further off, blessed on purpose with `BLESS_PICTURES=1`. Alternatives: exact matching (breaks on Mesa updates); bigger pictures (a larger repository). *Cost:* small.
21. **Names:** "Soft corners", "Smoothing", "simplified drawing" (never "LOD", which the app uses for export). Alternative: "Ambient occlusion", the common name (explained in the manual's concepts either way). *Cost:* small (text and manual).
22. **The order:** structure (1), speed (2 to 4), looks (5 and 6). Alternative: looks first (sooner to see, but nothing would prove they don't slow things down). *Cost:* none; milestones 2 and 3 could swap.

Made while building milestone 1:

23. **The selected flag in the facing image's third channel**, not a second alpha bit: smoothing averages a pixel's samples, and averaged, two flags packed into one channel's levels can't be told apart; the third channel held the facing towards the camera, which nothing read. Alternative: keep two bits in alpha and accept outlines that differ at the edges of shapes. *Cost:* small.
24. **Pipelines shared per window by the app** (keyed by the window's render state), not looked up by device inside `render`: wgpu's device ids repeat between instances, so a cache by device can hand one device's pipelines to another (it broke the tests). Alternative: pass the `Arc<Pipelines>` down from where tabs are made. *Cost:* small.
25. **Picking looks at the objects of the view drawn last** (no change to `PickRequest`). Every view places the same faces, so this changes nothing today; once culling (milestone 3) differs per view, `PickRequest` should name its view. Alternative: name the view now. *Cost:* small.
26. **Frame settings stay one uniform buffer per renderer**, written at each `render`; only the placements are kept per view. Sharing one submit between the four views (approach 1) also needs the frame's settings per view, left until it's needed. *Cost:* small.
27. **Budgets are upper limits** on passes, draws, triangles and whole-view draws, set to today's counts; uploads aren't budgeted (they depend on what was uploaded before). Alternative: exact counts. *Cost:* none.
28. **The grid counts as a draw over the whole view** in `FrameStats` (it covers most of it). *Cost:* none.

Made while building milestone 2:

29. **Each turned polygon is added straight to its points' sums**, the points shared out between the cores, instead of keeping every polygon's corner weights and having each point look them up (as the sculpting fix did). It is a third quicker and still bit for bit the old normals on any number of cores. When a shape's points are numbered all over it (not the case for the app's own shapes, remeshes or imports that keep their order), several cores look at the same polygon's facing, which costs some of the gain. Alternative: keep the looked-up weights. *Cost:* small (one function in `mesh`, tested against the old way).
30. **Changed ranges are uploaded through one staging buffer in one submission**, so `update_mesh` takes the device as well as the queue. Alternatives: one write a range (what it was: 3 ms for a dab's hot stream, 6 with one stream); wgpu's staging belt, which reuses its buffers between frames (a little quicker on the first dabs, but more to hold and let go of). *Cost:* small.
31. **Ranges are joined when the gap between them is under 4 096 bytes** (171 hot vertices, 256 cold ones), from the measured cost of a range. Alternative: the 64 vertices it was. *Cost:* none (a constant).
32. **A geometry keeps the point each vertex is at** (4 bytes a vertex on the processor: 12 MB for the heavy shape, beside the 120 MB of vertices it already keeps), so a mask over many points is one pass over the vertices on every core. Alternative: corner by corner on one core, as before (about 45 ms instead of 9). *Cost:* small.
33. **One-pixel edges and dots read the hot stream alone; picking still reads both** (it draws with the surfaces' vertex shader). A place-only shader for picking belongs with milestone 3, which reworks what picking draws. *Cost:* small.
34. **The heavy geometry check's mask target is 25 ms** (this plan's number; it was 50), and the check gains rows without targets: finding the moved points, the stroke's next dabs on average, and what the dab and the mask upload. `upload_cost_check` (beside `frame_cost_check`, run by the heavy-mesh check) times the uploads on the GPU. *Cost:* none.
35. **A nineteenth reference picture, `vertex_colours`**, drawn by the one-stream renderer before the split (no picture showed a second material or a corner's colour). *Cost:* none.
36. **`MeshGeometry::vertices` became `hot` and `cold`**, with `MeshVertex` kept as a whole vertex for reading (`vertex(i)`, `vertices()`). Only `render` and its tests used the list. *Cost:* none.

Made while fixing the outlines ([decision 0318](../decisions/0318-surfaces-where-they-are.md)):

37. **Surfaces are drawn unpushed, and lines get a pushed depth of their own**, drawn only in frames with edges, dots or the overlay. Alternatives: pulling the lines towards the camera (they'd be half hidden on steep faces, or show through thin shapes); leaving out the inside of closed shapes (changes what is seen from inside a shape); keeping the push only in frames with lines (the fault would stay in those). *Cost:* small; it's one stage and two pipelines.
38. **The selection's outline is smoothed from how much of each pixel the selection covers**, searched in eight directions as before (no more samples read than before, plus one ring). Alternative: reading every pixel within the width (smoother corners on wide outlines, several times the reads). *Cost:* small.

Made while building milestone 3:

39. **A heavy mesh's edges are grouped by chunk with its triangles; its dots and its outline shell go by the object's box.** Grouping the edges changes the order they're drawn in, so where see-through edges overlap, a pixel can differ by one level of 255 from before (rounding; `dense_close` shows it in a few pixels, within the pictures' tolerance). Dots are drawn one a vertex, in the order vertices were made, which can't be regrouped without renumbering every vertex; they are already left out from afar. Alternatives: edges by the object's box too (exactly the old order, but the 12 million strip triangles of the heavy shape's edges are all sent when you're zoomed in on a part of it); dots in chunks of vertex numbers (a later step if Points mode on heavy shapes proves slow). *Cost:* small.
40. **After a big dab a chunk's box may be a little too big until it's settled.** Chosen: exact at once for moves of up to 4 096 vertices; for bigger ones exact wherever it can be told without reading (most chunks), and otherwise left as it was on the side in doubt, never too small, then fitted exactly when the shape is next shown unchanged. A stroke on the heavy shape leaves about 26 of 375 chunks loose, by the distance its dabs moved them. Reading the vertices that stayed after every dab, to be exact always, cost 1 to 2 ms a dab on the build machine, against the dab's 15 ms. Alternatives: exact after every dab; never exact (boxes only growing until the shape is rebuilt). *Cost:* small (a constant and one call in the app).
41. **Chunks are made by splitting in two across the widest direction**, again and again, giving compact boxes of even size. Alternative: sorting along a space-filling curve (probably a little quicker to make; not measured; some chunks' boxes would span a jump of the curve). *Cost:* small (one function).
42. **How far a box is taken beyond its vertices:** what is drawn round it reaches, a pixel more, and about eighty times a 32-bit float's precision of the sizes of the numbers added up. So past the far end of a perspective view nothing is left out (it would need telling depths apart more finely than that). Alternative: tighter margins (a few pixels' worth of drawing saved at the view's edges, for a risk of something flickering there). *Cost:* none (constants).
43. **`FrameSetup::cull`**, a switch in the renderer (on as standard) with no setting in the interface: tests draw every scene both ways, and it rules leaving out in or out when something seems missing. Alternative: no switch. *Cost:* none.
44. **A pick still looks at the objects of the view drawn last** (choice 25 stands). A pick is tested against its own pixel, not against a view's camera, and every view places the same faces, so `PickRequest` needn't name its view yet. *Cost:* small.
45. **"Heavy shape behind the camera: 15 ms" is read as "no more than an empty view".** An empty view costs lavapipe about 70 ms at 1280 × 800 with 4× smoothing (its backdrop and grid), which no object's frame can go under; the frame with the heavy shape behind the camera now is that frame, with nothing of the shape sent. Alternative: none until the Smoothing setting (milestone 5) makes lavapipe's empty view cheaper. *Cost:* none.
46. **A heavy mesh's triangles are drawn in chunk order,** not the order its polygons were made in. Where two triangles are at exactly the same depth the one drawn last shows: triangles in exactly the same place keep their order (`doubled_faces`), but at an outline, where the front and back of a shape meet in one pixel, another triangle may win than before: a pixel or two, the same every frame, which can change when a heavy shape is built afresh. Alternative: none short of not grouping by place. *Cost:* none.
47. **`mesh::reshade_moved_in_parts` takes a function that makes each core's part** (`start`), so a caller can gather more than a list on each core (the renderer gathers the chunks' boxes there). Its results are unchanged. Alternative: gathering afterwards, which read the lists again from another core and cost about a millisecond a dab. *Cost:* small.
48. **`sculpt` is a test dependency of `render`** (a lower layer), for real strokes of every brush in the chunks' tests. Alternative: that test in `ui`. *Cost:* none.
49. **The heavy geometry check's new rows:** fitting the chunks' boxes after a big dab has the plan's 2 ms as its target; a dab that digs in, settling the loose boxes and building without chunks are rows without targets. `frame_cost_check` gains the close view and the pick. *Cost:* none.
50. **Reference pictures of milestone 3 were drawn by milestone 2's renderer** before the change, and every scene is also compared with and without leaving out, exactly, since a missing sliver is too few pixels for the tolerance. Once the clean outlines changed them they were made again, and **pictures are now made the plain way**: everything drawn wherever it is and every mesh whole, so a reference never holds what leaving out or chunks did. The drawing with leaving out must be within one level of that (it is exactly the same in all but `dense_close`). Alternative: blessing what is drawn with leaving out on (a fault in it would be blessed with the picture). *Cost:* none.
51. **Whether the lines' depth is drawn goes by the edges and dots placed, not by those in view.** With an edged shape just out of view and a plain one in view, leaving that pass out when no edge is in view changed a few pixels of the grid against the plain shape (the grid is tested against another depth), which would flicker as the edged shape left the view. So such a frame sends the surfaces in view once more as depth, as it would without leaving out. Alternative: leave it out and accept the flicker; or always draw it (decision 0318 chose not to). *Cost:* small (one fact in `stages`).

Made while building milestone 4:

52. **The simplified copy is drawn where its own edges are under a pixel and a half apart, not the full shape's.** The plan's number put the copy's triangles four and a half pixels across at the switch, which shows (measured, choice 53). Now the copy comes in three times further away: the heavy test shape (3 million polygons) from where it is about 320 pixels high in a 1280 × 800 view, instead of about 770. Alternatives: the plan's number (visible); cells under a pixel (a little safer, the copy used a third less often). *Cost:* none (a constant, `SIMPLIFIED_BELOW`).
53. **"Can't be seen" is measured against the true picture**, the full shape drawn with 64 samples a pixel: the copy may be no further from it than the full shape's own drawing is. Pixel for pixel the two drawings can't be the same, and needn't be: where triangles are smaller than the gaps between a pixel's four samples, which of them a sample lands on is chance, and the full drawing is as far from the true picture as the copy is (3.5 to 5 levels of 255). A reference picture, `far_heavy`, checks a far shape against the pictures' own tolerance too. Alternative: the reference pictures' tolerance alone, which only a shape of a few hundred pixels can pass, whatever is drawn. *Cost:* none.
54. **Edges are measured at the shape's nearest corner and the view's corner**, not at its middle as the fading of dense edges does (`leave_out_dense`): a long shape reaching towards the camera is judged by its near end, and a perspective view stretches things by up to a third towards its corners. Alternative: the middle (the copy used a little sooner, and too soon for long shapes). *Cost:* none.
55. **How the copy is made:** points merged on a grid three average edges wide (about a seventh of the triangles; the plan said about an eighth), only along the surface, the point kept of each set chosen with the decimator's error quadrics and never moved, each vertex taking its material, UV, colour and mask from the full shape's vertex it stands for, and facing as the surface merged into it does on average. Tried first and dropped: placing each merged point where its planes meet (it left the surface on fluted and rough shapes), and each vertex's own shading direction (grainier than the full drawing on rough shapes). Alternative: the app's decimator (half a minute for the heavy shape). *Cost:* moderate (one module).
56. **A copy is dropped and made again, never followed.** Any change to a shape's vertices lets go of its copy at once, in the renderer itself; a new one is made on another thread once the shape has stayed still for 0.3 s; the full shape is drawn meanwhile. Alternative: keeping the copy's tables and moving its points with each dab (more to keep in step with every stroke, for a view that by definition isn't being looked at closely). *Cost:* moderate.
57. **Objects being worked on are always drawn in full** (`MeshDraw::full_detail`: selected, in the Points, Edges or Polygons mode), and so is any object with edges, dots or an outline shell drawn: what the overlay draws on a surface must lie on the surface drawn. Finding what is under the mouse always uses the full shape. Alternative: the copy under the overlay too (highlights could sink into a rough surface). *Cost:* small.
58. **Surfaces are kept only once a view is at rest**: by the second frame with the same surfaces. Alternative, the plan's wording taken literally: a copy made by every frame of a heavy view, which costs each orbit frame the copy (16 bytes a pixel moved) for nothing. So the first hover after a move is one more whole frame. *Cost:* small.
59. **The renderer checks for itself that kept surfaces still stand**, and the app's `same_surfaces` is a second check on top. Both are cautious: the grid's settings and the edges' width are drawn over the surfaces and wouldn't need them drawn again, but are counted with them, which only costs a whole frame when they change. Alternative: the app's check alone, as `same_picture` is (one forgotten upload would show a stale picture). *Cost:* small.
60. **One depth image beside the kept surfaces**, drawn again as depth alone when the other kind is needed: the first highlight on a shape without edges or dots, and its going. Alternative: keeping both depths (16 bytes a pixel more, twice the plan's memory), which would make those two frames as quick as the rest. *Cost:* small; the two pipelines for it are entries in the table.
61. **The trial copy is sent when the window's renderer is made and read without waiting**; frames are drawn whole until it is back. `Pipelines::never_keep_surfaces` counts copies as failing, for tests and for ruling keeping out when a picture looks stale. *Cost:* none.
62. **A pick names its view** (`PickRequest::view`). *Cost:* none.
63. **`FrameSetup::simplified_below`, `keep_surfaces` and `keep_from_triangles`** are switches in the renderer with no setting in the interface, as `cull` is (choice 43): tests draw every scene both ways. The project lead chose no setting for simpler drawing. *Cost:* none.
64. **Edges and dots are still drawn again on every hover frame**, as the plan says ("only the lines and overlay"). On a heavy shape zoomed in with its edges shown that is most of what a hover frame costs, and in Points mode the dots are (every point of the shape, whatever is in view: choice 39). Keeping the picture after the edges as well would make those frames as quick as the others, for another 16 bytes a pixel; left for when it is asked for. *Cost:* moderate.
65. **A view is heavy by the surface triangles placed in it** (a million or more, of the full shapes), whatever is in view or drawn from a copy, so that it doesn't start and stop keeping as the camera moves. *Cost:* none (a constant).
66. **The interface asks for another frame a little later while a copy is waited for or being made** (`ViewportRenderer::working_quietly`), and shows nothing: so the copy is ready by the time the view is pulled back. *Cost:* none.
67. **New rows in the heavy checks:** making the copy (the plan's 1 s as its target), reading its vertices to upload it (10 ms), its memory (35 MB); in `frame_cost_check` the heavy shape small on screen, and five hover frames each put back and drawn whole; `FRAME_FULL=1` draws every shape in full, to compare. Its other rows are now drawn whole every frame on purpose (`keep_surfaces` off), as when the view moves. *Cost:* none.

68. **One simplified copy, not several.** A few pixels across, the heavy test shape misses the plan's 150 ms with 4× smoothing (237 to 274 ms, was 607 to 700). A second copy with about a seventh of the first one's triangles, drawn from three times further away still, would, by the same reckoning, bring it to about 90 ms for about 4 MB more (an estimate, not tried). Left out because such a frame is already quick next to what the same shape costs up close, and the plan chose one copy (choice 11). *Cost to add later:* small (the same code run on a wider grid).

Made while building milestone 5:

69. **Classic keeps its old lines and backdrop too, not only its light.** "Classic must stay exactly as it is" is taken to the letter: with 4× every pixel of it is as before, edges, axes and stripes in the gradient included. With Smoothing Off its lines do smooth themselves, since nothing else would. Every other look, Custom started from Classic included, has the finer finish. The Material preview's **Dark** backdrop is the Classic look, so it stays as it was as well. Alternative: smoother lines in Classic too, only its colours and light kept. *Cost:* none (one switch, `FrameLook::finish`).
70. **The ground's axes are drawn as strips as well** (the plan named edges and the overlay): with Smoothing Off they were plain stairs beside a smooth grid. Alternative: leave them to the samples. *Cost:* small (one pipeline).
71. **Dots are left as they were**: they already faded their last pixel, with and without samples. Alternative: give each pixel exactly what the dot covers, which would make every dot half a pixel bigger. *Cost:* small.
72. **Edges fade their sides, not their ends**; the overlay's lines, which are few and stand alone, fade both. Fading an edge's ends too made its strip longer, and with it the heavy shape's edges took nearly twice as long to draw on the software driver. Alternative: both, for all. *Cost:* none.
73. **The samples belong to each view's images, and pipelines are kept for both numbers** once made, instead of one number for the whole window that rebuilds everything. Keeping the second set costs a little graphics memory after the setting has been changed once. Alternative: rebuild and forget. *Cost:* small.
74. **Pipelines are made when first drawn with**, not with the window's renderer, since the setting isn't known until a view asks. It is the same work, a moment later. Alternative: make a set in advance, guessing the setting. *Cost:* none.
75. **Highlights roll off from 0.8** (level 231), at most 8 levels darker at full white, by a curve that nears white without reaching it. Lower would keep more form in white materials and dull them more. It applies wherever the viewport's own light is used (also painted surfaces in Lit), not in Unlit, Toon, the Godot looks, Realistic or matcaps. Alternatives: from 0.7; only the shine. *Cost:* none (one number).
76. **The backdrop alone is nudged against banding.** Surfaces and the soft ground shadows have gradients too, but on small areas, where the steps are narrower and don't line up into stripes. Alternative: nudge the whole picture. *Cost:* small.
77. **Automatic goes by whether the driver is a software one**, not by measuring how quick the computer is: a weak graphics card gets 4×, and its owner can choose Off. Alternative: time the first frames and choose. *Cost:* moderate.
78. **`frame_cost_check` draws with the finer finish**, as people see it; `FRAME_CLASSIC=1` draws without. *Cost:* none.

79. **An edge shorter than three pixels on screen is smoothed by the samples alone** when there are several, as before this milestone. The beads this milestone removes only show along a line many pixels long, and the pictures drawn both ways can't be told apart by eye; the heavy shape's edges cost a fifth more on the software driver instead of a good third. Alternative: fade every edge, however short. *Cost:* none (one number). (The reason given was speed; most of the cost turned out to be something else, choice 80. Left as it is.)

Made while building milestone 6:

80. **Milestone 5's slower edges fixed at the cause, with no trade.** The brief allowed plainer or narrower lines for heavy shapes; none was needed. Leaving pixels out with `discard` was what cost the time, and drawing them with none of the line's colour gives the same picture. Tried and dropped: all of a shape's edges as one long run of vertices instead of an instance each (quicker without samples with the whole shape in view, but about twice as slow seen close); leaving edges up to six pixels long to the samples (no quicker). *Cost:* none.
81. **Soft corners reach a share of the view's height** (8%, at least 6 pixels and at most 160), not a distance in centimetres. So they look the same whatever the size of what you model and need no setting, as cavity does; zooming in, the shade draws closer round each corner. Alternative: a distance in the world, with a setting for it. *Cost:* small.
82. **How dark:** at most 60% in the very deepest places, 10 to 30 levels (of 255) in ordinary corners. No slider. Alternatives: fainter; a strength in Settings. *Cost:* none (one number); small for a slider.
83. **Off in every paint preview but Lit**, as cavity is (decision 0198), and in the Material mode's preview. Alternative: on wherever the switch is on. *Cost:* none.
84. **One switch for every page.** In Sculpt mode cavity has a switch of its own, but soft corners is the same one everywhere, so ticking it while sculpting ticks it for modelling. Alternative: a separate one for sculpting. *Cost:* small.
85. **Also in Settings → Viewport → Viewport display**, where the Display menu's other switches have their home (decision 0126). The plan named only the Display menu and the Show lists. *Cost:* none.
86. **It works in Classic too, when ticked.** Classic's look is untouched as long as it's off, which is the standard. Alternative: never in Classic. *Cost:* none.
87. **The matcaps' pictures are drawn when the first is shown,** not at start-up as the plan said: a moment's work that most sessions don't need. *Cost:* none.
88. **The new matcaps show in every viewport look,** Classic included: a matcap is Sculpt mode's own look, and never followed the viewport's. The old three can't be had back by a setting. Alternative: keep the old ones as well. *Cost:* small.
89. **Their names:** Studio clay and Warm skin, listed after Pale stone and before Lit. *Cost:* small (text and manual).
90. **Glow in Godot toon and in the Material mode's preview too,** when it shows Realistic or Godot: they are the same two engines' lights. Alternative: only the two views named. *Cost:* none.
91. **How wide glow spreads is measured in pixels,** as engines do (about a hundred at most), and light brighter than six times white counts as six, so a glow strength of 16 doesn't flood the view. Alternatives: a share of the view; a slider. *Cost:* small.
92. **Glow is laid over the finished picture,** after each surface's own tone mapping, by an amount that never passes white. An engine adds it before, which can wash out brighter; drawing the whole view brighter than white first would cost every frame more memory. *Cost:* moderate.
93. **The view's depth image can always be read,** whether soft corners are on or not, so switching them needs no new images. A few old graphics cards may draw a little slower for it; not measured. Alternative: make the images again when the switch changes. *Cost:* small.
94. **`FrameSetup::glow`** is a switch in the renderer with no setting in the interface, as `cull` is (choice 43): for tests and comparing. `frame_cost_check` gains a row with soft corners on. *Cost:* none.

## Risks

- **Older and weaker GPUs.** Storage buffers in vertex shaders (wgpu's `VERTEX_STORAGE`) are missing on some old GPUs. The app already uses them for edge strips without checking, so milestone 1 checks at start and falls back to one-pixel edges. The storage limit (128 MiB on most GPUs) still bounds strips; the hot stream raises it to about 5.5 million points. Soft corners and shaped shadows are off or cheap by default, and Smoothing Off is there for the weakest.
- **Mac (Metal)** (not measured: the app is made for Windows only since [decision 0317](../decisions/0317-windows-only.md)). Apple's GPUs draw in tiles, where 4× multisampling is nearly free but *keeping* a multisampled image (the kept surfaces, milestone 4) costs memory traffic. Kept surfaces are used only for heavy views, and milestone 4 measures that they're a gain on tile GPUs before turning them on there (otherwise they're off on Metal). Multisampled `Rgb10a2Unorm` images are supported. Older Macs allow buffers of at most 256 MB; a heavy shape's buffers stay under that (its triangle list is 72 MB).
- **Windows.** wgpu chooses DX12 or Vulkan, and both support everything here. Some older Intel drivers have had trouble copying multisampled images, so milestone 4 tries a tiny test copy at start and falls back to drawing the whole frame.
- **Software drivers** (lavapipe in CI, WARP on Windows without a driver, virtual machines). Multisampling costs five or six times as much there, so Smoothing Automatic turns it off. Reference pictures drift slightly between Mesa versions, hence the tolerance; a Mesa update that shifts pictures past it means looking at them and blessing them again on purpose.
- **Memory.** The simplified copies add about an eighth to heavy shapes (about 35 MB for the heavy test shape), and kept surfaces add 16 bytes a pixel on heavy views; the smaller facing image takes 20 bytes a pixel back from every view. Sleeping tabs ([decision 0267](../decisions/0267-sleeping-tabs.md)) let go of all of it, and `scene_memory` counts it.
- **Exactness.** Chunked triangles change the order triangles are drawn in, so a reference-picture test checks that pixels where two triangles at the same depth meet don't flicker. Hot and cold streams change the vertex layout every pipeline reads; picking and the wide edges are tested on both.
- **The paused sculpting branch** merged first (pull request 361) with its `reshade_moved`; milestone 2 started from it and reworked it (choice 29).
