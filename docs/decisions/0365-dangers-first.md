# 0365. What can harm or shut out comes first

- **Status:** Accepted
- **Date:** 2026-12-30
- **Changes:** [0318](0318-surfaces-where-they-are.md) (the depth of surfaces), [0036](0036-autosave.md) (discarded backup copies), [0332](0332-delete-esc-and-enter-act-on-what-you-are-in.md) (Esc in a dragged number), [0277](0277-animated-boxes.md) (how fast the preview plays)

## Problem

The project lead asked for a disability check of the whole app, and for everything it finds to be mended. Three things it found keep people out of the app altogether or can harm them, and five more cost people work:

- **A press held longer than 0.8 seconds did nothing.** Somebody who presses slowly, or can't let go quickly, couldn't press a single button.
- **Two shapes with faces in one plane flickered** over a large part of the view while it turned: 18 500 to 41 500 pixels at each step. More than three flashes a second over an area that size can bring on a seizure.
- **The preview could flash up to 20 times a second** when a Pulse box said so.
- A held key did its command over and over; a brush's number changed when a hand slipped two points on it; Esc in the middle of dragging a number kept the wrong number and deselected; four things were deleted for good at one click; and Esc in Slit on a painted shape said that nothing was cut, though the cut stayed.

## Decision

1. **A press counts however long it is held,** with a mouse or a pen that acts as one. A finger held still for 0.8 seconds still opens the menu of the right button, as there is no other way to it on a screen; on a button it is a press.
2. **One distance tells a click from a drag: 6 points, everywhere** (`hands::CLICK_SLIP`). It was 2, 3, 4, 6 or 8 depending on the place. On a button any slip will do that ends on the button; letting go beside it calls the press off.
3. **A held key does its command once.** The arrows, Page Up and Down, the brush size keys, and typing in a field go on; undo and redo go on at most five times a second.
4. **Of two shapes with faces in one plane, the same one always shows.** Shapes that touch are drawn a 64th of a pixel apart, measured straight out from the face; a selected shape is in front of what it touches.
5. **The preview never shows more than three flashes a second.** A graph that is quicker plays slower and says so; pictures that would still flash too often are held back. The numbers a person sets, and what is exported, stay as they are.
6. **Esc puts back** the number, slider or colour that is being dragged, keeps the selection, and leaves no undo step.
7. **What is deleted from the app can be brought back:** a brush, a recipe and an alpha or picture of one's own, with a button in the status bar until the next is deleted. Backup copies that are discarded after a crash are kept in a folder for a week, and **Not now** (or Esc) leaves the question for the next start.
8. **A tool that takes back what it did stops the paint first** that is still following it, and never says that it is gone when it isn't.

Points 2, 3 and 7 (Esc in the recovery question) change what keys and the mouse do. The project lead was asleep; the recommended choices were taken ([0028](0028-ask-about-controls.md)) and stand at the top of the pull request.

## Options for the flicker

1. **Push faces apart by their slope,** as drivers offer. [0318](0318-surfaces-where-they-are.md) took that away because it puts a shape's inside in front of its outline.
2. **A fixed step for each object by its place in the list.** Simple, but in a big scene the last objects would stand far in front, and shapes behind would show through.
3. **Chosen: a step only between shapes that touch,** which few levels are enough for (`render::leads`). The step is the same all over a flat face, near and far, so two never cross. A shape that touches nothing is drawn exactly where it was.

For steps that small the depth image had to be finer. At 12 m it couldn't tell apart what was a millimetre apart, and at 100 m what was 8 cm apart. It now runs from 1 at the near end to 0 at the far one, which gives a ten-millionth of the distance everywhere. That also ends flicker between shapes that are close but not in one plane.

## Consequences

- Rules for new code: read clicks, drags and keys as before, and take the distance from `hands`. A control that is dragged keeps its old value with `number_field::held`. What the app keeps, outside a project, is deleted through `deleted::TakenOut`. A tool that replaces its last result once the button may be up uses `Workbench::take_back`.
- Selecting a shape changes which of two shows where they share a plane. Without a selection it is always the same one.
- Two faces in one plane *inside one object* can still flicker (two shapes joined into one, say): there is nothing to tell them apart by.
- A graph played slower than it is shows its movement slower too. The line under the player says so.
- Pressing a button now takes any slip on it, but a press on something that can also be dragged, such as a row or a number, still turns into a drag past 6 points. A setting for the distance is planned.
- Discarded copies of heavy scenes take up disk space for a week.
