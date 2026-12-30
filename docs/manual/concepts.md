# Concepts

Plain-language explanations of the ideas Aventail 3D is built around. Other pages link here instead of re-explaining.

## Mesh basics

**Vertex (point)** — A single position in 3D space. Everything else is built from these.

**Edge** — A straight line between two vertices.

**Polygon (face)** — A flat surface enclosed by edges. Aventail 3D works with:
- **Triangles** (3 sides): what game engines and GPUs actually render. Everything gets triangulated on export.
- **Quads** (4 sides): the easiest to work with while modelling. Loop and ring tools rely on them.
- **N-gons** (5+ sides): fine on flat surfaces in hard-surface work, but they can triangulate unpredictably on curved ones and cause shading errors.

**Element (component)** — A vertex, edge or polygon: one of the parts a mesh is made of. The Points, Edges and Polygons modes work on elements instead of whole objects (see [Modes](modes.md)).

**Selecting through** — Selecting with a box, lasso or brush can take only what faces you (*visible only*), or everything inside the outline, including the far side of the shape hidden behind it (*through*). The app selects only what you can see unless you switch **Select only visible** off: see [Selecting](selecting.md).

**Topology** — How the vertices, edges and polygons are connected, as opposed to where they sit. Two meshes can have the same shape but different topology.

**Edge loop** — A chain of edges running through quads, end to end, like a belt around the mesh. **Edge ring** — the edges running *across* a loop, like the rungs of a ladder.

**Loop cut** — Cutting a new edge loop through a ring of quads: every edge of the ring is cut, and the new points are joined across each quad. It adds rows exactly where you need them, instead of everywhere. See [Loop cut](loop-cut.md).

**Mitre joint** — Where two straight pieces meet at an angle with no rounding, each cut at half the angle, like the corner of a picture frame. A pipe bent this way keeps its full width. See [bending an extrude](extrude-and-inset.md#bend-it-pipes-that-turn-a-corner).

<a id="cavity"></a>**Cavity** — A way of drawing a model in the viewport that brightens ridges and darkens creases and inner corners, like dust settling in the cracks and light catching the edges. It makes a shape's form read clearly without changing it. See [How shapes are drawn](viewport-display.md#cavity).

<a id="ambient-occlusion"></a>**Soft corners (ambient occlusion)** — A soft shade where surfaces meet and in deep folds, because less of the light from all round reaches in there: under a crate, along the foot of a wall, in an eye socket. It tells the eye what touches what. The viewport can draw it live (**Display → Soft corners**, off as standard; see [How shapes are drawn](viewport-display.md#soft-corners)); the painter can also work it out once and keep it as a [baked map](#uvs-and-texturing), called occlusion there.

**Spiral (helix)** — A curve that goes round and round while climbing along a line, like a spring, a screw thread or a spiral staircase. An extrude bent past one full turn becomes one. See [Spirals](extrude-and-inset.md#spirals-going-round-more-than-once).

**Bridge** — A band of new polygons between two openings (open borders, or two polygons that are removed), like a tube between two holes. See [Connect, Bridge and Weld](connect-bridge-weld.md).

**Weld** — Melting points into one, at their middle or onto a chosen point. Polygons squeezed to fewer than three corners disappear. See [Connect, Bridge and Weld](connect-bridge-weld.md).

**Crack** — Two points sitting on one spot without being joined, so the polygons either side don't share their edge: the surface looks whole but has an open [border](#mesh-basics) there. Imported models are often cracked along every UV seam and hard edge. **Weld by distance** — Melting every pair of points closer together than a tiny distance into one, closing the cracks all over a shape at once. See [Weld by distance](weld-by-distance.md).

**Dissolve** — Removing an edge or point without leaving a hole: the polygons around it merge into one. *Deleting* removes the polygons too, and leaves a hole. See [Clean-up](clean-up.md).

**Bent polygon** (non-planar polygon) — A polygon whose corners don't all lie flat on one plane, like two sides of a box merged into one round the corner. It can't be drawn as one flat shape, so it's cut into triangles along its fold; it shades less cleanly than flat polygons and game engines may cut it differently. Dissolve asks before making one across a sharp corner. See [Clean-up](clean-up.md#dissolving-across-a-sharp-corner).

**Fill hole** — Closing an opening (a loop of border edges) with a polygon, like a lid. See [Clean-up](clean-up.md).

**Slide** — Moving points along the edges they already have, so they stay on the surface, instead of moving them freely through space. See [Move, rotate and scale](transforming.md#slide).

**Slit** — Cutting new edges along a line drawn over the shape, across any polygons, as you see them (or right through the shape). Other programs call this a knife or line cut. See [Slit](slit.md).

**Triangle count** — How many triangles a model becomes once every face is cut into triangles, as game engines and GPUs do: a quad is 2, an n-gon with 8 corners is 6. It's the usual measure of how heavy a game asset is. The Attributes panel shows it for every shape.

**High-poly and low-poly** — A *high-poly* model has millions of small polygons for fine detail, like a sculpt or a 3D scan; it's too heavy for a game. A *low-poly* model is the light version a game uses, often modelled on top of the high-poly one (*retopology*), with the detail baked into textures. The app copes with high-poly shapes in the scene: see [Heavy shapes](heavy-shapes.md).

**Border (open edge)** — An edge with a face on one side only, like the rim of a plane or the open end of a pipe. A shape with none is *closed*, like a solid. Borders are fine where you mean them; in a shape meant to be solid, they're holes.

**Flipped normal** — Every face has a front, the side its *normal* points to. Neighbouring faces should all face outwards; a face pointing the other way is *flipped*, and shades, bakes and exports wrongly. [Clean-up](clean-up.md) finds and fixes them.

**Extrude** — Pushing polygons (or border edges) out of a shape and building new polygons, the *walls*, between where they were and where they are now: the most common way to add volume. Pushing them in makes a recess. See [Extrude and inset](extrude-and-inset.md).

**Inset** — Shrinking polygons inward, flat on the surface, with a ring of new polygons around them: a frame or border drawn onto the shape, often followed by an extrude. See [Extrude and inset](extrude-and-inset.md).

**Bevel and chamfer** — Cutting a sharp edge away and putting a strip of polygons in its place. A *chamfer* is a single flat strip; a *bevel* with more segments is rounded. A *cove* is a bevel that curves inward instead, hollowing the edge out. Where several bevelled edges meet at a corner, a rounded bevel fills the corner with a small curved *corner patch*, like a piece of a ball on a rounded box. Real objects rarely have perfectly sharp edges, so a small bevel catches the light and makes a model read as solid. See [Bevel](bevel.md), the tool, and [Live bevel](live-bevel.md), a [modifier](#objects-and-scenes) that keeps the bevel live while you model.

**Bevel weight** — A value on an edge, 0 to 1, for the [Live bevel](live-bevel.md) modifier set to *Marked edges*: which edges it bevels, and how much of its width (1 full, 0.5 half, 0 not at all). Like a crease, it changes nothing on its own. Set in the Edges mode, in the Attributes panel's *Selected edges* section; drawn lime green while editing.

**Mid-poly** — A way of making game models between low-poly (few polygons, detail baked into a normal map) and high-poly (every detail modelled): the shape gets small bevels on its edges and [weighted normals](#shading-and-normals) so it shades cleanly, and nothing is baked. Quick to change and good up close; common for props and buildings. The [Game bevel](game-bevel.md) sets it up in one step.

**Panel line (groove, ridge)** — A thin line cut into a surface (a groove) or raised out of it (a ridge): the seams between panels on a gun or a vehicle, slots, score lines, trims. They break up big flat areas so a model reads as built from parts, and they bake well into normal maps. See [Groove](groove.md).

**Manifold** — A mesh that could exist as a real, solid object: every edge is shared by exactly two polygons. Non-manifold geometry (edges shared by three faces, loose edges, holes) often breaks booleans, bakes and some tools.

**Closed solid (watertight)** — A shape whose surface closes all the way round, with no holes, so it has a clear inside and outside, like a sealed box. It is [manifold](#mesh-basics) and has no [borders](#mesh-basics). Booleans, 3D printing and some bakes need closed solids. A plane, or a cylinder without caps, isn't one.

**Subdivision (subdivision smoothing, subD)** — Smoothing a shape by splitting each polygon into smaller ones and moving every point towards the average of its neighbours, level after level, so a simple low-polygon **cage** stands for a smooth surface. The usual method, which this app uses, is **Catmull-Clark**: each level turns every polygon into quads, four times as many each time. It changes the shape itself, unlike [smoothing the shading](#shading-and-normals), which only changes how light falls on it. (3ds Max calls it TurboSmooth, Blender a Subdivision Surface.) See [Subdivide](subdivide.md).

**Crease** — A value on an edge, 0 to 1, for subdivision: how sharply the edge is kept. 0 is smoothed like any other edge, 1 stays fully sharp, and in between the edge stays sharp for part of the levels, coming out as a tighter curve. Creases don't change the shading or the shape without a subdivision modifier. See [Subdivide](subdivide.md#keeping-edges-sharp-creases).

**Boolean** — Combining shapes as if they were solid blocks: **Union** joins them into one, **Subtract** cuts one out of another, **Intersect** keeps only where they overlap. The name comes from the logic words *or*, *and not* and *and*. See [Booleans](booleans.md).

**Cutter** — In a boolean, a shape that cuts (or is added to, or intersected with) the shape you keep. In this app cutters stay objects of their own, drawn as outlines, and the cut follows when you move or edit them. See [Booleans](booleans.md).

## Curves

**Curve (spline)** — A line through space defined by a few points, bending smoothly or turning sharply at each one. Curves aren't surfaces: a game engine can't draw one on its own. They're guides that become solids through a sweep or a lathe. In this app a curve is an object of its own. See [Curves](curves.md).

**Bézier handle** — The two short arms on a curve's point that pull the curve towards them, like magnets: the longer the arm, the further the curve swings out before it turns. A point with no handles is a sharp corner; a *smooth* point keeps its two handles in one line, so the curve passes through without a kink. Named after Pierre Bézier, who used these curves to design car bodies; drawing programs' pen tools use the same idea.

**Sweep** — A solid made by carrying a cross-section (the profile) along a curve, like squeezing icing from a piping bag along a path: a circle makes a pipe or a cable, a rectangle a bar, a moulding's outline a trim. (Other programs call it *extrude along path*, *loft* or a *sweep NURBS*.) See [Curves](curves.md).

**Lathe** — A solid made by spinning a curve round an axis, like turning wood or throwing a pot: draw half a vase's outline and it becomes the vase. (Also called a *revolve* or *spin*.) See [Curves](curves.md).

**Profile (cross-section)** — The shape a sweep carries along its curve: what you'd see if you sawed through the pipe or rail. A built-in circle, square or rectangle, or another curve you draw. See [Curves](curves.md).

**Handle types** — How a curve point's two handles behave. *Sharp*: no handles, a corner. *Smooth*: the handles stay in one line, so dragging one swings the other round with it and the curve never kinks there. *Broken*: each handle moves on its own, for a kink with curved sides (a heart's top, a leaf's tip). *Auto*: the app works the handles out from the neighbouring points, so the curve stays smooth as they move; pulling an auto handle by hand makes the point smooth. (Other programs call these *corner*, *aligned* or *smooth*, *free* or *vector*, and *automatic*.) See [Curves](curves.md#handle-types).

**Fillet (round corner)** — A sharp corner replaced by a small arc of a chosen radius, as a woodworker rounds a table's corner or an engineer rounds a bracket's: softer to look at, catches light, and in a sweep makes a smooth bend in the pipe instead of a mitred one. The app's command is **Round corners**. See [Curves](curves.md#rounding-corners).

**Resample (even spacing)** — Putting a curve's points again at equal distances along it, keeping its shape: a drawn curve's points often bunch up in some places and spread out in others, which makes its sweep's detail and twist uneven. The app's command is **Even spacing**. See [Curves](curves.md#spacing-points-evenly).

## Objects and scenes

**Object** — Anything listed in the Objects panel: a mesh, a primitive, a group. See [The Objects panel](objects.md).

**Group** — An empty object whose only job is to hold other objects, so they can be moved, hidden or exported together. (Some programs call it a *null* or an *empty*.) Put the parts of one asset in a group and give it the asset's name.

**Mode** — What kind of thing your tools work on: whole objects, or a mesh's points, edges or polygons, or its UVs. The same Move tool moves a whole object in Model mode and a single edge in Edges mode. See [Interface tour](interface-tour.md#modes).

**Tool menu** — The menu that opens at the mouse when you press **E**, holding the tools for what you're working on: object tools in Model mode, modelling tools while editing points, edges or polygons. Shown as a ring (a *radial* or *pie* menu) of icons, whose places never move, or as a list. See [The tool menu](tool-menu.md).

**Primitive** — A ready-made shape (cube, cylinder, sphere…) built from a few settings, like size and segments, which stay editable. In this app every primitive stands on the ground with its pivot at the middle of its base. See [Primitives](primitives.md). Ready-made [curves](#curves) (line, circle, arc, spiral) work the same way.

**Project file (.avtl)** — The file your scene is saved in: every object, its settings and edits, and what was selected. It's this app's own working format; models go to other programs by *exporting* them instead. See [Saving and opening projects](saving-and-opening.md).

**Backup copy (autosave)** — A copy of your scene the app saves by itself in the background, every few minutes while you have unsaved changes, so a crash or power cut costs at most those minutes. Backup copies are kept in the app's own folder, never in place of your project file, and are offered back the next time the app starts if it didn't close normally. See [Backup copies and crash recovery](autosave.md).

**Build (build number)** — One finished version of the app, made automatically each time a change is done and its checks pass. Builds are numbered in order (412, 413…), so a higher number is newer. The number is in the window's title. The installed app looks for newer builds by itself. See [Installing and updating](installing-and-updating.md).

<a id="code-signing"></a>**Code-signing** — A digital stamp on a program that proves who made it and that nobody changed it since. Windows and web browsers warn before running a program without one, or one that few people have downloaded yet. The app isn't signed yet, so its setup program gets that warning the first time; see [Installing and updating](installing-and-updating.md).

**Emergency copy** — One last backup copy the app saves by itself when it crashes with an error, holding your work as it was a moment before. It is offered back at the next start with the other backup copies. See [Backup copies and crash recovery](autosave.md#the-emergency-copy).

**Base and edits** — A shape in this app is kept in two parts: its *base*, what it starts from (a primitive's settings, or a plain mesh), and the *edits* recorded on top of it, such as moving some points. The final shape is the base with the edits applied.

Because the two are kept apart, a primitive's settings stay editable after you've modelled on it: change a cube's height and your edits are made again on the taller cube. Moving, rotating and scaling points, edges and polygons records edits like this ([Move, rotate and scale](transforming.md)). Each edit also remembers *where* its points were, so when new settings renumber the points (more segments, say), it finds them again by place ([Changing settings after editing](transforming.md#changing-settings-after-editing)).

**Edit layer** — A set of edits kept together on an object. An object's edits are kept in layers, applied bottom first, each working on the shape the ones below it made; new edits go into the top layer that is switched on. A layer can be switched off to see the shape without its edits, moved, merged into the layer below or deleted with everything in it. 3ds Max users know the idea as a stack of Edit Poly modifiers. See [Edit layers](edit-layers.md).

**Edit list** — The list of an object's edits in the Edit layers panel. Any edit in it can be opened and changed, and the edits after it are made again. *Bake into shape up to here* bakes the old edits up to one into the shape, so they no longer have to be made again: the shape stays the same, but those edits can't be changed any more. See [The edit list](edit-list.md).

**Modifiers palette** — The thin column of buttons beside the Attributes panel (on the right of the viewport, or of the UV Editor in the UV Edit layout; hidden in the UV mode), for things that change a shape without destroying it. Its first button adds an edit layer; then come the [booleans](booleans.md) (Union, Subtract, Intersect), then one button per kind of [modifier](#objects-and-scenes), grouped by family (Subdivide, Live bevel and Scatter onto surface, then Add lattice, Bend along curve and Shrinkwrap onto, then Remesh and Decimate, then Weighted normals and the [Game bevel](game-bevel.md), so far). More join it in later versions.

**Modifier** — A change worked out live on top of a shape, after its edits, booleans and mirror, rather than made to its points: you can change its settings, switch it off, reorder it or remove it at any time, and the shape underneath stays as you modelled it. An object's modifiers are its **modifier stack**, worked out first to last, each on the result of the one before. **Bake into shape** makes them permanent. (Blender and 3ds Max call them modifiers too; Cinema 4D has generators and deformers.) See [Modifiers](modifiers.md).

**Remesh** — Rebuilding a shape's surface from scratch as even polygons, ignoring how it was made: useful after booleans, joins or rough modelling, at the price of sharp corners rounded slightly and UVs to redo. See [Remesh](remesh.md).

**Voxel** — A small cube of a 3D grid, the 3D cousin of a pixel. A voxel remesh fills a grid of voxels with the shape (each inside or outside), then wraps a new surface round the inside ones; the **voxel size** is how big the cubes are, and so roughly how big the new polygons are.

**Decimation (polygon reduction)** — Making a shape lighter by taking polygons away where they matter least, flat areas first, so it looks nearly the same with far fewer [triangles](#mesh-basics): to meet a game's budget, or to make [levels of detail](#the-game-asset-pipeline). The points that stay are the shape's own. See [Decimate](decimate.md).

**Quadify** — Joining pairs of neighbouring [triangles](#mesh-basics) back into quads by taking away the edge between them, the squarest and flattest pairs first: a triangulated shape (an import, a decimated or boolean-cut shape) becomes easy to loop cut and smooth again. It doesn't change the triangle count a game sees: a quad is two triangles to the engine. See [Quadify](quadify.md).

**Triangulate** — A [modifier](#objects-and-scenes) that cuts every polygon (or every quad) into [triangles](#mesh-basics), fixing in the shape the cut the export would make (*Fixed*) or one with fewer long thin triangles (*Beauty*). The opposite of [Quadify](#objects-and-scenes). See [Triangles](triangulate.md).

**Scatter** — Spreading copies of one or more shapes over a surface (on its points, on its polygons' centres, or at random), each standing on it by its [pivot](#objects-and-scenes), with random turns and sizes if you like: rocks on the ground, rivets on a plate. The shapes scattered stay objects of their own, and the copies follow them. See [Scatter](scatter.md).

**Array** — Copies of a shape laid out live in a line, a grid or a ring (round its [pivot](#objects-and-scenes) or another object), all part of the same object: edit the shape and every copy follows. Copies that touch can be welded into one surface. See [Array](array.md).

**Shell (thickness)** — Giving a single surface a real thickness: a copy of it behind (or in front), facing the other way, joined to it along its open [borders](#mesh-basics) by a strip of polygons, the **rim**. A plane becomes a plate, a bowl's surface its wall. (Blender calls it Solidify.) See [Shell](shell.md).

**Struts** — Bars made from a shape's [edges](#mesh-basics): each edge becomes a closed bar of its own (a **strut**) with a set thickness and number of sides, and each point a small closed block (a **joint**) hiding the bars' ends. For frames, cages and grilles. Not the same as the viewport's **Wireframe** look, which only draws the edges as lines and exports nothing. See [Struts](struts.md).

**Deformer** — A kind of [modifier](#objects-and-scenes) that only moves a shape's points: its polygons, UVs, seams and materials stay as they were, so it is textured just as before, only bent. Each deformer works in a space of its own (a box, or an axis through a centre) over a range, and what lies past the range carries on unbent. The [lattice](lattice.md) is the first; [Bend along curve](bend-along-curve.md), [Shrinkwrap](shrinkwrap.md), [Displace](displace.md) and [Bend, twist or taper](bend-twist-taper.md) follow.

**Bend, twist and taper** — Three classic [deformers](#objects-and-scenes) that change a shape along one axis: a **bend** curls it into an arc, a **twist** turns each slice of it round the axis, a **taper** makes each slice narrower or wider. Each works away from a **centre** (usually the pivot), between **limits** along the axis; past the limits the shape carries on unchanged. See [Bend, twist and taper](bend-twist-taper.md).

**Bend along curve (curve deform)** — Bending a shape so it runs along a [curve](#curves): its length follows the curve and its cross-section turns with it, as a sweep's does. The curve stays live, so reshaping it reshapes the shape. (Other programs call it a *curve modifier* or *path deform*.) See [Bend along curve](bend-along-curve.md).

**Shrinkwrap** — Moving a shape's points onto another shape's surface, the *target*: to the nearest place on it, or along a direction until they meet it. For straps, decals and roads that must hug something. See [Shrinkwrap](shrinkwrap.md).

**Noise (displacement)** — A pattern of random-looking bumps worked out from a place and a number, the *seed*, so it is the same every time: soft rolling lumps, sharp ridges or rounded cells, in layers of ever smaller bumps (*octaves*, the **Detail**). **Displacing** a shape pushes each point in or out by the noise's value where it is, for rock, ground and wear. See [Displace](displace.md).

**Lattice (cage)** — A box of points round one or more shapes, an object of its own drawn as lines; moving its points bends, squashes and swells the shapes inside smoothly, through each shape's **Lattice** modifier. Its **divisions** are how many points it has along each side. (Other programs call it a *lattice deformer*, or *FFD*, free-form deformation.) See [Lattice](lattice.md).

**Bake into shape** — Turning a shape into a plain mesh with no settings: its base and edits are baked together, so what you see becomes the new starting point. Do it when you no longer need the settings, or before editing a mesh freely. Undo brings the settings back. A shape's [modifiers](#objects-and-scenes) that are on are baked in too. (Other programs call it *make editable*, *convert to editable poly* or *collapse*.) See [Objects](objects.md#bake-into-shape).

**Hierarchy** — Objects can be children of other objects (sit *inside* them, in the Objects panel's tree). Moving a parent moves its children with it, and hiding it hides them too.

**Undo history** — The list of changes you've made, kept so they can be taken back (undo, `Ctrl + Z`) and done again (redo, `Ctrl + Y`). This app keeps steps while it's open, up to a memory limit (2 GB as standard, set in **Edit → Settings… → Speed and memory → Undo memory**), then forgets the oldest first. There's no limit on the *number* of steps. See [Objects](objects.md).

**Pivot (axis / origin)** — The point an object rotates and scales around. In Godot, it's also the point the asset is placed and snapped by, so where you put it matters: on the hinge of a door, at the bottom corner of a wall piece. The [gizmo](transforming.md) sits on it. With **Edit pivot** on you can move and turn it without moving the shape; see [Pivots and Edit pivot](pivots.md).

**Stretched object (uneven scale)** — An object scaled more along one of its axes than another in the Model mode, say twice as tall as it is wide. The shape itself isn't changed: the object is drawn stretched. Edits that measure across a shape (an inset's border, a bevel's width, which way is "straight out", a bend) have to know about the stretch, or they come out stretched too: a border wider on one side, a round pipe turning oval.

Extrudes, insets, bevels, grooves and bends in this app take the object's stretch into account ([on a stretched object](extrude-and-inset.md#on-a-stretched-object)). Scaling the points in the Points mode instead changes the shape itself, with no stretch on the object; many modellers prefer it for that reason. To fix the stretch for good, [apply the scale](apply-transforms.md): the shape takes it, and the object goes back to 100%.

**Applying transforms (freezing)** — Making an object's placement part of its shape: its rotation goes back to 0° and its scale to 100% (its position to the centre, if you choose), while it looks the same, because its points move to where they were seen. Afterwards edits and game engines see a plain, unturned, unscaled object. Other programs call it *apply*, *freeze transformations* or *reset XForm*. See [Apply transforms](apply-transforms.md).

**Gizmo** — The handle drawn on what's selected while moving, rotating or scaling: arrows, rings and boxes in the axis colours, with **X**, **Y** and **Z** at their ends. Dragging one part changes the selection in that direction only. See [Move, rotate and scale](transforming.md).

**Snapping** — Making a move, turn or resize jump to exact places (a point, an edge, the grid) or steps (15°, 10%) instead of going wherever the mouse is. See [Move, rotate and scale](transforming.md#snapping).

**World and object axes** — The *world's* axes are the same everywhere: Z is always up. An *object's own* axes turn with it: a cube turned on its side has its own Z pointing sideways. The gizmo can follow either (press `L`).

**Axes (X, Y, Z)** — The three directions of 3D space, always coloured X red, Y blue, Z green. (Most 3D programs colour Y green and Z blue; this app swaps them, so blue is the second ground direction. The letters are always shown too.) In this app **Z points up**, and X and Y lie flat on the ground; a green line rising from the origin marks Z. Some 3D programs, Godot and the glTF file format use Y for up instead; the app converts when it exports, so models arrive standing upright.

**Origin and grid** — The origin is the point where X, Y and Z are all zero: the centre of the world, where the **X** (red) and **Y** (blue) axis lines cross. The grid on the ground helps you judge sizes: in this app its lines are 1 m apart, and you can add fainter lines every 50 cm (cutting each square into four) or every 10 cm when you need them. It's drawn around the point you're looking at and fades out at its edges, so it reads as a work surface rather than an endless floor. Lengths are shown in metres as standard, or centimetres if you prefer; 1 m is 100 cm.

**Units** — What a project's lengths are measured in: metres or centimetres, saved with the project. Game engines differ: Godot and Unity count 1 unit as 1 metre, Unreal as 1 centimetre. The shapes are the same either way; only the numbers you read and type change. See [Units](pivots.md#units-metres-or-centimetres).

**Local vs. world space** — *World* directions are the same for the whole scene. *Local* directions follow the object's own rotation.

<a id="instances"></a>**Instance** — An object that shows another object's shape instead of having its own. Change the original and every instance changes too. See [Copies and instances](copies-and-instances.md).

**Symmetry (mirror modelling)** — Working on one half of a shape while the other half copies every change, mirrored across a plane through the middle. In this app the other half is a *live mirror*: a copy drawn and exported with the object, joined to your half where they meet, that follows every edit (other programs call it a mirror modifier). The mirror belongs to the object: its plane goes through the object's pivot and moves and turns with it. *Applying* the mirror makes the other half real geometry and switches symmetry off. See [Symmetry](symmetry.md).

## Viewing the scene

**View dice (view cube)** — A small cube in a corner of the 3D view that turns with the scene, so you always see which way you're looking. Clicking a face, edge or corner swings the view round to look from there; 3ds Max calls it the ViewCube. See [The view dice](navigating-the-view.md#the-view-dice).

**Orbit, pan and zoom** — The three ways to move the view. *Orbiting* turns the camera around a point, like walking around a statue. *Panning* slides the camera sideways or up and down without turning it. *Zooming* (strictly, *dollying*) moves the camera closer or farther. None of them change the model. See [Navigating the view](navigating-the-view.md).

**Perspective and flat (orthographic) views** — A *perspective* view shows the scene as your eye or a camera would: far things look smaller, and parallel lines meet in the distance. A *flat* view (the proper term is *orthographic*) drops that: things look the same size however far away they are, and parallel lines stay parallel, like a technical drawing or a floor plan.

That makes flat views good for checking that edges line up, that two parts are the same height, or that a shape is symmetrical, because nothing is distorted. The **top**, **front** and **right** views are flat views looking straight down, from the front (along Y), and from the right (along X, back towards the origin).

The **Orthographic** view is flat too but can be turned any way: press **P** in any view to switch between perspective and orthographic. See [Navigating the view](navigating-the-view.md#views-and-the-four-view-layout).

<a id="anti-aliasing"></a>**Anti-aliasing (smoothing of outlines)** — Hiding the small stairs that slanting edges make on a screen's square pixels, by letting a pixel an edge runs through show a mix of both sides. *4×* means each pixel is worked out from four samples. Games have the same choice in their graphics settings (often called MSAA 4×). In this app it is **Settings → Speed and memory → Smooth outlines**; see [Smooth outlines](viewport-display.md#smooth-outlines). (Not the same as a shape's [smoothing](#shading-and-normals), which is about its shading, nor the brush's.)

**Camera pivot** — The point the view turns around and moves towards. In this app it's normally the spot under the mouse when you start to orbit, pan or zoom, so you turn around and close in on whatever you point at; over empty space it is always something you can see. A small ring shows it while you orbit. (Not the same as an object's pivot, which belongs to the object.)

**Tab** — One open project in the window. Several projects can be open at once, each in its own tab on the menu bar, each with its own shapes, selection, view, mode and undo history; click a tab to switch. Objects copied in one tab paste into another with their materials, paint and graphs. (Not to be confused with a *panel's* tab, the name at a panel's top-left you drag it by.) See [Working on several projects](working-on-several-projects.md).

**Sleeping tab** — A tab you've left for a while puts away what it keeps ready to draw (its shapes and textures on the graphics card, pictures worked out from them), freeing memory, and shows a small moon. Everything you made, chose or haven't saved is kept, and using the tab wakes it as you left it; only the drawing has to be made again, which takes a moment for a big project. See [Sleeping tabs](working-on-several-projects.md#sleeping-tabs).

**Layout** — A whole arrangement of the app's window kept for one kind of work: which panels are shown and where. The app has five, **Standard**, **Sculpt**, **UV Edit**, **Paint** and **Material**, switched with the buttons on the right of the menu bar; each remembers your own changes. (Not to be confused with a *UV layout*, the way a shape's UVs are laid out on the texture.) See [Interface tour](interface-tour.md#layouts).

**Simplified drawing** — A lighter copy of a heavy shape (200 000 triangles or more) that the app makes for itself and draws in the shape's place when the shape is small on screen, so far away that the difference can't be seen. It only ever affects how fast the view is drawn: the shape itself, what you edit and what you export are untouched, and there's nothing to set. (Not the same as an [LOD](#the-game-asset-pipeline), a simpler version of a model made on purpose for the game engine.) See [Heavy shapes](heavy-shapes.md#what-youll-notice-with-a-heavy-shape).

**Isolate** — Showing only the selection for a while, with everything else hidden, so you can work on it without distractions. See [Hide and isolate](hide-and-isolate.md).

## Shading and normals

**Normal** — An invisible arrow pointing out of a surface, telling the renderer which way the surface faces. Lighting is calculated from normals.

**Flipped normals** — Normals pointing inward. The surface looks inside-out or disappears in a game engine.

**Hard and soft edges (smoothing)** — A *soft* edge blends the shading of the two faces next to it, so they look like one smooth surface. A *hard* edge keeps a sharp light/dark break. Hard-surface models need the right edges marked hard, or curved and flat areas shade wrongly. Other programs may call this *smoothing groups* or *Phong* breaks. See [Hard and soft edges](hard-and-soft-edges.md).

**Smoothing by angle (auto-smooth)** — Shading an edge hard wherever its polygons meet more sharply than an angle, and soft everywhere else, instead of choosing edge by edge. In this app each object has its own smoothing: *smoothed by angle* (the standard, at 30°), worked out again after every change, or shaded only by the edges you mark hard. Change it on the object's Smoothing row in the Attributes panel, or with **Mesh → Shading → Smooth by angle**. See [Hard and soft edges](hard-and-soft-edges.md#smoothed-by-angle).

**Weighted normals** — A trick that makes large flat faces shade perfectly flat on low-poly bevelled models, without baking a normal map: at each corner, bigger polygons count for more when the [normal](#shading-and-normals) is worked out, so a big face's corners point straight out of it and the bevels beside it bend the light round. In this app it's a [modifier](#objects-and-scenes), best last in the list. See [Weighted normals](weighted-normals.md).

**Custom normals** — Normals set on a shape's polygon corners (by [Weighted normals](weighted-normals.md), so far) instead of worked out from its hard edges and Smoothing. They're drawn, exported (and the tangents for normal maps made from them) as they are. They fit only the shape they were made for: an edit that moves points, changes polygons or hard edges drops them, and the shading is worked out the usual way again. (Other programs call them *explicit*, *split* or *locked* normals.)

## UVs and texturing

**UV map** — A flattened copy of the mesh's surface, laid out on a square, telling the engine where each part of a texture goes. "U" and "V" are just the names of the 2D axes, like X and Y.

**Seam** — An edge where the surface is "cut" so it can be flattened. Every UV piece is bounded by seams. In hard-surface work, a good starting point is placing seams on hard edges. The ready-made shapes come with their seams marked where they're cut open; see [Seams](seams.md) to mark your own or have them suggested.

**Too curved to lie flat** — Round a point where the surface comes to a tip or a corner (a cone's tip, a box's corner), the polygons add up to less than a full turn, so they can't lie flat around it without folding over each other, like a paper party hat. A seam from the point to the piece's edge lets them open out instead. (The shortfall is called the point's *angle defect*.) Suggest seams and Unwrap add that seam when a point falls more than 60° short; gentler curves, spread over many points like a ball's, lie flat with a little stretch instead. See [Seams](seams.md).

**UV set** — One of several UV maps an object can keep, each a whole layout of its own: one to paint, another for baked light (a **lightmap**, which Godot calls UV2). The UV tools work on one at a time. See [UV sets](uv-sets.md).

**Projection** — Laying UVs on by throwing the texture onto the model from outside, like a slide projector, from a flat square, a box, a cylinder or a ball placed round it, instead of cutting the surface open and laying it flat. **World-aligned** UVs are projected from the world's own axes at a set texel density, so neighbouring pieces of a modular kit get a texture that runs on across their joins. See [Projections](projections.md).

**Mip level (mipmap)** — A smaller copy of a texture that a game draws when the surface is far away: level 1 is half as wide, level 2 a quarter, and so on, each pixel the average of the ones it replaces. Fine details and pieces packed close together blur into each other at the deeper levels. See [Texture picture](texture-picture.md).

**Texels per screen pixel** — How many texture pixels land on one pixel of the player's screen. About one is right; well under one and the texture looks blurry up close; well over one and texture is spent where nobody sees the detail. See [Player view](player-view.md).

**UV intent** — What a UV piece was told to be (a straight strip, on a trim row, at a texel density, this way up), kept with it so that when you change the model it's made so again instead of just being laid out anew. See [UV intents](uv-intents.md).

**Bake seam** — A line or smear a normal-map bake shows where the UV seams and the shading disagree: a seam along a smooth edge shows as a thin line, and a hard edge without a seam smears. Display → Bake seams shows both before baking. See [How shapes are drawn](viewport-display.md).

**Seam preference** — A note on an edge for the automatic UV tools: **prefer** (when a cut is needed, here first) or **never** (no cut here unless a piece couldn't lie flat otherwise). Not a seam itself. See [Seam preferences and stretch budgets](seam-preferences.md).

**Stretch budget** — How much stretching a piece may have once laid flat (1.5× means nearly all of it within one and a half times of perfect). Pieces over budget get cut further. See [Seam preferences and stretch budgets](seam-preferences.md).

**Texture set** — The textures one material is painted with, made of **paint layers** mixed bottom first, like layers in a paint program. It goes by the material's name: materials with the same name share one. See [Painting textures](painting-textures.md).

**Paint mode** — The mode for painting textures on the model (the brush on the mode palette). A left drag paints instead of selecting, and the Attributes panel shows the brush. See [Painting textures](painting-textures.md).

**Paint layer** — One layer of a texture set: pixels painted (or a picture brought in), mixed over the layers under it where painted, letting them show through elsewhere. Besides paint layers there are **fill layers** (one colour everywhere) and **groups** (layers mixed together, then laid on as one). See [Painting textures](painting-textures.md#paint-layers).

<a id="blend-mode"></a>**Blend mode** — How a paint layer's colour mixes with the colours under it: *Normal* covers them; *Multiply* darkens (shadows, dirt); *Screen* lightens (highlights); *Darken* and *Lighten* keep the darker or the lighter; *Colour dodge* burns bright (glints); *Overlay* adds contrast, *Soft light* a little of it; *Add* and *Subtract* add or take away colour; *Colour* and *Hue* tint while keeping the shading. See [Painting textures](painting-textures.md#paint-layers).

<a id="colour-change"></a>**Colour change** (a kind of paint layer) — A layer without paint of its own that changes the colours of the layers under it, or of the one it is clipped to: warmer, stronger, darker, or one colour into another. Paint programs call it an adjustment layer. The paint stays as it is, so hiding the layer brings the old colours back. See [Painting textures](painting-textures.md#changing-colours-at-the-end).

**Roughness** — How rough a surface is, from smooth and shiny (0%) to rough and dull (100%). A game engine uses it to decide how sharp the surface's reflections are. One of the [realism channels](painting-textures.md#realism-channels).

**Metal (metalness)** — Whether a surface is bare metal (100%) or not (0%). Metal reflects in its own colour; other materials show their colour with a thin, colourless shine over it. One of the realism channels.

**Glow (emission)** — Light a surface gives off by itself, as a colour: screens, lamps, lava. One of the realism channels.

<a id="bloom"></a>**Bloom** — The soft halo round very bright things, as if their light spilled over in the eye or the camera. Game engines add it to the finished picture (Godot calls the setting *Glow*). The Realistic and Godot paint previews show it round painted glow. See [Realism channels](painting-textures.md#realism-channels).

**Height (bump)** — How high a surface stands, painted in grey (50% level, lighter raised, darker sunk) for detail too small to model. One of the realism channels.

**Normal map** — A texture that tells the engine which way the surface faces at each spot, so flat polygons light as if bumpy. Its colours are directions: red across, green up (or down, for Unreal Engine), blue out. The app makes it from your painted height.

**Realism channels (PBR)** — Roughness, metal and glow, painted beside the colour so a game engine can light a material realistically ("physically based rendering"). See [Realism channels](painting-textures.md#realism-channels).

**Paint preset** — A small file keeping a look (a layer, a group, or a whole material's colour and layers) or your brushes, to use in other projects or share. It keeps the recipe (colours, blend modes, masks, gradients) and not the painted pixels, which belong to one model. See [Painting textures](painting-textures.md#presets).

**Starting layout** — A ready-made set of layers for a material with none yet: Hand-painted or Realistic. See [Painting textures](painting-textures.md#starting-layouts).

**Brush tip** — The shape each dab of a brush paints: round, square, chalk, bristle, dry brush, spatter, or a greyscale picture such as a leaf. A stroke is many dabs in a row, so the tip gives the stroke its texture. See [Painting textures](painting-textures.md#choosing-a-brush).

<a id="cast-from-the-view"></a>**Cast from the view** — Laid on a model as a slide projector throws a picture on a wall: from where you look, over whatever stands there. Seen from the same place it looks as drawn; on a slanting surface it is stretched. The painter's [clean shapes](painting-textures.md#clean-shapes) are cast this way.

<a id="tiling-texture"></a>**Tiling texture** — A square texture whose opposite sides match, so it can be laid over and over on a floor or a wall without a line showing where it repeats. See [Painting a texture that tiles](painting-textures.md#painting-a-texture-that-tiles).

<a id="stencil"></a>**Stencil** — A picture laid over the view that a brush paints through, like card with holes cut in it: its light parts let the paint through, its dark parts stop it. See [Stencils](painting-textures.md#stencils).

<a id="decal"></a>**Decal** — A picture laid on a model like a sticker: a label, a crest, a sign. Here it is a layer you can still move, turn and size, and it bends round the surface. See [Decals](painting-textures.md#decals-stickers-you-can-still-move).

<a id="flat-brush"></a>**Flat brush** — A brush wide one way and thin the other, like a house painter's. It leaves the broad, plain strokes many hand-painted textures are made of. See [Flat brushes](painting-textures.md#flat-brushes-and-turning-the-brush).

<a id="growing-brush"></a>**Growing brush** — A brush whose picture is held by its foot (a leaf's stalk) on your stroke and points outward from it, as leaves do from a branch. See [Leaves that grow](painting-textures.md#leaves-that-grow-from-the-stroke).

<a id="dab"></a>**Dab** — One mark of a brush. A stroke is a row of them, close enough together to look like a line, or apart to look like leaves or rivets. **Spacing** sets how far apart.

**Projection painting** — Painting a picture onto a model as if it were projected from the view: the picture lies over the screen, and the brush puts its colours on the surface beneath. See [Painting textures](painting-textures.md#projection-and-clone).

**Paint that follows the model** — Paint belongs to the polygons it was painted on: when modelling or UV work moves polygons on the texture, the paint moves with them. See [Painting textures](painting-textures.md#paint-follows-the-model).

**Baked map (bake)** — A picture worked out from the shape, laid on it through its UVs like paint: where light can't reach (**occlusion**, or ambient occlusion), where edges stick out or go in (**curvature**), how thick the shape is, which way it faces. Painters use them as guides for light, shade, dirt and wear. See [Painting textures](painting-textures.md#bakes).

**Mirror painting** — Painting one side of a symmetrical model and having the brush paint the other side at the same time, reflected across one of the object's axes. See [Painting textures](painting-textures.md#mirror-painting).

<a id="pen-pressure"></a>**Pen pressure** — How hard a tablet pen presses, from a light touch to a firm press. The brush can grow or lay on more paint as you press harder, the way a real brush does. See [Painting textures](painting-textures.md#painting-with-a-pen).

<a id="smoothing-lazy-mouse"></a>**Smoothing (lazy mouse)** — The brush trailing the pointer on a short string, so it only moves when pulled: shaky hands and sharp jitters are left out of the stroke. See [Painting textures](painting-textures.md#painting-with-a-pen).

**Value (lightness)** — How light or dark a colour looks, regardless of its hue. Painters check values because a picture reads by its lights and darks first: two very different hues of the same value blur together from a distance. The colour picker shows a colour's lightness. See [Painting textures](painting-textures.md#choosing-colours).

**Tone mapping** — How a game engine turns the light in a scene, which can be far brighter than a screen can show, into colours a screen can show. A *Filmic* tone mapping rolls bright light off gently, as film does, instead of clipping it to white, and slightly softens colours. See [Painting textures](painting-textures.md#previewing-your-painting).

<a id="pixel-art"></a>**Pixel art** — Pictures drawn as a few big, square pixels in a handful of colours, as in retro games. In 3D, pixel-art textures are small (16 to 256 pixels across) and the game is told to show each texel as a sharp square ([nearest filtering](#nearest-filtering)) rather than blend it with its neighbours. The **Pixelate** box makes any material pixel art. See [Material graphs](material-graphs.md#pixel-art-materials).

<a id="nearest-filtering"></a>**Nearest filtering** — How a game reads a texture between its texels: **nearest** (also *point* or *no filter*) takes the closest texel, so pixels stay sharp squares; the usual **linear** filtering blends the four closest, which looks smooth but turns pixel art soft. Most engines can still blend the smaller copies far away ([mipmaps](#mipmaps)) so a distant pixel-art wall doesn't shimmer. See [Export and import](export-and-import.md#settings).

<a id="mipmaps"></a>**Mipmaps** — Smaller copies of a texture, each half the size of the one before, made ahead of time. A game reads a far-away surface from a small copy, so it looks smooth instead of sparkling, but its fine detail is lost. See [Painting textures](painting-textures.md#seeing-it-as-the-player-will).

**Inverted hull** — The usual way games draw cartoon outlines: a slightly bigger copy of the shape, turned inside out, in the outline's colour. The game leaves out the copy's side facing the camera, so only its rim round the object shows. See [Outlines](outlines.md).

**Vertex colour** — A colour kept on the shape itself, on each corner of each polygon, and blended across the polygon. It needs no UVs or texture; games use it for cheap colouring, tints and masks. See [Painting textures](painting-textures.md#vertex-colours).

<a id="palette"></a>**Palette** — A named set of colours kept with the project, for using the same colours across a model or a set of models. Palettes can be shared with other paint programs as GIMP palette files. Material graphs use them through the **Palette map** box, so materials keep to the game's colours and follow when a palette changes. See [Painting textures](painting-textures.md#choosing-colours) and [Material boxes](material-boxes.md#colour).

**Mask** — A grey picture attached to a layer that decides where the layer shows: white shows it, black hides it, grey partly. Painting the mask instead of erasing the layer keeps the layer intact, so you can change your mind. See [Painting textures](painting-textures.md#masks).

**Clipping (clip to the layer below)** — A clipped layer shows only where the layer under it is painted, like paint that can't leave the shape below. Handy for shading or patterning one part without going over its edges. See [Painting textures](painting-textures.md#paint-layers).

<a id="lock-see-through-part"></a>**See-through part (locked)** — How much paint lies at each place of a layer: all, some (a soft edge) or none. With it locked, strokes change the paint's colour and nothing else, so nothing lands beside the painting and soft edges stay soft. Other paint programs call it locking transparency, or alpha lock. See [Painting textures](painting-textures.md#paint-layers).

**Overlapping pieces** — UV pieces lying over each other in one texture, so they share pixels: paint and bakes on one show on the other. The UV Editor tints them red. See [Seeing and checking UVs](seeing-and-checking.md).

**Version** (of the unwrap) — How the UV layout and the painting on it were at one moment, kept in the project by itself before each big change of the unwrap, or by hand. You can look at one beside the unwrap now, and go back to it. See [Unwrap History](unwrap-history.md).

**Mirrored piece** — A UV piece lying flipped in the texture, so anything painted on it reads backwards on the model. The UV Editor tints it purple. See [Seeing and checking UVs](seeing-and-checking.md).

**Locked piece** — A UV piece no automatic tool changes (Unwrap, Pack, mending and the rest); you can still move it by hand. See [Locking pieces and piece settings](locked-pieces.md).

**Pin (UV pin)** — A UV nailed to its spot on the texture: unwrapping lays the rest of its piece out around it, and relaxing leaves it where it is. See [Pinning UVs](pins.md).

**UV piece (island, shell)** — A connected piece of the flattened surface. Other programs call it an *island* or a *shell*; this app says *piece*. Polygons are in the same piece when they share an edge whose UVs match on both sides.

**Corner (of a polygon)** — A point as one polygon uses it. UVs belong to corners, not points: a point on a seam has one UV in each piece it touches. Every shape in this app comes with UVs ([Primitives: ready-made UVs](primitives.md#ready-made-uvs)).

**Unwrapping** — Flattening the mesh along its seams into pieces ([Unwrap](unwrapping.md)). A piece can be laid flat in one go only if it is shaped like a **disk**: one piece, with one border all round (a cube's side, a sheet). A tube (two borders) or a ball (none) needs a cut first. A curved piece can't lie flat perfectly: an unwrap keeps either the shapes of its parts (squares stay square) or their sizes (pixels stay the same size), or a balance of the two (see **Unwrap method** in [Unwrap](unwrapping.md#settings)).

**Stretching (distortion)** — When a piece's shape on the UV map doesn't match its real shape, textures look squashed or stretched. A checker texture makes it easy to spot ([Checker and Stretch views](checker-and-stretch.md)).

**Packing** — Arranging all pieces to fill the UV square as efficiently as possible, with a gap (**padding**) between them so textures don't bleed into each other ([Packing](packing.md)).

<a id="texel-density"></a>**Texel density** — How many texture pixels cover a given real-world size, e.g. 512 pixels per metre. Keeping it consistent across an asset (and across a game) makes everything look equally sharp. See [Texture size and texel density](texture-and-density.md).

<a id="trim-sheet"></a>**Trim sheet** — A texture made of horizontal rows that repeat left to right (bolts, panel edges, seals). Long thin parts of many models are laid along its rows instead of getting texture of their own, so props share one texture and stay sharp. The Material mode's **Trim sheet** box makes one from materials. See [Trim sheets](trim-sheets.md) and [Making a trim sheet](material-boxes.md#making-a-trim-sheet).

**Mipmaps** — Smaller copies of a texture (half, a quarter, an eighth… the size) that a game shows when a surface is far away, so it doesn't shimmer. In a smaller copy each pixel covers several of the original's, so pieces that lie close together on the UV map blur into each other there. That's why packing leaves a gap of several pixels ([Check for baking](bake-check.md)).

## Material graphs

**Material graph** — A way to make a material from **boxes joined by wires**, each box doing one small job: one makes a pattern (noise, tiles), the next shapes it, another colours it, and the last makes the whole material. Changing a box early on changes everything after it, so a material can be tweaked with sliders instead of painted again. Programs such as Substance Designer and Material Maker work this way; this app's are built in the **Material** mode. See [Material graphs](material-graphs.md).

**Box (node)** — One step in a material graph, with a live picture of what it makes. Its **inputs** are the dots on its left, its **outputs** the dots on its right. Other programs call them nodes.

**Wire** — Joins one box's output to another's input, carrying a picture along: a **shape** (black and white, inside or outside), a **height** (greys, light is high), a **colour** picture, or a **whole material** (all its maps together). The app colours wires by what they carry.

<a id="seamless-tiling"></a>**Seamless (tiling) texture** — A texture whose left edge matches its right and top matches its bottom, so copies laid side by side show no joins. Ground, walls and floors use them to cover big areas with one small texture. Everything a material graph makes tiles.

<a id="starter-graph"></a>**Starter graph** — A ready-made material graph (bricks, stone tiles, wood…) to open as a copy and change, instead of starting from an empty canvas. Each is laid out step by step in comment frames with notes explaining each step. Other programs call them templates or presets. See [Material graphs](material-graphs.md#starter-graphs).

<a id="own-box"></a>**Own box (group node)** — Several boxes of a material graph made into one box of your own, with its own name, plugs and sliders: a whole step (say, "stones from tiles") as one box you can use again. Boxes placed from the same own box are **linked**: change the boxes inside one and all of them change, as [instances](#instances) of an object do. Other programs call it a group node, a sub-graph or a function. See [Material graphs](material-graphs.md#your-own-boxes).

<a id="tag"></a>**Tag** — A short word or two you give a graph or own box ("stone", "wall", "hand painted") to find it again in the [Library](material-graphs.md#the-library): searching looks at tags as well as names, and clicking a tag shows only what has it. A tag only helps finding; it changes nothing about the material.

<a id="pack"></a>**Pack** — Several material graphs and own boxes saved together in one `.matpack` file, each with the own boxes it uses, to share a set of materials or move it to another computer in one go. **Bring in…** in the [Library](material-graphs.md#the-library) adds a pack to your library.

<a id="painted-box"></a>**Painted box** — A box in a material graph that you paint on by hand, with the same brushes as the texture painter, instead of making its picture from settings. Its paint is kept with the box, at its own resolution, and wraps round the texture's edges so the material still tiles. Good for detail placed exactly where you want it: one crack, a patch of moss. See [Material graphs: painting inside a graph](material-graphs.md#painting-inside-a-graph).

**Comment frame** — A coloured box with a title drawn round boxes in a graph, to group them and say what that part does. Moving its title moves everything inside.

<a id="baked-in-light"></a>**Baked-in light** — The light and shadow a photo was taken in, which stays in its pixels: one side lighter than the other, patches of shade under a tree, deep shadows between stones. In a material it fights the game's own lights, and when the texture repeats it shows as stripes and blotches. The **Even out light** box takes it out. See [Material graphs: from a photo to a material](material-graphs.md#from-a-photo-to-a-material).

<a id="real-world-size"></a>**Real-world size** — How many centimetres one repeat of a graph's texture covers on the finished model, set on the graph's **Material out** box. Boxes give sizes (a bevel's width, how far Warp pushes) in centimetres, and the real-world size turns them into pixels, so a 2 cm bevel stays 2 cm whatever size the texture is made at. See [Material boxes](material-boxes.md#sizes-in-centimetres).

<a id="tiling"></a>**Tiling** — How many times more often a graph's material repeats on one model than its [real-world size](#real-world-size) says: ×2 makes everything in it half the size, ×½ twice the size. It is set on the material (Attributes → Materials) or on a graph fill layer, not in the graph, so one graph can be used at different sizes on different shapes. Parts of the graph that follow the model (the From the model boxes) stay where they are on it. See [Material graphs](material-graphs.md#changing-a-materials-size).

<a id="smart-material"></a>**Smart material** — A material that follows the model it is put on instead of being the same everywhere: dirt in the creases, wear on the edges, moss on what faces up. Substance Painter made the name common. In this app, a [material graph](material-graphs.md) using the **From the model** boxes or the [weathering](#weathering) boxes is one: used as a [graph fill](painting-textures.md#graph-fills), it reads maps baked from the model (its curvature, occlusion and the like). See [Material boxes](material-boxes.md#from-the-model-following-the-model-you-paint).

<a id="weathering"></a>**Weathering** — Ageing a material the way time and the weather do: dirt in crevices, rust, paint worn off edges, dust on top, streaks where rain runs. Because it depends on the shape of the thing, good weathering follows the model (a [smart material](#smart-material)). In this app, the **Weathering** boxes of a [material graph](material-graphs.md) do it, each in one step. See [Material boxes](material-boxes.md#weathering-ageing-a-material).

<a id="seam-blend-layer"></a>**Seam blend layer** — A paint layer that makes the texture meet smoothly across the [seams](#uvs-and-texturing) you mark with **Blend seams** (`9` in Paint mode, clicking on the model or in the UV Editor): on each side, the pixels near the seam are blended towards the other side's, so the join disappears. It also blends the edges where its material meets another, each material blending its own side. It is made from the layers under it and remakes itself when they change. See [Painting textures](painting-textures.md#blending-seams).

<a id="graph-fill"></a>**Graph fill** — A paint layer made by a material graph on the model being painted, kept up to date when the graph or the model changes. See [Painting textures](painting-textures.md#graph-fills).

<a id="baked-material"></a>**Baking a material** — Working a material graph out once, at a chosen size, and keeping the result as ordinary pictures (textures). Games can't run this app's graphs, but every engine reads pictures, so on export a graph is always baked: a shape given a graph's material goes out with its textures, and **Export textures…** writes a graph's material as a seamless **texture set** (its colour, packed realism maps, normal map and height, the files one material needs). Anything that moves over time is baked as it is at that moment. See [Material graphs](material-graphs.md#exporting-the-textures-on-their-own).

<a id="seam-check"></a>**Seam check** — Looking at a texture repeated three by three, with the joins between the copies marked, to see whether they show as lines. The app also measures it: a join that jumps much more than the picture changes anywhere else shows. See [Material graphs](material-graphs.md#the-seam-check).

<a id="health-check"></a>**Health check** — The Material mode's list of what may make a material look poor in a game, though it works: colours too dark or bright to light well, detail that blurs away at a distance, a patch that gives the repeat away, joins, pixel art and trim sheets that don't line up. Each comes with buttons that make the fix. See [Material graphs](material-graphs.md#the-health-check).

<a id="texture-budget"></a>**Texture budget** — What a model's or material's textures take on the graphics card in the game: each map's pixels at four bytes each, and a third more for its [mipmaps](#mipmaps). A game has only so much, so textures are kept at the size their [texel density](#texel-density) needs. The Export window and the Material mode's preview both show it. See [Material graphs](material-graphs.md#the-texture-budget).

<a id="gradient-map"></a>**Gradient map** — Colouring greys along a **gradient** (a strip of colours blending into each other): black takes the colour at one end, white the colour at the other, and the greys between take the colours between. It makes colour follow shape: dark colours fill the cracks, light ones the tops. See [Material boxes](material-boxes.md#colour).

<a id="scatter"></a>**Scatter** — Placing many copies of one small thing (a pebble, a grass tuft, a scale) across a texture, each a little different in size, turn, height and colour, so the result looks natural rather than stamped. The copies' places come from a **seed**, a number that always gives the same places, so the texture is the same every time it is worked out. Other programs call it splatter or scattering. See [Material boxes](material-boxes.md#detail-small-things-on-top).

<a id="stamp"></a>**Stamp** — A small picture of your own (a rivet, a leaf, a rune) copied many times across a texture by the **Stamps** box, each copy a little different in size, turn and colour. A stamp saved as a PNG with a see-through background keeps its outline, so only the picture itself is stamped, not the square around it. See [Material boxes: Stamps](material-boxes.md#stamps-your-own-pictures-as-copies).

<a id="slope-blur"></a>**Slope blur** — Smearing a picture along the slopes of a height, rather than evenly in every direction as an ordinary blur does: things slide downhill, as rain wears stone or paint runs. See [Material boxes](material-boxes.md#shape-changing-a-shape-or-height).

<a id="painted-in-light"></a>**Painted-in light** — Light and shade drawn into a texture's colour (lighter, warmer tops; darker, cooler sides) instead of left to the game's lights. Hand-painted and stylised games use it so materials read well under flat lighting. The painter's Light and shade layer and the Directional light box both do it, the same way. See [Material boxes](material-boxes.md#colour).

<a id="toon-shading"></a>**Toon shading (cel look)** — Light and shade drawn as a few flat tones with clear lines between them, instead of a smooth fade, as cartoons and cel-shaded games draw them (cel is short for celluloid, the clear sheets cartoons were once painted on). Each tone is a **band**: two bands give light and shade, three add a middle tone. Games can do it with a shader at run time; a material can also have it painted in, so it shows even under flat lighting. The **Toon bands** box does that, and **Painted highlight** adds the crisp stroke of light painters put along the edges facing the light. See [Material boxes: a cel or hand-painted look](material-boxes.md#a-cel-or-hand-painted-look).

<a id="posterise"></a>**Posterise** — Cutting a picture's smooth range of colours into a few flat steps, as a poster printed with only a few inks looks. Cutting red, green and blue each gives the poster look, with colours shifting a little; cutting only how light each colour is keeps its colour and gives flat tones of it. The **Colour steps** box does both. See [Material boxes: a cel or hand-painted look](material-boxes.md#a-cel-or-hand-painted-look).

<a id="vector"></a>**Vector shape** — A shape kept as points joined by straight or curved lines, rather than as pixels. It can be drawn at any size and stays sharp, because the edge is worked out again for each size instead of being stretched. Illustrator, Inkscape and Figma draw this way; the [shape canvas](shape-canvas.md) does too, and turns the shape into pixels only when the texture is made.

<a id="mirror-line"></a>**Mirror line** — A line on a drawing that everything drawn is mirrored across, so you draw one half of a symmetrical shape (a leaf, a shield) and the other half comes out the same, turned over. Modelling's [symmetry](symmetry.md) does the same in 3D. See [The shape canvas](shape-canvas.md#the-mirror-line).

<a id="linked-copy"></a>**Linked copy** — A copy that shares its shape with the piece it was copied from: change the points of one and every linked copy changes, while each keeps its own place, size, turn, colour and height. It is how [instances](#instances) work for objects, on the shape canvas: draw a leaf once, build a twig from linked copies, and reshaping the leaf reshapes the whole twig. A plain copy has a shape of its own instead. See [The shape canvas](shape-canvas.md#copies-and-linked-copies).

<a id="assembly"></a>**Assembly** — A shape built from many pieces on one shape canvas, each with its own place, colour and height: a twig of leaves, a flower of petals, a badge of parts. See [The shape canvas](shape-canvas.md#assemblies-many-pieces).

<a id="edge-randomiser"></a>**Edge randomiser** — An edge setting on a drawn shape that roughens its outline into teeth, saw teeth, waves or a torn edge, picked by a seed so it is the same every time. You draw the smooth outline; the teeth are worked out from it, so reshaping the shape keeps them. Linked copies share it. See [The shape canvas](shape-canvas.md#edges-jagged-serrated-wavy-torn).

<a id="seed"></a>**Seed** — A number that picks one of the many ways something "random" can come out (where scattered copies land, which teeth an edge gets, how a copy varies). The same seed always gives the same result, so a texture is the same every time it is made; another seed gives a fresh take. The ↻ buttons roll a new seed; in a material graph, the dice roll every seed at once ([Variations and the dice](material-graphs.md#variations-and-the-dice)).

<a id="vein"></a>**Vein** — A line drawn on the shape canvas that shows in the texture as a groove or ridge in the height and a darker or lighter line in the colour, as a leaf's veins do. See [The shape canvas](shape-canvas.md#veins).

<a id="cut-out"></a>**Cut-out** — A shape that takes away from the shapes under it instead of adding to them: a bite out of a leaf, a hole in a plate. Other programs call it subtracting or a boolean difference. See [The shape canvas](shape-canvas.md#cut-outs).

<a id="alpha-card"></a>**Alpha card** — A flat square in a game showing a picture that is see-through around its subject: a leaf, a tuft of grass, a fence, a chain. Games build trees and bushes from many of them, because modelling every leaf would be far too many polygons. The see-through parts come from the texture's [opacity](#opacity). See [The shape canvas](shape-canvas.md#foliage-a-leaf-sheet-for-alpha-cards).

<a id="opacity"></a>**Opacity (alpha)** — How solid each spot of a texture is: white (1) solid, black (0) see-through. Pictures keep it as their **alpha** channel. Games usually cut at a half (**alpha scissor** or alpha clipping): solid or gone, with sharp edges that cast shadows, which is the usual choice for leaves. Made by the **Opacity** box in a material graph.

<a id="translucency"></a>**Translucency** — How much light passes through a thin surface from behind, as through a leaf held up to the sun, so foliage glows where the sun is behind it. Thick parts (veins, stems) let less through. Godot calls its use **backlight**; Unity's HDRP wants it the other way round, as a **thickness** map.

<a id="leaf-sheet"></a>**Leaf sheet (atlas)** — One texture holding many separate pictures (leaves, twigs), each with space around it, so many alpha cards share one material and one texture: cheaper for a game than a texture per leaf. Each card's UVs pick its picture. The Shape box's **Layout → Leaf sheet** lays one out for you.

<a id="animated-material"></a>**Animated material** — A material that moves over time: lava creeping, water flowing, embers glowing. In a material graph, the **Moving** boxes (Time, Scroll, Pulse, Flow) make it move; the Material mode's preview plays it. A texture is a still picture, so exports bake one **moment** of it; moving it in a game takes a [shader](#shader). See [Animated materials](material-graphs.md#animated-materials).

<a id="bypass"></a>**Bypass** — Switching a box in a node graph off for a moment, without removing it: what goes in passes straight through to what comes after, so you can compare the result with and without it. Its settings stay as they were. Many node editors and audio programs have it. See [Bypassing a box](material-graphs.md#bypassing-a-box).

<a id="minimap"></a>**Minimap** — A small map of a whole graph (or level, or document) in a corner of the screen, with a rectangle for the part you are looking at; click or drag on it to go somewhere else. Common in node editors and code editors. See [The minimap](material-graphs.md#the-minimap).

<a id="reroute-dot"></a>**Reroute dot** — A point a wire in a node graph bends through, to lead a long wire round boxes instead of across them. Other programs call it a reroute node or an elbow. See [Reroute dots](material-graphs.md#reroute-dots).

<a id="variation"></a>**Variation** (of a material graph) — A named look of one graph (Clean, Mossy, Ruined): the settings it shows in the painter, its seeds and the moment it bakes, kept under a name to come back to. Paint layers and materials using the graph can each pick one, so one graph gives several looks. Other programs call these presets or snapshots. See [Variations and the dice](material-graphs.md#variations-and-the-dice).

<a id="shader"></a>**Shader** — A small program a game engine runs on the graphics card to draw a surface: it reads the textures and can change what they show as the game runs (scrolling water, a glow that pulses). The app never runs engine shaders itself; translators that write Godot, Unity and Unreal shaders from a graph come later.

<a id="flow-map"></a>**Flow map** — A colour picture saying which way each part of a texture flows: red for right (more red, more to the right; half red stands still across), green for up. Painted or made in a graph, it steers the **Flow** box so water bends round rocks.

**Warp** — Pushing a picture's pixels about by small amounts, so straight lines wobble. It makes neat, machine-made patterns look hand-made or worn. See [Material boxes](material-boxes.md#shape-changing-a-shape-or-height).

**Hue, saturation and lightness** — Three ways to describe a colour: its **hue** is where it sits round the colour wheel (red, yellow, green, blue…), its **saturation** how colourful it is (none is grey), and its **lightness** how close it is to white or black.

## The game-asset pipeline

**ORM map** — One image holding three grey maps in its colour channels: ambient **O**cclusion in red, **R**oughness in green, **M**etal in blue. glTF, Godot and Unreal Engine read roughness and metal this way, so one file does the work of three.

**Mask map** — Unity's (HDRP) way of packing a material's maps into one image: metal in red, occlusion in green, a detail mask in blue and smoothness (the opposite of roughness) in alpha.

**Baking** — Transferring detail into textures, e.g. from a high-poly model into a normal map for a low-poly one. Substance Painter does this; clean UVs and correct hard edges are what make bakes come out right.

**Cage** — When baking from a high-detail model, an invisible copy of the low one pushed a little way out. The baker looks from the cage back in through the low model for the high one's surface: far enough out to reach every bump, not so far it finds the wrong part. See [Baking maps](baking-maps.md).

**ORM texture** — One picture holding three: ambient **O**cclusion in red, **R**oughness in green and **M**etal in blue. Godot (and Unreal) read them together, which saves two textures. See [Baking maps](baking-maps.md).

**Bake check** — A list of what in a model and its UVs would spoil a bake (polygons facing the wrong way, points on the same spot, bent n-gons, hard edges that aren't UV seams, overlapping UVs and so on), with fixes. See [Check for baking](bake-check.md).

**Normal map** — A texture that fakes surface detail by bending the normals, making a low-poly model look more detailed.

**Tangent space** — The coordinate system normal maps are stored in. The standard one is MikkTSpace, which Substance Painter and Godot both use; when the bake and the engine agree on it, normal maps look the same in both.

**Triangulation** — Splitting polygons into triangles. It needs to happen the same way every time, so the model you bake in Substance Painter matches the one in Godot exactly. The app cuts each polygon along lines that stay inside it: flat round polygons from one corner like a fan, polygons with dents round the dent, and [bent polygons](#mesh-basics) along their fold. The same polygon always gets the same cut, and the viewport draws with it too: **Display → Show triangles** shows it as faint lines, and the **Triangulate** modifier can fix it in the shape. See [Triangles](triangulate.md).

**glTF** — An open 3D file format ("the JPEG of 3D") that both Godot and Substance Painter read.

**Export preset** — A ready-made set of export settings for one program: the kind of file, its units, which way is up, and whether polygons are cut into triangles. Picking the program under **Made for** sets them all at once, so the model arrives the way that program expects. The app remembers the one you last exported with. See [Presets](export-and-import.md#presets).

**OBJ** — An old, plain-text 3D file format that almost every 3D program reads: points, polygons, normals and UVs, but no pivots or animation. See [Export and import](export-and-import.md).

<a id="stl"></a>**STL** — The file format of 3D printing: nothing but triangles, each with its corners and the way it faces. It has no colours, materials, UVs or names, and no units: every [slicer](#slicer) reads its numbers as millimetres. The app writes the compact *binary* kind. See [3D printing](export-and-import.md#3d-printing).

<a id="slicer"></a>**Slicer** — The program that turns a model into instructions for a 3D printer, by cutting it into thin layers and working out the printer's path for each: PrusaSlicer, Cura and Bambu Studio are common ones. It needs a [closed solid](#mesh-basics), so it can tell the inside (filled) from the outside (air). See [3D printing](export-and-import.md#3d-printing).

<a id="merge-into-one-solid"></a>**Merging into one solid** — Joining shapes that overlap into one closed surface with a [Union boolean](booleans.md), so the walls inside where they overlap are gone. Slicers handle one solid more reliably than parts pushed into each other. The STL export can do it on the way out, without changing your scene. See [3D printing](export-and-import.md#3d-printing).

**Export and import** — Writing your models into a file another program reads (export), and reading one in (import). The project file keeps everything the app needs to keep working; an export holds just the finished shapes. See [Export and import](export-and-import.md).

**Material** — What a surface is made of: painted metal, rubber, glass. In this app for now a material is a name and a colour; textures and the rest come with texturing. See [Materials](materials.md).

**Material slot / texture set** — Groups of polygons that get their own material. Each one becomes a separate texture set in Substance Painter, and a separate surface (with its own material) in Godot. In this app each polygon holds the number of its material in its object's list. See [Materials](materials.md).

**LOD (level of detail)** — Simpler versions of a model that the engine swaps in when it's far away, where the detail can't be seen, so far-off things cost little to draw. Each level has fewer [triangles](#mesh-basics) and is shown from a greater distance. Godot makes its own when it imports a model; the app can make them too, each level either the model with some [modifiers](modifiers.md) switched off or simplified, reduced automatically, or modelled **by hand** (a level's own shape, which no longer follows the model). See [Levels of detail](levels-of-detail.md).

**Triangle budget** — How many [triangles](#mesh-basics) a model may have, set by the game's art plan: a hero prop a few thousand, a far-off rock a few hundred. Each [level of detail](levels-of-detail.md) can have its own; the Levels panel shows the count against it, in amber when over.

**Collision mesh** — A simple, invisible shape the physics engine uses instead of the detailed visual model. In this app, each object's **Collision** setting tells Godot which to make, and the selected objects' are outlined in yellow. See [Collision shapes](collision-shapes.md) and [Kit export and collision](kit-export.md).

**Physics engine** — The part of a game engine that moves things and stops them passing through each other, using their collision shapes. Godot has one built in.

**Convex** — Without dents: a straight line between any two points of the shape stays inside it. A box, a ball and a cylinder are convex; an arch, a chair and a ring aren't. Physics engines collide convex shapes much faster than others.

**Convex hull** — The tightest convex shape round a set of points, as if they were wrapped in cling film: every dent filled in. *Wrapped (convex)* collision is the shape's convex hull; *Wrapped in parts* splits the shape into a few parts first (a *convex decomposition*) and wraps each. See [Collision shapes](collision-shapes.md).

**Modular kit** — A set of pieces (walls, floors, doors) built to fit together and placed again and again to make a level. Each piece is exported as its own file with its pivot where it snaps. See [Kit export and collision](kit-export.md) and [Modular kit helpers](modular-kits.md).

**Kit grid** — The step a modular kit's pieces are sized to and placed on, such as 1 m, 2 m or 4 m: a wall 4 m long fits a 4 m grid, so the next piece starts exactly where it ends. Only the outside sizes the pieces line up along need to fit; a wall's thickness can be anything. In this app each project has one, set in **Create → Modular kit**. See [Modular kit helpers](modular-kits.md).

## Scripting

<a id="script"></a>**Script** — A small program you give the app to do something for you: read every shape and list its name and polygon count, check a model before export, bevel every hard edge, build a shape from numbers. Everything a script changes is one step you can undo. It's a text file you can write yourself or get from someone else. See [Scripting](scripts.md).

<a id="lustscript"></a>**LustScript** — The app's main scripting language (`.lsc` files): Lust, the project lead's own language, written for scripts. The app checks a LustScript file for mistakes before running any of it, so a misspelt call or a number given where text belongs is found with its line before anything happens. See [Scripting](scripts.md).

<a id="lua"></a>**Lua** — A small, widely known scripting language (`.lua` files), used for scripts in many games and programs. The app runs plain Lua too, with the same calls as LustScript; Lua finds its mistakes only as it runs. See [Scripting](scripts.md).

<a id="sandbox"></a>**Sandbox** — The closed room a script runs in: it can read the scene through the app's own calls and print, but it can't reach the internet or start other programs, reaches files only in a folder you allowed it ([permission](#permission)), and it's stopped if it runs too long or uses too much memory. Scripts from strangers are safe to run because of it. See [Scripting](scripts.md#what-scripts-can-and-cant-do).

<a id="api-version"></a>**API version (scripting version)** — The number of the set of calls a script was written for, said in a line at its top (`-- api: 1`). The app runs scripts written for its version or an older one, and says when a script needs a newer app. See [Scripting](scripts.md#the-header-a-scripts-first-lines).

<a id="held"></a>**Held (while a script runs)** — While a script works on a project, the project waits for it: changes to it (edits, undo, selecting) are turned away with a note until the script ends or you stop it with Esc, so what the script did lands on the project exactly as the script saw it. Other projects' tabs stay free. See [Scripting](scripts.md#while-a-script-runs).

<a id="script-output"></a>**Output** — What a script printed, its warnings, and its mistakes with the file and line they're at, shown in the **Scripts** panel. See [Scripting](scripts.md#the-scripts-panel).

<a id="script-library"></a>**Script library** — Your own folder of scripts, the same in every project, listed on the left of the Scripts panel. New scripts go there; right-click one → **Show the folder** to find it on your computer. See [Scripting](scripts.md#your-scripts).

<a id="console"></a>**Console** — The line at the bottom of the Scripts panel where you type one line of a script and press Enter to run it at once, without making a script file: for trying a call, or a quick change. Each line is one step you can undo. See [Scripting](scripts.md#the-console-line).

<a id="script-command"></a>**Script command** — A command made by one of your scripts: in the Scripts menu, command search and (if you put it there) the command palette, with a key if you give it one. Its settings show in Attributes after it runs, and changing one runs it again in place, still one step to undo. A script that makes no commands is one command of its own. See [Scripting](scripts.md#scripts-as-commands).

<a id="script-manager"></a>**Script manager** — The window (Scripts → Script manager…) listing your library's scripts, what each does and asks for, and its commands: switch a script off or on, give its commands keys or palette places, rename, remove or reload it. See [Scripting](scripts.md#the-script-manager).

<a id="permission"></a>**Permission (for a script)** — What a script may reach outside the project, asked for in a line at its top (`-- asks: read and write the project folder`): reading the project's folder, reading and writing it, or reading and writing one folder you choose. You're asked the first time it runs, and again if a later version asks for more; the script manager shows what each was allowed and takes it back. See [Scripting](scripts.md#files-and-permissions).

<a id="project-scripts"></a>**Project's scripts (kept with the project)** — Scripts copied into a project file so they travel with it (right-click a script → Keep with this project). They show read-only under **In this project** in the Scripts panel. See [Scripting](scripts.md#keeping-scripts-with-a-project).

<a id="trust"></a>**Turning a project's scripts on (trust)** — A project's scripts don't run, even to read their commands, until you turn them on with the bar under the menus. Your computer remembers each script you turned on by what's written in it, so a changed script is off again; scripts you kept yourself are on already. See [Scripting](scripts.md#scripts-in-a-project-from-someone-else).

<a id="moment"></a>**Moment (a script running by itself)** — A time a script can run without being asked: when a project opens, as it's saved, or as an export starts. A script reacts to one with `on ProjectSaved() { … }` (Lua: `on_ProjectSaved`), and runs then only once you switch it on in the script manager, for at most 2 seconds, while the save or export waits; one reacting to an export starting can stop it with a reason. Sometimes called an event script. See [Scripting](scripts.md#scripts-that-run-by-themselves).

<a id="array"></a>**Array** — In a script, a list of things in order, such as every selected shape. LustScript counts an array's items from 0 (`shapes[0]` is the first) and `#shapes` is how many; Lua counts from 1. See the [Script reference](script-reference.md).

<a id="state"></a>**State** — In LustScript, a fixed list of choices with names, such as the app's modes (`Mode.Polygons`). A misspelt choice is a mistake found before the script runs. See the [Script reference](script-reference.md).

## Sculpting

**Sculpting** — Shaping a model with brushes as if it were clay, pushing, digging and smoothing its surface, instead of placing points one by one. Best for organic and stylised forms: creatures, roots, rocks, folds. It moves the points a shape has; it doesn't add any. See [Sculpting](sculpting.md).

<a id="sculpt-layer"></a>**Sculpt layer** — An [edit layer](edit-layers.md) holding a shape's sculpting: how far each point has moved, measured along the surface (out from it and sideways along it), so when the shape under it changes (a bigger radius, say) the sculpting rides along. Each stroke changes it as one undo step. See [Sculpting](sculpting.md#sculpt-layers-and-other-edits).

<a id="brush-strength-and-falloff"></a>**Brush strength and falloff** — A sculpting brush's strength is how much one dab changes the surface; its falloff is how that strength fades from the brush's middle to its rim: soft for rounded forms, sharp for creases. See [Sculpting](sculpting.md#settings).

<a id="plane-under-the-brush"></a>**Plane under the brush** — The average level of the surface a sculpting brush covers: a flat plane through the middle of the points under it, facing the way they face on average. Clay strips and Clay build up to a little above it (so hollows fill first), Flatten levels towards it, Scrape knocks down what's above it and Fill fills what's below. See [Sculpt brushes](sculpt-brushes.md).

<a id="grabbing-brushes"></a>**Grabbing brushes** — Sculpting brushes that take hold of the surface where you press and move it with the mouse, rather than working wherever the brush passes: Grab, Elastic grab and Snake hook. What you hold follows the mouse on a plane facing you, in every view. See [Sculpt brushes](sculpt-brushes.md).

<a id="alpha"></a>**Alpha (sculpting)** — A greyscale picture a sculpting brush stamps or drags: white works fully, black not at all, so Draw with a picture of stones raises stones. The app comes with a set made in code, and you can add your own pictures to your alpha library. (Not the same as a picture's see-through part, also called its alpha.) See [Sculpt brushes](sculpt-brushes.md#strokes-alphas-and-pens).

<a id="sculpting-stamp"></a>**Stamp (sculpting)** — One dab of a sculpting brush placed by hand: press where it goes, drag to size and turn it, let go. The way to put an alpha exactly where you want it. See [Sculpt brushes](sculpt-brushes.md#strokes-alphas-and-pens).

<a id="sculpt-mask"></a>**Mask (sculpting)** — Parts of a sculpt held still: no brush or gizmo moves them, and partly masked parts move partly. Shown darker while you sculpt. Not the same as a paint layer's mask, which hides paint. See [Symmetry and masks while sculpting](sculpt-symmetry-and-masks.md).

<a id="radial-symmetry"></a>**Radial symmetry** — Repeating every stroke a number of times round an axis, like the petals of a flower or the spokes of a wheel, instead of mirroring it across a plane. See [Symmetry and masks while sculpting](sculpt-symmetry-and-masks.md#symmetry).

<a id="voxel-remesh"></a>**Voxel remesh** — Rebuilding a shape as a brand-new, even surface by filling a grid of [voxels](#objects-and-scenes) with it and wrapping a surface round the inside ones. Pieces that overlap become one, and every polygon comes out about the voxel size. Sculptors use it to merge a block-out made of simple shapes and to even out stretched polygons. See [Remesh for sculpting](remesh-for-sculpting.md) and the [Remesh](remesh.md) modifier.

<a id="matcap"></a>**Matcap** — Short for "material capture": a way of drawing a model as if it were made of one material (clay, wax, stone) lit the same way whichever way you look, so its forms read clearly while you sculpt. The app makes its own: clay, red wax, pale stone, studio clay and warm skin. It changes only the view, never the model's materials. See [Sculpting](sculpting.md#settings).

