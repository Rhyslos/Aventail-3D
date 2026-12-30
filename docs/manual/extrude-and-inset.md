# Extrude and inset

> Extrude pushes polygons out (or in) and builds new sides behind them; Inset shrinks polygons inward and leaves a ring of new polygons around them.

These two are the bread and butter of hard-surface modelling. Almost every panel, button, vent and handle on a game prop starts with them:

- **Extrude** grows the shape: pull a polygon out of a cube and you get a block sticking out, with four new [polygons](concepts.md#mesh-basics) as its walls.
- **Inset** adds detail without changing the outline: the polygon gets smaller where it is, flat on the surface, and a ring of new polygons fills the gap. It's how you draw a frame or a border onto a surface before pushing something in or out.

**Inset, then extrude** is the classic pair. Inset a cube's top a little, then extrude it inward: you have a recessed panel with a crisp rim.

![A cube's front polygon inset, then extruded outward. The Attributes panel shows the Last edit, with its Distance and Keep together switch, and the distance is written by the mouse.](../screenshots/2026-10-13-extrude.png)

## When to use it

- **Pull something out of a shape**, like a handle, a vent box or a pipe stub: extrude its polygons outward.
- **Push something in**, like a recess, a screen or a slot: extrude inward (drag the other way).
- **Make a frame or a lip** around a polygon before extruding it: inset first.
- **Grow a flat sheet at its edge**, like extending a plane: extrude its [border edges](concepts.md#mesh-basics) in Edges mode, or the points along them in Points mode.
- **Draw a profile out from the side**: in a side or front view, select points along an open edge and extrude them, again and again, then move the new points into shape.

To move polygons without building new ones, use [Move](transforming.md) instead.

## How to use it

### Extrude polygons

1. Select a shape and press **3** for the [Polygons mode](modes.md).
2. [Select](selecting.md) the polygons to extrude.
3. Press **D** (or pick **Extrude** from the [tool menu](tool-menu.md) **E**, or **Mesh → Build**).
4. Drag **anywhere in the viewport**, the way you want the polygons to go. Drag the way they face on screen and they come out, following the mouse; drag the other way and they sink in. A polygon on the left side comes out when you drag left, the top when you drag up. A label by the mouse says how far.
   - When the polygons face you straight on, there is no "way" on screen to follow, so drag **right** to bring them out and left to push them in.
   - **Start the drag on another polygon** and that polygon becomes the selection first, so you can extrude it straight away without clicking it. Starting on a selected polygon, or on empty space, extrudes what is selected.
5. Let go. The whole drag is one undo step.

The polygons stay selected, so you can drag again straight away to extrude another step. Each drag is its own extrude. They also stay selected for **W**, **R** and **S**: after extruding, move, turn or scale the new end freely with the [gizmo](transforming.md) for any shape the settings below don't give.

### Shape it: direction, end size, steps, flat end

While Extrude is in use, the top of the Attributes panel has four rows that shape the next extrude (and the last one, under Last edit, until you select something else: see [Last edit](attributes.md)):

![The Attributes panel while Extrude is in use: Keep together, Direction (Straight out), End size 100%, Steps 1 and Flat end, above the Bend rows](../screenshots/2026-10-15-extrude-shape.png)

- **Direction:** which way the polygons go.
  - **Straight out** (the standard): every point goes the same way, along the polygons' average facing. A patch on a curved or sloped part comes straight out of the model and keeps its shape, like Blender's E or 3ds Max's Group extrude.
  - **Along normals:** each point goes along its own [facing](concepts.md#shading-and-normals) (the polygons around it), so the end follows the surface's curve at an even thickness. Good for puffing out a curved panel or thickening a surface evenly. This is how every extrude worked before; extrudes in older projects keep it, so they keep their shape.
  - **Along X**, **Along Y**, **Along Z:** straight along that axis of the object, out the way the polygons face. Pull a sloped patch out level, or a side of a cylinder out square to the ground.
- **End size:** how big the new end is compared with the start. 100% is the same; less tapers it in (0% meets in a point, like a pyramid); more flares it out. Handy for table legs, nozzles and bevelled steps in one go.
- **Steps:** how many rows the new walls have, evenly along them. More rows give loops to bend or shape later. **Ctrl + mouse wheel** changes it while Extrude is in use.
- **Flat end:** lays the new end flat, square to the way it went: a patch from a curved side ends in a flat face.

These rows shape **polygons**. A strip grown from edges or points (see [Extrude border edges](#extrude-border-edges)) always grows flat, the way its polygon lies, so while the next drag would grow a strip they are **greyed out**, and the hint under them says why. Select edges or points all the way round a polygon, or press **3** for the Polygons mode, and they come back.

With **Keep together** off, each polygon is shaped on its own: each goes its own way out (or along the chosen axis), with its own end size. The four rows are greyed out while a **bend** is set, because a bent extrude goes out its own way. They stay in their place (under Last edit too), so the bend's rows below them never move while you change the Angle; set the Angle back to 0 and the extrude goes straight again with these settings.

### Inset polygons

1. In the Polygons mode, select the polygons.
2. Press **I** (or pick **Inset** from the tool menu or **Mesh → Build**).
3. Drag anywhere in the viewport **towards the middle of the polygons**: they shrink inward, following the pull. Pulling away from the middle again lets them grow back; it never grows them past where they started.
   - It doesn't matter which side you start on: from the left of the polygons you pull right, from above you pull down.
   - If you start the drag right on their middle, there's no way to pull towards, so drag right to shrink them.

### Extrude border edges

1. Press **2** for the Edges mode and select edges on an **open border**: edges with a polygon on one side only, like the rim of a [plane](primitives.md).
2. Press **D** and drag the way you want the edge to grow. A new strip of polygons grows outward from each edge, flat with the polygon it belongs to.
3. The selection moves to the new outer edges, so you can drag again to keep growing.

A strip has only a **Distance** and **Keep together** to change under Last edit. The shape and bend rows stay below them, greyed out, because a strip always grows flat; **Ctrl + wheel** says so too. They are the settings for your next extrude of polygons: switch to the Polygons mode (**3**, then **D**) and they can be changed there, even while the strip is still the Last edit, and the next polygon you extrude follows them.

Edges with polygons on both sides have nothing to grow from and are left alone; the status bar doesn't count them.

### Extrude from points, or from edges all the way round

Points are often easier to pick than edges, especially in a side or front view, where edges seen end-on are hard to click. So Extrude works on points too:

1. Press **1** for the Points mode and select two or more points next to each other along an **open border** (the rim of a plane, or the edge of a hole). A box drag in a side view is quick.
2. Press **D** and drag. Every open edge with both of its points selected grows a new polygon, exactly as in the Edges mode.
3. The new outer points are selected, so you can drag again to keep going, or press **W** to move them into shape.

**All the way round a polygon:** if the points (or, in the Edges mode, the edges) go all the way round a polygon, that polygon is pushed out instead, exactly as in the Polygons mode. Select the rim of a cylinder's closed cap, press D and drag up: the cap rises with a new wall round it, and its new rim is selected for the next drag.

A point on its own, or points with no open edge or whole polygon between them, have nothing to grow: the status bar says so. (A loose point can't become a lone edge: every edge in the app belongs to a polygon.)

### Bend it: pipes that turn a corner

An extrude can turn a corner before it goes on, like a pipe's elbow. Unlike simply turning a pipe's end, the pipe **keeps its full width** all the way through the turn.

1. Select the end polygon of a pipe (a cylinder's top, say) in Polygons mode.
2. Press **D** and drag out as usual.
3. Under **Last edit** in the Attributes panel, set **Angle** (90° for a right angle). The extrude now turns first, then goes on straight for its Distance.
4. Set **Bend radius** for a smooth elbow: how far the middle of the turn is from the middle of the pipe. With **0** the turn is a sharp corner, cut at the halfway angle like a mitred pipe fitting.
5. **Direction** turns the bend round the pipe: 0° turns up (an upright pipe turns towards +X), 90° a quarter of the way round, and so on.
6. **Segments** is how many rows a smooth elbow has. **Ctrl + mouse wheel** changes it too.

![A cylinder's top extruded with a bend: Angle 90°, Bend radius 0.6 m and 8 segments, a smooth elbow the full width of the pipe.](../screenshots/2026-10-14-pipe-bend.png)

![The same with Bend radius 0: a sharp mitre joint, still the full width.](../screenshots/2026-10-14-pipe-mitre.png)

#### Spirals: going round more than once

With a **Bend radius**, the **Angle** can go past 360°, up to 3600° (ten full turns). Past one turn the pipe would run into itself, so each loop **climbs sideways just far enough to clear the loop before**, like a coiled spring or a [spiral](concepts.md#mesh-basics). You don't have to work anything out: 720° gives two loops side by side, 1080° three.

- **Rise per turn** adds extra room between the loops: how much further each full turn climbs. At **0** the loops are just apart (a small gap, so they never touch); more makes an open, stretched spring. Under one turn it tilts the bend into a ramp instead, like a spiral staircase's handrail. It needs a Bend radius; without one it's greyed out.
- **Segments** counts the rows in **each full turn** once a bend goes past one turn, so a spiral stays as smooth as one loop of it. A whole spiral has at most 256 rows, so changing it stays quick: very long spirals get a little fewer per turn.
- **Under one turn nothing changes**: an elbow stays exactly as it was.
- The spiral climbs along the line the turn goes round: sideways, across the way it turns. For an upright pipe turning up towards +X (Direction 0°), the loops stand upright and climb along Y. **Direction** turns the whole spiral round the pipe.
- On an object with a live mirror ([Symmetry](symmetry.md)), the twin's spiral is its true mirror image: it winds the other way round, as a mirrored spring would.

Big angles are easiest to type: click the Angle number and type 1080, rather than dragging.

![A cylinder's top extruded with Angle 1080°, Bend radius 0.6 m, 24 segments and Rise per turn 0.05 m: three loops of a spring, each just clear of the last.](../screenshots/2026-10-14-spiral.png)

You can also set the bend before dragging (at the top of the Attributes panel, while Extrude is in use), and the next drag bends. Once that extrude is done, or you pick another tool, **Angle goes back to 0**, so the extrude after it starts straight and nothing turns by surprise. The finished extrude keeps its bend, and you can still change it under Last edit. Direction, Bend radius and Segments stay as you set them. To build a pipe, extrude its end again and again, straight or bent.

**On a stretched object** (one scaled more along one axis than another in the Model mode), a bend keeps the pipe round as you see it, all the way round the corner. See [On a stretched object](#on-a-stretched-object) below.

Each bend setting is a number field, like the ones further down the panel: drag the number, click and type one, or click the small arrows beside it (with **Shift**, ten steps at a time). The bend rows sit under a small **Bend** heading, below the extrude's **Distance**.

### Change it afterwards

Right after an extrude or inset, the **Attributes panel** shows it at the top, under **Last edit**:

- **Distance**: type an exact value, drag the number, or use the arrows. The shape follows as you change it.
- **Keep together**: switch it to change how neighbouring polygons were treated (see Settings below).
- **Direction**, **End size**, **Steps** and **Flat end**: reshape it (see above). Changing them here also sets them for the next extrude.
- **Angle**, **Direction**, **Bend radius**, **Segments** and **Rise per turn**: bend it, or coil it into a spiral (see above).

This works until you make another edit on top. After that, the extrude is fixed in place, like any other edit.

### Without a drag: by number

You can do all of this without holding the mouse, and exactly as far as you want.

1. Select what to work on and press **D** or **I**.
2. In the Attributes panel, under the tool's name, type the **Distance** and press **Enter**. The view shows the result, but nothing is done yet. (Below 0 an extrude goes inward. An inset only goes inward, from 0 up.)
3. Change the numbers until it looks right. Then press **Enter** once more, or press **Do it**. It is the same extrude or inset a drag that far makes, as one undo step.
4. **Esc** instead lets go: the shape, the undo steps and the number are as they were.

If the number is already right, **D** and **Enter** are enough. Afterwards **Do it again** adds another of the same size. So does **Enter**, unless the keyboard is in a number: there it only takes the number, and **Esc** lets go of the field first. A drag leaves its distance in the field too. [Tools by number](attributes.md#tools-by-number) tells how to reach the field with the keyboard alone.

### On a stretched object

An object can be stretched in the Model mode: scaled more along one axis than another, such as a cylinder made twice as tall with its height box ([stretched objects](concepts.md#objects-and-scenes)). Extrudes, insets and bends on it are measured **as you see it**: an inset leaves an even border all round, "Straight out" goes straight out from the surface you see, and a bend keeps a pipe round. Without this, the stretch would be added on top of the edit afterwards: a border twice as wide along the stretched side, a pipe that widens as it turns.

Each edit remembers how the object was stretched when you made it, or when you last changed it under Last edit (or with **Ctrl + wheel**). If you stretch the object differently afterwards, the edits made before stretch with it, as everything else on the object does. Change one of its settings and it is worked out again for the new stretch.

### While you drag

- Hold **Shift** for ten times finer steps.
- Press **Esc** or **right-click** to cancel: everything goes back as it was.
- Let go where you started and nothing is recorded.
- A **click** without dragging still selects, so you can pick other polygons without leaving the tool. Press **Q** to go back to selecting with the box, lasso or brush.

## Settings

| Setting | What it does |
|---|---|
| **Keep together** (Attributes panel) | **On** (the standard): polygons that touch move as **one piece**, like a slab pulled out of a wall; the edges between them stay and no walls form between them. **Off**: **each polygon on its own**, so every one becomes a separate bump (extrude) or gets its own ring (inset).<br><br>The switch shows at the top of the Attributes panel while Extrude or Inset is the tool in use, and on the last edit; changing it on the last edit also sets it for the next one. For edges, on means edges that meet at a point grow as one strip. |
| **Direction** | **Straight out** (standard), **Along normals**, **Along X**, **Along Y** or **Along Z**. See [Shape it](#shape-it-direction-end-size-steps-flat-end). |
| **End size** | 0% to 1000% (standard 100%): the new end's size compared with the start. |
| **Steps** | 1 to 64 rows along the walls (standard 1). **Ctrl + wheel** changes it while Extrude is in use (the bend's Segments instead while a bend is set; nothing, with a note, while the next drag grows a strip from edges). |
| **Flat end** | Off (standard). On: the new end lies flat, square to the way it went. |
| **Distance** (Attributes panel, Last edit) | How far the polygons were pushed or shrunk, in the object's own size. Negative extrudes push inward. With a bend, how far it goes on straight after the turn. |
| **Angle** | How far an extrude turns before going on: 0° is straight. With a Bend radius up to 3600° (past 360° it spirals); with none, up to 150°. |
| **Direction** | Which way round the pipe it turns: 0° turns up (an upright pipe turns towards +X). |
| **Bend radius** | From the middle of the turn to the middle of the pipe. 0 is a sharp mitre corner; more is a smooth elbow. Below the pipe's own radius, the inside of the turn folds over. |
| **Segments** | How many rows a smooth turn has; for a spiral, how many each full turn has. **Ctrl + wheel** changes it while Extrude is in use and a bend is set. |
| **Rise per turn** | Extra room between a spiral's loops: how much further each full turn climbs. 0 leaves the loops just apart. Under one turn, it tilts the bend into a ramp. Needs a Bend radius. |

## Shortcuts

| Action | Shortcut |
|---|---|
| Extrude | `D` |
| Inset | `I` |
| Set the distance | Left drag anywhere in the viewport: Extrude the way the polygons face, Inset towards their middle |
| Finer steps | Hold `Shift` while dragging |
| Steps (or, with a bend, its segments) | `Ctrl` + wheel (while Extrude is in use) |
| Cancel the drag | `Esc` or a right-click |
| Back to selecting | `Q` |
| Do it, by the typed Distance | `Enter` |

## Tips and common problems

- **Tip: inset, then extrude inward** makes a recessed panel. **Inset, then extrude outward** makes a raised plate with a border round it.
- **Tip:** for a pipe that keeps turning, give each new extrude its Angle under Last edit right after dragging it. Angle goes back to 0 after every extrude, so a straight piece never turns by surprise; Bend radius and Segments carry on, so each elbow matches the last.
- **Tip:** for a spring, start from a small cylinder's top: Angle in whole turns (720°, 1080°…), a Bend radius a few times the cylinder's radius, and Rise per turn for how open the coils are.
- **Problem:** an extrude, inset or bend made before this version is uneven on a stretched object: a border wider on one side, a pipe that widens as it turns. **Why:** older edits ignored the object's stretch, and a project opened from an older version keeps them as they were. **Fix:** change any of that edit's settings under Last edit (or press **Ctrl + wheel** twice, up then down), and it is worked out again as the object is seen. For an edit further down, undo back to it and make it again.
- **Tip:** with **Keep together** off, each polygon bends on its own and keeps its own size and shape.
- **Problem:** my spiral's loops cut into each other. **Why:** the Bend radius is smaller than the pipe's own radius, so the inside of each turn folds over (the same as with a single elbow). **Fix:** make the Bend radius bigger than the pipe's radius.
- **Tip:** to push several separate panels in at once, select them all with **Keep together** off; with it on, touching polygons go in as one big panel.
- **Tip:** the cube's hard edges carry over: an extruded block on a cube has crisp edges, and one on a sphere stays smooth. To change them, see [Hard and soft edges](hard-and-soft-edges.md).
- **Problem:** I switched from Extrude to Inset and the extrude's rows are gone from the Attributes panel. **Why:** while a tool is in use, the panel shows that tool's own settings, and the last edit only when the same tool made it. **Fix:** press **D** again (or **Tab** to put the tool away) and the extrude shows under Last edit again.
- **Problem:** pressing D or I does nothing but the status bar talks about modes. **Why:** Extrude works in the Polygons, Edges and Points modes, Inset only in Polygons. **Fix:** press **3** (or **2** for edges, **1** for points) and try again.
- **Problem:** the drag does nothing. **Why:** nothing of the right kind is selected; the status bar says so. **Fix:** select polygons (or border edges) first.
- **Problem:** Direction, End size, Steps and the bend rows are greyed out. **Why:** the next drag grows a flat strip from edges or points, which those don't shape. **Fix:** to shape the extrude, press **3** for the Polygons mode (then **D**), or select edges or points all the way round a polygon.
- **Problem:** extruding edges does nothing. **Why:** the edges aren't on an open border; a cube has none. **Fix:** use a plane, or extrude polygons instead.
- **Problem:** an inset crossed over itself and looks folded. **Why:** it went further than the polygon is wide. **Fix:** undo, or lower the Distance in the Attributes panel.
- **Problem:** after changing the cube's segments, the extrude went somewhere odd or the Attributes panel says an edit no longer fits. **Why:** edits find their polygons again by where they were ([Attributes: Edits](attributes.md)); a big change can leave nothing at that spot. **Fix:** go back to the earlier settings, or undo.
- **Problem:** the extrude is too fast or too slow to control. **Why:** the polygons follow the mouse, so a small drag goes a long way when zoomed out. **Fix:** zoom in, hold Shift, or type the Distance.
- **Problem:** neighbouring polygons came out as separate blocks with a gap between them, even with Keep together on. **Why:** Keep together joins polygons that share an edge. Polygons made by separate extrudes (or with Keep together off) sit side by side but each has its own copy of the points along the seam, so they aren't joined. **Fix:** select the polygons together before the first extrude. If they are apart already, weld the points along the seam together: [Weld by distance](weld-by-distance.md), or **M** with them selected ([Connect, bridge and weld](connect-bridge-weld.md)).

- **Problem:** polygons on a curved or sloped part came out fanned or sheared, not straight. **Why:** the Direction is **Along normals**, which moves each point along its own facing (and is how extrudes made before this version work). **Fix:** pick **Straight out** under Last edit, or one of the axes.
- **Problem:** Along Z pushed a side polygon up instead of out. **Why:** the axis is the way it goes, whatever the polygon faces; a side facing across Z goes the positive way. **Fix:** pick Straight out, or the axis the polygon faces along.

## Related

- [Selecting](selecting.md): picking the polygons and edges to work on.
- [Move, rotate and scale](transforming.md): moving extruded polygons further.
- [The tool menu](tool-menu.md): Extrude and Inset are in the top-right group.
- [Concepts](concepts.md): [polygons, borders and manifold shapes](concepts.md#mesh-basics), [extrude and inset](concepts.md#mesh-basics).
