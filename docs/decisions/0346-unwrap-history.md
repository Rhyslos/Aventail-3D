# 0346. Unwrap History

- **Status:** Accepted
- **Date:** 2026-12-27
- **Replaces:** [0114](0114-layout-snapshots.md) (layout snapshots)
- **Follows:** [0189](0189-paint-follows-the-model.md), [0190](0190-repack-and-unwrap-keep-paint.md) (paint stays with its pieces)

## Problem

The project lead asked for "the option to … compare the unwrap layers if you change them, like a version control kind of thing", and later: "I wanna rework how the snapshots work, because the menus are confusing and also I like Unwrap History instead of snapshots." By his answers:

- a version is kept by itself each time the unwrap changes in a big way, beside those kept by hand;
- a version holds the painting as it looked then, not only the unwrap;
- two versions are seen side by side or on top of each other, with what moved marked;
- a panel takes the place of the Snapshots menu: a list, newest first, each with a small picture, a plain name, when, and who kept it. Two buttons: **Go back to this**, **Keep this one**.

Snapshots (0114) held the UVs by polygon and nothing else, had to be taken by hand before the change, and lay behind a menu with five buttons a row.

## Options

- **What a version holds of the shape.** UVs by polygon number, as snapshots did, can't tell a polygon that is still there from a new one that got its number. **The shape itself (chosen)**: points, polygons, UVs, seams and material slots. It shows the unwrap as it was whatever became of the model, says exactly which polygons are still the same, and lets old paint be laid on a changed model.
- **What it holds of the painting.** A picture is enough to look at, but not to go back to. **All its layers (chosen)**, with masks, channels and strokes.
- **How it is kept small.** Ten paintings of ten layers at 2048 are 1.6 GB of pixels. **Packed tile by tile as project files pack them (chosen)**, on another thread; until then the version shares the pixels the undo history holds anyway. So keeping one takes no time, and saving copies the packed tiles.
- **How a big change is noticed.** Each tool saying so would leave out scripts, recipes and tools to come. **By what the step recorded (chosen).**

## Decision

- **`scene::versions`:** `UvVersion { id, name, when, by_hand, objects, paint }`, in place of `UvSnapshot`; `Command::SetVersions`. An object is kept as a `mesh::kept::KeptShape` (and the shape its paint lay on, where modifiers make that another), a painting as a `paint::kept::KeptPaint`. Both hold what they were given until they are put away; versions of one shape share its points and polygons, and paintings share tiles that are the same.
- **By itself** (`ui::workbench::unwrap_history`): the workbench remembers each shape and painting as last seen. When a new step recorded a big change (`versions::big_change`: Unwrap, Project, Straighten, Relax, Pack, a trim row, a texel density, another UV set, or corners set by a tool: Stitch, Cut, Align, Orient, Copy UVs), what was seen before it is a version called after it: *Before Pack*. It joins the step, so one undo takes back both.
  - Not for pieces dragged by hand, the UV brushes and the lattice, nor for a step that ends where it began.
  - Settings of the same edit changed one after another, and seams marked with live unwrapping, make one, before the first.
  - Everything on the same texture is in it, since packing moves it all and a painting is all of theirs.
- **How many:** the ten newest made by themselves, taking 100 MB together at most (the newest stays whatever it takes); 32 kept by hand, which never go by themselves. **Keep this one** makes one of the first kind one of the second. The panel says so, and how much room they take.
- **Looking at one changes nothing.** The editor shows it beside the unwrap now, or on top with a slider that fades between them. Both pan and zoom together. Pieces that moved are outlined, and a piece clicked in one is lit in both. No tool works in the editor meanwhile; a band across the bottom says that it is only looking, with the button that ends it. So does **Now**, the first in the list.
- **Snapshots of older projects** open as versions kept by hand, under their names. They have no time, no painting, and only the UVs by polygon.
- **Project format 120** (`v120`): shapes, strokes and paintings that are the same are stored once, strokes the project's own layers still have by their number there, and the tiles after the project's own (version 115's part of the file). They stay packed when a project opens.
- **A renamed material** takes its paintings in the versions along.

Going back is [decision 0347](0347-going-back-to-an-unwrap.md).

## Consequences

- **Measured** on a slow two-core machine (`heavy_paint_check`), with grainy paint, which packs badly: keeping a version takes the window 1 to 3 ms, and packing it away 0.3 s (2048 px, 10 layers) to 0.5 s (4096 px, 4 layers) on another thread. One weighs about 15 MB at 2048 px with 10 layers, a third of what the project weighs without versions (44 MB); seven of those fit in the 100 MB, and saving goes from 0.4 to 0.6 s. A small painted project (1024 px, 3 layers) goes from 4 to 15 MB with ten versions.
- Projects saved now need this version of the app.
- No new keys or mouse actions: only clicks in the panel, and the UV Editor's own panning and zooming.
- An unwrap changed by a modelling tool (a bevel mending its UVs, say) makes no version: those are the model's changes, and undo has them.
