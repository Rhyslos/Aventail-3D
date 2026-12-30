# 0367. Every window by keys, and the app says what it does

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0087](0087-one-look-for-every-window.md), [0332](0332-delete-esc-and-enter-act-on-what-you-are-doing.md), [0364](0364-the-settings-window.md)
- **Changes:** [0332](0332-delete-esc-and-enter-act-on-what-you-are-doing.md) (Enter in a question is the button the keyboard is on), [0303](0303-scripts-panel.md) (`Tab` leaves the console line)

## Problem

The accessibility review of December 2026 tried the whole app without a mouse, and read what it hands to a screen reader.

- **No window could be used with keys but the new Settings.** Export, Bake maps, Align, the script manager and 37 lists opened with the keyboard on nothing, and `Tab` worked behind them. One could export, but not choose the format.
- **Nothing the app says was told to a screen reader.** Some 700 places write to the status bar, and it is how the app answers nearly everything.
- A question opened in silence. In the search, Enter could run the lit row *and* press a button behind it, and letters typed quickly after Space took tools. The console, the best tool a blind person could have here, couldn't be reached, nor left.

## Decision

1. **One place keeps the keyboard** (`ui::focus`), for everything drawn over the app: windows, questions, pop-ups and searching lists. What opens only says that it is there. A new window gets all of this from `Dialog`; a pop-up from `show_with_keys`, and a test fails on any that isn't shown so.
2. **The keyboard goes in as something opens:**
   - a **window** to its own title, if a key opened it. `Enter` then still presses its main button, as it always did, and `Tab` goes to its first field.
   - a **question** to its main button; where that button changes something better thought over (merge anyway, remesh a heavy shape, restart for an update, let a script reach files), to the one that changes nothing.
   - a **pop-up** to its chosen entry, or its first.
3. **`Tab` goes round in it, and arrows stay in it.** Closing it gives the keyboard back to what had it.
4. **A frame shows where the keyboard is once a key was used,** the one Settings has, and what has it is scrolled into sight.
5. **With the mouse nothing changes.** No frame is drawn, and beside a window one works next to (the library, the starter graphs, Auto-unwrap's steps) the tools' single keys go on working.
6. **In the four searching lists** (commands, boxes, shapes, tools) `Tab` does what Down does. A reader is told how many were found, and which row is lit.
7. **What is pressed after a key that opens something** (Space, `B`, `E`) **waits for one frame,** so it lands in the search or the list however slow the frame is.
8. **What the app says is told once** (`ui::announcing`): politely; a mistake, or the answer to a key that changed nothing, at once. Nothing is told while something is dragged. Words that differ only by a number are told when the number has stood still for 0.6 seconds, or every ten seconds. The same answer to the same key is told again.
9. **`F11` puts the keyboard in the console line,** `Tab` leaves it, and what a script prints is told.
10. **Make your own box, Library and Starter graphs** are built like every other window: their main button on the right, a **Close** or **Cancel**, a name for each field.

## Options for the first place in a window

1. **Its first field,** as many programs do. But `Enter` would then open a list where it has always pressed Export.
2. **Its main button.** The way to it passes over everything the window says, and `Shift + Tab` would be the way in.
3. **Chosen: its title.** A reader hears what has opened, `Enter` and `Esc` do as before, and `Tab` begins at the top.

## The tests, and the long walk

The review's own tests (`workbench/access_tests/`) come in with this. What holds what is mended takes seconds and runs on every pull request. Three walk through every place there is and write lists to look at; `Tab` through them all takes seven minutes. **They are run by hand at the end of each phase,** with the heavy-mesh check, rather than every week by a machine: nothing reads their lists but a person, and what they found once is held by quick tests. Tests of findings that wait for later rounds are there too, each marked with its number.

## Consequences

- `Tab` alone in the main window still steps back to the Model mode. Getting into menus and panels without a mouse waits for the project lead's answer (question 1 of the review).
- A tab character can no longer be typed in the console line. `Ctrl + Tab` was proposed for it; new keys wait for the same answer. The script editor keeps `Tab` for writing one, and a line under it says that `Esc`, then `Tab`, leaves.
- Enter in *Merge anyway*, *Remesh anyway*, *Sculpt under them* and *Dissolve*, which used to do nothing, now presses the button that changes nothing.
- What a message says and when is tested; how it sounds is for a person with a screen reader to judge.
