# 0329. A save never quietly replaces what something else put in the file

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0041](0041-saves-that-always-reopen.md), [0036](0036-autosave.md), [0266](0266-scene-tabs.md)

## Problem

With one project open in two tabs or two windows, the last save won and the other's work was gone without a word (review finding S8). The same went for a file a sync had replaced.

Looking at saves turned up a second gap. A backup copy made while a save is still running holds work the save doesn't, but the save finishes later, so its file is newer. After a crash the app took the copy for old and threw it away.

## Options

1. **Lock the file while it is open.** Locks don't travel through synced folders, and a crash can leave one behind.
2. **Look at the file before saving, and ask when it isn't as this window left it (chosen).**

## Decision

- Each project remembers its file as it last read or wrote it: its true path, time and size. When the file is no longer so, Save asks: **Save as…** (Enter), **Cancel** (Esc) or **Save over it**, which has no key. It is looked at once more just before the new file is swapped in.
- A file open in a tab is found again however its path is written, so Open brings that tab forward. Save As onto a project open in another tab is refused.
- When a save begins, the backup session notes its newest copy. Copies made after that are offered back even if the project's file is newer.

## Consequences

- Two windows can still have one project open. The second to save is asked.
- A change that keeps both the size and the time isn't seen.
- Restored work doesn't know how its file was when it was made, so its first save doesn't ask.
- Something else writing in the instant between the last look and the swap would still be replaced; what was there is kept as the `.bak`.
