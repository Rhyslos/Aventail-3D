# 0320. The settings file is written safely, and two windows share it

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0024](0024-saving-projects.md), [0266](0266-scene-tabs.md), [0292](0292-library-browser.md)

## Problem

The December 2026 review (S-e): the person's brushes, own boxes, library graphs, unwrap recipes and settings live in one place only, the file eframe keeps for the app (`app.ron`). eframe empties that file and then writes it. A crash, a power cut or a full disk in between leaves it empty or cut short; the next start reads that as "no settings", and writes the standard ones over it 30 seconds later. With two windows open, the last to close wrote its own copy over everything the other had saved.

## Options

1. **A file of the app's own, written as projects are (chosen).** eframe can't be told to write differently, but it hands the app the moment to save.
2. **Keep `app.ron` and copy it aside before each save.** Smaller, but the file is still written in place, and the app can't know when eframe has finished.
3. **A file for each kind of thing** (brushes, boxes, graphs), as scripts and alphas already have. Better for sharing them one day, but a larger change than the fault needs. It can still come later.

## Decision

- **`settings.json`** in the app's data folder (`app::settings_file`) holds every setting under the key it had, each value still as eframe's own text, so nothing changes in what is stored. A first start with no such file reads the settings from `app.ron`, once; `app.ron` then only keeps the window's size and place.
- **Written whole or not at all:** through `fileio::project::safe_write` (a new file, flushed, read back, swapped in), on another thread, when something changed, every 30 seconds and on closing. The one before is kept as `settings.json.bak`, and a damaged file never takes its place.
- **A damaged file is set aside** (`settings.json.damaged`), never written over; the kept one is read, and the status bar says so. With no good copy the standard settings are used, and it says where the damaged file is.
- **Two windows:** each remembers what it last had in the file, so it knows its own changes, and puts only those into the file as it finds it, under a lock. Lists of things the person made (brushes, own boxes, library graphs, recipes) and the recent projects take in what either added, and lose only what one of them took out. Any other setting goes to the last window that changed it; for those a person sets on purpose (scripts, backup copies, undo memory, units, the tool menu, the accent colour) the status bar says so. Panel layouts, view switches, used colours and the last export's settings change all the time, and go to the last window without a word.
- A window doesn't take in the other's additions while it runs; they are there at its next start.

## Consequences

- A full disk or a crash costs at most the last changes, and never the library.
- An older version of the app, run after this one, sees the settings as they were before the change.
- A brush changed in both windows at once comes back twice, once as each left it: better one too many than one lost.
