# 0364. The Settings window

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0023](0023-one-settings-window.md), [0362](0362-settings-faults-first.md), [0363](0363-each-setting-on-its-own.md)
- **Changes:** [0087](0087-one-look-for-every-window.md): this window is moved and made larger

## Problem

The Settings window had grown with the app: five sections, sorted by when things were built. Units, warnings and updates were under Interface; undo had a section for one choice, and Viewport was four screens long. Nothing said what had been changed, only everything could be put back, and there was no search. It covered the view it changed. The [overhaul](../plans/settings-overhaul.md) adds some 325 settings, which that window could never hold.

## Decision

1. **Pages in four groups** (App, View, Work, Computer), and This project last. A page is shown once it has something on it: Modelling, Sculpting and Materials come with their rounds.
2. **Each row is drawn from its description alone.** A setting says its sentence, its tip, other words for it, whether it is seldom changed, its unit and its slider (`config::Setting`); its kind of value says how it is drawn (`settings::rows`). The window, search, the command search, going back, the manual's table and the tests follow.
3. **One look for each kind:** a tick; up to four choices side by side, more in a list; a colour as swatches; a number as a slider with its number beside it.
4. **Search** over names, explanations, choices and other programs' words. What is found is the row itself.
5. **A dot on what is changed,** and going back one by one, by page, or all, each of which **Undo** in the window takes back. It undoes what was changed in the window, not what a menu changed meanwhile.
6. **More** holds the seldom changed, so a section shows no more than eight rows.
7. **The window is moved, made larger, and comes back** where it was, on its page. It stays whole in any app window; where it is narrow its list of pages folds into one button and names go above their controls.
8. **Nearly clear while a number is changed** that changes the view, but for its row. It takes a third of a second of dragging, or of an arrow key held, so a click or a single press never makes it blink.
9. **Its own keys** while it was the last thing clicked: arrows, `Space`, `Backspace`, `Ctrl + F`, `Ctrl + Z`, `Tab` round in it. Chosen under K2 of the plan.
10. **For everyone from the start** (the project lead, 30 December 2026: accessibility is not an afterthought). Everything in it is reached by the keyboard, says its name, value and what it does to a screen reader, is at least 24 points to click, and is never told by colour alone. Words stand out by 4.5 to 1 and marks by 3 to 1, in every accent colour. Tests hold all of it.

## Choices on the way

- **The colours of your own look go back one by one, or when ticked in the question,** never with the page: they are something a person made.
- **Remembered values that depend on the model at hand stay in their menus** (symmetry, a piece's own UV settings, the player's camera, the last export's preset).
- **No Easier to see chip yet, and no New chip.** Most of what the first would show comes in round 4; typing *easier* finds what there is. The second says nothing while every row is new.
- **A copy of the settings file** is kept when everything is put back, `settings.json.before-standard`, as it was last written.

## The space between UV pieces is 16 pixels

The project lead's own decision, 30 December 2026: **Space between pieces** is 16 pixels as standard, not 8, to match what the export paints beyond pieces. It went in with this window, whose UVs page shows it.

- **Who chose keeps theirs;** who never did gets 16. A file from before decision 0363 wrote every value, so its 8 is taken for the standard of its time.
- **Nothing is laid out again by itself.** Opening a project moves no UV, and **Unwrap as seams change** lays pieces flat where they are, without any gap: it does as it did.
- **A small texture with many pieces gets 8.** 16 pixels round a hundred pieces on a 256 texture leave most of it empty. Where each piece would have less room than three times the gap, the standard is 8, as before; the status bar says which it was. A gap a person chose is always what they get.
- **The check for baking still asks for 8** as long as the standard is in use, so projects packed before aren't told off.
- The lightmap's own 4 pixels stay.

## Consequences

- A setting added to a page is in the window, search and the manual without more work.
- `ui::settings::Values`, a struct of 40 borrowed values, is gone.
- Another window can be made movable with `placed_window`: Keys follows in round 7.
- An untouched app looks and behaves as before outside this window, but for one thing: the main button of every window is a little darker with the Olive accent, whose white words were hard to read.
