# Settings

> Every app-wide setting in one window: on pages in four groups, with a search over all of them, a dot on what you've changed, and a way back from everything.

![The Settings window on its Interface page: the pages in groups on the left, the search field and the Changed switch at the top, and a dot before the two settings that have been changed](../screenshots/2026-12-30-settings.png)

## When to use it

Whenever you want to change how the app behaves for you, rather than something in your scene. Your choices are remembered the next time you open the app. You never have to open this window: everything comes with a value that works.

Many of these settings also have a quick switch where you use them while working: the grid button on the left palette, the viewport's **Display** menu, **UV → Settings**. They show and change the same value, so use whichever is closer.

## How to use it

**Is everything too small to read, or too large?** Hold **Ctrl** and press **Plus** or **Minus**, from anywhere in the app, until it reads well. **Ctrl + 0** goes back.

1. Open **Edit → Settings…** on the main menu bar, or press **Ctrl + ,** (Ctrl and the comma key).
2. **Type what you look for** in the field at the top, or pick a page on the left. **General** begins with what people change most.
3. Change it. It takes effect at once: there is nothing to confirm.
4. Close the window with **Done**, the **×** in its corner, **Enter** or **Esc**, or press **Ctrl + ,** again.

**Searching.** The field looks through names, explanations and choices on every page, and knows other programs' words too: *MSAA* finds **Smooth outlines**, *ambient occlusion* finds **Soft corners**. What it finds can be changed right there, and the list on the left says how many each page has. **Esc** empties the field.

You can also press **Space** in the viewport and type a setting's name in the [command search](command-search.md): the window opens at that row, lit for a moment.

**What you have changed** has a round dot before its name, and the pages on the left say how many. **Changed**, beside the field, shows only those. To go back:

| What | How |
|---|---|
| One setting | Click its dot, or right-click the row → **Back to standard** |
| A whole page | **···** at the page's top → **This page back to standard** |
| Everything | **···** → **Everything back to standard…**, or the button on **Saving and backups**. It asks first, with what to put back to tick: the settings, the colours and lights of a look of your own, the panels' places. A copy of your settings file is kept |
| The last change | **Undo** at the window's foot, or **Ctrl + Z**, one by one to when the window was opened |

**More** under a section holds what is seldom changed. What you open stays open.

**Seeing what you change.** Drag the window by its title, and make it larger or smaller by its edges and lower corners: it comes back where you left it, on the page you left. While you drag a slider or a colour that changes the view, the window turns nearly clear but for that row, so you see it on your own model. The same happens while you hold an arrow key on it.

**This project**, last on the left, is different: those values are saved in the project, not with the app, so each change is a step to undo there. Its rows have a small square and no dot.

![Dragging Light from above on the Viewport page: only that row is left, and the cube behind the window shows the new light](../screenshots/2026-12-30-settings-dragging.png)

### Without a mouse

The window can be used by the keyboard alone, and by a screen reader, which hears each setting's name, value, standard and explanation.

| Key | What it does |
|---|---|
| `Tab`, `Shift + Tab` | From the field to the pages, to the rows, to the foot, and round again |
| `Up`, `Down` | On the pages: the page above or below. On a row: the row above or below. From the field: to the first row |
| `Left`, `Right` | Change the row: a choice, a number, a tick |
| `Shift + Left`, `Shift + Right` | A number by ten steps |
| `Space` | Tick, or open a list |
| `Backspace` | The row back to standard |
| `Ctrl + F` | To the search field |
| `Ctrl + Z` | Take back the last change made in the window |
| `Esc` | Empty the field; then close |

A frame shows where the keyboard is.

## Settings

In the order of the window. *→ More* is where a section's seldom changed settings are.

<!-- settings: written by a test, UPDATE_SETTINGS=1 -->

### General

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **New and Open start a new tab**<br>Projects | Off, they take the place of the project in the tab in use. On, File → New and Open start a new tab (or use the tab in use while its project is empty and untouched). Off, they replace the project in the tab in use, asking to save it first. | On, Off | On |
| **Units of new projects**<br>Projects | This project's own are on the page This project. | Metres, Centimetres | Metres |
| **Ask before dissolving across a sharp corner**<br>Questions | Dissolving where polygons meet at more than 30° makes one bent polygon, which shades badly. Delete is usually what's wanted there. | On, Off | On |
| **Look for new versions**<br>Updates | Nothing is sent but the question to GitHub. An installed copy looks for a new version when it starts and every few hours, downloads it while you work, and asks before it restarts. Off, the app never looks: download new versions from the project's Releases page instead. | On, Off | On |

### Interface

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Interface size**<br>Size | Text, buttons and panels, not your shapes. Also with Ctrl + Plus and Ctrl + Minus. How large everything but the shapes is, from 50% to 300%. Ctrl + Plus and Ctrl + Minus change it from anywhere, and Ctrl + 0 goes back to 100%. | 50% to 300% | 100% |
| **Layout buttons**<br>Bars and panels | How the layouts (Standard, UV Edit, Sculpt, Paint, Material) are shown on the right of the menu bar. | **Buttons with pictures**: Bigger buttons, each with a picture and a name; the layout in use is filled with the accent colour (the standard)<br>**Small tabs**: Small text tabs, the layout in use underlined: a slimmer menu bar | Buttons with pictures |
| **Project tabs**<br>Bars and panels | Each project open in the window has a tab: click one to switch, drag it to reorder, middle-click or × to close it, + for a new one. | **In the menu bar**: The tabs sit between the menus and the layout buttons, so the views keep all their height (the standard)<br>**On their own row**: The tabs get a row of their own above the menu bar, as in a web browser: more room for long names | In the menu bar |
| **Paint tools in the left bar**<br>Bars and panels | Otherwise they float along the bottom of the view. In Paint mode the paint tools (brush, eraser, projection, polygon fill, smudge, clone) and in Sculpt mode the sculpt tools. | On, Off | Off |
| **Right-click opens the quad menu**<br>Menus | A right-click in the viewport opens four short lists around the mouse. A right drag that turns the view never opens it. Off, a right-click does nothing. | On, Off | On |
| **Tool menu's look**<br>Tool menu | Press E for the tools of what you're working on. Every look holds the same tools in the same places. | **Continuous ring**: One solid band split by thin lines, like a dial; the highlighted slice lights up<br>**Inner edge**: Dark tiles; the highlighted one gets an accent bar along the edge facing the middle<br>**Outlined**: Dark tiles with a crisp edge; the highlighted one glows<br>**Solid tiles**: Grey tiles with a white border; the highlighted one fills with the accent colour<br>**List**: A list by the mouse, like the shape list (B) | Continuous ring |
| **Tap E to open**<br>Tool menu | Off: it shows only while you hold E. On: a tap opens the menu and keeps it open; tap E again to step through it, and Enter or Space to use a tool. Easier if holding a key is hard. Off: let go over a tool to use it. | On, Off | On |
| **Show keys around the ring**<br>Tool menu → More | On: each tool's key sits just outside its button. Off: the key shows in the middle, with the name of the tool you point at. | On, Off | On |

### Keys

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Selection keys**<br>Adding to a selection | For clicks, boxes, lassos, the brush and double-clicks alike. Which key adds to the selection and which takes away. A plain click or drag always starts a new selection; Alt + double-click selects a ring. | Ctrl adds, Shift removes, Shift adds, Ctrl removes, Ctrl flips, Ctrl adds, Alt removes | Ctrl adds, Shift removes |
| **Keyboard in the Keys window**<br>All the keys |  | As the computer's, US (QWERTY), UK (QWERTY), Norwegian, Danish, Swedish / Finnish, German (QWERTZ), French (AZERTY) | As the computer's |

### Mouse and pen

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **How you move the view**<br>Moving the view | Which mouse buttons turn, slide and zoom the view. Also chosen from the button in the viewport's bottom-right corner. | **Mouse only**: Right drag: orbit · Middle drag: pan · Wheel: zoom<br>**Alt + mouse**: Alt + left: orbit · Alt + middle: pan · Alt + right or wheel: zoom<br>**Mouse only, middle zooms**: Right drag: orbit · Middle drag: zoom · Shift + middle: pan<br>**Middle pans, Alt orbits**: Alt + middle: orbit · Middle drag: pan · Wheel: zoom<br>**Middle orbits**: Middle drag: orbit · Shift + middle: pan · Wheel: zoom | Mouse only |
| **Orbit and zoom around the point under the mouse**<br>Moving the view | Off: around the middle of the view. | On, Off | On |
| **Show the turning point while orbiting**<br>Moving the view | While you orbit, a small ring marks the point the view turns around (and, when zooming with a drag, the point it moves towards) | On, Off | On |
| **Alt + mouse works in every scheme**<br>Moving the view | Alt with the left, middle and right button always turns, slides and zooms, whichever way you chose above. | On, Off | On |
| **Invert orbit direction**<br>Moving the view → More | The view turns the other way as you drag. | On, Off | Off |

### Viewport

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Look of the view**<br>Look | Its backdrop, grid and light. | **Standard**: One smooth grey gradient from top to bottom, a clear grid, and shapes lit from the camera so their fronts read bright: the standard<br>**Studio**: A lighter grey studio with a horizon, a stronger light from above, a soft shine and soft shadows under objects, so shapes show their form<br>**Dusk**: A cool blue-grey sky over a darker ground, a warm light from above with cool blue shade, and soft shadows: calm, with some mood<br>**Classic**: The darker, softly lit look the viewport had before: a dark grey sky over a darker ground<br>**Custom**: Your own colours and lights, set below | Standard |
| **Backdrop at the top**<br>Your own look | In a look of your own: Look of the view → Custom. | A colour | #65676b |
| **Backdrop at the horizon**<br>Your own look | In a look of your own: Look of the view → Custom. | A colour | #46474b |
| **Backdrop at the bottom**<br>Your own look | In a look of your own: Look of the view → Custom. | A colour | #2d2e31 |
| **Horizon line**<br>Your own look | In a look of your own: Look of the view → Custom. | On, Off | Off |
| **Grid colour**<br>Your own look | In a look of your own: Look of the view → Custom. | A colour | #b4b6ba |
| **Grid strength**<br>Your own look | In a look of your own: Look of the view → Custom. | 0 to 4 | 2.2 |
| **Light from above**<br>Your own look | In a look of your own: Look of the view → Custom. The key light, from the front, above and left: shapes show their form. | 0 to 2 | 0.25 |
| **Light from the camera**<br>Your own look | In a look of your own: Look of the view → Custom. Light from where you look: fronts read bright and flat. | 0 to 2 | 0.42 |
| **Shine**<br>Your own look | In a look of your own: Look of the view → Custom. A soft highlight where the light reflects towards you. | 0 to 1 | 0.06 |
| **Warm light, cool shade**<br>Your own look | In a look of your own: Look of the view → Custom. 0 for white light; towards 1 the light warms and the shade turns blue. | 0 to 1 | 0 |
| **Soft shadows**<br>Your own look | In a look of your own: Look of the view → Custom. A soft shadow on the ground under each object. | On, Off | Off |
| **Grid lines**<br>Views | Also stepped through with the grid button on the left palette. | **Every 1 m**: Grid lines every metre: the calmest ground<br>**Every 50 cm (quarters)**: Each metre square cut into four: lines every 50 cm<br>**Every 10 cm (fine)**: Thin lines every 10 cm, for placing things precisely | Every 1 m |
| **Four views**<br>Views | Perspective, top, front and right at once. | On, Off | Off |
| **Clicking the view dice makes the view flat**<br>Views | Clicking the view dice in the bottom-left corner (or snapping to it with Ctrl while orbiting) also makes the view flat, with no perspective, so lines line up. Orbit away and it goes back to perspective. | On, Off | Off |
| **Cavity**<br>Shown over shapes | Ridges brighter and creases darker, so the form reads. Brighten ridges and darken creases on the surfaces, so edges and the shape's form read clearly at a glance. Only how it looks: nothing about the shape changes. | On, Off | On |
| **Soft corners**<br>Shown over shapes | Darker where surfaces meet and in deep folds. Darken surfaces a little where they meet and in deep folds, so pieces sit together and a sculpt's forms read. Only how it looks: nothing about the shape changes. Other programs call it ambient occlusion. | On, Off | Off |
| **Show hard edges**<br>Shown over shapes |  | On, Off | On |
| **Show seams**<br>Shown over shapes |  | On, Off | Off |
| **Show normals**<br>Shown over shapes → More | A short line shows which way each selected polygon faces. | On, Off | Off |
| **Show triangles**<br>Shown over shapes → More | How the export cuts polygons for a game engine. Draw faint lines where every shown shape's polygons are cut into triangles, exactly as the export cuts them for a game engine: see a long thin triangle or a bent polygon's fold before the game does. | On, Off | Off |
| **Show collision**<br>Shown over shapes → More | Every object's collision, not only the selected ones'. Outline every object's collision shapes (Wrapped, Wrapped in parts, A box), as a game engine will make them. Off, only the selected objects' are outlined. | On, Off | Off |
| **Bake seams**<br>Shown over shapes → More | Where a normal map's bake would show a line. Before baking a normal map, see where it will show on the selected objects: red where a seam runs along a smooth edge (the bake shows a thin line there), yellow where a hard edge has no seam (the bake smears the shading across). Move seams onto hard edges, or soften the edge. | On, Off | Off |
| **Numbered checker per object**<br>Shown over shapes → More |  | On, Off | Off |
| **The sun turned**<br>The Realistic preview's light → More |  | 0° to 360° | 0° |
| **Surroundings**<br>The Realistic preview's light → More | What surrounds the model: the light it gets from all round and what shiny surfaces reflect. Studio lights shows metal and gloss most clearly. | Studio lights, Outdoors, Sunset | Studio lights |
| **Exposure**<br>The Realistic preview's light → More | Each step up doubles the light, each step down halves it. | -4 to 4 | 0 |

### Colours and sizes

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Accent colour**<br>Interface | Marks what is active: the mode, the chosen option, the selection. The Paint and Sculpt pages always use the quiet Slate, which doesn't fight the colours you paint. | Red, Blue, Marine green, Plum, Olive, Petrol blue, Slate | Red |
| **High contrast**<br>Selection | What is selected is drawn larger, and every dark rim twice as wide. Selected and hovered points, edges and polygons drawn larger, and the dark rims round everything drawn over a model or a texture twice as wide, so they stand out still more. | On, Off | Off |

### Selecting and snapping

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Select only visible**<br>Selecting | Boxes, lassos and the brush pass over what lies behind. When on, the box, lasso and brush only select what you can see. When off (the standard), they select through the shape, catching its far side too. | On, Off | On |
| **Back to the Model mode when nothing is selected**<br>Selecting | Off (standard): with nothing selected in the Points, Edges or Polygons mode, click a shape to select it and carry on in the mode. On: selecting nothing there goes back to the Model mode, where a click selects a shape. | On, Off | Off |
| **Snapping on**<br>Snapping | While moving, rotating and scaling. The snapping button on the top palette turns it on and off. | On, Off | Off |
| **Snap to points**<br>Snapping |  | On, Off | On |
| **Snap to edges**<br>Snapping |  | On, Off | On |
| **Snap to polygons**<br>Snapping |  | On, Off | On |
| **Snap to the grid lines**<br>Snapping | The lines shown: every 1 m, 50 cm or 10 cm, as the grid button is set. | On, Off | On |
| **Snap moves to the kit grid**<br>Snapping | The project's own grid, for pieces that fit together. While snapping, moves land on the project's kit grid (Create → Modular kit) instead of the grid lines shown, so kit pieces line up edge to edge. | On, Off | Off |
| **Turns snap every**<br>Snapping |  | 1° to 90° | 15° |
| **Scaling snaps every**<br>Snapping |  | 1% to 100% | 10% |
| **Holding Ctrl while dragging flips snapping**<br>Snapping → More | For that drag only. Off: only the button turns snapping on and off. | On, Off | On |
| **Texture lock**<br>Moving things | Points you move leave the texture where it is on the surface. | On, Off | Off |
| **The gizmo's axes**<br>Moving things | Also the axes button on the top palette. | The world's, The object's own | The world's |

### UVs

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Cut corners sharper than**<br>Seam suggestions | Edges where the surface bends more sharply get a seam. A piece bent far round one edge stretches when laid flat. 180° cuts no corners. | 0° to 180° | 66° |
| **Cut along hard edges**<br>Seam suggestions | A normal map needs the UVs split there. Every hard edge gets a seam: a normal-map bake needs the UVs split wherever the shading breaks. Off: only corners and what pieces need to lie flat. | On, Off | On |
| **Hide cuts**<br>Seam suggestions | Where cuts go that only make a piece lie flat (Suggest seams, and Unwrap on a closed piece). | **Underneath and at the back**: Cuts go where a prop is least seen: facing down, or away from the Front view<br>**Underneath**: Cuts go on the parts facing down, wherever they face round the sides<br>**At the back**: Cuts go on the parts facing away from the Front view, top or bottom alike<br>**Anywhere (shortest cuts)**: Cuts are as short as can be, wherever they fall: for shapes seen from all round<br>**Where the player doesn't look**: Suggest seams looks at the shape from the player's cameras (UV → Settings → Player view) and puts cuts where they never or rarely see it. Unwrap's own cuts go underneath and at the back. | Underneath and at the back |
| **Stretch budget for every piece**<br>Seam suggestions → More | Pieces are cut further until they stretch less than this. When on, Suggest seams and Unwrap cut each piece further, a slit at a time from its worst place to its border, until no polygon is more than this many times off. Pieces given a budget of their own (UV → Pieces → Stretch budget) keep theirs. | On, Off | Off |
| **The stretch budget**<br>Seam suggestions → More | The most a polygon may be stretched or off in size. | 1.05× to 10× | 2× |
| **Unwrap method**<br>Unwrapping | How each piece is laid flat. | **Automatic**: Each piece is laid flat all three ways and keeps the one that lies most evenly. Always the same choice for the same piece; slowest of all.<br>**Keep shapes**: Every small part keeps its angles, so a texture's squares stay square. Sizes may drift across a strongly curved piece. Fast: the standard way.<br>**Keep shapes, smoother**: Like Keep shapes, but the angles are first evened out over the whole piece, so curved pieces (a head, a dome) drift less. A little slower.<br>**Keep sizes**: Every part keeps its real size, so the texture's pixels are the same size all over the piece, at the cost of a little bending of angles. The slowest. | Keep shapes |
| **Straighten strips when unwrapping**<br>Unwrapping | When on, a piece made only of square-cornered quads (a cylinder's side, a bevel's strip) unwraps as a perfectly straight grid. | On, Off | On |
| **Unwrap as seams change**<br>Unwrapping | When on, marking or clearing seams lays the pieces around them flat again at once. Off: only the seam marks change, until you Unwrap. | On, Off | On |
| **Strip corners within**<br>Unwrapping → More | How far a quad's corners may be from square for its piece to count as a strip. Raise it for strips round tight curves; lower it to straighten only truly square ones. | 0° of square to 60° of square | 25° of square |
| **Space between pieces**<br>Packing | Keeps colours from bleeding from one piece to the next. The gap between pieces, in texture pixels (half of it to the square's edges). 16 px suits a 2048 texture. Until you choose a gap yourself, a small texture with many pieces gets 8 px, so they aren't squeezed. | 0 px to 256 px | 16 px |
| **How finely pieces are fitted**<br>Packing |  | **Fast**: Pieces are fitted on a coarse grid: quick, with a little more space lost<br>**Standard**: Pieces are fitted on a grid as fine as half the padding<br>**Best**: Pieces are fitted on the finest grid: the tightest fit, and the slowest | Standard |
| **Turn pieces to fit**<br>Packing | Pieces may be turned (lined up with the square, and a quarter turn) to fit better. | On, Off | On |
| **Stack identical pieces**<br>Packing | Pieces of exactly the same shape share the same texture space. | On, Off | Off |
| **A texture per material**<br>Packing → More | Each material's pieces fill a square of their own, as separate texture sets. | On, Off | On |
| **A texture per object**<br>Packing → More | Each object's pieces fill a square of their own. | On, Off | Off |
| **Keep the grain**<br>Packing → More | Pieces are never turned, so wood and brick lie the same way. A piece's own grain setting (UV → Pieces → Packing for the selection) wins. | On, Off | Off |
| **Pack gives more texture where the player looks closest**<br>Packing → More | The player's cameras are set in UV → Settings → Player view. | On, Off | Off |
| **More texture where wear is painted**<br>Packing → More | Pieces with sharp outer edges and corners, where wear, chips and edge highlights get painted, get up to half again as much texture across; flat pieces a little less. | On, Off | Off |
| **How much Relax evens out**<br>Relaxing | More steps even stretched UVs out further; a few just smooth them a little. | 1 steps to 1000 steps | 60 steps |
| **Suggests seams**<br>What Auto-unwrap does |  | On, Off | On |
| **Unwraps every object whole**<br>What Auto-unwrap does |  | On, Off | On |
| **Straightens pieces made of quads**<br>What Auto-unwrap does |  | On, Off | On |
| **Sets the project's texel density**<br>What Auto-unwrap does |  | On, Off | On |
| **Packs every piece**<br>What Auto-unwrap does |  | On, Off | On |
| **Makes lightmap UVs**<br>What Auto-unwrap does |  | On, Off | On |
| **Keep old unwraps by itself**<br>Unwrap History | Each time you unwrap, pack or lay pieces out anew. Unwrap History keeps the unwrap and the painting as they were before a big change, in the project. What you keep there yourself, and what going back to a version replaces, is kept either way. | On, Off | On |
| **Old unwraps kept**<br>Unwrap History | The newest; fewer when they are big. Fewer make smaller project files. The next version kept lets the oldest ones go. | 1 to 10 | 10 |

### Painting

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Show the grid on the Paint page**<br>The view while painting | Off, only the model shows. | On, Off | Off |
| **How strongly a picture over the view shows**<br>Stencils and decals | A stencil's, or the projection brush's. The same as Shown in the Paint tab, and kept for the next time. It changes only what you see, not what you paint. | 5% to 100% | 50% |
| **Size of a new decal**<br>Stencils and decals | How much of the view it fills when you lay it. Never more than about half of the shape it lies on, however big this is. Its box on the model sizes it afterwards. | 5% to 100% | 30% |

### Baking and exporting

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Textures**<br>Exported textures | How your painted textures go out: inside a glTF file (always PNG, as glTF wants), or beside an OBJ file and named in its materials. | PNG, TGA, Leave out | PNG |
| **Space painted beyond pieces**<br>Exported textures | Keeps the colour around a piece from showing at its seams. How far each piece's colours are spread past its edges, so the game's smaller copies of the texture don't pull in the colour around it. More helps textures seen from far away. | 0 px to 64 px | 16 px |
| **Crisp pixels**<br>Exported textures | Sharp squares in the game, for pixel art. | On, Off | Off |
| **An STL file's units**<br>For 3D printing | Millimetres is what every slicer reads. | Millimetres, Centimetres, Metres, Inches | Millimetres |
| **Merge the shapes into one solid**<br>For 3D printing |  | On, Off | On |

### Scripts

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Time limit**<br>Limits for each run | A script that runs longer is stopped, and nothing it did is kept. From 1 second to 10 minutes. Type 90 for 90 seconds, or 2 min. It keeps a script with an endless loop from holding up your work. | 1 s to 10 min | 10 s |
| **Memory limit**<br>Limits for each run | A script that uses more is stopped, and nothing it did is kept. From 32 MB to 2,048 MB (2 GB). Raise it for a script that does a lot of work on heavy shapes. | 32 MB to 2048 MB | 256 MB |

### Saving and backups

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Save backup copies in the background**<br>Backup copies | Offered at the next start if the app ever closes without saving. While you work, the app saves a backup copy of your scene in the background, only when something changed. They never replace your project file: saving does that. | On, Off | On |
| **Minutes between backup copies**<br>Backup copies | Counted from the first change since the last copy. | 1 min to 30 min | 5 min |
| **Backup copies kept**<br>Backup copies | More copies let you go further back after a crash. A heavy scene takes tens of MB per copy. | 1 to 20 | 5 |

### Speed and memory

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Smooth outlines**<br>Drawing | Turn it off if the view feels slow. How smooth the outlines of shapes are drawn. | **Automatic**: 4×, or Off on a computer without a graphics card in use, where 4× would make every frame several times slower (the standard)<br>**4×**: Each pixel is drawn from four samples, so the outlines of shapes look smooth. A little more work for the graphics card<br>**Off**: The quickest, for a slow computer: the outlines of shapes show small steps. Edges, points and the grid stay smooth | Automatic |
| **Steady frame rate**<br>Drawing | Stops the flicker some screens have. Some screens with a variable refresh rate (FreeSync, G-Sync) flicker when the app draws unevenly. Drawing at the screen's own steady pace stops it. | **While painting**: Draw steadily on the Paint and Sculpt pages, where the most changes with each move of the mouse: stops the flicker some FreeSync and G-Sync screens show (the standard)<br>**Always**: Draw steadily on every page: for a screen that flickers elsewhere too. Uses a little more power<br>**Off**: Draw only when something changes: the least power; a screen with a variable refresh rate may flicker | While painting |
| **Tabs sleep**<br>Memory | A sleeping tab gives back memory and wakes as you left it. A tab you leave goes to sleep: what is costly to keep ready (its shapes and textures on the graphics card, worked-out pictures) is let go of, and everything else is kept, unsaved changes included. When the computer runs low on memory, tabs sleep at once (unless this is Never). | **Straight away**: A tab sleeps as soon as you use another: the least memory used, but coming back to a big project takes a moment while it wakes<br>**After 2 minutes**: A tab sleeps two minutes after you leave it, so switching back and forth is instant (the standard)<br>**After 10 minutes**: A tab sleeps ten minutes after you leave it<br>**After 30 minutes**: A tab sleeps half an hour after you leave it<br>**Never**: Tabs never sleep: each keeps everything ready, even when the computer runs low on memory | After 2 minutes |
| **Undo memory**<br>Memory | The oldest steps go when it is full; the newest always stays. Undo keeps steps until they fill this much memory, then forgets the oldest first. There is no limit on the number of steps. | **256 MB**: For a computer short of memory: fewer steps can be undone<br>**512 MB**: For a computer short of memory: fewer steps can be undone<br>**1 GB**: Enough for most sessions on a computer with 4 GB or more<br>**2 GB (standard)**: Enough for a long session on a computer with 8 GB or more<br>**4 GB**: For very long sessions on a computer with plenty of memory<br>**8 GB**: For very long sessions on a computer with plenty of memory<br>**Unlimited**: Keep every step until the app closes. A very long session with large meshes can then use a lot of memory | 2 GB (standard) |

### This project

| Setting | What it does | Choices | Standard |
|---|---|---|---|
| **Units**<br>Measuring | Only how sizes are shown and typed, never the shapes. | Metres, Centimetres | Metres |
| **Kit grid**<br>Modular kit | The step a modular kit's pieces are sized to. | 0.01 m to 100 m | 1 m |
| **Kit-sized shapes**<br>Modular kit | New shapes are made at the kit grid's size instead of 1 m, their outside sizes whole steps of it. Saved with the project. | On, Off | Off |
| **Texture size**<br>Textures and UVs | The width and height textures are made for. | 256 px, 512 px, 1024 px, 2048 px, 4096 px, 8192 px, 16384 px | 2048 px |
| **Texture on each metre**<br>Textures and UVs | The texel density Set texel density aims for. | 1 px/m to 100000 px/m | 512 px/m |
| **Mend UVs after each edit**<br>Textures and UVs | What an edit squashed or stretched is laid out again. When on (standard), each modelling edit lays out again the UVs it broke (squashed, stretched, mirrored or far off in size), around the UVs it kept. Off: edits leave UVs as they come out, for you to unwrap. | On, Off | On |
| **Mend when stretched**<br>Textures and UVs → More | A polygon an edit changed counts as broken when it is stretched this many times more one way than the other. Lower mends more. | 1.5× to 20× | 3× |
| **Mend when sized off**<br>Textures and UVs → More | A polygon an edit changed counts as broken when its texture is this many times bigger or smaller than the polygons' around it. Lower mends more. | 1.5× to 20× | 3× |

<!-- settings: end -->

## Shortcuts

| Action | Shortcut |
|---|---|
| Open or close Settings | `Ctrl + ,` (`Cmd + ,` on macOS) |
| Larger / smaller interface | `Ctrl + Plus` / `Ctrl + Minus` |
| Interface back to 100% | `Ctrl + 0` |

## Tips and common problems

- **Tip:** if the app is hard to see, start with **Interface size** at the top of the **Interface** page, then try **High contrast** on **Colours and sizes**, which makes what you've selected stand out.
- **Problem:** a row is grey and can't be changed. **Why:** it belongs to something that is off, such as how often backup copies are made when none are. **Fix:** switch that on; it is in the same section.
- **Problem:** in a small app window the pages aren't on the left. **Why:** there is no room for them: they are in the list at the top of the page.
- **Problem:** everything is suddenly larger or smaller. **Why:** Ctrl + Plus or Ctrl + Minus was pressed, perhaps meant for another program. **Fix:** press **Ctrl + 0**.
- **Problem:** at the start, the status bar says "Some settings couldn't be read, so they are the standard ones", and names them. **Why:** the settings file has a value this version doesn't know, mostly because a newer version wrote it. **Fix:** choose the ones it names again. All the others are as you left them.
- **Tip:** if you work on very large meshes for hours, look at **Speed and memory** now and then: if what undo uses is close to the limit and your computer has memory to spare, a higher limit lets you undo further back.
- **Problem:** undo stops before you got back to where you wanted. **Why:** the oldest steps were forgotten to stay within the undo memory (the status bar said so when it started). **Fix:** raise **Undo memory**, if your computer has the memory to spare.
- **Problem:** a setting seems to have changed by itself. **Why:** the quick switches (the Attributes panel's Units menu, the navigation button, the grid button) change the same settings. **Fix:** this is intended; set it back from either place.

- **Problem:** at the start, the status bar says "The app's settings file was damaged, so the copy kept from the time before is used". **Why:** the file with your settings, brushes, own boxes, library graphs and recipes couldn't be read, for example after a disk fault. The app keeps a copy of the one before, and used that. **Fix:** look through your brushes and library: only what you changed last may be missing. The damaged file is kept beside it (see below).
- **Problem:** "Another window of the app changed the same settings". **Why:** you have the app open twice. Brushes, own boxes, library graphs, recipes and recent projects from both windows are kept; so are two settings changed one in each window. Only when both changed the very same setting does the last window win. **Fix:** set it once more in the window you keep. A window shows what the other added after its next start.

## Where your settings are kept

In one file, `settings.json`, in the app's own folder (on Windows `%APPDATA%\\aventail\\data`): every setting on this page, the panel layouts, and what you made for every project: your brushes, own boxes, library graphs and unwrap recipes. **Open the settings folder**, on **Saving and backups**, shows it.

To move them to another computer, close the app there and copy the file. Of the settings, only those you changed are in it, so when a new version comes with a better standard value, you get it unless you chose another yourself.

Beside it, `settings.json.bak` is the one before, and `settings.json.damaged` one that couldn't be read, if that ever happened. `settings.json.before-standard` is the one from before you last put everything back. `settings.json.form-1` is a copy from before a version of December 2026 changed how the file is laid out; you can delete it once you're content.

Kept apart, in `app.ron`, are the window's size and place and which sections of the panels are folded.

## Related

- [Interface tour](interface-tour.md): where everything is.
- [Navigating the view](navigating-the-view.md): the navigation schemes in detail.
- [The Objects panel](objects.md): undo and redo.
- [Backup copies and crash recovery](autosave.md): the backup copies in detail.
- [Concepts](concepts.md): [undo history](concepts.md#objects-and-scenes).
