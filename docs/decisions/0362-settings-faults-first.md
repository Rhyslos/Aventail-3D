# 0362. The settings overhaul, faults first

- **Status:** Accepted
- **Date:** 2026-12-29
- **Changed by:** [0368](0368-nothing-lost.md): the smallest window is counted in real pixels, and the menu bar measures whether everything fits

## Problem

The project lead asked for the editor settings to be overhauled, matching what other 3D programs offer, and for it to be built without waiting on him ([the plan](../plans/settings-overhaul.md)). A study of today's settings found faults that every later round would build on:

- One value the app couldn't read threw away about sixty settings, without a word: most are kept as one block of text, read all or nothing.
- **Restore standard** said it put everything back and left nine settings as they were, asked nothing first, and couldn't be undone.
- `Ctrl + Plus` and `Ctrl + Minus` scaled the whole interface. That came with the drawing library, was written nowhere, and could be set off by accident.
- Smaller ones: locked axes and the player view came back at the next start, a tip was wrong, the Keys window showed the wrong selection keys to those who had chosen others, and four names said something else than they meant.

A person who sees badly had also asked for a larger interface (issue 358).

## Decision

1. **A value that can't be read costs only itself.** When a block doesn't read as a whole, `app::settings_blocks` tries each of its values alone, keeps those that read, looks into those that don't in the same way, and names what is left out in the status bar. It knows nothing of any setting, so it holds for every block and list there is or will be. The file itself isn't changed until a setting is, so going back to a newer version finds its value still there.
2. **Restore standard restores every setting in the window,** after a question in the window's own footer, and **Undo restore** brings them back until the window is closed. Kept, as its tip says: the panel layout, the project's units and the Custom look's colours. A setting that is added to the window and forgotten here doesn't compile.
3. **Interface size is a setting**, the first on the Interface page, and `Ctrl + Plus`, `Ctrl + Minus` and `Ctrl + 0` are its official keys. A size set earlier is taken over once. The window's smallest size stays 960 × 600 of the screen's own points at every interface size. When a larger interface leaves the menu bar under 960 points, the tabs and layouts have a row above it and the menus wrap (they lay over each other before); never at 100%. The slim Coordinates band stays slim through every change of size.
4. **At the start, no axis is locked and the player view is off.** They were a trap: the next day nothing moves sideways, with nothing to say why.
5. **Steady frame rate: While painting** counts the Sculpt page.
6. **Names:** Smoothing → **Smooth outlines**, Radial menu → **Tool menu**, the look Default → **Standard**, and the two Paddings → **Space between pieces** (packing) and **Space painted beyond pieces** (export).
7. **Help → Try the small layout tabs** is gone, as 0265 said it would be; the choice stays in Settings.

## Choices made without the project lead

- **The keys stay on** ([0028](0028-ask-about-controls.md)): they worked already, browsers use the same, and nothing else has them. The other way was to switch them off and keep only the setting.
- **Steps of ten, from 75% to 200%** with keys and buttons; 50% to 300% typed.
- **The keys work while a question is asked** or a name is typed (someone who can't read the question needs them then), but not while a mouse button is down, where everything would jump under the drag.
- **A German keyboard's `Ctrl + +`** enlarges: its plus sits where others have `]`, and was read as that.
- **No "Keep this?" question** after a change of size: `Ctrl + 0` always goes back. The plan has one for round 4.

## Consequences

- Nothing changes for someone who never touched a setting, but for the faults above.
- Later rounds can add and take away choices freely: an older or newer version loses one value, not all.
- With two windows open, a list one of them can't read whole is still written over by the other's, as before (round 2 is about that).
- At 200% on the smallest window there is little room: every menu and the whole Settings window can be used, but the row of tools at the top is cut at its right end, and the buttons in the view crowd together. Round 4 checks every page and panel at every size.
