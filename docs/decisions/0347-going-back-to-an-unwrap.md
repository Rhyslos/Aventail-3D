# 0347. Going back to an unwrap, and what couldn't be kept

- **Status:** Accepted
- **Date:** 2026-12-27
- **Follows:** [0346](0346-unwrap-history.md), [0189](0189-paint-follows-the-model.md), [0232](0232-each-model-its-own-texture.md)

## Problem

A version of the unwrap holds the painting too. Going back to it can mean two things: only how the pieces lay, with today's paint on them, or how the model looked then. The project lead's answer (27 December 2026): ask each time. Whatever is chosen, nothing may be lost by trying, and paint may never end up in the wrong place, also when the model was edited since or other objects came to the same texture.

He also asked that the paint stays with its pieces whatever is done to the unwrap, and that the app says plainly when something couldn't be kept or a bake needs doing again.

## Decision

**Going back**

- **Go back to this** asks: **Only the unwrap** (`Enter`) or **The unwrap and the old painting**. With no paint then or now there is nothing to ask.
- It is one undo step, and how it is now is kept as a version first (*Before going back*).
- **Only polygons that are still as they were** (the same polygon with the same points) get their UVs back. Those made since keep theirs.
- **Polygons made since that would lie under the old pieces are moved** to a free part of the texture, no bigger than they were, so they don't show each other's paint.
- **Today's paint** moves with its pieces as after any change (0189).
- **The old painting** is put back texel for texel, and then laid from the version's shapes on the model as it is now by the same paint following: polygons still the same show exactly what they did, and those made since take the paint nearest to them. If nothing is left of the model as it was, the old painting can still be laid on it this way; the unwrap alone can't go back, and the question says why.
- **An object that came to the texture later** isn't in the old painting. It gets a material of its own with a copy of today's painting, so it looks as it does now.
- The work runs on another thread with a **Stop**, like every long command (0330).

**Shapes that share a painted texture**

- **Shapes sharing a painted texture stay beside each other.** Unwrap, Unfold, Pack and Auto-unwrap lay the selected shapes out over the whole texture. Where that would now lie over the painted pieces of another shape with the same material, all shapes with that material are packed side by side in the same undo step (`Workbench::do_beside_others`), and the status bar says so. Before, the other shape's paint was lost under it. Shapes that lay over each other already (a trim sheet, copies on purpose) are left alone, and so are textures without paint.

**What couldn't be kept is said** in the status bar after paint moves (`paint::follow::Unkept`):

- pieces laid over each other want different paint in one place: "Some paint couldn't be kept";
- pieces much smaller on the texture (under 70% of their size along a side) hold less detail: fine paint is softer.

Both name Unwrap History, which has it as it was.

**Baked maps that no longer fit** show a note in the Paint layers panel and in Unwrap History, with **Bake again**: the maps of the Bakes section, and those last baked into a folder with the Bake window, for the same objects into the same folder.

## Consequences

- A test paints a pattern in every kind of layer on two shapes with one texture, changes the unwrap in every way there is, and compares the model's look: 42 ways, each undone again texel for texel. Where a way can't keep the paint (pieces projected or stacked onto each other), the test checks that the app says so.
- Fill layers made from a material graph lie by the texture square, not by the pieces: their pattern is made again on the new unwrap.
- Maps baked in the Bake window are only known while the project is open.
