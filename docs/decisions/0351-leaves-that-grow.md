# 0351. Leaves that grow from the stroke

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on picture tips and dabs that vary ([0349](0349-better-brushes.md)).

## Problem

The project lead tried the Leaves brush: its leaves lay turned and placed at random. On a branch they grow outward from their stalks, most of them leaning the way the branch goes, and some lie over it.

## Options

**A leaf on top has to cover its neighbours, but some of them come after it.**

1. *Lay the stroke anew* whenever a leaf comes under an earlier one. What is on screen would change while one paints.
2. *Keep how high each spot was painted.* Leaves that come later would go under. One more number for each texel, for every such stroke.
3. *Let it wait* (chosen): a leaf on top is laid once the leaves whose feet lie under it are. Nothing already laid changes, and the stroke is kept in the order it was laid. The cost: it shows up about a leaf's length behind the pointer.

**What each leaf does when a stroke is painted again.** Worked out anew from its number, or kept. Kept (chosen): one small number for each dab, so the same leaves grow in the same places whatever is changed later in how they are chosen.

**The last leaf.** Turning the last one laid would change what is on screen. So one more is laid where the stroke ends (chosen).

## Decision

**Grows from the stroke** is a setting for picture tips, in a closed section of the Paint tab, **Growing**, which other tips don't show.

- **The foot lies on the middle of the stroke:** the end of a leaf's stalk, the root of a tuft of grass or of a crack, the drop a splash was thrown from. For one's own pictures it is the middle of the bottom of what is in them.
- **Side:** both in turn (the standard), left or right, as one goes along the stroke.
- **Lean:** how far out from the stroke, 0 to 90 degrees; 50 is the standard.
- **Some on top:** how many lie over the stroke, pointing along it with a little turn; 25% is the standard. One comes somewhere in each run of four, never at even steps, and the sides go on in turn between them.
- **The last one** lies at the stroke's end and points along it. A tap is that one leaf. The outline of a shape drawn with leaves goes round and has none.
- **Varying still works, but keeps the leaves growing:** angle turns them an eighth of a turn at most, and place makes the gaps uneven instead of moving leaves off the stroke. Size, strength and colour are as before; a smaller leaf keeps its foot.

**The Leaves brush grows.** Its numbers are what they were, so switching growing off gives the scattered brush of before, for a forest floor.

**The ring** shows the brush's outline on each side it uses, from the pointer: how long, how far out, and which way.

**Ctrl + left drag up and down** changes the lean of a brush that grows, as it turns any other. No new keys or mouse actions.

**It works** on the model and in the UV Editor, over edges and UV seams, with every alignment, mirror painting (the other side mirrors the leaves), a pen, smoothing, the eraser, masks, straight lines, the outlines of shapes, and Painted boxes.

**Kept** in format 124: the settings with the stroke's form, and what each dab did. Preset files with such a brush have format 4; others stay as they were. **With the setting off, strokes are laid as before**, and so are those in older files.

## Choices, each easy to change

1. **One on top shows up a moment late**, about a leaf's length behind the pointer.
2. **The last leaf is an extra one.**
3. **While growing, angle and place vary less**, so that the same brush serves both ways.
4. **The same drag changes the lean** that turns other brushes.
5. **Rivets, cloth, stones and the like switch growing off** when they are chosen as the tip.

## Left out

- **Your own picture's foot and way** can't be set: it is held by the bottom and grows upward. Draw it that way.
- **Smudge** and the seam blend brush don't grow.
- **Vertex colours** take no notice of it, as of the rest of a brush's form.

## Consequences

- With the Camera alignment, a dab that lies off the stroke comes back a hair larger or smaller when the stroke is painted again at the size it had, growing or scattered; with the others it comes back the same. A new texture size takes such spots from the picture.
- Nobody has tried it with a real pen, or on a real graphics card.
