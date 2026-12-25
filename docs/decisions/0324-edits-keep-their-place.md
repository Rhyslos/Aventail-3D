# 0324. Edits keep their place, one element at a time

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0032](0032-edits-find-their-points-again.md) (finding by place), [0044](0044-edits-that-hold.md) (the shape's structure), [0090](0090-stable-element-names.md) (stable names, which waited for this)

## Problem

An edit names the points, edges or polygons it was made on by number. When something below it changes, the numbers can land elsewhere, so an edit also keeps where its elements were. The December 2026 review found this going wrong (C2, C4, C14, C25):

- **Places were always stretched with the shape's whole box.** Extrude a cube's top, then edit its front; switch the extrude off, and the box is lower, so the front was looked for lower down, not found, and the edit was thrown away. Two extrudes and one switched off was enough.
- **It was all or nothing.** One point of many not where it was, and every element was looked for by place, those that hadn't changed too.
- **Some edits kept only numbers:** Pack, UVs edited by hand, vertex colours, the baker's cage. So did the points and polygons chosen for Displace, Scatter and Shrinkwrap. They landed on whatever had the number.

## Options

1. **Try the numbers and the exact places first, then the stretched ones, element by element.** Simple, but a guess: a place can be right for the wrong element.
2. **Follow stable names (0090) and numbers first, then places, element by element, and stretch places only when the primitive itself was resized (chosen).** It needs the names to survive a resize and the edits to keep them, so the file format grows.
3. **Work every edit out again from the first one,** as some CAD programs do. Exact, but it would be a new modelling core.

## Decision

`mesh::Anchors::refind` says what became of each element, in this order:

1. **The shape is built as it was:** the numbers are right as they are.
2. **The same number with the same name:** the same element.
3. **The same name under another number:** the element is followed there. A polygon whose corners are all there but which has been cut since (a loop cut switched on under the edit) is every polygon inside those corners; an edge likewise.
4. **By place,** where the names are gone: exactly where it was. Only when the *primitive* was resized or given other segments are places stretched, by as much as the primitive was; what sticks out past it keeps its distance.
5. **None of these: it is missing,** and the edit says so ("parts missing"). Nothing else is taken in its place. An edit with nothing left is left out until its elements are back.

So that names can be followed:

- a primitive's points and polygons have the same names at any size;
- an extrude's end keeps the name of the polygon it was, and each of the walls has a name of its own.

**What keeps its place now:** every edit in the list, Pack, UVs edited by hand, vertex colours and the cage included, and the points and polygons chosen for Displace, Scatter and Shrinkwrap. They are written down anew when the shape is baked, split or joined.

**The file format is 116.** Each edit keeps its elements' names, each polygon's number, and the primitive's size when it was made.

**Older projects** open as they were: their edits don't say what size the primitive had, so both readings are tried (exact, and stretched with the box as before) and the one the names and places bear out best is taken. Every edit gets at least the place it got before. **Some get one back:** an edit that had silently been thrown away shows again, so an old project can look different from when it was last saved, in having edits its list always held.

## Consequences

- Switching an edit off and on, deleting it, changing its values or moving it in the list leaves edits on other parts where they were. A test runs many first edits against many later ones, on elements the first touched and ones it didn't.
- An element the first edit made is gone while that edit is off, and back when it is on again.
- Files grow by the names: about 8 bytes for each point and 12 for each polygon an edit names, before packing.
- **Not covered:** [layout snapshots](0114-layout-snapshots.md) put a whole shape's UVs back by polygon number, as before; they are meant for the shape they were taken of.
- A mirrored edit from before edit symmetry (decision 0126) finds both sides again (C25).

## Speed

Measured before and after on the two-core test machine (`crates/scene/tests/refind_speed.rs`, a sphere with an extrude under many later edits, a quarter of them extrudes; the middle of several runs):

| Polygons | Later edits | Dragging the first edit | Switching it off |
|---|---|---|---|
| 2 048 | 10 | 4.5 ms, was 4.5 | 2.7 ms, was 2.6 (9 of 10 edits were lost) |
| 2 048 | 100 | 37 ms, was 37 | 35 ms, was 16 (91 lost) |
| 2 048 | 400 | 150 ms, was 153 | 149 ms, was 53 (370 lost) |
| 64 800 | 10 | 41 ms, was 42 | 28 ms, was 35 |
| 64 800 | 100 | 334 ms, was 329 | 307 ms, was 328 |

Finding elements costs no more than it did. Switching an edit off takes longer on a light shape because the later edits are now really made.

**Slower:** a stroke of vertex colours now also keeps where its polygons are. A frame of one takes 0.3 ms instead of 0.1 with 1 300 polygons painted, and 38 ms instead of 21 with 131 000 painted in one stroke.
