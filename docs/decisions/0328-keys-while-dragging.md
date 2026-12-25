# 0328. While something is dragged, only the drag's own keys count

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0028](0028-ask-about-controls.md)

## Problem

Keys pressed in the middle of a drag did what they always do. F during an extrude left the tool stuck, Ctrl + A during a move moved twice, and Ctrl + Z during a brush stroke tangled the undo history (review findings C9 and C10). Some tools held some keys back, each in its own way.

## Options

1. **Mend each tool.** The next tool, or the next key, forgets again.
2. **Keep the keys and carry them out when the drag ends.** A key pressed by accident then does something at a moment nobody expects.
3. **One check before anything reads a key: during a drag, what isn't the drag's own is passed over (chosen).**

## Decision

While a mouse button is held on a drag (a tool, the gizmo, a selection box, a brush stroke, a UV drag, a wire or box on a canvas, a number or slider in a panel), a key does nothing, unless it belongs to the drag:

- **Esc** cancels, as before, and **Tab** says to let go first, as before;
- **Shift + X, Y and Z** lock the gizmo's axes;
- **[** and **]** change a brush's size.

Shift, Ctrl and Alt held, and the wheel, work as before. Turning, moving and zooming the view isn't a drag here: the keys keep working. No key was added or changed.

## Consequences

- The check is in one place, `Workbench::drag_under_way`. A new kind of drag must be named there, and a test tries every shortcut the app has against every kind of drag.
- A key pressed a moment too early has to be pressed again.
