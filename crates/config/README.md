# config

**Layer 1 · Core**

What a setting is, and what a person chose ([decision 0363](../../docs/decisions/0363-each-setting-on-its-own.md)).

## Purpose

- **`Setting<T>`** describes one: its id in the settings file, its name, its standard value and a number's range. `read` turns its text into a checked value.
- **`Settings`** holds what the person chose, as text by id, and only what differs from the standard. `get` gives the value in use, `set` chooses one (the standard takes the entry out), `take` copies one from an earlier state. A value that can't be read gives the standard and stays as it is.

The settings themselves are described in `ui::settings::pages`, where the types of their values are. The file on disk is `app::settings_file`'s.

## Must never

- Touch the disk, the GPU or UI
- Fail to start the app: a broken or missing value gives the standard

## Depends on

None (no other app crates). `serde` and `ron` write and read the values.

## Tests

`settings_tests.rs`: only what differs is kept, a new standard reaches those who never chose, values survive being written, ranges, and unreadable values.
