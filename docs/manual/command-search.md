# Command search

> Press Space, type a few letters of what you want, and press Enter: any command, without hunting through the menus.

## When to use it

- You know what you want to do but not where it lives: *bevel*, *export*, *pivot*, *seams*.
- You've forgotten a command's key: the search shows it beside the name, so it also teaches you the keys.
- You want to change a number without reaching for the mouse: *position x*, `Enter`, type it.
- You want a command that has no key at all, such as **Apply mirror** or **Edit pivot**.

For the commands you use all the time, the [tool menu](tool-menu.md) (**E**) and the keys are quicker. The search is for everything else.

## How to use it

1. **Press Space** (not while typing in a field), or click the **magnifying glass** at the right end of the top palette, or choose **Help → Search for a command**. A box opens near the top of the window.
2. **Type part of the name**, such as *ext* for Extrude or *export*. A word from what a command does finds it too: *border* finds Inset. Start typing straight away: what you type after Space always lands in the box. Capitals don't matter, and with several words every word must be there (*pull polygons*).
3. The matches are listed best first: names that start with what you typed, then names with a word starting with it, then the rest. Each shows where it lives (such as *Mesh* or *File*), what it does, and its key if it has one. At most 12 are listed, so type a little more if what you want isn't there.
4. **Press Enter** to run the highlighted one (the first, until you move), or **click** any of them. **↑** and **↓** move the highlight, and so do **Tab** and **Shift + Tab**; the list scrolls along in a small window. **Esc** closes the box without running anything.

What it finds:

- every tool and command of the [tool menu](tool-menu.md), in every mode;
- the modes: *Model mode*, *Points mode* and the rest;
- the ready-made shapes: *Cube*, *Cylinder* and the rest;
- your [scripts' commands](scripts.md#scripts-as-commands), under "Scripts", with what their script says they do;
- **every entry of every menu**, also those deep in one: *Checker* (Display → Surface), *Why does this look wrong?* on the Paint page. The line under the name says where it is;
- **the painter's things:** the paint tools with their keys (*smudge*, *eraser*), the shelf's brushes and your own (*chalk*), mirror painting and smoothing, every kind of paint layer (*gradient*, *edge highlight*), what you can do with the chosen layer (*duplicate*, *black mask*), and each [smart mask](painting-textures.md#smart-masks). Choosing one opens the Paint page;
- **whole lists**, such as *Kit grid* or *Open recent*: Enter opens the list as a small window of its own, so you can pick from it without finding its menu;
- among them New, Open, Save, Import, Export, Check for baking, Settings, Keys, the user manual and the glossary, Undo and Redo, the Select commands, Hide, Isolate and Show everything, the UV Editor, Show hard edges, Show seams, Show normals and Show collision, High contrast, [Edit pivot](pivots.md), [Apply mirror](symmetry.md), [Make levels of detail](levels-of-detail.md) (which also brings the Levels panel to the front) and Group.
- **panels and fields**, to put the keyboard there: *Go to Position X*, *Go to Objects*, and on the Paint page *brush size*. It finds the fields that are in sight, by the names beside them, and the Coordinates fields always;
- **Go to the message at the top**, which takes the keyboard to a [message that stays](interface-tour.md#messages-that-stay), and **Report a problem…**.

A command that can't be used right now (say Bevel with nothing selected) is listed in grey, below the ones that can; hold the mouse over it to see why.

## Settings

None.

## Shortcuts

| Action | Shortcut |
|---|---|
| Open command search | `Space`, the search button on the top palette, or Help → Search for a command |
| Move the highlight | `↑` `↓`, or `Tab` and `Shift + Tab` |
| Run the highlighted command | `Enter` (or click one) |
| Close without running anything | `Esc` |

## Tips and common problems

- **Problem:** Space typed a space instead of opening the search. **Why:** a text field (a name, a number) has the keyboard. **Fix:** click in the viewport first, or press Esc to leave the field.
- **Problem:** Space does nothing while the tool menu or the shape list is open. **Why:** one thing at a time. **Fix:** close it first (Esc).
- **Problem:** a field isn't found. **Why:** only what is in sight is searched, and its panel or section is closed. **Fix:** go to its panel first (*go to attributes*), open the section, and search again.
- **Problem:** "Nothing found". **Why:** no command's name or description has every word you typed. **Fix:** try fewer words, or another word for the same thing (*delete*, *remove*).
- **Tip:** the shortcuts beside the names are the quickest way to learn the keys. The [Keys window](keyboard-shortcuts.md) shows them all on a drawn keyboard.

## Related

- [The tool menu (E)](tool-menu.md)
- [Keyboard shortcuts](keyboard-shortcuts.md)
- [Interface tour](interface-tour.md)
