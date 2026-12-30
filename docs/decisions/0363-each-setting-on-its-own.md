# 0363. Each setting on its own

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0320](0320-the-settings-file.md), [0362](0362-settings-faults-first.md)

## Problem

Some 150 values the app keeps between sessions sat in nine blocks of text in the settings file, one of them with sixty settings in it. Three things followed:

- **A better standard value reached nobody.** Every value was written down, chosen or not. The app twice had to rename a saved field to get round it.
- **Two open windows undid each other's settings.** One turned on High contrast, the other changed the grid, and the last to save put the whole block back as it knew it.
- **A new setting had to be written in 10 to 20 places,** four of which failed without a word when forgotten. The [settings overhaul](../plans/settings-overhaul.md) adds some 325.

## Decision

1. **A setting is described once:** an id for the file (never used again for anything else), a name, a standard value and, for a number, its range (`config::Setting`). The descriptions are in `ui::settings::pages`, a file for each page of the window to come.
2. **Only what differs from the standard is kept** (`config::Settings`). A better standard reaches everyone who never chose another value. Someone who chose today's standard on purpose can't be told from someone who never looked; that is accepted.
3. **Each is an entry of its own in `settings.json`** (`"set.interface.size": "120"`), and so is everything the app remembers from elsewhere, such as the UV tools' values and the last export. Two windows that change two things both have their way. A setting put back to standard in one window goes out of the file, unless the other window chose something else meanwhile.
4. **What this version can't read stays in the file** as it is: a choice from a newer version, or a setting it doesn't know. The standard is used until the person chooses. A number out of range is read as the nearest in it.
5. **Today's file is moved over once.** It is first copied whole (`settings.json.form-1`, never written again). The nine blocks stay in the file, no longer read or written, so an older version started afterwards has the settings it knew. `settings_form` in the file says that it was moved.
6. **The tabs hand over the settings whole** when another tab comes into use, rather than field by field from a list.
7. **Restore standard goes by the descriptions:** what is described there is put back.

## Simpler than the plan

[The plan](../plans/settings-overhaul-list.md) (part 4) had more machinery. What was left out, and why:

- **The descriptions are in `ui`, not `config`.** `config` lies below the crates that have the types (`Scheme`, `LookChoice`), so each choice would have been written twice, as a type and as a list of words, with a test to hold them together. In `ui` a setting has its real type. `config` keeps what knows no setting: what describes one, and what was chosen.
- **One struct for all the older ones** (`settings::held::InUse`), and a line for each value that says where in it the value is. Menus and panels go on changing the fields they always did; at the end of a frame the settings take in what changed. The plan had changes handed back as a list.
- **The tab in use holds the settings,** as it holds the brushes and libraries, not the row of tabs.
- **Not in a description yet: its sentence, its section, words to search by, and whether it is under More.** Nothing shows them until the window of round 3, which writes and reads them through.

## Consequences

- Nothing new is seen in the app, and an app with standard settings keeps none.
- Adding a setting is a description, a line in its page's list, and the place that reads it. Tests go over every one: standard, saving, reading, a damaged value, going back.
- What a person changes in an older version after the move isn't seen by the newer one, and the other way round.
- Lists kept for scripts (palette buttons, keys, permissions) are each an entry now, but the same list changed in two windows still goes to the last, which says so.
- If the standard look's colours change one day, a person's own look changes with them in the parts they never touched.
