# Seams

> Mark where the surface is cut open to lie flat: by hand, along the hard edges, or let the app suggest seams in hidden places.

![A sphere after Suggest seams: one seam runs from the bottom to the top at the back, drawn orange on the model and in the UV Editor.](../screenshots/2026-10-16-suggested-seams.png)

## When to use it

To texture a shape, its surface is laid flat on the texture square, like unfolding a cardboard box. A [seam](concepts.md#uvs-and-texturing) is where it's cut so it can unfold. Where you put seams decides:

- **how many [pieces](concepts.md#uvs-and-texturing)** the shape is laid out in;
- **how much the texture stretches**: a piece that can't lie flat (a whole ball, a tube) stretches a lot until it's cut;
- **where the texture has a visible join**: a seam is where two parts of the texture meet, so you want them where nobody looks.

For hard-surface game assets, the usual rule is: **a seam on every hard edge**, plus a few more so each piece lies flat. A normal-map bake (in Substance Painter, say) needs the UVs split wherever the shading breaks, or it shows lines.

Every shape in the app comes with seams already, where its [ready-made UVs](primitives.md#ready-made-uvs) are cut. Change them when you've modelled further.

**The UVs follow as you mark seams:** the pieces either side are [unwrapped](unwrapping.md) again at once (switch **UV → Settings → Unwrapping → Unwrap as seams change** off to only change the marks).

## How to use it

Seams show in **orange**: in the UV Editor, in the viewport in the UV mode, and in the other modes with **Display → Show seams**.

**Mark or clear seams by hand:**
1. Press **2** for the Edges mode and select edges. To paint along edges, use the **Paint select** brush (press **Q** until it's chosen).
2. Choose **UV → Seams → Mark seams**, or press **E** with the mouse over the UV Editor and pick **Mark seams**. **Clear seams** takes them off.

With **polygons** selected (Polygons or UV mode), **Mark seams** marks the edges **around** the selection: select a region and it's cut out as its own piece. **Clear seams** clears every edge of the selected polygons. In the Points mode, it uses the edges between selected points.

**Seams from hard edges:** select objects and choose **UV → Seams → Seams from hard edges**. Every edge shading hard becomes a seam (the hard edges as shown: by angle on an object smoothed by angle, otherwise the marked ones).

**Suggest seams:** select objects and choose **UV → Seams → Suggest seams**. The app replaces their seams with suggested ones:
1. along hard edges and sharp corners (more than 66°);
2. then whatever each piece still needs to lie flat: a tube's side gets one cut along its length, a ball one cut from bottom to top, and a cone's side one cut from its tip to its rim. A pointed tip (or a box's corner) is too [curved to lie flat](concepts.md#uvs-and-texturing) without a cut reaching it, like a paper party hat that only flattens once you slit it;
3. those extra cuts go where they're least seen: facing down or to the back (away from the Front view), and in corners rather than across flat stretches.

All of these are one undo step each, the unwrapping included (**Ctrl + Z**), are saved with the project, and are recorded on the object's [edit list](edit-list.md), so they're made again if you change the shape's settings before them.

**Fewer seams or less stretch, with one slider:** select objects and open **UV → Seams**. Drag the **Fewer seams ↔ less stretch** slider and watch the seams change on the model as you drag (Suggest seams runs again at each place). To the left, only the cuts each piece needs to lie flat: few seams, but the pieces stretch more. In the middle, the standard settings. To the right, sharper and sharper corners are cut and each piece is held to a tighter [stretch budget](seam-preferences.md): more seams, flatter pieces.

Letting go keeps it, and the whole drag is one undo step. The slider sets **Cut corners sharper than** and the **stretch budget** in the settings below, so you can fine-tune from there.

**Paint seams with the Seam brush:** select objects, then choose **UV → Seams → Seam brush**. The view goes to the Edges mode and a circle follows the mouse. Drag over edges to mark them as seams; **Ctrl + drag** clears them. A click marks the edge under the mouse. **[** and **]** make the brush smaller and bigger (Ctrl + wheel too), and only edges you can see are painted. Each stroke is one undo step. **Esc** (or choosing Seam brush again, another select tool or another mode) puts it down, and dragging selects again.

**Seams along a loop or ring:** in the Edges mode, select one edge (or a few) and choose **UV → Seams → Mark seam loop** to mark the whole [edge loop](concepts.md#mesh-basics) it's on: the line of edges running straight on, as a double-click selects it. Handy for cutting a cylinder open along its length. **Mark seam ring** marks the edges side by side across the strip instead (as Alt + double-click selects them), for cutting a strip into pieces.

**Mirror seams:** select objects and choose **UV → Seams → Mirror seams** to copy their seams to the other side, across the object's own X axis (left to right and right to left), so both halves unwrap the same way. Where the shape isn't the same on both sides, the seams without a match are left alone. Shapes modelled with [Symmetry](symmetry.md) get mirrored seams as you mark them, so they don't need it.

**Select seams:** **Select → Select seams** (or **UV → Seams → Select seams**) selects every seam, in the Edges mode, to check or change them.

**Guide the automatic seams.** Mark edges **Prefer seams here** or **Never seams here** (**UV → Seams**), and give pieces a **stretch budget**: Suggest seams and Unwrap follow them. See [Seam preferences and stretch budgets](seam-preferences.md).

## Settings

In **UV → Settings → Seam suggestions** (remembered between sessions):

| Setting | What it does |
|---|---|
| **Cut corners sharper than** | Edges where the surface bends more sharply than this get a seam: 66° standard. A piece bent far round one edge stretches when laid flat. Raise it for fewer, bigger pieces; 180° cuts no corners. |
| **Cut along hard edges** | On (standard): every hard edge gets a seam, as a normal-map bake needs. Off: only corners, and what pieces need to lie flat. |
| **Stretch budget for every piece** | Off (standard). On: pieces stretching more than this once laid flat get cut further ([Seam preferences and stretch budgets](seam-preferences.md)). |
| **Hide cuts** | Where the extra cuts go that only make a piece lie flat (here, and when Unwrap cuts a closed piece open). **Underneath and at the back** (standard): where a prop is least seen. **Underneath**, or **At the back**, only. **Anywhere (shortest cuts)**: as short as can be, for shapes seen from all round. |

The same shape and settings always give exactly the same seams. "Underneath" and "the back" are the object's own down (−Z) and back (+Y, away from the Front view): turn the object, not the world, to change which side counts as the back.

## Shortcuts

| Action | Shortcut |
|---|---|
| Mark seams, Clear seams | **E** over the UV Editor (or in the UV mode), or the UV menu |
| Seams from hard edges, Suggest seams, Select seams, Mark seam loop, Mark seam ring, Mirror seams, the slider | **UV → Seams** |
| Seam brush | **UV → Seams → Seam brush**, then drag; **Ctrl + drag** clears; **[** and **]** size; **Esc** puts it down |
| Suggest seams' settings | **UV → Settings → Seam suggestions** |
| Edges mode | **2** |
| Paint select (to paint along edges) | **Q** until it's chosen |

No keys of their own, as chosen for seams; ask if you'd like some.

## Tips and common problems

- **Problem:** I marked seams but the UV Editor looks the same apart from orange lines. **Why:** **Unwrap as seams change** is off (**UV → Settings → Unwrapping**), or the piece was flat anyway: a flat piece cut in two comes back just where it was. **Fix:** switch it on, or choose Unwrap.
- **Tip:** seams survive modelling: bevel an edge that is a seam and the seam stays, along one side of the bevel; an extrude's new walls get seams of their own. See [UVs while you keep modelling](uvs-and-modelling.md).
- **Problem:** Mark seams says the edges are seams already. **Why:** they are, or they're open edges (the side of a hole), which are cut already.
- **Problem:** Suggest seams changed seams I had placed by hand. **Why:** it replaces all seams of the selected objects. **Fix:** Ctrl + Z, then use Seams from hard edges and Mark seams instead, or select only the objects to suggest for.
- **Problem:** nothing happens on an instance. **Why:** an instance has no edits of its own; it shows its original's seams. **Fix:** mark seams on the original.
- **Problem:** a seam runs from a cone's tip, or a pointed part's, down to its edge, though I didn't place it. **Why:** the surface round the tip is too curved to lie flat in one piece; without that cut its polygons would fold over each other in the UVs. **Fix:** keep it, or move it: mark a seam from the tip to the edge where you'd rather have it (**Prefer seams here** works too), and Suggest seams or Unwrap uses yours.
- **Tip:** start with Suggest seams (or the slider), then fix the few you don't like with the Seam brush.
- **Problem:** the slider changed seams I had placed by hand. **Why:** like Suggest seams, it replaces the selected objects' seams. **Fix:** Ctrl + Z takes the whole drag back; mark the seams you want kept **Prefer seams here** first, or [lock the piece](locked-pieces.md).
- **Problem:** the Seam brush paints nothing. **Why:** it only paints the selected objects' edges, and only those you can see. **Fix:** select the object first, and turn the view to face the edges.
- **Tip:** hide seams where the model meets something else in the game (a wall, the floor, another part), where a texture join won't show.

## Related

- [The UV Editor and the UV mode](uv-editor.md)
- [Seam preferences and stretch budgets](seam-preferences.md)
- [Unwrap, Relax and Straighten](unwrapping.md)
- [Editing UVs by hand](editing-uvs.md)
- [Hard and soft edges](hard-and-soft-edges.md)
- [Selecting](selecting.md) (Paint select)
- [Concepts: UV map, seam, piece](concepts.md#uvs-and-texturing)
