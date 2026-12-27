# 0338. Quick strokes, big paintings

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) found what still slowed or filled the painter (R8, R9, R11, R12, R14, R16, R17), and the heavy painting check missed one limit now and then: a brush as big as the cube took 142 to 152 ms in its slowest frame, against 150.

- **Low layers:** what lies under the painted layer was kept mixed, not what lies over it, so the lowest of 20 layers took up to a second in one frame, and undoing there 0.8 s.
- **Dense shapes:** a stroke's first frame worked out the shape's depth on one core, and painting in the UV Editor went over every triangle for every dab.
- **Long projects:** each frame checked and compared every stroke ever kept, several times.
- **Memory:** the mixes kept for every tile ever changed grew without limit and weren't counted: up to 935 MB beside a set of 168.
- **A new texture size** went on after Stop, and painted strokes that a later fill had covered.
- **Deleted objects'** paint was mixed for the views for ever, and nothing said it was there.
- **Many faint layers** came out up to 5 levels off, as each layer was rounded on its own.

## Options for the low layers

1. **Keep the layers above mixed too.** Quick for Normal layers, but the other blend modes look at what is under them, so it can't hold for them, and rounding would make the kept mix differ from a fresh one.
2. **Make laying one layer on another quick** (chosen): it was four divisions and three roundings a texel. Mixing in fractions, with colour multiplied by coverage, takes one multiplication of four numbers at once and rounds once at the end. That is eight to nine times quicker for every layer, wherever the painted one lies, for undo and for a moved opacity as well, and it cures the rounding.

## Decision

- **Tiles are mixed in fractions and rounded once** (`paint::composite`, `blend::lay`), in groups and masks too. Mixing step by step still gives exactly what mixing afresh gives.
- **What lies under the painted layer is kept for the 768 tiles changed last** (48 MB at most for the colour), and counted. A realism channel no layer paints takes neither time nor room.
- **A stroke that changes more than can be mixed in 40 ms** (and no more than half of the texture) shows what is mixed, and the rest in the next frames, instead of a blurred copy of the whole painting.
- **The depth picture** (`stroke::depth`) is worked out row by row, the shape's triangles and the rows both shared out over the processor's cores.
- **A grid over the UVs** (`paint::texture_grid`), made with the one through space, finds what a flat dab touches.
- **Shared strokes are the same without looking inside** (`Eq` for `StrokeRecord`), and a set is checked against the one before it: only new strokes are looked through.
- **A new texture size** asks between strokes whether it was stopped, shows how far it is, paints a stroke's dabs together, and leaves out what a later opaque fill of the whole material covered.
- **Paint nothing uses** isn't mixed or handed to the graphics card. It stays in the project and comes back when the deletion is undone. The Paint layers panel says how much there is, with a button for each that takes it out: one step `Ctrl + Z` takes back. The app never does so by itself.

## Consequences

- **Colours of paintings with several see-through layers change by a level** (of 255) here and there, in the views and in the export alike, towards the exact sum; with many faint layers by up to 5. One layer, and opaque paint, stay as they were.
- The heavy painting check strokes on the lowest layer too, and mixes as the app does (some of it a frame later) instead of all at once.

## What it costs

Release builds on the two-core test machine without a graphics card, before the round and now, by turns. A 4096 texture of 20 layers unless it says otherwise:

| What | Before | Now |
|---|---|---|
| The heavy check's missed limit: slowest frame of the brush as big as the cube (limit 150 ms) | 146 to 155 ms | 10 to 15 ms |
| Starting that stroke (limit 500 ms) | 246 to 284 ms | 264 to 284 ms |
| A layer mixed in one tile | 0.06 ms | 0.007 to 0.009 ms |
| Lowest layer, 20-point brush: slowest frame | 40 to 50 ms | 16 to 20 ms |
| Lowest layer, brush as big as the cube: slowest frame after the start | 405 to 495 ms | 14 to 15 ms |
| Undo of that | 337 to 380 ms | 74 to 97 ms mixed at once; in the app 9 to 12 ms a frame, in parts |
| Another opacity for a layer | 286 to 353 ms | 71 to 113 ms |
| 5000 strokes kept, a frame of painting (2048, one layer) | 12 to 27 ms | 2 ms |
| 200 dabs in the UV Editor on a ball of 200 000 triangles | 165 to 169 ms | 42 to 46 ms |
| The depth picture of that ball | 28 ms | 14 to 25 ms |
| The slowest frame of the first stroke on it | 178 to 232 ms | 144 to 163 ms |
| 200 strokes painted again at 4096 | 6.2 to 6.5 s | 3.7 to 4.8 s |

- **A stroke's first frame is not quicker with a big brush**, as it shows its paint one picture sooner since [decision 0337](0337-strokes-follow-the-hand.md): with a 60-point brush on ten layers of a 4096 texture, 135 to 160 ms instead of 82 to 108. Nearly all of it is laying the dab, and more cores make that quicker.
- **On dense shapes** most of a first stroke is the dabs themselves, too.

