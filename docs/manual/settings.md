# Settings

> The app-wide preferences in one place: how large everything is, the accent colour, how the layouts are shown, where the project tabs sit, how the selection is drawn, metres or centimetres, the tool menu's look, how the mouse moves the view, the grid, how much undo may keep, and backup copies.

![The Settings window, showing the Interface section with Interface size at the top](../screenshots/2026-12-29-settings.png)

## When to use it

Whenever you want to change how the app behaves for you, rather than something in your scene. Your choices are remembered the next time you open the app.

A few of these settings also have a quick switch where you use them while working. They show and change the same value as Settings, so use whichever is closer:
- The **Units** menu in the [Attributes panel](attributes.md) (this project's units: metres or centimetres).
- The **navigation controls** button in the viewport's bottom-right corner (see [Navigating the view](navigating-the-view.md)).
- The **grid button** at the bottom of the left palette.

## How to use it

This window has the settings for the whole app. Menus that hold some of them too (the viewport's **Display** and **Options** menus) end with **All settings…**, which opens it. Choices that belong to one tool or one view stay where you use them, and are remembered too: the viewport's **Display** menu has some that aren't here ([How shapes are drawn](viewport-display.md)), the UV tools have [their own settings](uv-settings.md), and the Export window remembers your last export.

**Is everything too small to read, or too large?** Hold **Ctrl** and press **Plus** or **Minus**, from anywhere in the app, until it reads well. **Ctrl + 0** goes back.

1. Open **Edit → Settings…** on the main menu bar, or press **Ctrl + ,** (Ctrl and the comma key).
2. Pick a section on the left: **Interface**, **Viewport**, **Undo**, **Autosave** or **Scripts**.
3. Click a choice. It takes effect at once: there is nothing to confirm.
4. Close the window with **Done**, the **×** in its corner, **Enter** or **Esc**, or press **Ctrl + ,** again.

![The Settings window: sections listed on the left, the Interface section's accent colours and units on the right, Restore standard and Done in the footer](../screenshots/2026-10-16-settings-window.png)

**Restore standard** (bottom left of the footer) puts every setting in this window back as it was when the app was new. It asks first, and **Undo restore** brings all of them back as long as the window is open. Your panel layout is kept (to reset that, use **View → Reset panel layout**), and so are this project's units and the colours of your own **Custom** look.

## Settings

| Section | Setting | What it does |
|---|---|---|
| Interface | **Interface size** | How large the text, buttons and panels are: 100% as standard. **−** and **+** go in steps of ten from 75% to 200%; drag or type the number for anything from 50% to 300%; **Back to 100%** undoes it. It comes on top of the scale you have chosen in Windows. The shapes in the 3D view keep their size. On a small window, a large interface leaves less room for the view: the project tabs and layout buttons then get a row of their own above the menus. |
| Interface | **Accent colour** | The one colour that marks what's active: the current mode, the chosen option, the selection. Red as standard; Blue, Marine green, Plum, Olive, Petrol blue or Slate instead. The Paint page always uses the quiet Slate, so highlights don't fight the colours you paint. |
| Interface → Layouts | **Buttons with pictures** / **Small tabs** | How the [layouts](interface-tour.md#layouts) are shown on the right of the menu bar. **Buttons with pictures** (standard): bigger buttons, each with a picture and a name, the one in use filled with the accent colour. **Small tabs**: just the names in small text, the one in use underlined, and a slightly slimmer menu bar. Both switch layouts the same way. |
| Interface → Projects | **Tabs: In the menu bar** / **On their own row** | Where the [tabs](working-on-several-projects.md) of the open projects sit. **In the menu bar** (standard): between the menus and the layout buttons, so the views keep all their height. **On their own row**: a row above the menu bar, as in a web browser, with more room for long names. |
| Interface → Projects | **Tabs sleep** | When a [tab](working-on-several-projects.md#sleeping-tabs) you've left puts away what it holds ready to draw, to free memory: **Straight away**, **After 2 minutes** (standard), **After 10 minutes**, **After 30 minutes** or **Never**. When the computer runs low on memory, tabs sleep at once unless this is Never. Nothing is lost either way. |
| Interface → Projects | **New and Open start a new tab** | On (standard): File → New and Open start a new tab, or use the tab in use while its project is empty and untouched. Off: they replace the project in the tab in use, asking to save it first. See [Working on several projects](working-on-several-projects.md). |
| Interface → Seeing the selection | **High contrast** | Off (standard): the selection is drawn thicker and brighter than anything else, on top. On: selected and hovered points, edges and polygons are drawn larger still, with a dark rim, in the viewport and the UV Editor, so they stand out on any colour. Handy on a busy model, a bright texture, or a screen that's hard to read. Also found by [command search](command-search.md). |
| Interface → Tool menu | **Look** | How the tool menu (E) looks: **Continuous ring** (standard), **Inner edge**, **Outlined**, **Solid tiles**, or a **List** like the shape list. Same tools, same places, same keys. See [The tool menu](tool-menu.md). |
| Interface → Tool menu | **Show keys around the ring** | On (standard): each tool's key sits just outside its button. Off: the key shows in the middle, with the tool's name. |
| Interface → Tool menu | **Tap E to open** | On (standard): a tap opens the menu and keeps it open. Off: it shows only while you hold E. |
| Interface → Quad menu | **Right-click opens the quad menu** | On (standard): a right-click in the viewport opens four lists of commands around the mouse. Off: a right-click does nothing. See [The quad menu](quad-menu.md). |
| Interface → Paint tools | **Paint tools in the left bar** | Off (standard): in Paint and Sculpt mode the tools float along the bottom of the viewport. On: they sit in the left bar, so nothing floats over the view. See [The paint tools](painting-textures.md#the-tool-row) and [The Sculpt page](sculpting.md#the-sculpt-page). |
| Interface → Warnings | **Ask before dissolving across a sharp corner** | On (standard): [Dissolve](clean-up.md#dissolving-across-a-sharp-corner) asks first when it would merge polygons meeting more sharply than 30° into one bent polygon. Off: it goes ahead. Also switched off by **Don't warn me again** in the question. |
| Interface → Updates | **Look for new versions** | On (standard): an installed copy looks for a new version while its splash screen shows (asking there: Update now or Open without updating) and every six hours (downloading it, then asking: Restart now or Later). Off: it never looks. A line under the switch says what the last look found; a version you skipped is named, with **Ask about it again**. See [Installing and updating](installing-and-updating.md). |
| Interface → Units | **This project** | Show and type this project's sizes in **metres** (standard) or **centimetres**. Saved with the project, not as a preference; changing it is an undo step. Only the display changes, never the shapes. See [Units](pivots.md#units-metres-or-centimetres). |
| Interface → Units | **New projects** | The units a new project starts with: **Metres** (standard) or **Centimetres**. Remembered between sessions. |
| Viewport | **Look** | How the viewport draws the scene; the layout stays the same. **Standard**: one smooth grey gradient, a clear grid, shapes lit mostly from the camera so their fronts read bright. **Studio**: a lighter grey studio with a horizon, a stronger light from above, a soft shine and soft shadows under objects, so shapes show their form. **Dusk**: a cool blue-grey sky, a warm light from above with cool blue shade, and soft shadows. **Classic**: the darker, softly lit look the viewport had before. **Custom**: your own backdrop colours (top, horizon, bottom, with or without a horizon line), grid colour and strength, light from above, light from the camera, shine, warmth and soft shadows; **Start from** copies another look's settings to change them. Remembered; **Restore standard** goes back to Default and keeps your custom colours. See [How shapes are drawn](viewport-display.md#the-viewports-look). |
| Viewport | **Smooth outlines** | How smooth the outlines of shapes are drawn, in every view and the Material mode's preview. **Automatic** (standard): 4×, or Off on a computer drawing without a graphics card, where 4× makes every frame several times slower. **4×**: each pixel is drawn from four samples, so outlines look smooth. **Off**: the quickest, with small steps along the outlines of shapes; edges, points and the grid stay smooth. Try Off if the view feels slow. Takes effect at once. See [Smooth outlines](viewport-display.md#smooth-outlines). |
| Viewport | **Steady frame rate** | **While painting** (standard): on the Paint and Sculpt pages the app draws at your screen's own steady pace instead of only when something changes. **Always**: on every page. **Off**: only when something changes, the least power. Screens with a *variable refresh rate* (FreeSync, G-Sync, most gaming monitors over 60 Hz) follow the app's pace, and some flicker in brightness when it jumps about; drawing steadily stops that. It uses a little more power, and stops while another window is in front. |
| Viewport | **Navigation controls** | Which mouse buttons orbit, pan and zoom. **Mouse only** is the standard; see [Navigating the view](navigating-the-view.md) for each scheme. |
| Viewport | **Alt + mouse works in every scheme** | Keeps the Alt + mouse moves working whichever controls you pick. |
| Viewport | **Orbit and zoom around the point under the mouse** | On (standard): turn around, and zoom towards, whatever is under the mouse. Off: the middle of the view. |
| Viewport | **Invert orbit direction** | Orbiting turns the other way. |
| Viewport | **Grid lines** | Every 1 m (standard), every 50 cm, or every 10 cm. |
| Viewport → Viewport display | **Cavity**, **Soft corners**, **Show hard edges**, **Show seams**, **Show normals**, **Show collision**, **Show triangles**, **Switch to orthographic when clicking the dice** | What the viewport draws over your shapes, and whether clicking the view dice also makes the view flat. The same switches as in the viewport's **Display** menu; see [How shapes are drawn](viewport-display.md). |
| Viewport | **Selection keys** | Which key adds to the selection and which takes away, for clicks, boxes, lassos, the brush and double-clicks alike: **Ctrl adds, Shift removes** (standard), **Shift adds, Ctrl removes**, **Ctrl flips**, or **Ctrl adds, Alt removes** (Alt + drag still moves the view while Alt + mouse works in every scheme). See [Selecting](selecting.md). |
| Viewport | **Snapping** | Whether moves, turns and resizing snap; whether holding Ctrl while dragging flips it for that drag (standard) or only the button does; what moves snap to (points, edges, polygons, grid lines); whether grid snapping uses the project's [kit grid](modular-kits.md#snap-pieces-onto-the-grid) instead of the lines shown; and the steps for turning (15°) and scaling (10%). See [Move, rotate and scale](transforming.md#snapping). |
| Viewport → Selecting | **Back to the Model mode when nothing is selected** | Off (standard): with nothing selected in the Points, Edges or Polygons mode, click a shape in the viewport to select it and carry on in the mode. On: when the selection becomes empty in one of those modes, the app goes back to the Model mode, where a click selects a shape. See [Modes](modes.md). |
| Viewport | **Select only visible** | On (standard): the box, lasso and brush select only what you can see. Off: they select through shapes, catching their far side too. Also the button above the grid button on the left palette. See [Selecting](selecting.md). |
| Undo | **Undo memory** | How much memory undo may use before it starts forgetting the oldest steps: 256 MB to 8 GB, or Unlimited. 2 GB is the standard. There's no limit on the *number* of steps, and the newest step is always kept. The line above the choices shows how much is in use now and how many steps that is. |
| Scripts | **Time limit**, **Memory limit** | How long one run of a [script](scripts.md) may take (10 seconds as standard, from 1 second to 10 minutes; type `90` or `2 min`) and how much memory it may use (256 MB as standard, from 32 MB to 2 GB). A script past either is stopped, and nothing it did is kept. **Restore standard** puts these back, but keeps the keys and palette places you gave scripts' commands (those are in **Scripts → Script manager…**). |
| Autosave | **Backup copies** | Whether the app saves backup copies of your scene in the background (on as standard), how often (every 5 minutes as standard, 1 to 30), and how many it keeps (5 as standard, 1 to 20). Also shows the folder they go to. See [Backup copies and crash recovery](autosave.md). |

## Shortcuts

| Action | Shortcut |
|---|---|
| Open or close Settings | `Ctrl + ,` (`Cmd + ,` on macOS) |
| Larger / smaller interface | `Ctrl + Plus` / `Ctrl + Minus` |
| Interface back to 100% | `Ctrl + 0` |

## Tips and common problems

- **Tip:** if the app is hard to see, start with **Interface size** at the top of the **Interface** section, then try **High contrast** under it, which makes what you've selected stand out.
- **Problem:** everything is suddenly larger or smaller. **Why:** Ctrl + Plus or Ctrl + Minus was pressed, perhaps meant for another program. **Fix:** press **Ctrl + 0**.
- **Problem:** at the start, the status bar says "Some settings couldn't be read, so they are the standard ones", and names them. **Why:** the settings file has a value this version doesn't know, mostly because a newer version wrote it. **Fix:** choose the ones it names again. All the others are as you left them.
- **Tip:** if you work on very large meshes for hours, check **Undo** now and then: if "In use" is close to the limit and your computer has memory to spare, a higher limit lets you undo further back.
- **Problem:** undo stops before you got back to where you wanted. **Why:** the oldest steps were forgotten to stay within the undo memory (the status bar said so when it started). **Fix:** raise **Undo memory**, if your computer has the memory to spare.
- **Problem:** a setting seems to have changed by itself. **Why:** the quick switches (the Attributes panel's Units menu, the navigation button, the grid button) change the same settings. **Fix:** this is intended; set it back from either place.

- **Problem:** at the start, the status bar says "The app's settings file was damaged, so the copy kept from the time before is used". **Why:** the file with your settings, brushes, own boxes, library graphs and recipes couldn't be read, for example after a disk fault. The app keeps a copy of the one before, and used that. **Fix:** look through your brushes and library: only what you changed last may be missing. The damaged file is kept beside it (see below).
- **Problem:** "Another window of the app changed the same settings". **Why:** you have the app open twice. Brushes, own boxes, library graphs, recipes and recent projects from both windows are kept; so are two settings changed one in each window. Only when both changed the very same setting does the last window win. **Fix:** set it once more in the window you keep. A window shows what the other added after its next start.

## Where your settings are kept

In one file, `settings.json`, in the app's own folder (on Windows `%APPDATA%\\aventail\\data`): every setting on this page, the panel layouts, and what you made for every project: your brushes, own boxes, library graphs and unwrap recipes. To move them to another computer, close the app there and copy the file. Of the settings, only those you changed are in it, so when a new version comes with a better standard value, you get it unless you chose another yourself. Beside it, `settings.json.bak` is the one before, and `settings.json.damaged` one that couldn't be read, if that ever happened. `settings.json.form-1` is a copy from before a version of December 2026 changed how the file is laid out; you can delete it once you're content. Kept apart, in `app.ron`, are the window's size and place and which sections of the panels are folded.

## Related

- [Interface tour](interface-tour.md): where everything is.
- [Navigating the view](navigating-the-view.md): the navigation schemes in detail.
- [The Objects panel](objects.md): undo and redo.
- [Backup copies and crash recovery](autosave.md): the Autosave section in detail.
- [Concepts](concepts.md): [undo history](concepts.md#objects-and-scenes).
