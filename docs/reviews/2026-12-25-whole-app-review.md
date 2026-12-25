# Whole-app review, 25 December 2026

At the project lead's request, the whole app was reviewed once the viewport overhaul was finished (pull requests 360 to 372). Four independent reviewers read the code and tried it out, each with one question: can work be lost or the app crash; what is slow; are results right where parts meet; how does it feel to use. They proved their findings with throwaway tests, and the main ones were then checked again in the code. The review before this one was on [13 October](2026-10-13-whole-app-review.md).

**In one paragraph:** the modelling core is sound. 9,400 random commands undid and redid exactly, nearly every tool carries its data along, and saving, locks and script limits hold. The trouble is at the edges of what came since October: painting (big projects couldn't be saved, and changing a painted shape freezes the window), edits finding their polygons again after an earlier change, exports to Godot, and number fields that misread what is typed.

Times are from a slow two-core machine without a graphics card. **Nobody has run any of this on Windows, on a real graphics card, or looked at the results in Godot or Substance Painter.**

## The findings

### Stability

| # | Finding | How bad |
|---|---|---|
| S1 | A project with a lot of painting can't be saved at all, and gets no backups or emergency copy either. | Critical |
| S2 | After a crash with several tabs open, restoring each one throws the last one away. | Critical |
| S3 | Undo, wait a moment, and Redo is dead for good: the undone work can't be brought back. | High |
| S4 | Paint stays behind on the wrong part of the model when the shape is worked out in the background. | High |
| S5 | Selecting every polygon of a heavy shape crashes the app; so does any shape over the graphics card's 256 MB buffer. | High |
| S6 | Your brushes, own boxes, kept graphs, unwrap recipes and script settings can all vanish at once. | High |
| S10 | Stacked modifiers can freeze the window, or take all the memory and kill the app. | High |
| S7 | "Open as saved" deletes the backups even when the project can't be opened. | Medium |
| S8 | Two tabs or two windows on one file: the last save wins without a word. | Medium |
| S9 | The second export into a game folder is refused as "wasn't written by this app". | Medium |
| S18 | A script can use up all the computer's memory, and the app then goes without an emergency copy. | Medium |
| S19 | If the graphics card is lost, the app crashes at the next upload. | Medium |
| S11 | Points can become infinite on import, and then the project can't be saved. | Low |
| S12 | One `nan` normal refuses a whole OBJ. | Low |
| S13 | A small OBJ can freeze the window for minutes. | Low |
| S14 | More than 100 000 recorded edits can't be saved. | Low |
| S15 | A background job that crashes is started again every frame, each time writing another emergency copy. | Low |
| S16 | Exported graphs, boxes, presets, palettes and scripts are written in place. | Low |
| S17 | Opening a project whose Live preview is on exports it at once. | Low |

### Speed

| # | Finding | How bad |
|---|---|---|
| P1 | Changing the shape of something already painted freezes the window, for seconds to minutes. | High |
| P2 | With live mirrors in the scene, dragging or even clicking anything redoes every mirror. | High |
| P3 | Welding a big connected selection of polygons, or dissolving many points, freezes for minutes. | High |
| P4 | Auto-unwrap, Unwrap, Suggest seams and Make lightmap run on the interface thread. | High |
| P5 | Packing many UV pieces freezes for seconds to minutes. | High |
| P6 | Painting a dense shape checks its whole UV layout on every frame of a stroke. | High |
| P7 | Dragging a layer's opacity (or any whole-layer setting) mixes the whole texture each step. | High |
| P8 | A slider dragged in Attributes or the graph canvas fills the undo history and slows down as it goes. | High |
| P9 | An object's whole edit history is compared and copied several times every frame. | High |
| P10 | Light and shade, smart masks, gradients and materials are made on the interface thread. | High |
| P11 | Changing the project's texture size paints every stroke again on the interface thread. | High |
| P12 | The Export window freezes while it opens, and after every change while it is open. | High |
| P13 | Selecting everything in an element mode slows every frame, even with nothing moving. | Medium |
| P14 | Going into Paint mode beside a heavy shape hangs the window and takes a lot of memory. | Medium |
| P15 | Paint mode keeps a copy of every shape it ever pointed at. | Medium |
| P16 | Many objects selected at once: work grows with the square of the number. | Medium |
| P17 | Opening and importing are done on the interface thread. | Medium |
| P18 | A light shape cut by many cutters makes the window wait on each frame of a drag. | Medium |
| P19 | Very big single edits take seconds. | Low |

### Right results where parts meet

| # | Finding | How bad |
|---|---|---|
| C1 | Every normal map reads upside down in Godot, because the glTF's tangents have the wrong handedness. | High |
| C2 | Switching off, deleting or changing an earlier edit throws away later edits on parts it never touched, whenever it changed the shape's size. | High |
| C3 | Hiding painted polygons and showing them again wipes their paint. | High |
| C4 | Edits remembered only by polygon number land on other polygons when anything below them changes: Pack, hand UV edits, vertex colours, the baker's cage. | High |
| C5 | Vertex colours come out darker or a different colour in Godot than in the app. | High |
| C6 | Split off gives the new object none of the original's materials or smoothing. | High |
| C7 | Subdivide, Decimate, Remesh and Struts throw away vertex colours and every UV set but the one worked on. | High |
| C8 | An imported OBJ loses its shading. | Medium |
| C9 | Keys pressed while dragging aren't held back, and can leave a tool stuck. | Medium |
| C10 | Ctrl + Z during a brush stroke tangles the history. | Medium |
| C11 | The exported normal map's strength ignores how big the shape is. | Medium |
| C12 | Apply transforms changes objects with a live mirror or modifiers, though it promises to look exactly the same. | Medium |
| C13 | An instance loses its look when it becomes a shape of its own. | Medium |
| C14 | Displace's chosen points and Scatter's chosen polygons jump elsewhere when the shape below changes. | Medium |
| C15 | A clipped layer's roughness, metal, glow and height disappear when the layer under it only has colour. | Medium |
| C16 | Changing the project's texture size resets every glow's brightness to 1. | Medium |
| C17 | Hiding polygons empties graph fills there, and an export made meanwhile has the hole. | Medium |
| C18 | A cartoon outline's thickness is multiplied by the object's scale in glTF. | Medium |
| C19 | A turned object inside an unevenly scaled one is written as a leaning matrix, which glTF doesn't allow. | Medium |
| C20 | Vertex colour fill colours the wrong polygon, or none, on a shape with Subdivide. | Medium |
| C21 | Merge down changes the picture when the lower layer isn't a plain one. | Medium |
| C22 | Two materials whose names differ only by a space or sign share one texture file beside an OBJ. | Low |
| C23 | OBJ import: a material whose name has a space loses its colour, and polygons before the first `usemtl` get the first named material. | Low |
| C24 | Ungrouping, or dragging out, an object from a stretched and turned group changes its shape without a word. | Low |
| C25 | Bent extrudes recorded with the old edit symmetry have lost their mirrored side. | Low |
| C26 | Previewing a level of detail makes the next change move paint onto the reduced shape. | Low |

### How it feels to use

| # | Finding | How bad |
|---|---|---|
| U1 | After a crash with work in two tabs, restoring both keeps only the last one. | Critical |
| U2 | Delete removes the whole model on the Material, Paint and Sculpt pages, when the user meant a box or a layer. | High |
| U3 | Typing a size that starts with 0 gives a wrong size. | High |
| U4 | A decimal comma or a unit in a number field gives a wrong number, without a word. | High |
| U5 | Slit tells you Esc finishes the line; Esc throws it away. | High |
| U6 | While "Save changes before closing?" waits, keys still change the project behind it. | High |
| U7 | After Remesh for sculpting, painting is a dead end and the reason given is wrong. | Medium |
| U8 | Esc while typing a number keeps the half-typed number and also acts on the app. | Medium |
| U9 | In the brush bar, a typed number is added after the old one. | Medium |
| U10 | Changing a painted shape's polygons freezes the window. | Medium |
| U11 | The viewport's Display menu runs off the screen. | Medium |
| U12 | Some windows ignore Esc. | Medium |
| U13 | Command search misses many commands. | Medium |
| U14 | Many messages send you to menu places that don't exist. | Medium |
| U15 | A quick click in Paint does nothing when the app is slow. | Medium |
| U16 | "Recover unsaved work?" asks twice in the same words. | Medium |
| U17 | A newcomer's first sculpt does nothing, and isn't told why. | Medium |
| U18 | The brush size keys can't be found on a Norwegian keyboard. | Medium |
| U19 | Bevel's "Flip side" can't be read. | Medium |
| U20 | Esc from the Paint page forgets where you came from. | Low |
| U21 | Edit layers says "Every layer is off" while the Sculpt layer is on. | Low |
| U22 | After an extrude, inset or bevel the status bar still says "Esc or a right click cancels". | Low |
| U23 | Opening a starter graph works in two ways. | Low |
| U24 | The Material page at 1280 × 720: | Low |
| U25 | The quad menu's Tools list covers its Modes list | Low |
| U26 | The UV Editor's "1 piece overlapping" warning lies under the brush bar | Low |
| U27 | The modifiers column hides buttons with no sign that it scrolls | Low |
| U28 | Old words in the app. | Low |
| U29 | A new script doesn't run on Ctrl + Enter until you click in its text. | Low |
| U30 | The fill tools are quieter than the brush. | Low |
| U31 | Long status messages lose their useful end. | Low |
| U32 | Manual pages behind the app. | Low |
| U33 | The search box's hidden name, "Command search box", is drawn as text under it. | Low |

S2 and U1 are the same fault, and so are P1 and U10.

## The order of the fixes

One pull request each, one after the other:

1. **Lost work:** S1 to S4, S6, S7, S11, S14, C3, C17, C26, U6.
2. **Numbers and exports:** U3, U4, U9, C1, C2, C4 to C8, C11 to C16, C18 to C21, S9, S12.
3. **Crashes and memory:** S5, S10, S13, S15, S18, S19, C9, C10.
4. **Quick speed fixes:** P2, P3, P6, P8, P9, P13 to P16.
5. **Long work moved off the interface, with progress and a Stop:** P1, P4, P5, P7, P10, P11, P12, P17, P18, P19.
6. **Everyday use:** U2, U5, U7, U8 and the rest. Those that change a key or a mouse action wait for the project lead's answer (U2, U8, U12, U22, U23).

S8, S16 and S17 go with the pull request that touches the same code.

## Not covered

- Windows itself (file windows, locked files, antivirus, long paths, driver resets, sleep and wake), a pen, a real graphics card, and frame rates.
- Results opened in Godot and Substance Painter, and viewport pictures against exported ones.
- Damaged project files beyond the fuzz tests the suite already has.
- The insides of material graph boxes, packing quality, booleans and the shape canvas; most sculpt brushes and most modifiers' settings in the interface; the installer and updater.
- 1920 × 1080 at 100%, and most pages at 125%.

## Progress

- **1. Lost work:** done (pull request 373): S1 to S4, S6, S7, S11, S12's normals, S14, C3, C17, C26, U1 and U6 ([decision 0319](../decisions/0319-painted-tiles-packed-one-by-one.md), [decision 0320](../decisions/0320-the-settings-file.md)).
- **2. Numbers and exports:** first part done (the pull request after it): U3, U4, U9 ([decision 0321](../decisions/0321-one-reader-for-typed-numbers.md)); C1 ([decision 0322](../decisions/0322-green-is-up-in-gltf.md)), drawn and checked in Godot 4.7.2; C5, C11, C18, C19 ([decision 0323](../decisions/0323-exports-look-as-the-app-does.md)); C8, C16, C22, C23, S9, S12, S13, S16 and S17.
- **2, second part, results where parts meet:** done (pull request 375): C2, C4, C14 and C25 ([decision 0324](../decisions/0324-edits-keep-their-place.md): every edit finds its own elements again, tested with a table of first edits against later ones); C12 ([decision 0325](../decisions/0325-apply-transforms-keeps-its-promise.md)); C6, C7, C13, C15, C20 and C21 (the hidden and clipped cases; the lower layer's own mode stays decision 0181's choice); C24, said in the status bar. Also a `#` in an OBJ's names, and a curve with a live mirror, which made the project impossible to save.
- **3. Crashes and memory:** done (the pull request after 375): S5 and S19 ([decision 0326](../decisions/0326-the-graphics-cards-limits-and-its-loss.md)); S10, S15 and S18 ([decision 0327](../decisions/0327-room-in-memory.md)); C9 and C10 ([decision 0328](../decisions/0328-keys-while-dragging.md), every shortcut tried against every kind of drag); S8 ([decision 0329](../decisions/0329-a-file-changed-by-something-else.md)). S13 was done with part 2. Also a backup copy made while a save was still running, which a crash straight after the save lost.
- **4. Quick speed fixes:** done (pull request 377): P2, P3, P6, P8, P9 and P13 to P16. Each has a test that counts work instead of timing it. Left for part 5: P14's last step, making the brush's copy of a heavy shape in the background, still takes a moment the first time the mouse is over that shape itself; and P18, which isn't work done twice but work on the wrong thread.
- **5. Long work in the background:** done ([decision 0330](../decisions/0330-long-work-in-the-background.md)). First part (pull request 378): P1, P4, P5, P7 and P11. Second part (the pull request after it): P10, P12, P14's last step, P17, P18, P19 and the rest of P4. One-off edits on very heavy shapes other than Weld still take up to a second.
- **6. Everyday annoyances:** done (the pull request after it): U2, U5, U7, U8 and U11 to U33, and C24 for good: shapes stay where they are when they are grouped, ungrouped or dragged between groups ([decision 0331](../decisions/0331-regrouped-shapes-stay-where-they-are.md)); Delete, Esc and Enter ([decision 0332](../decisions/0332-delete-esc-and-enter-act-on-what-you-are-doing.md)). Every page and window was looked at at 1280 × 720, 1440 × 900 and 1920 × 1080, at 100 to 150%, and what was cut off or covered was mended. Two new tests walk the real menus: every entry is found by command search, and every "A → B" in the app and the manual exists.
- **The review is finished.** Left as it is on purpose: Enter doesn't let a script reach files or restart for an update; Esc after a tool's drag still deselects and keeps the tool; the painter's own mode for a lower layer (part of C21, decision 0181); lists of cards on the shelf scroll in a low window instead of shrinking. Not tried, for want of the machine: a real graphics card, a pen, Windows and macOS.
- Found on the way: Godot 4.7, 4.7.1 and 4.7.2 import a mesh of one material with its vertex colours turned off, a fault of theirs mended since; the manual says what to tick.
