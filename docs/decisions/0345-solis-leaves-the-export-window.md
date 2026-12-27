# 0345. Solis leaves the Export window

- **Status:** Accepted
- **Date:** 2026-12-27
- **Replaces part of:** [0122](0122-solis-preset-and-remembered-export-settings.md) (the Solis preset and finding Solis projects; the last export remembered stays)

## Problem

Solis, the project lead's game engine, is discontinued. He has made a new engine, Cascade, from scratch on what Solis taught him, and asked to take Solis out of this app. Cascade can't bring in 3D models yet: work on its 3D side has just begun.

## Options

1. **Take Solis out now, and build Cascade's export when its importer is there (his choice).** It can then be made for what Cascade really reads.
2. Rename Solis to Cascade in the list. Rejected: it would promise something Cascade can't do yet, and guess at its needs.
3. Leave Solis in until Cascade is ready. Rejected: a choice for an engine that is going away.

## Decision

- `ExportPreset::Solis`, `Engine::Solis` and the check for `project.solis` go, with their words, and `Preset.Solis` in scripts.
- **Settings remembered for Solis still open**, as custom settings with the same file (glTF, metres, Y up, triangles) and everything else as it was chosen. Without this, that one word would have put every remembered export setting back to standard. A test reads what build 205 wrote.
- A folder in a Solis project is a folder of no engine the app knows: Made for's engine is used there, as decision 0122 has it.
- Older decisions, the changelog and the history keep the name: they tell what was done then.

## Consequences

- Until Cascade has a preset, the way to get a model to it is Custom settings or Godot's: a plain glTF. Godot's adds its collision endings to the names of kit pieces.
- A script that uses `Preset.Solis` is refused when it is checked, with the presets there are.
- When Cascade imports models: a preset, finding its projects by their own file, and tests with a real Cascade project.
