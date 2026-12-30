# Packing

> Fit every piece into the texture square as large as it can go, with a gap of real texture pixels between pieces.

![A cylinder after Pack: its side as a strip along the bottom of the square and its two round ends side by side above it.](../screenshots/2026-10-16-pack.png)

## When to use it

After [unwrapping](unwrapping.md), pieces sit where they were: they can overlap, and leave much of the texture empty. A texture's pixels are precious, so **Pack** arranges the pieces to fill the square:

- every piece gets the same scale, so their [texel density](texture-and-density.md) stays matched;
- pieces are fitted by their **shapes**, so a small piece can sit in the dent or hole of a big one;
- a gap (**padding**) of real texture pixels keeps colours from bleeding from one piece into the next when the game shows the texture smaller.

Pack last, once seams and unwrapping are done: changing seams afterwards unwraps the pieces around them again, in place.

## How to use it

1. Select the objects to pack together (they'll share one texture), or, in the UV mode, the pieces to pack.
2. Press **E** with the mouse over the UV Editor and choose **Pack**, or choose **UV → Lay out → Pack**.
3. It's one undo step (**Ctrl + Z**), saved with the project and recorded on each object's edit list.

**Texture sets:** with **A texture per material** on (the standard), each material's pieces fill a square of their own, matching how Substance Painter makes one texture set per material. With **A texture per object** on, each object fills its own square.

**Stacking:** with **Stack identical pieces** on, pieces of exactly the same shape (four identical bolts, say) share the same pixels, so each gets more of the texture. Leave it off when the copies need their own baked shading. A piece that keeps its grain (below) is never turned to stack: it stacks only on a twin lying the same way, so lettering never ends up upside down.

**Locked pieces** ([Locking pieces and piece settings](locked-pieces.md)) stay where they are, and packing keeps their space free: the other pieces fit round them.

**Packing again** a layout you've already packed leaves it as it is, so you can Pack as often as you like without the pieces swapping places.

## Settings

In **UV → Settings → Packing** (remembered between sessions):

| Setting | What it does |
|---|---|
| **Space between pieces** | The gap between pieces, in texture pixels, and half of it to the square's edges. 16 px as standard, which suits a 2048 texture and is as far as the export paints beyond pieces; use more if the texture will be shown much smaller. Until you choose a gap yourself, a small texture with many pieces gets 8 px, so they aren't squeezed. Pieces already laid out stay where they are until you pack them again. |
| **Turn pieces to fit** | On (standard): pieces may be turned (lined up with the square, and a quarter turn) to fit better. Off: they keep their turn. |
| **Stack identical pieces** | Off (standard). On: identical pieces share pixels. |
| **A texture per material** | On (standard): each material packs into its own square. |
| **A texture per object** | Off (standard). On: each object packs into its own square. |
| **Keep the grain** | Off (standard). On: pieces are never turned when packed, so wood grain, brick rows and lettering stay the way they were laid. A piece's own grain (below) wins. |
| **More texture where wear is painted** | Off (standard). On: pieces with sharp outer edges and corners (where wear, chips and edge highlights get painted) get up to half again as much texture across, and flat pieces a little less, so the edges you'll paint stay crisp. Measured on the shape, not the painting. |
| **Pack into a region** | Off (standard). On: pack into part of the square only, from its lower left (**From** U, V) to its upper right (**To**), keeping the rest free (for a texture other parts share). The pieces fill the region's own shape: a wide strip is filled along its whole width. The padding stays the same number of texture pixels as in the whole square, so a small region doesn't squeeze the gaps.<br><br>From and To can be typed either way round. If they are level (the region has no width or no height), the whole square is used and the message after packing says so. With **UDIM tiles**, the same region of each tile is used. |
| **UDIM tiles across** | 1 (standard): the square alone. More: pieces fill tile 1001 (the square) and the tiles to its right (1002, 1003 …), each its own texture, for very big models that need more pixels than one texture holds. A piece never straddles two tiles. Export keeps the UVs past 1 as they are; Godot and Substance Painter read UDIM layouts by tile. |
| **Fit** | How finely pieces are fitted together. **Standard**: on a grid as fine as half the padding. **Fast**: a coarser grid, quicker, a little looser. **Best**: the finest grid, the tightest fit, slowest. The same pieces and settings always pack exactly the same way. |

**Packing for the selection** (UV → Pieces): give the selected pieces settings of their own, saved with them:

- **Packing group**: pieces put in one group (by number) are packed as one block, exactly as they lie together, so a belt and its buckle, or a door and its frame, stay side by side in the texture. **Take out of its group** undoes it.
- **Grain**: **Keep the grain** (never turned), **Free to turn**, or **As the app's setting**.
- **Texture scale**: how much texture the pieces get against the rest: **2×** makes them twice as wide (four times the pixels), for a face or a logo seen up close; **0.5×** for parts hardly seen. Select a whole object to give the object its own scale. **Standard texture scale** puts it back to 1×.

The texture size the padding is measured in is in the UV Editor's **Texture** menu ([Texture size and texel density](texture-and-density.md)).

## Shortcuts

| Action | Shortcut |
|---|---|
| Pack | **E** over the UV Editor (or in the UV mode), or the UV menu |

No key of its own; ask if you'd like one.

## Tips and common problems

- **Tip:** for a prop you'll paint with worn edges (a crate, a weapon), turn on **More texture where wear is painted** before packing: the corners, where the eye goes, get the extra pixels.

- **Tip:** pieces on a [trim sheet](trim-sheets.md)'s rows stay where they are when you Pack.
- **Problem:** two objects' pieces came out different sizes. **Why:** packing keeps each piece's texel density as it was; they started different. **Fix:** select both, **UV → Lay out → Match texel density**, then Pack.
- **Problem:** the pieces don't fill the whole square. **Why:** the largest piece decides how big everything can get (a long strip spans the width). **Fix:** cut the long piece with a seam, or turn off **Turn pieces to fit** and on again to let it lie the other way; some space is always left between shapes.
- **Problem:** pieces from other objects overlap mine. **Why:** only the selected objects were packed together. **Fix:** select every object that shares the texture, then Pack.
- **Problem:** Pack takes a moment. **Why:** thousands of pieces, or **Best**, take a second or more. **Fix:** nothing needed: it's done in the background as one step, with its progress and **Stop** in the status bar.

## Related

- [Unwrap, Relax and Straighten](unwrapping.md)
- [Texture size and texel density](texture-and-density.md)
- [Seams](seams.md)
- [Concepts: packing, padding](concepts.md#uvs-and-texturing)
