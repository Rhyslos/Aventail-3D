# 0326. What the graphics card can't hold is drawn simpler, and a lost card isn't the end

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0035](0035-heavy-meshes.md), [0266](0266-scene-tabs.md)

## Problem

wgpu, the library the app draws with, ends the program when it is asked for a buffer larger than the graphics card allows. The app never asked for more than the library's standard 256 MB, and never checked: every polygon of a 3-million-polygon shape selected, or any shape of about 11 million polygons, closed it (review finding S5). It also ended at the next upload after a card was lost, when a driver updates or restarts itself, a laptop changes cards or a remote session takes the screen (S19).

## Options

For size:

1. **Refuse big shapes.** Simple, and takes away work the rest of the app can do.
2. **Cut everything into pieces.** Nothing left out, but edges read their points from storage by number, so a shape can't be cut without its points being copied into each piece: a rewrite of how shapes are drawn.
3. **Ask the card for what it has, cut what can be cut, and let something simpler stand in for the rest (chosen).**

For a lost card:

1. **Write emergency copies and end.** Safe, but a driver update in the middle of work would still close the app.
2. **Take up a new card inside the same window.** eframe keeps the card its window opened with, so this needs a changed copy of eframe.
3. **Keep the app outside the window, and open another window (chosen).**

## Decision

- The app asks for buffers as large as the card offers, up to 2 GB. Every buffer whose size depends on the scene is made in `render::upload`, which looks at the limit first and catches the card running out of memory.
- Selections, highlights and helper lines are drawn in pieces of at most 256 MB, so nothing of them is left out unless memory runs out.
- A shape that is still too big is shown as its box until its simplified copy is ready, then as that. A cartoon outline that is too big is left out. The status bar says so once; the shape itself is whole, and saves and exports as always.
- When the card is lost the window closes and another opens with a card found anew. Every tab with its undo steps, its unsaved work, a running save and its backups goes on. After five losses within two minutes the app writes emergency copies, says so and ends.
- Anything else the card refuses is said in the status bar instead of ending the app.

## Consequences

- A buffer whose size follows the scene must be made with `render::upload`; `create_buffer` on its own is for fixed, small sizes.
- Anything kept in the interface that names a texture on the card must be let go of in `forget_pictures`.
- After a loss the first moments are slow, as everything is uploaded again.
- Tested with a device whose limits are set low, and by losing the software driver's card. A real driver restart has not been tried.
