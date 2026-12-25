# 0332. Delete, Esc and Enter act on what you are doing

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0087](0087-one-look-for-every-window.md), [0258](0258-node-canvas.md), [0264](0264-starter-graphs.md), [0321](0321-one-reader-for-typed-numbers.md), [0328](0328-keys-while-dragging.md)

## Problem

The December 2026 review found four places where a common key did something else than what the person was doing, and one where a habit made two of something:

- On the Material and Paint pages **Delete** deleted the 3D object, often out of sight, unless the mouse happened to be over the canvas (U2).
- **Esc** in a number field kept the number typed so far *and* went on to deselect the object or leave the page (U8).
- Some windows didn't close with **Esc** or take **Enter** for their main button, and Esc went through to the page behind (U12).
- After a tool's drag the status bar still said "Esc cancels", when Esc then deselects (U22).
- A **double-click** on a starter graph opened two copies (U23).

## Decision

Each is a commit of its own and can be taken back alone.

**1. Delete on a page takes what is chosen on that page (U2).** On the Material, Paint and Sculpt pages Delete and Backspace take the chosen box, paint layer (its mask first, when the mask is what is chosen) or edit layer, wherever the mouse is. With nothing chosen they do nothing and the status bar says why. The object is never deleted there by a key; **Edit → Delete objects** still does it. In the Model mode and the points, edges and polygons modes nothing changes.

**2. Esc in a number field puts the old number back, and does nothing else (U8).** The next Esc does what Esc does there. This changes [0321](0321-one-reader-for-typed-numbers.md), where Esc kept the number. Enter, Tab and a click elsewhere keep it, as before.

**3. Esc closes every window and Enter presses its main button (U12).** While a window is open the two keys are its alone, never the page's behind it. In a text field Enter ends the typing first and presses nothing. Two buttons stay clicks on purpose, because a slip there costs more than a click: **letting a script reach files**, and **restarting for an update**. Esc still says no to both.

**4. After a drag the status bar says what Esc does now (U22):** "Drag again for another; Q puts the tool down, Esc deselects." Esc itself does what it did. Making it put the tool down instead was the other choice: that would change a key people know, to mend a sentence.

**5. The second click of a double-click on a starter graph is left out (U23),** on the shelf and in the window. One click still opens a copy; two clicks with a pause between open two.

## Consequences

- No new keys: the same keys, on what the person is working on.
- A new window takes its keys through `dialog::enter_or_escape` and is added to `Workbench::window_takes_esc`: while one of those is open, `dialog::HeldForWindow` keeps Esc and Enter from the page behind it. `workbench/window_keys_tests.rs` opens every window and tries both keys, and the list there grows with each new window.
- A new page with things of its own to delete is added to `Workbench::delete_on_a_page`.
