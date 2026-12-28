# 0358. Merging layers keeps the look, or asks

- **Status:** Accepted
- **Date:** 2026-12-28

Changes [0181](0181-paint-layers.md), in which a layer that couldn't be merged unseen was refused.

## Problem

**Merge down** says it mixes two layers "as you see them". It could change the picture without a word:

- A Normal layer merged into one with a blend mode took on that mode. Red paint over a shade that multiplies came out dark.
- A layer with a blend mode, merged onto paint that is see-through in places, lost its mode there.
- With two layers clipped to soft paint, merging the lower of them made the upper one show more at the soft edges.

In other cases it was greyed out, although one layer could have looked just the same: into a group, or with both layers clipped to the same one.

## Options

1. **Refuse** whatever would change the picture. Then a painter who doesn't mind the change has no way on.
2. **Keep the look wherever one layer can, and ask otherwise** (chosen, on 28 December 2026).
3. **Bake the picture into the merged layer**, everything under it included. It looks the same, but the paint further down then lies hidden beneath, for good. That is not what merging two layers means.

## Decision

- **Where one layer can show what the two did, they are merged at once.** The common cases are known from the layers' settings: two Normal layers, two that both multiply or both screen (soft paint too), and anything into the lowest layer. In the others the merge is made and compared with the picture before it, in colour and in every realism channel, give or take 5 of 255 levels.
- **Where it can't, the app asks:** one line on what will look different, **Merge anyway** and **Cancel**. Merging anyway is one undo step.
- **It is greyed out** only with no layer under it, or a Colour change there, which holds no paint.
- Merging into a **group** makes it one paint layer.

## Consequences

- A merge that has to be tried mixes the painting twice more, on a click, not while the menu is open.
- Tests merge every layer of hundreds of random stacks and hold it to what it says: a merge without a question shows the same picture, one with a question shows another.
