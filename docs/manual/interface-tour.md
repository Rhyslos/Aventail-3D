# Interface tour

> The app's window: what each area is for, how to rearrange it, and how to change its accent colour.

![The app window with the standard layout](../screenshots/2026-10-10-studio-look.png)

## When to use this page

Start here if you're opening the app for the first time, or if you've moved panels around and want to know how to get the standard layout back.

## Starting the app

While the app starts, the window shows a **splash screen**: the app's name and version, a progress bar, and what it is doing right now (*Starting the graphics…*, *Opening crate.avtl…*, *Checking for unsaved work from last time…*). It goes as soon as everything is ready, and if your last session ended in a crash, the offer to bring your work back follows straight after (see [Backup copies](autosave.md)).

![The splash screen: the app's cube icon, its name and version, a progress bar and what it is doing](../screenshots/2026-10-15-splash.png)

## The areas of the window

From top to bottom, left to right:

1. **Menu bar.** Every command lives in a menu, in this order: File, Edit, Create, Modes, Select, Tools, Mesh, UV, View, Window, Scripts, Help. A command that can't be used right now is greyed out; hover over it to see why.

   - The **File** menu saves and opens projects (see [Saving and opening projects](saving-and-opening.md)). **File → Quit** closes the app; it has no key on purpose, so a slip can't close it.
   - Each open project has a **tab** after the menus, with its name and a dot in the accent colour when there are changes you haven't saved (the window's title names the project in use too). Click a tab to switch, **+** for a new project, × or a middle click to close one (see [Working on several projects](working-on-several-projects.md)). **Edit → Settings… → Interface → Projects** can put the tabs on a row of their own above the menu bar instead.
   - The **UV** menu is grouped: point at **Seams**, **Turn and flip**, **Lay out**, **Pieces** or **Settings** to see what's in each, with Texture, Trim sheet and Check for baking in between.
   - The **Mesh** menu is grouped the same way:
     - **Build** (Extrude, Inset, Bevel, Groove, Bridge, Fill hole)
     - **Cut and join** (Slit, Loop cut, Connect, Weld)
     - **Remove** (Delete points, edges or polygons; Dissolve)
     - **Clean up** (Weld by distance now, see [Weld by distance](weld-by-distance.md); Quadify now, see [Quadify](quadify.md))
     - **Shading** (Smooth by angle, Mark hard and soft edges, Hard edges by angle, Flip and Fix normals)
     - **Shape and object** (Bake into shape, Split off, Join objects, Apply transforms, Apply mirror, Add edit layer)
   - The **Scripts** menu runs a script file on your project, stops one that's running, and shows or puts away the **Scripts** panel (also **Window → Scripts** or **F11**), where you write and try scripts and see what they print (see [Scripting](scripts.md)).
   - The **Help** menu opens the **User manual** and **Words used in the app** (the [Concepts](concepts.md) glossary) in your web browser, and has **Search for a command** ([Command search](command-search.md)), **Keys**, **Report a problem…** ([Reporting a problem](#reporting-a-problem)), and a **Developer** submenu whose **Add a heavy test shape** adds a 3-million-polygon shape to try how your computer copes (see [Heavy shapes](heavy-shapes.md)).
   - On the right are the **layout buttons**: one per [layout](concepts.md#viewing-the-scene) (an arrangement of the window for one kind of work), **Standard**, **Sculpt**, **UV Edit**, **Paint** and **Material**, each with a small picture of the mode it works in; the one in use is filled with the accent colour (see [Layouts](#layouts) below).
2. **Command palette** (the row of icons under the menus). One-click access to the tools you use most: undo and redo, the selection and transform tools, axis locks, primitives, groups, snapping and symmetry. The buttons are icons only: hover over one to read its name. The small arrow beside the select tool button opens a list of the three select tools. These work now:

   - Undo and redo, and the select tool button (it shows Box, Lasso or Paint select; click it or press **Q** for the next, see [Selecting](selecting.md)).
   - Move, Scale, Rotate and Transform, all three gizmos at once (**W**, **S**, **R**, **T**).
   - The X, Y and Z axis locks, the world or object axes button, snapping (see [Move, rotate and scale](transforming.md)) and symmetry (see [Symmetry](symmetry.md)).
   - The blue shape buttons (cube, cylinder, plane, sphere) and the group button (press **B** anywhere for a list of the basic shapes, and **Alt + B** for the rest and the [curves](curves.md); see [Primitives](primitives.md)).

   The others are dimmed, and hovering shows when each arrives. The magnifying glass at the right end opens [command search](command-search.md) (**Space** does too).
3. **Mode palette** (the column of icons down the left side). Decides *what kind of thing* your tools work on; see [Modes](#modes) below. Rest the mouse on a button for its name and what it does. Right under the Model mode is the **Edit pivot** switch: move an object's pivot instead of the object (see [Pivots and Edit pivot](pivots.md)).

   At the bottom are switches for the viewport: **Select only visible** (a box with faint hidden edges; filled with the accent colour when on, as it is as standard, so a box, lasso or brush only selects what you can see; see [Selecting](selecting.md)), and the grid button steps through three grid levels, from a line every metre (standard) to every 50 cm and every 10 cm, and back (filled with the accent colour while it shows more than the metre lines). See [Navigating the view](navigating-the-view.md#settings).
4. **Viewport** (the large area in the middle). The 3D view of your scene, with its own menu line along the top (View, Cameras, Display, Options, Panel) and buttons on the right of that line that you can drag to pan, zoom and orbit.

   - **The scene:** a calm grey sky over a slightly darker ground, with the horizon where they meet. A grid lies on the ground around the point you're looking at, a line every metre, fading out at its edges. The red line on the ground is the X axis, the blue one the Y axis, and the green one rising from the middle is Z, which points up.
   - **The views:** it can also show the top, front and right views, one at a time or all four at once (press **F5**). Labels in the corners tell you the view (*Perspective*, *Top*, ...) and the camera.
   - **In the bottom-left corner,** the view dice, a small cube that turns with the scene, shows which way you're looking (click a face, edge or corner to look from there; see [Navigating the view](navigating-the-view.md#the-view-dice)). The grid spacing stands above it, and a button beside it picks how shapes are drawn (shaded or wireframe, with or without edges; see [How shapes are drawn](viewport-display.md)).
   - **The button in the bottom-right corner** picks how the mouse moves the view.
   - **Your shapes:** a new scene is empty; shapes you create appear at its centre, and selected ones are outlined in the accent colour. [Curves](curves.md) are drawn as light lines, in the accent colour when selected. The selection is always drawn thickest and brightest, on top of everything else; **Edit → Settings… → Colours and sizes → High contrast** makes it larger still, with a dark rim (see [Settings](settings.md)). See [Navigating the view](navigating-the-view.md) and [Primitives](primitives.md).
5. **Modifiers palette** (the thin column beside the Attributes panel: on the right of the viewport, or of the UV Editor in the UV Edit layout, so it never sits between the two views; hidden in the UV mode, where nothing on it applies). Buttons for things that change a shape without destroying it. Its first is **Add edit layer** (a stack of sheets); see [Edit layers](edit-layers.md).

   - Under it, **Union**, **Subtract** and **Intersect** (a square and a circle overlapping); see [Booleans](booleans.md).
   - Then a button for each kind of [modifier](modifiers.md), grouped by family:
     - **Subdivide** (a dashed square with a rounded shape inside)
     - **Array** (three boxes in a row)
     - **Shell** (a bowl's wall cut through, its rims on top)
     - **Struts** (a box made of bars, a block at each corner)
     - **Live bevel** (a block with a rounded edge and a circling arrow)
     - **Scatter onto surface** (little cones standing on a hill)
     - **Add lattice** (a cage of dots pulled out on one side)
     - **Bend along curve** (a striped bar along a dashed arc)
     - **Shrinkwrap onto** (a sheet pressed onto a hump)
     - **Displace** (a block with a bumpy top, an arrow up and one down)
     - **Bend, twist or taper** (a bar curling over to the right)
     - **Remesh** (a ball covered by an even grid)
     - **Decimate** (a square of small triangles becoming big ones)
     - **Quadify** (a square with dots on its corners and a dashed line corner to corner)
     - **Weld by distance** (two blocks side by side, the points between them ringed)
     - **Weighted normals** (a bevelled box seen from the side, arrows straight up on its top and fanning round its corners)
     - **Triangulate** (a six-sided polygon cut into triangles, one in its middle)

   When the window is too short to show every button, an arrow at the column's foot (or top) says there are more that way: click it, or roll the mouse wheel over the column, to get to them. A button you can't use now is dim; click it and the status bar says what it needs.
6. **Attributes** panel (top right). Shows the settings of whatever is selected: its name and whether it's shown, and for a shape its size, segments and so on. Drag a value and the model changes as you go, or type one and press Enter. Sizes show in the project's units, metres or centimetres; the small arrows beside each value nudge it one step for fine tuning. Its menu line has Edit (copy and paste settings) and Units. See [The Attributes panel](attributes.md).
7. **Objects** panel (below Attributes). A tree of every object in your scene: click to select, double-click to rename, drag to put objects inside each other (see [Hierarchy](concepts.md#objects-and-scenes)), and click the eye to show or hide. Its menu line has Edit, View and Object menus. See [The Objects panel](objects.md). Beside it, as a second tab, **Edit layers** appears once you select an object with more than one layer of edits, or choose **Window → Edit layers**; see [Edit layers](edit-layers.md). Beside Attributes, the **Levels** tab shows the selected shape's [levels of detail](levels-of-detail.md); **Window → Levels** shows it or puts it away, and it comes back by itself when you select a shape with levels.
8. **Coordinates** (the slim band under the viewport). The selection's position, size and rotation, side by side on one line: type a value and press Enter (2,5 and 2.5 are the same, and 50cm works in metres too: [typing numbers](attributes.md#typing-numbers)), or drag the number sideways (positions are in the world; sizes and positions in the project's units, metres as standard). See [Move, rotate and scale](transforming.md#typing-exact-values).

   In this app **Z is up**: X and Y are the ground directions and Z is height (see [Axes](concepts.md#objects-and-scenes)). Rotation rows are named by the axis they turn around, **X**, **Y** and **Z**, in the axes' colours: Z turns left and right, X tilts forwards and back, Y rolls sideways. The panel is just tall enough for its rows; drag the gap above it to make it bigger or smaller.
9. **Status bar** (the bottom line). Says which mode you're in and how many objects are selected, reminds you which navigation controls are in use, and shows short messages, for example what was just undone or why something couldn't be done. When a message is too long to fit beside the text on the left, it is cut short with "…": rest the mouse on it to read it all.

## Modes

The mode palette sets what you're working on. The button filled with the accent colour is the active mode.

| Mode | You work on |
|---|---|
| Model | Whole objects, with everything inside them |
| Points | The [vertices](concepts.md#mesh-basics) of a mesh |
| Edges | The edges of a mesh |
| Polygons | The faces of a mesh |
| Sculpt | The shape itself, pushed and pulled with brushes like clay ([Sculpting](sculpting.md)) |
| UV | The [UV map](concepts.md#uvs-and-texturing), in the UV Editor and on the model: a click selects a whole [piece](concepts.md#uvs-and-texturing) ([The UV Editor](uv-editor.md)) |
| Paint | The model's textures, painted with a brush ([Painting textures](painting-textures.md)) |
| Material | [Material graphs](concepts.md#material-graphs): boxes joined by wires that make a seamless material, on the node canvas ([Material graphs](material-graphs.md)) |

You can also switch modes from the **Modes** menu, or press **1**, **2** or **3** for Points, Edges or Polygons (the same key again goes back to Model). Press **E** in any mode for that mode's tools ([The tool menu](tool-menu.md)). Points, Edges and Polygons show the parts of the selected shapes; see [Points, Edges and Polygons modes](modes.md).

In the Model mode, the **Edit pivot** switch on the mode palette (under the Model button) makes Move and Rotate move and turn the selected objects' pivots instead of the objects ([Pivots and Edit pivot](pivots.md)). In the UV mode, clicks select whole UV pieces and seams show in orange ([The UV Editor and the UV mode](uv-editor.md)).

The **Sculpt** mode (between Polygons and UV, a lump of clay) switches to the Sculpt layout, where the shape is shaped with brushes ([Sculpting](sculpting.md)); its page is plain, as Paint mode's. The **Material** mode (the last button, two boxes wired into a third) switches to the Material layout, where materials are built as a graph ([Material graphs](material-graphs.md)); the command palette's modelling tools are put away there, as in Paint mode.

## Drags follow the pull

One habit works with every tool: **pull the thing where you want it to go**. A drag in the viewport is measured from what it changes, not from a fixed direction on screen:
- a gizmo's arrow moves along its axis;
- an [extruded](extrude-and-inset.md) polygon comes out the way it faces, following the mouse;
- an [inset](extrude-and-inset.md) shrinks as you pull towards the polygon's middle;
- a [bevel](bevel.md) widens as you pull away from the edges.

Only when there's no way to follow (a polygon facing you straight on, or a drag that starts right on the middle) does dragging right mean "more".

## Rearranging panels

Attributes, Objects and Coordinates are **panels** you can rearrange around the viewport:

- **Move a panel:** drag it by its tab (the name at its top-left) and drop it where the highlight shows. Dropping it onto another panel's tab area stacks them as tabs.
- **Resize:** drag the gap between two panels, including the gaps around the viewport. A panel can be made as small as its tab and a little room.
- **Get the standard layout back:** **View → Reset panel layout** on the main menu bar.
- **Layouts:** the layout buttons on the right of the menu bar switch between whole arrangements. Each keeps its own changes; Reset panel layout resets the one in use.
  - **Standard:** the viewport, with Attributes, Objects and Coordinates round it.
  - **UV Edit:** the viewport and the [UV Editor](uv-editor.md) side by side, with a **UV settings** panel as a tab beside Attributes; see [Settings of the automatic UV tools](uv-settings.md).
  - **Paint:** the viewport and the UV Editor side by side, the Paint layers at the top right beside Objects, and the brush's settings in a **Paint** tab beside Attributes under them. Paint mode switches to it and back; see [Painting textures](painting-textures.md).
  - **Material:** the **Material graph** canvas in the main area with the viewport as a tab behind it, and the **Shelf** under it (your own boxes, see [Material graphs](material-graphs.md#your-own-boxes)). The **Preview** is at the top right, with Attributes, Objects and Coordinates as tabs under it. The Material mode switches to it and back; see [Material graphs](material-graphs.md).
- **More panels:** **Window → UV Editor** adds the editor to the layout you're in, or puts it away; **Window → Edit layers** does the same for the Edit layers tab.

The viewport has no tab (its menu line takes that place), so it stays where it is while the others move around it. Panels can't be closed or pulled out into separate windows, so you can't lose one by accident. Your arrangement and the window size are remembered the next time you open the app.

## Windows and menus

Every window the app opens (Export, Settings, Check for baking, About, and the questions it asks) is built the same way, so once you know one you know them all:

- **The title bar** names the window. Anything that decides the rest sits beside the name: Export's **Made for**. The **×** on the right closes it.
- **A side list** on the left, in windows with more than one part (Export, Settings). Click a section to show it. A word on the right of a section tells you its state, such as **on** or **off**. Sections only appear once there is something in them.
- **Settings in rows**: the name on the left, the control on the right, under small headings. Two to four choices sit side by side in one box (*Metres | Centimetres*): click the one you want. Longer lists open from a box with a small arrow. A setting with a small lock is fixed by another choice (an export preset); the window says where to change it.
- **The footer** at the bottom: the main button on the right, filled in the accent colour (**Export…**, **Done**, **Save**), with **Cancel** beside it. **Enter** presses the main button and **Esc** closes the window; neither does anything to the page behind it. While you are typing in a field, Enter ends the typing first.

A question (such as *Save changes?*) dims the rest of the app until you answer it, so nothing changes behind it. In some questions a slip would matter: merging layers anyway, remeshing a heavy shape, letting a script reach files, restarting for an update. There **Enter** presses the button that changes nothing.

### Windows without a mouse

Every window, question and list can be used with the keyboard alone. **Why it is there:** some people can't use a mouse, some see the screen through a screen reader, and for the rest it is often quicker.

| Key | What it does in a window |
|---|---|
| `Tab`, `Shift + Tab` | To the next thing, or the one before, round and round. Never to what lies behind the window |
| `Space` | Presses the button, ticks the box, or opens the list the keyboard is on |
| `Enter` | Presses the button the keyboard is on; on nothing in particular, the main button |
| `↑` `↓` `←` `→` | To what lies that way, in a list and between buttons |
| `Esc` | Closes the window. In a number or a list, it leaves that first |

- **A frame** in the accent colour, with a dark line inside it, shows where the keyboard is, once you have used a key. With a mouse you never see it.
- **A window opens with the keyboard on its title**, so `Enter` works at once. A question opens on its safe button.
- **Closing it** puts the keyboard back where it was.
- [Search](command-search.md) with `Space` is the quickest way to open a window: *export*, `Enter`.

### The main window with the keyboard

In the bars and panels of the main window the same keys work, once the keyboard is in one of them. **What belongs together is one stop for `Tab`**, so you get past it with one press: a row of tools, a panel's menus, its tabs, a shelf of brushes, a list.

| Key | What it does in a bar or a panel |
|---|---|
| `Tab`, `Shift + Tab` | To the next bar, list or field, or the one before. You come back to where you were in it |
| `←` `→` `↑` `↓` | From button to button in a row, from row to row in a list |
| `→`, `←` in a list | Into the row's own buttons, such as the eye, and back |
| `Home`, `End` | To the first and the last of the row or list |
| `↑` `↓` in a number | A step more or less, as its small arrows do |
| `Enter` in a number or a name | Takes what you typed; the keyboard stays there |
| `Esc` | In a field, puts back what was there. On a button, or with nothing typed, it goes back to the view. Your selection stays |

![Left: the frame round a number the panel scrolled to. Right: the view dice's sides as a list, the first one framed.](../screenshots/2026-12-30-keyboard-frame.png)

A panel scrolls by itself to what the keyboard is on. After you rename an object the keyboard is on its row, and when a button greys out or goes, on the one next to it.

### Getting about without a mouse

In the 3D view `Tab` steps [back to the Model mode](modes.md), as always. These keys take you into the rest of the window and back:

| Key | What it does |
|---|---|
| `F6`, `Shift + F6` | To the next part of the window, or the one before: menus, projects and layouts, tools, left bar, view, panels |
| `F10` | Opens the menus. `←` and `→` go to the next menu, or into a list and out of it; `Esc` closes them |
| `Esc` | Back to the view you used last |
| `Shift + F10` | Opens what a right click opens, on what the keyboard is on |
| `Space` in the view | The [command search](command-search.md). It finds panels and fields too: *position x*, *objects* |

**Each part remembers where you were in it.** Where several panels share one place, `F6` goes to their tabs first: the arrows choose another panel, `Enter` opens it, and `Tab` goes into it.

**On a button, the tools' keys go on working.** `W` takes the Move tool and `Ctrl + Z` undoes. Only `Space`, `Enter` and the arrows belong to the button.

**Not yet possible with keys alone:** turning the view, choosing one point or edge, and joining boxes in the [material graph](material-graphs.md) by a wire. That is being worked on.

### Which part the keys belong to

A few keys mean one thing in the 3D view and another in the [UV Editor](uv-editor.md) or on the [material graph](material-graphs.md). `X` cuts a [slit](slit.md) in the shape, or cuts UVs apart; `H` and `Z` frame what you see there; `E` opens that part's tools.

**They belong to the part you clicked last,** or reached with `F6`. It doesn't matter where the mouse rests. While one of those two is in sight, a **thin line** shows which part it is. Clicking a tool or a menu doesn't change it. A [layout](#layouts) opens with the keys in its main part.

**This is new:** it used to be the part under the mouse. The first time a key goes elsewhere than you point, the status bar tells you.

![The UV Edit layout with a thin line round the UV Editor, the part clicked last; the status bar says that H went there though the mouse is over the 3D view.](../screenshots/2026-12-30-part-in-use.png)

### With a screen reader

A screen reader, such as Windows' own Narrator (`Ctrl + Windows + Enter` turns it on and off), is told:

- **what the status bar says**, as it is said: *Undone: Move.*, *Nothing to undo.* Mistakes, and answers to a key that did nothing, come at once. While you drag something it is quiet, and tells the end of it.
- **the mode and what is selected**, when they change;
- **the name of a window or question** as it opens, and of each thing in it;
- **in a [search](command-search.md)**, how many were found, and the one that is lit;
- **what a [script](scripts.md#the-console-line) prints.**

Everything you can press or fill in says what it is as you come to it: its name, its number with the unit, whether it is on or chosen, and **why it is greyed out** if it is. Rows of a list say where they stand, such as *Leg, 3 of 12*. The window has parts with names (the menu bar, the command palette, each panel). `F6` goes from one to the next and tells you its name, and your screen reader can do it its own way.

The 3D view, the UV Editor and the [material graph](material-graphs.md) say in a sentence what they show: *Perspective view, Shaded. Points mode, Move tool. Chosen: Table (mesh). 4 points selected. 1 m wide, 60 cm deep, 0 m high, at X 0 m, Y 0 m, Z 75 cm.* Ask your reader for the description of the view to hear it again after a change.

What a picture looks like can't be put into words, and painting or sculpting by hand needs eyes. The [console line](scripts.md#the-console-line) (`F11`) makes, moves and changes shapes by typing.

The menus on the menu bars have the same calm look: roomy rows, keys lined up on the right, and lines between groups of entries.

![The File menu: New, Open… and Open recent, then Save and Save As…, the export entries, and Quit, with their keys on the right](../screenshots/2026-10-16-file-menu.png)

## Layouts

A **layout** is a whole arrangement of the window kept for one kind of work, so you don't have to drag panels about every time you go from modelling to UVs to painting. The five buttons on the right of the menu bar switch between them:

| Button | Picture | What it's for |
|---|---|---|
| **Standard** | a cube | Modelling: the viewport with Attributes, Objects and Coordinates round it. |
| **Sculpt** | a lump of clay | Arranged as the Paint layout: the viewport with the sculpting brushes' shelf under it, Edit layers (with Objects) on the right over the Sculpt tab (with Attributes), on Sculpt mode's plain page ([Sculpting](sculpting.md#the-sculpt-page)). |
| **UV Edit** | a square cut into four | The viewport and the [UV Editor](uv-editor.md) side by side, in the UV mode. |
| **Paint** | a brush | The viewport and the UV Editor side by side with the Paint layers, in Paint mode ([Painting textures](painting-textures.md)). |
| **Material** | boxes joined by wires | The material graph's canvas with its preview, in the Material mode ([Material graphs](material-graphs.md)). |

The pictures are the same as the mode buttons on the left palette, because each layout goes with a mode. In a narrow window the buttons show only their pictures; point at one for its name. The layout in use is filled with the [accent colour](#accent-colour); point at a button to see what it's for. Click one to switch: the window changes arrangement and the mode follows. Each layout remembers your own changes to it.

**Prefer the slimmer look?** **Edit → Settings… → Interface → Layout buttons** offers **Small tabs** instead: the layouts' names in small text, the one in use underlined, and a menu bar a few pixels shorter. They work the same way. **Buttons with pictures** is the standard. See [Settings](settings.md).

## Interface size

Too small to read, or too large for your screen? **Ctrl + Plus** and **Ctrl + Minus** make the text, buttons and panels larger and smaller, and **Ctrl + 0** goes back to 100%. The status bar says how large it is now. It is also the first setting in **Edit → Settings…**, and is remembered. See [Settings](settings.md).

The window can be made as small as 960 by 600 of your screen's pixels, whatever scale Windows shows things at, so it fits half of a full HD screen.

### In a small window

A large interface leaves less room, just as a small window does. Everything can still be reached, from 75 to 200%:

- **Look for » at the end of a bar.** The buttons that have no room are in its list, with their pictures and names. Those you use least go there first; the tool you are using always stays on the bar. The tools along the top, the modes on the left, the painting and sculpting tools and the menus all do this.
- **The project tabs and the layout buttons** get a row of their own above the menus. In a very low window the menus are behind one button, **☰**, to the left of the tabs.
- **The panels share one place** beside the view, with their names as tabs: click one to bring it to the front. So the view and that panel are both large enough to use.
- **In a very small window the view is a tab too.** The one place then holds everything, and the view is in front.

Your own arrangement of the panels is kept meanwhile, and is back as soon as the window is large enough. Panels can be dragged about only then.

## Messages that stay

Most of what the app says stands in the status bar at the foot of the window until the next message. A few things are too important for that. They come in a **bar over the view**, under the menus, and stay until they are over or you close them with **×**:

![The bar over the view after a save that failed: "chair.avtl isn't saved: there is no room left on the disk", what to do, and the buttons Save as, Try again, Details and a cross](../screenshots/2026-12-30-a-save-that-failed.png)

- **A save that failed** ([Saving and opening projects](saving-and-opening.md)).
- **A damaged project,** with the save before it to open instead.
- **Backup copies that can't be written** ([Backup copies](autosave.md)).

The bar says what is wrong and what you can do, and its buttons do it. If there is more than one message, the gravest shows first, and the bar says how many come after it.

**When something took long,** such as a bake or a big export, the line that says it is done stays until you have looked at the window for a few seconds, even if other messages come. If you are in another program then, the app's button in the taskbar is lit once.

## Reporting a problem

**Help → Report a problem…** opens a window with what helps to find a fault: the app's version, your graphics card and the last messages. Write what happened at the top, and take out what you don't want to tell, such as names of your files: everybody can read the page. **Copy and open the page** puts the text on the clipboard and opens the page for it in your web browser, where you paste it with Ctrl + V. You need a GitHub account for that. The app sends nothing by itself.

## Accent colour

One colour marks what's active: the current mode (and later the current tool), the chosen option in a list, the layout in use (its button is filled with it), and selected text. It's red unless you pick another: **Edit → Settings… → Colours and sizes** offers Red, Blue, Marine green, Plum, Olive and Petrol blue (see [Settings](settings.md)). The whole app changes at once, and your choice is remembered.

## The user manual

**Help → User manual** opens this manual in your web browser. The app carries the manual with it, made for the version you have (installed, or in the zip from GitHub), so it opens straight from your computer and works without internet; a copy built from the source code opens the manual online instead. **Help → Words used in the app** opens it at [Concepts](concepts.md), the page explaining the app's words.

The manual is one long page:

- **Contents** on the left: the chapters, numbered, with the one you are reading opened out to its pages and the page you are on lit up. At the top it says how much you've read so far. On a narrow window or a phone the contents fold away behind the button at the top left; the line saying where you are opens them too.
- **Where you are** is named in the top bar (*2. Modelling › Bevel*), and a thin line along its bottom edge grows as you read.
- **Search**: press **/** or **Ctrl + K** (in the browser, not in the app), or click the box, and type. Every place whose words match is listed with the words around the match; the arrow keys and **Enter** go to one, and the words you typed are marked on the page until you press **Esc**. Pages with a match get a dot in the contents.
- **Theme**: the button at the top right switches between **Auto** (as your computer is set), **Light** and **Dark**, and remembers your choice.
- **Pictures**: click one to see it large; click again or press **Esc** to close it.
- **Links**: point at a heading and click the **#** beside it to copy a link to that spot. At the end of each chapter, cards lead to the one before and after.

Printing it leaves out the contents and the buttons, and starts each chapter and page on a new sheet.

## Shortcuts

Every key is listed in the **Keys** window: click **Keys** on the menu bar, after Help (see [Keyboard shortcuts](keyboard-shortcuts.md)). The most used:

| Action | Shortcut |
|---|---|
| New, open, save, save as | `Ctrl + N`, `Ctrl + O`, `Ctrl + S`, `Ctrl + Shift + S` |
| Settings | `Ctrl + ,` |
| Larger / smaller interface; back to 100% | `Ctrl + Plus` / `Ctrl + Minus`; `Ctrl + 0` |
| Search for any command by name | `Space` (see [Command search](command-search.md)) |
| The tool menu: every tool for what you're working on | `E` (see [The tool menu](tool-menu.md)) |
| Undo / redo | `Ctrl + Z` / `Ctrl + Y` (or `Ctrl + Shift + Z`) |
| Points, Edges, Polygons mode (again: back to Model) | `1`, `2`, `3` |
| Select, add, remove; box, lasso or brush | Click, `Ctrl` + click, `Shift` + click; drag, `Ctrl` + drag, `Shift` + drag (the standard pattern; see [Selecting](selecting.md)) |
| Move / rotate / scale / Transform (all three); back to selecting | `W` / `R` / `S` / `T`; `Q` (see [Move, rotate and scale](transforming.md)) |
| Next select tool (Box, Lasso, Paint select) | `Q` (while selecting) |
| Lock X / Y / Z; world or object axes | `Shift + X` / `Shift + Y` / `Shift + Z`; `L` |
| While dragging the gizmo: fine, snap, cancel | Hold `Shift`; hold `Ctrl`; `Esc` or right-click |
| Slide points along their edges | `Shift + Alt` + drag the Move gizmo (Points, Edges, Polygons modes) |
| Loop / ring | Double-click / `Alt` + double-click |
| Grow / shrink the selection | `Ctrl` + wheel (with a tool that has a count, like Bevel's segments, Loop cut's cuts or Extrude's bend segments: that count) |
| Select all / invert | `Ctrl + A` / `Ctrl + I` |
| Select connected (the whole part; in the UV Editor or the UV mode, whole pieces) | `Alt + A` |
| Delete the selection | `Delete` or `Backspace` (in the Points, Edges and Polygons modes, `Delete` deletes elements and `Backspace` dissolves them) |
| Frame everything / the selection | `H` / `Z` |
| Hide / isolate / show everything | `Shift + H` / `Ctrl + H` / `Alt + H` or `Ctrl + Shift + H` (see [Hide and isolate](hide-and-isolate.md)) |
| Copy; paste copies; paste instances | `Ctrl + C`; `Ctrl + V`; `Alt + V` (see [Copies and instances](copies-and-instances.md)) |
| Connect / Bridge / Weld (Weld onto a point) / Fill hole | `A` / `C` / `M` (`Ctrl + M`) / `J` |
| Straight back to the Model mode, tool put away, Edit pivot off | `Tab` |
| To the next part of the window; the one before; back to the view | `F6`; `Shift + F6`; `Esc` ([Getting about without a mouse](#getting-about-without-a-mouse)) |
| Open the menus; what a right click opens | `F10`; `Shift + F10` |
| Perspective, top, right, front view; all four | `F1`, `F2`, `F3`, `F4`; `F5` |
| Perspective or orthographic | `P` |
| Orbit, pan, zoom the view | Depends on your navigation controls; as standard right drag to orbit, middle drag to pan and the mouse wheel to zoom (`Alt` + left, middle or right drag work too). See [Navigating the view](navigating-the-view.md) |

## Tips and common problems

- **Colours:** the app is always dark, whatever your system prefers. The accent colour marks what's active. Palette icons are soft white, except the shapes you can create (cube, cylinder, plane, sphere), which are blue. The axes are always X red, Y blue, Z green, in the viewport, the palette's axis locks and next to the Coordinates fields; their letters are always shown too, so colour is never the only clue. Slightly dimmed icons are commands that aren't built yet.
- **Problem:** a key does something else than you expected, such as `X` cutting a slit instead of the UVs. **Why:** it belongs to the part you clicked last, not to the one you point at. **Fix:** undo with `Ctrl + Z`, click the part you mean (it gets the [thin line](#which-part-the-keys-belong-to)), and press the key again.
- **Problem:** the panels are in a strange arrangement after an update. **Why:** a saved layout from an older version didn't fit. **Fix:** the app replaces it with the standard layout automatically and says so in the status bar; if it still looks wrong, use **View → Reset panel layout**.
- **Problem:** the viewport shows a tab after you dropped another panel onto it. **Why:** when two panels share the space, both keep their tabs so neither gets lost. **Fix:** drag the other panel back out, or use **View → Reset panel layout**.
- **Problem:** on Linux, the app says a library "could not be loaded". **Fix:** install the library it names with your package manager (on Ubuntu, for example, `libxkbcommon-x11-0` and `mesa-vulkan-drivers`).

## Related

- [Navigating the view](navigating-the-view.md): orbit, pan and zoom, the navigation controls, and the grid settings.
- [The Objects panel](objects.md): selecting, naming, grouping, hiding, deleting and undo.
- [Concepts](concepts.md): the ideas behind the tools.
