# 0372. Marks seen on any model

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0126](0126-rework-and-first-use.md) (the selection is drawn last and thickest), [0365](0365-dangers-first.md) (flicker)
- **Changes:** High contrast (0126): it gave the selection a rim, which everybody has now

## Problem

The accessibility review of December 2026 measured what is drawn over a model: the gizmo, the selection, seams, points, edges, brush rings. Each was one flat colour, and each vanished on some model.

- A selected edge on a new grey shape stood out 1.45 to 1. It takes 3 to 1 for a line to be seen by most people with poor sight.
- On mid-grey the gizmo's red came to 1.1 and its blue to 1.3. Hard edges on a light shape came to 1.03.
- The three axes were told apart by colour alone. For somebody who can't tell red from green two of the rings are one colour, and in greys all three are.
- "High contrast" promised a dark rim round what is selected, and whole objects didn't get one.
- Words over a view, such as *Default camera*, had nothing behind them. Over a white shape they came to 1.14 to 1.

And from round 1 ([0365](0365-dangers-first.md)): two faces in one plane *inside one object* still flickered while the view turned, which over a large area can bring on a seizure.

The project lead said yes, for everybody and from the start, to dark rims and to the letters X, Y and Z.

## Decision

1. **One shared mark** (`ui::marks` for what the interface draws, `render::Mark` and `render::Rims` for what the graphics card draws). How wide and how dark a rim is, is said in one place.
2. **Every mark has a dark rim:** 1.5 points round lines, 1.25 round thin ones, letting 18% of the light through. Where a mark is as light as what is behind it, the rim is between the two.
3. **Rims never add up and never cut into a mark.** All rims are drawn first, then all lines, and where rims cross the darker one counts, not both. So there are no dark spots where lines meet.
4. **Rims round a shape's own edges fade out** where edges lie close together on screen, and aren't drawn at all for a shape whose edges are that close everywhere. So a heavy shape, or a crowd of shapes seen from afar, is drawn as quickly as before.
5. **Letters** stand at the ends of the gizmo's arrows, scale boxes and rings, on a small dark plate, and on the red, blue and green lines of the scene where each leaves the view. The UV Editor's gizmo has **U** and **V**. The part of the gizmo under the mouse is also filled.
6. **Selected polygons have a border** round all that hang together, as their tint alone can't be seen on every colour.
7. **Words over a picture lie on a plate.**
8. **High contrast makes rims twice as wide**, everywhere.
9. **Inside one shape, the later of two polygons in one plane always shows.** Patches of polygons that lie over each other get a *layer* (`render::layers`), and each layer is drawn a 64th of a pixel nearer, as 0365 does between shapes. How far that is in depth depends on which way a face lies, which a softly shaded corner doesn't say. So such polygons, and every flat part that makes up a hundredth of a shape or more, bring their true facing along. Without it the step was up to eight times too small at a shallow angle, inside a shape and between two.

## Options

For the rim:

1. **A black rim, not see-through.** Simplest to draw, but on a light model it looks like a second line.
2. **A soft shadow.** Calm, but it gives no edge to see at 3 to 1.
3. **Chosen: a thin rim that lets some light through.** On a dark ground it can't be seen; on a light one it is a dark grey. 18% is about the most light that still gives 3 to 1 for every accent colour on every shade of grey.

For flicker inside a shape:

1. **Tell polygons apart by their number on the graphics card.** Vertices are shared between polygons, and what would be needed there slows every shape.
2. **Chosen: look for such polygons when the shape is made ready to draw.** Nearly every shape has none and is drawn exactly as before.

## Consequences

- New marks are drawn with `Marks` or `Mark`, and words over a picture with `marks::words`; [RULES](../RULES.md) says so. A kind of line (dashes, dots), which comes next, goes into the same mark.
- A selection that is red and an X arrow that is red are told apart by letters and rims; colours to choose from come in round 9 of the settings.
- Shapes of over 200,000 polygons aren't looked through for polygons in one plane. While points are being dragged on a shape of over 2,000 polygons, it is looked through once they stay still. In both, such polygons can still flicker.
- More than 20,000 selected polygons get no border: finding it would hold up every move of the mouse.
- A thin line drawn at a slope on an ordinary screen is smoothed, so its pixels come to less than 3 to 1 (at least 2). The guidelines leave smoothing out of the count.
- Rims round edges need the way of drawing that nearly every graphics card has (`VERTEX_STORAGE`); without it edges are one-pixel lines without a rim.
