# 0319. Painted tiles are packed one by one, and any amount of paint can be saved

- **Status:** Accepted
- **Date:** 2026-12-25
- **Changes:** [0045](0045-limits-for-files.md) (what the 512 MB limit counts), [0177](0177-texture-painter-plan.md) (how painted tiles are stored)

## Problem

The December 2026 review (S-a): a project file's body may unpack to at most 512 MB, so that a tiny hostile file can't fill the computer's memory ([0045](0045-limits-for-files.md)). Painted tiles lay in that body unpacked, and a layer painted full at 4096 pixels is 64 MB of them for each map it has. Eight such layers, or two with colour, roughness, metal and height, passed the limit. The project then couldn't be saved, and since every save is checked by reading it back, neither could its backup copies nor the emergency copy. The person learned it when saving, with hours of painting in the window and nowhere to put it.

Saving also held the paint about four times over: copied into the file model, encoded, unpacked again to check it, and made into images again.

## Options

1. **Raise the limit.** One line, but a small hostile file could then claim as much more, and saving would still hold the paint four times.
2. **Pack each layer on its own.** Fewer, larger pieces that pack a little better, but a layer must be unpacked whole to be checked, and a change to one tile changes it all.
3. **Pack each tile on its own, in a part of the file after the scene (chosen).** Tiles are already what images are made of and what is shared between layers and undo steps. Each is small and always unpacks to the same 16 KB, so its size is known before it is unpacked.

## Decision

- **File format 115** (`fileio::project::v115`): after the scene comes a part with every painted tile, each packed with zstd on its own (or as it is, where packing doesn't help). The scene names tiles by their number there. The scene itself is stored as before, and still may unpack to 512 MB, now without the paint in it.
- **A tile just like an earlier one is stored once,** and shared in memory when the project is opened again. Flat areas and repeating materials take almost nothing.
- **How much paint a file may unpack to grows with the file:** 512 MB, and 128 times what its tiles take in the file, checked before any tile is unpacked. Real paint packs to between a half and a fiftieth, so it is never near; a one-megabyte hostile file is held to 640 MB, about what it could claim before.
- **Anything that can be painted can be saved.** Paint that packs even better than that (very many plain tiles, all different) gets room in the file, as zeros, until the rule allows it. So there is no size to warn about while painting: what fits in the computer's memory can be saved.
- **Saving holds the paint once.** The document's own tiles are packed, a few at a time, and the check unpacks each tile only to compare it with the one it was made from, which is a stricter check than before. It works on several cores, leaving one to the window. The copy kept of the previous save, and the check of what was written, read a piece at a time.
- **Opening** reads the header first, so a file that isn't a project, or whose header makes no sense for its size, is refused before it is read into memory.
- Files of every older format open as before. Older versions of the app say a file of format 115 needs a newer version.

## Measured

Layers painted full at 4096 pixels (64 MB of paint each), on the two-core test machine, where the packing has one core to itself; release build. "Painted" is soft changes of colour with a little grain; "noise" is every pixel for itself, the worst there is. "Before" is format 114.

MEASURED

## Consequences

- Backup copies and emergency copies hold any amount of paint too. The emergency copy still has ten seconds to be written.
- A painted project's file is a little larger or smaller than before, depending on the paint: tiles pack without knowing each other, except where they are the same.
- What else can be large in a project is still counted in the scene's 512 MB: shapes, recorded edits and strokes, and the packed pictures in material graphs. The heavy-mesh check's 3-million-polygon project is at 90 MB.
