# Aventail 3D Manual

This manual describes what Aventail 3D can do **right now**. It grows with every update.
New to something, or just rusty? Start with [Concepts](concepts.md).

### The short version
1. [Install it](installing-and-updating.md) once; it keeps itself up to date.
2. Press **B** for a new shape, pick one (a cube, say) and press **Enter**. [Orbit, pan and zoom](navigating-the-view.md) to look at it from all sides.
3. Press **1**, **2** or **3** to work on its [points, edges or polygons](modes.md), select some, and press **E** for the [tool menu](tool-menu.md): extrude, bevel, loop cut and the rest. Press **W**, **R** or **S** to [move, rotate or scale](transforming.md) what you selected.
4. Lay out its [UVs](unwrapping.md), [paint it](painting-textures.md), and [export it](export-and-import.md) with **File → Export…** for Godot or Substance Painter.

Save with **Ctrl + S**; if the app ever closes unexpectedly, your work comes back from its [backup copies](autosave.md).

## Basics
- [Installing and updating: install once on Windows, and it keeps itself up to date](installing-and-updating.md)
- [Concepts: the ideas behind 3D modelling for games](concepts.md)
- [Interface tour: the window, the modes, and rearranging panels](interface-tour.md)
- [Keyboard shortcuts: every key in one place (Keys on the menu bar)](keyboard-shortcuts.md)
- [The tool menu (E): every tool for what you're working on, at the mouse](tool-menu.md)
- [The quad menu: a right-click menu around the mouse](quad-menu.md)
- [Command search (Space): find and run any command by typing part of its name](command-search.md)
- [Navigating the view: orbit, pan and zoom, and the grid](navigating-the-view.md)
- [How shapes are drawn: shaded or wireframe, the Edges switch, and cavity](viewport-display.md)
- [The Objects panel: select, rename, group, hide, delete, and undo](objects.md)
- [Hide and isolate: get parts out of the way, and show them again](hide-and-isolate.md)
- [Copies and instances: Ctrl + C, Ctrl + V, Alt + V](copies-and-instances.md)
- [The Attributes panel: change a selected object's name and settings](attributes.md)
- [Saving and opening projects](saving-and-opening.md)
- [Working on several projects: tabs](working-on-several-projects.md)
- [Backup copies and crash recovery: autosave](autosave.md)
- [Settings: accent colour, high contrast, units, navigation, grid, undo memory and autosave](settings.md)

## Modelling
- [Primitives: cube, plane, cylinder, sphere, disc, tube, cone, icosphere, torus, capsule, dome, pipe elbow, pie sector, gear, hex grid, hex sphere, stairs and arch](primitives.md)
- [Points, Edges and Polygons modes: working on the parts of a mesh](modes.md)
- [Selecting: click, box, lasso, brush, loops, grow and shrink](selecting.md)
- [Move, rotate and scale: the gizmo, snapping, locks and typed values](transforming.md)
- [Apply transforms: reset rotation and scale while keeping the look](apply-transforms.md)
- [Snap to and Align: put objects exactly against another object](snap-to-and-align.md)
- [Pivots and Edit pivot: move an object's pivot, ready-made places, and the project's units](pivots.md)
- [Symmetry: model one half, and the other follows; Apply mirror](symmetry.md)
- [Extrude and inset: push polygons out or in, and add rings and frames](extrude-and-inset.md)
- [Bevel: chamfer or round edges, and cut corners off](bevel.md)
- [Groove: cut a thin line into a shape, or raise one out of it](groove.md)
- [Loop cut: add a new loop of edges all the way around a shape](loop-cut.md)
- [Slit: cut new edges along a line you draw over a shape](slit.md)
- [Connect, Bridge and Weld: join points, fill gaps between openings, melt points together](connect-bridge-weld.md)
- [Clean-up: delete, dissolve, fill holes, flip normals and fix facing](clean-up.md)
- [Hard and soft edges, and normals: each object's smoothing, crisp corners, smooth curves](hard-and-soft-edges.md)
- [Split off and join: polygons into an object of their own, objects into one](split-and-join.md)
- [Booleans: union, subtract and intersect, with cutters you can keep moving](booleans.md)
- [Modifiers: live changes on top of a shape, switched off, reordered or baked any time](modifiers.md)
- [Remesh: rebuild a closed shape as an even surface of quads](remesh.md)
- [Subdivide: smooth a shape by subdividing it, with creases to keep edges sharp](subdivide.md)
- [Live bevel: bevel a shape's sharp edges and keep the bevel live while you model](live-bevel.md)
- [Array: copies of a shape in a line, a grid or a ring, fence posts, stairs, bolts round a wheel](array.md)
- [Shell: a surface given thickness, for plates, panels, cups and helmets](shell.md)
- [Struts: every edge a bar with joints at the points, for frames, cages and grilles](struts.md)
- [Scatter: copies of other shapes spread over a surface, rocks on the ground, rivets on a plate](scatter.md)
- [Bend along curve: a shape bent along a curve, a rope, a rail, a vine](bend-along-curve.md)
- [Shrinkwrap: a shape's points moved onto another's surface, straps, decals, roads on terrain](shrinkwrap.md)
- [Displace: points pushed in and out by a noise, for rock, ground, cobbles and dents](displace.md)
- [Bend, twist and taper: a shape curled, wrung or narrowed along an axis](bend-twist-taper.md)
- [Lattice: a cage of points round shapes; move its points to bend, squash and swell them](lattice.md)
- [Decimate: fewer polygons, the same shape, for game budgets and levels of detail](decimate.md)
- [Quadify: pairs of triangles joined back into quads, live or once](quadify.md)
- [Weld by distance: points on top of each other melted into one, live or once](weld-by-distance.md)
- [Weighted normals: big flat faces shade flat and bevels shade round, for low-poly hard-surface models](weighted-normals.md)
- [Triangles: Show triangles before export, and the Triangulate modifier to fix them in the shape](triangulate.md)
- [Game bevel: round bevels and flat faces for a game model in one step, without baking](game-bevel.md)
- [Curves: draw a line or start from a circle, arc or spiral, then sweep it into a pipe or rail, or lathe it into a vase](curves.md)
- [Edit layers: keep sets of edits apart, switch them off, move, merge and delete them](edit-layers.md)
- [The edit list: change, switch off, bake into the shape or delete any edit you've made](edit-list.md)
- [Heavy shapes: millions of polygons, and the heavy test shape](heavy-shapes.md)
- *More pages are added here as tools are built.*

## UVs
- [The UV Editor and the UV mode: see and select UVs on the texture square](uv-editor.md)
- [Editing UVs by hand: move, turn, scale and flip pieces](editing-uvs.md)
- [Stitch, cut, align, orient, warp and brush pieces](piece-tools.md)
- [Selecting UVs, isolating pieces and copying UVs](selecting-uvs.md)
- [Seams: mark, clear, from hard edges, suggested, painted, mirrored](seams.md)
- [Unwrap, Relax and Straighten: lay pieces flat](unwrapping.md)
- [Projections: flat, box, cylinder, ball, from the view, and world-aligned UVs](projections.md)
- [Pinning UVs: hold some UVs while the rest is laid out](pins.md)
- [Seam preferences and stretch budgets: where seams may go, how much stretch is allowed](seam-preferences.md)
- [Locking pieces and piece settings: keep a piece as it is, or give it its own unwrap settings](locked-pieces.md)
- [Settings of the automatic UV tools: every choice, never random](uv-settings.md)
- [UV sets and lightmap UVs: several UV layouts on one object, and one for Godot's baked light](uv-sets.md)
- [Auto-unwrap and recipes: every UV step in one click, explained, and the same for a whole kit](auto-unwrap.md)
- [Player view: seams and texture by how the player sees the asset](player-view.md)
- [UV intents: pieces that keep what they were told](uv-intents.md)
- [Unwrap History: how the unwrap and its painting were, to look at and go back to](unwrap-history.md)
- [Seeing and checking UVs: overlap and mirror warnings, numbers on pieces, measuring](seeing-and-checking.md)
- [Why is this here? Every seam and piece explained, with how to change it](why-is-this-here.md)
- [Texture size and texel density](texture-and-density.md)
- [Packing: fit pieces into the texture](packing.md)
- [Checker and Stretch views: check UVs on the model](checker-and-stretch.md)
- [Texture picture and UV layout export: see a real texture on your UVs, and paint over the layout elsewhere](texture-picture.md)
- [Editing UVs on the model: drag the texture on the shape](uvs-on-the-model.md)
- [UVs while you keep modelling](uvs-and-modelling.md)
- [Trim sheets: lay strips along a shared texture's rows](trim-sheets.md)

## Sculpting
- [Sculpting: Sculpt mode, the Draw brush and Smooth, Sculpt layers](sculpting.md)
- [Sculpt brushes: Clay strips, Inflate, Crease, Flatten, Grab, Snake hook and more](sculpt-brushes.md)
- [Symmetry and masks while sculpting](sculpt-symmetry-and-masks.md)
- [Remesh for sculpting: one even surface, pieces merged](remesh-for-sculpting.md)

## Painting
- [Painting textures: Paint mode and the brush, texture sets by material, paint layers, images brought in](painting-textures.md)
- [Outlines: a cartoon line round an object, in the viewport and in the game](outlines.md)

## Materials
- [Material graphs: boxes joined by wires that make a seamless material, the Material mode, comment frames, the preview and using a graph in the painter](material-graphs.md)
- [Material boxes: every box for material graphs, in plain words, by group, with the From the model boxes](material-boxes.md)
- [The shape canvas: drawing your own shapes (leaves, blades, runes) for the Shape box, with the pen, basic shapes, cut-outs and a mirror line, and leaf sheets for alpha cards](shape-canvas.md)

## Export
- [Materials: give parts of a model their own material, for texture sets and engine surfaces](materials.md)
- [Export and import: glTF and OBJ files for game engines and Substance Painter](export-and-import.md)
- [Check for baking: what would spoil a bake, with one-click fixes](bake-check.md)
- [Baking maps: normal, occlusion and more from a high-detail model](baking-maps.md)
- [Kit export and collision: each piece its own file, and Godot collision shapes](kit-export.md)
- [Modular kit helpers: a kit grid, pieces sized to it, and pivot presets](modular-kits.md)
- [Collision shapes: from the exact shape to a box, wrapped in parts round dents, outlined in the viewport](collision-shapes.md)
- [Levels of detail: the Levels panel, simpler copies for a game to draw far away, made with their own modifier changes, reduced, or by hand](levels-of-detail.md)

## Scripting
- [Scripting: write and run LustScript or Lua scripts on your project in the Scripts panel, see what they print, and stop them](scripts.md)
- [Your first script: bevel every hard edge of the selection, built step by step in LustScript and Lua](your-first-script.md)
- [Script reference: every call a script can make, in LustScript and Lua](script-reference.md)

## Reference
- [What's new](../../CHANGELOG.md)

---

For contributors: new pages follow [the page template](_template.md).
