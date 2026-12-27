# 0339. More padding round UV pieces in exported textures

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

A game shows far-away objects from smaller copies of their textures, each half the size of the last. A pixel of such a copy stands for many of the texture's, so along a seam it mixes in what lies outside the UV piece. The export spreads each piece's colours outward to cover that (its padding), 8 pixels as standard. From far away that ran out: a one-metre cube with a 1024 texture, 15 m away, showed the material's colour along its seams ([decision 0334](0334-paint-has-one-colour-everywhere.md) noted it).

## Options

1. **16 pixels** (chosen; the project lead said yes on 27 December 2026).
2. **32 or more:** closes them from further still, but there is seldom that much room between pieces.
3. **Fill all that is empty:** the same, and it makes PNG files bigger.

## Decision

**The standard padding is 16 pixels** (`STANDARD_PADDING` in `fileio::export::textures`). Only the standard: any padding in kept settings stays as it is.

It never runs into another piece. Only texels no piece covers are filled, one ring at a time from every piece at once, so where two are closer than twice the padding, their colours meet midway.

The rings are now found by looking beside the last one instead of over the whole texture each time. The pixels are the same, and it is much quicker.

## Consequences

- How far the cube's seams are off its paint at worst, in levels of 255, at 15 m on a screen 1080 pixels high:

  | The side is turned away | 8 pixels | 16 pixels |
  |---|---|---|
  | not at all | 2 | 0 |
  | 45 degrees | 4 | 0 |
  | 60 degrees | 33 | 3 |
  | 70 degrees | 71 | 8 |
  | 80 degrees | 110 | 77 |

- **Sides seen almost edge-on** can still show a line from there. Games usually read those from finer copies (anisotropic filtering), which this measurement leaves out.
- **Exporting is quicker** in spite of it. The whole export of a painted cube on the two-core test machine, before with 8 pixels and now with 16: 0.8 and 0.4 s at 1024, 3.0 and 1.1 s at 2048, 12.4 and 4.0 s at 4096 (built for tests; the app itself is quicker in both).
- **Pack still leaves 8 pixels between pieces** as standard, so between two packed neighbours each gets 4 pixels, however much padding is asked for. The 16 count where there is more room. For all of them everywhere, Pack's own Padding would have to be 32, at the cost of smaller pieces.
- **The app keeps its export settings, the 8 among them,** and can't tell an 8 someone chose from the old standard. Whoever has used the app before stays at 8 until they change Padding in the Export window.
