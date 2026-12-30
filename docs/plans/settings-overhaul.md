# The settings overhaul: the working plan

Asked for by the project lead on 27 December 2026: find out what other 3D programs offer in their editor settings, match all of it that applies here, and leave nothing out, "people are very picky about their editor setup". He asked for it to be built without his oversight, so the recommended choice is taken everywhere and listed under [Choices to review](#choices-to-review).

The study found 534 settings in other programs and 64 candidates of the app's own: **123 are there, 375 are to be added** (about 325 settings, as some rows make one better setting), **100 are left out** with a reason. Every one of them, with its standard value and its round, is in [the list](settings-overhaul-list.md).

**Where it is:** rounds 1 to 3 are built (decisions [0362](../decisions/0362-settings-faults-first.md), [0363](../decisions/0363-each-setting-on-its-own.md) and [0364](../decisions/0364-the-settings-window.md)). Rounds 4 to 7 come next, then [the accessibility check](#for-the-accessibility-check-after-round-7) of the whole app, then other work may go between.

## Rules for every round

1. **An untouched app looks and behaves as before.** A new setting's standard is today's behaviour. Only faults change anything by themselves, and the pull request names each.
2. **Each setting has one name, one place, a sentence that says what it does, and its standard value.** One meaning for each word in the whole app.
3. **From round 2 on a setting is described once,** in `crates/ui/src/settings/pages`, and everything else follows from that: the window, saving, restoring, sharing between tabs, search, the manual's table and the tests.
4. **Everything can be taken back:** one setting, a page, or all.
5. **Never lose what someone set.** A value that can't be read costs only itself. Old files keep opening, and older versions keep what they don't know.
6. **Easy to see and use counts first:** size, contrast, keyboard alone, and small screens (960 × 600, and 200%).
7. **Nothing is sent anywhere,** and settings that could lose work can't be switched off.
8. Each round has its tests, its manual pages, a decision, a "How to test" list, and pictures looked at by whoever builds it.

## The rounds

One pull request each, each useful by itself. Rounds 1 to 16 are the overhaul; 17 to 21 are whole features that a setting elsewhere stands for.

| | Round | What is in it |
|---|---|---|
| [x] | **1. The faults first** | An unreadable value costs only itself. Restore standard restores all, asks, and can be undone. **Interface size** with `Ctrl + Plus`, `Minus`, `0`. No locked axes or player view at the start. Sculpt draws steadily too. The Keys window shows the selection keys in use. Clearer names. The temporary Help entry goes. The manual put right |
| [x] | **2. Each setting on its own** | Settings described once, each saved by itself, only what was changed. Two windows never undo each other's. Today's file moved over. Nothing new to be seen |
| [x] | **3. The window** | Search, what has been changed, going back at every level, Undo, rare settings under More, moving and resizing, keyboard, 17 pages in four groups, command search opens a setting |
| [ ] | **4. Size, help, bars and menus** | Text size, rows, buttons, tips, less movement, status bar, menus, visible focus, "Keep this?". Every page and panel checked from 75 to 200%. **Its first half is built:** bars and panels that fit at every size ([0370](../decisions/0370-bars-that-fit.md)); text size and the rest come next |
| [ ] | **5. Moving the view, clicks and drags** | Your own mouse buttons, speeds, the wheel, how near counts, coming round at the edge |
| [ ] | **6. One table of commands and keys** | Every key read from one table, and every text takes its keys from it. Nothing new to be seen |
| [ ] | **7. Keys of your own** | Giving, finding, clashes, ready sets, files, hold to use |
| [ ] | **8. Start, files, backups and questions** | What opens at the start, new projects' values, folders, backups' place, questions, inches |
| [ ] | **9. Colours and sizes of things** | Greys, accent, selection, points and lines, axes; sets that are easy to tell apart, also for the colour-blind |
| [ ] | **10. The viewport** | Field of view, opening view, a grid of one's own, gizmo, what is written in the view |
| [ ] | **11. Modelling, selecting, snapping** | Tools remember, typed numbers while dragging, clicking for what lies behind |
| [ ] | **12. UVs, painting, sculpting, materials, scripts** | Each page's own: brushes, pen feel, colour picker, canvas, script editor |
| [ ] | **13. Export, import and pictures** | Each Made for remembers, presets, pictures that follow their file |
| [ ] | **14. Settings you can carry** | Several setups, saving to and loading from a file, a Welcome |
| [ ] | **15. Speed and memory** | Graphics card, sharpness, cores, undo's steps, a safe start |
| [ ] | **16. Buttons and menus of your own** | Palettes, quad menu, favourites |
| [ ] | 17. New things to see on a model | Which way it faces, numbers, clay pictures, a picture behind |
| [ ] | 18. New ways to move, and other devices | Flying, fingers, touchpad, 3D mouse |
| [ ] | 19. A light interface | Light, and as Windows has it |
| [ ] | 20. Panels in windows of their own | On a second screen |
| [ ] | 21. What you do, as a script | Recorded, kept, and put on a button |

**Order:** 1 to 7 first: what picky people meet every day. 8 to 12 go in any order after 3. 14 wants 7 and 9 before it, 16 wants 7.

### What the first round found

- All ten faults of 27 December were still there on 29 December; none had been mended by the painter's rounds.
- One more was found and mended: the window's smallest size grew with the interface's, to 1920 × 1200 at 200%, more than many screens have.
- For round 2: with two windows open, a list or block one of them can't read whole is still written over by the other's.
- Two more came up while trying 200% on a small window, and are mended: the tabs lay over the last menus, and the Coordinates band grew tall and stayed so after going back to 100%.
- Under some 750 points of width the row of tools was cut at its right end, and at 200% on the smallest window the dice and the buttons in the view lay over each other: mended in round 4's first half.

### What the second round built, for the next

- **To add a setting:** the steps are at the top of `ui/src/settings/pages.rs`. **Interface size** is the first of the new kind, kept in the settings alone (`own!`); the other 50 of the window have a place in an older struct as well (`at!`, `flipped!`).
- **Simpler than the list's part 4**, whose reasons are in [decision 0363](../decisions/0363-each-setting-on-its-own.md): real types in place of words, and one struct in place of a list of changes.
- **Round 3 adds to a description** what the new window shows: the sentence, the section, words to search by, whether it is under More. The texts are in `ui/src/settings.rs` today. It also gives a description to what is only `remembered!` and is to be in the window.
- **Round 3 can draw a row from the settings alone:** `Workbench::kept_settings` gives them all, and `change_setting` puts one everywhere. The struct of borrowed values the window has now (`settings::Values`) can then go.
- Restore standard keeps one's own look's colours because they are `remembered!`; described, they would be restored too.

### What the third round built, for the next

- **To add a setting:** the steps at the top of `ui/src/settings/pages.rs`. Its row, search, the command search, going back, its line in the manual (`UPDATE_SETTINGS=1`) and the tests come by themselves. A new type that is one of several needs a line in `settings/choices.rs`.
- **Pages without anything yet** aren't shown: Modelling, Sculpting (round 11, 12) and Materials (12). Add their file to `pages::GROUPS`.
- **Left out, and why:** the chips *Easier to see and use* (round 4 brings most of what it would show) and *New* (every row is new now; `since` can be added to a description when there is a second build to tell apart) · *Its setting…* on a right-click on buttons elsewhere (it wants round 6's table of commands, which says what each button is) · *Keep this?* (4) and *After a restart* (15), as planned · small pictures beside choices (9) · opening the manual at a setting's own page (the row's right-click has Copy its name).
- **Not shown on purpose:** what goes with the model at hand: symmetry, a piece's own UV settings, packing into a part of the square, the lightmap's size, the player's camera, the last export's Made for and what that sets.
- **`placed_window`** moves and pulls a window. Round 7's Keys window can use it as it is.
- For round 4: a control's own size is in one place, `rows::TARGET`, and a row's height in `window/row.rs`.
- For round 10: `InHand` in `settings/window.rs` makes the window nearly clear for numbers and colours on the pages Interface, Viewport and Colours and sizes.

### For the accessibility check, after round 7

The project lead, 30 December 2026: accessibility is "super important" and not an afterthought; the whole app is checked after round 7. Round 3 made its own window so (what is tested is in decision 0364), and found this in the rest while doing it:

- **The choice taken in a row of choices** (`dialog::segmented`, in Export and other windows) is told by a grey only 1.6 to 1 against the others'. In Settings it is outlined; the others should be too.
- **An empty box to tick** has an outline of 1.1 to 1 against a window's grey (`FIELD_BORDER`). `theme::OUTLINE` is there for it, used in Settings only.
- **White on the accent's own colour** is under 4.5 to 1 with Olive (4.3). A window's main button is mended (`theme::behind_white`); the palettes' and layouts' buttons aren't.
- **The accent's own colour as a mark** (a slider's filled part, a ticked box) is under 3 to 1 against a window's grey with five of the seven accents. Settings uses the accent's light colour.
- **`Tab` leaves every other window** for the app behind it, and their choices are each a stop. `settings::window` shows a way to keep it in.
- **Moving and pulling the Settings window needs the mouse.** It fits every app window by itself, so nothing is out of reach without.
- **Marks in the 3D view and the UV Editor** told by colour alone (seams, hard edges, stretch, which polygons face away) haven't been looked at.
- **A real screen reader hasn't been tried** on any of it: only what the app hands to one is tested. It wants a try on Windows, with Narrator.

### What the first half of the fourth round built, for the second

- **Everything goes by points** ([decision 0370](../decisions/0370-bars-that-fit.md)), and bars measure their words as they are drawn. Text size as a setting of its own changes the fonts in `theme.rs`, and the bars follow. What counts in fixed sizes is `overflow`'s and the palettes' button size, `coordinates`' field widths and `layout::Fold::for_window`.
- **Fold by text too:** at Text size 200% and Interface size 100% the panels need the room they need today at 200%. `Fold::for_window` takes one size; divide it by the text's share.
- **The test is there:** `every_layout_fits_at_every_interface_size` in `access_tests/fits.rs` goes through a list of sizes. Give it the text sizes as well.
- **Text under 12 points** is left for the second half: the drawn keyboard's long key names (9.9 at 100%), the shelf's card names (10.5), the dice (8.5), help texts (11).

### What each later round must be tested with

- **3:** a walk through the window by keyboard alone; low and small windows; every tip read through.
- **4:** every interface size with every text size, on every page and window: nothing cut, nothing over another.
- **5:** every button, key and tool against each other for clashes; two screens of different scales.
- **6 and 7:** every key in every mode does what it did; random sets of keys never clash unsaid.
- **8:** a crash with backups in each place; a full or missing disk; saves never less safe than now.
- **9 and 10:** every reference picture unchanged at standard; text at least 4.5 to 1 against what is behind it.
- **12:** strokes in old projects unchanged; quick strokes no slower.
- **14:** files from newer, older, foreign and damaged versions; nothing private in a saved file.

## Choices to review

Taken as recommended; each can be changed later at little cost.

### Keys and mouse actions ([decision 0028](../decisions/0028-ask-about-controls.md))

| # | What | Taken | Other ways |
|---|---|---|---|
| K1 | `Ctrl + Plus`, `Ctrl + Minus`, `Ctrl + 0` | They become the **official keys of Interface size**, in steps of 10%, with a word in the status bar and `Ctrl + 0` back to 100%. They work already, hidden, and browsers use the same. No clash (0133 left them free) | Switch them off; the size is then only in Settings |
| K2 | Inside the Settings window only: arrows (with `Shift`, ten steps), `Space`, `Backspace` for back to standard, `Ctrl + F` for the field, `Ctrl + Z` for its own undo | Built in round 3: the window has the keyboard while it was the last thing clicked | Only `Tab` and the mouse |
| K3 | Right-click on a row, a button or a menu entry: Back to standard, Give it a key…, Add to favourites, Its setting… | Taken: a right-click on buttons does nothing today, and scripts' buttons have it already | Only from the Settings and Keys pages |
| K4 | `Shift` held while the start picture shows: standard settings this once | Taken | Only `--safe` |

Off as standard, so nothing changes until someone switches it on: the wheel with `Shift` and `Alt` · `Ctrl` + wheel over a number · dragging an unselected shape moves it · middle button drags from anywhere · selecting with the right button · clicking again for what lies behind · typing a number while dragging · hold to use · flying · shaking a box · fingers and 3D mouse · mouse's side buttons · a file dropped on the window (off until his word, though every program takes it).

Commands that come **without a key**: Save as the next number, Turn the view by a step, Hide the gizmo while held, Level again.

**Left out, his to say:** two keys one after another (`G`, then `X`). Space with a few letters is as fast, and waiting for a second key makes every single key slower.

### The rest

1. **Names:** Smoothing → **Smooth outlines**; Radial menu → **Tool menu**; the look Default → **Standard**; the two Paddings → **Space between pieces** and **Space painted beyond pieces**.
2. **Paint and Sculpt keep the quiet grey-blue accent** as standard, now with a switch (+30).
3. **Locked axes and the player view no longer come back at the next start.** It is the one thing that changes for people who touch nothing: it was a trap (audit 2.6).
4. **Help → Try the small layout tabs goes**; the choice stays in Settings.
5. **Only what you changed is kept in the file**, so a better standard reaches everybody who never chose. The other way: everybody keeps today's values for ever.
6. **Seventeen pages in four groups**, not fewer, longer ones; rare settings under More.
7. **Axis colours stay his own** (Y blue, Z green); newcomers can take the usual ones, offered in the Welcome, unticked.
8. **Interface size on the slider goes to 200%**, 300% typed.
9. **Colours one by one are there, but under More**, below three base colours that make the rest.
10. **A light interface comes late** (round 19), after the greys: pictures, canvas and marks all think dark. If he wants it sooner it can go straight after round 9.
11. **Unsaved work, recovery, a file changed by something else and what scripts may do can't be switched off** as questions.
12. **Nothing is ever sent**: no crash reports, no numbers; the page says so.
13. **Ready sets of keys are named by their keys**, never by a program, and the Welcome asks how the hands move.
14. **Bakes, glTF and tangents keep one way** (MikkTSpace, alpha cut at a half): other choices could only make a model look wrong in the game.
15. **Settings for everyone on a computer, or locked by a company, aren't made.**
16. **Undo keeps to memory** as its rule; a number of steps is an extra limit under it.
17. **The order:** faults, store, window first; then what hands feel (size, moving, keys); the five features at the end one by one, with other work between them if he likes.
18. **Pictures that follow their file** keep a copy in the project all the same, so a project never opens with holes.

19. **The Settings window clears after a third of a second** of dragging or of a held arrow key, not at once: a click would make it blink.
20. **The Paint tab's Shown** (how strongly a stencil shows) is kept between days now; it went back to 50% before.
21. **16 pixels between UV pieces** as standard is the project lead's own decision (30 December 2026). Taken beside it: 8 on a small texture with many pieces, and the check for baking still asks for 8 ([decision 0364](../decisions/0364-the-settings-window.md)).
22. **Old unwraps are kept at most 10 by themselves,** as before; fewer can be chosen, more can't, as projects hold no more.

### Tools the lists brought up that aren't settings

Not built here; each deserves his yes and a plan of its own: **soft selection** (move points and the ones round them follow, less and less; all four big programs have it) · **reference pictures standing in the views** · **a workplane** laid on any polygon · **a link with another modeller running beside it**.
