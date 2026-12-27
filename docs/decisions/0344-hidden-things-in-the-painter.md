# 0344. Hidden things in the painter

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) found things that were there and that nobody would find (M11, M14 to M20). The page keeps its layout: each moved only to where its kind already lives.

## Decision

- **An effect brush's own settings come first in the Paint tab**, right under its name: Projection's picture, Hue shift's angle, what Clone copies from. They were in a closed section at the bottom, which now holds Paint through alone and is called **Hidden parts**. The message about a missing picture says where it is.
- **Every row of ··· is clicked anywhere on its width.** What can't be used is greyed with its own reason.
- **Masks are added near the layer:** a **Mask** row among its settings, with **Add mask** (white, black, smart), or Invert mask and Remove when it has one. They are no longer in ···.
- **Dirt, Wear and Rust are listed** without the realism channels too, greyed, saying what they need. Their smart masks are on the shelf always: a mask works on any layer, and only the ready-made layers lay roughness and metal.
- **+ Picture…** in ··· brings a picture file in as a layer, as Attributes → Materials → Image… does. Either way it goes above the chosen layer now, like every new one, and is chosen; it always went on top.
- **Copy to material** in ··· puts a copy of a layer on top of another material's layers: paint, masks, channels, strokes and all, at that texture's size. Paint lands at the same places of the texture; gradients, smart masks, materials and graph fills are made again on that material's shapes. A Seam blend layer belongs to its own seams and can't be copied.
- **Command search has the painter in it** (`workbench/paint_entries.rs`): the paint tools with their keys, mirror painting and smoothing, the shelf's brushes and your own, every kind of layer, what can be done with the chosen one, and each smart mask. Choosing one opens the Paint page.
- **The effect brushes' cards on the shelf show what they do**, with the tool row's pictures and two new ones, for Blend and Hue shift. They all showed the same soft dot.
- **Going through the page as someone new to it** mended small things of the same kind:
  - the brush drop-down shows the same pictures as the shelf, and all its brushes at once;
  - rows of the ☰, 3D, Lit and Show lists are clicked anywhere on their width;
  - Projection's Scale, Move and Shown are grey until there is a picture;
  - Save brushes…, Save style…, Save material… and Unmark all say why when they are greyed;
  - Smudge says what its Flow does (how long it holds on), which isn't "how strong";
  - every paint tool has a line of help, in its tooltip and in the search;
  - a hex colour can be typed: after three digits the field filled itself in with those;
  - whole percentages read 100%, not 100.0%;
  - the status bar no longer goes on about selecting once you are painting again.
- Each entry is written once (`NewLayer`, `LayerOp`), for the buttons, the menu and the search alike.

No new keys.
