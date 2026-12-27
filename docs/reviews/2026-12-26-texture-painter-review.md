# Texture painter review, 26 December 2026

At the project lead's request, the texture painter was reviewed after the [whole-app review](2026-12-25-whole-app-review.md) was finished. Three independent reviewers went through it, each with one question: how do the brushes feel (B), what is missing or hidden (M), and is it quick and reliable (R). They proved their findings with throwaway tests and in the running app. The overhaul that follows is planned in [painter-overhaul.md](../plans/painter-overhaul.md).

**In one paragraph:** the painter's heart is sound: layers mix right, saving and undo gave back every pixel, and small brushes are quick. The trouble was in how paint landed on turned surfaces, in colours that weren't the same in the view as in the export, and in a few places where paint could be lost: a layer made while another was painted, a renamed material, a changed texture size. What is most missed is putting layers into groups, changing colours at the end, better brush tips and clean lines.

Times are from a slow two-core machine without a graphics card. **Nobody has tried any of this on Windows, on a real graphics card or with a pen.**

## The findings

"Round" is the pull request of [the overhaul](../plans/painter-overhaul.md) that takes it. Round 5, Unwrap History (versions of the unwrap with its paint), and the stencils of round 9 were asked for by the project lead the same day, beside the findings.

### Brush feel

| # | Finding | How bad | Round |
|---|---|---|---|
| B1 | Paint goes through onto parts hidden behind others, once the camera is a few metres away, and always in flat views. | High | 1 |
| B2 | Near the outline of a round shape paint goes weak and stops polygon by polygon. | High | 1 |
| B3 | Smudge wipes: it lays one flat colour under the whole brush instead of dragging what is there. | High | 3 |
| B5 | Thin strokes break into dashes and hard edges are stair-stepped, as nothing smooths the brush's edge. | High | 3 |
| B9 | Fast strokes are made of straight pieces: only the last mouse place of each picture is used. | High | 3 |
| B10 | Smoothing stops short: letting go leaves the line well before the pointer. | High | 3 |
| B11 | A pen that isn't read through Wintab leaves a full-size blob where a stroke ends in movement. | High | 3 |
| B19 | See-through paint over the material's own colour is one shade in the view and another when picked and in the export (the same as R2). | High | 2 |
| B21 | Paint gets a dark outline, and seams a dark gap, seen from a little way off (part of R3). | High | 2 |
| B22 | Clicking the look row under the view (3D, Lit, Show) also paints a dab on the model behind it. | High | 2 |
| B23 | The cursor is always a circle facing the screen, so it doesn't show what will be painted. | High | 1 |
| B4 | Blend and Blur hardly do anything on 2048 and larger textures, whatever the brush's size. | Medium | 3 |
| B6 | Weak paint never reaches its colour, however often it is laid. | Medium | 3 |
| B7 | Bristle tips start every stroke, and every tap, lying across the screen. | Medium | 1 |
| B8 | Chalk is nearly a soft round brush on 1024 and up, and Dry brush's gaps turn to dust. | Medium | 3 |
| B12 | A quick pen tap can come out at the smallest size, and a mouse paints at a tenth while a pen is in range. | Medium | 3 |
| B13 | Mirror painting with Spatter and Dry brush doesn't mirror. | Medium | 1 |
| B14 | The rim of the brush paints nothing when its middle is off the model. | Medium | 1 |
| B16 | Planar dabs near a bevel or any small polygons come out half as strong and lopsided. | Medium | 1 |
| B17 | Projection paints pictures blocky when enlarged and with moire when shrunk. | Medium | 3 |
| B18 | Blend leaves a woven pattern after a few strokes. | Medium | 3 |
| B20 | A light or dark line shows along UV seams in the view where paint crosses them (part of R3). | Medium | 2 |
| B24 | Paint always shows one picture after the cursor. | Medium | 3 |
| B15 | Pen tilt is read and never used. | Low | 3 |
| B25 | Taking up a brush from the shelf turns the pen's pressure back on, and a kept brush forgets its pressure curve. | Low | 3 |
| B26 | Dark paint can't be seen in the UV Editor, which shows paint over its own dark grey instead of the material's colour. | Low | 2 |

### Missing or hidden

| # | Finding | How bad | Round |
|---|---|---|---|
| M1 | A layer can't be put into a group that is already there, and layers can't be dragged. | High | 4 |
| M2 | No way to change a colour everywhere once it is painted. | Medium | 6 |
| M3 | The brush can't be turned or flattened, can't use a picture as its tip, and can't vary by itself. | Medium | 7 |
| M4 | Straight lines are blind, and there are no clean shapes. | Medium | 8 |
| M5 | A picture can't be placed as a decal you can still move. | Medium | 9 |
| M6 | You can't say "paint only here". | Medium | 10 |
| M7 | Nowhere to keep a reference picture in sight. | Medium | 10 |
| M8 | No lock on a layer's see-through part. | Medium | 4 |
| M9 | A smart mask can't be touched up by hand. | Medium | 10 |
| M10 | A tiling texture can't be painted on the Paint page. | Medium | 10 |
| M14 | Projection's picture is in a closed section, and the message sends you to the wrong place. | Medium | 4 |
| M15 | In the layers' ··· menu, the chosen layer's actions only work on the word itself. | Medium | 4 |
| M16 | The command search knows almost nothing of the painter. | Medium | 4 |
| M18 | Bringing in a picture as a layer isn't on the layers panel. | Medium | 4 |
| M11 | A layer can't be copied to another material. | Low | 4 |
| M12 | No "show only this layer". | Low | 4 |
| M13 | Few blend modes: no Soft light, Darken, Lighten or Colour dodge. | Low | 4 |
| M17 | Seven effect brushes on the shelf share one picture. | Low | 4 |
| M19 | Dirt, Wear and Rust can't be known about until Realism channels is ticked. | Low | 4 |
| M20 | Masks are three entries deep in the layers' ··· menu. | Low | 4 |

### Speed and reliability

| # | Finding | How bad | Round |
|---|---|---|---|
| R1 | A layer made from settings goes blank for good if it finishes while you are painting on another layer. | High | 2 |
| R2 | Soft paint over the bare material comes out darker in the exported texture than the view showed. | High | 2 |
| R3 | The views draw lines that aren't in the painting: the material's colour along every UV seam, and a dark line round every edge of paint. | High | 2 |
| R4 | Changing the texture size can put paint on parts you never painted, or wipe small details. | High | 2 |
| R5 | Blur and Blend make paint see-through at the edges of UV pieces, opening the seams. | High | 2 |
| R6 | Renaming a painted material makes its paint vanish from the model. | High | 2 |
| R7 | Moving or packing UVs that lie outside the square wipes their paint. | High | 2 |
| R8 | Big sets stall when you paint a low layer, a layer in a group, or with a big brush. | Medium | 3 |
| R9 | Dense shapes make quick strokes stutter. | Medium | 3 |
| R10 | Undo memory isn't counted for realism channels. | Medium | 2 |
| R11 | Every stroke ever kept slows every frame of painting on that material. | Medium | 3 |
| R12 | What is kept for showing big sets grows and isn't counted. | Medium | 3 |
| R13 | Paint goes onto a shape through another object standing in front of it. | Medium | 2 |
| R14 | Changing the texture size locks painting, and Stop doesn't really stop it. | Medium | 3 |
| R15 | The UV Editor can't paint UVs outside the square, and doesn't say so. | Medium | 2 |
| R16 | Paint of deleted objects stays in the file and in memory. | Low | 3 |
| R17 | Many faint layers or strokes drift a few levels, as each is rounded to 8 bits. | Low | 3 |
| R18 | Blend reaches into neighbouring UV pieces whatever the packing gap (part of R5). | Low | 2 |

## Sound

- **Mixing:** 507,000 texels of random stacks (paint, fill, groups, masks, clipping, all eight blend modes, opacity) against the sum worked out separately: the worst 2.4 levels of 255 off, 99.4% within one. Mixing step by step gave exactly a fresh mix, for the colour and the four realism channels.
- **Saving and undo:** six random sessions with 244 undo steps: all 30 saves opened the same pixel for pixel, and every step undone and redone matched.
- **Speed in ordinary work:** small brushes take 2 to 8 ms a frame on sets up to 2K with 20 layers; a frame with nothing happening takes 1 ms.
- **Strokes:** straight strokes and corners are even, a flick with falling pressure tapers cleanly, dabs meet across UV seams on the texture itself, Hue shift does what it says.
- Merging down 60 times stays within five levels. Keys during a stroke are held back.
- What works well as it is: flow as a stroke's limit, two colours and palettes, the starting layouts, the value check, Squint and the player's view, seam blending, trim rows, and paint that follows modelling.

## Not covered

- A real graphics card, Windows, a pen and its driver.
- Exports opened in Godot (still to do; see round 2 below).
- Baked maps, and the Realistic, Godot and Toon previews compared pixel by pixel.
- Projection, clone and seam blend strokes in the random sessions; vertex colours.
- Painting on instances, mirrored, unevenly scaled, grouped and hidden objects; painting while a bake or a save runs; two materials with one name; pictures of odd sizes; painting in files from older versions.
- 4096 textures for brush feel; the Realistic layout and material graphs in the running app.

## Progress

- **1. Paint lands evenly on the model:** done (pull request 382): B1, B2, B7, B13, B14, B16 and B23 ([decision 0333](../decisions/0333-even-strokes.md)).
- **2. True colours, and no lost paint:** built (pull request 383): R1 to R7, R10, R13, R15, R18 and B19 to B22, and B26 with them, as the UV Editor shows the exported texture now ([0334](../decisions/0334-paint-has-one-colour-everywhere.md), [0335](../decisions/0335-paint-is-never-lost.md), [0336](../decisions/0336-what-stands-in-front-blocks-the-brush.md)). Every one proved real: each has a test that failed before its cure. Godot wasn't on the machine this time, so the exported file was compared with the views texel by texel and in the app's own renderer, not in Godot.
- **3. Strokes that follow the hand:** the feel half built (pull request 384): B3 to B6, B8 to B12, B15, B17, B18, B24 and B25 ([0337](../decisions/0337-strokes-follow-the-hand.md)). Every one proved real. Real pens are still untried. The speed half is built too (pull request 385): R8, R9, R11, R12, R14, R16 and R17, all real, the heavy painting check's missed limit, and more padding in exports ([0338](../decisions/0338-quick-strokes-big-paintings.md), [0339](../decisions/0339-more-padding-in-exports.md)).
