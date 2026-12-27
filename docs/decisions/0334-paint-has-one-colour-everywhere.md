# 0334. Paint has one colour everywhere

- **Status:** Accepted
- **Date:** 2026-12-26

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) found the same paint in different colours (R2, R3, B19 to B21, B26):

- **Soft paint over the bare material** was mixed in light in the views, and in the colours' own numbers by the layers, the colour picker and the export. Dark paint at half strength over the standard grey showed as 139, was picked as 113 and was exported as 113.
- **Edges and seams.** The texture handed to the graphics card was the paint alone, black and see-through where nothing is painted. The card's smoothing and its smaller copies mixed that black, or the material's colour, into every edge of paint and along every UV seam: up to 117 of 255 levels off, on 28% of a cube's pixels seen from 15 m. The export spreads the edges of UV pieces outwards, so a game showed none of it, and the painter mended seams that weren't there.
- **The UV Editor** showed the paint over its own dark grey.

## Options

1. **Mix in the shader as the layers do**, with the paint multiplied by its coverage before it is smoothed. One texture for materials of one name in several colours, and a material's colour can be dragged for nothing. But the card would then smooth between texels in the colours' numbers, where engines smooth in light, so paint seen close up would still differ from the game; and the edges of UV pieces need spreading either way.
2. **Finish the picture before the card gets it** (chosen): lay the paint over the material's colour, spread the edges of the pieces, and hand over an opaque picture, exactly the one the export writes. The card then does with it what a game engine does with the exported file. A material's colour is part of the picture, so changing it lays the texture again.

## Decision

- **The layers' own sum everywhere** (`paint::laid::Base`, sRGB): in every view and preview, the UV Editor, colour picking, *From the texture* for vertex colours, and the export. Nobody's exported colours change.
- **`paint::Laid`** keeps the finished picture tile by tile: the mix (with a guide over it, if one is shown) over the material's colour, with two rings of texels round each UV piece taking its colours, worked out as the export's padding is. The realism channels too: roughness, metal and height over their standard values, and the glow as the light it gives.
- **What the pieces cover** (`paint::Coverage`, one bit a texel) is worked out from the UVs of the shapes shown, once, and away from the interface thread for heavy ones. It is the export's own rule, now in one place.
- **Its alpha says what counts**, not what is see-through: a smaller copy's pixel is the average of the covered texels it stands for, and one that covers nothing takes the colours beside it. So nothing round a piece shows from any distance, even where the export's padding would have run out. For an alpha card in the Material mode, the alpha is how solid it is, and the same rule keeps its edges clean.
- **A stroke lays only the tiles it touched**, and those beside them whose edges take their colours. A change of a whole big texture (its material's colour dragged, its UVs changed) shows a small copy at once and the exact picture soon after, as a layer's opacity does ([0330](0330-long-work-in-the-background.md)).
- **Materials of one name in different colours** each get a picture of their own in the views. The export writes one texture, over the first one's colour, as it always did.
- **The UV Editor shows the texture as it is exported**, opaque, over the material's own colour.
- **The texture goes on past its edges** when edges are spread, in the views and in the export: a piece that ends at one side of the texture is smoothed with the other side by every engine.

## Consequences

- **Soft paint over the bare material looks a little darker (or lighter, for light paint) in the views than it did.** It is what the export always wrote. Paint over a fill or another opaque layer, and paint at full strength, looks the same as before.
- What the views show is the exported texture texel by texel; a test compares them, with soft paint, clipped layers, realism channels and repeating UVs.
- The finished pictures take memory of their own: up to 64 MB for a colour map of 4096 pixels painted all over; parts with nothing painted take none.
- In a game a line can still show faintly along a seam from very far away (a one-metre cube seen from 15 m at 1024 pixels), where the export's padding of 8 pixels runs out. The views don't show that; more padding in the Export window cures it. (Since [0339](0339-more-padding-in-exports.md) it is 16.)
- The UV Editor's pale outlines get a dark rim over a painted texture: they couldn't be seen on light paint, or on the standard material.
- A guide shown over the paint is part of the finished picture, and never of an export.

## What it costs

A frame while painting takes as long as it did. On the two-core test machine without a graphics card, release builds, both versions by turns, fifteen strokes each; a frame in the middle of a stroke, and the slowest:

| Texture | Layers | Brush | Middle frame: before | now | Slowest frame: before | now |
|---|---|---|---|---|---|---|
| 2048 | 1 | 12 points | 2 to 3 ms | 2 to 3 ms | 3 to 5 ms | 3 to 4 ms |
| 2048 | 1 | 60 points | 2 to 4 ms | 3 to 4 ms | 14 to 26 ms | 13 to 30 ms |
| 2048 | 10 | 12 points | 3 to 5 ms | 3 to 5 ms | 6 to 15 ms | 5 to 14 ms |
| 2048 | 10 | 60 points | 6 to 11 ms | 7 to 11 ms | 13 to 26 ms | 15 to 20 ms |
| 4096 | 1 | 12 points | 5 to 7 ms | 6 to 7 ms | 8 to 12 ms | 9 to 12 ms |
| 4096 | 1 | 60 points | 8 to 14 ms | 9 to 13 ms | 48 to 86 ms | 49 to 112 ms |
| 4096 | 10 | 12 points | 10 to 14 ms | 10 to 15 ms | 16 to 30 ms | 16 to 36 ms |
| 4096 | 10 | 60 points | 22 to 45 ms | 23 to 40 ms | 50 to 77 ms | 53 to 78 ms |

The heavy painting check (4096 pixels, 20 layers) comes out the same as before too, three runs each by turns: undo 76 to 81 ms (73 to 76 before), a brush as big as the cube at worst 142 to 152 ms (140 to 178 before), against a limit of 150 that the review already found missed now and then (round 3 of the overhaul takes it).

Laying a tile takes 6 µs, or 15 where a UV piece's edge runs through it; one painted all over with nothing see-through is the mix's own and takes neither time nor memory. Handing a whole picture with its smaller copies to the card went from 33 to 39 ms to 24 to 29 ms at 2048, and from about 142 to about 104 ms at 4096; a single tile takes as long as before.
