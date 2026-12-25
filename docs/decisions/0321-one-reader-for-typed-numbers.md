# 0321. One reader for typed numbers

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0030](0030-transform-gizmos.md), [0068](0068-pivot-editing-and-scene-units.md), [0226](0226-brush-bar-look.md)
- **Changed by:** [0332](0332-delete-esc-and-enter-act-on-what-you-are-doing.md): Esc puts the old number back instead of keeping the one typed

## Problem

The December 2026 review (U3, U4, U9) typed numbers into the running app. 0.25 over a size of 1 m gave 1.25 m; "2,5" gave 2 m, though a comma is what a Norwegian keyboard's number pad types; "50cm" in a project in metres gave 50 m; and in the brush bars 35 over 20 gave 2035. None of it was said. The toolkit's number field uses the text after every key, so each half-typed number was applied, and when the text stopped making sense the last number that did stayed.

## Options

1. **Our own field round the toolkit's (chosen).** `ui::number_field` holds the toolkit's field and slider, with one way of reading text. Every field in the app is made by it.
2. **A reader handed to each field where it is made.** Fewer changes, but about a hundred places to remember it, and the next field forgets.
3. **Turn every typed comma into a point** before the interface sees it. It would change commas in names and scripts, and do nothing for units.

## Decision

- **A typed number is used once, when typing ends:** Enter, Tab or a click elsewhere, and before Ctrl + S saves. Not after each key. Dragging a field changes the model as you drag, as before.
- **A comma is a decimal point.** Spaces are left out ("1 000"). A text that could mean two numbers isn't read: "1,000.5", and "1,000" where only whole numbers go.
- **Lengths take mm, cm, m, km, in and ft,** large or small letters, with or without a space, whatever unit the field shows. Without a unit a number is in the field's own.
- **Other fields take the sign they show** (°, %, px, ×), and no other: "50px" isn't a size.
- **What can't be read changes nothing, and the status bar says so.** So does a size of 0.
- What a field takes comes from the sign it shows, so a new field needs nothing more. A test reads the source and fails when a field is made any other way.
- **Esc is left as it was** (the review's U8 is a question for the project lead): the number typed so far is kept, and Esc then does what it does elsewhere.

## Consequences

- The model no longer changes while a number is being typed, only when it is finished. Dragging and the small arrows are the way to watch it change.
- One undo step for each number typed.
- The toolkit's own colour list, behind the small colour buttons, has fields we don't make: a comma is turned into a point there, but text it can't read is still left out without a word.
