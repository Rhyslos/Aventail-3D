# 0340. Layers are dragged in the list

- **Status:** Accepted
- **Date:** 2026-12-27

Does what [0181](0181-paint-layers.md) left "for later if wanted".

## Problem

The [review of the texture painter](../reviews/2026-12-26-texture-painter-review.md) (M1) found that two layers that exist could never share a group: Group wraps one layer, and Up jumped over a group instead of going into it. Moving a layer five places took ten clicks, as the menu closed after each.

The project lead said yes to dragging layers in the list on 26 December 2026.

## Decision

- **A drag that begins anywhere on a layer's row** moves it, with everything in it when it is a group. Between two rows a line shows where it lands, as far in as the group it would be in; on the middle of a group's row the group lights up, and the layer lands on top of its layers. The group it would be in is outlined either way.
- **Where groups end**, one gap can mean "last in the group" or "after the group". Under the group's last layer it stays in; over the row after it, or further left, it comes out. Past the end of the list it comes out of every group.
- **Esc, or letting go away from the list, changes nothing.** Esc is taken before anything else sees it: on the Paint page it would leave the page. Other keys wait until the drag is over ([0328](0328-keys-while-dragging.md)).
- **Near the list's top and bottom it scrolls**, quicker the nearer, while there is more of it that way.
- **One undo step.** The moved layer is the chosen one, and its mask stays chosen if it was. A closed group that takes one opens, so that you see where it went.
- **Up and Down step into an open group and out of it** (`TextureSet::move_layer`), past a closed one, and the ··· menu stays open for them. The menu now opens beside the panel, so the list shows what they do.
- **One rule for both** (`paint::arrange`: `LayerSpot`, `can_move_to`, `move_to`): a layer never goes into itself or deeper than groups may nest.

## Consequences

- A clipped layer clips to whatever it lands on, as it did with Up and Down.
- One layer is dragged at a time: the list has no way to choose several.
- The layers mix again once, when it is let go; while dragging nothing is mixed. With 200 layers of 4096 pixels a frame of the drag takes 2 to 3 ms on the two-core test machine (`heavy_paint_check`, limit 16).
