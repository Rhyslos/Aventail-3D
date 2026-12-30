# Painting textures

> Each material gets its own **texture set**: layers of paint laid on the shape through its UVs, shown on the model and in the UV Editor.

In **Paint mode** you paint on the model and in the UV Editor with brushes of many kinds, build up layers (paint, fills, groups, masks, blend modes, clipping) in the **Paint layers** panel, and bring in pictures painted elsewhere.

## When to use it

- You want to see a texture on your model while you work, for example a picture of wood planks on a crate, or a hand-painted texture from another program.
- You want your painting kept inside the project file, so it's saved, backed up and undone with everything else.

A texture lands where your [UVs](concepts.md#uvs-and-texturing) put it, so unwrap first (every ready-made shape already has UVs). If the picture looks stretched or in the wrong place, the UVs are what need changing: see [Unwrapping](unwrapping.md) and [Checker and Stretch views](checker-and-stretch.md).

## How texture sets work

A game engine gives each material its own textures. The app does the same: every [material](materials.md) can have a **texture set**, its textures and their layers. It goes by the material's **name**: materials with the same name on different objects are one material in an export, so they share one texture set. Give a painted material another name and its paint comes along (see [Renaming a painted material](#renaming-a-painted-material)).

A texture set's **layers** are mixed bottom first, like layers in a paint program: a layer higher up covers the ones under it where it's painted, and lets them show through where it isn't. Where no layer is painted, the material's own colour shows.

**A colour is the same everywhere.** What you see on the model is the texture the export writes: the same sum mixes your paint with the material's colour on the model, in the UV Editor, when you pick a colour and in the exported file. (The previews with light, such as Lit and Realistic, shade it as a game would; **Unlit** shows it bare.) So judge a soft shadow or a glaze on the model, and it's the one you'll get.

A new texture set is made at the project's texture size (UV → Texture, see [Texture size and texel density](texture-and-density.md)), 2048 pixels as standard.

### Each model gets its own texture

Every new shape starts with the **Default** material, and its UVs fill the whole texture square. If two shapes painted on that one material, they would share one texture with their UVs on top of each other, so paint on the sphere would land on the cube too.

So the app gives each model its own texture as you paint it. The first time you paint a shape (a stroke, a fill, a layer added in the Paint layers panel, a preset or a bake put into a layer) while another shape also has the **Default** material, the shape you paint gets its own copy of the material, named after it (a sphere called *Sphere* gets the material *Sphere*), with a copy of any painting so far. The status bar says so.

It's its own step, so **Ctrl + Z** after the stroke takes the stroke back, and once more puts the shared material back. The last shape left on Default simply keeps it.

And a shape you make while Default holds paint (say you painted a cube on it, then deleted the cube) starts with a clean material of its own, named after it, so it never shows paint that belonged to another model.

**Sharing a texture on purpose** still works. A material you make yourself and give to several shapes (a [trim sheet](trim-sheets.md), pieces of a kit, all packed onto one texture to save memory in a game) stays shared, and [instances](copies-and-instances.md) always show their original's paint.

### When paint shows on other shapes too

When shapes share a material you gave them on purpose, and their UVs lie on top of each other, paint on one lands on the others. While you paint such a shape, the **Paint layers** panel says so in yellow and names the other shapes, with two fixes:

- **Give it its own texture:** the shape gets a copy of the material (called, for example, *Wood – Sphere*) with a copy of the painting so far, so nothing you see changes. From then on its paint stays on it. One more texture in the game.
- **Pack them onto one texture:** lays the UVs of all those shapes side by side on the shared texture, so each has its own part of it; their paint moves with them. One texture for them all, which games like (fewer textures to load and draw). Each shape gets a smaller part of the texture, so its detail is a little coarser.

Either is one step to undo. Shapes that are meant to share a spot, such as [instances](copies-and-instances.md) and pieces on a [trim sheet](trim-sheets.md), aren't warned about.

## Painting on the model

1. Click **Paint** on the mode palette (the brush, under UV), or the **Paint** layout button on the right of the menu bar (from the Paint page, the other layout buttons there take you back). The window switches to the **Paint layout**: the viewport and the [UV Editor](uv-editor.md) side by side; on the right, the **Paint layers** at the top (with **Objects** as a tab beside them), and the **Paint** tab with the brush's settings under them (with **Attributes**, the selected object's own settings, as a tab beside it).

   Keeping the brush in its own tab means Attributes stays about the object, and the brush's settings don't push the object's out of sight.

   Over the top of the viewport floats the **brush bar** (see [The brush bar](#the-brush-bar) below). The viewport shows **Display → Surface → Painted**, and the modifiers column steps aside.
2. Move the mouse over a shape: a ring lies on its surface where the paint will land, with a fainter ring inside it where full strength ends. It turns and bends with the surface, so on a side turned away from you it looks narrow: that is how a round dab there looks from where you are. A flat brush or a leaf has its own shape there, lying the way you move the mouse.
3. **Press the left button and drag** to paint. You can start beside the model: the stroke begins where the brush reaches it, as in other painting programs. The brush's middle needn't be on the model either: along an edge or a thin part, whatever the ring's rim covers is painted. The paint goes onto the texture set of the material under the brush, into the layer chosen in the **Paint layers** panel (the top paint layer if you haven't chosen one; a layer called *Paint* is made the first time, and the texture set too, at the project's texture size).
4. Let go: the whole stroke is one step to undo (**Ctrl + Z**).
5. Press **Esc** (or click another layout button, top right) to leave Paint mode. If a menu is open, Esc closes the menu first. Entering Paint mode puts down a modelling tool (Extrude, Bevel and so on) and goes back to selecting, so it doesn't get in the brush's way. The window goes back to the layout you were in, and the viewport to the surface it showed before.

**A plain page:** while you paint, the modelling toolbar and the mode column step aside, highlights turn a quiet slate grey-blue whatever your accent colour (so they don't fight warm paint), the selection isn't outlined over the model, the view shows no names or grid, and it stays one view (a middle click doesn't split it into four, as it does when modelling). What's left is the model and what paints it. To see the grid, tick **Grid** in the tool row's **Show** list; it's remembered. The left bar comes back only for the paint tools, if you put them there in Settings (see below).

**Why your paint keeps its shape from any angle:** the brush is laid on the surface itself, like a wet stamp pressed onto it, rather than thrown at it from where you're looking. A round dab is round on the model, and a stroke is as wide and as smooth, whether you look at that side straight on or almost edge-on. So you needn't turn the model square to you before every stroke. Over an edge or round a curve the paint bends with the surface. (That is the brush's **Alignment**, *Wrap*; see [The brush](#the-brush) for the others.)

**Why your paint doesn't leak or show seams:** the app paints each spot of the texture where it sits on the shape. So paint carries across a UV seam onto the matching piece, even when the two pieces lie far apart on the texture, and the join doesn't show. It goes only where the surface leads: not through a thin wall to its other side, and not from one finger to the next. Parts hidden behind others, or facing away, are left alone, however far away the camera is, so a stroke on the front doesn't come through on the back. (Tick **Paint through** to paint those too.)

**Other objects in front are in the way too,** as they would be for a real brush: paint a table with a cup standing on it, and the part behind the cup stays bare. To paint there, turn the view, hide the cup (its eye in the **Objects** panel), or tick **Paint through**. Nothing is blocked while the views show shapes as wires only.

### The brush bar

While you paint, a small bar floats over the top left of the painting area, under the view's name, with the settings you change most often. The **painting area** is the viewport and the [UV Editor](uv-editor.md) beside it together: you paint in both, so the bar lies across both rather than over the viewport alone. Keeping them over the views means you don't look away from the painting to change them, as in most painting programs. If you close the UV Editor or move it away from the viewport's side, the bar and the tools stay over the viewport.

**In a narrow area** the bar's groups take two or three rows. In a small one the bar shows only as much as leaves the painting in sight: the **»** button at its end brings the rest, and puts it away again.

- **The two colour squares.** The front one is the brush's colour. Click it to open the colour picker under it (see [Choosing colours](#choosing-colours)); click anywhere else to close it. The one behind is a second colour to keep at hand: click the part of it that shows to swap the two, say to go back and forth between a colour and its shadow. The eraser and the effect brushes paint no colour, so they have no squares.
- **The brush drop-down**: a small picture of the brush and the tool's name (Paint brush, Eraser, Smudge…). Click it for the ready-made brushes and the ones you kept, the same as in the brush shelf under the views; choose one to paint with it.
- **Size**, **Flow**, **Hardness** and **Spacing**, as bars that fill with their value, so you can read them at a glance. Drag a bar sideways to change it (hold **Shift** for small steps), or click it without moving and type.

  Size and Spacing fill faster at the small end, where most brushes sit, and change by a share of themselves as you drag: about twice as big for every 90 points right, so a small brush and a big one both change at a gentle, even pace.

  While you drag **Size**, the brush's circle shows in the middle of the 3D view at its new size, so you can see how big it is on the model. They're described in the table below.
- **The mirror switch** (two halves and the axis letter) turns mirror painting on and off (as `L` does); the small arrow beside it chooses the axis. See [Mirror painting](#mirror-painting).
- **The pen switch** turns on the pen's pressure changing the size; **the smoothing switch** (a wavy line) turns on smoothing (as `D` does). How much of each is set in the Paint tab, under **Pen and smoothing**. A switch is lit while it's on.

With the polygon fill tool and **Fill the layer** the bar shows only the colour squares and the tool's name. The rest of the brush's settings (what it paints on, its tip, how its size is measured, the realism channels) stay in the **Paint** tab.

### The Paint tab

The **Paint** tab (under the Paint layers in the Paint layout) holds everything about the tool in use. At its top, **Show in the views** switches what the views show (see [Showing one channel](#realism-channels)); each channel's button has a dot of its colour. Under it the settings sit in **folding sections**: click a section's name to open or close it. Each section says on the right what's set inside (the tip's name, "pressure → size", "Mirror X" or "off"), so you can see it without opening it. The app remembers which you left open.

| Section | What's in it |
|---|---|
| **Tip** (open to start with) | A picture of a dab as it lands, the tip's **Shape**, how flat it is and which way it lies ([Flat brushes](#flat-brushes-and-turning-the-brush)), **Size space**, **Alignment**, **Paint on**, and what strokes **[stay on](#paint-only-here)**. |
| **Growing** (for a picture tip) | Leaves on a branch: see [Leaves that grow](#leaves-that-grow-from-the-stroke). It says on which side, or "off". |
| **Varies from dab to dab** | How much the dabs differ from each other: see [Leaves, chips and gravel](#leaves-chips-and-gravel-dabs-that-vary). It says what varies, or "off". |
| **Lays down** (with the realism channels) | The roughness, metal and glow the brush lays down besides its colour. |
| **Pen and smoothing** | How the pen's pressure changes the size and flow, and smoothing. |
| **Symmetry and trim** | Mirror painting, and the trim row a stroke stays in when the project has a trim sheet. |
| **Hidden parts** | **Paint through**: painting what lies behind other parts too. |
| **Keys for painting** | Each key and what it does, one per line. |

With an [effect brush](#smudge-blend-blur-and-hue-shift), projection or clone in hand, its own settings come first, right under its name: Hue shift's angle, Projection's **Picture…**, where Clone copies from.

The polygon fill tool has **Fills** (what a click fills, what it [stays on](#paint-only-here), and erasing), **Lays down** and **Symmetry and trim**.

In a narrow panel the tab rearranges itself rather than cutting anything off: a setting's name goes above it instead of beside it, a row of choices carries on onto the next line, and the words on the right of a closed section end in "…". Scroll the tab to reach the sections below.

### The brush

| Setting | What it does |
|---|---|
| **Size** | The brush's radius, in the unit its **Size space** uses: pixels on screen, centimetres or texture pixels. Hand-painted textures often start with a big soft brush for colour, then smaller harder ones for detail. |
| **Size space** | Where the size is measured. **Viewport** (standard): on screen, so the brush stays the same size as you zoom and zooming in paints finer detail. **Object**: on the surface, in centimetres, the same real size on every object however far away.<br><br>**Texture**: in texture pixels ([texels](concepts.md)), the same number of pixels wherever it lands, however close the camera is or how the UVs are scaled; good for pixel-precise detail and for matching a texel density.<br><br>A warning shows if the brush is smaller than a texture pixel, as its detail wouldn't show. |
| **Alignment** | How each dab is laid on the surface. **Wrap** (standard): round on the surface itself from any angle, bending round edges and curves without stretching. It's what you want nearly always, and Substance Painter's standard too (its *Tangent \| Wrap*).<br><br>**Planar**: round on the surface where it lands, like a stiff stamp pressed flat, fading where the surface curves away. For a mark on one face that mustn't run round its edge (Painter's *Tangent \| Planar*).<br><br>**Camera**: round as the camera sees it, like a slide projector, so on a side turned away it stretches into a long oval. For laying one flat shape across several parts as you see them now.<br><br>**UV**: round on the texture: it follows the UVs, stretching where they stretch and stopping at a seam. For painting by the layout.<br><br>Each stroke remembers its alignment, so it is painted the same way again when the texture size changes. |
| **Flow** | How much paint one stroke lays on. Within one stroke paint doesn't pile up where the brush passes twice; stroke again to build it up, as in Photoshop or Krita. At a low flow, stroke over stroke gets all the way to your colour, which is how soft shading (glazing) is painted. |
| **Hardness** | How much of the brush paints at full strength: 100% has a crisp edge, 0% fades from the middle. |
| **Spacing** | The gap between the brush's dabs along a stroke, as a share of its width. Small gaps make smooth lines. The width is the brush's size where it lands, and the gap is measured along the surface (with *Camera*, across the screen), so a stroke is as smooth on a side turned away as straight on. |
| **Paint through** | Paints parts hidden behind others and facing away too, as far as the brush's size reaches through the shape. It paints through other objects standing in front as well. |

Under the settings, the panel says what you're painting on: the material and the layer.

### The tool row

Along the bottom left of the view, one row holds what the view and the brush need, so you never look away from the painting to find it. (While painting, the view has no menu line, dice or corner buttons: this row takes their place.)

**The view's controls**, first:

- **☰**: the view's menus (View, Cameras, Display, Options, Panel) and the navigation picker, for anything not in the buttons beside it.
- **3D**: which camera the view looks through. It says *3D* for the ordinary perspective view, or the name of a flat one (Top, Front…). The list also has the framing commands.
- **Lit**: how the model is drawn. It says the [paint preview](#previewing-your-painting) in use (Lit, Unlit, Toon…), or *Wireframe*. The list has Shaded and Wireframe, the previews, and [Seeing it as the player will](#seeing-it-as-the-player-will).
- **Show**: what is drawn over the model: **Edges**, **Grid** (off as standard while painting), **Cavity**, **[Soft corners](viewport-display.md#soft-corners)**, hard edges, seams, normals, collision and triangles. Your **[reference picture](#a-reference-picture)** is there too.

**The tools**, right after them (above them, when the view is too narrow for one row; in a small view those that have no room are in the list of the **»** button at the end):

- **Select**, **Move**, **Rotate** and **Scale** (`Q`, `W`, `R`, `S`): for a quick adjustment while texturing. With one of them chosen the brush steps aside: a click selects, and a drag moves, turns or sizes the selected objects with the gizmo, as when modelling. Pick a paint tool (or press `1` to `9`) to paint again.
- **Paint brush**, **eraser**, **projection**, **polygon fill**, **smudge**, **blur**, **clone**: the brushes, each as its key does (below). Blur softens what is under it a little each pass.
- **Shapes**: rectangles, ellipses, polygons and freehand shapes with clean edges. See [Clean shapes](#clean-shapes).
- **Fill the layer** (`8`, the bucket): a click on the model fills the chosen layer with the colour, everywhere on that material, in one step. It's the quickest way to give a layer its base colour. Its settings in the **Paint** tab are its own: it always fills the whole layer, so there's no choice of polygon or UV piece (that's the polygon fill's, `4`).
- **Blend seams** (`9`): clicks mark seams to blend instead of painting. See [Blending seams](#blending-seams).
- **Pick a colour** (`P`, the eyedropper): the next click takes the colour under the mouse. (Pressing `P` with the mouse over the model picks at once.) On Windows you can also hold the button and drag to [any colour on any screen](#choosing-colours).

The tool in use is lit in the accent colour.

If you'd rather keep the view clear, **Edit → Settings → Interface → Paint tools in the left bar** moves the same tool buttons into the left bar, at the same size as the mode buttons.

### Brush keys (as in Substance Painter)

| Action | Shortcut |
|---|---|
| Paint | `1`, then left drag |
| Erase (take paint away) | `2`, then left drag |
| Projection (paint a picture onto the model) | `3` |
| Polygon fill | `4`, then click (or drag over several) |
| Smudge | `5` |
| Clone | `6`; `V` + click sets where it copies from |
| Blur | `7` |
| Fill the layer (the bucket) | `8`, then click |
| Blend seams: mark a seam / mark one more (on the model or in the UV Editor) | `9`, then click / `Shift` + click |
| Pick a colour from any screen (Windows) | Hold the eyedropper button, drag there, let go (`Esc` for none) |
| Pick the colour under the mouse | `P` (or the eyedropper button, then click); on the [reference picture](#a-reference-picture), a click |
| Select, move, rotate, scale (the brush steps aside) | `Q`, `W`, `R`, `S` |
| Straight line from the last stroke (hold `Shift` to see it first) | `Shift` + click |
| The same line level, upright or at 45° | `Ctrl` + `Shift` + click |
| Lay the shape that waits / drop it (**Shapes** tool) | `Enter` / `Esc` |
| More or fewer copies in a row (**Shapes** tool) | `Ctrl` + wheel |
| Put the picture's or a decal's handles away | `Enter` / `Esc` |
| Smoothing on and off | `D` |
| Mirror painting on and off | `L` |
| Brush smaller / bigger | `[` / `]` (the two keys right of **P** on your keyboard: `Å` / `¨` on a Norwegian one; the [Keys window](keyboard-shortcuts.md) shows yours) |
| Size (sideways) and hardness (up and down) | `Ctrl` + right drag |
| Flow (sideways) or the brush's angle (up and down; for leaves that grow, how far they lean) | `Ctrl` + left drag |
| Leave Paint mode | `Esc` |

In Paint mode, `1` to `9` pick the tool instead of switching modes, `V` + click sets the clone source, and `P` picks a colour instead of switching the view between perspective and orthographic (that stays in the **3D** list), and `L` turns mirror painting on and off. The view still turns, pans and zooms as usual (Alt + drag, and the right and middle buttons in your navigation scheme).

## Painting in the UV Editor

The same brush works in the **UV Editor**, flat on the texture. While you paint, the editor is plain: at its top it says **UV ·** and the object's name (or what to do when nothing shows), with no menu line or notes to look past. This is handy for straight lines along a piece, for painting a row of a [trim sheet](trim-sheets.md), or for reaching a spot the 3D view can't see. While you paint, the UV Editor draws [seams](seams.md) in calm grey rather than orange: the brush paints across them anyway, so they don't need to stand out (they're orange again in the UV mode).

1. In Paint mode, open the **UV Edit** layout (top right), so the 3D view and the UV Editor sit side by side, and select the object.
2. **Press the left button inside a UV piece and drag** (or start outside one: the stroke begins where the brush enters a piece). The paint shows in the UV Editor and on the model as you go.

The brush only paints **inside the pieces** of the material under it when you press (and a hair outside their edges, so they're fully covered). The empty space between pieces stays empty: it shows the material's colour, as in the exported texture, with a hair of each piece's paint spread round its edge so that nothing shows along the seams. Every shown object with that material is painted, as they share one texture.

Pieces lying **outside the texture's square** can be painted where they lie. The texture repeats out there, so the paint also shows on whatever lies at the same place in the square.

All the brush's settings and keys work the same, with two differences:

- **Size:** in the **Viewport** size space, the brush is its size on screen at the UV Editor's zoom. In **Object**, its centimetres are worked out from the piece you start on, so it paints the same size as it would on the model there. In **Texture**, it is its size in texture pixels. (Alignment doesn't matter here: in the UV Editor you paint on the texture itself.)
- **Paint through** doesn't matter here: nothing is hidden in a flat view.

Clicks in the UV Editor paint in Paint mode instead of selecting. **Measure** (in the UV menu) still measures while it's on.

## Paint only here

Painting a strap on a bag, you don't want paint on the bag. **Stay on**, in the Paint tab under **Paint on**, keeps each stroke where it belongs:

- **Everything** (standard): a stroke reaches all the brush touches.
- **This UV piece:** it stays on the [UV piece](concepts.md#uvs-and-texturing) it begins on.
- **This part:** it stays on the part it begins on: polygons that hang together, such as one plank of a crate or one buckle, even when the crate is one object.
- **Selected polygons:** it stays on the polygons you have selected.

To paint on selected polygons:

1. Select them in the **Polygons** mode (`3` outside Paint mode).
2. Go back to **Paint**, and choose **Stay on** → **Selected polygons**.
3. Paint as freely as you like: beside them nothing lands. **Fill the layer** (`8`) fills just them.

It works on the model and in the UV Editor, for every brush, the fill tools and the Shapes tool, on masks too. With [mirror painting](#mirror-painting) on, the other side stays on its own piece or part. Vertex colours don't have it.

> **Tip:** set it back to **Everything** when you're done. If the brush later seems to paint only half of what you point at, look here first.

## Painting a texture that tiles

A floor, a wall or a roof usually shows one square texture over and over. Such a [tiling texture](concepts.md#tiling-texture) must match itself at the edges, or a line shows at every repeat.

1. Make a flat shape to paint on, such as a plane whose UVs fill the texture square, and select it.
2. On the Paint page, tick **Tiling texture** beside the material's name in **Paint layers**.
3. Paint in the **UV Editor**. It shows your texture three by three, with the real one bright in the middle. A stroke that leaves one side comes in on the other, so there is never a seam. You can start a stroke in one of the copies.
4. To repeat the texture more often, scale the shape's UVs up in the UV mode. The paint stays as it is.

![One stroke on a tiling texture in the UV Editor: it leaves the square on the right and comes in on the left, and the copies round it show the same](../screenshots/2026-12-28-tiling-texture.png)

All layers, masks and realism channels work, and so do straight lines, clean shapes, clone, smudge and blur. The fill tools fill the whole texture.

The tick belongs to the material and is saved with the project.

**Why isn't it always on?** On a character or a crate, each part has its own place on the texture, and paint past the edge of one would land on another. There it stays off.

**Why does the paint stay when I move the UVs?** Usually [paint follows the model](#paint-follows-the-model): scale a piece's UVs and its paint is scaled along. For a floor you want the opposite, the same picture laid more often.

- On the model itself, a stroke still stops at the model's edge. Paint the edges in the UV Editor.
- Gradients, smart masks, material layers and light and shade are made from the shape, so they don't tile. A [graph fill](#graph-fills) does, if its graph does.

## Choosing a brush

The **shelf** along the bottom of the Paint layout holds ready-made brushes, each card showing a stroke painted with the brush (or a sign of what it does, for those that change what is painted) with its name under it; the brush in use is outlined. Click one to use it: it changes the brush's tip and feel, and keeps your size and colour. The pen's settings stay as you have them when you pick a brush that comes with the app; one you kept yourself brings its own.

| Brush | Good for |
|---|---|
| **Soft round** | Blocking in colour and soft gradients |
| **Hard round** | Clean shapes and crisp edges |
| **Block-in** | A broad square brush for the first big areas of colour, with the flat, plain strokes a hand-painted look is made of |
| **Flat** | A thin, slanting flat brush that keeps its place: broad strokes one way, fine lines the other. Turn it with `Ctrl` + left drag |
| **Soft shading** | A very soft, weak round: stroke over stroke for shadows and glow |
| **Edges** | A crisp line, a little broken: a light edge along a plank or a stone. Use it small |
| **Chalk** | A broken, grainy edge, like chalk on rough paper. The grain belongs to the model: it stays put as you paint over it again, looks the same at any texture size, and is coarser under a bigger brush |
| **Bristle** | Visible brush strokes: separate bristle lines along the stroke, whichever way it goes on the model. Each stroke has bristles of its own |
| **Dry brush** | Bristles that run dry and pick up again, leaving broken streaks along the stroke, for scuffs, worn wood and stone |
| **Splatter** | Splashes and drops, every one different: mud, blood, spilt paint |
| **Chips** | Sharp little chips beside the stroke: worn paint, broken stone edges, gravel |
| **Leaves** | Leaves that grow from your stroke as from a branch, each with its own size, angle and shade of your green: see [Leaves that grow](#leaves-that-grow-from-the-stroke) |
| **Rivets** | A row of rivets, evenly apart, each lit from the upper left |
| **Fabric** | A strip of woven cloth, for straps, hems and bandages |

![Strokes of nine ready brushes: Block-in, Flat, Edges, Dry brush, Splatter, Chips, Leaves, Rivets and Fabric](../screenshots/2026-12-28-ready-brushes.png)

- **All / Built in / Effects / Saved**, after the tabs, filter the cards; **Search**, on the right, finds a brush by name. In a small window the search box gets narrower, and if that isn't enough, the search and the buttons beside it move to a line of their own under the filters.
- **+** keeps the brush as it's set now (its tip and picture, how it is turned and varies, hardness, spacing, flow, alignment and pen settings) under a name you type. Your own brushes are kept by the app, for every project. Right click one of your brushes to delete it; **Bring back**, in the status bar, puts it back if that was a mistake.
- **Shape**, in the **Paint** tab's **Tip** section, changes just the tip: Round, Square, Chalk, Bristle, Dry brush, Spatter (scattered specks) or a **Picture**.

### Flat brushes, and turning the brush

Look closely at a hand-painted game texture and you'll see broad, plain strokes laid side by side, each a little lighter or darker than the next. They come from a **flat brush**: wide one way, thin the other. A round brush smooths them away.

| Setting (Paint tab → **Tip**) | What it does |
|---|---|
| **Roundness** | How high the tip is beside its width. 100% is as high as wide; 20% is a flat brush. It works on every shape, a picture too. |
| **Angle** | Turns the tip, anticlockwise. `Ctrl` + left drag **up or down** turns it as well, and shows the angle beside the brush. (Leaves that [grow from the stroke](#leaves-that-grow-from-the-stroke) lean further out instead.) |
| **Turns** | **With the stroke** (standard): the brush turns as you go, so it always paints with its whole width, and leaves lie along the branch. **Stays as it is**: it keeps its place on screen, so strokes are thick one way and thin the other, as with a broad pen. **With the pen**: it points where your pen leans (with a mouse, it goes with the stroke). |
| **Grain size** (Chalk and Dry brush) | How coarse the brush is: small for fine paper or thin hairs, large for rough stone or thick ones. |
| **Grain amount** (the same two) | How much of that shows: 0% paints whole, 50% is the standard, 100% leaves most of the surface bare. |

`Ctrl` + left drag does one thing at a time, by which way you set off: sideways changes the flow, up or down turns the brush. A round brush looks the same however it is turned, so there it does nothing and says so.

### Pictures as brush tips

The shelf's **Tips** tab holds pictures the brush can stamp: a leaf, grass, a chip, a crack, a rivet, woven cloth, a splatter, stipple, and the ones [sculpting](sculpt-brushes.md#strokes-alphas-and-pens) uses. Where the picture is white it lays your colour, where it's black nothing, and grey lays some. Click one and paint.

- **Your own:** click **Add…** and choose a picture (PNG, JPEG, TGA or BMP). Draw it white on black, or on nothing (see-through counts as black). It's kept for every project, and is on Sculpt mode's **Alphas** tab too. Right click one of yours to take it out (**Bring back**, in the status bar, undoes that); what you've painted with it stays.
- **Spacing matters.** Close together, stamps run into a line. The first time you take up a picture the brush sets them apart; change **Spacing** on the brush bar as you like. For one stamp, just click. (**Weave** is one band of cloth, so it is laid close: stroke along and it becomes a strip.)
- **Hardness** fades the picture towards the brush's rim: at 100% you get all of it, lower for a texture that melts into what's around it.
- A picture lies on the surface like any other dab: it isn't stretched on a side turned away, and runs on across a UV seam. It stays smooth when it is bigger than it was drawn.

### Leaves that grow from the stroke

Look at an ivy branch: every leaf sits on it by its stalk, points outward and leans the way the branch grows. The **Leaves** brush paints them so. Paint a thin brown line for the vine, take **Leaves** from the shelf and stroke along it.

![The same stroke with leaves on both sides, only on the right, and scattered](../screenshots/2026-12-28-growing-leaves.png)

Open **Growing** in the **Paint** tab to change how. The section is there for brushes with a picture as their tip.

| Setting | What it does |
|---|---|
| **Grows from the stroke** | On, each picture's foot lies on your stroke: the end of a leaf's stalk, the bottom of a tuft of grass. Off, the dabs lie scattered as they vary, which suits a forest floor. |
| **Side** | **Both in turn** (standard), or only **Left** or **Right**, as you go along the stroke. One side makes a hedge's edge or a hanging vine. |
| **Lean** | How far out from the stroke they point: 0° along it, 90° straight out, 50° as standard. `Ctrl` + left drag **up or down** changes it too, and shows it beside the brush. |
| **Some on top** | How many lie over the branch itself, so that it doesn't show bare between them. 25% is about one in four; 0% sends all to the sides. |

- **The outline under the mouse** shows a leaf on each side, from the pointer: that is where the branch goes.
- **A leaf on top comes a moment later** than its neighbours, about a leaf's length behind the mouse, because it lies over them.
- **The last leaf** points along the branch. A single click is one leaf, pointing the way the mouse came.
- **Your own picture** is held by the middle of its bottom edge and grows upward, so draw a leaf with its stalk down.
- **Angle** and **Place** under *Varies from dab to dab* do less here, so that leaves still grow from the branch: Angle turns them a little either way, and Place makes the gaps between them uneven.
- It works along a straight line (`Shift` + click), round [clean shapes](#clean-shapes) (a wreath), in the UV Editor, with a pen, mirror painting and the eraser.

### Leaves, chips and gravel: dabs that vary

Stamp the same leaf forty times and it looks like wallpaper. Open **Varies from dab to dab** in the **Paint** tab to make each dab a little different. Everything there is 0% to start with, which means not at all.

| Setting | What it does |
|---|---|
| **Size** | Some dabs are smaller, down to almost nothing at 100%. The biggest are the brush's own size, which the ring shows. |
| **Angle** | Dabs are turned either way; at 100% they lie every way. |
| **Place** | Dabs land beside the stroke, up to this many of the brush's widths away. |
| **Strength** | Some dabs are weaker. |
| **Hue**, **Saturation**, **Lightness** | Each dab's colour is a little off yours. Try 5% hue and 15% lightness: one green becomes a hedge. Later dabs lie on top of earlier ones. |

The dabs are chosen by chance, but only once: undo and redo, save and open, or change the texture's size, and it is the same stroke with the same leaves. **All to 0** makes every dab like the brush again.

> **Tip:** when you have a brush you like, keep it with **+** on the shelf. It remembers all of this.

**Works everywhere:** on the model and in the UV Editor, with [mirror painting](#mirror-painting) (the other side is a true mirror image), on masks, with the eraser, and with the realism channels. Smudge, Blend and Blur take the brush's shape as well. When you paint [vertex colours](#vertex-colours) the brush is always round: there is one colour a corner, too few to show a leaf.

Coordinates is a tab behind the shelf in the Paint layout, if you need it.

## Smudge, blend, blur and hue shift

These brushes change what's already painted instead of laying on a colour. They're in the shelf (the **Effects** filter shows them), and Smudge has the key `5`. Their **Flow** is how strong the effect is; stroke again for more. They work alike whatever the texture's size, and a bigger brush does more.

| Brush | What it does |
|---|---|
| **Smudge** | Drags what is there along the stroke, like a finger through wet paint: pull one colour into another, draw out a point, or soften an edge by stroking over it to and fro. The higher the **Flow**, the longer it holds on to what it carries. It needs a stroke: a click changes nothing. |
| **Blend** | Runs the colours under it together, for soft transitions between painted areas. It reaches a quarter of the brush's radius, so take a bigger brush for a wider transition. |
| **Blur** | Softens what's under it a little each pass: a tenth of the brush's radius. |
| **Hue shift** | Turns the hue of what's under it round the colour wheel, by the **Hue shift** angle in the **Paint** tab: warm a shadow, cool a highlight, vary a colour without repainting it. |
| **Seam blend** | Evens out the two sides of a UV seam as you stroke along it, and does nothing away from seams. See [The seam blend brush](#the-seam-blend-brush). |

**At a seam,** Smudge, Blend and Blur on the model go by its surface: they drag and soften paint straight across the seam, onto the UV piece that lies there on the model. In the UV Editor (and with **Alignment: UV**) each UV piece is on its own: the piece next to it on the texture is usually another part of the model, and its colours don't belong there. Either way the paint keeps its full strength up to the piece's edge, so the seam stays closed.

## Projection and clone

**Projection** (`3`) paints a picture onto the model, the way Substance Painter's projection tool does: handy for photo details or a painted reference. To paint your own colours through a picture, use it as a [stencil](#stencils). To put a label or a crest somewhere and still move it later, lay a [decal](#decals-stickers-you-can-still-move).

1. Press `3`. At the top of the **Paint** tab, **Picture…** chooses an image (PNG, JPEG, TGA or BMP).
2. The picture appears over the views, see-through (**Shown** sets how much, and is remembered), with handles round it. Drag the picture to move it, a corner to size it, and the round knob above it to turn it. Nothing is painted meanwhile. Press **Enter** when it lies right. **Move, turn, size** in the Paint tab brings the handles back. **Scale**, **Move** and **Turn** do the same with numbers, and **Centre** puts it back in the middle.
3. Paint: wherever you paint, the picture's colours go onto the surface under them. In the UV Editor the picture is stretched over the texture square. It stays smooth when you enlarge it, and clean when you shrink it; for sharp detail use a picture with more pixels.

**Clone** (`6`) copies paint from one place to another: repair a seam, repeat a detail.

1. Press `6`, then hold `V` and click where to copy **from**.
2. Paint where the copy should go. The distance between the two is kept for the following strokes too, until you `V` + click somewhere else.

Clone copies on the texture, so near UV seams it copies what lies beside the source on the texture, not on the model.

## Stencils

A [stencil](concepts.md#stencil) is a picture you paint **through**, like card with holes cut in it. Whichever brush you use, the picture's **light parts let the paint through** and its **dark parts stop it**. Use one for patterns, symbols, scratches, or a clean edge that is hard to draw by hand. The colour is your brush's, not the picture's.

![A stencil laid over a crate with its handles, and what was painted through it](../screenshots/2026-12-28-stencil.png)

1. Take up any brush. In the **Paint** tab, open **Stencil** and tick **Paint through a picture**. The first time, you choose the picture (PNG, JPEG, TGA or BMP); black and white works best.
2. It lies over the views with handles round it: drag it to move it, a corner to size it, the round knob to turn it. Press **Enter**.
3. Paint over it. Turn the model or move the picture (**Move, turn, size**) and paint again wherever you like.
4. Untick **Paint through a picture** to paint freely again. The picture stays chosen for next time.

- **Turned round** swaps the two: the dark parts let paint through. For a black drawing on white, that paints the drawing.
- **Greys** let part of the paint through. See-through parts, and everything beside the picture, stop it, either way round.
- It works with every brush: the eraser, smudge and blur too, with a layer's mask, the realism channels, straight lines and [clean shapes](#clean-shapes). The polygon fill and the bucket pay no attention to it, nor do [vertex colours](#vertex-colours).
- **It belongs to the view, not to the model.** When you turn the view, the picture stays where it is on the screen.
- In the **UV Editor** it covers the whole texture square, and can't be moved there.

The shelf's **Stencils** tab has the same: **Paint through it** switches it on and off.

## Decals: stickers you can still move

A [decal](concepts.md#decal) is a picture laid on the model like a sticker: a label on a barrel, a crest on a shield, a rune, a warning sign. It is a layer of its own, so you can move, turn and size it whenever you like, and it bends round edges and curves.

![A crest laid round the edge of a crate, with its handles](../screenshots/2026-12-28-decal.png)

1. Turn the view so that the place is in the middle.
2. In **Paint layers**, **···** → **+ Decal…**, and choose the picture. See-through parts of a PNG stay see-through.
3. It lies on the model with handles round it:
   - drag **the sticker** to slide it over the surface, round edges too;
   - drag **a corner** to size it, **a side** to stretch it;
   - drag **the round knob** to turn it.
4. Press **Enter** to put the handles away.

**To change it later,** choose its layer in the list: the handles are back. A press beside the sticker paints as usual, on a layer above it. To paint over the sticker itself, press **Enter** first. **Move, turn, size** under the list brings the handles back too. Each drag is one step to undo.

| Setting | What it does |
|---|---|
| **Move, turn, size** | Shows the handles, or puts them away. |
| **Wrapped round** | It bends round edges and curves, as far as the surface goes on without a gap. |
| **Laid across** | It lies straight across gaps and separate parts, such as the planks of a crate, and stops where the surface turns away. |

- Everything a layer has works: opacity, blend mode, masks, clipping, and **Duplicate** for a second one. To change its colours, add a [Colour change](#changing-colours-at-the-end) clipped to it.
- **Already have a picture over the view?** **Lay as a decal** in the shelf's **Stencils** tab lays it on the model just where it lies.
- **Do your decals come out too big or too small?** **Edit → Settings… → Painting → Size of a new decal**.
- When you change the shape, the decal is made again on it. If the surface moved away, it lies on the nearest place.
- Stretch the object, and its decals stretch with it, as paint does.

> **Try it:** a crate made of planks. Lay a decal on it: it stays on one plank. Choose **Laid across**, and it runs over all of them.

## Painting with a pen

A pen tablet makes painting feel like painting: press lightly for thin, faint strokes, harder for bold ones. The app reads Wacom tablets (and most others) through their Wintab driver on Windows, and other pens through Windows itself. With a mouse there's no pressure, so the brush paints at its full size and flow, also while the pen lies on the tablet: a stroke goes by whichever began it. Tap for a dab as big as you press, and press harder without moving to make it grow.

**Pen and smoothing**, a section of the **Paint** tab (the brush bar's pen and smoothing switches turn the first and the last on and off):

| Setting | What it does |
|---|---|
| **Pressure → size** | Press harder for a bigger brush (on to start with, as in Substance Painter). The percentage is the size at the lightest touch; the curve is how fast it grows: **Soft** (light touches already paint well), **Even**, **Firm** (a firm press is needed). |
| **Pressure → flow** | Press harder for more paint (off to start with). The same percentage and curve. |
| **Smoothing** (`D`) | The brush follows the pointer on a string, so lines come out steadier and small wobbles are left out. The percentage is how long the string is. While you draw, the ring shows where the brush is, with the string to the pointer; let go, and the stroke goes on to where you are. |

The line under them shows the pen's pressure as you paint, so you can see the tablet is being read. Turn the pen round and its **eraser end** rubs paint out, without changing your brush.

**Leaning the pen:** set **Turns** to **With the pen** (Paint tab → **Tip**) and a flat brush or a picture points where your pen leans. With **Bristle** and **Dry brush**, lean a tablet pen well over to one side of the stroke: the bristles on that side press down, and those on the other lift off. Held as for writing, the pen paints as if upright. (It needs a tablet that tells how the pen leans.)

**Straight lines** with a pen go from as wide as you pressed at the last stroke's end to as wide as you press now. See [Straight lines](#straight-lines).

## Straight lines

Freehand lines wobble. For the edge of a plank, a scratch along a blade or a painted stripe, let the app draw the line between two places.

1. Paint a dot or a stroke with any brush. Its end is where the line will begin.
2. Hold `Shift` and move the mouse. The line shows **as the brush will paint it**, with a thin line to the mouse. Nothing is painted yet.
3. Click to paint it. Keep `Shift` held and click again, and the next line goes on from there. Or keep the button down to carry on by hand.

The end is kept as a place **on the model**. So you can turn, move or zoom the view, then hold `Shift` and go on from the same place. The line goes over the surface between the two, as you see them.

**Level, upright or 45°:** hold `Ctrl + Shift` instead. The line then goes the nearest of those ways, and a word beside the mouse says which. They go by the **object**, not the screen: on a door you see from the side, an upright line runs along its planks. On a side that faces up or down they are called *Along* and *Across*. In the UV Editor they go by the texture.

When a line can't be painted, nothing is, and the status bar says why: the last stroke's end is hidden from here, or the mouse is over another object or beside the model.

A line with a very big brush on a 4K texture may show a moment after the mouse, and with a slightly rough edge until the mouse stands still. What you click is always the clean one.

## Clean shapes

Planks, panels, iron bands, rivets, badges and stripes have edges a hand can't draw evenly. The **Shapes** tool paints them for you, clean at any texture size.

1. In Paint mode, click **Shapes** in the tool row, and choose which one at the top left of the view (or in the **Paint** tab):
   - **Rectangle** and **Ellipse**: drag from corner to corner.
   - **Polygon**: click its corners one by one. Click the first again, or press `Enter`, to close it. `Backspace` takes the last corner back.
   - **Lasso**: draw round it freehand, and let go.
2. The shape now **waits**, shown as the paint it will be. Drag it to move it, a square handle to size it, the round one above it to turn it. You can turn the view too: it stays where you put it.
3. Press `Enter` (or **Lay it**) to paint it. `Esc` (or **Drop it**) takes it away.

Laying it is one undo step.

The **Paint** tab's settings change the shape that waits as well:

| Setting | What it does |
|---|---|
| **Paint** | **Filled** with the brush's colour; its **Outline**, drawn with your brush, so its size, tip and hardness count; or **Both**: filled with the brush's colour, the outline in the second colour (the square behind the first). |
| **Corners** | How round a rectangle's corners are. |
| **Soft edge** | How far in from its edge the fill fades out. 0% is a clean edge. |
| **From the middle** | The shape grows evenly round where you press. |
| **Even sides** | A square or a circle. |
| **Copies** | How many in a row, evenly spaced: rivets on a band, planks on a door. `Ctrl` + wheel changes it too. Drag the last one (the diamond) to where the row should end; after that, more copies lie closer instead of making the row longer. |
| **Erase** | Takes paint away in the shape instead. |

**On the model, a shape is cast from your view**, like a slide on a wall: what you see is where it lands, over edges and seams. So look straight at a wall before you draw a door on it. Seen aslant, a rectangle on the screen isn't a rectangle on the wall. In the **UV Editor** the shape lies flat on the texture.

Shapes go where a stroke would: on the chosen layer or its mask, with the realism channels, mirrored when [mirror painting](#mirror-painting) is on. Only what you can see is painted, unless the brush's **Paint through** is on. They work on textures, not on [vertex colours](#vertex-colours).

> **Try it:** a plank door. Draw one plank with **Both** and a darker second colour, set **Copies** to 5 and drag the last one to the door's other side. Two rectangles make the iron bands, a small ellipse with 6 copies their rivets.

## Mirror painting

Most things are symmetrical: a face, a body, a car, a shield. **Mirror painting** paints the other side for you: every dab you paint lands on the opposite side of the object as well, reflected, so the two sides match exactly and you paint half as much.

1. In Paint mode, press `L` (or click the mirror switch on the brush bar).
2. Choose the axis with the small arrow beside it: **X** (left and right, the usual one), **Y** (front and back) or **Z** (up and down). These are the object's own axes; the mirror stands at its [pivot](concepts.md#objects-and-scenes), just like the [live mirror](symmetry.md), and moves and turns with the object.
3. Paint. A dashed ring shows where the other dab will land.

The other side is painted even when you can't see it, such as the back of the object when the mirror is set to front and back. The app paints it as if a camera stood in the mirror image of yours, so tips, pressure, projection's picture and the hidden-parts rule work the same on both sides. If the shape isn't quite symmetrical, the paint still lands on its surface, where the reflected brush meets it.

The polygon fill tool (`4`) fills the mirrored polygon too. **Smudge and clone don't mirror**: they carry colour from one place, which would drag the first side's colour across.

**In the UV Editor**, mirror painting flips left and right across the middle of the texture instead, whatever the axis. That suits UVs laid out symmetrically, such as a face unwrapped with its nose on the middle line.

> **Tip:** an object made with [Symmetry](symmetry.md) whose two halves share their UVs shows the paint on both halves anyway; mirror painting is for shapes modelled whole, or with their own UVs on each side.

## Choosing colours

The **colour picker** opens when you click the colour square on the brush bar. Hand-painted textures live on colour choices, so it has a few helpers.

- **Wheel:** drag round the ring to choose the hue, and in the square for how strong (left to right) and how light (bottom to top). **Sliders** shows hue, saturation and value as sliders instead.
- **New** over **Before**: the colour you're choosing over the one you last painted with. Click **Before** to go back to it.
- **Lightness:** how light the colour looks, ignoring its hue: a *value check*. A model reads well when its lit and shaded parts differ in lightness, not only in hue: a blue shadow on orange wood should still be darker.
- **Pick (P):** press `P` with the mouse over the model or the UV Editor to take the colour shown there (the painting mixed over the material's colour, averaged over a few pixels so one speck doesn't decide). Or click **Pick (P)**, then click where to pick.
- **Any colour on any screen** (Windows): hold down **Pick (P)** or the eyedropper button in the tool row, **drag** to any spot, a web page, a photo in another program, another monitor, and **let go**. A small patch in the app's window shows the colour under the mouse as you go. **Esc** takes none. The other program isn't clicked.
- **A layer's colour** (a fill's colour, a gradient's ends, a light's colours) opens the same picker, with **Pick (P)** too: click it, then click on the model or the UV Editor, and the colour there goes to that layer, not to the brush. **Before** is the colour the layer had when you opened it.
- **Hex** and **R G B:** type a colour (`#E3AA66`, or `#FA6`), or copy it with **Copy**.

### A reference picture

Keep concept art, a photo or a colour sheet beside the model while you paint:

1. Click **Show** at the bottom of the view, then **Reference picture…**, and choose a picture (PNG, JPEG, TGA or BMP).
2. It lies in a corner of the view. **Click** on it to take the colour there; `P` with the mouse over it does the same.
3. **Drag** it to move it to another corner. Drag its **inner corner**, the one towards the middle of the view, to size it.
4. The small **×** puts it away. **Show → Reference picture** brings it back.

![A reference picture in the lower right corner of the view, with its cream colour taken up as the brush's](../screenshots/2026-12-28-reference-and-mask.png)

**Another reference picture…** in the same list swaps it, and **Remove the reference picture** takes it out of the project.

The picture is saved in your project, so it's there next time and on another computer. It is never part of an export. Pictures over 2048 pixels are kept smaller.

You can't paint on what lies behind it: drag it to another corner, or put it away for a moment.

### Colours in the shelf

The shelf under the views has five tabs at its top left: **Brushes** (the brush cards, see [Choosing a brush](#choosing-a-brush)), **Colours**, **Materials**, **Smart masks** and **Stencils** (see [Materials, smart masks and stencils in the shelf](#materials-smart-masks-and-stencils-in-the-shelf)). Keeping colours there, beside the brushes, means you can pick one with a single click without opening anything.

- **Used lately:** the colours you've painted with, newest first, up to 16. They fill in by themselves as you paint and are kept when you close the app, so a colour you mixed an hour ago is still a click away.
- **Palette:** colours you keep with the project. **+** adds the brush's colour (making a palette if there's none); right click a colour for a small menu that uses it or takes it out. The list beside it chooses one of the project's palettes, adds one of the **Starter palettes** (Warm wood, Stone and earth, Metal and rust, Foliage, and Warm light, cool shade: a few colours that sit well together, copied into the project so you can change them), makes a **New palette**, **Import palette…** or **Export palette…** as a GIMP palette file (`.gpl`, which Krita, GIMP, Inkscape and Aseprite read and write too), or **Delete palette**.

  Each change is one undo step. Material graphs can colour with these palettes too: the **Palette map** box ([Material boxes](material-boxes.md#colour)) follows a palette's colours, so changing a colour here changes every material using it.
- **Click** a colour to paint with it. **Double-click** it to paint with it and open the colour picker on the brush bar, to change it a little (a darker shade for a shadow, say). If the eraser or an effect brush was in use, the paint brush takes over, as only it paints a colour.

## Filling polygons

The **polygon fill** tool (`4`, as in Substance Painter) fills whole parts of the shape in one click instead of painting them: fast, with clean edges along the polygons. Under the mouse it shows a small cross rather than the brush's circle, since it fills whole polygons whatever the brush's size. The **Paint** tab shows **Polygon fill** with its settings:

- **Fill:** what a click fills: the **Polygon** under the mouse, its whole **UV piece**, or every polygon of its **Material**.
- **Erase:** take paint away instead of filling. Picking the fill tool always starts with this off, even straight after the eraser, so a click fills.

It fills with the colour of the colour square on the brush bar.

Click on the model, or inside a piece in the UV Editor. Drag to fill each part you pass over; the whole drag is one undo step. Press `1` to go back to the brush.

## Paint layers

Like layers in Photoshop or Substance Painter, layers let you keep parts of the painting apart: a base colour, shading on top, details on top of that. You can change or hide one without touching the others. The **Paint layers** panel (at the top right of the Paint layout) shows the layers of one material's texture set, **top first**, as paint programs list them.

- **Material:** which material's layers are shown: the selected objects' materials. Painting on a material shows its layers.
- **The list:** each layer on a row with its **eye** (click to hide or show it; `Alt` + click to [show only that layer](#showing-only-one-layer)); a **small picture** of what it holds (what's painted on it, over a dark checker where it's clear; a fill's colour; stacked squares for a group, with an arrow before them to open or close it); its **mask's picture** beside it if it has one (white shows the layer, black hides it); its **name**, with **what kind** of layer it is under it (Paint, Fill, Gradient, Colour change, Group, and "mask", "clipped" or "locked" when it is so); and on the right its **blend mode** over its **opacity**.

  The pictures change as you paint, so you can find a layer at a glance, as in Photoshop or Substance Painter. Layers inside a group are indented, and **↳** marks a clipped layer.

  **Click a layer to choose it:** the brush paints on the chosen layer.

  **Drag a layer** to [move it](#moving-layers).
- **Name, Opacity, Blend, Clip to the layer below, Lock see-through part** (paint layers), **Mask** and (for a fill) **Colour**, under the list, change the chosen layer. They sit under it so that choosing a layer never moves the list under your mouse.

Under the list are the three buttons you use most, **+ Paint**, **+ Fill** and **+ Group**, and **···** with the rest: the other kinds of layer (+ Gradient, + Light and shade, + Edge highlight, + Material, + Colour change, + Dirt, + Wear, + Rust, + Graph fill, + Picture… and + Decal…), what you can do to the chosen layer (show only it, move, copy, merge, group, delete), the **Realism channels** switch and the **Presets**.

Keeping the rarer ones in one menu leaves the panel short, so the list and the brush's settings both fit on the screen. The menu opens beside the panel, so you see the list change. An entry you can't use now is greyed; point at it to read why. All of it is in [command search](command-search.md) too: press `Space` and type *edge highlight* or *smart mask*.

The layer list and the chosen layer's settings under it scroll separately: a long list scrolls in its own box (up to about half the panel), and the settings have the rest of the panel, so tuning a sun, gradient or mask doesn't push the list away. When the panel is too short for both (a smaller screen, or the panel dragged smaller), the whole panel scrolls as one instead, so every setting can still be reached: scroll down past the list to the chosen layer's settings.

A layer name too long for its row ends in "…"; point at the row to read all of it.

| Button | What it does |
|---|---|
| **+ Paint** | A new, empty paint layer above the chosen one. |
| **+ Fill** | A **fill layer** above the chosen one: one colour over the whole texture. On its own it covers everything; clip it to the layer below to colour only what that layer covers, or give it a [mask](#masks). |
| **+ Group** | A new empty group above the chosen layer. Drag layers onto it to put them in. |
| **+ Colour change** (in ···) | A layer that changes the colours under it: warmer, stronger, darker, or one colour into another. See [Changing colours at the end](#changing-colours-at-the-end). |
| **+ Picture…** (in ···) | Brings in a picture file as a new layer above the chosen one, stretched over the whole texture. See [Bringing in a picture](#bringing-in-a-picture). |
| **+ Decal…** (in ···) | Lays a picture on the model like a sticker, which you can still move, turn and size. See [Decals](#decals-stickers-you-can-still-move). |
| **Show only this layer** (in ···) | Hides the others for now. See [Showing only one layer](#showing-only-one-layer). |
| **Up**, **Down** (in ···) | Move the chosen layer one place: past the one beside it, into an open group, or out of its own. The menu stays open, so you can click again. |
| **Duplicate** (in ···) | A copy of the chosen layer just above it. |
| **Copy to material** (in ···) | A copy on top of another material's layers, for the same look on a sword's blade and its hilt. Paint and painted masks land at the same places of the texture, so they fit best where the two materials' UVs are alike; gradients, smart masks and other made layers are made again on that material's shapes, and a decal becomes plain paint. |
| **Merge down** (in ···) | Mixes the chosen layer into the one under it, as you see them, into one paint layer. The result can't be split again (Ctrl + Z can undo it).<br><br>Where one layer can't look like the two did, the app says in one line what will look different, and you choose **Merge anyway** or **Cancel**. That happens mostly when the layer under it has a blend mode, or is see-through in places.<br><br>(**Why:** a blend mode belongs to the whole layer, so paint merged into one that multiplies multiplies too. Merging that one down first often solves it.)<br><br>It's greyed out with no layer under it, or a colour change there, which holds no paint. |
| **Group** / **Ungroup** (in ···) | Puts the chosen layer in a new group, or takes a group's layers out and removes the group. |
| **Delete** (in ···, or the `Delete` key) | Removes the chosen layer; with its mask chosen, the mask first. A material keeps at least one paint layer. The key never deletes the model on this page. |

**Blend modes** decide how a layer's colour mixes with what's under it ([Blend mode](concepts.md#blend-mode)). The list keeps those that do alike together:

| Blend | What it does |
|---|---|
| **Normal** | Covers what's under it. |
| **Darken** | Shows only where it is darker than what's under it. |
| **Multiply** | Darkens: good for shadows and dirt (white does nothing). |
| **Subtract** | Takes its colour away. |
| **Lighten** | Shows only where it is lighter than what's under it. |
| **Screen** | Lightens: good for highlights and glow (black does nothing). |
| **Colour dodge** | Burns bright, for strong light and glints (black does nothing). Keep the opacity low. |
| **Add** | Adds its colour. |
| **Overlay** | Adds contrast: darker darks, lighter lights. |
| **Soft light** | A gentler Overlay (half grey does nothing): good for a last pass of light and shade over a finished painting. |
| **Colour** | Tints, keeping the shading under it. |
| **Hue** | Changes only the hue. |

Where nothing is under a layer, its own colour shows, whatever the mode.

**Clip to the layer below** makes a layer show only where the layer under it is painted. Paint a shape on one layer, add a layer above it clipped to it, and you can shade, tint or pattern the shape with big loose strokes without going over its edges. A clipped layer follows the nearest unclipped layer under it, and hides when that layer is hidden. The same goes for its roughness, metal, glow and height.

A **group** mixes its own layers first, then lays the result on as one layer, with the group's own opacity and blend mode: handy to dim, hide or move a whole set of layers at once. Groups can hold groups.

**Lock see-through part** keeps strokes to what is painted on the layer already: they change its colours, and nothing lands beside it. Soft edges stay as soft as they were. Use it to shade or recolour a painted detail without going round its edges; clipping does the same with a layer of its own. Fills keep to it as well, and the eraser does nothing while it's on. A layer's roughness, metal, glow and height each keep to their own paint, so unlock it to lay the first of them. The mask isn't locked.

Every change in the panel is one step to undo (a slider's drag or typing a name counts as one).

### Moving layers

What lies on top covers what is under it, so you often want a layer higher or lower, or several of them together in a group.

- **Drag a layer** by its row. A line shows where it will land when you let go. Drag it onto the middle of a **group**, and the group lights up: the layer goes in, on top of the others there.
- **Out of a group:** drag it over a layer outside the group. Under a group's last layer, the line shows whether it stays in: it starts further right when it does. Move the mouse to the left to come out.
- **A group** moves with everything in it, and groups can go into groups.
- **A long list** scrolls while you hold the layer near its top or bottom.
- **Changed your mind?** Press `Esc`, or let go anywhere outside the list: nothing changes.

It is one step to undo. **Up** and **Down** in **···** do the same one place at a time.

### Showing only one layer

`Alt` + click a layer's **eye** (or **···** → **Show only this layer**) to see that layer alone: to find out what it adds, to clean it up, or to paint on it without the others in the way. Do the same again, click any eye, or click **Show all** under the list, and all of them are back as they were.

It is only a way of looking. The painting isn't changed: saving and exports still have every layer, there's nothing to undo, and it ends when you close the project. While it's on, the panel says *Only … is shown*. A layer clipped to the one below still keeps to its shape, and a colour you pick is the one you see.

**Nothing is painted where you couldn't see it.** With another layer chosen than the one shown, or one whose eye is off, a stroke does nothing and the status bar says why.


### Materials, smart masks and stencils in the shelf

The shelf's other three tabs put the things you add most often a click away, as cards like the brushes, so you don't have to look for them in a menu.

- **Materials:** Brushed metal, Wood, Stone and Paint coat. Click one to add a [material layer](#material-layers) of it above the chosen layer, the same as **···** → **+ Material** and then choosing that material. After them come the project's own [material graphs](material-graphs.md), each with the graph mark (two boxes and a wire); click one to add a [graph fill](#graph-fills) running it. A small green dot on a card means the graph follows the model (a [smart material](concepts.md#smart-material)).
- **Smart masks:** Edges, Cavities, Facing up, Height, Wear, Dirt and Rust. Click one to give the **chosen layer** that [smart mask](#smart-masks): one it has already changes to the new kind (its **Invert** stays as you set it), but a mask you painted by hand is never replaced, so you don't lose that painting (the status bar says to remove it first). The quickest way to put a colour only on the edges, in the creases or on top. With no layer yet, it adds a grey fill shown through the mask. Pointing at a card says where the mask shows.
- **Stencils:** the picture over the views. **Choose…** picks a picture file. Then its own card paints its colours with the projection brush (`3`), **Paint through it** makes it a [stencil](#stencils), and **Lay as a decal** puts it on the model as a [decal](#decals-stickers-you-can-still-move).

Each click is one step to undo.

### Starting layouts

Most painted models start with the same few layers. While a material has no layers yet, the panel offers **Start with a layout**:

- **Hand-painted:** a **Base colour** fill (the material's colour), a **Colours** layer for your painting, **Light and shade**, an **Edge highlight**, and a **Details** layer on top. **Colours** is chosen to start with, so what you paint or fill there stays shaded by the light and lit at the edges, as hand-painted colour should; paint small details that shouldn't be shaded (highlights, glints, markings) on **Details**. A quick start for stylised, painterly textures.
- **Realistic:** with the [realism channels](#realism-channels) on, and the view switched to the **Realistic** [preview](#previewing-your-painting) so you see its roughness and metal: a **Base colour** (fairly rough, not metal), **Cavity dirt** (dark, rougher colour in the creases, with a cavity [smart mask](#smart-masks)), **Edge wear** (a lighter, smoother colour along worn edges), **Dust** (fully rough, on what faces up), and a **Paint** layer on top.

Each layer is an ordinary layer: change its colour, opacity or mask, hide it with its eye, or delete it. The whole start is one undo step.

### Presets

A **preset** keeps a look or your brushes in a small file, so you can use it in other projects, on another computer, or share it. The **Presets** part of the Paint layers panel's **···** menu has:

- **Save style…** keeps the chosen layer, or the chosen group with everything in it. Put the layers of a look (say, moss: a green fill with a facing-up mask, and a darker one in the cavities) in a group to keep them together.
- **Save material…** keeps the material's colour and all its layers.
- **Load preset…** reads a preset file. A style is added above the chosen layer; a material replaces this material's colour and layers; brushes join your own. Each is one undo step.

The shelf has **Save…** and **Load…**, beside **+**, for your own brushes.

Presets keep **recipes, not pixels** ([paint preset](concepts.md#uvs-and-texturing)): fill colours, gradients, light and shade, blend modes, opacity and [smart masks](#smart-masks) come with them and are made again on the model you load them onto, at its texture size. What you painted by hand doesn't come along, because it was painted for one model's [UVs](concepts.md#uvs-and-texturing). Preset files end in `.paintpreset`; they are plain text you can open in any text editor.

### Gradient fills

A gradient runs from one colour to another along the object: the quickest way to give a hand-painted shape its form, since light usually comes from above (darker low, lighter high).

1. In the Paint layers panel, click **···**, then **+ Gradient**. A gradient layer appears above the chosen one. It's set to **Multiply** and runs from a cool dark at the bottom of each object to white at the top, so it darkens the colours under it towards the ground and leaves the top as it is, instead of covering them.
2. In its settings, change:
   - **From** and **To**: the colours at the low and high ends;
   - **Along**: bottom to top (Z), left to right (X) or front to back (Y), along the object's own axes;
   - **Starts** and **Ends**: where along the object the change happens (set them close together for a sharp line, such as a painted band);
   - **Across**: **each object** (standard), **each part** (each piece not joined to the rest, such as every plank of a crate made as one object) or **each UV piece**, each from its own low side to its own high side.
3. Lower its **opacity** or set its **blend** to Multiply or Overlay to lay it over your colours rather than cover them.

The gradient is made from its settings on the shape, so it stays even across every UV piece and stays right as you keep modelling. You can't paint into it: a stroke with the gradient chosen goes on a new layer above it. Each object sharing the material gets the gradient from its own bottom to its own top.

### Material layers

A **material layer** is a ready-made material laid over the whole object: **Brushed metal**, **Wood**, **Stone** or a **Paint coat**. Click **···**, then **+ Material**, in the Paint layers panel, then in its settings:

- **Material:** which one. Each comes with colours and settings that suit it.
- **Colour** and **Second colour:** the main colour and the colour of its pattern (the streaks, the rings, the specks).
- **Scale:** how big the pattern is, in centimetres per repeat.
- **Sharpness:** how the pattern from each side meets at corners. Low blends the sides together; high keeps each side clean.
- **Roughness** and **Metal** (with the [realism channels](#realism-channels)): the material's own; the pattern varies the roughness a little.
- **New pattern:** the same material with a different pattern.

**Why it needs no UVs:** the pattern is laid on from three sides of the object, along X, Y and Z, like slides projected onto it from the front, the side and above. Each spot takes the projection it faces most, so the pattern doesn't stretch and doesn't show the UV seams. It is made again whenever you change the shape.

Like any layer it takes a mask, opacity and a blend mode. A typical realistic start: a material layer, then **+ Dirt**, **+ Wear** or **+ Rust** above it, then hand-painted details on top.

### Graph fills

A **graph fill** is a layer made by one of the project's [material graphs](material-graphs.md), worked out on the model you are painting. Use one to lay a material you built in the Material mode (stone tiles, planks, mossy rock) over the model at its real size, or as a [smart material](concepts.md#smart-material): a graph that uses the model's own shape, so moss gathers in **its** crevices and **its** edges catch the light.

1. Make a graph in the **Material** mode (see [Material graphs](material-graphs.md)).
2. In Paint mode, click **···** → **+ Graph fill** in the Paint layers panel and choose the graph, or click its card in the shelf's **Materials** tab. The new layer shows the graph mark in its picture, and **Graph fill** under its name.
3. The layer is made on the model on its own, in the background ("Making it on the model…" under its settings); you can keep working meanwhile.

A material can also be made by a graph without opening Paint mode at all: **Give to the selected shapes** in the Material mode, or **Graph…** in Attributes → Materials ([Material graphs](material-graphs.md#giving-the-material-to-a-shape)). That makes the material's textures one graph fill layer, which you can paint over here.

In its settings, under the usual name, opacity, blend mode and clipping:

- **The graph's name** and **Open in the graph**, which switches to the Material mode with that graph open. Change it there; when you let go of a change, every layer using the graph is made again.
- **Tiling:** how many times more often the material repeats on the model than at its real-world size: **×4** makes it four times smaller, **×½** twice as big (it snaps to the doublings; click the number to type one; **↺** goes back to ×1). The graph doesn't change, so two layers can use one graph at two sizes. Only the repeating parts change: whatever follows the model stays where it is on it. See [Changing a material's size](material-graphs.md#changing-a-materials-size).
- **Variation:** which of the graph's [variations](material-graphs.md#variations-and-the-dice) (its named looks: Clean, Mossy, Ruined…) the layer shows, or **As the graph is**. It appears once the graph has a variation. Picking one is a step to undo; the shown settings below then start from that variation's values. Two layers can use one graph with two looks this way. If the variation is deleted from the graph, the layer shows the graph as it is and says so.
- **Pixel art** (a graph ending in a **Pixelate** box): how its big pixels land on this texture, for example *32 pixels a repeat, laid 2 times across this 1024-pixel texture: about 16 texels a pixel*, and the texture size that would give exactly one texel a pixel. It is laid crisp either way; see [Pixel-art materials](material-graphs.md#pixel-art-materials).
- **Follows the model:** which boxes in the graph read the model's maps (Curvature, Occlusion, Position, Thickness, Facing up, and the weathering boxes: Dirt, Rust, Edge wear, Dust, Water streaks), or that it doesn't use the model and lays the same material everywhere.
- **The graph's shown settings:** the settings the graph shows in the painter (chosen in the Material mode, under **Shown in the painter**), each set this layer's own way. **↺** puts one back to the graph's own value. Changing them doesn't change the graph, so two layers can use the same graph with different colours or sizes.

**How it is laid on:** at the graph's [real-world size](concepts.md#real-world-size) times its [Tiling](concepts.md#tiling), by the model's [UVs](concepts.md#uvs-and-texturing), exactly as the Material mode's preview lays it on the model, so the two agree. The boxes **From the model** and the **Weathering** boxes read maps baked from the model ([curvature, occlusion, thickness, which way it faces, where on it](#bakes)), the same maps the Bake maps button makes, so they follow its UVs too.

**It stays up to date:** a graph fill remembers what its pixels were made from. Change the graph, its shown settings, its Tiling, the variation it shows (or that variation), the model's shape or UVs, or the texture size, and it is made again; with the [realism channels](#realism-channels) on it brings its roughness, metal and height too. One undo takes back a change and the pixels it made together. Like a material layer, you can't paint into it (a stroke goes on a new layer above), and like any layer it takes a mask, opacity and a blend mode, and goes out with the [texture export](#getting-your-textures-into-the-game).

When it can't be made (say its graph has no **Material out** yet), its settings say why in red, and the layer keeps the pixels it had. **Open in the graph** shows the box that can't run, marked, with ways to fix it. If its graph is deleted from the project, the layer keeps its last pixels and says so.

### Light and shade

Hand-painted textures carry their own light: the parts facing the sun are lighter and warmer, the parts turned away darker and cooler. **+ Light and shade** works that out for you from a sun direction, as a starting point to paint over.

1. In the Paint layers panel, click **···**, then **+ Light and shade**. A layer appears above the chosen one: warm light on the sides facing the sun (high, from the front left to start with), cool blue shade on the others, and shadows where one part of the object blocks the sun from another.
2. In its settings, change:
   - **Sun around:** which side the sun comes from (0° the right, 90° the back, 180° the left, 270° the front);
   - **Sun height:** how high it is (90° straight overhead);
   - **Light** and **Shade:** the two colours. Warm light with cool shade is the classic painter's choice, because sunlight is yellowish and shadows are lit by the blue sky;
   - **Warm and cool:** how much of that colour: 0% gives plain greys of the same lightness, 100% the colours as chosen;
   - **Softness:** low for a hard line between light and shade (a cartoon look), high for a gentle fade;
   - **Cast shadows:** untick for light and shade without shadows.
3. It starts as **Overlay** at **60%**, so it lightens and darkens your colours instead of covering them. Change its blend and opacity like any layer.

**Don't want lighting while you paint?** Click the layer's eye to hide it; show it again whenever you like. It's made from its settings on the shape, so it stays right as you keep modelling, and you can't paint into it: a stroke with it chosen goes on a new layer above it.

**On a big texture it takes a few seconds,** as do gradients, smart masks and material layers. They're made in the background: the layer shows what it had until the new one is ready, and the right end of the status bar shows how far it is, with **Stop**. You can paint on other layers meanwhile.

**Round shapes shade smoothly.** Light and shade follows the model's [smoothing](concepts.md#shading-and-normals), the same as the 3D view: a cylinder or a sphere gets a smooth turn from light to shade, not one flat band per side. Edges you've made hard (or that are sharper than the object's smoothing angle) keep a crisp change.

**Why bake light into the texture?** Many stylised games use little or no real-time lighting, so the texture has to show where light falls. Real lights in the game won't move this light and shade: that's what keeps the hand-painted look the same everywhere.

### Masks

A **mask** decides where a layer shows, without changing the layer itself: white shows it, black hides it, grey shows it partly. You can change your mind later by painting the mask again, which you can't do once paint is erased.

1. Choose a layer. Among its settings under the list, click **Add mask**, then **Add white mask** (all of the layer shows to start with) or **Add black mask** (none shows).
2. The mask appears as a small square at the end of the layer's row, outlined while it's chosen: the brush and the polygon fill now paint the **mask**, not the layer. Paint **white** to show the layer, **black** to hide it (the brush colour's lightness counts). Erasing on a mask takes it back to white or black as it started.
3. Click the layer's name to paint on the layer again, or the mask square to go back to the mask.

**Invert mask** swaps what shows and hides; **Remove**, beside it, takes the mask away.

A quick way to colour parts of a model, as in Substance Painter: **+ Fill** with the colour you want, **Add mask** → **Add black mask**, then press `4` and click the polygons (or pieces) to colour with white.

### Smart masks

A **smart mask** is a mask the app makes from the shape, instead of you painting it: the quickest way to get worn edges, dirt in the creases, or dust and moss on top. It's the same idea as Substance Painter's smart masks.

1. Choose the layer that should show only in some places: a **+ Fill** of light metal for worn edges, say, or a dark brown fill for dirt.
2. Among its settings, click **Add mask**, then **Add smart mask** (or click a card in the shelf's **Smart masks** tab). The layer now shows only along the object's outer edges.
3. In its settings, choose what it picks out:
   - **Edges:** outer edges, where paint wears and chips.
   - **Cavities:** inner edges and creases, where dirt gathers.
   - **Facing up:** surfaces facing up, where dust, snow and moss settle.
   - **Height:** everything above a height on the object, for a tide line or a fade toward the top.
   - **Wear:** outer edges broken into chips and scratches, where paint has worn off.
   - **Dirt:** creases and the lower part of the object, as if grime splashed up from the ground.
   - **Rust:** blotches spreading from edges and creases, with streaks running down the sides.
4. Then shape it:
   - **Width** (edges, cavities and wear), **Reach** (facing up: how far from straight up still counts; dirt: how far up from the bottom), **Level** (height: where it starts, 0% at the bottom of each object) or **Spread** (rust: how far it creeps);
   - **Softness:** a crisp line or a long fade;
   - **Noise** and **Noise size:** break the border up so it looks worn rather than drawn with a ruler;
   - **New pattern:** a different noise pattern with the same settings.

The mask is made from its settings on the shape, so it stays right as you keep modelling, with no seams between UV pieces. **Invert mask** shows the layer everywhere *except* those places (clean edges on a dirty object, say).

**Touching it up by hand.** One highlight too many, or one missing? Click the mask's small picture in the list, so that it is outlined, and paint: **white** shows the layer, **black** hides it. The **eraser** (`2`) takes a touch-up away, and what the app made shows again. Your touch-ups stay when you change the mask's settings, go on modelling or unwrap again. **Clear touch-ups**, under the mask's settings, takes them all away. (To paint on the layer instead, click its name first.)

**Why edges and cavities?** They come from the shape's [curvature](concepts.md#uvs-and-texturing): where the surface turns outward (an edge that gets knocked) or inward (a crease that collects dirt). They follow the model's [smoothing](concepts.md#shading-and-normals): the edges between the sides of a smooth cylinder or sphere aren't edges here (unless sharper than 60°), so you don't get stripes down a round shape, while its rims and any hard edges are. On a very low-poly shape the bands are wide and soft; a [bevel](bevel.md) on the edges you want worn gives a crisper result.

**Ready-made dirt, wear and rust.** With the [realism channels](#realism-channels) on, the panel's **···** menu has **+ Dirt**, **+ Wear** and **+ Rust** (greyed without them, as they lay roughness and metal): each a fill layer of the usual colour, roughness and metal (rough dark grime; bare, shiny metal; rough orange-brown rust) shown through its smart mask. Put **+ Wear** above the paint it should wear through. Change any of it in the layer's settings.

### Changing colours at the end

A **Colour change** layer changes the colours of what lies under it, and never the paint itself. It's for the last day: all the wood a little warmer, the shadows deeper, the red cloth blue after all. Hide it with its eye and your painting is as you painted it.

![A painted chest as it is, with only its wood warmer, with its red cloth turned blue, and with the look Night](../screenshots/2026-12-27-colour-change.png)

1. Choose the layer to put it above (the top one, to change everything). Click **···**, then **+ Colour change**. Nothing looks different yet: everything stands in the middle.
2. Under **Look**, choose one to start from (**Warmer**, **Cooler**, **Stronger**, **Faded**, **Darker shadows** or **Night**), or go straight to the sliders. A look only sets the sliders, so you can go on from there.
3. Click its **eye** to compare before and after. Its **Opacity** says how much of it you want.

**What it changes** stands in a line above its settings:

- **Every layer under it,** if it isn't clipped. In a group, those under it in that group.
- **One layer only:** put it right above that layer and tick **Clip to the layer below**.
- **Only in some places:** give it a [mask](#masks). A smart mask works too: Darker shadows with a **Cavities** mask deepens the creases alone.

| Slider | What it does |
|---|---|
| **Hue** | Turns every colour round the colour wheel. 180° is the opposite colour. |
| **Saturation** | Stronger or weaker colours. -100% is grey. |
| **Lightness** | Lighter or darker. Black and white stay. |
| **Contrast** | Light and dark further apart, or closer together. |
| **Warmth** | Towards orange, or towards blue under 0, as light as before. |
| **Dark parts**, **Light parts** | Only the dark, or only the light parts, lighter or darker. |

**All to the middle** puts every slider back to 0. The sliders never make two shades into one, so your brushwork stays even at their ends. Small numbers do a lot: 10 to 20% is often enough.

**One colour becomes another.** Click **+ Pick on the model**, then click the colour on the model or in the UV Editor. The colour appears with an arrow to another, and a colour picker opens: choose what it should become. Its lighter and darker shades go along, so folds stay folds. **How near** says how alike a colour has to be to go along: raise it if some shades stay behind, lower it if something else changes too. A layer can change four colours; click a pair's colours to change them, or **×** to leave that colour as it was.

**Dark to light becomes these colours** repaints the whole range: the darkest parts take the first colour, the lightest the last. Use it for a sepia look, a sunset, or to pull a painting of many colours into one scheme. Lower the layer's opacity to let the old colours through.

**Painting under one:** the brush lays the colour you choose, and the Colour change makes it look different on the model. The Paint tab shows both, and the status bar says so at your first stroke. `P` picks the colour you see. To paint with the colour as it is, hide the Colour change while you paint, or paint on a layer above it.

It changes colour and nothing else: with the [realism channels](#realism-channels), roughness, metal, glow and height stay as they are. Where nothing is painted, the material's own colour shows, unchanged.

### Edge highlights

Hand-painted textures often run a thin, light line along a shape's outer edges, where the light catches them. It makes the form read clearly, even from far away.

1. Choose the top layer, click **···**, then **+ Edge highlight**. A layer called *Edge highlight* appears with a light line along every outer edge (its **Width** starts at 40%, wide enough to see on a whole model; narrow it for a finer line).
2. It uses the **Screen** blend, which only lightens: a red edge turns light red, a blue one light blue, so one highlight suits every colour.
3. To change it:
   - the **colour** and **opacity** are in the layer's settings (a warmer colour for a sunny look);
   - the **Width**, **Softness** and **Noise** are in its smart mask's settings (see [Smart masks](#smart-masks)): wider for chunky, cartoon-like edges, more noise for worn ones.

For the opposite, dark lines in the creases, set its smart mask to **Cavities**, its colour to a dark brown and its blend to **Multiply**.

## Previewing your painting

The same texture looks different under different light, and a game may not light it the way the viewport does. While the model shows its painting (**Display → Surface → Painted**, as in Paint mode), click the shading button at the bottom left of the viewport (on the Paint page, **Lit** in the tool row; or open **Display**) and choose a **Paint preview**:

| Preview | What it shows | When to use it |
|---|---|---|
| **Lit** | The viewport's soft studio light (standard). The view's [look](viewport-display.md#the-viewports-look) (Settings → Viewport → Look) shades it too: Dusk warms it a little, for example. Use **Unlit** to judge colours exactly. | Everyday painting. |
| **Unlit** | The painting's own colours, no light at all. | Hand-painted games mostly show textures unlit: this is what the player sees. Check your painted light and shade here. |
| **Toon** | A lit side and a cooler shaded side with a hard line between, and a thin rim of light around the outline. | Cartoon (cel-shaded) games. |
| **Godot** | Close to how Godot lights it as standard: a sun, the sky's light and its [tone mapping](concepts.md#uvs-and-texturing). | A quick idea of the model in Godot. Your scene's own lights will still change it a little. |
| **Godot toon** | Godot's look with its own toon shading (a material's *Diffuse Mode* set to *Toon*): the sun's light in a soft step. | Toon games made in Godot. |
| **Value check** | The painting in greys. | Checking [values](concepts.md#uvs-and-texturing): parts that should stand apart need different lightness, not just different colours. |
| **Squint** | The painting blurred. | Seeing only the big shapes and colours, as from across a room or far away in a game. |
| **Realistic** | Lit the way game engines light realistic materials: a sun, the light from all round and reflections, with the [roughness, metal and glow](#realism-channels) you painted. Under it: **Turn the light** moves the sun round the model; **Environment** picks what surrounds the model and what shiny surfaces reflect (**Studio lights**, a dark room with big soft lights that shows metal and gloss most clearly; **Outdoors**, a blue sky and bright sun; **Sunset**, a low warm sun);<br><br>**Exposure** makes it brighter or darker in stops, as a camera does (each step doubles or halves the light). | Checking realistic materials: does metal look like metal, is the wet patch shiny? |
| **Roughness only**, **Metal only**, **Height only** (listed while the painted material uses the realism channels) | One [realism channel](#realism-channels) as greys (for height, mid-grey is flat, lighter raised, darker sunk). | Finding where you painted roughness, metal or bumps by mistake. |
| **Glow only** | The glow, its colour on black. | Seeing exactly where the surface gives off light. |

The button shows the preview's name while it isn't Lit (*Shaded · Unlit*, say), and the choice is remembered. [Cavity](viewport-display.md#cavity) and [Soft corners](viewport-display.md#soft-corners) are left off in every preview but Lit, since they would darken what they show.

**Why check values and squint?** A picture reads first by its lights and darks, then by its big shapes; small details and colour come last. Painters have always squinted at their work to see it that way. If your model's parts melt together in Value check or Squint, it will look muddy in the game too, however nice the details.

## Realism channels

Hand-painted textures paint the light into the colour. Realistic games instead tell the engine what each spot is made of, and the engine lights it: besides its colour, a surface has

- **[Roughness](concepts.md#uvs-and-texturing):** how rough it is. Smooth surfaces (polished metal, wet paint, glass) give sharp, shiny reflections; rough ones (chalk, cloth, old wood) spread them into a dull sheen.
- **[Metal](concepts.md#uvs-and-texturing):** whether it is bare metal. Metal reflects in its own colour and has no colour of its own underneath; everything else (paint, rust, wood, stone) doesn't. A spot is almost always either metal (100%) or not (0%).
- **[Glow](concepts.md#uvs-and-texturing):** light it gives off itself, like a screen, a lamp or lava.
- **[Height](concepts.md#uvs-and-texturing):** how high the surface stands, for detail too small to model: rivets, welds, cracks, grooves. 50% is level; lighter raises it, darker sinks it. The views light the bumps as you paint, and exports turn the height into a [normal map](concepts.md#uvs-and-texturing).

These are the **realism channels**. To use them, tick **Realism channels** in the Paint layers panel's **···** menu (the **Realistic** [starting layout](#starting-layouts) ticks it for you). Then:

- **The brush and the fill tool** get **Roughness**, **Metal**, **Glow** and **Height** rows in the **Paint** tab. Each ticked one is painted with its value wherever you paint the colour, as in Substance Painter. Roughness (50%) and Metal (0%) are ticked to start with, so paint lays down paint-like, non-metal surface; untick a channel to leave it as it is under the brush. Untick **Colour** (the first row, in the **Lays down** section) to paint only the ticked channels and leave the colours alone: a glossy wet patch with Roughness alone, or rivets with Height alone. The eraser takes away every channel. Smudge, blur and the other effect brushes change only the colour.
- **Fill layers** get the same rows: tick a channel for the layer to change it, and set its value. A *Steel* fill might be grey, Roughness 30%, Metal 100%; a *Rust* fill above it with a mask: orange-brown, Roughness 90%, Metal 0%. With the realism channels on, the tick beside a fill layer's **Colour** turns its colour off, so it changes only its channels, for example a clear coat that makes everything under it shinier.
- **Glow strength** (under the chosen layer's settings) makes the whole material's glow brighter than its colour: 1 is as painted, up to 16. A game shows a glow above 1 brighter than white, so a screen, lamp or lava can [bloom](concepts.md#bloom). The views show it brighter too, and a glTF export carries it (as `KHR_materials_emissive_strength`, which Godot, Unity's glTFast and Unreal Engine read).
- Each channel mixes like the colour: a layer's opacity, mask, clipping and eye count, but its blend mode doesn't (a channel is always laid on as Normal). Where no layer changes a channel, it is 80% rough, not metal and doesn't glow.

**Painting bumps:** tick **Height** under the brush (75% raises; 25% sinks), and untick **Colour** and the other channels, to paint only bumps: a weld bead along a seam, a row of rivets, a crack. Heights mix like any layer, so a crack painted over a raised panel sinks into it correctly. The full range is half a centimetre, as normal maps suit small detail; model anything bigger. It is half a centimetre on every shape, big or small, so the same height looks strong on a coin and faint on a house, in the app and in the game.

Choose **Paint preview → Realistic** to see the channels lit, and turn the light round to watch the shine move. **Roughness only**, **Metal only** and **Height only** show one channel as greys, and **Glow only** the glow on black.

**Glow spills round what glows** in the **Realistic**, **Godot** and **Godot toon** previews (and the Material mode's preview when it shows one of them): a soft halo of its colour over whatever is beside it, as a game engine shows bright things when its bloom (Godot calls it *Glow*) is on. **Glow strength** makes it wider and brighter. It's there to judge the glow you paint; it's never written into your textures, and the game's own setting decides how much you'll see there. If the halo hides a detail, use **Lit** or **Glow only** to see the paint alone.

![A dark shape with a blue ring and an orange bar that glow, in the Realistic preview: before, flat bright shapes; now, each with a soft halo of its colour.](../screenshots/2026-12-24-glow.png)

**Show in the views**, at the top of the **Paint** tab, is the quick way to switch: **All** (the whole painting, in the preview you chose), **Colour** (the colours alone, with no light), and with the realism channels on **Rough**, **Metal**, **Height** and **Glow**. Picking **All** again puts back the preview you had before. The UV Editor beside the view shows the same channel. Texture painters work this way because a channel you can't see on its own is easy to get wrong: a stray patch of shine or a bump in the wrong place hides in the full view. The channels are saved with the project and go out with exports (see [Export and import](export-and-import.md)).

## Seeing it as the player will

You paint close up, but a player sees your prop from metres away, maybe a couple of hundred pixels tall. Fine details vanish, and the game reads the texture from its smaller, blurrier copies ([mipmaps](concepts.md#uvs-and-texturing)). To check what survives:

1. Click the shading button at the bottom left of the viewport (on the Paint page, **Lit** in the tool row; or open **Display**) and tick **See it as the player will**.
2. The view now shows the model exactly as many pixels tall as on a player's screen, enlarged so you can see each pixel. A note at the top says how far away and on what screen.
3. Under the switch, set:
   - **Distance:** how far the player's camera is from the model (5 m to start with, a prop across a room);
   - **Screen:** the game's screen height (720p to 2160p);
   - **View angle:** the game camera's field of view (60° suits most third-person games).

You can keep painting and orbiting while it's on. If you zoom out further than the player would be, the view is drawn as it is, and the note says so.

**What to look for:** details that turn to mush or noise at game size are wasted work, and edges or shapes that disappear may need stronger [values](#previewing-your-painting). Big, clear shapes with a few well-placed details read best.

## Why does this look wrong?

When a painted model looks off and you can't tell why, click **Why does this look wrong?** at the bottom of the Paint layers panel (or find it in the command search). A window lists what it finds on each painted object:

| What it says | Why it shows | What to do |
|---|---|---|
| **The paint breaks at seams** | A [seam](concepts.md#uvs-and-texturing) is where the shape is cut open to lie flat on the texture. The two sides of the cut were painted differently, so a hard line shows on the model. | [Blend the seams](#blending-seams) (`9`, then **Every seam that shows**). Or paint across the seam on the model, not in the UV Editor: the brush paints both sides at once. The **Blur** brush along it softens it too. |
| **Stretched pixels** | The UVs squash these polygons, so each pixel covers much more surface one way than the other, and painted detail smears into streaks. | **Show** picks them and switches to the Stretch view. Unwrap them again, or relax their UVs. |
| **Too few pixels** | These polygons get fewer pixels per metre than the project aims for (**UV → Texture**), so they look soft or blocky up close. | **Fix** raises the texture size just enough; your strokes are repainted sharp. Or make their UV pieces bigger. |
| **Flat lighting** | The lightest and darkest parts of the painting are close together, so the model looks flat, especially in games that don't light their textures. Only checked for hand-painted materials: a material with the [realism channels](#realism-channels) on is lit by the game's own lights, so baking light into it would be wrong. | Paint lighter tops and edges and darker undersides and creases. **Fix** adds a [Light and shade](#light-and-shade) layer to start from. |

Point at a line for the full explanation. **Show** selects the polygons concerned (in the Polygons mode) so you can see where they are; **Fix**, where there is one, is a single step **Ctrl + Z** can take back. The list updates as you work while the window is open.

## Blending seams

A [seam](concepts.md#uvs-and-texturing) is where the model is cut open so it can lie flat on the texture. The two sides of the cut sit next to each other on the model but apart on the texture. Strokes on the model paint both sides at once, so they join. Paint laid on flat doesn't know where the other side is: paint in the UV Editor, strokes lined up with the UVs, projection and clone, a picture brought in, graph fills and gradients. There the cut shows as a hard line on the model. **Blend seams** joins the two sides smoothly, without painting over your work.

1. In Paint mode, press `9` or click **Blend seams** in the tool row (two pieces with a dashed line between them). The material's seams show as faint lines on the model; the one under the mouse turns white.
2. **Click a seam.** The whole cut between those two UV pieces is marked (in the accent colour), and a **Seam blend** layer appears on top of the layers. A moment later, in the background, the texture on both sides of the seam is blended so they meet: right on the seam both sides become the same colour, half of each, and the blend fades out a few pixels in.
3. **Shift + click** another seam to mark it as well. Shift + click a marked seam to unmark it. A plain click marks only the seam clicked, in place of the others.
4. Or click **Every seam that shows** in the **Paint** tab: every seam of the material whose two sides don't match (the same seams [Why does this look wrong?](#why-does-this-look-wrong) finds) is marked.
5. Set **Blend width**: how far from the seam the blend reaches, in texture pixels on each side (1 to 64, 8 to start). Wider hides a bigger jump; narrower keeps more of each side's detail.

**Picking seams in the UV Editor.** The same clicks work in the [UV Editor](uv-editor.md), on the texture itself: handy when a seam is hard to reach on the model, or when you can see on the texture which pieces don't match.

A seam is one place on the model but **two places on the texture**, one along each piece it joins, so in the UV Editor it shows as two faint lines. Point at either one and **both** turn white (and the seam lights on the model too, as pointing at a seam on the model lights both its lines in the UV Editor), so you can see which two pieces meet there.

Click either line to mark the seam, `Shift` + click to mark more or unmark one; marked seams show in the accent colour on both pieces.

The UV Editor shows the selected objects, so select the object first. Clicking away from the lines (inside a piece, or in an empty part of the texture) marks nothing and says so.

Each click and change is one step `Ctrl + Z` takes back, the blend with it.

**Why a layer of its own:** the blend never changes the paint under it. Hide the Seam blend layer to compare, lower its opacity to blend less, or delete it to take the blend away. It **remakes itself**: paint near a marked seam, change a layer under it, move the UVs or change the texture size, and when you let go it is blended again from what is under it now. Panning, turning the view, and painting far from the marked seams make nothing again, so painting stays smooth.

**Keep it on top.** It blends the layers **under** it. Paint you add on a layer above it isn't blended; move the Seam blend layer up, or paint below it. You can't paint into it: a stroke goes on another layer.

**What it does with turned and mirrored pieces:** it finds where each texel would be on the other side of the closed seam, however the two pieces are turned, flipped or sized on the texture, so the colours meet the right way round. With the [realism channels](#realism-channels) on, roughness, metal, glow and height are blended too. Only texels inside the pieces are changed; the gaps between pieces are left to the padding, as always.

Its settings, in the **Paint** tab while the tool is in use, and in the Paint layers panel when the layer is chosen: how many seam edges it blends, **Blend width**, **Every seam that shows** and **Unmark all**. Seams are remembered by the model's points, so they stay marked when you move the model or its UVs. If the model changes so a marked seam is no longer there, the panel says how many are missing and leaves them out.

Each Seam blend layer belongs to one material and blends that material's seams, and the edges where it meets other materials (below).

**Where two materials meet.** Each [material](materials.md) is painted on its own texture. Where two materials meet on the model (a metal band round a wooden handle, a sleeve on an arm), the edge joins two different paintings, so it can show a hard line even when the UVs line up. With **Blend seams** these edges show as faint lines with the seams, and the same clicks mark them, on the model or in the UV Editor. Point at one and the status bar names the two materials that meet there.

- **A click marks it on both materials.** Each material gets a Seam blend layer (made on top if it has none), and each blends **its own side** towards the other's paint, so the two meet in the middle, as one material's seams do. Marking both is one step `Ctrl + Z` takes back.
- A plain click marks it in place of the other seams marked on the material you clicked; the other material keeps its marks and gets this one too. **Shift + click** marks more on both, or unmarks it from both.
- **Every seam that shows** also marks the edges where the material's paint doesn't match the other material's; **Unmark all** takes them off both.
- **Why it reads the other material's paint, not its blend:** each side is blended from the paint under the Seam blend layers, on both materials. If each read the other's blend, every change on one would remake the other, and back again, for ever. Paint either side, and the other side's layer remakes itself when you let go.
- Paint the other material first: if nothing is painted on it yet, the click says so and marks nothing.
- The two textures may be different sizes: each side is blended at its own texture's size.
- The **Seam blend brush** blends only one material's seams: a stroke paints one material's layer, so across two materials it could move only one side. Use the tool there.

### The seam blend brush

For a touch-up where blending a whole seam evenly isn't what you want (one narrow spot, a seam that only shows in part, a join you want softer in one place than another), use the **Seam blend** brush. It's in the shelf (the **Effects** filter shows it) and in the brush bar's list; it has no key of its own.

1. Choose the paint layer the paint is on in the Paint layers panel. The brush works on that layer's own paint, like Blend and Blur, not on the Seam blend layer.
2. Click **Seam blend** in the shelf. The material's seams show as faint lines, as with Blend seams, so you can see where to stroke.
3. **Stroke along a seam** on the model. Under the brush, both sides of the seam move towards the same middle colour, so the join closes; the blend fades out as far from the seam as the brush reaches. A bigger brush blends a wider band, a smaller one keeps more of each side's detail. **Flow** is how strong it is: at full flow one stroke meets in the middle; lower it to soften the join a little each stroke.

**Away from any seam it does nothing**, so you can sweep it loosely along a seam without smudging the paint beside it. When no seam is under it, the status bar says so.

**Why both sides move at once:** the two sides of a seam are the same place on the model, so a dab there reaches both, even where one side turns away round a corner. That's also why it works only in the 3D view: in the UV Editor the two sides lie apart on the texture, and a dab reaches only one of them (the status bar says to stroke in the 3D view).

Each stroke is one step `Ctrl + Z` takes back. The brush and the **Blend seams** tool work well together: blend the whole seam with the tool, then touch up a spot with the brush on the layer underneath; the Seam blend layer remakes itself from it.

## Vertex colours

**Vertex colours** are colours kept on the shape itself: one on each corner of each polygon, blended across the polygon. They need no UVs and no texture, so they're cheap in a game, and they're common for low-poly props, for tinting, and as masks a game's shaders read.

1. In Paint mode, choose **Paint on: Vertex colours** at the top of the **Paint** tab. The view switches to **Display → Surface → Vertex colours**.
2. Paint on the model with the brush: the corners within its reach take on its colour, fading with the brush's **Hardness** and **Flow** (and your pen's pressure). The **eraser** paints back toward white.
3. Use the **polygon fill tool** (`4`) to fill whole polygons, UV pieces or the material with one colour: each polygon's corners all get it, so it's a crisp, flat colour. On a shape with [modifiers](modifiers.md) (Subdivide, say) it fills the shape's own polygon under your click, which can be bigger than the ones you see.

**Soft or crisp?** Where polygons meet at a point, each keeps its own corner colour. Painting with the brush gives neighbours the same colour, so the colour blends smoothly; filling polygons gives each its own, so colours meet in a crisp line, the classic low-poly look.

**From the texture** (under Paint on) turns a painted model into vertex colours: every corner of the selected objects takes the colour of the texture at its spot. Handy for a cheap, far-away copy of a prop, or a game without textures. The detail between corners is lost, so it suits shapes with enough points.

A stroke is one undo step. The colours go out in glTF files (as the mesh's vertex colours, `COLOR_0`); OBJ files can't hold them. See [Vertex colours, the material's colour and its texture](#vertex-colours-combine). Choose **Paint on: Texture** to go back to painting the texture. Vertex colours are painted on the model only, not in the UV Editor.

<a id="vertex-colours-combine"></a>**Vertex colours, the material's colour and its texture.** A shape has all three, and they don't mix:

- **Vertex colours cover the material's colour.** Green painted on a red material is green, in the app and in the game. A corner you never painted is white. (Game engines multiply the two, so the shape goes out with a white material. If another shape uses the same material without vertex colours, the white one goes out beside it, its name ending in `-vertex-colours`.)
- **A painted texture covers both.** Where the material has a painted texture, the shape goes out with the texture only, as **Display → Surface → Painted** shows it. To send the vertex colours instead, set **Textures** to **Leave out** in the Export window.

**In Godot 4.7, 4.7.1 and 4.7.2** the vertex colours of a shape with one material come in turned off, so it looks white: a fault in those versions. Select the material in Godot and tick **Vertex Color → Use as Albedo**.

## Getting your textures into the game

**Seeing it in the game as you paint:** with a game project folder chosen (File → Export → Game project), tick **Update the game live**: each pause in your painting sends the model into the game project, and Godot shows it a moment later. See [Export into a game project](export-and-import.md#export-into-a-game-project).


Your painting goes out with the model when you export (**File → Export**, or every save into a game project folder): inside a glTF file for Godot, Unity and Unreal Engine, or beside an OBJ file. Choose PNG or TGA and the padding in the Export window; see [Export and import](export-and-import.md#settings). The exported texture is the one the **Unlit** [preview](#previewing-your-painting) shows, pixel by pixel: your layers mixed over the material's colour. Only the empty space round the pieces is filled further (the padding).

## Bringing in a picture

1. On the Paint page, choose the layer it should go above, and click **···** → **+ Picture…** in the Paint layers panel. (On any page: select an object, and in the **Attributes** panel, under **Materials**, click **Image…** beside the material you want to texture.)
2. Choose a picture: PNG, JPEG, TGA or BMP.
3. The picture becomes a paint layer on that material's texture set, above the chosen layer, named after the file, stretched to fill the texture square. The viewport switches to **Display → Surface → Painted**, so you see it on the model at once.
4. Open the **UV Edit** layout (top right) to see the same texture behind the UVs in the UV Editor.

Importing again onto the same material adds another layer (named *grass 2* if *grass* is taken). Each import is one step to undo (**Ctrl + Z**).

## Paint follows the model

You don't have to finish modelling before you paint. Paint belongs to the polygons it was painted on, so when a change moves polygons on the texture, the paint moves with them:

- **Modelling:** extrude, bevel, loop cut, slit and the rest. A polygon that is still there keeps its paint, even if it moved or changed shape. A new polygon (the sides of an extrude, say) picks up the paint nearest it on the shape as it was.
- **UV work:** moving, turning or scaling UVs, re-packing and re-unwrapping. The paint goes wherever its polygons go on the texture.

The paint moves when the change is finished (when you let go of a drag), and it's part of the same undo step: **Ctrl + Z** takes back the change and the paint's move together.

**Why it works this way:** the texture is a flat picture laid on the shape through its [UVs](concepts.md#uvs-and-texturing). Moving the shape's points without moving their UVs needs nothing: the picture is still laid on the same way. When UVs move, the app redraws each moved polygon's part of the picture from where it was before.

When paint moves, the status bar says so: *The paint moved with its polygons (one undo takes both back).*

**Re-packing and re-unwrapping** work the same way: the painted model looks the same afterwards. When packing makes pieces smaller on the texture, each new pixel is the average of the old pixels it now stands for, so fine paint (thin lines, small dots) stays visible as a softer version of itself rather than breaking up. When pieces get bigger, the paint is smoothly enlarged: it can't gain detail that wasn't painted.

**On a big texture or a dense shape** this can take a few seconds. It's done in the background: the right end of the status bar shows how far it is, and you see the paint in its old place until it's done. You can go on working meanwhile, except on that shape and its paint. **Stop** leaves the paint where it was on the texture and keeps your change to the shape; Ctrl + Z then takes the change back too. If you save meanwhile, the save waits for the paint and then starts by itself.

Things to know:
- Polygons hidden from view (**Shift + H**) and a level of detail you're only previewing make no difference: the paint goes by the whole, real shape.
- After a change to a shape with a heavy modifier or boolean, the paint moves a moment later, once the shape has been worked out.
- Paint that moves is read from its old place, so it can soften slightly where a polygon was stretched. Paint on polygons whose UVs didn't change is left exactly as it was.
- A modifier that rebuilds the polygons, such as subdivision, makes new polygons when it's switched on, so the paint is carried over by nearest point. Switching it off again before you paint gives the paint back exactly as it was, at once. If you painted in between, the paint is carried back by nearest point, which softens it slightly and can take a while on a dense shape: paint with modifiers in the state you'll keep.

## Bakes

Hand painters lean on the shape: corners and creases are darker, edges that stick out catch the light and wear first. **Bakes** work these out for you, as maps laid on the shape the same way as paint, ready to guide your painting (and, later, to drive smart masks).

1. Select the object and open the **Paint layers** panel (in Paint mode, on the right).
2. Under **Bakes**, choose a **quality** and click **Bake maps**. The maps are worked out in the background; you can keep working meanwhile. *Draft* is quick and a little grainy, *Good* is the standard, *Best* is smooth and slow. The section says which map it is on and how far (*Baking 3 of 6 maps… 40%*); **Cancel baking** stops it. Opening another project or starting a new one stops it too.
3. The six maps appear small under the button, in as many rows as the panel's width needs. Hover over one to see what it shows.

| Map | What it shows |
|---|---|
| **Position** | Where each part is on the shape: red across, green front to back, blue up. |
| **Normals** | Which way each part faces: blue up, red and green sideways. |
| **Occlusion** | How open each part is to the light around it: white in the open, dark in corners and creases. |
| **Curvature** | Light along edges that stick out, dark along edges that go in, grey on flat parts. |
| **ID** | A different flat colour for each material slot. |
| **Thickness** | Light where the shape is thin, dark where it's thick. |

The maps come from the shape's own polygons, so they show its big forms: the corners between parts, the edges of bevels and panels. Each object is baked on its own, so one object doesn't darken another.

### Using bakes as guides

- **See one on the model:** click a map under **Bakes**. It shows over your paint in the 3D view and the UV Editor, so you can paint by it: occlusion darkens the corners, curvature lightens edges that stick out and darkens those that go in. **Strength** sets how strongly it shows. Click it again to hide it. The guide is only shown: it isn't part of the paint, and isn't exported.
- **Add as a layer:** puts the map in a new paint layer above the chosen one, mixed the same way (occlusion multiplies, curvature overlays). Paint over it, lower its opacity, or mask it, like any layer.
- **Use as the layer's mask:** makes the map the chosen layer's [mask](#masks), so the layer shows only where the map is light. Two classics:
  - **Dirt in corners:** a dark fill layer with the occlusion map as its mask, **inverted** (dark corners become where it shows).
  - **Worn edges:** a light fill layer with the curvature map as its mask: it shows on the outer edges.

Both are one step to undo.

When you change the shape (so its polygons move on the texture) or the texture size, the section says the maps are **out of date**: click **Bake maps** again. The maps aren't saved with the project; bake them again after opening it.

## Renaming a painted material

Rename a material in **Attributes → Materials** as often as you like: its paint comes along, in the same undo step, and the status bar says so.

- **Other objects still have the old name:** they keep the paint, and the renamed material gets a copy of it. From then on each has a texture of its own. That is how you stop two objects sharing one.
- **The new name is painted already:** the app asks, because materials of one name share one painting, as they do in a game.
  - **Keep its own paint** (or `Enter`) gives the material the nearest free name, such as *Wood 2*, and it looks as it did.
  - **Share that paint** gives it the name you typed, and it shows the painting that is there. Its own is kept under the old name: type that name again and it's back.
  - **Cancel** (or `Esc`) leaves the name as it was.

## Changing the texture size

Painted textures follow the project's texture size: change it in **UV → Texture** and every texture set is made the new size, in the same undo step.

The app keeps every brush stroke and polygon fill you make, so it can **paint them again at the new size**: a layer painted only with the brush (paint and eraser), [clean shapes](#clean-shapes) and the polygon fill comes out crisp at any size. That makes a good way of working: block in colours on a small texture, then raise the size and add detail.

A painting of many strokes takes a while to paint again. That happens in the background: the right end of the status bar shows how far it is. **Stop** leaves the texture the size it was.

**Decals** are made again from their picture, as sharp as that is.

**Your painting stays what it was.** The app checks spot by spot that painting the strokes again gives what the layer shows now. Where it doesn't, that spot is resized as a picture instead: smaller, each pixel is the average of those it replaces; bigger, the paint is smoothly enlarged and softens a little. So a new size never puts paint where you had none, and never takes a detail away. Resized as a picture are:
- the parts of a layer painted with **Alignment: Camera** that don't come out the same again, and spots something stood in front of;
- paint that moved with its polygons after modelling;
- layers with an imported picture, and merged layers;
- the parts of a layer painted through a [stencil](#stencils);
- layers with blur, blend, smudge, hue shift, projection, clone or seam blend strokes;
- every layer when several objects share the material, as the app doesn't know which object each stroke was painted on.

**Very big textures:** if the texture is bigger than your graphics card can hold in one piece (often 8192 or 16384 pixels across, less on older cards), the views show the largest copy that fits. The full-size paint is still what you paint on and what is exported.

## Big textures and many layers

Painting stays smooth on big textures: a 4K texture (4096 × 4096 pixels) with 20 layers paints, undoes and redoes without waiting, on its lowest layer as on its top one. The app only works on the parts of the texture a stroke reaches, and shares the work out over all of your computer's processor cores, so a computer with more cores paints big brushes faster.

A few things still take a moment on very big textures:

- **The first time a texture set is shown**, and when you change a whole layer (drag its **opacity**, change its blend mode, hide it) or the material's own colour, every part of the texture has to be mixed again: a second or two for 4K with 20 layers. You don't wait for it: the app shows a smaller, slightly softer copy at once, and swaps in the exact picture as soon as you stop. Your paint itself is never made smaller.
- **A brush as big as the whole object** on a 4K texture reaches millions of pixels at once, so the first dab of such a stroke can take a fraction of a second, and its paint can show in two or three steps, one right after the other. Smaller brushes start at once.

**Undo** keeps only the parts of the texture each stroke changed, so many strokes fit in the undo history. It shares the history's memory with everything else (**Edit → Settings… → Speed and memory → Undo memory**, 2 GB to start with); when that fills up, the oldest steps are forgotten first.

### Paint nothing uses

When you delete a painted object, its paint stays in the project, so that **Ctrl + Z** brings back both. The same goes for the paint of a material you gave up. It costs no time while you work, but it makes the project's file bigger.

The Paint layers panel says so at its bottom when there is any: **Paint nothing uses**, with how many paintings and how big they are. Click it to see them by name.

- **Leave it** if you may want it back. Giving an object a material of that name shows the paint again.
- **Take it out** removes that painting from the project. **Ctrl + Z** brings it back, for as long as that step is in the undo history.

The app never takes paint out by itself.

## Settings

| Setting | What it does |
|---|---|
| **+ Picture…** (Paint layers, in ···), **Image…** (Attributes → Materials) | Imports a picture as a new paint layer above the chosen one. Pictures of any size are stretched to the texture size. |
| **Stencil** (the Paint tab) | Paint through a picture's light parts with any brush; **Turned round** for its dark parts. |
| **+ Decal…** (Paint layers, in ···) | A picture on the model as a sticker, which you can still move, turn and size. |
| **UV → Texture** size | The size of every texture set. Changing it paints brush and fill strokes again at the new size, and resizes the rest as pictures. |
| **Stay on** (the Paint tab) | Keeps strokes to the UV piece or part they begin on, or to the selected polygons. |
| **Tiling texture** (Paint layers, beside the material's name) | The texture repeats: strokes in the UV Editor go on at the other side, and paint stays put when UVs move. |
| **Reference picture…** (**Show**, under the view) | A picture to paint by in a corner of the view; click on it to take a colour. |
| **Mirror** (`L`; the mirror switch on the brush bar) | Paints the other side of the object too, across its **X**, **Y** or **Z** axis through its pivot. In the UV Editor, flips left and right. |
| **Paint preview** (shading button or Display menu, Painted surface) | How the painting is lit: Lit, Unlit, Toon, Godot, Godot toon, Value check or Squint. Remembered. |
| **Paint on** (the Paint tab) | **Texture** (standard): the brush paints the material's texture. **Vertex colours**: it paints the colours on the shape's polygon corners. |
| **Lock see-through part** (Paint layers, a paint layer's settings) | Strokes change the colours of what is painted on the layer, and nothing else. |
| **+ Material** (Paint layers, in ···) | A material layer: brushed metal, wood, stone or a paint coat, laid on from three sides, made again as the shape changes. |
| **+ Colour change** (Paint layers, in ···) | A layer that changes the colours under it, or of the layer it's clipped to: sliders, one colour into another, a run of colours, ready looks. |
| **Realism channels** (Paint layers, in ···) | Paint roughness, metal and glow besides the colour; the brush, fill tool and fill layers get their rows. |
| **Roughness**, **Metal**, **Glow** (the Paint tab; fill layers) | Whether each is painted (or changed by the fill layer), and its value. |
| **Turn the light** (Paint preview → Realistic) | Turns the realistic preview's sun round the model, 0–360°. Remembered. |
| **Start with a layout** (Paint layers, while a material has no layers) | Hand-painted or Realistic: ready-made layers to start from. |
| **Presets** (Paint layers, in ···; the shelf) | Save the chosen layer as a style, the material, or your brushes as a `.paintpreset` file; load one. |
| **Why does this look wrong?** (Paint layers panel, command search) | Lists seams that show, stretched pixels, too few pixels and flat lighting, with Show and fixes. |
| **Trim row: Stay in the row** (the Paint tab, while there are trim rows) | Keeps each stroke inside the trim row it starts in; see [Painting a trim sheet](trim-sheets.md#painting-a-trim-sheet). |
| **See it as the player will** (shading button or Display menu) | Shows the model as small as on a player's screen, at the **Distance**, **Screen** and **View angle** you set. Remembered. |
| **Display → Surface → Painted** | Shows each material's painted texture on the model, over the material's colour, as it is exported. The UV Editor shows the texture of the first selected shape's material behind the UVs. |

## Shortcuts

| Action | Shortcut |
|---|---|
| Undo a stroke or an import | `Ctrl + Z` |
| Show only one paint layer, and all again | `Alt` + click on its eye |
| Move a paint layer | Drag its row; `Esc` leaves it where it was |
| Paint mode's keys | See [Brush keys](#brush-keys-as-in-substance-painter) above |

## Tips and common problems

- **A preset won't load:** the file may come from a newer version of the app (update it), or it isn't a preset file. The status bar says which.

- **Problem:** nothing happens when I paint. **Why:** the brush is over empty space (in the UV Editor, between pieces), or the shape has no UVs. **Fix:** paint on a shape or inside a UV piece; give it UVs with [Unwrapping](unwrapping.md) (the ready-made shapes have them).
- **Problem:** the paint is blocky. **Why:** the texture is small for how close you look, or the brush is smaller than a texture pixel (the Paint tab warns). **Fix:** raise the texture size (UV → Texture), or paint with a bigger brush.
- **Problem:** the model doesn't show the picture. **Why:** the viewport shows another surface (Colours, Checker...). **Fix:** **Display → Surface → Painted**.
- **Problem:** the picture is squashed or repeats oddly. **Why:** it was stretched to a square texture, or the UVs don't fill the square the way the picture expects. **Fix:** use a square picture painted for these UVs, or change the UVs.
- **Problem:** the eraser does nothing, and the status bar says *Nothing to erase here*. **Why:** the chosen layer is a fill or a layer made from its settings (a gradient, light and shade, a material): there's no painted paint on it to take away. **Fix:** choose a paint layer; to see less of a fill, lower its opacity or paint its mask.
- **Problem:** my strokes don't show. **Why:** the chosen layer is at 0% opacity, clipped to an empty layer, or under an opaque layer. **Fix:** check its opacity and ↳ mark in the Paint layers panel, or drag it up.
- **Problem:** my paint has another colour than the brush. **Why:** a [Colour change](#changing-colours-at-the-end) layer lies over the layer you paint on, or it has a blend mode. **Fix:** hide the Colour change with its eye to see the paint as it is, or paint on a layer above it.
- **Problem:** a Colour change does nothing. **Why:** its sliders are in the middle, nothing is painted under it, or it's clipped to a layer that's hidden or empty. **Fix:** read the line above its settings, which says what it changes. The colour of a material without paint is in Attributes → Materials.
- **Problem:** the status bar says *Nothing painted* and that a layer is hidden. **Why:** the brush would paint where you can't see it: the layer's eye (or its group's) is off, or only one other layer is shown. **Fix:** click its eye, or **Show all** under the list; or choose the layer you see.
- **Problem:** the status bar says *Nothing changed: this layer has no paint there*. **Why:** its see-through part is locked, and the stroke met no paint. **Fix:** untick **Lock see-through part** in the layer's settings, or stroke over what is painted.
- **Problem:** the brush paints nothing, or only in places. **Why:** **Paint through a picture** is on (**Stencil**, in the Paint tab), and the picture's dark parts or its outside are there. **Fix:** move the picture, tick **Turned round**, or untick it.
- **Problem:** I drag over the model and the picture moves instead of painting. **Why:** its handles are out. **Fix:** press **Enter**.
- **Problem:** a decal stops at the edge of a part. **Why:** it goes only as far as the surface does. **Fix:** choose **Laid across** in the decal's settings.
- **Problem:** a decal is cut off along a line. **Why:** another material begins there, and each material has its own texture. **Fix:** give both parts the same material, or lay a second decal on the other one.
- **Problem:** the brush stops in the middle of a surface, or the status bar says *No polygons are selected here*. **Why:** **Stay on**, in the Paint tab, keeps strokes to a piece, a part or the selection. **Fix:** set it to **Everything**.
- **Problem:** I paint on a layer with a smart mask and the layer doesn't get my paint. **Why:** the mask's picture is chosen, so you're touching up the mask. **Fix:** click the layer's name.
- **Problem:** a colour taken from the screen is a little different in the paint. **Why:** it is what the screen shows: over the model that includes light and shading (use `P` there for the paint's own colour), and with Windows' **HDR** switched on, programs get a converted colour. **Fix:** switch HDR off while you pick, or type the colour's number into the picker.
- **Problem:** I hold `Shift` and no line shows. **Why:** there is no stroke to go on from yet, or its end can't be seen from here (the status bar then says so). **Fix:** paint a dot first, or turn the view until the end shows.
- **Problem:** a rectangle is crooked when I turn the view. **Why:** shapes are cast from the view they were drawn in, and that view saw the wall aslant. **Fix:** undo, look straight at the wall (Front, Right or Top in the **3D** list), and draw it again; or draw it in the UV Editor.
- **Problem:** the mirrored paint lands in the wrong place. **Why:** the object's pivot isn't on its middle line, or the axis is the wrong one. **Fix:** move the pivot to the middle ([Pivots](pivots.md)), or choose another axis beside **Mirror**.
- **Problem:** painting feels slow on a big texture. **Why:** a very big brush on a 4K or larger texture reaches millions of pixels, and a computer with few cores shares the work out less. **Fix:** use a smaller brush for detail, or paint big areas with a fill layer or the polygon fill tool (`4`).
- **Problem:** with a very big brush on a heavy model, the paint comes a moment after the pointer. **Why:** one dab reaches much of the model, and the computer paints it beside the window, so the window doesn't stand still. Nothing is lost: press, undo or save, and the app first waits for the rest of the stroke. **Fix:** none is needed; a smaller brush or a smaller texture is quicker.
- **Problem:** after an extrude, the new sides show the colour next to them. **Why:** new polygons pick up the nearest paint. **Fix:** paint over them; that's often what you'd want for the sides of a shape anyway.
- **Problem:** I marked a seam but a line still shows. **Why:** the paint making the line is on a layer above the Seam blend layer, or the blend is narrower than the jump. **Fix:** move the Seam blend layer to the top, or widen **Blend width**.
- **Problem:** the seam blend brush changes nothing, and the status bar says *No seam under the brush*. **Why:** it only works along UV seams, and the brush isn't over one; or the paint is on another layer than the one chosen. **Fix:** stroke along one of the faint seam lines, with the layer holding the paint chosen in the Paint layers panel.
- **Problem:** clicking says *No seam under the mouse*. **Why:** the click wasn't on one of the faint seam lines (or the shape has no seams on that material). **Fix:** click right on a line; zoom in for short seams. In the UV Editor, click on a piece's edge where one of the faint lines runs, not inside the piece.
- **Problem:** the UV Editor shows no seam lines while Blend seams is in use. **Why:** it shows the selected objects only, and nothing using the material in the Paint layers panel is selected. **Fix:** select the object, for example by clicking it in the **Objects** panel.
- **Problem:** two objects show the same texture. **Why:** their materials have the same name, so they share one texture set (as they would in the game). **Fix:** rename one of the materials: it gets a copy of the paint, and what you paint from then on is its own.
- **Problem:** a part stays bare under the brush. **Why:** another object stands in front of it, perhaps a thin or see-through one. **Fix:** hide that object, turn the view, or tick **Paint through**.
- **Problem:** soft shadows look a little darker than in an older version of the app. **Why:** the views used to mix soft paint with the material's colour another way than the export did. Now they show what is exported. Your files and exports haven't changed. **Fix:** if it's too dark, it was too dark in the game as well: lower the layer's opacity a little.
- **Problem:** the picture is blurry. **Why:** it's smaller than the texture size, or the texture size is small for how close you look. **Fix:** use a bigger picture, or raise the texture size.

## Related

- [Materials](materials.md), [Texture size and texel density](texture-and-density.md), [The UV Editor](uv-editor.md)
- [Material graphs](material-graphs.md) and [Material boxes](material-boxes.md), for the graphs graph fills run
- [Concepts](concepts.md): [texture set and paint layer](concepts.md#uvs-and-texturing)
