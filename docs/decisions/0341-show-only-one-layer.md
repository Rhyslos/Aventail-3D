# 0341. Show only one layer

- **Status:** Accepted
- **Date:** 2026-12-27

## Problem

To look at one layer you hid the others one by one, each an undo step, and showed them again the same way (M12 in the [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md)). And a stroke on a hidden layer was painted without a word: you saw nothing, and found it later.

The project lead said yes to Alt + click on a layer's eye on 26 December 2026.

## Options

1. **Switch the other layers' eyes off and remember which were on**, as some paint programs do. Simple, but it changes the project: it would be saved, exported and undone, and an eye clicked meanwhile spoils what was remembered.
2. **A way of looking, kept beside the project** (chosen).

## Decision

- **Alt + click on a layer's eye**, or **Show only this layer** in ···, shows that layer alone and chooses it. The same again, **Show all** under the list, or a click on any eye shows all as they were.
- **It is not in the project** (`PaintLayersPanel::alone`): no undo step, not saved, not exported, not baked, and it doesn't make the project unsaved. It ends when the project closes. The 3D view, the UV Editor and the previews get the set with only that layer in it (`TextureSet::only`), and a colour is picked from what is shown.
- **What shows:** the layer with its own opacity and mask, in its groups as they shape it, even if it or they are hidden. A clipped layer keeps to where the layer under it is painted. A group shows its own layers as they are.
- **The panel says so**, right under the list, where no row moves from under the mouse: "Only Rust is shown". It applies only while the Paint layers panel is there to say it: on a page without it all layers show, and back on the Paint page it is on again.
- It follows its layer when that is moved or renamed, and ends when it is deleted.
- **Nothing is painted where you couldn't see it.** A stroke that would go on a hidden layer (hidden by this, by its eye or by its group's) isn't painted, and the status bar says why and what shows it. The same when the stroke would need a new layer that would be hidden. This holds for masks too.

## Consequences

- Painting on a hidden layer used to work and doesn't any more. Paint programs mostly refuse it too.
- A blend mode shows as the layer's own colour while it is alone, as nothing lies under it.
- The mix of all the layers is kept while one shows alone, so they are back at once, however many there are (up to some 180 MB for a 4096 texture painted all over; it counts as memory in use).
- Seam blend layers go on being made from all the layers under them.
