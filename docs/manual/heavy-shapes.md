# Heavy shapes

> Shapes of millions of polygons, like a detailed model you might bring in to model on top of, stay quick to look at, select and edit.

![The heavy test shape, a bumpy ball of 3 million polygons, selected: from this distance its edges fade to a faint tint](../screenshots/2026-10-12-heavy-shape.png)

## When to use it

Game assets are usually light: a prop has a few thousand to a few hundred thousand [polygons](concepts.md#mesh-basics). Sometimes you'll want something much heavier in the scene:
- a high-poly sculpt or a 3D scan, to model a clean, light version on top of (*retopology*);
- a detailed part from another model, as a reference for size.

The app is built to cope with that: one shape of 2–3 million polygons stays usable. Heavy work happens in the background, so the window never freezes while it's going on. It's a safety net rather than the everyday case. Most of what you build stays far lighter, and should, for a game.

A detailed model from another program ([Export and import](export-and-import.md)) is often one; you can also try the test shape below.

## How to use it

### Try the heavy test shape

1. Choose **Help → Developer → Add a heavy test shape**. A bumpy ball of 3 million polygons appears at the middle of the scene, named *Heavy test shape*, and is selected.
2. For a moment the view says **Preparing a heavy shape for drawing…**, and the Attributes panel says **Checking the mesh…**. This work happens in the background: you can keep orbiting and working meanwhile. On a typical computer it takes a second or two.
3. Try what you'd normally do:
   - orbit around it;
   - click it, and click something else;
   - press `3`, hover over its polygons, click one and move it with `W`;
   - press `1` and drag a box over some points.

   Each of these should respond at once.
4. **Ctrl + Z** takes the shape away again (the whole addition is one undo step).

### What you'll notice with a heavy shape

- **Only what you can see is drawn.** Whatever is outside the view isn't sent to the graphics card at all, and a heavy shape is kept in a few hundred pieces so that, zoomed in on one part of it, only the pieces in view are drawn. So a heavy scene gets smoother as you zoom in on what you're working on, and a heavy shape off to the side or behind you costs nothing. Nothing looks different for it.
- **Hovering and selecting don't draw it again.** In the Points, Edges and Polygons modes, moving the mouse over a heavy shape only changes the highlight. The app keeps the picture of the shape itself once the view is at rest and draws just the highlight, edges and points over it, so highlights follow the mouse at once. The moment anything about the shape, the view or the look changes, the picture is made afresh. On a shape shown without its edges, the very first highlight takes a moment longer than the ones after it.
- **From afar it is drawn from a simpler copy, which you shouldn't be able to tell.** When a heavy shape is small on screen its polygons are far finer than the screen's pixels, and drawing every one of them is wasted work. So the app makes a [simplified drawing](concepts.md#viewing-the-scene) of it in the background, a copy with about a seventh of the triangles, and draws that instead, but only from so far away that even the copy's triangles are about a pixel across.

  Come closer and the real shape is drawn again. The copy is only for the screen: it is never exported, never used for a shape you're editing, and thrown away the moment the shape changes. That's why a scene of several heavy pieces stays smooth when you pull back to see all of it.
- **Its edges fade out from afar.** Seen from a distance, its edges are so close together that drawing them would cover the shape in a solid block of lines. So edges that would be only a pixel or two apart fade out, and the shape reads as a surface. Zoom in and they come back. The same goes for its points in Points mode.
- **When it's selected**, it keeps a faint tint of the accent colour from afar, so you can still tell.
- **The first time you use a mode on it**, it may take a moment longer. For example, the first hover in Points mode on a 3-million-point shape takes about a third of a second while the app sorts its points.
- **Saving and opening** a project holding one takes a second or so, and the project file is larger (about 50 MB for 3 million polygons).
- **A shape can be too big for the graphics card.** Cards differ in how large a shape they take: from about ten million polygons on small ones, several times that on others. The app then shows a plain box in its place, and after a moment the simpler copy it uses from afar. The status bar names the shape. Only the drawing is simpler: the shape is whole, and saves and exports as usual. To see it properly, make it lighter ([Decimate](decimate.md)) or [split it](split-and-join.md).

### Work that takes a while

Some tools take seconds on heavy shapes: [unwrapping](unwrapping.md), [packing](packing.md) many pieces, moving [paint](painting-textures.md#paint-follows-the-model) with a shape you changed, making [light and shade](painting-textures.md#light-and-shade) or a [smart mask](painting-textures.md#smart-masks) on a big texture. They work in the background, and the right end of the status bar shows what is being done, a bar with how far it is, and **Stop**.

- **Go on working.** Only what the work is about has to wait: change that object (or its paint) and the status bar says why it can't be changed yet.
- **Stop** ends it and leaves everything as it was.
- **When it's done** it is one undo step, as if it had been quick.
- **Quick work never shows there.** On ordinary shapes these tools are done before you'd notice.

**Dragging a setting on a heavy shape** (a bevel's Width, say, or a tool such as Extrude): the view shows the last shape that is ready and catches up as you drag, while the number follows your mouse. Let go, and the last value appears as soon as it's worked out. The same goes for any change to an edit that has an [unwrap](unwrapping.md) above it, as the unwrap is made again on the new shape. **Stop** keeps the shape you see. If you save straight away, the save waits for the last value by itself.

**Painting on a heavy shape:** the first time you point at it in Paint mode, the status bar may say *Getting the shape ready to paint on…*. A stroke started before that does nothing; try again a moment later.

### Sculpting a heavy shape

Sculpts are where heavy shapes become ordinary: a stylised sculpt is easily a million polygons, sometimes three. Press **Sculpt** with the test shape selected and try a few strokes. What to expect on an ordinary computer:

- **Making it ready** takes a second or two, in the background (the Sculpt tab says *Getting … ready to sculpt*).
- **Strokes** with a small brush keep up with the mouse. With a big brush (a couple of hundred thousand points under it) most frames are quick and a few take a little longer: the stroke may lag a touch behind a fast mouse, but it never piles up work. Every brush, the mask and symmetry are measured on the test shape by the heavy-mesh check.
- **Undo and redo** of a stroke are near instant: each stroke keeps where its points were.
- **Edges you make sharp** (a deep Crease, say) show soft until you pause for a moment: then the shading is checked once and the drawing is worked out again in the background. Checking after every dab would stall each stroke.
- **Elastic grab with a huge brush** bends the whole shape each dab, which is a lot of work on millions of points: it follows the mouse a few times a second rather than smoothly. Use a smaller brush, or Grab, for big pulls on heavy shapes.
- **Remesh for sculpting** of the test shape to about a million polygons takes a few seconds, in the background with a progress window.

## Settings

None. The app decides on its own what to do in the background (anything from about 50 000 polygons).

## Shortcuts

| Action | Shortcut |
|---|---|
| Add a heavy test shape | **Help → Developer → Add a heavy test shape** (no key) |
| Take it away again | `Ctrl + Z` |

## Tips and common problems

- **Problem:** the shape doesn't appear straight away, and the view says *Preparing a heavy shape for drawing…*. **Why:** its drawing data is being worked out in the background. **Fix:** nothing to do; it appears within a few seconds. You can keep working meanwhile.
- **Problem:** the Attributes panel says *Checking the mesh…*. **Why:** the health check of a heavy shape runs in the background. The numbers below it are from before your last change until it finishes. **Fix:** nothing to do.
- **Problem:** I can't see the edges of a heavy shape. **Why:** from afar they're too dense to draw usefully, so they fade out. **Fix:** zoom in closer to the part you're working on.
- **Tip:** to model a light shape on top of a heavy one, keep the heavy one unselected while you work on the other. Then nothing about it changes, and it costs almost nothing to keep on screen.
- **Problem:** right after I change a heavy shape and pull the view back, it draws slowly for a second. **Why:** its simpler copy for far-away drawing is made again in the background each time the shape changes, a moment after it stops changing; until it's ready the full shape is drawn, which looks the same but takes longer. **Fix:** nothing to do.
- **Tip:** if orbiting a heavy shape feels slow, zoom in on the part you're working on: what's outside the view isn't drawn, so the closer you are, the less there is to draw.
- **Tip:** on a slow computer, turn **Settings → Speed and memory → Smooth outlines** to **Off**: each frame is then less work, for small steps along the outlines of shapes ([Smooth outlines](viewport-display.md#smooth-outlines)).
- **Tip:** if your computer struggles with the test shape, tell the project lead what was slow. How fast the shape is *drawn* depends on your graphics card, which the app's own checks can't measure.

## Related
- [Sculpting](sculpting.md): sculpting the heavy test shape stays smooth (see [Sculpting a heavy shape](#sculpting-a-heavy-shape)), as only the part under the brush is worked out and redrawn, on all the processor's cores; a shape this heavy is made ready to sculpt on another thread, and [Remesh for sculpting](remesh-for-sculpting.md) works in the background with a progress window, asking before it makes more than 3 million polygons

- [Concepts: polygons and triangle count](concepts.md#mesh-basics)
- [The Attributes panel: the Mesh section](attributes.md)
- [Points, Edges and Polygons modes](modes.md)
