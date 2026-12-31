# Editing UVs by hand

> Move, turn, scale and flip the selected UVs in the UV Editor, with the same gizmo and keys as the viewport.

![The UV Editor with one of a cube's pieces being turned: the ring of the gizmo lit up in yellow, and the piece tilted on the texture square.](../screenshots/2026-10-16-uv-editing-by-hand.png)

## When to use it

A shape's [UVs](concepts.md#uvs-and-texturing) decide where a texture lands on it. Every shape in the app comes [unwrapped](primitives.md#ready-made-uvs), but you'll often want to place pieces yourself:

- move a [piece](concepts.md#uvs-and-texturing) onto the part of the texture it should use (a label, a panel of a trim sheet);
- turn a piece so its texture runs the right way, for example wood grain along a plank;
- scale a piece up so it gets more texture pixels (more detail), or down so it takes less room;
- flip a piece that shows its texture mirrored.

For laying pieces flat automatically, see [Unwrap, Relax and Straighten](unwrapping.md); to arrange them all, [Packing](packing.md).

## How to use it

1. Open the UV Editor: click **UV Edit** on the right of the menu bar (or **Window → UV Editor**). See [The UV Editor](uv-editor.md).
2. Select what to change, in the editor or on the model:
   - in the **UV mode**, click a piece to take all of it;
   - in the **Points**, **Edges** or **Polygons** mode (**1**, **2**, **3**), select single points, edges or polygons.
3. Press a gizmo key, just as in the viewport. The gizmo sits in the middle of the selection, in the editor:
   - **W** (Move): drag the **red arrow** to move across, the **blue arrow** to move up and down, or the **square in the middle** to move freely.
   - **R** (Rotate): drag the **ring** to turn.
   - **S** (Scale): drag the **red** or **blue box** to stretch in that direction only, or the **square in the middle** to scale evenly (drag right or up to grow).
   - **T**: all of them at once.

   You see the change while you drag, on the texture square and in the numbers of the model's UVs. Each drag is **one undo step**: **Ctrl + Z** takes it back. In the UV mode you can also drag in the viewport to move the texture right on the shape: see [Editing UVs on the model](uvs-on-the-model.md).
4. For an exact quarter turn or a mirror, click in the editor, press **E** and choose **Turn & flip**: its four tools open in its place on the ring. Choose **Turn left 90°**, **Turn right 90°**, **Flip left to right** or **Flip upside down**. They turn or mirror the selection about its middle. (They're in the **UV** menu too.)

**Pieces stay whole.** When you move a polygon, its neighbours in the same piece keep their shared corners with it: the piece bends rather than tearing. Corners on the other side of a [seam](concepts.md#uvs-and-texturing) belong to another piece and stay where they are. (Other programs call this "sticky selection, shared location".)

**The E menu goes with the part you clicked last.** In the UV Editor, **E** shows the UV tools, in any of the Points, Edges, Polygons and UV modes; in the viewport, the modelling tools. A [thin line](interface-tour.md#which-part-the-keys-belong-to) shows which part that is. In the UV mode it always shows the UV tools. [Mark seams and Clear seams](seams.md), [Unwrap, Relax and Straighten](unwrapping.md), [Pack](packing.md) and [Pin and Unpin](pins.md) are there too. See [The tool menu](tool-menu.md).

**Place pieces exactly** with the three menus in the UV Editor's menu line:

- **Snap**: what moves land on while snapping is on (the magnet, or **Ctrl** while dragging). **A grid of** a size you choose (a tenth of the square as standard), **Texture pixels** (when the grid is off), **Other pieces' corners**, **Other pieces' edges** and **Trim rows** (the top and bottom of each [trim sheet](trim-sheets.md) row).

  A corner, edge or row near one of the moving corners (within about 10 screen points) wins; otherwise the gizmo's **pivot** lands on the grid: the selection's middle as standard, or whatever the **Pivot** menu below says (with a corner of the selection's box chosen, that corner lands on the grid, which is handy for lining a piece's edge up with the grid).

  Snap to other pieces' corners to butt two pieces together exactly, or to trim rows to sit a strip on its row.
- **Pivot**: what the gizmo turns and scales about. **The selection's middle** (standard), **Each piece's own middle** (several pieces turn or grow each in place, without moving apart), a **corner of the selection's box**, **The texture's middle**, or **Your own point**: with it chosen, **Ctrl + click** in the editor places the point (marked with a small cross), and Ctrl + click doesn't add to the selection meanwhile.
- **Exact**: type the selection's **Middle** (U across, V up) and **Size**, in **Pixels** or **0 to 1** of the square, or **Turn by** a number of degrees (about the pivot). Each change is one undo step; dragging a number left and right (instead of typing it) is one undo step for the whole drag too.

**Your UV changes are edits.** Like moving points, a change to UVs is recorded on the object's [edit list](edit-list.md), saved with the project, and made again if you change the shape's settings before it.

## Settings

The gizmo uses the viewport's snapping settings (the magnet button on the palette, **Tools → Snapping**, and **Edit → Settings… → Selecting and snapping**):

| Setting | What it does in the UV Editor |
|---|---|
| **Snapping** (on or off) | When on, moves snap to what the editor's **Snap** menu says (a grid of tenths as standard). Hold **Ctrl** while dragging to do the opposite (unless **Holding Ctrl while dragging flips snapping** is off). |
| **Turns snap every** | Turns step by this many degrees (15° as standard). |
| **Scaling every** | Scaling steps by this part (10% as standard). |

## Shortcuts

| Action | Shortcut |
|---|---|
| Move, Rotate, Scale, all three | **W**, **R**, **S**, **T** (the same as the viewport) |
| Finer drag (ten times slower) | Hold **Shift** while dragging |
| Snap, or not when snapping is on | Hold **Ctrl** while dragging |
| Cancel a drag | **Esc** or a right click |
| Back to the Model mode | **Tab**, once the drag is let go (during a drag Tab waits, as in the viewport) |
| Place your own pivot | **Ctrl + click** in the editor, with **Pivot → Your own point** chosen |
| UV tools (turn, flip and those to come) | **E**, once you have clicked in the editor |
| Frame the selection's UVs | **Z**, once you have clicked in the editor |
| Undo | **Ctrl + Z** |

The turn and flip commands have no keys yet; ask for them if you use them often.

## Tips and common problems

- **Problem:** pressing W shows no gizmo in the editor. **Why:** nothing is selected in a mode that works on UVs, or you're in the Model mode. **Fix:** pick the UV mode (or press 1, 2 or 3) and select something.
- **Problem:** a corner on a seam didn't follow the move. **Why:** it belongs to the piece on the other side of the seam. **Fix:** select that piece too, or move it separately.
- **Problem:** a drag stopped by itself. **Why:** something else changed the scene while you dragged (an undo, say). What was done stays. **Fix:** drag again.
- **Problem:** the viewport's 3D gizmo doesn't show in the UV mode. **Why:** that's intended: in the UV mode W, R and S work on UVs, so they never move the shape by accident. **Fix:** press 3 (Polygons) to move the shape's polygons.
- **Tip:** to give a piece more detail on the texture, select all of it and scale it up with **S**; to see it fill the view, press **Z** over the editor.
- **Tip:** while a texture isn't on the model yet, turning pieces so their long side runs across makes them easier to compare and pack.

## Related

- [The UV Editor and the UV mode](uv-editor.md)
- [Editing UVs on the model](uvs-on-the-model.md): the same changes by dragging the texture on the shape
- [Move, rotate and scale](transforming.md) (the same gizmo in 3D)
- [The tool menu (E)](tool-menu.md)
- [Concepts: UV map, seam, piece, corner](concepts.md#uvs-and-texturing)
