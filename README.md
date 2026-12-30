<img src="assets/logo.svg" alt="" width="96" align="right">

# Aventail 3D

**A calm, easy-to-learn 3D modeller for game assets.**

Aventail 3D is a free, open-source modelling and UV unwrapping tool for **hard-surface game assets**, written in Rust. Model it, unwrap it, and export it to Substance Painter and Godot, all in one app.

> **Status: pre-alpha.** Every Phase 4 modelling tool is in: primitives you can keep changing, points, edges and polygons to edit, extrude and inset, bevel, loop cut, slit, connect, bridge and weld, clean-up, hard and soft edges, symmetry, pipe bends and spirals, with undo for everything and projects that save and reopen. Heavy shapes of millions of polygons stay quick, and backup copies bring your work back after a crash. Every Phase 5 milestone is in too: pivots and project units, glTF and OBJ export (and OBJ import) with materials, presets for Godot, Unity, Unreal Engine and Substance Painter, exporting straight into a game project on every save, a check for what would spoil a bake, kit export with Godot collision, and a splash screen; the phase gate waits for the project lead's test in Godot and Substance Painter. Phase 7, the UVs, is built as well: the UV Editor, seams placed by hand or suggested, unwrapping, packing, checker and stretch views, editing UVs on the model, UVs that survive later modelling, a bake check for UVs and trim sheets; its gate waits for the project lead's bake test. Phase 8 completes the UVs and adds a baker: projections, piece tools, precise placement, UV brushes, packing control, UV sets and lightmap UVs, auto-unwrap with recipes, player-view UVs, UV intents, and File → Bake… from high-detail models into Godot materials. Click **Keys** on the menu bar for every key, and see the [user manual](docs/manual/SUMMARY.md) for how everything works. Follow the progress tracker below.

Created by **Rhyslos**, built with AI assistance (Claude by Anthropic).

## Why

Making a game asset means modelling it, unwrapping it, and getting it into a texturing tool and an engine without surprises. The big general-purpose 3D programs can do all of that, but they are built to do everything, and learning them takes a long time. Aventail 3D does one job: **game assets**, made well, in a tool you can learn quickly.

- **Easy to learn:** a clear layout, tools that say what they do, a manual that explains *why* as well as *how*, and every key on one drawn keyboard.
- **Made for game assets:** hard-surface modelling, clean shading with hard and soft edges, and UVs, the parts a game model needs.
- **Into your pipeline:** export to glTF and OBJ for Godot and Substance Painter, checked before it leaves the app, and to STL for a 3D printer.
- **Never losing work:** undo for everything, and shapes whose settings stay editable after you've modelled on top of them.

Its way of working is inspired by Cinema 4D and 3ds Max, two programs many modellers learned on, but it is not a copy of either: it borrows what made them pleasant to use and grows into its own tool.

It also sculpts, paints textures and builds materials, enough to finish a game asset without leaving it. Rendering finished pictures is left to the tools that already do it well; rigging and animation are planned for much later.

## Progress tracker

Aventail 3D is built in phases. Each ends with a gate the project lead checks before the next phase starts. This tracker is updated by the pull request that finishes each milestone. The full plan is in [DESIGN.md](DESIGN.md).

### Phase 0 · Foundations (v0.0, internal) — 7 of 7

`█████████████` 100%

- [x] Repository set up: license, README, security policy, contribution rules
- [x] Automatic builds on every change (for Windows only since 2026-12-23, [decision 0317](docs/decisions/0317-windows-only.md))
- [x] Quality checks in CI: formatting, lint, tests, license and vulnerability scans
- [x] Documentation setup: architecture, contributing guide, changelog, decision records, pull request template, API reference, user manual
- [x] Workspace split into crates
- [x] Window with the main layout: viewport, Attributes panel, Objects panel, palettes, status bar, all dockable
- [x] Theme: calm dark colours, font and spacing

**Gate:** the app launches into its layout with movable, dockable panels. *Passed 2026-10-10.*

### Phase 1 · Viewport and navigation — 5 of 5

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] 3D viewport: soft gradient background, fading grid, a test cube
- [x] Navigation: orbit, pan and zoom with the mouse alone (or another choice of mouse controls)
- [x] Orbit and zoom around the point under the mouse cursor
- [x] Frame selected and frame all
- [x] Perspective, top, front and right views, and the 4-view layout

</details>

**Gate:** navigating feels smooth and calm to the project lead. *Passed 2026-10-10.*

### Phase 2 · Objects, history and saving — 6 of 6

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] Objects panel: create, rename, reparent, hide and delete objects (with undo and redo)
- [x] Primitives: cube, plane, cylinder, sphere, disc, tube, cone
- [x] Primitive settings in the Attributes panel
- [x] Object stack foundation: base plus recorded operations
- [x] Undo and redo limited by memory, not steps
- [x] Save and open `.avtl` projects

</details>

**Gate:** a scene of primitives can be built, edited, undone freely, saved and reopened. ✅ *Passed 2026-10-11: tested by the project lead, "it all felt great".*

### Phase 3 · Editable meshes and selection — 5 of 5

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] Mesh data structure, fully tested
- [x] Point, edge and polygon modes
- [x] Selection: click, rectangle, lasso, paint select, loop, ring, grow and shrink
- [x] Move, rotate and scale gizmos with axis constraints, snapping and typed values
- [x] Edits recorded on top of the base, so base settings stay editable

</details>

**Gate:** points, edges and polygons can be selected and moved precisely, and a cube's segments can still be changed afterwards. ✅ *Passed 2026-10-12: tested by the project lead.*

### Phase 4 · Core modelling tools — 19 of 19

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] Heavy meshes: stays usable with a 2–3 million polygon object, checked at every phase gate
- [x] Autosave and crash recovery: backup copies in the background, offered back after a crash
- [x] Tool menu (E): every tool for the current mode at the mouse, radial or list, from one command list
- [x] Extrude and inset (D, I): drag anywhere to push polygons out or in, inset them, or grow border edges; neighbours together or each on its own
- [x] Bevel (V): edges and points, with width, segments and profile (round, flat or hollow); drag away from the edges
- [x] Foundations: saves that always reopen, fast edits however long the history, extra values per point, edge, polygon and corner (ready for UVs), edits that hold when earlier ones change, limits for damaged files; and our own names (Attributes panel, Objects panel, Paint select)
- [x] Loop cut (F): point at an edge, click or drag; Ctrl + wheel for a tool's count; Z frames the selection
- [x] Slit (X): cut new edges along a line of points over the shape, visible only or through; close it into a loop to cut a shape into a polygon
- [x] Extrude with a bend: pipe bends that keep their size, with an angle, direction, bend radius and segments; past one turn, spirals whose loops clear each other
- [x] Connect (A), Bridge (C, or drag edge to edge) and Weld (M, or Ctrl + M onto a point)
- [x] Clean-up: Delete deletes, Backspace dissolves; fill hole and flip normals, with select flipped, fix normals and select same facing
- [x] Hard and soft edges, by hand or by angle, with hard edges and normals shown from the Display menu
- [x] Symmetry: every edit is made on the other side too, across the shape's own X, Y or Z, through its pivot, its middle or the world centre
- [x] Basics: hide and isolate, slide points and edges, duplicate and instances, split polygons off and join objects
- [x] Keyboard shortcut viewer: every key in one place (Keys on the menu bar), on a drawn keyboard in your layout
- [x] Wireframe: shaded or wireframe, from a button beside the corner axes (now bottom left), with an Edges switch (replacing shaded with wires, [decision 0220](docs/decisions/0220-edges-switch.md))
- [x] Cavity: creases darkened and ridges brightened, so a shape's form reads clearly (on as standard)
- [x] Clickable corner axes: click X, Y or Z to look straight along it (again: from the other side)
- [x] Automatic hard edges: shapes shaded by angle after every change (Mesh menu, on as standard), so extrudes and bends stay smooth

</details>

**Gate:** a simple hard-surface prop (a crate, a sci-fi panel) can be modelled from start to finish, and the heavy-mesh check passes. From here on, every gate includes the heavy-mesh check.

### Phase 5 · Export pipeline — 10 of 10

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] Pivot editing and scene units: the Object mode moves and turns pivots, with ready-made places; each project saves its units
- [x] OBJ export and import
- [x] glTF export
- [x] Consistent triangulation and MikkTSpace tangents
- [x] Simple material slots: polygons assigned to a named material with a colour, so engines get their parts
- [x] Export presets for Godot and Substance Painter
- [x] Engine export paths: save straight into a Godot, Unity or Unreal Engine project, exported again on every save
- [x] Bake readiness check: what would spoil a bake, in plain words, with one-click fixes
- [x] Kit export: each piece as its own file, and Godot collision meshes
- [x] Splash screen while the app starts

</details>

**Gate:** a prop exports into Godot and Substance Painter and looks right (shape, hard edges, scale) with no fixes in other software. The full bake round trip comes with UVs (Phase 7).

### Phase 6 · Workflow tools — 6 of 6

`█████████████` 100%

<details>
<summary>Milestones</summary>

- [x] Apply transforms: an object's rotation and scale (and position) made part of its shape while it looks the same
- [x] Stable element names: edits keep their exact points, edges and polygons even when an earlier edit renumbers them
- [x] Edit Layers: a stack of edit layers per object (inspired by 3ds Max's stack of edit modifiers), whose layers find their parts again when a layer below changes, added from a new modifiers palette between the viewport and the Attributes and Objects panels
- [x] Edit list: every recorded edit in order, each one changeable, pinned to stay changeable, frozen to keep big models quick, or switched off
- [x] Snap to and align tools
- [x] Optional quad menu on right-click

</details>

**Gate:** stacking, toggling and editing earlier layers and edits feels right to the project lead.

### Phase 7 · UVs — 12 of 12

`█████████████` 100%

One big phase, aiming to be the best UV tools around. Brought forward before advanced hard-surface at the project lead's request (2026-10-16): it needs nothing from that phase, and that phase's tools can then carry UVs from the start.

<details>
<summary>Milestones</summary>

- [x] Primitives come with ready-made UVs and seams
- [x] UV mode, the UV Editor panel and the UV Edit layout
- [x] Editing UVs by hand: move, rotate, scale, turn and flip, with the E menu's UV tools
- [x] Seams: marking, painting, from hard edges, and suggested seams in hidden places
- [x] Live unwrap, relax and straighten, with hard-surface strips straightened automatically
- [x] Texture size and texel density as scene settings
- [x] Packing: real-pixel padding, nesting, groups, texture sets, stacking identical parts
- [x] Checker texture, and a stretch heatmap with explained fixes
- [x] UV editing directly on the model
- [x] UVs that survive modelling: change the model, keep the UVs
- [x] Bake readiness for UVs: seams, overlaps, padding, texel density
- [x] Trim sheets

</details>

**Gate:** a prop is unwrapped and packed in Aventail 3D, with clean bakes in Substance Painter, and changing the model afterwards keeps its UVs.

### Phase 8 · UV powerhouse and baking — 28 of 28 (resumed 2026-11-05)

`█████████████` 100%

Paused on 2026-10-21 for the rework (Phase 9). On 2026-10-22 the project lead moved advanced modelling (Phase 10) ahead of the rest of it: unwrapping works well enough, and modelling comes first ([decision 0125](docs/decisions/0125-modelling-before-the-rest-of-the-uvs.md)). So the order was Phase 9, Phase 10, then the rest of Phase 8; on 2026-10-28 the project lead moved texture painting (Phase 11) ahead too, bringing forward only the bakes it needs ([decision 0177](docs/decisions/0177-texture-painter-plan.md)).

At the project lead's request (2026-10-16), before advanced hard-surface: everything the other 3D programs do well for UVs, full control over every automatic step, four ideas no other app has, and baking inside the app, so Substance Painter becomes optional for bakes. The aim: the best and most controllable UV tools there are.

<details>
<summary>Milestones</summary>

- [x] Unwrapping: pins (E menu and UV menu, no key: the project lead's choice), unfolding one way only, and angle-based and size-keeping methods beside LSCM, the best picked for each piece
- [x] Fully controllable automation: every automatic tool (suggest seams, unwrap, straighten, pack, mending) shows all its settings, and the same model and settings always give the same result, never a random one
- [x] Seam preferences ("prefer a seam here", "never a seam here") and a stretch budget per piece, obeyed by every automatic tool
- [x] Lock a piece (nothing automatic changes it), and per-piece settings (method, straightening, density) kept for every re-unwrap
- [x] Straighten any quad piece by its edge flow, and the texture locked in place while moving points ([decision 0233](docs/decisions/0233-straighten-by-flow-and-texture-lock.md))
- [x] Seams: a slider from fewer seams to less stretch, a seam brush, symmetric seams, seams along loops and rings ([decision 0234](docs/decisions/0234-quicker-seam-work.md))
- [x] Projections: planar, box, cylindrical and spherical with an on-model gizmo, project from view, and world-aligned UVs for modular kits ([decision 0235](docs/decisions/0235-projections.md))
- [x] Editing pieces: stitch and cut in the UV Editor, align and distribute, orient by an edge, lattice warp ([decision 0236](docs/decisions/0236-editing-pieces.md))
- [x] Precise placement: UV snapping (to texture pixels, other pieces' edges and corners, trim rows, a grid of your own), exact U, V, turn and size typed in the Exact menu, and transform pivots (the selection's middle, each piece's own, a corner, a point you place) ([decision 0237](docs/decisions/0237-precise-uv-placement.md))
- [x] UV brushes in the UV Editor: grab, relax and pinch ([decision 0238](docs/decisions/0238-uv-brushes.md))
- [x] Selection by overlap, mirror, stretch and similarity, grow and shrink in UV, shortest path; isolate the selected pieces; the UV Editor following the viewport's selection or keeping its own; copying UVs between similar pieces and objects ([decision 0239](docs/decisions/0239-uv-selection-and-copying.md))
- [x] Packing: packing groups (kept together, in order, with their own padding or region), locked pieces, packing into a region, keeping the grain's direction, texel density overrides per object, UDIM tiles ([decision 0240](docs/decisions/0240-packing-control.md))
- [x] Several UV sets per object: add, name, copy and switch them, each with its own texture, for high-resolution texturing of big models ([decision 0241](docs/decisions/0241-uv-sets.md))
- [x] Lightmap UVs: a UV set made for Godot's baked lighting ([decision 0242](docs/decisions/0242-lightmap-uvs.md))
- [x] Seeing and checking: always-on warnings for overlapping and mirrored pieces in the UV Editor, stretch, pixel size and texel density shown on each piece, and measuring in texture pixels and real centimetres
- [x] The numbered checker in each object's own colours (some red, some blue), to tell objects' UVs apart at a glance ([decision 0243](docs/decisions/0243-checker-per-object.md))
- [x] Seeing textures: a real texture behind the UVs and on the model, UV layout export (PNG, SVG), separate angle and size stretch views, a mipmap preview ([decision 0244](docs/decisions/0244-seeing-textures.md))
- [x] Layout snapshots: named versions of a layout to switch between, compared before and after side by side
- [x] Explained auto-unwrap: one button for seams, unwrap, straighten, density, pack and lightmap UVs, then every step listed to tweak or undo on its own ([decision 0245](docs/decisions/0245-explained-auto-unwrap.md))
- [x] Unwrap recipes: unwrap a whole kit at once with saved steps ([decision 0246](docs/decisions/0246-unwrap-recipes.md))
- [x] Player-view UVs (new): seams hidden and texture detail placed by how the player sees the asset, and a texels-per-screen-pixel view ([decision 0247](docs/decisions/0247-player-view-uvs.md))
- [x] UV intents (new): pieces keep what they were told to be (a strip, on a trim row, a mirror, a density, this way up) after any change ([decision 0248](docs/decisions/0248-uv-intents.md))
- [x] "Why is this here?" (new): every automatic seam, size and packing choice explains itself and can be changed
- [x] Paint-aware detail and seam preview (new): more texture on edges and corners where wear gets painted, and bake seams shown before baking ([decision 0249](docs/decisions/0249-paint-aware-detail-and-bake-seams.md))
- [x] The baker: normal (matching Godot's tangent space), ambient occlusion, curvature, thickness, colour ID, position and height ([decision 0250](docs/decisions/0250-the-baker.md))
- [x] High to low: _low / _high pairing, exploded bakes, floating details, an automatic cage shown on the model with a push slider and cage painting ([decision 0251](docs/decisions/0251-high-to-low.md))
- [x] Live bake preview, and bake problems shown on the model (missed rays, wrong parts, skew), each explained with a fix ([decision 0252](docs/decisions/0252-live-bake-preview.md))
- [x] Bakes for the pipeline: to vertex colours, a whole kit at once, stacked and mirrored pieces moved aside for the bake, and straight into a Godot material (normal map and an ORM texture) ([decision 0253](docs/decisions/0253-bakes-for-the-pipeline.md))

</details>

The detailed plan for the remaining milestones, with the controls already chosen, is in [docs/plans/phase-8.md](docs/plans/phase-8.md).

**Gate:** a modular kit is unwrapped, packed and baked in Aventail 3D and looks right in Godot; changing a model afterwards keeps its UVs and their intents.

### Phase 9 · Rework and first use (now, before the rest of Phase 8) — 9 of 10

`████████████░` 90%

After a review of the whole app (2026-10-21, [decision 0121](docs/decisions/0121-rework-before-the-rest-of-phase-8.md)), Phase 8 pauses and this comes first: the core stays, what people see and name is reworked, and the quality checks follow what people do.

<details>
<summary>Milestones</summary>

- [ ] Merge and check: the project lead runs the open gate checks of Phases 4 to 7, and what they find is fixed first
- [x] Quick fixes: the selection drawn clearly (with high contrast), one meaning per label, keys that don't bite
- [x] Find and help: command search, a right-click menu by default, Help → User manual, Hide and Isolate in a menu
- [x] Five modes (an Edit pivot switch instead of Object mode), and the edit history shown simply
- [x] Hard edges and symmetry per object: smoothing by angle per object ([#114](https://github.com/Rhyslos/Aventail-3D/issues/114)), symmetry as a modifier at the object's centre
- [x] Tidier menus (each command where people look for it, the Mesh menu grouped, no doubles), one word per idea, and every setting in one home, with the UV settings in their own panel and the UV menu in the UV Editor ([#115](https://github.com/Rhyslos/Aventail-3D/issues/115))
- [x] Labels on everything: a side palette that slides out with names, a dropdown on the selection mode button
- [x] A key audit, asked first (Ctrl adds and Shift removes stays): Slide on Shift + Alt + drag, a second Show everything key, Cmd in Mac texts ([decision 0133](docs/decisions/0133-key-audit.md))
- [x] A safety net: workflow tests, reference images, export checks in CI, an emergency copy on a crash, a newcomer checklist per pull request
- [x] Tidy for growth: the big interface code split up, a short spec, English as the one language package, one development file format until the alpha

</details>

**Gate:** 2–3 people new to the app finish a fixed task list without help, see what is selected on any screen, and no text skips the English package. Then Phase 10, advanced modelling.

### Phase 10 · Advanced hard-surface (after Phase 9, before the rest of Phase 8) — 24 of 24

`█████████████` 100%

Next after the rework, ahead of the rest of the UV phase ([decision 0125](docs/decisions/0125-modelling-before-the-rest-of-the-uvs.md)); Phase 8 continues once it's done. Friends join as testers around here, once there are enough tools to build something. On 24 October the project lead widened it with fourteen more modifiers ([decision 0136](docs/decisions/0136-more-modifiers.md)); each still asks about its controls before it's built. They're built biggest and hardest first, except where one builds on another ([decision 0137](docs/decisions/0137-biggest-first.md)).

<details>
<summary>Milestones</summary>

- [x] Booleans: union, subtract, intersect, with live cutters that stay editable ([decision 0135](docs/decisions/0135-live-booleans.md))
- [x] Curves and splines: sweep and lathe, for pipes, cables and railings ([decision 0138](docs/decisions/0138-curves-sweep-lathe.md)); spline editing: adding, joining, splitting, carrying on, handle types, round corners and even spacing ([decision 0139](docs/decisions/0139-spline-editing.md))
- [x] Improved bevel: rounded corners where bevels meet, and bevels that never overlap ([decision 0141](docs/decisions/0141-improved-bevel.md))
- [x] Remesh: messy geometry rebuilt into even polygons, on the new modifier stack every later modifier plugs into ([decision 0142](docs/decisions/0142-modifier-stack-and-remesh.md))
- [x] Smoothing modifier (subdivision), with creases: **Subdivide**, Catmull-Clark with viewport and export levels, creases set in the Edges mode ([decision 0143](docs/decisions/0143-subdivide-and-creases.md))
- [x] Lattice cage: a box of points that reshapes what's inside smoothly, on the deformer groundwork bend, twist and taper reuse ([decision 0144](docs/decisions/0144-lattice-cage.md))
- [x] Decimate: fewer polygons, the same shape, with seams, hard edges, material borders and open borders kept ([decision 0145](docs/decisions/0145-decimate.md))
- [x] Scatter onto surface: copies of shapes on another's points, polygon centres or spread at random, for bolts, rivets, rocks and vents ([decision 0146](docs/decisions/0146-scatter.md))
- [x] Curve deform and shrinkwrap: **Bend along curve** lays a shape along a live curve (ropes, rails, belts, treads); **Shrinkwrap** presses its points onto another shape's surface (decals, straps, roads) ([decision 0147](docs/decisions/0147-curve-deform-and-shrinkwrap.md))
- [x] Weighted normals: big flat faces shade flat and bevels round, with bigger polygons counting for more; custom normals carried to the viewport, glTF and OBJ exports and their tangents ([decision 0148](docs/decisions/0148-weighted-normals.md))
- [x] Live bevel modifier: every edge sharper than an angle (or the hard or marked ones) bevelled with rounded corners, updating as you model; bevel weights set in the Edges mode ([decision 0149](docs/decisions/0149-live-bevel.md))
- [x] Quadify: triangles joined back into quads, the squarest first, as a live modifier or once with Quadify now (after booleans, decimating or imports) ([decision 0150](docs/decisions/0150-quadify.md))
- [x] Collision hull: Wrapped in parts, a shape split into a few convex parts round its dents for game physics, and every collision shape outlined in the viewport ([decision 0151](docs/decisions/0151-collision-hulls.md))
- [x] Weld by distance: points sitting on top of each other melted into one, closing cracks (imports split along their seams, pieces placed edge to edge), as a live modifier or once with Weld by distance now ([decision 0152](docs/decisions/0152-weld-by-distance.md))
- [x] Array and mirror generators: copies in a line, a grid, or round a centre (radial: wheels, gears, pillars), merged where they touch if asked; symmetry is the per-object mirror generator ([decision 0153](docs/decisions/0153-array.md))
- [x] Shell: a surface given thickness, even into sharp corners, its open borders closed by rims with hard edges, seams and UVs of their own ([decision 0154](docs/decisions/0154-shell.md))
- [x] LOD generator: **Levels of detail**, simpler copies made from the finished shape for distance, previewed in the viewport; Godot makes its own on import (it reads no hand-made levels), so they're exported on request as `name_LOD1` and on, with their distances ([decision 0155](docs/decisions/0155-levels-of-detail.md))
- [x] Game bevel for mid-poly models: a Live bevel with round shading and Weighted normals last, set up in one step; seams stay as the bevel moves them ([decision 0156](docs/decisions/0156-game-bevel.md))
- [x] Displace and noise: points pushed in and out by a hand-written noise (smooth, ridged or cells, in layers), along the normals or an axis, everywhere or round chosen points with a falloff along the surface ([decision 0157](docs/decisions/0157-displace.md))
- [x] Bend, twist and taper: one modifier with a Kind choice, bending a shape into an arc, twisting it or tapering it along one of its axes, from its pivot, between limits, with a helper drawn over the selected shape ([decision 0158](docs/decisions/0158-bend-twist-taper.md))
- [x] Wireframe: **Struts**, every edge made a closed bar with a joint at each point, square or round, with hard corners and UVs of their own, for grates, fences and cages (named apart from the viewport's Wireframe look) ([decision 0159](docs/decisions/0159-struts.md))
- [x] Modular kit helpers: a kit grid saved with the project, shapes sized to it (Size to kit grid) or made at its size (Kit-sized shapes), moves snapped to it, and pivot presets on the shape's box (bottom centre, a bottom corner, centre, top centre) ([decision 0160](docs/decisions/0160-kit-helpers.md))
- [x] Triangulate preview: **Show triangles** draws the export's own cut as faint lines before you export, and a **Triangulate** modifier fixes it in the shape, as the export cuts (Fixed) or evened out (Beauty), keeping Weighted normals ([decision 0161](docs/decisions/0161-triangulate.md))
- [x] Levels panel (added on 25 October at the project lead's request): a **Levels** tab beside Attributes, each level made with its own modifier changes (a modifier off, or simpler settings), reduced automatically, or by hand as its own shape edited in the viewport, with budgets and a note when the model has changed since ([decision 0165](docs/decisions/0165-levels-panel.md))

</details>

### Phase 11 · Texture painting (now, before the rest of Phase 8) — 33 of 33

`█████████████` 100%

Planned with the project lead on 28 October ([decision 0177](docs/decisions/0177-texture-painter-plan.md); working plan in [docs/plans/phase-11.md](docs/plans/phase-11.md)): a texture painter like Substance Painter in most ways, hand-painted work first, with what only an app that owns the modelling and UVs can do (paint that survives modelling, re-packing and resizing). Paint mode shows the 3D view and the UV Editor side by side, the brushes along the bottom, and brush and colour settings in Attributes.

<details>
<summary>Milestones</summary>

- [x] Textures on materials: a texture set per material, the Painted view, images imported as layers, saved with the project ([decision 0178](docs/decisions/0178-textures-on-materials.md))
- [x] Paint mode and the round brush: painting on the model with no seam joins, undo per stroke, brush size in centimetres ([decision 0179](docs/decisions/0179-the-round-brush.md))
- [x] Painting in the UV Editor, live in both views ([decision 0180](docs/decisions/0180-painting-in-the-uv-editor.md))
- [x] The Paint layers panel: paint and fill layers, opacity, blend modes, order, merge, clip, groups; the Paint layout ([decision 0181](docs/decisions/0181-paint-layers.md))
- [x] Masks, and the polygon fill tool ([decision 0182](docs/decisions/0182-masks-and-polygon-fill.md))
- [x] Colour: the colour picker in Attributes (built on Nodelit's), picking with P, palettes ([decision 0183](docs/decisions/0183-colour.md))
- [x] Brush feel: Wacom pressure and tilt, other pens, smoothing, the eraser ([decision 0184](docs/decisions/0184-brush-feel.md))
- [x] The brush bar in Coordinates' place, and the stylised brush set (smudge, blend, blur, hue shift, projection, clone) ([decisions 0185](docs/decisions/0185-brush-bar-and-tips.md) and [0186](docs/decisions/0186-effect-brushes-projection-clone.md))
- [x] Mirror painting: L paints the other side too, across the object's X, Y or Z ([decision 0187](docs/decisions/0187-mirror-painting.md))
- [x] Speed and big textures: 4K and 20 layers stay smooth, checked by the heavy painting check ([decision 0188](docs/decisions/0188-speed-with-big-textures.md))
- [x] Paint survives modelling: paint moves with its polygons after modelling and UV work ([decision 0189](docs/decisions/0189-paint-follows-the-model.md))
- [x] Re-pack or re-unwrap without losing paint ([decision 0190](docs/decisions/0190-repack-and-unwrap-keep-paint.md))
- [x] Change texture size without blur: strokes painted again at the new size ([decision 0191](docs/decisions/0191-texture-size-without-blur.md))
- [x] The baker: position, normals, AO, curvature, ID and thickness from the shape itself ([decision 0192](docs/decisions/0192-the-baker.md))
- [x] Bakes as guides: shown over the paint, added as layers or masks ([decision 0193](docs/decisions/0193-bakes-as-guides.md))
- [x] Gradient fills ([decision 0194](docs/decisions/0194-gradient-fills.md))
- [x] Smart masks ([decision 0195](docs/decisions/0195-smart-masks.md)): edges, cavities, facing up, height, noise
- [x] The light-and-shadow helper, with warm light and cool shade ([decision 0196](docs/decisions/0196-light-and-shade.md))
- [x] Edge highlights ([decision 0197](docs/decisions/0197-edge-highlights.md))
- [x] Previews: unlit, lit, toon, Godot, value check, squint ([decision 0198](docs/decisions/0198-paint-previews.md))
- [x] See it as the player will ([decision 0200](docs/decisions/0200-see-it-as-the-player-will.md))
- [x] Outlines, in the viewport and on export ([decision 0201](docs/decisions/0201-outlines.md))
- [x] Paint trim sheets and kits live ([decision 0202](docs/decisions/0202-paint-trim-sheets-live.md))
- [x] "Why does this look wrong?" ([decision 0203](docs/decisions/0203-why-does-this-look-wrong.md))
- [x] Texture export: PNG and TGA with padding, in glTF and OBJ materials, engine presets, a budget report ([decision 0204](docs/decisions/0204-texture-export.md))
- [x] Vertex colour painting ([decision 0205](docs/decisions/0205-vertex-colour-painting.md))
- [x] Presets and starting layouts ([decision 0206](docs/decisions/0206-presets-and-starting-layouts.md))
- [x] Realism channels and a lit preview ([decision 0207](docs/decisions/0207-realism-channels.md))
- [x] Engine channel packing ([decision 0208](docs/decisions/0208-engine-channel-packing.md)) (Godot ORM, Unity, Unreal)
- [x] Wear, dirt and rust masks ([decision 0209](docs/decisions/0209-wear-dirt-and-rust-masks.md))
- [x] Material layers ([decision 0210](docs/decisions/0210-material-layers.md))
- [x] Height and normal painting ([decision 0211](docs/decisions/0211-height-and-normal-painting.md))
- [x] Live engine preview ([decision 0212](docs/decisions/0212-live-engine-preview.md))

</details>

**Gate:** the project lead paints a stylised prop start to finish in the app and sees it right in Godot (after milestone 27).

**Paint interface overhaul** (after Phase 11, [decision 0213](docs/decisions/0213-paint-interface-overhaul.md); plan in [docs/plans/paint-interface.md](docs/plans/paint-interface.md)): the brush's settings move out of Attributes, nearer the painting.

- [x] The Paint tab beside Attributes
- [x] Floating brush bar, colour pop-up
- [x] Paint tools floating at the viewport's bottom
- [x] Colours tab in the shelf, used colours kept
- [x] Showing one channel, with Height and Glow views
- [x] Setting: paint tools in the left bar
- Part 2, the Paint page like the mockup ([decision 0223](docs/decisions/0223-paint-page-like-the-mockup.md)):
  - [x] Page clean-up: no modelling toolbar or mode column, one view, the grid off
  - [x] Tool row along the viewport's bottom
  - [x] Brush bar's look
  - [x] Plain UV Editor while painting
  - [x] Layers on top, new layer rows
  - [x] Paint tab's folding sections
  - [x] Shelf tabs and round brush pictures

### Texture painter overhaul (asked for 2026-12-26)

- [x] Even strokes: paint laid along the surface, the same from every angle, with the cursor showing where it lands ([decision 0333](docs/decisions/0333-even-strokes.md))
- [x] True colours, and no lost paint: the views show the colours the export writes, no lines along seams, and paint that survives renaming, resizing and moved UVs ([0334](docs/decisions/0334-paint-has-one-colour-everywhere.md), [0335](docs/decisions/0335-paint-is-never-lost.md), [0336](docs/decisions/0336-what-stands-in-front-blocks-the-brush.md))
- [x] Strokes that follow the hand: smudge, blend and blur that work at any texture size, smooth thin strokes, grain that stays, fast strokes and pens followed place by place ([0337](docs/decisions/0337-strokes-follow-the-hand.md))
- [x] Quick strokes, big paintings: low layers, dense shapes and long projects painted without waiting, less memory, exact colours with many faint layers, 16 pixels of padding in exports ([0338](docs/decisions/0338-quick-strokes-big-paintings.md), [0339](docs/decisions/0339-more-padding-in-exports.md))
- [x] Layers, and hidden things made easy to find: layers dragged in the list and into groups, one layer shown alone, a lock on the see-through part, four more blend modes, a layer copied to another material, masks and pictures added where you look for them, the painter in command search ([0340](docs/decisions/0340-layers-are-dragged.md) to [0344](docs/decisions/0344-hidden-things-in-the-painter.md))
- [x] Unwrap History: a version of the unwrap and its painting kept by itself before each big change, looked at beside how it is now, and gone back to with today's paint or the old
- [x] Colours changed at the end: a layer that makes everything under it warmer, stronger or darker, or turns one colour into another, without touching the paint ([decision 0348](docs/decisions/0348-colour-change-layers.md))
- [x] Better brushes: flat brushes that turn, pictures as brush tips, dabs that vary in size, place, angle and colour, and ready brushes for leaves, chips, rivets, cloth and more ([decision 0349](docs/decisions/0349-better-brushes.md))

### Phase 12 · Materials with a node graph (now) — 30 of 30

`█████████████` 100%

Planned with the project lead on 6 November ([decision 0256](docs/decisions/0256-material-graph-plan.md); working plan in [docs/plans/phase-12.md](docs/plans/phase-12.md)): materials and textures as a friendly node graph, run on the app's own engine and baked to textures on export, with a shape canvas for vector shapes like leaves.

- [x] Material graphs in the project: the `matgraph` engine, graphs saved with the project, nothing to see yet ([decision 0257](docs/decisions/0257-material-graphs-core.md))
- [x] The node canvas and the Material mode: boxes with live pictures, coloured wires, the tidy layout, the box search, comment frames, notes that say why ([decision 0258](docs/decisions/0258-node-canvas.md))
- [x] The first boxes: 23 boxes to make, shape, colour and finish a material, sizes in centimetres, a gradient editor ([decision 0259](docs/decisions/0259-first-material-boxes.md))
- [x] Preview and checks: the material on the selected model, a ball, a cube or flat in the app's looks at its real-world size, the seam check, the texture budget ([decision 0260](docs/decisions/0260-preview-and-checks.md))
- [x] Graphs in the painter: graph fill layers made on the model, the From the model boxes (a smart material), settings shown in the painter ([decision 0261](docs/decisions/0261-graphs-in-the-painter.md))
- [x] Baked export: a graph's material given to a shape without painting and baked by the texture export with every engine preset; Export textures… for a seamless texture set; export checks in plain words ([decision 0262](docs/decisions/0262-baked-export.md))
- [x] Your own boxes: select boxes and make them one box with its own sliders (Alt + G), open it back up (Shift + G), see inside, linked copies, a library on the shelf and box files to share ([decision 0263](docs/decisions/0263-your-own-boxes.md))
- [x] Starter graphs: nine ready-made materials (ten with Leaves, added with foliage output) to open as a copy, laid out step by step with notes on the canvas explaining each step ([decision 0264](docs/decisions/0264-starter-graphs.md))
- [x] Tiling and colour-aware Transform and Repeat (8b): a Tiling slider on graph materials and graph fills; Transform and Repeat move colours and whole materials ([decision 0270](docs/decisions/0270-tiling-and-moving-colours.md))
- [x] Scatter: copies of a shape, a colour or a material at random or in a grid, each with its own size, turn, height and colour; pebbles from nothing ([decision 0271](docs/decisions/0271-scatter.md))
- [x] More boxes: Cracks, Chips, Scratches, Fill the gaps, Brush strokes, Edge highlight, Slope blur and Directional light (painted-in light, as the painter's helper) ([decision 0272](docs/decisions/0272-more-boxes.md))
- [x] The shape canvas: a Shape box drawn with the pen, basic shapes, cut-outs and a mirror line over a reference image, giving a sharp mask, a puffed-up height and an outline at any size ([decision 0273](docs/decisions/0273-shape-canvas.md))
- [x] Assemblies: many pieces on one shape canvas with their own colours, heights and order; moved, turned, sized, flipped and grouped; plain and linked copies (build a leaf once, a twig of linked leaves); a Colours output ([decision 0274](docs/decisions/0274-assemblies.md))
- [x] The edge randomiser and variation: jagged, serrated, wavy and torn edges on drawn shapes (sharp at any size, shared by linked copies), copies that each differ in size, angle, colour and teeth, and lines that become veins in the height and colour ([decision 0275](docs/decisions/0275-edges-and-variation.md))
- [x] Foliage output: an Opacity box making alpha cards (see-through around the shape, light through thin parts), the Shape box laying leaves and twigs out on a leaf sheet, alpha-card textures for every engine (Godot's material cut out, two-sided and lit from behind), cut-out previews, and the Leaves starter ([decision 0276](docs/decisions/0276-foliage-output.md))
- [x] Animated boxes: Time, Scroll, Pulse and Flow moving in the Material mode's preview with a player (Play / Pause, a time slider), the moment exports and the painter bake, and sliders marked "change in the game" kept for the engine translators ([decision 0277](docs/decisions/0277-animated-boxes.md))
- [x] Bypass and reroute dots: switch a box off to compare with and without it (the switch on its title, its right-click menu, Attributes), and dots that steer long wires round boxes ([decision 0278](docs/decisions/0278-bypass-and-reroute-dots.md))
- [x] Find and minimap: find a box or a comment frame by name from the canvas bar and go to it (next and previous, a list of matches), and a small map of big graphs in the canvas's corner to click or drag on ([decision 0279](docs/decisions/0279-find-and-minimap.md))
- [x] Variations and the dice: named looks of a graph (Clean, Mossy, Ruined) to flip between from the canvas bar, picked by paint layers and materials so one graph gives several looks, and a dice button giving every seed a new number ([decision 0280](docs/decisions/0280-variations-and-the-dice.md))
- [x] Project palettes: a Palette map box colouring a material with one of the project's palettes (in steps, blended, or each colour snapped to the nearest swatch, with dithering), following the palette when it changes in the painter ([decision 0281](docs/decisions/0281-palette-map.md))
- [x] Paint inside a graph: a Painted box (a mask, a height or a colour) painted by hand with the painter's brushes, in a flat view where strokes wrap over the edges so the material still tiles ([decision 0282](docs/decisions/0282-painted-box.md))
- [x] Image to material: an Image box holding a photo or painting (its square part chosen, its real-world size set), and Make into material adding Even out light, Make seamless, Guess height and Guess roughness, so a photo becomes a seamless material in plain steps ([decision 0284](docs/decisions/0284-image-to-material.md))
- [x] Stamp images: a Stamps box scattering small pictures of your own (see-through parts kept, picked by weight), with Scatter's placing, puffed heights, and a material to press them onto ([decision 0285](docs/decisions/0285-stamp-images.md))
- [x] Stylised light: Toon bands (light in a few flat tones, soft or hard, own colours or a palette), Painted highlight (a stroke of light along the edges facing a chosen light) and Colour steps (posterise each channel or lightness only, with dither and palette snap) ([decision 0286](docs/decisions/0286-stylised-light-boxes.md))
- [x] Pixel-art output: Pixelate (big pixels limited to a palette, dither, tidy, outline), textures written at exactly the pixel count and read crisp in the game ([decision 0287](docs/decisions/0287-pixel-art-output.md))
- [x] Weathering: Dirt, Rust, Edge wear, Dust and Water streaks, each ageing a whole material in one box and following the model in the painter (and the material's own bumps) ([decision 0288](docs/decisions/0288-weathering-set.md))
- [x] Trim sheets: a Trim sheet box stacking materials as strips on the project's trim rows (or heights of their own), cut at their size or shrunk to fit, with gaps and bevelled edges, laid once on a model so the strips stay on the rows ([decision 0289](docs/decisions/0289-trim-sheet-box.md))
- [x] Material health check: warnings in plain words, each with a fix, about colours too dark or bright to light well, detail that turns to mush at a distance, a repeat that shows, joins, pixel art and trim sheets ([decision 0290](docs/decisions/0290-material-health-check.md))
- [x] Preview options: the preview turns as the 3D view does and its light with Shift + right drag, a choice of light and backdrop, comparing with a picture kept from before or another graph (a slider or side by side), and Flat zoomed out to see a material from afar ([decision 0291](docs/decisions/0291-preview-options.md))
- [x] Library browser: every graph and own box (the project's, your library's and the starters) as cards with pictures, tags and search; graphs kept in your library for every project; packs sharing a set as one file ([decision 0292](docs/decisions/0292-library-browser.md))

**Gate:** the project lead makes a stylised stone-tile material from an empty graph and a leaf atlas with the shape canvas, uses one in the painter, and sees both right in Godot, with one animated material moving in the app's preview. Milestones 1 to 15 and every extra (8b, 16 to 29) are built: the Phase 12 extras are finished. Seam blending for the painter comes next (below).

### Seam blending (painter, after Phase 12) — 4 of 4

The project lead's request of 7 November: mark a seam and blend its two sides smoothly, as a tool and a brush; and of 13 November: pick seams in the UV Editor, and blend seams where two materials meet (working plan in [docs/plans/seam-blending.md](docs/plans/seam-blending.md)).

- [x] Blend seams: key 9 or the tool-row button, click a seam (Shift + click for more, or Every seam that shows) and both sides are blended into a Seam blend layer on top that remakes itself ([decision 0293](docs/decisions/0293-blend-seams.md))
- [x] The seam blend brush: on the shelf, stroke along a seam on the model and both sides meet in the middle on the paint layer; away from seams it does nothing ([decision 0294](docs/decisions/0294-seam-blend-brush.md))
- [x] Picking seams in the UV Editor: the same clicks mark a seam on the texture, where it shows as two lines (one per piece), lit together ([decision 0295](docs/decisions/0295-picking-seams-in-the-uv-editor.md))
- [x] Blending seams where two materials meet: the edge between two materials is a seam too, marked on both with the same clicks, each material's Seam blend layer blending its own side towards the other's painting ([decision 0296](docs/decisions/0296-blending-seams-between-materials.md))

### Scene tabs (alongside Phase 12) — 4 of 4

Several projects open in one window, a tab each, as the project lead chose on 8 November (working plan in [docs/plans/scene-tabs.md](docs/plans/scene-tabs.md)).

- [x] Layout buttons on the menu bar, the small tabs kept as a setting ([decision 0265](docs/decisions/0265-layout-buttons.md))
- [x] Scene tabs: several projects in one window, New and Open into a new tab, unsaved changes asked about per tab ([decision 0266](docs/decisions/0266-scene-tabs.md))
- [x] Sleeping tabs: a tab left a while puts its graphics memory away, a moon shows it, nothing is lost ([decision 0267](docs/decisions/0267-sleeping-tabs.md))
- [x] Copy and paste between tabs: objects bring their materials, paint, graphs and own boxes along, nothing clashes, one undo step ([decision 0268](docs/decisions/0268-paste-between-tabs.md))

### 3D printing (asked for 2026-11-17) — 1 of 1

The project lead and a friend who prints asked for models to go straight to a slicer.

- [x] STL export: binary STL from the Export window (**3D printing** in Made for), print units with millimetres as standard and the print's size, Merge into one solid with the app's Union (offered unmerged if it fails), and a print check that warns in plain words; export only, no import ([decision 0298](docs/decisions/0298-stl-export.md))

### Phase 14 · Scripting (planned 2026-11-17) — 6 of 6

Planned while the project lead was away ([decision 0299](docs/decisions/0299-scripting-plan.md), proposed; working plan in [docs/plans/phase-14.md](docs/plans/phase-14.md), whose **Choices to review** list waits for the project lead): LustScript the default, plain Lua too, run safely inside the app so people can add their own commands, with every script edit undoable.

- [x] The script runner: run a LustScript or Lua file safely (no files or network, a time limit), read the scene, see what it prints and its mistakes in plain words; Scripts menu, the Scripts panel's output, Stop and Esc ([decision 0301](docs/decisions/0301-script-runner.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] Changing the scene: scripts make, build, move, rename, hide, delete, select, bevel, extrude, inset, mark hard edges and seams, unwrap and give materials, through the same commands and edits as the tools; a run lands as one undo step named after the script, nothing lands from one that fails or is stopped, and the project waits while a script runs, other tabs free ([decision 0302](docs/decisions/0302-scripts-change-the-scene.md), built while the project lead was away; its choices are added to the plan's list for review)
- [x] The Scripts panel: your scripts, an editor that colours and checks as you type, the output and a console line (F11; Ctrl + Enter runs the script or the selected lines; Esc stops); open in your own editor, reloaded when it changes ([decision 0303](docs/decisions/0303-scripts-panel.md), built while the project lead was away; its choices are added to the plan's list for review)
- [x] Scripts as commands: in the Scripts menu, command search and the command palette, keys of your own, settings in Attributes that run the command again as one undo step (Ctrl + wheel for a count); the script manager; Settings → Scripts ([decision 0305](docs/decisions/0305-scripts-as-commands.md), built while the project lead was away; its choices are added to the plan's list for review)
- [x] Keeping, sharing and permissions: scripts kept with a project (off until you turn them on, remembered on your computer), installed and exported as single files, shown before anything runs; a script reaches files only in the folder it asked for and you allowed, every path trick refused, and writes nothing unless it ends well ([decision 0307](docs/decisions/0307-keeping-sharing-and-permissions.md), built while the project lead was away; its choices are added to the plan's list for review)
- [x] Event scripts, examples and the gate: scripts that run by themselves when a project opens, is saved or starts exporting (switched on per script in the script manager, 2 seconds each; a script can stop an export with a reason), six example scripts from Scripts → Example scripts, explained in the manual, and the heavy-mesh check with scripts ([decision 0309](docs/decisions/0309-event-scripts-and-examples.md), built while the project lead was away; its choices are added to the plan's list for review)

**Gate:** the project lead writes a short script (say, "bevel every hard edge of the selection by 2 mm") in LustScript and again in Lua; it shows up as a command with its settings in Attributes, can be undone in one step, and can't touch files outside what it was allowed; a script with an endless loop is stopped with a plain message and the app never freezes. Every milestone is built; the gate waits for the project lead.

### Phase 17a · Sculpting the forms (built now, beside scripting) — 6 of 6

For stylised creators. Planned on 17 November while the project lead was away: every choice is a recommendation to review first (working plan and the choices in [docs/plans/phase-17.md](docs/plans/phase-17.md), [decision 0300](docs/decisions/0300-sculpting-plan.md)). The same day the project lead asked for sculpting to be built now, beside scripting, before rigging and animation.

- [x] Sculpt mode, Sculpt layers, the Draw brush and Smooth (hold Shift): a Sculpt button and layout, strokes kept in a Sculpt layer (one undo step each, saved with the project), clay, wax and stone looks ([decision 0304](docs/decisions/0304-sculpt-mode-and-layers.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] The brush set for forms: Clay strips, Clay, Inflate, Crease, Pinch, Flatten, Scrape, Fill, Grab, Elastic grab, Snake hook, on the shelf with pictures, in the tool menu (E) and on keys 2 to 7 ([decision 0306](docs/decisions/0306-sculpt-brushes-for-forms.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] Pens, strokes and alphas: pen pressure on size and strength, smoothing (D), Line and Drag a stamp strokes, and alphas on the shelf (seven made in code, and your own pictures kept for every project) ([decision 0308](docs/decisions/0308-sculpt-pens-strokes-alphas.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] Symmetry and masks: L mirrors strokes (X, Y, Z and radial copies), the Mask brush (9, again for box and lasso) holds parts still, Ctrl + I, Alt + M, Ctrl + wheel, masks from cavity, edges and facing, the gizmo moving the unmasked part, Make symmetrical, Make a shape from the mask, the brush circle on the surface ([decision 0310](docs/decisions/0310-sculpt-symmetry-and-masks.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] (Asked for between milestones) Sculpt mode looks and works like Paint mode: the same layout, plain page, tool row, brush bar and folding sections ([decision 0311](docs/decisions/0311-sculpt-mode-looks-like-paint-mode.md); the project lead's four points, the further details listed in the plan for review)
- [x] Remesh for sculpting: Ctrl + R merges blocked-out pieces into one even surface at the voxel size (shown as a grid on the shape), in the background with progress, Keep detail and Fix holes, asking before a heavy result; the remesher works near the surface only, on every core ([decision 0312](docs/decisions/0312-remesh-for-sculpting.md), built while the project lead was away; its choices are in the plan's list for review)
- [x] Speed: 3 million polygons stay smooth: every brush on all the processor's cores, near-instant undo of a stroke, the drawing following big brushes quicker and checking sharp edges once you pause, quicker Remesh for sculpting, and the heavy-mesh check's sculpting steps for every brush, the mask, undo and remeshing ([decision 0313](docs/decisions/0313-sculpting-speed.md), built while the project lead was away; its choices are in the plan's list for review)

**Gate:** block out a stylised creature or tree stump from primitives, remesh it, sculpt its forms with symmetry and masks, and sculpting the heavy test shape feels smooth. Every milestone is built; the gate waits for the project lead.

### Phase 17b · Sculpting: detail and the game-asset finish (planned, not started) — 0 of 6

- [ ] Detail levels
- [ ] Stylised hard edges: Trim, Polish, Line flatten, Box and Lasso cut
- [ ] Sculpt groups
- [ ] Low-poly and modelling on the sculpt
- [ ] Baking the sculpt
- [ ] Automatic quads

**Gate:** sculpt a stylised prop with detail levels and crisp planar edges, make its low-poly, bake the sculpt onto it, paint it and see it right in Godot.

### Further ahead

**The accessibility review** (the project lead, 2026-12-30: "We can not leave disability as an afterthought"): the whole app gone through for every need, and what it finds fixed, worst first.

- [x] 1. What can harm or shut out: slow and shaking hands, held keys, flicker and flashing, Esc in drags, deletions that can be brought back ([decision 0365](docs/decisions/0365-dangers-first.md))
- [x] 2. Every window, question and list by keys alone, and the status bar, searches and scripts told to screen readers ([decision 0367](docs/decisions/0367-windows-by-keys.md))
- [x] 3. The user guide for everyone ([decision 0366](docs/decisions/0366-a-guide-everyone-can-use.md))
- [x] 4. Nothing lost, nothing hidden: a failed save can't be missed, how far long work is and that it ended, and a window that fits small screens ([decision 0368](docs/decisions/0368-nothing-lost.md))
- [x] 5. Every control says what it is: a name, a kind, a number and a state for screen readers, why something is greyed out, and what the canvases show ([decision 0369](docs/decisions/0369-every-control-says-what-it-is.md))
- [ ] 6 onward. The keyboard in the main window, seeing, reading, and settings for each

**The settings overhaul** (the project lead, 2026-12-27): every setting other 3D programs have that applies here, in 16 rounds and 5 features after them ([plan](docs/plans/settings-overhaul.md)). Built with the recommended choices, as he asked.

- [x] 1. The faults first: an unreadable setting costs only itself, Restore standard restores all and can be undone, Interface size, clearer names ([decision 0362](docs/decisions/0362-settings-faults-first.md))
- [x] 2. Each setting on its own: described once, saved by itself and only when changed; two windows never undo each other's ([decision 0363](docs/decisions/0363-each-setting-on-its-own.md))
- [x] 3. The window: search, pages in four groups, a dot on what has been changed, going back at every level, moved and made larger, usable by keyboard and screen reader ([decision 0364](docs/decisions/0364-the-settings-window.md))
- [ ] 4 to 7. Size and help, moving the view, one table of keys, keys of your own
- [ ] 8 to 16. The rest, page by page
- [ ] 17 to 21. Features a setting elsewhere stands for

**The viewport overhaul** (the project lead, 2026-12-23), built: faster, cleaner and better-looking drawing in six milestones, speed and structure first, then new looks offered as choices, the soft studio look staying the standard ([plan](docs/plans/viewport-overhaul.md), [decision 0316](docs/decisions/0316-viewport-overhaul-plan.md); its choices wait for review).

- [x] 1. Stages, one table of pipelines, and reference pictures (nothing you can see changes)
- [x] 2. The drawing keeps up with sculpting (the picture after a big dab on the heavy shape in about 13.5 ms on two cores, was about 31)
- [x] 3. Draw only what can be seen (shapes out of view and the out-of-view pieces of heavy shapes aren't sent to the graphics card; nothing you can see changes)
- [x] 4. Simpler drawing from afar, and redrawing only the overlay (hovering and selecting points, edges and polygons on a heavy shape no longer draws the shape again; a heavy shape small on screen is drawn from a copy with a seventh of its triangles, only where that can't be seen)
- [x] 5. Smoother edges and one screen-effects stage, with a Smoothing setting (edges, wireframes and the axes smooth at every slope; softer highlights; no stripes in the backdrop)
- [x] 6. New looks: soft corners (off as standard), better matcaps with two more, glow in the painted previews

**The viewport overhaul is complete**; its choices, and trying it on a real graphics card, wait for the project lead.

In this order, each planned in detail when its time comes ([decision 0119](docs/decisions/0119-roadmap-after-the-uvs.md), [0123](docs/decisions/0123-no-renderer-for-now.md)):

1. **Seam blending** for the painter, right after Phase 12's milestones (the project lead, 2026-11-07): **Blend seams**, the seam blend brush on the shelf, picking seams in the UV Editor and seams where two materials meet (all built, see above: seam blending is complete).
2. **Engine shader translators** for Godot, Unity and Unreal, one milestone each, built later (the project lead, 2026-11-14; [decision 0256](docs/decisions/0256-material-graph-plan.md)).
3. **Bug fixes and polish** (Phase 13), from what testers find.
4. **Scripting** (Phase 14): LustScript as the default language, plain Lua too; people add their own tools, as undoable commands. All six milestones built (above); its choices and its gate wait for the project lead.
5. **Sculpting** (Phase 17), built beside scripting (the project lead, 2026-11-17): focused on stylised creators ([decision 0216](docs/decisions/0216-sculpting-in-alpha-out.md)); planned in two parts, 17a and 17b (above; [decision 0300](docs/decisions/0300-sculpting-plan.md)).
6. **Rigging and skinning** (Phase 15), then **animation** (Phase 16): for game developers, first and third person, exporting cleanly to engines.
7. **Source engine import**, moved to the end on 2026-11-06 so materials come first ([decision 0255](docs/decisions/0255-materials-before-source-import.md)): File → Import… opens a QC with its SMD or DMX files (Source Filmmaker and Source mod models), shapes and materials, then their bones, weights, animations and flexes ([decision 0222](docs/decisions/0222-source-import.md)).

Other languages come when they're wanted: Phase 9 builds English as a language package so they can be added without a rework. Paused: **Gauntlet**, the effects suite, since the project lead's game engine has its own ([decision 0283](docs/decisions/0283-effects-suite-paused.md)). Also wanted, not yet scheduled: glTF import, interface size scaling, a first-start welcome with sample projects, and custom hotkeys (added along the way).

### History

Newest first. One line per finished milestone or passed gate.

| Date | Event |
| --- | --- |
| 2026-12-30 | The accessibility review: **every control says what it is** ([decision 0369](docs/decisions/0369-every-control-says-what-it-is.md)) |
| 2026-12-30 | The accessibility review: **a failed save can't be missed, and the window fits small screens** ([decision 0368](docs/decisions/0368-nothing-lost.md)) |
| 2026-12-30 | The accessibility review: **every window by keys, and the app says what it does** ([decision 0367](docs/decisions/0367-windows-by-keys.md)) |
| 2026-12-30 | The accessibility review, first fixes: **slow and shaking hands, held keys, flicker and flashing**, and nothing lost at a slip ([decision 0365](docs/decisions/0365-dangers-first.md)) |
| 2026-12-30 | The settings overhaul, round 3: the window ([decision 0364](docs/decisions/0364-the-settings-window.md)) |
| 2026-12-30 | Texture painter: **big brushes on heavy models no longer stop the window**, with the same paint to the byte ([decision 0361](docs/decisions/0361-big-dabs-on-heavy-models.md)) |
| 2026-12-30 | The settings overhaul, round 2: each setting on its own ([decision 0363](docs/decisions/0363-each-setting-on-its-own.md)) |
| 2026-12-29 | The settings overhaul, round 1: the faults first ([decision 0362](docs/decisions/0362-settings-faults-first.md)) |
| 2026-12-28 | Texture painter overhaul, milestone 9: **stencils and decals**: any brush paints through the light parts of a picture laid over the view; the picture is moved, turned and sized on the view itself; decals are layers that wrap a picture round the model like a sticker, and can be slid, turned and sized at any time ([decision 0353](docs/decisions/0353-stencils-and-decals.md)) |
| 2026-12-28 | Texture painter overhaul, milestone 10: strokes that **stay on** a UV piece, a part or the selected polygons; a **reference picture** in a corner of the view to take colours from; **smart masks touched up by hand**; **textures that tile**, painted across their edges with layers (decisions [0354](docs/decisions/0354-paint-only-here.md) to [0357](docs/decisions/0357-tiling-materials.md)) |
| 2026-12-28 | **The texture painter's overhaul is finished**: Merge down keeps the look or asks first ([decision 0358](docs/decisions/0358-merging-keeps-the-look.md)), the phase's heavy check, and two of the painter's guide pictures taken again |
| 2026-12-28 | The **eyedropper takes any colour on any screen** (Windows): held, dragged there and let go ([decision 0359](docs/decisions/0359-colours-from-any-screen.md)) |
| 2026-12-28 | Texture painter: **leaves that grow from the stroke**, asked for by the project lead: stalks on the branch, both sides in turn or one, some lying on top ([decision 0351](docs/decisions/0351-leaves-that-grow.md)) |
| 2026-12-28 | Texture painter overhaul, milestone 8: **clean lines and shapes**: a straight line seen as paint before the click, also after the view was turned, or kept level, upright or at 45 degrees; rectangles, ellipses, polygons and freehand shapes, filled, outlined or both, one or a row, waiting with handles until Enter ([decision 0350](docs/decisions/0350-clean-lines-and-shapes.md)) |
| 2026-12-27 | Texture painter overhaul, milestone 7: **better brushes**: flat and square brushes, turned with Ctrl + left drag or by the stroke or the pen; pictures as tips, shared with sculpting; dabs that vary in size, angle, place, strength and colour; grain as a setting; 14 ready brushes for hand painting, each card a true stroke ([decision 0349](docs/decisions/0349-better-brushes.md)) |
| 2026-12-27 | Texture painter overhaul, milestone 6: **colours changed at the end**: Colour change layers, over everything or one layer, with sliders, one colour into another with its shades, a run of colours from dark to light and ready looks; the paint itself never changes ([decision 0348](docs/decisions/0348-colour-change-layers.md)) |
| 2026-12-27 | Texture painter overhaul, milestone 5: **Unwrap History** in place of layout snapshots: versions of the unwrap and its painting, kept by themselves before each big change, seen side by side or on top of each other, gone back to with today's paint or the old one; the status bar says what paint couldn't be kept |
| 2026-12-27 | Texture painter overhaul, milestone 4: **layers, and hidden things made easy to find**: layers dragged between others and into groups, Alt + click on an eye to show one alone, nothing painted out of sight, a lock on the see-through part, Soft light, Darken, Lighten and Colour dodge, a layer copied to another material, an effect brush's settings and a layer's mask where you look for them, a picture brought in from the panel, the painter in command search ([0340](docs/decisions/0340-layers-are-dragged.md) to [0344](docs/decisions/0344-hidden-things-in-the-painter.md)) |
| 2026-12-27 | Texture painter overhaul, milestone 3, second half: **quick strokes, big paintings**: every layer as quick as the top one, big changes shown in parts, quick starts on dense shapes, a limit to the memory kept, a texture size that stops when asked, unused paint found and taken out when asked ([0338](docs/decisions/0338-quick-strokes-big-paintings.md)); exports with 16 pixels of padding ([0339](docs/decisions/0339-more-padding-in-exports.md)) |
| 2026-12-27 | Texture painter overhaul, milestone 3: **strokes that follow the hand**: Smudge drags, Blend and Blur go with the brush, edges and thin strokes smoothed to the texel, weak paint gets to its colour, grain that belongs to the shape; every place of the mouse and every reading of the pen counts, strokes belong to the pen or mouse that began them, smoothing ends at the pointer, paint shows a picture sooner ([decision 0337](docs/decisions/0337-strokes-follow-the-hand.md)) |
| 2026-12-26 | Texture painter overhaul, milestone 2: **true colours, and no lost paint**: one sum for colours in the views, previews, colour picking, the UV Editor and the export, no lines along seams or round paint from any distance; a stroke changes only its own layer; renamed materials keep their paint; a new texture size never changes what was there; Blur and Blend leave seams closed; UVs outside the square keep their paint and can be painted flat; other objects in front, and buttons over the view, block the brush ([0334](docs/decisions/0334-paint-has-one-colour-everywhere.md), [0335](docs/decisions/0335-paint-is-never-lost.md), [0336](docs/decisions/0336-what-stands-in-front-blocks-the-brush.md)) |
| 2026-12-26 | Texture painter overhaul, milestone 1: **even strokes**: Wrap the standard and measured along the surface, dabs spaced on the model, full strength wherever it is seen, hidden parts left alone at any distance, the brush's rim painting past an edge, the cursor the dab's real outline ([decision 0333](docs/decisions/0333-even-strokes.md)) |
| 2026-12-24 | Viewport overhaul, milestone 6, the last: **soft corners** (Display → Soft corners and the Show list, off as standard): surfaces softly shaded where they meet and in deep folds, worked out from the depth image at half size, the same on screen at any distance, held in kept surfaces, nothing left behind when off. **Matcaps** drawn as pictures in code, with a deeper shade and a soft rim, and two more: Studio clay and Warm skin. **Glow** spilling round painted glow in the Realistic and Godot previews. Edges of heavy shapes at 4× back to what they cost before milestone 5, with the same picture. Fifteen reference pictures new, one made again on purpose, thirty-four matched without. On the software graphics driver, with the 3-million-polygon heavy shape: with all its edges in view about 6.3 s a frame (6.3 before milestone 5, 7.5 after it); soft corners 2% on average on top of a frame of about 1.85 s |
| 2026-12-24 | Viewport overhaul, milestone 5: edges, the overlay's lines and the axes give each pixel the share of it they cover, so they are smooth at every slope with and without 4× smoothing; no steps in the backdrop's gradient; the brightest light rolls off gently to white, everything up to level 231 exactly as before; Classic drawn exactly as it was. Settings → Viewport → Smoothing (Automatic, 4×, Off; Automatic is Off on a software graphics driver), changeable while the app runs: samples belong to each view's images, with a set of pipelines for each number of them, so nothing can be left stale. Cavity and the selection's outline in one draw over what the objects cover. Eight reference pictures made again on purpose, five new, the twenty-two in the Classic look matched without. On the software graphics driver: an empty view about 21 ms a frame with Automatic (was about 65), the 3-million-polygon heavy shape with cavity and the outline no slower, with all its edges and 4× about a fifth slower (no slower with Off) |
| 2026-12-24 | Viewport overhaul, milestone 4: a heavy view at rest keeps its surfaces (16 bytes a pixel), and a frame that changes only what lies over them, hovering or selecting points, edges and polygons, puts them back and draws only the grid, edges, dots and overlay; the renderer checks for itself that what is kept is still what the frame would draw (forty-five kinds of change tested, each drawing the surfaces again), and a tiny trial copy at start falls back to whole frames on a driver that copies wrongly. A mesh of 200 000 triangles or more gets a copy with about a seventh of its triangles, made on another thread once the shape stays still (its points some of the shape's own, chosen with the decimator's error measure), drawn only where its own edges would be under a pixel and a half apart: there it is as near the true picture (64 samples a pixel) as the full shape's own drawing. Thirty reference pictures match. On the software graphics driver, with the 3-million-polygon heavy shape: hovering over a polygon about 30 ms a frame (was about 3 s), with all its edges in view about 3 s (was about 6), 175 pixels high about 420 ms (was about 2 050), a few pixels across about 250 ms (was about 650; over its target of 150); the copy is made in about 0.6 s and takes 28 MB, the kept picture 16 MB |
| 2026-12-24 | Viewport overhaul, milestone 3: each object's box tested against the view before a frame is drawn, and meshes of 200 000 triangles or more kept in chunks of 16 000 grouped by place, each with a box that follows sculpting, so only what is in view is sent to the graphics card; a pick draws only what is under the mouse. Nothing in view is ever left out (boxes taken as far as edges, dots and outlines reach; every test scene the same to the last pixel with and without leaving out); twenty-seven reference pictures match. On the software graphics driver, with the 3-million-polygon heavy shape: behind the camera a frame costs what an empty view costs (about 50 ms, was about 200), zoomed in on a tenth of it about 310 ms (was about 400), a pick 1.7 ms (was about 145); the boxes cost a sculpting dab nothing measurable |
| 2026-12-23 | Viewport overhaul, milestone 2: a shape's vertices as two streams on the graphics card (places and shading; materials, UVs and colours), so a sculpting dab uploads only the first and a mask only the second; each turned polygon added straight to its points' sums on every core; changed ranges uploaded in one go. On the 3-million-polygon heavy shape, two cores: the drawing's update after a big dab 13.3 to 13.9 ms (was 30.6 to 32.0, target 15), its upload 1.6 ms (was about 6), a mask over half of it 8 to 9 ms (was about 45); nineteen reference pictures match |
| 2026-12-23 | Viewport overhaul, milestone 1: the frame drawn as a fixed list of stages from one table of pipelines, made once per window and shared by every tab and the Material previews; a view's switches in one place and its objects kept per view; a smaller facing image (a 1280 × 800 view 57 MB, was 77); each frame counts what it cost; eighteen reference pictures of today's drawing, matched exactly; one-pixel edges on GPUs without storage in vertex shaders |
| 2026-11-18 | Phase 17a, milestone 6: speed. Every brush works on all the processor's cores, undo and redo of a stroke are near instant, the drawing follows a big brush quicker and checks sharp edges once you pause, Remesh for sculpting is about twice as fast, and the heavy-mesh check measures every brush, the mask, undo and remeshing on 3 million polygons. Phase 17a is built; its gate waits for the project lead |
| 2026-11-18 | Phase 17a, milestone 5: Remesh for sculpting. Ctrl + R bakes the sculpt, and any other shapes selected, into one even surface at the voxel size set on the brush bar (shown as a grid on the shape), as one undo step, in the background with progress and Cancel; Keep detail and Fix holes; a question before more than 3 million polygons. The remesher (the Remesh modifier's too) now keeps its grid only near the surface and works on every core |
| 2026-11-18 | Phase 14, milestone 6: scripts that run by themselves (when a project opens, is saved or starts exporting, switched on per script; a script can stop an export with a reason), six example scripts from Scripts → Example scripts, and the heavy-mesh check with scripts. Every Phase 14 milestone built; the gate waits for the project lead |
| 2026-11-18 | Sculpt mode looks and works like Paint mode (the project lead's request): the Paint layout's arrangement (Edit layers over the Sculpt tab), the plain page (no toolbar or mode column, slate highlights, one view, no grid), Paint's tool row and brush bar, the matcaps in the look list, Q the select arrow, and the Sculpt tab in folding sections |
| 2026-11-18 | Phase 17a, milestone 4: symmetry and masks. L repeats every stroke on the other side (and round an axis with Radial), the Mask brush (9) holds parts still, shown darker, with box and lasso masks, invert, clear, grow and shrink, masks from creases, edges and facing; W, R, S and T move the unmasked part; Make symmetrical and Make a shape from the mask; the brush lies on the surface. File format 114 |
| 2026-11-18 | Phase 14, milestone 5: keeping, sharing and permissions. Keep a script with a project (file format 113), off in others' hands until turned on from a bar over the view; Install a script… and Export a script; scripts read and write files (and export shapes) only in the folder they asked for and you allowed, written when the run ends well |
| 2026-11-18 | Phase 17a, milestone 3: pens, strokes and alphas. A pen's pressure changes the brush's size and strength, D smooths strokes, Line strokes go straight and Drag a stamp places one dab sized and turned by the drag, and alphas (stones, bark, scales, stitches, rivets, cracks, scallops, or your own pictures) give the brushes texture |
| 2026-11-18 | Phase 17a, milestone 2: the brush set for forms. Clay strips, Clay, Inflate, Crease, Pinch, Flatten, Scrape, Fill, Grab, Elastic grab and Snake hook, picked with 2 to 7, the shelf's picture cards or the tool menu (E); the grabbing brushes follow the mouse in every view |
| 2026-11-17 | Phase 17a, milestone 1: Sculpt mode. The **Sculpt** button and layout, the Draw brush (Ctrl digs in) and Smooth (hold Shift), each stroke one undo step in a Sculpt layer saved with the project, in a clay, wax or stone look; smooth on the heavy test shape |
| 2026-11-17 | Phase 14, milestone 3: the Scripts panel. Your scripts on the left, an editor that colours code and underlines mistakes as you type, Ctrl + Enter to run it (or only the selected lines), the output, and a console line for one line at a time; scripts save themselves, open in your own editor and reload when changed there; Window → Scripts and F11 |
| 2026-11-17 | Phase 14, milestone 2: scripts change the scene. A script can make and build shapes, move, rename, hide and delete them, bevel, extrude, inset, mark hard edges and seams, unwrap, give materials and select, with the tools' own edits; everything it did is one undo step, and nothing lands from a run that fails or is stopped |
| 2026-11-17 | Phase 14, milestone 1: the script runner. **Scripts → Run a script file…** runs a LustScript or Lua file safely on a copy of the project; it reads the scene, its output and mistakes show in the Scripts panel, and Stop or Esc stops it |
| 2026-11-17 | STL export for 3D printing: **3D printing** in the Export window, in millimetres (or centimetres, metres, inches) with the print's size shown, shapes merged into one solid with the app's own Union, and a print check in plain words |
| 2026-11-14 | The user manual ships with the app as one HTML page in the browser (contents, search, light and dark), opened by Help → User manual |
| 2026-11-13 | Seam blending, milestone 4: seams where two materials meet (marked on both materials with the same clicks, each side blended towards the other's paint), finishing seam blending (4 of 4) |
| 2026-11-13 | Seam blending, milestone 3: picking seams in the UV Editor (the same clicks; each seam shows as its two lines, lit together) |
| 2026-11-13 | Seam blending, milestone 2: the seam blend brush (on the shelf; stroke along a seam and its two sides meet in the middle; nothing changes away from seams) |
| 2026-11-13 | Seam blending, milestone 1: Blend seams (key 9; click seams, or every seam that shows, and both sides blend smoothly in a Seam blend layer that remakes itself) |
| 2026-11-13 | Phase 12, milestone 29: the library browser (every graph and own box as cards with pictures, tags and search; graphs in your library; packs), finishing the Phase 12 extras |
| 2026-11-13 | Phase 12, milestone 28: preview options (turning the preview and its light, light and backdrop, comparing with before or another graph, seeing a material from afar) |
| 2026-11-13 | Phase 12, milestone 27: the material health check (warnings in plain words, each with a fix: colours, detail at a distance, repeats, joins, pixel art and trim sheets) |
| 2026-11-13 | Phase 12, milestone 26: trim sheets (a Trim sheet box laying materials as strips on the project's trim rows) |
| 2026-11-13 | Phase 12, milestone 25: the weathering set (Dirt, Rust, Edge wear, Dust and Water streaks, following the model in the painter) |
| 2026-11-13 | Phase 12, milestone 24: pixel-art output (a Pixelate box: big pixels limited to a palette, tidied and outlined; textures written at exactly the pixel count and read crisp in the game) |
| 2026-11-13 | Phase 12, milestone 23: stylised light boxes (Toon bands, Painted highlight and Colour steps, for a cel or hand-painted look) |
| 2026-11-13 | Phase 12, milestone 22: stamp images (a Stamps box scattering small pictures of your own, see-through parts kept, picked by weight) |
| 2026-11-13 | Phase 12, milestone 21: image to material (an Image box holding a photo or painting, and Make into material: even out light, make seamless, guess height and roughness) |
| 2026-11-13 | Phase 12, milestone 20: paint inside a graph (a Painted box painted by hand with the painter's brushes, wrapping over the edges so it tiles) |
| 2026-11-13 | Phase 12, milestone 19: project palettes (a Palette map box colouring materials with the project's palettes, following them when they change) |
| 2026-11-13 | Phase 12, milestone 18: variations and the dice (named looks of a graph to flip between and pick in the painter; new seeds in one click) |
| 2026-11-13 | Phase 12, milestone 17: find and minimap (find a box by name and go to it; a small map of big graphs to move around on) |
| 2026-11-13 | Phase 12, milestone 16: bypass and reroute dots (switch a box off to compare; dots that steer long wires round boxes) |
| 2026-11-13 | Phase 12, milestone 14: foliage output (alpha cards from drawn leaves: opacity, translucency, a leaf sheet, Godot's cut-out material, the Leaves starter) |
| 2026-11-13 | Phase 12, milestone 12: assemblies (many coloured pieces on one shape canvas, grouped, flipped, plain and linked copies) |
| 2026-11-13 | Phase 12, milestone 11: the shape canvas (a Shape box drawn with vectors: pen, basic shapes, cut-outs, mirror line, reference image) |
| 2026-11-13 | Phase 12, milestone 9: Scatter (copies of a shape, colour or material at random or in a grid, each different) |
| 2026-11-12 | Phase 12, milestone 8b: Tiling for graph materials, and Transform and Repeat on colours and materials |
| 2026-11-08 | Scene tabs, step 4: copy and paste between tabs (the scene tabs plan is done) |
| 2026-11-08 | Scene tabs, step 3: sleeping tabs |
| 2026-11-08 | Scene tabs, step 2: several projects in one window, a tab each |
| 2026-11-08 | Scene tabs, step 1: layout buttons on the menu bar |
| 2026-11-07 | Phase 12, milestone 8: starter graphs (nine ready-made materials with notes explaining each step) |
| 2026-11-07 | Phase 12, milestone 7: your own boxes (groups of boxes as one box with sliders, a library, box files) |
| 2026-11-07 | Phase 12, milestone 6: baked export (graph materials on shapes without painting, baked with every engine preset; Export textures… for seamless texture sets) |
| 2026-11-07 | Phase 12, milestone 5: graphs in the painter (graph fill layers, the From the model boxes, settings shown in the painter) |
| 2026-11-07 | Phase 12, milestone 4: preview and checks (the material on a model, ball or cube in the app's looks, the seam check, the texture budget) |
| 2026-11-06 | Phase 12, milestone 3: the first boxes (23 boxes to make, shape, colour and finish a material) |
| 2026-11-06 | Phase 12, milestone 2: the node canvas and the Material mode |
| 2026-11-06 | Phase 12, milestone 1: material graphs in the project (the engine underneath the Material mode) |
| 2026-11-06 | Phase 8 complete: all 28 milestones of the UV powerhouse and baker; the heavy-mesh check run (numbers in the last pull request) |
| 2026-11-06 | Milestone 28: bakes for the pipeline, a kit at once, vertex colours, a Godot material |
| 2026-11-06 | Milestone 27: the live bake preview and its problems, explained |
| 2026-11-06 | Milestone 26: high to low, _low / _high pairs and the cage on the model |
| 2026-11-06 | Milestone 25: the baker, File → Bake… |
| 2026-11-06 | Milestone 24: more texture where wear is painted, and bake seams shown before baking |
| 2026-11-06 | Milestone 22: UV intents, pieces keep what they were told after modelling |
| 2026-11-06 | Milestone 21: player-view UVs: seams and texture by how the player sees the asset, texels per screen pixel |
| 2026-11-06 | Milestone 20: unwrap recipes, kept in the project and in the app |
| 2026-11-06 | Milestone 19: Auto-unwrap, every step an edit of its own, explained and switchable |
| 2026-11-06 | Milestone 17: seeing textures: a picture of your own on the model and behind the UVs, a mip preview, the UV layout exported, two more stretch views |
| 2026-11-06 | Milestone 16: the numbered checker in each object's own colours |
| 2026-11-06 | Milestone 14: lightmap UVs for Godot in one click |
| 2026-11-06 | Milestone 13: several UV sets per object, a second one exported as UV2 |
| 2026-11-06 | Milestone 12: packing groups, locked space, regions, grain, texture scale, UDIM tiles |
| 2026-11-06 | Milestone 11: smarter UV selection, isolate, the UV Editor's own selection, copying UVs |
| 2026-11-06 | Milestone 10: UV brushes (grab, relax, pinch) in the UV Editor |
| 2026-11-06 | Milestone 9: precise UV placement: Snap, Pivot and Exact menus in the UV Editor |
| 2026-11-06 | Milestone 8: stitch and cut (C and X over the UV Editor), align and spread, orient by edge, lattice warp |
| 2026-11-06 | Milestone 7: projections (flat, box, cylinder, ball) placed with the gizmo, from the view, and world-aligned UVs for kits |
| 2026-11-06 | Milestone 6: quicker seams: a Fewer seams ↔ less stretch slider shown live, a seam brush, Mark seam loop and ring, and Mirror seams |
| 2026-11-05 | Phase 8 resumes. Milestone 5: Straighten follows the quads' edge flow, and texture lock keeps the texture in place when moving points |
| 2026-10-29 | Viewport looks: a brighter Default (one smooth gradient, shapes lit from the camera), and Studio, Dusk, Classic and Custom in Settings → Viewport |
| 2026-10-29 | The Paint page like the mockup: no modelling toolbar, the tool row along the view, the brush bar's look, a plain UV Editor, the layers on top with pictures, the Paint tab in folding sections, and a shelf with Materials, Smart masks and Stencils |
| 2026-10-29 | Paint interface overhaul complete: the Paint tab, the floating brush bar, the paint tools in the view (or the left bar), colours in the shelf, one channel at a time; and the shared-paint warning |
| 2026-10-28 | Phase 11 complete: all 33 milestones of the texture painter; the heavy-mesh check run (numbers in the last pull request) |
| 2026-10-28 | Phase 11: live engine preview, the model sent into the game project a moment after the painting rests, so Godot updates as you paint |
| 2026-10-28 | Phase 11: height and normal painting, a Height channel lit as bumps and exported as a normal map, green up or down per engine |
| 2026-10-28 | Phase 11: material layers, brushed metal, wood, stone and paint coat projected from three sides, with roughness and metal |
| 2026-10-28 | Phase 11: wear, dirt and rust smart masks, with ready-made + Dirt, + Wear and + Rust layers |
| 2026-10-28 | Phase 11: engine channel packing, roughness, metal and glow in glTF (ORM, emissive) and as ORM, Unity mask map or separate maps beside the file |
| 2026-10-28 | Phase 11: realism channels (roughness, metal, glow) per layer, and a realistic preview with a turnable light |
| 2026-10-28 | Phase 11: presets and starting layouts, Hand-painted and Realistic starts, and styles, materials and brushes saved as preset files |
| 2026-10-28 | Phase 11: vertex colour painting, with the brush and fill tool, from a painted texture, and out in glTF |
| 2026-10-28 | Phase 11: texture export, PNG or TGA with padding, inside glTF and beside OBJ, with a texture budget |
| 2026-10-28 | Phase 11: "Why does this look wrong?", seams that show, stretched or too few pixels and flat lighting found and fixed |
| 2026-10-28 | Phase 11: trim sheets and kits painted live, strokes kept to their trim row |
| 2026-10-28 | Phase 11: outlines, per object, in the viewport and as a shell on export with a Godot shader |
| 2026-10-28 | Phase 11: see it as the player will, the model shown as small as on a player's screen |
| 2026-10-28 | Phase 11: gradients across parts and UV pieces, and warm and cool light and shade |
| 2026-10-28 | Phase 11: paint previews, lit, unlit, toon, Godot, value check and squint |
| 2026-10-28 | Phase 11: edge highlights, light along the outer edges in one click |
| 2026-10-28 | Phase 11: light and shade, soft sunlight and shade (with shadows) made on the shape as a start to paint over |
| 2026-10-28 | Phase 11: smart masks, edges, cavities, facing up and height, made from the shape and broken up with noise |
| 2026-10-28 | Phase 11: gradient fills, from dark at the bottom to light at the top, made on the shape |
| 2026-10-28 | Phase 11: bakes as guides, baked maps shown over the paint, added as layers or used as masks |
| 2026-10-28 | Phase 11: the baker, position, normals, occlusion, curvature, ID and thickness maps from the shape itself |
| 2026-10-28 | Phase 11: texture size changes without blur, strokes painted again at the new size |
| 2026-10-28 | Phase 11: re-packing and re-unwrapping keep the paint |
| 2026-10-28 | Phase 11: paint follows the model, moving with its polygons as you keep modelling |
| 2026-10-28 | Phase 11: speed with big textures, 4K sets of many layers painted smoothly |
| 2026-10-28 | Phase 11: mirror painting (L), on the model and in the UV Editor |
| 2026-10-28 | Phase 11: effect brushes (smudge, blend, blur, hue shift), projection and clone |
| 2026-10-28 | Phase 11: the brush bar with tips (chalk, bristle, dry brush, spatter) and your own brushes |
| 2026-10-28 | Phase 11: brush feel, pen pressure, pressure curves, smoothing (D) and straight lines (Shift + click) |
| 2026-10-28 | Phase 11: colour, the picker, P to pick from the model, and palettes in and out as GIMP files |
| 2026-10-28 | Phase 11: masks and the polygon fill tool (4), filling polygons, UV pieces or materials |
| 2026-10-28 | Phase 11: the Paint layers panel and Paint layout, paint and fill layers, groups, blend modes, clipping |
| 2026-10-28 | Phase 11: painting in the UV Editor, flat on the texture inside the UV pieces |
| 2026-10-28 | Phase 11: Paint mode and the round brush, painting on the model with no joins across UV seams, hidden sides left alone, Substance Painter's brush keys |
| 2026-10-28 | Phase 11: textures on materials, a texture set per material saved with the project, pictures brought in as paint layers, and the Painted surface on the model and behind the UVs |
| 2026-10-28 | Planned: Phase 11, the texture painter, comes next (before the rest of Phase 8): 33 milestones, hand-painted first, like Substance Painter in most ways |
| 2026-10-25 | Phase 10: the Levels panel, each level of detail with its own modifier changes (a 1-segment bevel, smoothing off), an automatic reduction, or modelled by hand in the viewport, with triangle budgets; exports write each level's real shape |
| 2026-10-24 | Phase 10: triangles, Display → Show triangles drawing where the export cuts polygons into triangles, and a Triangulate modifier fixing that cut in the shape (or an evened-out one), keeping UVs, materials and Weighted normals; the last of Phase 10's 23 milestones |
| 2026-10-24 | Phase 10: modular kit helpers, a kit grid for the project (1, 2 or 4 m or any other), shapes sized to it in one click or made at its size, moves snapped to it, and the pivot put at a shape's bottom centre, bottom corner, centre or top centre |
| 2026-10-24 | Phase 10: Struts, every edge of a shape made a bar with a joint at each point, live, for frames, cages and grilles |
| 2026-10-24 | Phase 10: Bend, twist or taper, a shape bent into an arc, twisted round an axis or tapered towards one end, live, with a helper showing its axis, limits and centre |
| 2026-10-24 | Phase 10: Displace, a shape's points pushed in and out by a noise for rock, ground, cobbles and dents, the same bumps every time for the same seed, everywhere or fading out round chosen points |
| 2026-10-24 | Phase 10: the game bevel, one click for mid-poly game models (a Live bevel on every edge sharper than 30°, its bevels shaded round with the new Soft bevels switch, and Weighted normals last), tested flat and round in glTF on a cube, a cylinder, an arch and booleaned shapes |
| 2026-10-24 | Phase 10: levels of detail, simpler copies of a shape for a game to draw far away (50%, 25%, 12% from 10, 20 and 40 m as standard), previewed in the viewport and exported on request as name_LOD1 and on; Godot makes its own on import |
| 2026-10-24 | Phase 10: Shell, a surface given thickness live (inward, outward or both sides, even into sharp corners), its open borders closed with rims that shade hard and get UVs and seams of their own |
| 2026-10-24 | Phase 10: Array, copies of a shape in a line, a grid or a ring round its pivot or another object, live, welded where they touch if asked, their UVs shared or side by side; symmetry stays the mirror generator |
| 2026-10-24 | Phase 10: Weld by distance, points on top of each other melted into one to close an import's cracks or join pieces placed edge to edge, the UVs kept and joins marked as seams, as a live modifier or a one-off Weld by distance now |
| 2026-10-24 | Phase 10: collision hulls, Wrapped in parts splitting a shape into convex parts round its dents (an arch you can walk through) for Godot, and collision shapes outlined in yellow in the viewport |
| 2026-10-24 | Phase 10: Quadify, pairs of triangles joined back into quads, the squarest first, keeping seams, hard edges and materials, as a live modifier or a one-off Quadify now |
| 2026-10-24 | Phase 10: Live bevel, a shape's sharp, hard or marked edges bevelled with rounded corners and kept live as you model, before Weighted normals for flat big faces |
| 2026-10-24 | Phase 10: Weighted normals, bevelled shapes shaded with their big faces flat and their bevels round, the normals carried into exports and their tangents |
| 2026-10-24 | Phase 10: Bend along curve and Shrinkwrap, a shape bent along a live curve, or its points pressed onto another shape's surface, nearest or along its normals or an axis |
| 2026-10-24 | Phase 10: Scatter onto surface, copies of other shapes spread over a surface's points, polygon centres or at random, with spacing, random turns and sizes, and kept to chosen polygons if wanted |
| 2026-10-24 | Phase 10: Decimate, fewer triangles with the shape kept, its seams, hard edges, material and open borders staying as lines |
| 2026-10-24 | Phase 10: lattice cages: Add lattice fits a cage of points round shapes; move its points in the Points mode and the shapes bend smoothly with them |
| 2026-10-24 | Phase 10: Subdivide, subdivision smoothing (Catmull-Clark) with its own viewport and export levels, and creases on edges to keep them sharp |
| 2026-10-24 | Phase 10: the modifier stack (live changes after the edits, booleans and mirror, switchable, reorderable, baked by Bake into shape) and Remesh, rebuilding a closed shape as even quads |
| 2026-10-24 | Phase 10: improved bevel: rounded corners of quads where bevelled edges meet, and Stop at neighbours narrowing a bevel only where it would overlap |
| 2026-10-24 | Phase 10: spline editing: add points on the line, join ends (M, A, Join objects), carry a curve on, split, reverse, handle types, round corners, even spacing |
| 2026-10-24 | Phase 10: curves, drawn or ready-made (line, circle, arc, spiral), with a live sweep or lathe, for pipes, cables, rails and vases |
| 2026-10-24 | Planned: Phase 10 is built biggest and hardest first (curves, improved bevel, remesh, smoothing...), unless one milestone builds on another |
| 2026-10-24 | Planned: Phase 10 grows to 23 milestones with fourteen more modifiers (live bevel, wireframe, scatter, radial array, bend, twist and taper, lattice, curve deform and shrinkwrap, displace, LODs, collision hulls, triangulate preview, weld, quadify, remesh, decimate) |
| 2026-10-24 | Booleans: Union, Subtract and Intersect with live cutters drawn as outlines; move or edit a cutter and the cut follows; Bake into shape makes it permanent |
| 2026-10-23 | Key audit: Slide on Shift + Alt + drag, Ctrl + Shift + H also shows everything, Cmd in Mac texts; and Ctrl snaps one loop cut to tenths of the edge, the middle included |
| 2026-10-23 | Tidy for growth: the big interface files split up, a short spec and a one-page digest of the rules, and every interface text through one language layer with English as its package |
| 2026-10-23 | Rework: every setting in one home and a slim one-line Coordinates band; the palette names its buttons on hover; a safety net of workflow tests, random action runs, reference images, export checks in Godot and the glTF Validator, and an emergency copy on a crash |
| 2026-10-22 | Rework, first half: the selection drawn clearest, command search (Space), five modes with Edit pivot, one "Bake into shape", smoothing and symmetry per object with Apply mirror, grouped menus, the UV menu in the UV Editor |
| 2026-10-22 | Planned: advanced modelling (Phase 10) comes right after the rework, before the rest of the UV phase (Phase 8) |
| 2026-10-22 | Fixed: Alt + A over the UV Editor selects whole UV pieces, so overlapping pieces can be separated |
| 2026-10-21 | Cut from the plan: the app's own renderer (Solis v1 and its path tracer). Solis is the project lead's game engine, a separate program; later phases move up one |
| 2026-10-21 | A review of the whole app: Phase 8 paused, Phase 9 becomes "Rework and first use", done now |
| 2026-10-20 | Fixed: setting up the next extrude (or bevel, inset, loop cut) no longer changes the last one once something else is selected |
| 2026-10-18 | Planned after the UVs, from the first testers' feedback and the project lead's ideas: a first-use phase (with English as a language package), advanced modelling, Solis (the app's own renderer), texture painting, materials, an alpha release, polish, scripting in LustScript, rigging, animation and Gauntlet (effects); other languages later |
| 2026-10-18 | Select connected (Alt + A): the whole part the selection is on; pieces outside the UV square now warned about too |
| 2026-10-17 | Planned: Phase 9, language support (the whole app in other languages), right after the UVs; advanced hard-surface moves to Phase 10, scripting to 11, rigging to 12 |
| 2026-10-17 | "Why is this here?": with View → Explain choices on, every seam and piece in the UV Editor explains itself and how to change it |
| 2026-10-17 | Seeing and checking UVs: overlapping and mirrored pieces always tinted, numbers on pieces, measuring in pixels and centimetres |
| 2026-10-16 | Layout snapshots: named versions of the UV layout, put back in one step or compared faintly under the current one |
| 2026-10-16 | The UV menu tidied into groups: Seams, Turn and flip, Lay out, Pieces and Settings |
| 2026-10-16 | Locked pieces and per-piece unwrap settings; the rest of Phase 8 planned in detail ([docs/plans/phase-8.md](docs/plans/phase-8.md)) |
| 2026-10-16 | Seam preferences (prefer, never) and stretch budgets, obeyed by Suggest seams and Unwrap |
| 2026-10-16 | Every setting of the automatic UV tools in the UV menu, kept with each edit; the same model and settings always give the same UVs |
| 2026-10-16 | Pins, unfolding one way only, and four unwrap methods (keep shapes, keep shapes smoother, keep sizes, automatic); the E menu's turns and flips grouped |
| 2026-10-16 | Planned: Phase 8, UV powerhouse and baking (UV tools from every 3D app, full control over every automatic step, four new ideas, an in-app baker), before advanced hard-surface (now Phase 9) |
| 2026-10-16 | Numbered checker: labelled cells in the accent colour's gradient, on the model and in the UV Editor |
| 2026-10-16 | Trim sheets: rows made in the UV Editor, strips laid straight along them; every Phase 7 milestone built, the gate waits for the project lead |
| 2026-10-16 | Check for baking covers UVs: hard edges without seams, overlaps, padding, folds and texel density, with one-click fixes |
| 2026-10-16 | UVs survive modelling: new polygons from extrudes, bevels and other edits get fitting UVs, hand work kept |
| 2026-10-16 | UV editing on the model: drag the texture on the shape with W, R and S; pieces light up in both views |
| 2026-10-16 | Checker and Stretch views on the model and in the UV Editor, with each problem explained |
| 2026-10-16 | Pack: pieces fitted by shape into the texture square with pixel padding, texture sets per material, stacking |
| 2026-10-16 | Texture size and texel density saved with the project; Set and Match texel density |
| 2026-10-16 | Unwrap, live as seams change, with strips laid out straight; Relax and Straighten |
| 2026-10-16 | Seams: mark and clear them, seams from hard edges, suggested seams in hidden places, and Select seams |
| 2026-10-16 | Editing UVs by hand: the move, rotate and scale gizmo in the UV Editor, quarter turns and flips, and the UV tools on E over the editor |
| 2026-10-16 | The UV Editor: the UV Edit layout, UVs on the texture square, island selection in the UV mode, seams shown in orange |
| 2026-10-16 | Every shape comes with ready-made UVs and seams; UVs become Phase 7 |
| 2026-10-16 | Optional quad menu: a right-click in the viewport opens Show, Modes, Edit and Tools around the mouse (off as standard) |
| 2026-10-16 | Snap to and Align: put objects onto another object's pivot, or line up their sides and middles along chosen axes, shown live |
| 2026-10-16 | The edit list: open and change any earlier edit in the Attributes panel, switch edits off, keep them editable, freeze old ones into the shape, delete one |
| 2026-10-16 | Edit layers: add, switch off, rename, move, merge and delete layers of edits in a new Edit layers panel, with the first button of the modifiers palette beside the viewport |
| 2026-10-16 | Stable element names (review A3): elements named after where they came from, kept by edits and saved; project files at format version 27 |
| 2026-10-16 | Apply transforms: an object's rotation and scale (and position) back to none while it looks the same; project files at format version 26 |
| 2026-10-16 | The live mirror replaces Symmetry: each object's mirrored twin across the world's planes, drawn and exported with it and welded at the seam, following every edit and move; project files at format version 25 |
| 2026-10-16 | One look for every window: the Export window rebuilt (Made for in the title bar, General and Game project sections, what goes out), Settings, the bake check, About and the questions on the same parts; roomier menus |
| 2026-10-16 | Groove (K): cut a panel line into a shape or raise a ridge along edges in one step; project files at format version 24 |
| 2026-10-16 | Bevel control: even width, skew with flip side, stop at overlaps and weld points; project files at format version 23 |
| 2026-10-16 | View dice: click a face, edge or corner to look from there, Ctrl + click the opposite side; Ctrl while orbiting snaps to its views |
| 2026-10-15 | Consistent triangulation and MikkTSpace tangents: exports cut polygons the viewport's way; glTF carries tangents for shapes with UVs |
| 2026-10-15 | glTF export: binary `.glb`, each object at its pivot, the Export window's standard |
| 2026-10-15 | Splash screen while the app starts: name, version and what it is doing. Every Phase 5 milestone built; the heavy-mesh check run for the gate |
| 2026-10-15 | Kit export and collision: File → Export kit… (each selected piece its own file, pivot at the origin) and a Collision setting Godot reads; project files at format version 20 |
| 2026-10-15 | Check for baking: what in the model would spoil a bake, in plain words, with Select and one-click fixes |
| 2026-10-15 | Engine export paths: a game project folder per project (Godot, Unity or Unreal Engine, found from the folder), exported into on every save and from File → Export to game project; project files at format version 19 |
| 2026-10-15 | Export presets: Made for Godot (glTF) or Substance Painter (OBJ, triangles) in the Export window |
| 2026-10-15 | Material slots: a Materials list in the Attributes panel, Assign, Select by material, colours in the viewport, and materials in OBJ (with a `.mtl` file) and glTF exports; project files at format version 18 |
| 2026-10-15 | OBJ export and import: File → Export… (metres or centimetres, Y or Z up, triangles), Export again, and Import… |
| 2026-10-15 | Extrude freedom: straight out as standard, with Direction, End size, Steps and Flat end; the Scale squares scale equally; project files at format version 17 |
| 2026-10-15 | Orthographic view: P switches any view between perspective and orthographic; flat views orbit into a free orthographic view |
| 2026-10-15 | Pivot editing and scene units: the Object mode moves and turns pivots (Pivot to centre, world origin, another object; Object to world origin), and each project saves its units; project files at format version 16 |
| 2026-10-14 | Clickable corner axes: click X, Y or Z to look along it, again for the other side; Cavity moved beside Hard edges in the Display menu. Every Phase 4 milestone built again; heavy-mesh check run (one background step a little over its target on the test machine) |
| 2026-10-14 | Cavity: ridges brightened and creases darkened on the surfaces, on as standard, from the Display menu and a button beside Shading; Automatic hard edges moved to the Mesh menu |
| 2026-10-14 | Automatic hard edges: every shape shaded by angle (30°) after every change, from a switch on as standard (now in the Mesh menu); edges set by hand kept for when it's off |
| 2026-10-14 | Names tidied: Fix normals, Isolate, Duplicate as instance, Select same facing; the README's introduction rewritten for game developers |
| 2026-10-14 | Four Phase 4 milestones added at the project lead's request (wireframe, cavity, clickable corner axes, automatic hard edges); the first built: Shaded, Shaded with wires and Wireframe, from a button beside the corner axes, which move to the bottom left |
| 2026-10-14 | Spirals: a bend past 360° (up to ten turns) climbs clear of itself, with Rise per turn for more room; project files at format version 15 |
| 2026-10-14 | The Keys window draws a keyboard: used keys lit by situation, point or click a key for its jobs; seven layouts, guessed from the system language |
| 2026-10-14 | Symmetry for every edit (extrude, cut, weld, delete and the rest made on both sides) and a Symmetry menu (axes, where the mirror sits, offsets); project files at format version 14 |
| 2026-10-14 | Closed slits: click the first point to close the line; drawn inside a polygon, it cuts its shape in |
| 2026-10-14 | After testing Phase 4: Tab steps back to the Model mode, Connect on A, Fill hole on J, clicks select in Weld and Bridge, Weld snaps, the bend Angle resets, Dissolve asks before a sharp corner, bent polygons drawn right |
| 2026-10-14 | Keyboard shortcut viewer (Keys on the menu bar). Every Phase 4 milestone built; the heavy-mesh check run for the gate |
| 2026-10-14 | Basics, second part: slide (Alt + drag on the Move gizmo), split off, join objects; project files at format version 13 |
| 2026-10-14 | Basics, first part: hide and isolate (Shift/Ctrl/Alt + H), copies and instances (Ctrl/Alt + C and V, Duplicate and Instance in the E menu); project files at format version 12 |
| 2026-10-14 | Symmetry: a palette switch, with X, Y and Z in the Attributes panel; moving, rotating and scaling points moves their mirrors too |
| 2026-10-14 | Hard and soft edges (E menu, Mesh menu), Hard edges by angle, Select hard edges; the Display menu marks hard edges and shows normals; project files at format version 11 |
| 2026-10-14 | Clean-up: Delete deletes and Backspace dissolves points, edges and polygons; Fill hole, Flip normals, Fix facing, Select flipped and Select similar facing; project files at format version 10 |
| 2026-10-14 | Connect (J), Bridge (C, or drag from edge to edge) and Weld (M at the middle, Ctrl + M onto a point); project files at format version 9 |
| 2026-10-14 | Pipe bends: an extrude turns a corner with Angle, Direction, Bend radius and Segments, as a smooth elbow or a mitre joint, keeping the pipe's full width; project files at format version 8 |
| 2026-10-14 | Slit (X): cut along a line of points clicked over the shape, editable until finished, visible only or through; project files at format version 7. Pipe bends moved into Phase 4 |
| 2026-10-14 | Loop cut (F): a new loop of edges around a shape, shown before you click, slid by dragging; Ctrl + wheel changes a tool's count (Bevel's segments, Loop cut's cuts); Z frames the selection and Shift + X/Y/Z lock axes; project files at format version 6 |
| 2026-10-14 | Our own names: the Attributes panel, the Objects panel and Paint select |
| 2026-10-14 | Foundations, hostile files: damaged or booby-trapped projects are refused with a message instead of crashing or freezing the app; edits that would make a shape impossibly large are skipped; recovery can't get stuck. Foundations complete |
| 2026-10-14 | Foundations, room to grow (part 2): edits keep their ids and switches and hold on to their points when earlier edits change; project files at format version 5 |
| 2026-10-14 | Foundations, room to grow (part 1): shapes can hold extra values per point, edge, polygon and corner, and the tools carry them along (ready for UVs and materials); polygons can be deleted |
| 2026-10-13 | Foundations, fast edits: drags and Last edit changes only work out the one edit, however long the history; bevel and finding edits again fast on big shapes; bevel Profile down to -100% (hollow) |
| 2026-10-13 | Foundations, never lose a project: every save and backup copy is checked to open again before it replaces anything |
| 2026-10-13 | Bevel (V): chamfer or round edges and cut corners, pulling away from the edges; Segments and Profile in the Attributes panel |
| 2026-10-13 | Extrude and inset (D and I): drag anywhere in the view; Keep together; the last one can be changed in the Attributes panel; border edges extrude too |
| 2026-10-12 | The tool menu (E): object or modelling tools at the mouse as a ring or a list; one command list behind every menu |
| 2026-10-12 | Autosave: backup copies of the scene in the background (every 5 minutes, newest 5 kept, both changeable in Settings), offered back after a crash |
| 2026-10-12 | Heavy meshes: a 3-million-polygon shape stays quick to select, hover and edit; Help → Add a heavy test shape to try it |
| 2026-10-12 | Phase 3 gate passed: tested by the project lead |
| 2026-10-11 | Edits find their points again when a shape's settings change, and the Scale gizmo scales along two axes at once. Phase 3 complete |
| 2026-10-11 | Move, rotate and scale (W, R, S, T): gizmos for shapes and for points, edges and polygons, snapping, axis locks, typed values in the Coordinates panel; project files at format version 2 |
| 2026-10-11 | Selecting: click shapes in the viewport; select points, edges and polygons by click, box, lasso or brush (through the shape, or only what's visible), loops, rings, grow and shrink, all with undo |
| 2026-10-11 | Points, Edges and Polygons modes (keys 1, 2, 3): see a selected shape's points and edges, and the one under the mouse lights up |
| 2026-10-11 | Phase 2 gate passed: tested by the project lead, "it all felt great" |
| 2026-10-11 | Phase 3 begins: every mesh's connections (loops, rings, borders, pieces) worked out, and a Mesh section with triangle count and a health check for every shape |
| 2026-10-11 | Saving and opening `.avtl` projects: File menu, safe saving with a backup, a question before unsaved changes are lost. Phase 2 complete |
| 2026-10-11 | Settings window (Edit → Settings…, Ctrl + ,): accent, units, navigation, grid and undo memory in one place |
| 2026-10-11 | Undo limited by memory instead of steps: 2 GB as standard, set in Edit → Undo memory, oldest steps forgotten first |
| 2026-10-11 | Object stack foundation: shapes keep recorded edits apart from their settings, worked out layer by layer and cached; Make editable (then C, now Ctrl + E) bakes a shape into a plain mesh |
| 2026-10-10 | Attributes panel: a shape's settings change as you drag or type, one undo step per drag; copy and paste settings. Also: 1 m standard sizes, step arrows, metres or centimetres, round-end rings and centre points, three grid levels, and the B shape list |
| 2026-10-10 | Primitives: cube, plane, cylinder, sphere, disc, tube and cone, standing on the ground, with hard and soft edges |
| 2026-10-10 | Objects panel: select, rename, group, nest, hide and delete objects, with undo and redo |
| 2026-10-10 | Phase 1 gate passed: tested by the project lead, "worked flawlessly and felt good" |
| 2026-10-10 | Perspective, top, front and right views and the four-view layout (F1 to F5, middle click). Phase 1 milestones complete |
| 2026-10-10 | Frame all (H) and frame selected (then F, now Z), gliding the view until everything fits |
| 2026-10-10 | Orbit and zoom around the point under the mouse, with a marker while orbiting |
| 2026-10-10 | A darker studio look from the approved mockup: horizon, finite grid, menu lines inside panels, a red accent with five others to choose from, and a choice of navigation controls |
| 2026-10-10 | Cinema 4D-style navigation (Alt + drag to orbit, pan and zoom, wheel to zoom) and a grid detail switch, with a calmer 1 m grid by default |
| 2026-10-10 | First 3D viewport: gradient, fading grid on the ground, X and Y axes, and a softly lit test cube |
| 2026-10-10 | Phase 0 gate passed: tested by the project lead. Coordinates fitted to its rows and styled as in the mockup, shape icons in blue, Z set as up |
| 2026-10-10 | Calm dark theme and the Inter font. Phase 0 milestones complete |
| 2026-10-10 | First window: the Cinema 4D-style layout with dockable panels, both palettes and a remembered layout |
| 2026-10-10 | Repository, documentation, quality checks and crate structure in place |
| 2026-10-10 | Project started: design document, roadmap, UI mockups and name |

### Snapshots

Pictures of Aventail 3D at memorable moments, newest first. Kept in [docs/screenshots](docs/screenshots).

**2026-11-18: Sculpt mode looks like Paint mode.** The plain page: Edit layers over the Sculpt tab in folding sections, the brush bar at the top of the view, the tool row along its bottom, no toolbar, grid or outline. Before, the same sphere sat on the modelling page ([before](docs/screenshots/2026-11-18-sculpt-mode-before.png)).

![Sculpt mode made like Paint mode](docs/screenshots/2026-11-18-sculpt-mode-like-paint.png)

**2026-10-10: the first primitives.** All seven shapes side by side (the selected cube outlined in the red accent): smooth round sides, crisp rims, and ends made of single faces.

![The seven primitives](docs/screenshots/2026-10-10-primitive-gallery.png)

**2026-10-10: the Objects panel.** The test cube dragged into a group (its name orange while selected), and a second group hidden with its eye.

![The Objects panel](docs/screenshots/2026-10-10-object-manager.png)

**2026-10-10: four views.** Perspective, top, front and right side by side, the flat views each looking at their own grid face on; the active view is outlined in red.

![The four-view layout](docs/screenshots/2026-10-10-four-views.png)

**2026-10-10: orbiting around the mouse.** The view turning around the spot grabbed on the cube's side, marked with a small ring.

![Orbiting around the point under the mouse](docs/screenshots/2026-10-10-orbit-around-the-mouse.png)

**2026-10-10: the studio look.** Darker panels, the viewport's own menu line, a grey sky over the ground with a horizon, a grid fading out around the cube, the green Z axis, the red accent on the active mode, and the navigation controls button in the bottom-right corner.

![The darker studio look](docs/screenshots/2026-10-10-studio-look.png)

**2026-10-10: moving around.** The view orbited with Alt + drag, over the calmer 1 m grid. The grid detail switch sits at the bottom of the left palette.

![The 3D view orbited, with the calm grid](docs/screenshots/2026-10-10-navigation.png)

**2026-10-10: the first 3D viewport.** The grid on the ground fading into the distance, the red X and blue Y axes, and a 2 m test cube in soft studio light, drawn on the GPU.

![Aventail 3D's first 3D viewport](docs/screenshots/2026-10-10-first-3d-viewport.png)

**2026-10-10: the calm theme.** The mockups' gentle greys, the orange accent on the active mode, Inter for text, and the viewport filling its panel edge to edge.

![Aventail 3D with its calm dark theme](docs/screenshots/2026-10-10-theme.png)

**2026-10-10: the first window.** The menu bar and command palette along the top, the mode palette down the left, the viewport's calm grey, Attributes and Objects on the right, Coordinates underneath. Taken by the automatic window test on a virtual screen.

![Aventail 3D's first window](docs/screenshots/2026-10-10-first-window.png)

## Building from source

You need [Rust](https://rustup.rs) installed. Then, in this folder:

```
cargo run -p app              # build and start the app
cargo test --workspace        # run every test
```

The first build downloads dependencies and takes a few minutes. Ready-made Windows builds are attached to every pull request and change on GitHub, under the Actions tab.

## Installing

On Windows, download **aventail-setup.exe** from the newest [release](https://github.com/Rhyslos/Aventail-3D/releases) and run it once. It installs just for you (no admin password), and the installed app keeps itself up to date: each new build downloads in the background and installs when you say so. See [Installing and updating](docs/manual/installing-and-updating.md).

## Documentation

- [User manual](docs/manual/SUMMARY.md): how to use the app. New to 3D, or rusty? Start with [Concepts](docs/manual/concepts.md).
- [DESIGN.md](DESIGN.md): what the app is, the interface plan and the full roadmap
- [ARCHITECTURE.md](ARCHITECTURE.md): how the app is put together
- [CONTRIBUTING.md](CONTRIBUTING.md): how it is built and tested, and the ground rules
- [CHANGELOG.md](CHANGELOG.md): what changed
- [docs/decisions](docs/decisions): why major choices were made
- [docs/SPEC.md](docs/SPEC.md) and [docs/RULES.md](docs/RULES.md): what the app does now, in short, and a one-page digest of the rules in force
- [SECURITY.md](SECURITY.md): how to report a vulnerability

## Contributing

**Aventail 3D isn't accepting outside contributions: it is too early in development.** The design is still moving quickly, and the project is built by one person with AI assistance, so pull requests from others won't be merged.

Bug reports and ideas are welcome through [Issues](https://github.com/Rhyslos/Aventail-3D/issues). See [CONTRIBUTING.md](CONTRIBUTING.md) for how the project is developed.

## License

GNU General Public License v3.0 or later; see [LICENSE](LICENSE) and [NOTICE](NOTICE). You may use, change, share and sell the app, as long as versions you distribute stay open under the same license. Anything you make with it is yours.

Aventail 3D is not affiliated with, endorsed by, or based on code from Maxon or Autodesk. Cinema 4D is a trademark of Maxon; 3ds Max is a trademark of Autodesk.
