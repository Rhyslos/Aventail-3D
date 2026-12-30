# How shapes are drawn

> Choose how the viewport draws your shapes: solid or only the edges, seen through; whether the edges show on solid shapes; whether ridges and creases are picked out (Cavity); and whether surfaces are shaded where they meet (Soft corners).

The same model can be easier to read in different ways. Solid shading shows its form, the way it will look in a game. Seeing the edges shows how it is built: where the polygons are, whether the loops run where you want, and where a shape is too dense or too sparse. A wireframe shows every edge at once, front and back, so you can see inside and behind a shape without orbiting round it.

## When to use it

- **Shaded** (the standard): most of the time. Calm, solid surfaces, with no lines over them, so you see the form as a game will show it.
- **Shaded with Edges ticked**: while modelling, to see the [topology](concepts.md#mesh-basics) (how the polygons are laid out) on top of the form. Handy for checking loops before a [loop cut](loop-cut.md) or a [bevel](bevel.md). The Points, Edges and Polygons modes tick it for you.
- **Wireframe**: to see edges hidden behind the shape, line up parts that sit inside each other, or check a shape's density at a glance.

## How to use it

1. Click the button in the **bottom-left corner of the viewport**, beside the X/Y/Z axes. It shows the look in use (*Shaded* to start with).
2. Pick **Shaded** or **Wireframe**.
3. Tick **Edges**, under them, to draw every edge over the solid surfaces in light grey; untick it for clean surfaces. (In Wireframe it's greyed out: the edges are all there is.)

The same choices are at the top of the viewport's **Display** menu (in a low window, turn the wheel over a menu to reach the rest of it). They apply to every view (all four, when four are showing) and are remembered next time.

### Edges tick themselves while you edit

Working on points, edges or polygons, you need to see the edges, so entering the **Points**, **Edges** or **Polygons** mode ticks **Edges** for you. Going back to the **Model** mode unticks it again, so the shape is clean once more. If you change the switch yourself while in one of those modes, or it was already on before, the app leaves it as you set it.

**Why it works this way:** most of the time edges are only clutter over a shape's form; they matter when you're picking parts of it. Letting the modes switch them saves you doing it each time, and the switch is still there when you want edges while working on whole objects.

![A spiral in the Wireframe look: only its edges, light grey, front and back at once.](../screenshots/2026-10-14-wireframe.png)

![The same spiral, Shaded with Edges ticked: solid, with every edge drawn clearly on top.](../screenshots/2026-10-14-shaded-with-wires.png)

![A selected cube. Left, Edges off: clean surfaces and a thin accent outline round it. Right, in the Edges mode: the switch ticked and every edge showing (a cube's edges are all hard, so they are marked in cyan).](../screenshots/2026-10-29-edges-switch.png)

**How the selection shows:** with Edges off, a selected object gets a thin outline in the accent colour round it on screen. Only the part you can see is outlined, so an object in front cuts the outline. With Edges on (and in Wireframe), the selected objects' edges are drawn in the accent colour as well, so the selection always shows.

In the Points, Edges and Polygons modes the object you're editing isn't outlined: its points, edges and polygons show instead.

The selection is drawn thickest and brightest, on top of everything else. Everything drawn over a model has a thin dark rim, so that it shows on light, dark and painted models alike. For the selection to stand out even more, switch on **High contrast** in **Edit → Settings… → Colours and sizes** (larger, with wider rims; see [Settings](settings.md)). Selected polygons are tinted and have a border round them. In the Points, Edges and Polygons modes, points, selected elements and hard edges are drawn over the shape as usual.

**On a high-resolution screen:** every line and point the viewport draws (edges, the outline, selected points, hard edges, seams) follows your system's display scaling, as the rest of the window does. At 200% they are twice as many pixels wide, so they look the same as on an ordinary screen.

In **Wireframe**, clicking still picks the shape you click inside, as if it were solid: you don't have to hit an edge exactly. A very dense shape seen from far away keeps a faint outline instead of fading away completely, so it never vanishes.

**The letters on the axes:** the red, blue and green lines through the middle of the scene carry a small **X**, **Y** and **Z** where they leave the view, on their plus side. So you know which is which without telling the colours apart. The [gizmo](concepts.md#objects-and-scenes) has the same letters at its ends.

## The viewport's look

**Settings → Viewport → Look**, or **Viewport look** at the bottom of the shading button's list (**Lit** on the Paint page), changes how the scene itself is drawn: the backdrop behind your shapes, the grid and the light on them. A lighter backdrop and a clearer light make shapes easier to read; a darker one is calmer on the eyes. None of it changes your model or what's exported; it's only how the app shows it.

- **Standard**: one smooth grey gradient from top to bottom with no horizon line, a clear grid, and shapes lit mostly from the camera, so the side facing you is bright.
- **Studio**: a lighter grey studio with a horizon, a stronger light from the front above, a soft shine on surfaces, and a soft shadow on the ground under each object, so you see their form and where they stand.
- **Dusk**: a cool blue-grey sky over a darker ground, a warm light from above with cool blue shade, and soft shadows.
- **Classic**: the darker, softly lit look the viewport had before looks could be chosen.
- **Custom**: set each part yourself: the backdrop's colour at the top, at the horizon and at the bottom (tick **Horizon line** for a sky and ground, untick it for one smooth gradient), the grid's colour and strength, the **light from above** (shows form), the **light from the camera** (bright fronts), **shine**, **warm light, cool shade**, and **soft shadows**. **Start from** copies Default, Studio, Dusk or Classic to begin with.

Soft shadows show on the ground in the perspective view, under objects standing on it or just above it; they fade as an object rises.

In every look but Classic, very bright places (a white material under the light and its shine) fade softly towards white instead of flattening into one white patch, so you still see the form there. Colours that aren't close to white are shown exactly as before. Classic is kept just as it always was.

## Smooth outlines

A screen is made of square pixels, so a slanting edge would show as a small staircase. To hide that, the app draws each pixel from four samples and mixes them ([anti-aliasing](concepts.md#anti-aliasing)). A graphics card does this with little effort; a computer drawing without one takes several times longer over every frame.

**Settings → Speed and memory → Smooth outlines** sets it for every view and the Material mode's preview:

- **Automatic** (standard): 4×, or Off when the computer draws without a graphics card (some virtual machines and remote desktops, or a PC whose graphics driver is missing).
- **4×**: always smooth.
- **Off**: the quickest, for a slow computer. The outlines of shapes show small steps, and the selection's outline follows them. Edges, points, the grid and the red, green and blue axes smooth themselves, so they still look clean.

It only changes how the app shows your model, never the model or what's exported.

## Checker and Stretch

Under **Display → Surface**, a list of its own in the viewport's menu, **Checker**, **Numbered checker** and **Stretch** show how your UVs lie on the shapes instead of their colours. See [Checker and Stretch views](checker-and-stretch.md). **Painted** shows each material's painted texture: see [Painting textures](painting-textures.md).

## Cavity

**Cavity** brightens ridges and darkens creases on the surfaces: a thin light line where a shape turns outward (a box's outer corner, the rim of a raised panel) and a soft shadow where it turns inward (the inside corner of a recess, a groove). It's like light catching the edges and dust settling in the cracks. It makes a shape's form easy to read at a glance, especially flat hard-surface parts in a single grey. It changes only how the shape looks, never the shape.

It's **on as standard**. Switch it with **Display → Cavity**, in the viewport's menu line, where it sits with **Show hard edges**, **Show seams**, **Show normals**, **Show collision** and **Show triangles** and **Bake seams**: the things drawn over the surfaces.

- **Show seams** marks, in orange, where the surface is cut open for its UVs, while editing points, edges or polygons; the UV mode always shows them ([The UV Editor](uv-editor.md)).
- **Show collision** outlines, in yellow, every object's collision shape, not only the selected objects' ([Collision shapes](collision-shapes.md)).
- **Show triangles** draws faint lines inside every shape's polygons where the export cuts them into triangles for a game engine ([Triangles](triangulate.md)).
- **Bake seams** shows, before you bake a normal map, where it will show on the selected objects: **red** where a seam runs along a smoothly shaded edge (the bake shows a thin line there) and **yellow** where a hard edge has no seam (the bake smears the shading across it).

  The fix for both is the same: put seams on hard edges, and make edges with seams hard, or move the seam ([Seams](seams.md), [Hard and soft edges](concepts.md#shading-and-normals)). Remembered.

![The viewport's Display menu: Shaded or Wireframe and Edges, what the surfaces show, the grid lines, then Cavity, Soft corners and the other switches for what is drawn over the shapes.](../screenshots/2026-12-24-display-menu.png)

![A cube with recessed and raised panels. Left, Cavity off. Right, on: the outer edges catch a light line and the inner corners of the recesses darken.](../screenshots/2026-10-14-cavity.png)

Cavity works in **Shaded**, with or without Edges. **Wireframe** has no surfaces to pick out. It's worked out from the picture on screen, so it looks the same at any distance: zoomed out, a whole crate's details read clearly; zoomed in, the lines stay thin.

## Soft corners

**Soft corners** shades surfaces a little where they meet and in deep folds: where a crate stands on a floor, along the foot of a wall, in an eye socket or under a chin. In a real room less light reaches such places, and our eyes use that to tell what touches what. Without it, pieces that sit together can look as if they float; with it they rest on each other, and a sculpt's forms read from further away. Other programs call it [ambient occlusion](concepts.md#ambient-occlusion). It changes only how the shape looks, never the shape or what's exported.

It's **off as standard**. Tick **Display → Soft corners**, right under Cavity; on the Paint and Sculpt pages it's in the tool row's **Show** list. It's one switch for every page, and it's remembered.

![A few shapes on a slab with a wall behind them. Left, Soft corners off. Right, on: a soft shade where each shape stands and where the floor meets the wall.](../screenshots/2026-12-24-soft-corners.png)

**Cavity or Soft corners?** They go well together. Cavity draws a thin line right on an edge or a crease; Soft corners is a wide, soft shade around it. For flat hard-surface parts Cavity does most; for several pieces standing together, and for sculpts, Soft corners adds the depth.

It shades only your shapes, not the ground's grid (Studio and Dusk lay a soft round shadow there), and it reaches as far on screen whether you look at a coin or a castle. Like Cavity it's left off in every [paint preview](painting-textures.md#previewing-your-painting) but Lit, since it would darken what they show, and Wireframe has no surfaces to shade.

## Settings

| Setting | What it does |
|---|---|
| **Surface** (**Display → Surface**) | **Colours** (standard), **Painted** (see [Painting textures](painting-textures.md)), **Vertex colours** (see [Vertex colours](painting-textures.md#vertex-colours)), **Checker**, **Numbered checker** or **Stretch**: see [Checker and Stretch views](checker-and-stretch.md). Remembered. |
| **Show collision** (**Display** menu) | Off (the standard): only the selected objects' [collision shapes](collision-shapes.md) are outlined. On: every object's. Remembered. |
| **Show triangles** (**Display** menu) | Off (the standard). On: faint lines inside every shown shape's polygons, where the export cuts them into triangles. See [Triangles](triangulate.md). Remembered. |
| **Paint preview** (the bottom-left button, or **Display → Paint preview**, while the surface is Painted) | **Lit**, **Unlit**, **Toon**, **Godot**, **Godot toon**, **Value check** or **Squint**: see [Previewing your painting](painting-textures.md#previewing-your-painting). Remembered. |
| **See it as the player will** (the bottom-left button, or **Display** menu) | Off (the standard). On: each view shows the model as small as on a player's screen, its pixels enlarged; see [Seeing it as the player will](painting-textures.md#seeing-it-as-the-player-will). Off again at the next start. |
| **Cavity** (**Display** menu) | On (the standard): ridges brightened and creases darkened. Off: plain shading. Remembered. |
| **Soft corners** (**Display** menu; the **Show** list on the Paint and Sculpt pages) | Off (the standard). On: surfaces softly shaded where they meet and in deep folds. Remembered. |
| **Shading** (the bottom-left button, or **Display** menu) | **Shaded**: solid, softly lit surfaces. **Wireframe**: only the edges, seen through the shape. Remembered. |
| **Edges** (the bottom-left button, or **Display** menu) | Off (the standard): no lines over the surfaces; the selection is outlined. On: every edge drawn clearly in light grey over the surfaces. Ticked by the Points, Edges and Polygons modes while you use them. Remembered as you set it yourself. |

## Shortcuts

| Action | Shortcut |
|---|---|
| Choose the look, or tick Edges | Click the button in the viewport's bottom-left corner, or **Display** in the viewport's menu line |
| Cavity on or off | **Display → Cavity** |
| Soft corners on or off | **Display → Soft corners** |

There is no key for them yet, so no key is taken from future tools. Ask if you'd like one.

## Tips and common problems

- **Problem:** the whole screen flickers as you move the mouse, on one monitor but not another. **Why:** that monitor has a *variable refresh rate* (FreeSync or G-Sync): it refreshes when the app sends a picture, and some such monitors change brightness when the pace jumps between still and moving. **Fix:** **Settings → Speed and memory → Steady frame rate**: **While painting** (the standard) covers the Paint page; choose **Always** if it happens on other pages too. Turning FreeSync off for the app in your graphics driver's settings works as well.
- **Problem:** the outlines of my shapes look jagged, like small stairs. **Why:** Smooth outlines is Off, chosen by you or by Automatic because the computer draws without a graphics card. **Fix:** choose **4×** in **Settings → Speed and memory → Smooth outlines**. If you do have a graphics card, a missing driver is the usual cause: install the one from its maker.
- **Problem:** the view feels slow on an old laptop. **Fix:** try **Settings → Speed and memory → Smooth outlines → Off**; it lightens every frame.
- **Tip:** Cavity shows up small mistakes: a stray edge, a polygon slightly out of line, or a crease where you expected a flat surface all catch a line.
- **Problem:** Cavity draws lines across a smooth curve. **Why:** the curve is made of few polygons, so it really does turn at each edge. **Fix:** give the shape more sides, or switch Cavity off for that look.
- **Tip:** to see how pieces of a scene sit together, tick **Soft corners** and look for a shape with no shade under it: it probably isn't touching the one below.
- **Problem:** with Soft corners on the view feels slow. **Why:** it's worked out afresh for every picture. **Fix:** untick it while you work and tick it to look.

- **Tip:** in a busy scene, Wireframe can get crowded. Hide what you aren't working on first ([Hide and isolate](hide-and-isolate.md)).
- **Tip:** the Wireframe look only draws edges on screen; it doesn't change the shape or what exports. To make real bars from a shape's edges, for a frame or a cage, use the [Struts](struts.md) modifier.
- **Problem:** I can't see the edges in the Model mode any more. **Why:** Edges is off as standard, so shapes look clean. **Fix:** tick **Edges** in the bottom-left button's list.
- **Problem:** the outline round a selected object shows only part of it. **Why:** the outline follows what you can see; something in front hides the rest. Orbit round, or tick **Edges** to see its edges in the accent colour.
- **Problem:** the corner axes moved. **Why:** they now sit in the bottom-left corner, beside the look button, with the grid spacing just above. The top right is kept clear.
- **Problem:** in Wireframe, a box drag selects things behind other things. **Why:** with **Select only visible** off, the box catches everything inside its outline, front and back; that's the same in every look. See [Selecting](selecting.md).

## Related

- [Navigating the view](navigating-the-view.md): orbit, pan and zoom, and the grid.
- [Hard and soft edges, and normals](hard-and-soft-edges.md): the Display menu's other switches.
- [Concepts](concepts.md): [topology](concepts.md#mesh-basics), [edge loops](concepts.md#mesh-basics).
