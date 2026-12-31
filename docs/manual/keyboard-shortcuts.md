# Keyboard shortcuts

> Every key on a drawn keyboard: click **Keys** on the menu bar, then point at a key to see what it does.

The app has a lot of keys, and it's easy to forget one, especially when coming back after a break. The **Keyboard shortcuts** window draws your keyboard with every key the app uses lit up, so you can see at a glance which keys do something, and where on the keyboard your hand needs to go. The mouse actions are listed underneath.

## When to use it

- You remember a tool but not its key.
- You want to know what a key does before pressing it.
- You're choosing which hand position suits a tool: the drawing shows the keys close together.
- You're learning: leave it open beside the viewport.

## How to use it

1. Click **Keys** on the menu bar, right after **Help**. The window opens over most of the screen, so the keys and text are easy to read.
2. **Point at a key** on the drawing. The panel on the right lists its jobs, each with the full keys to press (such as **Shift+H**) and a coloured dot saying where it works.
3. **Click a key** to keep its jobs listed while you move the mouse away. Click it again to let go.
4. Point at or click **Shift**, **Ctrl** or **Alt** to see what holding it does (such as "Ten times finer" while dragging), and under **Held with**, every shortcut that uses it.
5. To find a key by what it does, type in **Find a key or action**: "weld", "hide", "ctrl". The matching keys get a coloured outline, the rest go dark, and the matches are listed on the right.
6. Click **Keys** again, press **Esc**, or click the window's ×, to close it. (While the window is open, **E** doesn't open the tool menu over it.)

**In a small window,** or with a large [interface size](interface-tour.md#interface-size), there is no room for a keyboard you could read. The window lists every key instead, by where it works, with text as large as everywhere else; the search and the coloured buttons narrow the list. **On a keyboard** draws it all the same, and you scroll about in it. **As a list** goes back.

### What the colours mean

Keys that do something are lit; dark keys aren't used. The small coloured marks along the bottom of a key say where its jobs work, because many keys do different things in different places:

| Colour | Where |
|---|---|
| Blue | **Anywhere**: in every mode |
| Purple | **Model mode**: with whole objects |
| Orange | **Points, Edges, Polygons**: the element modes, where you edit a shape's [points, edges and polygons](concepts.md#mesh-basics) |
| Green | **While dragging** a gizmo or a tool |
| Yellow | **Menus and questions**: the shape lists (B and Alt + B), the tool menu (E) and questions such as "Save changes?" |
| Pink | **Paint mode**: the painter's keys ([Painting textures](painting-textures.md)) |
| Clay brown | **Sculpt mode**: the sculpting brushes' keys: 1 Draw, 2 Clay strips, 3 Inflate, 4 Crease, 5 Flatten, 6 Grab, 7 Snake hook, 9 Mask (again: box, lasso), L symmetry, Ctrl + I invert the mask, Alt + M clear it, Ctrl + R remesh for sculpting, Shift held smooths, Ctrl held digs in, [ and ] the size, Esc, Tab ([Sculpting](sculpting.md#shortcuts), [Sculpt brushes](sculpt-brushes.md#shortcuts), [Symmetry and masks](sculpt-symmetry-and-masks.md#shortcuts), [Remesh for sculpting](remesh-for-sculpting.md#shortcuts)) |
| Green (light) | **Material mode**: the node canvas's keys, once you have clicked on it: Space adds a box, C a comment frame, Z frames, Delete and Backspace remove, from anywhere on the page (Delete also a selected reroute dot), Tab backs out of your own box ([Material graphs](material-graphs.md#shortcuts)) |

The chips at the top have the same colours. Click a chip to hide that situation's keys, for example to see only what works in the Model mode; click it again to bring them back.

### Holding a key down

**A key does its command once, however long you hold it.** Holding **Ctrl + V** pastes one copy, not a heap of them. Press it again for another.

Keys that mean "more of the same" go on while you hold them: the **arrows**, **Page Up** and **Page Down**, the brush size keys **[** and **]**, and whatever you type or delete in a text field. **Undo** and **redo** go on too, slowly (five steps a second at most), so you can see what goes and stop in time.

### Slow or unsteady hands

- **Hold a press as long as you need.** Buttons, menus, shapes in the view and the brush all count it when you let go.
- **On a button, a shaking hand doesn't matter:** let go anywhere on the button and it is pressed. To call a press off, move away from the button before you let go.
- **Elsewhere a click may slip by up to 6 points.** Further than that, it is a drag.
- **With a finger on the screen,** holding still for almost a second opens the menu you'd get with the right mouse button.

### Your keyboard

The window draws the keyboard that goes with your system language: Norwegian for a Norwegian system, German (QWERTZ) for German, French (AZERTY) for French, and so on. If it guessed wrong, pick yours from the **Keyboard** list beside the search field; the app remembers your choice. The choices are US, UK, Norwegian, Danish, Swedish / Finnish, German and French.

Why it matters: the app reads letter keys **by what is printed on them**. On a German keyboard, Z (frame the selection) is where an American keyboard has Y, and on a French one, A (Connect) is where others have Q. The drawing shows where the key is on *your* keyboard. The number row is the exception: it always works as 1 to 0, even on a French keyboard where you'd normally hold Shift to type a number, so pressing the **& 1** key gives the Points mode.

**The brush size keys** go by *place* instead: they are the two keys to the right of **P**, wherever the letters are. American and British keyboards print **[** and **]** there; a Norwegian or Danish one **Å** and **¨**, a German one **Ü** and **+**. The window, the menus and the tips name them as your keyboard prints them, and this manual writes `[` and `]`.

Every key the app uses exists on every one of these keyboards, so nothing is out of reach.

The keys are written the way your system writes them: **Ctrl** on Windows and Linux, **⌘** (Cmd) on a Mac, where the drawing's Ctrl and Alt keys read **Cmd** and **Option**. The list always matches what the keys really do: it comes from the same place the app reads them from. On a Mac, the tips and notes in the app say **Cmd** wherever this manual says Ctrl.

![The Keyboard shortcuts window on a Norwegian keyboard: the used keys lit with coloured marks, H clicked and its four jobs listed on the right (Shift+H hide, Ctrl+H isolate, Alt+H show everything, H frame all), and the mouse actions underneath.](../screenshots/2026-10-14-keys.png)

## Settings

| Setting | What it does |
|---|---|
| **Keyboard** | Which keyboard is drawn. Guessed from your system language until you pick one; remembered after that. |

Keys can't be changed yet; custom keys are planned.

## Shortcuts

| Action | Shortcut |
|---|---|
| Open or close the window | Click **Keys** on the menu bar (or **Help → Keys**); `Esc` closes it |
| See a key's jobs | Point at it on the drawing |
| Keep a key's jobs shown | Click it on the drawing (again to let go) |
| Find any command by name, with its key | `Space` ([Command search](command-search.md)) |
| Do what the tool in use is set to, without a drag; let go of what it shows | `Enter`; `Esc` ([Tools by number](attributes.md#tools-by-number)) |
| Find a box to add, on the material graph's canvas | `Space`, once you have clicked on the canvas ([Material graphs](material-graphs.md)) |
| Come back out of your own box on the material graph's canvas | `Tab` ([Material graphs](material-graphs.md#your-own-boxes)) |
| On the material graph's canvas: remove the selected [reroute dot](concepts.md#reroute-dot) | `Delete` ([Material graphs](material-graphs.md#reroute-dots)); click a wire to add one, drag it to move it |
| On the material graph's canvas: find a box by name | No key yet: the **Find in the graph** field above the canvas (Enter in it goes to the next match, Esc empties it) ([Material graphs](material-graphs.md#finding-a-box)) |
| On the material graph's canvas: bypass a box | No key yet: the switch on its title, or right-click it → **Bypass** ([Material graphs](material-graphs.md#bypassing-a-box)) |
| On the material graph's canvas: use or save a variation, roll every seed | No keys: **Variations** and the dice above the canvas; right-click a box → **Roll its seed** ([Material graphs](material-graphs.md#variations-and-the-dice)) |
| Turning the Material mode's preview | The 3D view's controls over the preview's picture (right drag turns, middle drag moves, the wheel zooms, Alt + mouse when on); `Shift` + right drag turns its light; a left drag moves the compare line ([Material graphs](material-graphs.md#turning-the-preview-and-its-light)) |
| Painting a Painted box in the material graph | The texture painter's controls over the painting view (left drag, Shift + click, Ctrl + drags, 1, 2, 5, 7, 8, P, L, D, [ ]); Esc cancels a stroke, Tab goes back to the graph; open it from the box's right-click menu → **Paint on it** ([Material graphs](material-graphs.md#painting-inside-a-graph)) |
| Bringing a picture in on an Image box (material graph) | Double-click the box (or **Bring in a picture…** in Attributes) opens the open dialog; no keys of its own ([Material graphs: from a photo to a material](material-graphs.md#from-a-photo-to-a-material)) |
| Adding a stamp to a Stamps box (material graph) | Double-click the box (or **Add a stamp…** in Attributes) opens the open dialog; no keys of its own ([Material boxes: Stamps](material-boxes.md#stamps-your-own-pictures-as-copies)) |
| On the shape canvas: select, move, rotate, scale, all | `Q`, `W`, `R`, `S`, `T` ([The shape canvas](shape-canvas.md#shortcuts)) |
| On the shape canvas: the pen, basic shapes, the mirror line | `P`, `B`, `M` |
| On the shape canvas: make what you draw a cut-out | Hold `Alt` while drawing |
| On the shape canvas: edit a piece's points; finish a line; remove | Double-click it; `Enter`; `Delete` |
| On the shape canvas: copy pieces; paste copies; paste [linked copies](concepts.md#linked-copy) | `Ctrl + C`; `Ctrl + V`; `Alt + V` ([The shape canvas](shape-canvas.md#copies-and-linked-copies)) |
| On the shape canvas: group the selected pieces; ungroup | `Alt + G`; `Shift + G` |
| Leave editing points, then the shape canvas, back to the graph | `Tab` (`Esc` only cancels a pen line or a drag) |
| Stop a running script | `Esc`, only while a script runs (or **Stop** in the status bar) ([Scripting](scripts.md#stopping-a-script)) |
| Go round in an open window or question | `Tab`, `Shift + Tab` ([Windows without a mouse](interface-tour.md#windows-without-a-mouse)) |
| Go from part to part of the window (menus, tools, view, panels); back to the view | `F6`, `Shift + F6`; `Esc` ([Getting about without a mouse](interface-tour.md#getting-about-without-a-mouse)) |
| Open the menus; go through them | `F10`; `↑` `↓` in a menu, `←` `→` to the next menu or into a list and out |
| Open what a right click opens, at what the keyboard is on | `Shift + F10` (the menu key beside the right `Ctrl` doesn't reach the app) |
| Give a part the keys that mean two things (`X`, `C`, `H`, `Z`, `E`) | Click in it, or `F6` ([Which part the keys belong to](interface-tour.md#which-part-the-keys-belong-to)) |
| Go round the main window's bars and panels, once the keyboard is in one; move inside a row or a list | `Tab`, `Shift + Tab`; the arrows, `Home`, `End` ([The main window with the keyboard](interface-tour.md#the-main-window-with-the-keyboard)) |
| Show the Scripts panel, the keyboard in its console line, or put it away | `F11` (or **Window → Scripts**) ([Scripting](scripts.md#the-scripts-panel)) |
| Run the script you're editing, or only its selected lines | `Ctrl + Enter`, in the Scripts panel's editor ([Scripting](scripts.md#the-editor)) |
| Run the console line; a new line in it; earlier lines | `Enter`; `Shift + Enter`; `Up` and `Down`, on the Scripts panel's console line ([Scripting](scripts.md#the-console-line)) |
| Run one of your scripts' commands | The key you gave it (none as standard: right-click the script → **Give it a key…**) ([Scripting](scripts.md#on-the-command-palette-and-keys)) |
| Change a script command's count | `Ctrl + wheel` in the view, while its settings show in Attributes ([Scripting](scripts.md#running-one-and-its-settings-in-attributes)) |

## Tips and common problems

- **Tip:** the window opens big, sized to fit your screen (on a very wide monitor it stays about twice as wide as it is tall, so it doesn't stretch). The keys and the text grow with it: drag its corner to make it bigger, and move it by its title.
- **Tip:** a key with several marks does several jobs: Esc, for example, deselects, cancels a drag, cancels a slit, closes menus and windows, and stops a running script. Point at it to see which is which.
- **Problem:** typing in the search field does nothing in the viewport. **Why:** while you type there, keys go to the field, not the tools. **Fix:** click the viewport to use the keys again.
- **Problem:** a key does nothing while you drag or paint. **Why:** in the middle of a drag only the keys that belong to it count, so a key pressed by accident can't upset it: **Esc** cancels, **Shift + X**, **Y** or **Z** locks the gizmo to an axis, and **[** and **]** change a brush's size. **Fix:** let go of the mouse button, then press the key.
- **Problem:** a key doesn't work in some mode. **Why:** many keys belong to a mode. **Fix:** check its coloured dot: orange keys work in the Points, Edges and Polygons modes, purple ones in the Model mode.
- **Problem:** the drawn keyboard isn't mine. **Fix:** pick yours from the **Keyboard** list. If yours isn't there, pick the closest: the letters are what matter, and they're the same on most keyboards that use the same alphabet.

## Related

- [Interface tour](interface-tour.md): the most used keys.
- [The tool menu (E)](tool-menu.md): every tool for the mode, with its key.
- [Command search (Space)](command-search.md): find a command by typing part of its name; its key is shown beside it.
