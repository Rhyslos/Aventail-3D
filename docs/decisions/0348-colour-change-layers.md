# 0348. Colour change layers

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M2) found no way to change a colour everywhere once it is painted. "All the wood a little warmer", on the last day, meant painting over every stroke. A fill's colour could be changed; paint could only be tinted with another layer, and nothing changed contrast.

The project lead said yes to it on 26 December 2026.

## Decision

**A kind of layer that has no paint and changes the colours of what lies under it**, called **Colour change**: it says what the layer does, in the words one would use to look for it. ("Adjustment" is a paint program's word that says nothing about colour, "Filter" sounds like blur.)

- **What it works on:** every layer under it in its list: the material's, or its group's. **Clipped, only the layer below it.** Its mask, painted or smart, says where and its opacity how much. The panel says which of these it is, in a line.
- **What it does,** in this order: up to four colours each become another, with one slider for how near a colour has to be to go along; dark to light becomes a run of colours (a gradient map); then the sliders Hue, Saturation, Lightness, Contrast, Warmth, Dark parts and Light parts. Six ready looks set the sliders, to go on from.
- **With everything in the middle nothing changes,** not by one level.
- **Colour only.** Roughness, metal, glow and height stay as painted, and the panel says so when the material uses them. A warmer table shouldn't turn shinier.
- **How much is painted never changes,** so soft edges stay as soft, and the bare material, where nothing is painted, keeps its own colour.

### Which colours it works in

Three ways of taking a colour apart were tried on the same painted picture of wood, metal, gold, skin and red and blue cloth:

| | Lighter, darker, more contrast | Another hue |
|---|---|---|
| **Hue, saturation, lightness (HSL)**, as most sliders have it | Skin and metal go flat white, folds flat black; red cloth comes out half pink, half grey | Blue is much darker than yellow at the "same" lightness, so the shading changes with the hue |
| **The blend modes' lightness** (W3C) | Hues stay; lights still go flat white and darks flat black | Shading stays, some shades get stronger |
| **OKLab** (chosen): made to match how light, how strong and of what hue a colour *looks* | See below | Shading stays as it was painted |

OKLab alone doesn't stop colours from going flat; the curves do:

- **Light and dark move along curves that hold on to black and white.** Two shades that differ never come out the same, at the ends of a slider either.
- **A colour gets as strong as a screen can show, never past it:** the nearer it is, the slower it goes, instead of all stopping at the same place.
- **Darker, a colour fades as a thing in the shade does; lighter, it gives way to white.**
- **Warmth** bends red up and blue down, then gives the colour back the lightness it had.

### One colour into another

What is near is told by hue and strength, with the light left out as far as it can be: the lit and the shaded side of a red cloth are one red. Everything near goes the way the picked colour goes, turned and strengthened alike and as much lighter or darker, so the folds stay folds. At the edge of *near* it fades out.

Picking a colour for this takes the one **under** the layer, not the one it makes of it.

### Clipped to a layer

What is changed is the share of each pixel that the layer, and those clipped to it below the change, give. So the soft edge of a changed layer has no rim of the colours round it, and a change that changes nothing leaves the picture exactly as it was.

A layer laid on with a **blend mode** has its **own** colours changed, before it is laid on: a blue shadow in Multiply turned green gives a green shadow, and the wood it falls on keeps its colour.

### One sum, worked out ahead

What a texel becomes depends on its colour alone. So the sums are done once per setting, for a grid of 33 × 33 × 33 colours, and every texel reads between the nearest of them. That costs the same with one slider moved as with everything in use. The mix (`paint::composite`) is the only place that reads it, in fractions, rounded once at the end ([0338](0338-quick-strokes-big-paintings.md)); the views, the UV Editor, picking and exports all show that mix ([0334](0334-paint-has-one-colour-everywhere.md)).

### Painting under one

**The brush lays the colour you chose**, and it looks changed on the model. Laying a colour that would *look* like the chosen one can't be done for every colour (nothing under a grey-out layer looks red), and the paint would be wrong the moment the layer is changed or hidden. So the app says it instead: the status bar at the first stroke, and the Paint tab shows the colour chosen beside the colour seen. `P` picks what you see, as always.

### The rest of the painter

- **Merge down** puts it into the layer it is clipped to, or into the only layer under it. With more under it, merging would change what you see, so it is greyed and says why.
- **Show only this layer** shows it with what it changes; without that there is nothing to see.
- **Seam blend layers** over one read the changed colours. **Materials that meet**, copies to another material, presets, versions of the unwrap, new texture sizes, vertex colours taken from the texture and scripts' exports need nothing of their own.
- **Files:** format 121. An older app would take the layer for an empty one and lose it on saving. A preset with one is written as preset format 2, others stay 1.

## Left out

- **Sharpen.** The sums above look at one texel at a time; sharpening looks at its neighbours. Every stroke would have to mix a wider ring again, and at the edges of UV pieces it would draw light and dark lines unless it knew the pieces. It belongs in the finished picture (`paint::laid`), which knows them, and not in this layer. Contrast, or a layer on Soft light, does part of the job until then.
- **A curve to draw, and levels.** Lightness, Contrast, Dark parts and Light parts do what they are used for, without a graph to learn.
- **Glow.** Changing its colour along with the paint's would surprise as often as help. It could be a switch if it is missed.

## Consequences

- A Colour change doesn't touch the bare material. The colour of a material with no fill layer is changed in Attributes → Materials.
- Clipped to nothing, or at the bottom of its list, it does nothing, and the panel says so.
- One layer changes four colours at most. More layers can follow each other.

## What it costs

The heavy painting check has it on a finished painting: 4096 pixels, 20 grainy layers, on the slow two-core test machine without a graphics card, release build, two runs. A frame on average, and the slowest:

| What | Without one (the top layer's opacity dragged) | Over all 20 layers | Under 19 of them | Limit |
|---|---|---|---|---|
| Starting to drag a slider (4 frames) | 52 to 74, 144 ms | 49 to 51, 150 ms | 43 to 45, 130 ms | 250 ms |
| Dragging it | 11 to 17 ms | 26 to 28, 38 ms | 25 to 26, 36 ms | 60 ms |
| Letting go, until every pixel is exact | 0.4 s | 0.8 s | 0.8 s | 2 s |
| Its eye, off or on | 45 ms | 115 to 140 ms | 109 to 159 ms | 250 ms |
| Starting a stroke on the lowest layer (60 points) | 192 to 261 ms | 179 to 206 ms | 201 to 218 ms | 500 ms |
| Painting there | 18, 101 ms | 23, 118 ms | 19, 103 ms | 200 ms |

As with a layer's opacity, a smaller copy shows at once and the exact picture as soon as the slider rests ([0330](0330-long-work-in-the-background.md)). The table of colours takes about 5 ms, and a change as long as some seven layers of paint in a tile. The check's older steps hold their limits as before.
