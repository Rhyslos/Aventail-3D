# Unwrap History

> See how your unwrap and its painting were before each big change, beside how they are now, and go back to any of them.

![The UV Editor with a version side by side with the unwrap now: above how it was, below how it is, the pieces that moved outlined in green, one piece lit in both; at the far right the Unwrap History panel with its list of versions, each with a small picture.](../screenshots/2026-12-27-unwrap-history.png)

## When to use it

Unwrapping is a lot of trying: one method, then another, a tighter pack, a piece moved by hand. You find out whether it was better only once you see it, and by then you may have painted more. **Unwrap History** keeps how it was, so you can:

- **look back**: see an earlier unwrap and the paint on it beside what you have now, and see which pieces moved;
- **go back**: bring that [unwrap](concepts.md#uvs-and-texturing) back, with today's paint on it or with the painting as it was;
- **try things without fear**: how it is now is always kept before you go back, so nothing is lost by trying.

Undo takes you back too, but step by step, through everything you did in between, and only while the project is open. Unwrap History is saved with the project.

**A version is kept by itself** each time the unwrap changes in a big way: Unwrap, Pack, Straighten, Relax, a projection, Stitch, Cut, lining pieces up, a texel density, a trim row, another UV set, a recipe or a script. It's called after what came next, such as *Before Pack*. Moving a piece by hand or brushing UVs makes none; keep one yourself when you want to.

## How to use it

1. In the **UV Editor**, click **Unwrap History** at the end of its menu line. (On the Paint page: **UV → Unwrap History → Show Unwrap History**.) The panel opens at the side.
2. **Click a version** in the list to look at it. The editor shows it beside the unwrap now. You are only looking: nothing changes, and the green band at the bottom says so.
   - **Side by side** shows the two next to each other; panning and zooming move both.
   - **On top** lays them over each other. The slider fades from how it was then to how it is now.
   - Pieces that **moved are outlined** in green. Click a piece to light it in both.
3. Then:
   - **Stop looking** (or click **Now** in the list) goes back to your work.
   - **Go back to this** brings the version back. If there's paint, you're asked what to do with it (below).
   - **Keep this one** makes it stay until you delete it.

To keep how it is *now*, click **Keep this one** while nothing is chosen. Click one you keep to change its name.

### Only the unwrap, or the old painting too

- **Only the unwrap:** the pieces go back to where they lay, and today's paint moves with them. The model looks as it does now.
- **The unwrap and the old painting:** the model looks as it did then. What you painted since isn't on it any more, but it's in the version called *Before going back*.

Either way it's one step: `Ctrl + Z` takes all of it back.

### Your paint stays with its pieces

You don't need to go back to keep your paint. Whenever pieces move on the texture, their paint moves with them, on every layer and mask, and the model looks the same. Several objects on one painted texture stay side by side: when you unwrap or pack one of them and it would lie over the others, they are all packed along. The status bar tells you when something couldn't be kept:

- **Pieces lie over each other** (projected, stitched or moved onto one another) and had different paint: there's only one picture under both, so both show the same. Lay them apart, or go back.
- **Pieces are much smaller on the texture** than before: fine paint on them is softer, since there are fewer [texels](concepts.md#uvs-and-texturing) for it.

If you baked maps before, they no longer fit when the unwrap changes. A note in the panel, and in Paint layers, has a **Bake again** button.

## Settings

| Setting | What it does |
|---|---|
| **Side by side**, **On top** | How the version and the unwrap now are shown. |
| The slider (**On top**) | Left shows how it was then, right how it is now. |
| The name (of one you keep) | Click the version, then type. |
| **×** beside a version | Deletes it. The unwrap doesn't change. |
| **Delete those made by themselves** | Deletes all of them but those you keep. |

**How many are kept:** the 10 newest made by themselves (fewer if you like, or none, in **Edit → Settings… → UVs**, for smaller projects), and fewer when they are big: together they take at most 100 MB in the project (the newest always stays). Those you keep, up to 32, never go by themselves. Under the list you see how much room they all take.

## Shortcuts

| Action | Shortcut |
|---|---|
| Show the panel | **UV → Unwrap History**, or its button in the UV Editor |
| Move and zoom both pictures | As in the [UV Editor](uv-editor.md) |

No keys of its own.

## Tips and common problems

- **Problem:** my tools don't work in the UV Editor. **Why:** you're looking at a version; the green band at the bottom says so. **Fix:** **Stop looking**.
- **Problem:** "The model has changed since". **Why:** you edited the model after the version was kept. **What happens:** polygons that are still the same go back. Polygons made since keep their own place and paint, and are moved aside if they would lie under others. With the old painting they take the paint nearest to them.
- **Problem:** **Only the unwrap** is greyed. **Why:** none of the version's polygons are left (after a remesh, say). **Fix:** the old painting can still be laid on the model as it is now, each place taking the paint nearest to it.
- **Problem:** after going back, an object has a new material. **Why:** it came to the texture after the version was kept, so the old painting has nothing for it. It got a texture of its own, and looks as it did.
- **Problem:** a version has no picture of paint. **Why:** nothing was painted then, or it's a *layout snapshot* from an older project: those hold the unwrap alone.
- **Problem:** a layer made from a [material graph](material-graphs.md) looks different after unwrapping. **Why:** its pattern lies on the texture, not on the pieces, so it's laid anew. The status bar says so.
- **Tip:** several objects on one texture are one version together, since packing moves them all.

## Related

- [The UV Editor](uv-editor.md)
- [Unwrap, Relax and Straighten](unwrapping.md)
- [Pack](packing.md)
- [Locking pieces and piece settings](locked-pieces.md)
- [Concepts: UVs and texturing](concepts.md#uvs-and-texturing)
