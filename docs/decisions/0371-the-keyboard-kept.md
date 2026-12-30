# 0371. Seeing where the keyboard is, keeping it, and fewer stops

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0367](0367-windows-by-keys.md), [0369](0369-every-control-says-what-it-is.md)
- **Changes:** [0367](0367-windows-by-keys.md) (the frame is thicker; the main window is gone through like any other), [0332](0332-delete-esc-and-enter-act-on-what-you-are-doing.md) (Esc on a control ends there), [0084](0084-view-dice.md) (the dice has a list for keys)

## Problem

Windows and questions can be used without a mouse since decision 0367. In the main window the accessibility review of December 2026 found:

- **Where the keyboard is couldn't be seen at 62% of its stops.** No button the app draws itself showed it.
- **It went out of sight.** With the Levels panel open, 284 of 426 stops were below a panel's edge, and nothing scrolled.
- **It was lost after nearly everything:** Enter in a number, a name typed, a button that greyed out. Esc on a button also deselected the object.
- **`Tab` was one line of 77 to 426 stops.** To change a height one passed every button of every bar.

## Decision

1. **One frame everywhere,** drawn in one place (`ui::focus`) for whatever has the keyboard, once a key was used. It is 2 points of the accent's light colour with a dark line inside, so it shows on a chosen, coloured button too. Never for the mouse.
2. **What has the keyboard is in sight.** Every panel, list and shelf scrolls to it, one inside another too, and a test fails on a part that scrolls without it. Turning the wheel stops that: then somebody looks elsewhere.
3. **What belongs together is one stop for `Tab`:** a row of buttons, a menu line, the tabs of a panel, the cards of a shelf, choices side by side, the rows of a list. The arrows, `Home` and `End` move inside, and never out of it. `Tab` comes back to where one was.
4. **In a list,** up and down go from row to row, and right goes into the row's own buttons (the eye, the fold), left back.
5. **What uses the arrows itself stays a stop of its own:** a number, a slider, a text. In a list only that of the row one is on.
   Of many like parts with settings of their own (the levels of detail) `Tab` goes through the one in use, and up and down go from one to the next.
6. **The small arrows beside a number aren't stops.** Up and down do the same on the number.
7. **The keyboard stays:**
   - on a number or a text after **Enter**, to type the next or go on with `Tab`;
   - on the row whose name was typed;
   - nowhere, if a key in the view began the typing (the name of a frame on the material canvas): the view's keys work again at once;
   - on the button that was pressed; if that is gone or greyed out, on what is nearest to it, in the same row if there is one.
8. **Esc does one thing at a time.** In a field it puts back what was there; with nothing typed, or on a button, it lets go, and the app's own keys work again. Only the next one deselects.
9. **Whoever took up a field with the mouse** has the app's keys back after Enter, as always: `W` moves, and isn't swallowed by the number.
10. **Every menu takes the keyboard** as a key opens it, on its first entry. Only lists inside menus did.
11. **The view dice, pressed with a key,** opens its 26 sides as a list. It did nothing.

## The arrow keys, where they did something else

- **Kept:** up and down in a number, left and right in a text and on a slider, the arrows in Settings' own rows, in the searching lists and in menus.
- **Changed:** on a button of a row or a list the arrows used to jump to whatever was nearest in the whole window. They now stay in the row. On a control that belongs to nothing they still do that.
- **Not used:** right doesn't unfold a row of Objects, as it does in Windows' own trees. It goes to the fold button, where Enter does it, because the same key has to reach the eye.

## Options for the stops

1. **A stop for each bar only, and keys for the rest.** Fewer still, but every bar would need keys of its own.
2. **Keep every stop and add keys that jump.** What one passes with `Tab` would stay as long.
3. **Chosen: what Windows does.** Someone who uses other programs without a mouse knows it. The parts already say what they are (decision 0369), so a new row of tools needs nothing more.

## Consequences

- How to add a row, a list or a field that is there only for a while stands in [CONTRIBUTING.md](../../CONTRIBUTING.md#every-control-says-what-it-is).
- The walk through every place, on every pull request, also fails on a control no key gets to, a stop nobody is told of, two parts that share a stop, and a bar or list with more than eight stops.
- The long walk with `Tab` (`tab_through_every_place`) stays by hand at the end of a phase, as decision 0367 has it. The review planned it for a weekly run; what it was meant to find is now found on every pull request, in seconds. It still takes seven minutes, and lists what only the arrows reach as "never reached".
- **How one gets into the panels from the view** still waits for the project lead's answer (question 1 of the review). Until then a screen reader, or a click in a field and `Tab`, is the way in.
- With the keyboard on a button the app's single keys are still not heard. That is part of the same round.
