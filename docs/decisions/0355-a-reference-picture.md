# 0355. A reference picture in the corner of the view

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on picking colours ([0183](0183-colour.md)) and on pictures kept in the project ([0353](0353-stencils-and-decals.md)).

## Problem

Whoever paints from concept art had it in a second program, or on a plane in the scene, which then went out with the export unless it was hidden (M7 of the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)). Colours couldn't be taken from it.

## Options

How colours are taken:

1. **A click on the picture takes the colour there** (chosen by the project lead on 28 December 2026). Nothing else can be done with a click there, so nothing is lost.
2. Only the colour picker (`P`) takes one. Safer against a slip, and one press more each time.

Where the picture is kept:

1. **In the project** (chosen): it is there the next day and on another computer.
2. Only its place on the disk: small, but gone when the file moves.

## Decision

- **Show** at the bottom of the Paint page's view, then **Reference picture…**: a picture file, kept with the project at 2048 pixels across or down at most. It is one undo step, saved in format 127, and no export takes it. One picture a project.
- It lies in a **corner of the view**, over the model, under the brush bar and above the tools.
- **Click** takes the colour, the average of 3 × 3 pixels as picking elsewhere does. `P` over it does too.
- **Drag** it and it goes to the nearest corner. **Its inner corner** sizes it. A small **×** puts it away, and the tick in Show brings it back.
- **Where it lies, how big it is and whether it is put away** belong to the app's own settings, not to the project. Moving it is no undo step and doesn't make the project unsaved.

## Left out

- Several pictures, turning and zooming within one, and the picture on other pages.
- Letting it float anywhere: a corner is where it covers least.

## Consequences

- What lies behind it can't be painted until it is moved or put away.
- A project grows by the picture's size.
