# 0368. Nothing lost, nothing hidden, and a window that fits the screen

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0365](0365-dangers-first.md), [0367](0367-windows-by-keys.md)
- **Changes:** [0036](0036-autosave.md) (the first backup copy), [0163](0163-saving-and-exporting-in-the-background.md) (how far a file is, and Stop), [0172](0172-update-popup-and-splash-check.md) (when the update window comes up), [0330](0330-long-work-in-the-background.md) (where a file goes is asked at once), [0362](0362-settings-faults-first.md) (the smallest window)

## Problem

The accessibility review of December 2026 asked what the app tells a person who looks away, forgets, reads slowly, or sees a small part of the screen.

- **A save that failed was one grey line in the corner, and the next key wiped it out.** Somebody who presses `Ctrl + S` out of habit went on for an hour, sure that it was saved. The line ended in "(os error 2)".
- **A damaged project gave a reason nobody can use,** and nothing said that the save before it lies right beside it.
- A graph or box taken out of the library was gone at one click. A power cut in a project's first five minutes took everything.
- **At Windows' 200% the smallest window was 1920 x 1200 pixels,** more than a full HD screen has. Smaller, the project's name lay over the last menus.
- That long work had ended was the same grey line. Exports couldn't be stopped, and no file said how far it was.
- The window about a new version came up in the middle of a stroke, and a save window seconds after it was asked for. Both took the keyboard.
- Hints told what was no longer so, or the wrong key. Eleven texts say "please report it", and none said where.

## Decision

1. **A bar that stays** (`workbench/news_bar.rs`), under the menus, looking as the bar about a project's scripts. It is for what must not be missed: a save that failed, a damaged project, backup copies that can't be written. It says what is wrong and what to do, in plain words (`fileio::trouble`); the system's words are behind **Details**. Its buttons do it: **Save as…**, **Try again**, **Open the save before**, **Save the project**.
2. **It goes when the thing is over, or when the person closes it.** One message shows at a time, the gravest first, and says how many wait. What another tab has to say shows in the tab in use, with **Go to its tab**. Everything else stays in the status bar.
3. **It is told to screen readers at once.** If it answers a key, `Tab` goes to its buttons until `Esc` or a click elsewhere; the tools' keys go on working. The command search has **Go to the message at the top**, whenever it came.
4. **Files that belong together are written together** (`fileio::writing`): none takes its place before all are written whole. So a stopped export or a full disk leaves what was there, and a save that fails leaves the save before the last, too.
5. **The app says how far** a file is that it reads or writes, and imports and exports have **Stop**. A save has none.
6. **Where a file goes is asked at once,** whatever is still being worked out. Only the writing waits.
7. **The end of work longer than ten seconds** stands in the status bar until the window has been in front for three seconds. If it isn't, the taskbar button is lit, once.
8. **The first backup copy** is made a minute after a project's first change.
9. **Graphs and boxes of the library** come back with **Bring back**, as brushes do.
10. **The smallest window is 960 x 600 real pixels at any scale,** and never more than the screen has room for. The menu bar measures whether the tabs and layouts fit beside the menus, and gives them a row of their own when they don't.
11. **The window about a new version** waits until nothing was touched for a minute, and never comes up during typing, a drag, long work or beside another window. Whether it should be a window at all is question 12 of the review, and waits for the project lead's answer.
12. **Help → Report a problem…** shows what is worth telling in a field that can be changed, copies it and opens the page. Nothing is sent by itself.
13. **Counted words have a form for one:** `{box|boxes}` in a text goes by the number before it. Tests hold this, and that a key named after a command is that command's.

## Options for the bar

1. **A question in the middle,** as the review first proposed for a damaged project. It stops whoever only wants to open something else, and a failed save needs the work in sight.
2. **The status bar, in a stronger colour, until it is over.** It has one line, which the tools need for their answers.
3. **Chosen: the bar.** It takes height only while something is wrong.

## Consequences

- New code tells a failure that costs work with the bar (`NewsBar::say`), and any other with a note marked as a mistake. Files are written with `writing::write_together`. Work on files says how far it is with `mesh::watch`.
- `Tab` after a failed `Ctrl + S` goes to the bar, not back to the Model mode. No other key changes.
- Closed once, the message about backup copies stays away until one could be written. A save that fails is told every time.
- Progress shows as a share of all, by stages whose lengths are guessed; it never goes back.
- The taskbar button doesn't show how far work is: that needs calls to Windows that can't be tried here.
- At the smallest size some bars are still cut off at the side: that is the next round (S4a).
