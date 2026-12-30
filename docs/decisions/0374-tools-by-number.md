# 0374. The modelling tools by number

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0365](0365-dangers-first.md), [0367](0367-windows-by-keys.md)
- **Adds to:** [0038](0038-extrude-and-inset.md), [0040](0040-bevel.md), [0047](0047-loop-cut.md), [0049](0049-slit.md), [0051](0051-connect-bridge-weld.md), [0086](0086-groove.md), [0138](0138-curves-sweep-lathe.md)

## Problem

Extrude, Inset, Bevel, Groove, Loop cut, Slit and Weld onto a point could be taken with a key, but only a drag or clicks in the view carried them out (F-109 and F-512 of the accessibility review). Whoever can't drag, or can't see the view, couldn't model at all. The panel showed the first number only once a drag had made one.

## Options

1. **Enter repeats the last amount.** Small, but the first one still needs a drag.
2. **A field for the amount and a button Do it, which Enter presses.** The project lead's choice (question 3, 2026-12-30). Dragging stays exactly as it is.
3. **Both at once,** with the amount kept from a drag. This is what the second becomes once a drag leaves its amount in the field.

For what is shown before it is done:

1. **Do it in the document, and take it back,** as each frame of a drag does. A drag lasts a second and holds the mouse; a typed number stands as long as one likes. A save, an undo, a bake or another change in between would each have to know of it.
2. **Chosen: only draw it.** The result is worked out on a copy of the document and put into the drawing.

## Decision

1. **The Tool section begins with how far the tool goes:** Distance (Extrude, Inset), Width (Bevel), Depth (Groove: below 0 a groove, above 0 a ridge), Position (Loop cut). In the project's units and the world's size, as a drag measures it, with the same limits.
2. **Enter in the field takes the number, as in every other field, and the view shows the result.** Nothing is done yet, and the status bar and a line in the panel say so. **Enter again, or Do it, does it.** With the number already right, one Enter is enough.
3. **What is done is what a drag that far does:** the same session, edit, undo step, note and settings under Last edit.
4. **Esc lets go,** and puts the number back too. So does undo, before it takes anything else back. Another selection, tool or mode, or a press with the tool in the view, ends it as well.
5. **The tool stays in hand with its last amounts,** from a drag as well as typed, or changed under Last edit. After an extrude or an inset, whose polygons stay selected, **Do it again** adds one more.
6. **A number outside the limits is refused, not bent to fit,** and the status bar says what is wrong and what the number still is. Drags and arrows stop at the limit.
7. **An edit that would leave the shape as it is** isn't recorded, and the status bar says so.
8. **Tools that need a place choose among what is selected, or take it as numbers:**

   | Tool | Its place |
   | --- | --- |
   | Groove | The selected edges are its way, as before |
   | Loop cut | The selected edge (two points; a polygon's sides). On more than one loop, **Which loop** steps through them |
   | Weld onto a point | **Onto point** steps through the selected points, up to 64; the view rings it, and its place is written below |
   | Bridge | The two selected edges, borders or polygons, as `C` does |
   | Slit, Draw curve | The line's points, one at a time, as X, Y and Z; for Slit also **Along the selection** |

9. **Two entries in the command search, without keys:** *Do it* and *Type the tool's amount*, which puts the keyboard into the first number. They can be given keys with settings round 7.

## Consequences

- `ui::attributes::amounts` holds the rows, `ui::workbench::by_number` plans, shows and does. A new tool that drags gets its amount in `Amounts`, a way to plan it in `Workbench::plan`, and a line in `by_number_tests.rs`, where typed has to equal dragged.
- What is only shown (`DrawingCache::show_tried`) must never be read as a shape of the document. Picking, selecting and measuring go by `DrawItem::mesh` and `shown`, which stay the document's own; what follows the drawn shape (paint, bakes) waits meanwhile. Only the marks over it (the selection, hard edges) go by the result.
- **Enter with a modelling tool in hand did nothing before, and now does what the tool is set to.** That is the one thing somebody with a mouse may meet; Ctrl + Z takes it back.
- **Not possible by number yet:** welding a polygon onto a point elsewhere in one go (its corners and the point, in the Points mode, do the same); smooth bends while a curve is drawn (its points' handle type, afterwards); a slit from any other side than the view looks from.
