# 0327. Work that wouldn't fit in memory is refused before it starts, and a fault is tried once

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0142](0142-modifier-stack-and-remesh.md), [0301](0301-script-runner.md)

## Problem

Running out of memory ends the program without a word, and without an emergency copy, as it isn't an error the program can catch. Two Arrays of a thousand on one shape did it, and so did a script that kept asking for shapes or gave everything very long names (review findings S10 and S18). And a background job that went wrong was forgotten, so it was started again every frame, each time writing another emergency copy (S15).

## Options

1. **One fixed limit on polygons.** There is one already (30 million a shape), but what a computer can take depends on the computer and on what else is open.
2. **Ask how much memory is free, and work out what the result needs before making it (chosen).**

## Decision

- **Modifiers:** each says how many polygons it will make from what it is given. At 600 bytes a polygon (measured: 410 while it is made, and room for the card's side) it must fit in the free memory with 512 MB left over, along with what is being worked out beside it. Up to 500,000 polygons are always allowed. A refused modifier says so where every refusal is shown, with both numbers and what to do. How heavy a stack is, and so whether it goes to the background, is worked out from what each modifier hands to the next.
- **Edits** (an extrude of very many polygons, say) ask the same.
- **Scripts:** what a script makes the app keep, its changes and the shapes it adds or makes grow, counts against the script's own memory limit. What was in the project before is free.
- **Names** given to objects and edit layers can be at most 256 characters. Longer ones in files still open.
- **Faults:** background work goes through `scene::caught`. A fault becomes a result like any other: shown as a refusal, kept with what it was worked out from, and tried again only when that changes. One run writes at most three emergency copies of a project, and never the same work twice.

## Consequences

- The same project may show a modifier's result on one computer and a refusal on another. Nothing is lost: the settings stay, and it is worked out again when the shape or a setting changes, or the modifier is switched off and on.
- A new modifier must say how many polygons it makes (`polygons_made`).
- New background work goes through `scene::caught` and keeps the fault with its input.
- When a computer can't say how much memory is free, only the fixed limits hold.
