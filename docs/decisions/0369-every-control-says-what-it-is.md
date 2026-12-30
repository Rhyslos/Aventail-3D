# 0369. Every control says what it is

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0367](0367-windows-by-keys.md), [0213](0213-paint-interface-overhaul.md)
- **Changes:** [0213](0213-paint-interface-overhaul.md) (a right click on a palette's colour opens a menu; it took the colour out at once)

## Problem

The accessibility review of December 2026 read what the app hands to a screen reader. Most buttons had a name. The rest had not:

- **94 controls had no name,** and every setting of every material box. A reader said "50%, slider".
- **The brush's numbers told no number,** and which mode, tool, switch or tab was on wasn't told at all.
- **Greyed-out controls didn't say why.** The reason stood in a hint, for the mouse only, or nowhere.
- **Lists didn't say where one is in them,** nor which row is chosen in a way Windows knows. The window was one long heap without parts.
- **The 3D view, the UV Editor and the three material canvases said one word each.**
- A colour was only a number. A slow finger on a palette's colour took it out, unsaid.

## Decision

1. **A control tells its name, kind, value with its unit, and state,** from the words that are on the screen already. Where those say nothing alone, the name says more: "Texture size 1024 × 1024 px", "Budget, level 3".
2. **A field without a name takes the label straight before it** on its line, or straight above it. This is done once for the whole app (`focus/tree.rs`), as the frame ends, so a new row needs nothing.
3. **What shows a choice has the choice in its name:** "Shaded (Shading)". Somebody who speaks to the computer says the words they see.
4. **Greyed out always has a reason,** told to a reader and shown as a hint. `add_when` and `show_when` ask for it.
5. **The window has parts with names** (menus, palette, bars, each panel, each list that opens), read in the order they are seen in, the status bar last. `Tab` goes through a window's buttons from left to right too; it went from right to left.
6. **Lists and trees tell** "3 of 12", how deep a row is, whether it is chosen, and what its row shows beside the name (kind, blend, opacity, hidden).
7. **Each canvas has a sentence:** what it shows, what is chosen, how big and where. It changes with the selection, stays still while a button is held, and is told when one comes to it, not read out as it changes.
8. **Colours have words:** "dark orange, #C8783C".
9. **A right click on a palette's colour opens a menu** with *Use this colour* and *Take it out of the palette*.
10. **A test walks through the whole app** and fails, with the place, on a control that lacks any of this.

## Options for the names

1. **Name each field by hand.** Exact, but it is what was forgotten 94 times.
2. **Have the test alone find them.** It finds what it opens, after the fact.
3. **Chosen: the label before a field names it,** by hand only where there is none or it says too little, and the test for the rest. A label on another line, or a whole sentence, is never taken.

## What Windows doesn't get yet

AccessKit, which hands all this to Windows, leaves out two things in the version we use: whether something is open or closed, and the keys of a menu entry. So "open" and "closed" are told as what the control holds, and the keys stay in the name as well as in their own field. Both can go when AccessKit passes them on.

It also asks the *list* for how many rows there are, and counts rows from 0. Decision 0367's lists gave each row the number, counted from 1: Windows would have said one too many, of nothing. That is mended here, and the tests read the tree the way Windows does.

## Consequences

- How to make a control that tells what it is stands in [CONTRIBUTING.md](../../CONTRIBUTING.md#every-control-says-what-it-is).
- Hints that only say more (not a reason) are still for the mouse alone. They come in a round of their own.
- Where the keyboard is, and how many times one presses `Tab`, is the next round.
- Greyed-out controls that said nothing now have a hint that does.
- What a reader says in the end is for a person with one to judge. The words are easy to change: they are in the language package like all others.
