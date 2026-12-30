# 0375. Into the interface by keys, and whose keys they are

- **Status:** Accepted (the project lead chose both on 30 December 2026)
- **Date:** 2026-12-30
- **Follows:** [0057](0057-after-phase-4-testing.md) (`Tab` steps back), [0367](0367-windows-by-keys.md), [0371](0371-the-keyboard-kept.md)
- **Changes:** [0095](0095-uvs-before-advanced-modelling.md), [0096](0096-uv-editor.md), [0236](0236-editing-pieces.md), [0258](0258-node-canvas.md) and [0273](0273-shape-canvas.md) (a key with two meanings no longer goes to the part under the mouse), [0126](0126-rework-and-first-use.md) (the search finds panels and fields), [0371](0371-the-keyboard-kept.md) (Esc on a control leads to the view; single keys work on a button)

## Problem

- **There was no way from the 3D view into the menus and panels without a mouse.** `Tab` is the project lead's "back" key there, so what Windows uses for moving about did something else.
- **What a right click opens could only be opened with a mouse,** and some of it is nowhere else: deleting a brush of one's own, for example.
- **The search found every command but no field.** "Brush size" found nothing.
- **Seven keys meant two things, and the place of the mouse decided.** `X` cuts a slit, or, with the mouse over the UV Editor, cuts the UVs apart. `C`, `H`, `Z`, `E` and `Alt + A` were the same, and on the material graph `Space`, `Delete` and `Ctrl + C` as well. Without a mouse one of the two was out of reach, and a bumped mouse ran the wrong one.

## Decision

1. **`F6` goes from part to part of the window,** `Shift + F6` the other way: the menus, the projects and layouts, a bar with a message, the tools, the left bar, then each view with what is round it and over it, the other panels, and the status bar when it has a button. `Tab` stays "back" in a view.
2. **One list says what the parts are** (`ui::focus::Part`). A part comes back to where the keyboard was in it. A panel among several tabs begins on its tab, so the arrows lead to the others.
3. **`F10` opens the menus.** Left and Right go to the next menu, and into a list and out of it. `F10` or `Esc` closes them.
4. **`Esc` on a button or in a field goes back to the view,** the one used last. (In a field with something typed, it first puts back what was there, as before.)
5. **A view can have the keyboard.** It has the frame, a screen reader reads its name and what it shows, and every key is the app's own, `Tab` too. `Tab` in the bars passes a view by, so nobody gets stuck in it.
6. **On a button the app's single keys go on working:** `W` moves, `Ctrl + Z` undoes. `Space`, `Enter` and the arrows are the button's.
7. **A key with two meanings belongs to the part clicked last, or reached with `F6`,** wherever the mouse rests. That part has a thin line round it while the UV Editor or the material graph is in sight. A bar or a menu isn't such a part: taking a tool doesn't move the keys.
8. **A layout opens with the keys in its main part:** the UV Editor in UV Edit, the graph in Material, else the 3D view.
9. **The first time a key goes elsewhere than where the mouse rests,** the status bar says so, once each time the app is started.
10. **`Shift + F10` opens what a right click opens,** at what has the keyboard, or at the row it is in. Where a right click opens nothing, the status bar says so.
11. **The search finds panels and fields:** *Go to Position X*, *Go to Objects*. The names are those a screen reader is told, of what is in sight; no list is kept.
12. **A screen reader is told the part's name** as `F6` comes to it.

## Options for getting in

1. **`Tab` as in other programs, "back" on another key.** The project lead presses `Tab` as "back" all the time.
2. **A switch in Settings.** Whoever needs it can't get to Settings.
3. **Chosen: `F6` and `F10`.** Both were free, and Windows uses them so.

## Options for the two meanings

1. **As it was, and by the part in use only while keys are used.** The same key would then do different things on different days.
2. **Two keys instead of one.** There are none left that are as easy to remember.
3. **Chosen: the part in use,** as the project lead decided. Pointing at the UV Editor alone is no longer enough: one clicks it first, and most often has.

## `Alt` alone doesn't open the menus

In many Windows programs a tap on `Alt` does. Here `Alt` is held to turn and slide the view, and is often let go without a drag. The menus would then take the next key. `F10` does the same without that.

## Not in here: the menu key

Many keyboards have a key beside the right `Ctrl` that opens the same menu in other programs. The toolkit the app stands on drops it before the app sees it. Asking Windows for it directly would mean one more call outside Rust's safety, and one that hears keys while another program is in front, which virus checkers take for spying. So it stays out until the toolkit passes it on. `Shift + F10` does the same on every keyboard.

## Consequences

- A new bar or panel is drawn with `focus::in_part`, or `F6` passes it by; a test walks every layout and fails on a control in no part.
- A right-click menu is made with `right_click_menu`; a test fails on any other.
- `F6` and `F10` can no longer be given to a script. One that has them already has to be given another key.
- To know the names of the fields when no screen reader runs, the tree for one is made for a single frame as the search opens.
- Turning the view, choosing the next object, and wiring boxes still need the mouse: those are the review's next rounds.
