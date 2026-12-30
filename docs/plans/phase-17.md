# Phase 17 plan: sculpting, for stylised creators

The working plan for Phase 17 ([decision 0300](../decisions/0300-sculpting-plan.md); the roadmap is in [DESIGN.md](../../DESIGN.md#phase-17--sculpting)). The project lead asked on 2026-11-17 for the sculpting milestones to be added. The only thing already settled was the aim: sculpting **focused on stylised creators** ([decision 0216](../decisions/0216-sculpting-in-alpha-out.md)). The project lead couldn't answer questions that day, so Claude made every choice below, picking the option most 3D programs use that is safe and clashes with nothing. **Each choice is listed with its alternatives under [Choices to review](#choices-to-review)**, to go through together before the first milestone is built.

Update this plan as milestones are built: tick them off here and in the [progress tracker](../PROGRESS.md), and change a milestone's plan when its design changes.

## Choices to review

Each item: the question in plain words, what was chosen, the alternatives, and what changing it later would cost. Until they are reviewed, these are the recommended choices ([decision 0028](../decisions/0028-ask-about-controls.md)); every milestone's pull request says so at the top.

1. **How big is the phase?** Chosen: **two parts, Phase 17a (sculpting the forms) and Phase 17b (detail and the game-asset finish), six milestones each**, each part ending with a gate you try by hand. Alternatives: one phase of twelve (breaks the rule of two to six milestones per phase); three parts of four (more gates, slower). *Cost to change later:* none; it only regroups the same milestones.
2. **When is it built?** **Changed by the project lead on 2026-11-17: now**, straight after and beside scripting (Phase 14), before rigging and animation (Phases 15 and 16), since sculpting needs nothing from them; it builds on the edit layers, the baker, the modifiers and the painter's brushes, which all exist. First chosen: where the roadmap had it, after Phases 15 and 16. *Cost:* none; the plan doesn't depend on its place.
3. **Where does sculpting happen?** Chosen: **a Sculpt mode**, a button in the left palette between Polygons and UV (model, then sculpt, then unwrap, then paint), and a **Sculpt layout** button on the menu bar beside Standard, UV Edit, Paint and Material. Like Paint mode, it has its own brush bar, shelf and keys. Alternatives: sculpt brushes as tools in the Polygons mode (no mode switch, but the keys and the panels clash with modelling); a separate sculpting window. *Cost:* small before milestone 1, large after (the layout, keys and manual are built around a mode).
4. **How is sculpted detail kept?** Chosen: **a Sculpt layer in the object's Edit Layers stack.** It keeps the *result* of sculpting (how far each point has moved, in chunks of points), not every stroke as an edit to replay. Each stroke is one undo step that keeps only the chunks it touched, like a paint stroke keeps only its tiles. Alternatives: record every stroke as an operation and replay them (thousands of strokes over millions of points would make opening a project or changing a lower layer take minutes); sculpt only on a shape with no stack (simplest, but breaks "base settings stay editable", wish W4). *Cost:* very high after milestone 1: it sets the file format, undo and the stack.
5. **How are the moves measured?** Chosen: **along the surface** ("tangent space": out along the way the surface faces, and sideways along it). Changing the shape under the sculpt (a primitive's size, a lower edit layer, a lower detail level) carries the detail along with it, the way 3D programs' detail levels do. Alternative: in the object's own space (simpler; detail stays where it was in space when the shape under it changes, so it tears). *Cost:* high after milestone 1 (the file format and every brush).
6. **How does the surface get more polygons where you need them?** Chosen: **Remesh for sculpting** (an even surface at a size you choose, merging overlapping pieces into one; milestone 17a.5) and **detail levels** (the shape subdivided up to six times, each level sculptable, the lower levels kept; milestone 17b.1). **Not dynamic topology** (polygons added under the brush as you sculpt). Why: stylised work is mostly big clean forms built from blocked-out pieces, which remeshing serves well; detail levels give clean quads to bake from and to make a low-poly from; dynamic topology makes uneven triangles, can't keep detail levels, and is the hardest of the three to make fast and crash-free on millions of polygons. Alternatives: dynamic topology as well (Blender, Nomad Sculpt, ZBrush's Sculptris Pro); detail levels only; remesh only. *Cost:* adding dynamic topology later is one extra milestone of its own; it would wipe an object's detail levels when used, as it does in other programs.
7. **What happens to booleans, the live mirror and modifiers on a shape you sculpt?** They come after the edit layers, so after the sculpt. Chosen: **on entering Sculpt mode, the app asks once per object**: *Bake them in* (recommended: one undo step, then you sculpt exactly what you see) or *Sculpt under them* (they're hidden while you sculpt and come back when you leave). Alternatives: always bake them in; always hide them; sculpt through them (sculpting the mirrored side or a modifier's result and sending the change back down: complicated, and impossible for most modifiers). *Cost:* small.
8. **Brush keys.** Chosen, in Sculpt mode, number keys like Paint mode's: **1** Draw, **2** Clay strips, **3** Inflate, **4** Crease, **5** Flatten, **6** Grab, **7** Snake hook, **8** Trim (planar), **9** Mask (press again: box mask, then lasso mask). **Hold Shift** to smooth with any brush. Every brush is also on the shelf and in the **E** ring. Alternatives: Blender's letters (X draw, C clay strips, I inflate, Shift + C crease, Shift + T flatten, G grab, K snake hook, M mask); ZBrush's B then two letters. *Cost:* small before it's built: one table.
9. **Building up or digging in.** Chosen: **hold Ctrl while stroking to invert** the brush (dig instead of build; Inflate deflates; Mask unmasks), as in Blender and Nomad Sculpt. Note: in Paint mode, Ctrl + left drag sets the flow; sculpting uses it for inverting instead. Alternatives: Alt (ZBrush's; clashes with Alt + mouse navigation, which is on in every scheme); a button only. *Cost:* small.
10. **Brush size and strength.** Chosen: **[** and **]** for size, and **Ctrl + right drag**: sideways for size, up and down for strength, the same gesture as Paint mode's (where up and down is hardness). Alternatives: Blender's F and Shift + F, then move the mouse; ZBrush's Space menu (Space is command search here). *Cost:* small.
11. **Symmetry.** Chosen: **L** turns it on and off, as mirror painting does; **X** (left and right) as standard, across the object's own plane through its pivot, as mirror painting and the live mirror. Several axes at once, and **radial** symmetry (a count of copies round an axis, for flowers, wheels, crowns), in the Sculpt tab. Alternatives: X (ZBrush's key; X is Slit while modelling); buttons only. *Cost:* small.
12. **Masks.** Chosen: the **Mask** brush (**9**), **Ctrl + I** inverts the mask (as it inverts a selection), **Alt + M** clears it (Blender's key; free here), **Ctrl + wheel** grows and shrinks it (as it grows a selection), and Mask from cavity, from a sculpt group and from the edges in the Sculpt menu. With part of a shape masked, **W, R, S** and **T** move, turn and scale the rest with the gizmo, fading through partly masked points. Alternatives: hold Ctrl to paint a mask (ZBrush's; Ctrl is invert here); Ctrl + wheel for detail levels instead (decision 0048 gives Ctrl + wheel to a tool's count, and detail levels are a count of sorts). *Cost:* small.
13. **Changing detail level.** Chosen: **Page Up** and **Page Down** (and the Detail level arrows in the Sculpt tab). Alternatives: D and Shift + D (ZBrush's; D is smoothing in Paint mode, kept so here); Ctrl + wheel (taken by the mask, item 12). *Cost:* small.
14. **Remeshing while sculpting.** Chosen: **Ctrl + R** remeshes for sculpting (Blender's key; free here); the voxel size is in the brush bar, shown on the model as a small grid while you change it. It **bakes** the shape into a new even mesh, one undo step; it is not the Remesh modifier, which stays live and would undo your sculpting each time it ran again. Alternatives: R and drag for the size (R is rotate, a Halberd key); a button only. *Cost:* small.
15. **What are "sculpt groups"?** Chosen: our own plain name, **sculpt groups**, for parts of a sculpt's surface marked with a soft colour (other programs call them face sets or polygroups; the app doesn't copy names). **Shift + H** hides the group under the pointer, **Ctrl + H** shows only that group, **Alt + H** shows everything again: the same keys as hide and isolate elsewhere. Alternatives: other programs' names; separate keys. *Cost:* small (a name and three keys).
16. **Kinds of stroke.** Chosen: **Freehand** (standard), **Line** (press, drag, let go: a straight stroke), and **Drag a stamp** (press where it goes, drag to size and turn one dab: how alphas are stamped). Paint mode's Shift + click for a straight line doesn't come along, because Shift is smoothing here. Alternative: keep Shift + click for lines and put smoothing on a key. *Cost:* small.
17. **How sculpts look.** Chosen: Sculpt mode shows **matcaps** (a lit material picture wrapped on the shape, so forms read clearly): our own, drawn in code (Clay, Red wax, Pale stone, and the app's lit look), with **cavity** shading on and edges off. Alternatives: images from other programs (not allowed: copy behaviour, never assets); only the app's lit look. *Cost:* small.
18. **Alphas.** Chosen: alphas (greyscale pictures a brush stamps or drags) live on the shelf's **Alphas** tab: a set made in code (stones, bark, scales, stitches, rivets, cracks, scallops) and your own PNG pictures, shared with the painter's tips and the material graph's stamps. Alternative: a separate sculpting library. *Cost:* small.
19. **Stylised hard-surface helpers.** Chosen: **Trim** (flattens to the plane under the stroke's start, for chiselled rock, wood and stone), **Polish** (smooths the surface while keeping its edges crisp), **Line flatten** (a line across the view flattens everything on one side onto it, cutting nothing), and **Box cut** and **Lasso cut** (real cuts with the app's booleans, then a remesh). Alternative: the first three only, as nothing is cut. *Cost:* moderate; the cuts are their own part of milestone 17b.2 and could be left out.
20. **From a sculpt to a game model.** Chosen: **Make a low-poly** (a new `_low` object from the sculpt with Decimate's method and a quad tidy, the sculpt renamed `_high`, ready for the baker's name matching), **modelling on the sculpt** (Snap to surface: every modelling tool's points land on the sculpt's surface, the sculpt drawn see-through), and **Automatic quads** last (a quad remesher that lays even quads along the shape's flow), which can be dropped if it proves too hard. Alternatives: decimate only; leave retopology to other programs. *Cost:* Automatic quads is the riskiest milestone of the phase, built last on purpose.
21. **Baking the sculpt.** Chosen: the Bake window gains **From its sculpt**: an object bakes its own sculpted detail onto its shape without it (or a chosen detail level), with no second object or cage to line up, beside the `_low` and `_high` matching that already exists. Alternative: always two objects. *Cost:* small.
22. **Pen pressure.** Chosen: pressure changes **both size and strength**, with curves, as in Paint mode (Wacom through Wintab, other pens through Windows). Alternatives: strength only; size only. *Cost:* trivial (a setting).
23. **How fast, and on what?** Chosen: **brushes run on the processor, on all its cores**, in chunks of points; only the chunks a stroke touches are redrawn, re-indexed and uploaded. Targets on the 3-million-polygon heavy shape are under [Performance plan](#performance-plan); the heavy-mesh check gains sculpting steps. Alternatives: brushes on the graphics card (faster for huge brushes, much harder to keep exact, testable and undoable); a lower bar (1 million polygons). *Cost:* high to switch later.
24. **Colour while sculpting?** Chosen: **no**: the texture painter and vertex colour painting already exist, and sculpt groups give the bake's ID map. Alternative: paint colour on points while sculpting (ZBrush's polypaint, Nomad's painting). *Cost:* additive later (one milestone).
25. **Leaving Sculpt mode.** Chosen: as Paint mode: **Esc** leaves (or cancels a stroke in progress first), the palette button or another layout leaves, and **Tab** stays in the mode. Alternatives: Tab leaves, as in the modelling modes. *Cost:* small.

Added while building milestone 17a.1 ([decision 0304](../decisions/0304-sculpt-mode-and-layers.md)), also to review:

26. **Where a Sculpt layer's data lives.** Chosen: **in the layer's one edit** (`Operation::Sculpt`, a shared handle), so undo, saving, copying objects and the stack's cache work as for every edit. Alternative: a store beside the paint (`Scene::sculpts`, the edit naming a sculpt by id), as this plan first drew it: its own undo, saving and cache handling for nothing gained. *Cost:* moderate (the file format and the command).
27. **What a sculpt keeps to fit itself again.** Chosen: **where the shape's points were when sculpted** (about 12 bytes a point, shared by every stroke, packed in the file), so a primitive given more segments keeps its sculpting by position. Alternative: only the point ids (smaller; a renumbered shape loses its sculpting). *Cost:* moderate (the file format).
28. **Keys 2 to 9 before their brushes exist.** Chosen: **they do nothing in Sculpt mode** (a note says the brushes are coming), rather than switching to the Edges or Polygons mode as elsewhere. Alternative: leave them switching modes until their brushes arrive. *Cost:* trivial.
29. **A press off the sculpted shape.** Chosen: **nothing is sculpted, and a note says to pick another shape in the Objects panel** (the brush owns the left button, as in Paint mode). Alternative: a press on another shape selects it to sculpt (as Blender's Alt + click). *Cost:* small; the next milestone can add it.
30. **Matcaps drawn how.** Chosen: **worked out in the shader** from which way the surface faces on screen (Clay, Red wax, Pale stone, and Lit, the app's usual look), no pictures to load or keep. Alternative: small pictures made at start-up, sampled (needed only for matcaps from files, which aren't planned). *Cost:* small.

Added while building milestone 17a.2 ([decision 0306](../decisions/0306-sculpt-brushes-for-forms.md)), also to review:

31. **What Ctrl does to Grab, Elastic grab and Snake hook.** Chosen: **nothing**: a grab has no opposite, so holding Ctrl by habit changes nothing. Alternatives: Ctrl makes Grab move only along the surface's facing (in and out), or only along the surface (sideways). *Cost:* small.
32. **Picking a brush in the floating brush bar.** Chosen: **a drop-down list** (thirteen buttons would cover a third of the view); the Sculpt tab keeps a button per brush, and the shelf a card per brush. Alternative: buttons for the seven brushes with keys, the rest in a "More" list. *Cost:* trivial.
33. **The tool menu (E) in Sculpt mode.** Chosen: **every brush in its own place**, in the shelf's order: Draw at the top, the brushes that build up at the right, those that level at the bottom, the grabbing ones at the left, Smooth beside Draw; two places kept empty for the Mask and Trim brushes. Alternative: groups (Clay strips and Clay; Flatten, Scrape and Fill; the three grabs) so every brush still to come fits, at the cost of a second click. *Cost:* small (one table), but a place once learnt is muscle memory.
34. **How far Elastic grab reaches, and its rubber.** Chosen: **four times the brush's size**, fading to nothing over the outer half, with rubber that **keeps its volume** (the published method's Poisson's ratio of one half), worked out step by step as the mouse moves. Alternatives: the whole shape (the method's own reach: slow on millions of polygons); a springier rubber that lets the volume change. *Cost:* small (two numbers).
35. **The brushes' pictures.** Chosen: **drawings in code** of the surface seen from the side, dashed before and solid after, with an arrow where the brush pulls, the same on the shelf's cards (in the paint shelf's card and scrolling row) and in the tool menu. Alternative: small renders of a sculpted ball (pictures to make, keep and remake when a brush changes). *Cost:* small.

Added while building milestone 17a.3 ([decision 0308](../decisions/0308-sculpt-pens-strokes-alphas.md)), also to review:

36. **Where your own alphas are kept.** Chosen: **an alpha library of your own**, an `alphas` folder in the app's data folder (beside your scripts), the same in every project; the shelf's **Add…** card copies a picture there as a greyscale PNG, and right-click takes one out. Alternatives: in each project (a file format change, and an alpha added in one project is missing from the next); only while the app is open. *Cost:* small.
37. **Sharing alphas with the painter's tips and the graph's stamps.** Chosen: **not yet**: the painter's tips are drawn in code, not pictures, and a graph's stamps are colour pictures kept in one box, so a shared store would change the painter and the graph in a sculpting milestone. Alphas use the same image reader and limits, and sharing comes with the first painter tip made from a picture. Alternative: one shared picture store now. *Cost:* moderate whenever it is built (a store, its files and undo). **Done for the painter** on 27 December 2026 ([decision 0349](../decisions/0349-better-brushes.md)): brush tips are alphas from the same library. A graph's stamps are still their own.
38. **How an alpha changes a dab.** Chosen: **it multiplies each point's move** by the alpha under it, laid flat on the plane the brush faces, the same for every brush (the grabbing ones take no alpha). Alternative: each brush using the alpha its own way. *Cost:* small.
39. **Which way an alpha's top points.** Chosen: **up the view**, turned by an **Angle**; **Follow the stroke** points it along the stroke instead; a stamp's top points along its drag. Alternatives: always along the stroke; a random turn per dab (a jitter setting). *Cost:* trivial.
40. **Pen pressure in a Line or a stamp.** Chosen: **the pressure at the press**, kept for the whole line or stamp (it is laid again at every move, and would otherwise change under you). Alternative: the pressure now. *Cost:* trivial.
41. **Strokes and smoothing for the grabbing brushes.** Chosen: **Grab, Elastic grab and Snake hook always stroke freehand, without smoothing or an alpha**: they hold the surface under the mouse. Alternative: Line and smoothing for Snake hook too (a straight horn). *Cost:* small.

Added while building milestone 17a.4 ([decision 0310](../decisions/0310-sculpt-symmetry-and-masks.md)), also to review:

42. **Where the mask is kept.** Chosen: **in the Sculpt layer's sculpt**, beside the moves, in the same chunks (one byte a point), so each mask change is one undo step, saved with the sculpt (file format 114) and fitted to a changed shape by position like the moves; masking a shape with no Sculpt layer adds one. Alternative: a separate store per object (its own undo, saving and fitting). *Cost:* moderate (the file format).
43. **How the copies of a symmetric dab are put together.** Chosen: **each copy worked out from the shape as it was before the dab, the moves added**, so a symmetric shape stays exactly symmetric even where copies overlap on the middle line. Alternative: each copy applied after the last (simpler; drifts on the middle line). *Cost:* small.
44. **What the box and lasso masks catch.** Chosen: **every point inside the outline, right through the shape** (the back too), as other programs do as standard. Alternative: only the points seen from the view. *Cost:* small.
45. **The Sculpt menu.** Chosen: **a Sculpt menu in the menu bar, shown only in Sculpt mode** (after UV), holding symmetry and the mask's actions; they are also in the Sculpt tab and command search. Alternatives: always shown; the entries in the Mesh menu. *Cost:* trivial.
46. **How thick a shape made from the mask is.** Chosen: **a Thickness setting in the Sculpt tab's Mask section, 1 cm as standard** (the Shell modifier's), the new shape placed where the sculpt is with its materials. Alternative: a share of the shape's size. *Cost:* trivial.
47. **The gizmo with a mask.** Chosen: **at the unmasked part's middle (each point counted by how free it is), on the object's own axes**, whenever anything is masked; with nothing masked it moves the object as elsewhere. Alternatives: the world's axes; the gizmo only with the Mask brush chosen. *Cost:* small.

Added while making Sculpt mode look like Paint mode, the project lead's request between 17a.4 and 17a.5 ([decision 0311](../decisions/0311-sculpt-mode-looks-like-paint-mode.md)); the project lead chose the four points, these details are Claude's, also to review:

48. **The grid while sculpting.** Chosen: **the Paint page's Grid switch**, one remembered switch in the Show list for both plain pages (off as standard). Alternative: a switch of its own for each page. *Cost:* trivial.
49. **The tool row's buttons.** Chosen: **Select (Q), Move (W), Rotate (R), Scale (S), a line, then the eight brushes with a number key** (Draw, Clay strips, Inflate, Crease, Flatten, Grab, Snake hook, Mask); the others stay on the shelf, in the bar's brush list and in E. Alternatives: every brush (fourteen buttons, too wide for a laptop's view); no select arrow. *Cost:* trivial.
50. **Q in Sculpt mode.** Chosen: **the select arrow, as in Paint mode**: clicks select (another shape can be picked to sculpt, which answers part of choice 29) and nothing is sculpted; a brush's key or button picks the brush up again. Before, Q only brought the brush back after W, R or S. Alternative: keep Q as it was, with no select arrow. *Cost:* small.
51. **The Look and Show lists while sculpting.** Chosen: the **Look** button names the matcap and lists **Clay, Red wax, Pale stone and Lit** (where Paint lists its previews); the **Show** list's **Cavity** is the sculpt's own (the Sculpt tab's), and it has **no Edges** entry, since sculpts are drawn without edges. Alternatives: matcaps only in the Sculpt tab; an Edges switch that works while sculpting. *Cost:* trivial.
52. **The brush bar's groups.** Chosen: Paint's three (**the brush** as a button with its picture and a list of every brush; **Size, Strength, Spacing**; switches for **Symmetry** with its axes, the **pen** on size and strength together, and **smoothing**), and a fourth with **Falloff, Stroke and Alpha**, which goes to a second row when the view is narrow (most screens). The Sculpt tab leaves out the number bars while the bar shows, as the Paint tab does. Alternative: Falloff, Stroke and Alpha only in the Sculpt tab, so the bar is one row. *Cost:* trivial.
53. **The Sculpt tab's sections.** Chosen: **Brush** open (the falloff on its right), then **Stroke and alpha**, **Symmetry**, **Mask**, **Pen and smoothing**, **Look** and **Keys for sculpting**, closed to start with, each saying what's set inside. Alternatives: Symmetry open too (it's used often); everything open. *Cost:* trivial.
54. **Sculpt layouts saved before.** Chosen: **opened once in the new arrangement** (a saved layout with Edit layers still under the Sculpt tab), as old Paint layouts were; one in the new arrangement, however you changed it, is kept. Alternative: keep every saved layout as it was. *Cost:* trivial.
55. **The modifiers palette while sculpting.** Chosen: **it steps aside**, as on the Paint page (modifiers are still in the Mesh menu and command search, and work after the sculpt). Alternative: keep it beside Attributes. *Cost:* trivial.

Added while building milestone 17a.5 ([decision 0312](../decisions/0312-remesh-for-sculpting.md)), also to review:

56. **Keep sculpt groups before there are groups.** Chosen: **built into the remesher** (a label per polygon carried to the new polygons from the nearest), **its switch shown only once sculpt groups exist** (17b.3). Alternative: a switch now that does nothing yet. *Cost:* trivial.
57. **Where the remesh's settings are.** Chosen: the **Voxel size** and a **Remesh** button on the brush bar (the button amber when the result would be heavy, about how many polygons in its hint); the voxel size, **Keep detail** and **Fix holes** (both on) and the estimate in a new **Remesh** section of the Sculpt tab, closed to start with. Alternative: everything on the bar (wider). *Cost:* trivial.
58. **What the voxel size is measured in.** Chosen: **the world's centimetres, 2 cm as standard** (the Remesh modifier's), from 0.05 to 50 cm, so the grid shown and the size typed agree whatever the object's scale. Alternatives: the shape's own centimetres; a share of the shape's size (the same look on a pebble and a cliff, but a number that means nothing on its own). *Cost:* trivial.
59. **Heavy results.** Chosen: **a question past 3 million polygons** (Remesh anyway, Don't remesh) and **a refusal past 8 million**, worked out before it starts with the smallest voxel size that fits. Alternatives: only a warning in the bar; a higher limit (memory on an ordinary computer runs short past about 10 million). *Cost:* trivial (two numbers).
60. **UVs after a remesh.** Chosen: **none**: the Remesh modifier's box projection overlaps, so it is no use for painting or baking, and a sculpt's UVs belong on its low-poly. Alternative: the box projection, as the modifier. *Cost:* trivial.
61. **What a remesh bakes.** Chosen: **the object's edit layers** (the sculpt and the edits under it) become the new base, a plain mesh, with a fresh, empty Sculpt layer on top; its booleans, live mirror and modifiers stay on the object, after the sculpt, as before; a primitive's settings go. Alternative: bake the modifiers in too. *Cost:* small.
62. **Merging other shapes.** Chosen: **as Join does**: the other selected shapes, each with its edits worked out (not its modifiers), join the shape being sculpted, their materials by name; they are deleted, anything inside them taking their place; one undo step with the remesh. Alternatives: their modifiers baked in too; kept but hidden. *Cost:* small.
63. **The voxel grid on the shape.** Chosen: **8 × 8 squares of the voxel size, where the middle of the view meets the shape**, facing out of it, for a second and a half after the size changes. Alternatives: under the mouse (it is over the bar while you change the size); over the whole shape (busy on a big one). *Cost:* trivial.
64. **While it runs.** Chosen: **in the background** with a small window at the bottom of the view (how far, Cancel, Esc); strokes and the mask's actions wait with a note; if a shape changes before it ends (an undo), the result is dropped with a note to press Ctrl + R again. Alternative: the window waits until it's done (simple, but a freeze of seconds on a heavy shape). *Cost:* small.

Added while building milestone 17a.6 ([decision 0313](../decisions/0313-sculpting-speed.md)), also to review:

65. **A heavy shape's shading while you sculpt it.** Chosen: **checked once the shape stays still for 0.3 s**: while a stroke runs, the drawing follows the moved points with the shading it had, and only when you pause does it check whether an edge turned sharp or soft (rebuilding the drawing in the background if so). Before, it checked after every dab (about half a second each on a heavy shape) and kept rebuilding the whole drawing during the stroke. Alternative: draw sculpts smooth while sculpting (no check at all; a crisp edge you made shows soft until you leave Sculpt mode). *Cost:* trivial.
66. **Elastic grab with a very big brush.** Chosen: **its reach stays four brush sizes (choice 34), and when a frame's dabs run out of time it dabs once a frame, straight to the mouse**: on the heavy shape with the whole ball in reach it moves at a few frames a second rather than freezing. Alternative: a smaller reach (quicker, but less of the shape bends with it). *Cost:* trivial.
67. **What undo keeps for a stroke.** Chosen: **where the stroke's points were and where it left them, beside its moves** (about 28 bytes a point moved, counted in the undo memory budget), so undoing and redoing a big stroke is instant instead of about a tenth of a second. Alternative: only the moves, working the points out again on undo (less memory, slower undo). *Cost:* trivial.
68. **The brush bar's polygon estimate for Remesh while sculpting a heavy shape.** Chosen: **worked out again only after the shape has stayed the same for a second**, the last estimate shown meanwhile. Before, it was worked out after every stroke on another thread, taking a core from the next stroke. Alternative: worked out only when the Remesh section or button is used. *Cost:* trivial.

## What the project lead asked for

- **Sculpting focused on stylised creators** (2026-10-29, decision 0216): the big, clean, readable forms of hand-painted games, chiselled rocks and planks, chunky characters and creatures, mushrooms, trees, props.
- **The sculpting milestones added** (2026-11-17), with every choice recorded for review.
- **Brushes that feel like the paint brushes:** pen pressure, falloff, the shelf, symmetry.

## What a stylised artist can do at the end

After **Phase 17a**:

- Block out a creature, a tree stump or a rock from the app's primitives (or any model), **remesh** them into one even surface, and sculpt it.
- Sculpt with a calm set of brushes: **Draw, Clay strips, Clay, Inflate, Crease, Pinch, Flatten, Scrape, Fill, Smooth, Grab, Elastic grab, Snake hook**, with pen pressure, falloff, alphas and three kinds of stroke.
- Sculpt one side and see both (**symmetry**, radial too), **mask** areas to protect them, and move, turn or scale the unmasked part with the gizmo.
- Undo every stroke, save and reopen, and keep the shape's base settings and edit layers under the sculpt.
- Stay smooth on a sculpt of 3 million polygons.

After **Phase 17b**:

- Add **detail levels** and move between them; a big change on a low level carries the fine detail along.
- Use the stylised hard-surface helpers: **Trim**, **Polish**, **Line flatten**, **Box cut** and **Lasso cut**.
- Split a sculpt into **sculpt groups** to hide, isolate, mask and polish by.
- Turn the sculpt into a game model: **Make a low-poly**, model on the sculpt with **Snap to surface**, or let **Automatic quads** lay out a quad mesh; unwrap it (the existing tools); **bake** the sculpt's detail onto it (normal, occlusion, curvature, ID from the sculpt groups); paint it in the app; export it to Godot.

## Research behind the choices

How stylised game artists sculpt, from ZBrush, Blender, Nomad Sculpt and 3D-Coat workflows and tutorials (sources at the end):

- **The usual order:** block out the silhouette with simple shapes; merge them into one surface with a voxel remesh (ZBrush's DynaMesh, Blender's voxel remesh, Nomad's voxel remesher); sculpt the big forms; then polish and add detail; then make a low-poly (retopology or decimation) and bake the sculpt onto it.
- **The brushes they use most:** clay build-up and clay strips for forms, move (grab) for the silhouette, smooth all the time (Shift in every program), inflate and crease or pinch for folds and sharp edges, flatten, trim and polish for the planar, chiselled look of stylised rocks, wood and armour, and the mask for separating parts.
- **The three ways to get polygons:** dynamic topology (polygons added under the brush: great for loose sketching, but uneven triangles that must be remeshed after); voxel remesh (an even surface, merging pieces, losing the detail levels); detail levels (subdivision levels, the classic way for detail and the cleanest for baking). Nomad's manual and Blender's community both describe dynamic topology as a block-out tool to follow with a remesh, and detail levels as the most capable way for finished detail.
- **What beginners trip over:** brushes too strong, too many brushes, not knowing when to remesh, losing symmetry, and a sculpt too heavy to bake. The plan answers with a small numbered set, plain "What does this do?" notes on every brush, a warning when the remesh size would make a shape too heavy, and the finish built in.

## Architecture

### Crates

- **`sculpt`** (new, core layer 1, no UI or GPU; depends on `mesh`, `glam` and `words`): the sculpt layer's data (point moves, the mask and sculpt groups, in chunks), the brushes as plain functions (a dab in, the changed chunks out), symmetry, detail levels, Remesh for sculpting (through `mesh::remesh`), the trims and cuts (through `booleans`), and the finish's helpers. Everything testable without a window.
- **`scene`** holds the sculpt layers (`Scene::sculpts`, keyed by a sculpt ID that a stack entry names) and the commands that change them, so undo, saving, the stack and scripting work as for everything else.
- **`fileio`** saves them (a file format bump in milestone 17a.1; chunks compressed with zstd, untouched chunks skipped; limits through `crate::limits`; a fuzz test for the reader).
- **`render`** draws sculpts: matcaps, cavity, the mask and sculpt groups as tints, and uploads only changed chunks.
- **`ui`** holds Sculpt mode, its layout, the brush bar (shared with Paint), the shelf's Brushes and Alphas tabs, the Sculpt tab in Attributes and the Sculpt menu.
- **`bake`** gains *From its sculpt* (milestone 17b.5).

The `layer-check` keeps the direction: `sculpt` knows nothing of the scene, the scene nothing of the GPU.

### The data model

An object's stack today is *base → layer 1 → layer 2 → …*, each layer a list of recorded edits ([decision 0006](../decisions/0006-base-plus-operation-stack.md)). A **Sculpt layer** is a layer with one entry, `Operation::Sculpt { sculpt }`, which holds the sculpt itself (choice 26; this plan first drew it beside the paint, as below, by id):

```text
Object
 ├─ Base
 └─ Stack: [Layer]
      Layer "Edits"          (ordinary edits)
      Layer "Sculpt 1"       → Operation::Sculpt { sculpt: 7 }
      Layer "Edits 2"        (edits made after sculpting)
Scene::sculpts: { 7 → Sculpt }

Sculpt
 ├─ made_for: the shape it was sculpted on (point count, point IDs, a few anchors)
 ├─ levels: [Level]          level 0 = the shape coming in; 1..=6 subdivided
 │    Level { moves: chunks of Vec3 (along the surface), 16 384 points each, Arc-shared }
 ├─ mask:   chunks of u8 per point of the finest level (0 free … 255 masked)
 ├─ groups: a u16 per polygon of the finest level (0 = none)
 └─ shown_level, settings (symmetry, remesh size …)
```

- **Evaluating a Sculpt layer:** take the shape coming in; add level 0's moves; subdivide once and add level 1's moves; and so on up to the level shown (or, for export and baking, the level chosen there). Each move is measured along the surface: out along the point's normal, and sideways along a direction fixed by its first edge. So a change below (a primitive's size, a lower layer, a lower detail level) carries the sculpted detail with it.
- **Sculpting a level** changes only that level's moves. Higher levels keep theirs, and since they are measured along the surface, they ride on the change.
- **When the shape coming in changes its points** (a lower edit adds polygons), the sculpt finds its place again by position, like edits do ([decision 0032](../decisions/0032-edits-find-their-points-again.md)): each new point takes the moves of the nearest place on the old surface, and the layer shows a warning badge ("The sculpt was fitted to a changed shape"). Nothing is thrown away; undo brings the old shape back exactly.
- **Remesh for sculpting** collapses the stack up to and including the sculpt into a new even base, and starts a fresh Sculpt layer on it: one undo step, the old base and stack kept in the step (shared, not copied).
- **Undo:** a stroke is one `scene::Command` holding the chunks it touched, before and after (`Arc`), exactly as a paint stroke holds its tiles. Memory is counted in `scene::memory`.
- **Saving:** the sculpt's chunks, compressed, in the project. A level whose moves are all zero (a fresh subdivision) is saved as nothing.
- **Scripting (Phase 14):** sculpting commands are named commands taking plain data, like every other, so a script could smooth a sculpt or remesh it. Single strokes are not replayable edits (item 4 above).

### While a stroke runs

1. The interface thread holds a **live sculpt**: the shape coming into the Sculpt layer (cached, as every layer's input is), the shown level's positions, normals and spatial index, all in chunks.
2. Each dab: find the points in reach through the spatial index (the BVH that picking uses, [decision 0035](../decisions/0035-heavy-meshes.md)), work out their moves in parallel across the processor's cores (`mesh::parallel`), and mark their chunks changed. Symmetry repeats the dab reflected (and turned, for radial).
3. Once per frame: recompute the normals of the changed chunks and one ring around them, refit the spatial index's boxes around them (no rebuild), and upload the changed chunks' vertices to the GPU.
4. On release: the stroke becomes a command (its chunks before and after). Nothing above the sculpt is re-evaluated until you leave Sculpt mode or stop for a moment (choice 7: what's above is baked in or hidden while sculpting).

### Drawing sculpts

- **Matcaps** (choice 17): a fragment shader looks the surface normal up in a small matcap picture generated in code when the app starts. Cavity shading darkens creases from the curvature.
- **The mask** shows as a darker grey over the matcap, **sculpt groups** as soft colours (a switch in the Sculpt tab).
- **Chunks:** the sculpt's vertex buffer is split into chunks of 16 384 points matching the sculpt's, so a stroke uploads only what it touched (`queue.write_buffer` per chunk). Edges are off as standard in Sculpt mode; when switched on, dense wireframes fade as they already do.
- The brush draws a circle on the surface, turned to face along it, with an inner ring for its falloff, and the reflected circle where symmetry sends the dab (as mirror painting's dashed circle).

## Performance plan

Sculpting is where heavy meshes stop being a safeguard and become ordinary use: a stylised sculpt is easily a million polygons, and sometimes three. The targets are measured on the heavy test shape (Help → Add a heavy test shape, 3 million polygons) on ordinary hardware, as the rest of [DESIGN.md §4.8](../../DESIGN.md#48-performance-and-robustness-w11):

| What | Game-sized sculpt (up to 500 000 polygons) | 3 million polygons |
|---|---|---|
| A stroke with a brush covering 20 000 points | 60 fps | 60 fps |
| A stroke with a brush covering 200 000 points | 60 fps | no visible stutter (30 fps or better) |
| Smooth, Grab and Snake hook | as above | as above |
| Undo or redo a stroke | instant | under 50 ms |
| Memory per stroke | the touched chunks, twice | the touched chunks, twice; never the whole mesh |
| Remesh for sculpting to 1 million polygons | under 2 s, in the background | under 5 s, in the background, with progress |
| Changing detail level | instant | under 1 s (the levels are kept) |
| Masking, hiding a group | instant | under 50 ms |
| Saving and opening | instant | a few seconds, never a freeze |
| Memory held by the sculpt | small | about 50 MB for moves, mask and groups, plus the mesh |

How:

- **Chunks of 16 384 points** everywhere (moves, mask, normals, GPU buffer, undo), so every cost scales with what a stroke touches, never with the whole shape.
- **All cores** for dabs and normals through `mesh::parallel` (the same threads as the heavy-mesh work; no new dependency).
- **Refit, don't rebuild** the spatial index while sculpting; rebuild in the background after a remesh or a level change.
- **Spacing:** dabs every tenth of the brush's size along the stroke (a setting), merged per frame, so a fast stroke doesn't pile up work.
- **The heavy-mesh check gains sculpting steps** in milestone 17a.6: a stroke with a small and a big brush, Smooth, Grab, undo, mask, remesh, save and open. They run at the end of each part (17a and 17b) and when the project lead asks ([decision 0033](../decisions/0033-heavy-mesh-safeguard.md)). Every milestone on a performance path adds its own small benchmark.

## Brushes

All brushes share the brush bar's settings, as the paint brushes do: **Size** (on screen, or in centimetres on the surface: Paint's *Size space*), **Strength**, **Falloff** (a curve, with presets: smooth, sharp, flat, spike), **Spacing**, the **alpha**, **pen** (pressure to size and strength, with curves) and **smoothing** (the lazy mouse, **D**). Each brush has a "What does this do?" note on the shelf, and keeps its own size and strength. **Ctrl** inverts while stroking; **Shift** smooths.

| Brush | Key | What it does | Milestone |
|---|---|---|---|
| **Draw** | 1 | Pushes the surface out (Ctrl: in) along its average facing | 17a.1 |
| **Smooth** | hold Shift | Evens the surface out: bumps go, the shape's flow stays | 17a.1 |
| **Clay strips** | 2 | Lays square-edged strips of clay on a plane under the brush, filling hollows first: the main form-builder | 17a.2 |
| **Clay** | shelf | The same, round and softer | 17a.2 |
| **Inflate** | 3 | Swells the surface out along each point's own facing (Ctrl: deflates) | 17a.2 |
| **Crease** | 4 | Cuts a sharp groove and pinches its sides in (Ctrl: a sharp ridge) | 17a.2 |
| **Pinch** | shelf | Pulls points towards the brush's middle, sharpening an edge | 17a.2 |
| **Flatten** | 5 | Flattens towards the average plane under the brush | 17a.2 |
| **Scrape** / **Fill** | shelf | Flatten only the bumps / only the hollows | 17a.2 |
| **Grab** | 6 | Moves a lump of the surface with the mouse, for the silhouette | 17a.2 |
| **Elastic grab** | shelf | Grab that bends the shape around the lump like rubber, for big pose and proportion changes (regularised Kelvinlets, a published method) | 17a.2 |
| **Snake hook** | 7 | Pulls out horns, tentacles, tufts and branches along the stroke | 17a.2 |
| **Mask** | 9 | Paints a mask; press 9 again for the box mask, then the lasso mask | 17a.4 |
| **Trim** | 8 | Flattens to the plane under where the stroke started, cutting chiselled facets | 17b.2 |
| **Polish** | shelf | Smooths and flattens while keeping edges crisp | 17b.2 |
| **Line flatten** | shelf | Draw a line across the view: everything on one side is flattened onto it | 17b.2 |
| **Box cut** / **Lasso cut** | shelf | Cut the shape away along a box or a lasso drawn on the view (a boolean, then a remesh) | 17b.2 |
| **Group** | shelf | Paints a new sculpt group | 17b.3 |
| **Relax** | shelf | Slides points along the surface to even out stretched polygons, without changing the shape | 17b.1 |

## Topology approach

(Choice 6.) **Remesh for sculpting** (17a.5) uses the app's own voxel remesher (surface nets on a distance grid, [decision 0142](../decisions/0142-modifier-stack-and-remesh.md)), made fast enough for millions of polygons with a sparse grid and all cores. Its settings: **Voxel size** (the brush bar; shown as a grid on the model while changed; a warning above 3 million polygons), **Keep detail** (the new surface is fitted to the old one's sculpted detail, on as standard), **Keep sculpt groups** and **Fix holes** (open shapes are closed first). Overlapping pieces become one surface: block out with primitives, select them, Ctrl + R.

**Detail levels** (17b.1) use the app's Subdivide (Catmull–Clark, with creases, [decision 0143](../decisions/0143-subdivide-and-creases.md)): **Add a level** (up to six; a warning when the next would pass 3 million polygons), **Page Up** and **Page Down** to move between levels, **Delete higher levels**, **Delete lower levels** (the finest becomes level 0), and **Rebuild lower levels** (works out lower levels for a shape that came from a remesh). Export and baking choose a level.

## Masking

- The mask is a value per point (0 free to 255 fully masked), blended through the brush's falloff, shown darker. Masked points don't move under any brush, including the gizmo.
- **Mask brush (9):** paint (Ctrl: unmask), **box** and **lasso** (9 again, as Q cycles the select tools). **Ctrl + I** invert, **Alt + M** clear, **Ctrl + wheel** grow and shrink (by one ring of points), and **Sharpen** and **Soften** mask in the Sculpt menu.
- **Mask from:** cavity (the creases), the edges (the boundary of an open shape), a sculpt group, the facing (up, down or towards the view).
- **Make a shape from the mask:** the masked part becomes a new object with a thickness (armour plates, belts, clothing from the body; the app's Shell). This is the stylised artist's "extract".
- With a mask, **W**, **R**, **S** and **T** show the gizmo at the unmasked part's middle; dragging moves, turns or scales it, partly masked points following partly.

## Symmetry

- **L** on and off; **X**, **Y** and **Z** axes in the Sculpt tab, several at once (X as standard), across the object's own planes through its pivot, as mirror painting ([decision 0187](../decisions/0187-mirror-painting.md)) and the live mirror.
- **Radial:** a count (2 to 64) of copies round a chosen axis.
- **Make symmetrical:** copies one side's sculpting onto the other (X+ to X−, and the other way), for a sculpt that drifted. Needs the shape to be symmetrical in position; it says so in plain words when it isn't.
- Each symmetric dab is part of the same stroke: one undo step.

## The finish: from a sculpt to a game model

1. **Make a low-poly** (17b.4): a new object `name_low` from the sculpt, by Decimate's method ([decision 0145](../decisions/0145-decimate.md)) to a triangle budget, then Quadify ([decision 0150](../decisions/0150-quadify.md)) to tidy it into quads where it can, keeping sculpt group borders. The sculpt is renamed `name_high`, so the baker's name matching ([decision 0251](../decisions/0251-high-to-low.md)) pairs them with nothing more to do.
2. **Model on the sculpt** (17b.4): **Snap to surface** in the snapping list. Every modelling tool's points (moves, extrudes, new polygons, loop cuts) land on the chosen target's surface, the target drawn see-through behind the shape you build. Shrinkwrap ([decision 0147](../decisions/0147-curve-deform-and-shrinkwrap.md)) keeps the result on the surface later.
3. **Automatic quads** (17b.6): a quad remesher that follows the shape's flow (field-aligned, after the published Instant Meshes method; our own code), to a target polygon count, guided by sculpt groups and creases. Built last, and dropped if it can't be made robust.
4. **Bake** (17b.5): the existing baker, plus **From its sculpt** (choice 21), and an **ID map from sculpt groups**. "Bake check" ([its page](../manual/bake-check.md)) warns when the low-poly misses parts of the sculpt.
5. **Unwrap and paint** with the existing tools; **export** with the existing pipeline.

## The manual's needs

New pages, each in the shape of `docs/manual/_template.md`, for someone rusty at 3D:

- **Sculpting** (17a.1): what sculpting is and when to sculpt rather than model; the Sculpt mode and layout; your first sculpt; Sculpt layers and undo.
- **Sculpt brushes** (17a.2, grown in 17a.3 and 17b.2): every brush with a picture, what it's for, and the keys; strokes, alphas and pens (17a.3).
- **Symmetry and masks while sculpting** (17a.4).
- **Remesh for sculpting** (17a.5), linked from the Remesh modifier's page explaining the difference.
- **Detail levels** (17b.1), **Stylised hard edges** (17b.2), **Sculpt groups** (17b.3).
- **From a sculpt to a game model** (17b.4 to 17b.6): low-poly, modelling on the sculpt, automatic quads, baking.
- **Concepts** gains: sculpting, brush strength and falloff, alpha, matcap, voxel remesh, detail levels, mask (sculpting), sculpt group, dynamic topology (and why the app doesn't use it), retopology, high-poly and low-poly.
- **Keyboard shortcuts:** a new colour for Sculpt mode's keys in the Keys window, and its rows.
- **Heavy shapes:** sculpting on millions of polygons and what to expect.

## Milestones

Each milestone is one pull request, with its own decision record, tests, manual pages, CHANGELOG lines and test steps for the project lead. Controls are the recommended choices above until reviewed. "Heavy numbers" are measured on the 3-million-polygon shape.

### Phase 17a: sculpting the forms

**17a.1 Sculpt mode, Sculpt layers, Draw and Smooth.**
- The `sculpt` crate; `Operation::Sculpt` and `Scene::sculpts`; the Sculpt layer in the Edit Layers panel; the file format bump with the sculpt's chunks; the live sculpt and chunked drawing; matcaps and cavity.
- Sculpt mode and the Sculpt layout (the brush bar on top, the shelf below, Objects and Attributes with a Sculpt tab on the right); the question about booleans, mirror and modifiers (choice 7).
- **Draw** and **Smooth**, with size, strength, falloff and spacing; undo per stroke.
- *Controls:* the Sculpt palette and layout buttons; **1** Draw; **hold Shift** smooth; **Ctrl** while stroking inverts; **[ ]** size; **Ctrl + right drag** size and strength; **Esc** leaves.
- *Tests:* a dab moves only points in reach, by the falloff (normal); a dab at the shape's edge and on a one-polygon shape (edge); a sculpt naming a missing sculpt ID gives a warning, not a crash (failure); save and open gives the same points exactly (round trip); fuzzed sculpt chunks in a project file (fuzz); a lower layer changing its points fits the sculpt again with a badge (regression of the stack's promise); undo and redo restore exact positions; a benchmark for a dab on 1 million points.
- *Heavy numbers:* a stroke with 20 000 and 200 000 points in reach; undo; save and open with a sculpt.

**17a.2 The brush set for forms.**
- **Clay strips, Clay, Inflate, Crease, Pinch, Flatten, Scrape, Fill, Grab, Elastic grab, Snake hook**; the shelf's **Brushes** tab with pictures and "What does this do?"; the **E** ring of brushes.
- *Controls:* **2** Clay strips, **3** Inflate, **4** Crease, **5** Flatten, **6** Grab, **7** Snake hook; the rest on the shelf and in **E**.
- *Tests:* per brush, its effect on a flat grid against a known result (normal), with Ctrl (inverted), at zero strength (nothing), with a brush bigger than the shape (edge); Grab and Snake hook follow the mouse in every view, including flat views (drags follow the pull, [decision 0039](../decisions/0039-drags-follow-the-pull.md)); Elastic grab keeps volume within a tolerance; a benchmark per brush.
- *Heavy numbers:* Grab, Snake hook and Clay strips with a big brush.

**17a.3 Pens, strokes and alphas.**
- Pen pressure to size and strength with curves (the painter's pen code); smoothing (the lazy mouse); **Freehand**, **Line** and **Drag a stamp**; the shelf's **Alphas** tab (the set made in code, your own PNGs, shared with the painter's tips and the graph's stamps); alpha angle (follow the stroke or fixed).
- *Controls:* **D** smoothing on and off; Drag a stamp: press, drag to size and turn.
- *Tests:* pressure curves map as drawn (normal, edge at 0 and 1); a broken or huge PNG alpha is refused with a plain message (failure, fuzz the reader); Line strokes are straight in object space; a stamp's result matches its alpha (normal).
- *Heavy numbers:* a stamp of a 1024-pixel alpha with 200 000 points in reach.

**17a.4 Symmetry and masks.**
- Symmetry: **L**, axes, radial, Make symmetrical, the reflected brush circle.
- Masks: the Mask brush, box and lasso, invert, clear, grow and shrink, sharpen and soften, mask from cavity, edges and facing; the gizmo moving the unmasked part; Make a shape from the mask.
- *Controls:* **L**; **9** Mask (again: box, lasso); **Ctrl + I**; **Alt + M**; **Ctrl + wheel**; **W, R, S, T** with a mask.
- *Tests:* a mirrored stroke on a symmetric shape gives a symmetric result (normal); a shape that isn't symmetric still mirrors in space, and Make symmetrical explains why it can't (failure); radial counts 2 and 64 (edge); a fully masked shape doesn't move under any brush or the gizmo (normal); grow then shrink returns the mask (round trip); undo of mask changes.
- *Heavy numbers:* a symmetric stroke (twice the dabs); invert and grow the mask; the gizmo moving the unmasked half.

**17a.5 Remesh for sculpting.**
- **Ctrl + R** and the Sculpt menu's Remesh; Voxel size with the grid preview and the heavy warning; Keep detail; Keep sculpt groups (ready for 17b.3); Fix holes; several selected shapes merged into one; in the background with progress; one undo step.
- The remesher made faster: a sparse grid, all cores.
- *Controls:* **Ctrl + R**; Voxel size in the brush bar.
- *Tests:* overlapping primitives become one closed surface (normal); a tiny voxel size is refused before it runs out of memory, with the polygon count it would make (failure); an open shape is closed first (edge); Keep detail keeps a sculpted bump within a voxel (normal); undo returns the old stack exactly (round trip); a benchmark for remeshing to 1 million polygons.
- *Heavy numbers:* remeshing a 3-million-polygon sculpt to 1 million, and to 3 million.

**17a.6 Speed: 3 million polygons stay smooth.**
- Measure every brush, mask and remesh against the targets; fix what misses them; the heavy-mesh check's sculpting steps; memory per stroke counted in the undo budget.
- *Tests:* the heavy-mesh check (on request and at the gate); benchmarks for dab, normals, refit and upload; a long session (1 000 strokes) stays within the undo memory budget.
- *Heavy numbers:* the whole table under Performance plan, in the pull request.

#### What milestone 1 built

([decision 0304](../decisions/0304-sculpt-mode-and-layers.md), pull request in the [history](../PROGRESS.md#history).)

- **`sculpt` crate:** `Sculpt` (structure, places, `Moves` in chunks of 16 384 shared between copies; `apply`, `fitted_to` by position through a grid, `memory_apart`), `frames::frame` (area-weighted facing and a direction towards the first neighbour), `brush` (Draw, Smooth, four falloffs, `BrushSettings` per brush), `tree::FaceTree` (Morton-ordered boxes round polygons, `refit` round moved ones with marks, `ray_hit`, `near`), `LiveSculpt` (`dab` on every core above 16 384 points, `finish` setting the shape to exactly what evaluating gives, `cancel`, `follow` chunk by chunk). Levels, mask and groups aren't in the data yet: each later milestone adds its own to the file format.
- **Scene:** `Operation::Sculpt`, `Layer::sculpt`/`is_sculpt`, `Stack::sculpt_layer` and `next_sculpt_name` ("Sculpt", "Sculpt 2"), `recording_layer` skipping a Sculpt layer on top, `Command::Sculpt`, Merge down refused, `Scene::sculpt_target` and `prime_sculpt` (the cache takes the stroke's shape), undo memory counting only chunks one side has.
- **Files:** format 112 (`fileio::project::v112`), a fuzz test and the 112 sample.
- **Drawing:** `SurfaceDraw::Matcap` (shader mode 6), cavity on and edges off in Sculpt mode, the live shape shown during a stroke through `DrawingCache::show_live` (only moved points uploaded).
- **Interface:** `Mode::Sculpt` (palette between Polygons and UV), `LayoutChoice::Sculpt` and `layout::sculpt_layout` (saved between sessions), `Panel::Sculpt`, the shelf's brush cards, the floating brush bar (`sculpt_tab`), `workbench::sculpting` (the live sculpt, a heavy shape made ready on another thread, strokes with spacing and a time budget per frame, the question about booleans, mirror and modifiers), the keys list's Sculpt mode chip. The brush circle is still drawn on screen; size is on screen only; pressure arrives with 17a.3.
- **Heavy numbers:** `heavy_sculpt_check` in `tools/heavy/heavy-check.sh` (strokes with about 20 000 and 200 000 points in reach on the heavy test shape, undo, save and open with a sculpt). On two cores: ready to sculpt in about 1.1 s in the background; a 20 000-point stroke 5 ms a frame (8 ms at most); a 200 000-point stroke 12 ms a frame on average with one frame of 71 ms (its first move); Smooth 4 ms (24 ms at most); undo of a big stroke 98 ms, redo 49 ms; saving 2.9 s and opening 2.0 s; 81 MB of undo memory over three strokes. **Left for 17a.6:** that first frame and undo (target 50 ms; keeping the stroke's earlier places with its step would make undo instant).

#### What milestone 2 built

([decision 0306](../decisions/0306-sculpt-brushes-for-forms.md), pull request in the [history](../PROGRESS.md#history).)

- **`sculpt` crate:** `BrushKind` has all thirteen brushes (`grabs` for Grab, Elastic grab and Snake hook), each with `BrushSettings::standard` (the grabbing ones at full strength, Crease with Sharp). `forms` holds what a dab does to a point: the plane under the brush (`Plane`, through the points in reach weighted by the brush, facing their area-weighted facing), `clay` (up to `CLAY_RATE` of the radius above the plane, only points below it, a quarter of the way a dab; Clay strips measured to a square turned with the stroke, its reach √2 wider), `inflate` (each point's own facing), `crease`, `pinch`, `flatten` (`Side` for Scrape and Fill; Ctrl swaps them), `grab`, `kelvinlet` and `elastic`. `LiveSculpt` keeps what a grabbing brush holds (`held`): Grab moves the points it took by the whole move since the press (exact, not added up), Elastic grab bends the points within four radii step by step from where they are (so the volume stays within 2% on a ball), Snake hook gathers afresh at the place it holds each dab. `place` sets only points whose place changes. No new file format.
- **Interface:** `SculptSettings::brushes` (one per brush), `sculpt_tab::brush_key` (2 Clay strips to 7 Snake hook), the brush bar's brush as a drop-down, the shelf's cards (`shelf_cards::card` and `row`, now shared) with `Icon::SculptBrush` pictures (`icons/sculpting.rs`), `CommandId::SculptBrush` and `commands::SCULPT_RING` (the E ring in Sculpt mode, command search under Sculpt; outside Sculpt mode they say where they work). `workbench::sculpting`: a grabbing brush's stroke takes hold where it starts, then `sculpt_grab_to` puts what it holds under the mouse on a plane through it facing the view (Grab once per mouse move; Elastic grab and Snake hook every spacing, within the frame's time, always ending where the mouse is). Keys 8 and 9 still kept.
- **Tests:** per brush on a flat grid against known results, with Ctrl, at no strength and bigger than the shape (and evaluating exactly to the live shape); hollows filled first; a ball inflating outwards; Grab following the mouse in a perspective and a flat view; Snake hook pulling past its reach; Elastic grab's volume and a Kelvinlet's divergence; every brush one undo step on the sphere; the tool menu, keys and shelf. `brush_benchmark` in the `sculpt` crate; the heavy sculpting check gains Clay strips, Grab and Snake hook with the big brush.
- **Heavy numbers** (the heavy sculpting check, 3 million polygons, two cores, measured while another build used the same two cores, so every number, Draw's too, is about two to three times milestone 1's): with about 200 000 points in reach, Clay strips 40 ms a frame on average (216 ms at most), Grab 47 ms (88 ms; taking hold 22 ms), Snake hook 29 ms (141 ms), beside Draw's 33 ms and Smooth's 30 ms on the same run; finishing each stroke 100 to 250 ms. Grab and Clay strips miss the 30-fps target on a busy machine; making them, and every brush, meet it is 17a.6's work (moving the points and refitting the tree are still on one core).
- **Left for later:** Elastic grab works on every point within four brush sizes each frame (about 180 ms a dab with a million points in reach on two cores): the slowest brush, for 17a.6. Pen pressure, alphas and the brush circle on the surface come with 17a.3 and 17a.4.

#### What milestone 3 built

([decision 0308](../decisions/0308-sculpt-pens-strokes-alphas.md), pull request in the [history](../PROGRESS.md#history).)

- **`sculpt` crate:** `alpha` (`Alpha`: one byte a pixel, at most 1024 across, `at` blending between pixels with `y` up, centred in a square, black outside; `Made`: Stones, Bark, Scales, Stitches, Rivets, Cracks, Scallops, 256 pixels made once by `made`; `DabAlpha`: the picture, its up, an angle, following the stroke). `LiveSculpt::dab_with` lays the alpha on the plane the brush's polygons face and multiplies each point's move by it; the grabbing brushes take none. No new file format.
- **`fileio::alphas`:** a picture read as an alpha (grey from how light times how solid, made at most 1024, packed as a greyscale PNG and read back from it); the alpha library (a folder of greyscale PNGs: `library`, `keep`, `forget`).
- **Interface:** `SculptSettings` gains `stroke` (`StrokeKind`), the alpha and its angle and following, your own alphas, `size_pressure` and `strength_pressure` (`pressed`), smoothing (`smoothing_reach`); the brush bar's Stroke and Alpha lists; the Sculpt tab's Stroke and alpha, and Pen and smoothing; the shelf's Brushes and Alphas tabs. `workbench::sculpting`: pressure from the tablet or the system's touch (Line and stamps keep the press's), the lazy mouse for freehand strokes of the non-grabbing brushes, `lay_line` and `lay_stamp` (taken back and laid again at each move), `bring_in_alpha` and `forget_alpha`, **D**. `AppInfo::alpha_library` (`alphas` in the app's data folder), `WorkbenchAction::ChooseAlpha` and the app's file window.
- **Tests:** a stamp matching its alpha exactly, black parts staying still, the alpha turned by its up, angle and the stroke's way, grabbing brushes taking none, a stroke with an alpha evaluating exactly; reading pictures as alphas (grey, see-through, made smaller, refusals, a fuzz run) and the library's round trip; in the window: a Line going straight past a detour, Esc taking a line back, a stamp sized and turned by its drag, an alpha's black half staying still, a lighter press sculpting less, D, smoothing trailing, the Alphas tab, your own alphas kept and taken out, Grab ignoring the stroke kind; the pressure curves at 0, ½ and 1. `alpha_benchmark` in the `sculpt` crate; the heavy sculpting check gains a stamp of a 1024-pixel alpha.
- **Heavy numbers** (the heavy sculpting check, 3 million polygons, two cores shared with two other builds, so every number is two to four times milestone 1's): dragging a stamp of a 1024-pixel alpha over up to about 200 000 points 61 ms a frame on average (220 ms at most; finishing 326 ms), beside Draw's 43 ms with about 200 000 points in reach on the same run; `alpha_benchmark` (a million points, about 140 000 in reach): a Draw dab 62 ms without an alpha, 83 ms with one, on the same busy machine. The alpha adds about a third to a dab; meeting the targets is 17a.6's work.
- **Left for later:** the brush circle still drawn on screen (not on the surface), and under the mouse while a stamp is dragged; alphas shared with the painter's tips and the graph's stamps (choice 37); a jitter for the alpha's turn.

#### What milestone 4 built

([decision 0310](../decisions/0310-sculpt-symmetry-and-masks.md), pull request in the [history](../PROGRESS.md#history).)

- **`sculpt` crate:** `mask` (`Mask`: one byte a point in chunks of 16 384 shared between copies; `invert`, `grow`, `shrink`, `sharpen`, `soften`, `from_cavity`, `from_edges`, `from_facing`, `set_where`), `Sculpt::mask` and `with_mask` (fitted by position with the moves, counted in `memory_apart`). `symmetry` (`Symmetry`: axes and radial, `copies` each a `Repeat` with its turn and whether it reflects; `mirror_pairs` for Make symmetrical). `BrushKind::Mask`. `LiveSculpt`: every move scaled by how free the mask leaves the point (the grabbing brushes from where they took hold or where the point is); `set_symmetry` and copies worked out together from the shape before the dab (`place_together`), each copy's alpha turned over when it reflects (`Laid::mirrored`), a grab held per copy; the Mask brush (`mask_dab`), `set_mask`, `mask_values` for drawing, `unmasked_middle`, `begin_move` and `move_unmasked`, `make_symmetrical`; `finish`, `cancel` and `follow` carry the mask.
- **Files:** format 114 (`fileio::project::v114`): a sculpt's masked chunks; the 114 sample; round trip, damage and fuzz tests.
- **Drawing:** `DrawItem::mask`, `MeshGeometry::shade_points` (the mask in the vertex colour's alpha, only changed points' vertices uploaded), `SurfaceDraw::Matcap::masked` (darker to 35%); `DrawingCache::show_live` takes the mask. The brush's circle lies on the surface (`viewport::SurfaceCircle`), dashed for each symmetric copy; the box and lasso drawn over the view.
- **Interface:** `sculpt_masks` (`SymmetrySettings`, `MaskTool`, `SculptAction` with names, keys and help; the Sculpt tab's Symmetry and Mask sections), `workbench::sculpt_masking` (keys L, 9 again, Ctrl + I, Alt + M; Ctrl + wheel through `wheel_count`; the box and lasso masks; the gizmo with a mask through `place_gizmo` and `carry_out_gizmo`; Make symmetrical; Make a shape from the mask; the circles), `CommandId::Sculpt` (command search, the Sculpt menu shown in Sculpt mode), the E ring's Mask place, the Keys window's rows.
- **Tests:** in `sculpt` (`mask_tests.rs`): the Mask brush and Ctrl, a fully masked shape still under every brush and the gizmo, partly masked points moving partly, the gizmo fading through a soft edge, grow then shrink giving the mask back, invert twice, sharpen and soften, masks from the edges, facing and cavity, the mask fitted and counted, a mirrored stroke staying symmetric (Draw, Clay strips, Inflate, Smooth and Grab), a mirrored alpha, radial 2 and 64, Make symmetrical and its refusal; in the window (`sculpt_mask_tests.rs`): a painted mask drawn and holding still, undo, Ctrl + I, Alt + M and Ctrl + wheel, 9 going round and a box through the shape, L mirroring a stroke and the circles, the gizmo moving the unmasked part, the Sculpt menu's commands. The heavy sculpting check gains a symmetric stroke, a box mask, invert and grow, and the gizmo moving the unmasked half.
- **Heavy numbers** (the heavy sculpting check, 3 million polygons, two cores with a load of about six from other builds, so every number is three to five times milestone 1's): a symmetric stroke with about 200 000 points in reach on each side 63 ms a frame on average (344 ms at most; starting 440 ms, finishing 616 ms), beside Draw's 47 ms on the same run; a box mask over half the shape 12 ms, invert 10 ms, grow 10 ms; the gizmo taking hold of the unmasked half 6 ms, moving it 9 ms a frame (19 ms at most), finishing 34 ms. The masks and the gizmo meet their targets; the brushes, symmetric strokes included, are 17a.6's work.
- **Left for later:** mask from a sculpt group (17b.3); the box and lasso catching only what is seen; the mask redrawn by comparing every point's value when it changes (17a.6 to measure on the heavy shape).

#### Sculpt mode looks like Paint mode (the project lead's request)

([decision 0311](../decisions/0311-sculpt-mode-looks-like-paint-mode.md), pull request in the [history](../PROGRESS.md#history).) Asked for on 2026-11-18, built after 17a.4 and before 17a.5. The project lead chose four points: the right side as Paint's (Edit layers on top beside Objects, the Sculpt tab under them in front of Attributes; saved layouts still open), the plain page (no modelling toolbar or mode column, slate highlights, no outline, names or grid, one view), folding sections in the Sculpt tab, and the view's tool row, brush bar and look as Paint's. Further details are choices 48 to 55.

- **Shared with Paint mode, not copied:** `layout::brush_page_layout` (both layouts; `restore_sculpt_layout` replaces a layout from before once, through `layers_under_attributes`), `Workbench::plain_page` (Paint and Sculpt) driving the toolbar, mode column, modifiers palette, accent and `ViewportPanel::set_plain_page` (renamed from `set_paint_page`), `paint_tools::RowButton`, `show_row` and `column_of` (any tool row, placed by `row_after` and `row_rect` with its size), `paint_bar::floating` (any bar's groups in rows), `attributes::folds::fold`.
- **Sculpt's own parts:** `sculpt_tools` (the row's buttons and `Hands`), `sculpt_bar` (the bar: brush list with pictures, numbers, Symmetry, Pen and Smoothing switches, Falloff, Stroke and Alpha), `workbench::sculpt_page` (the hands and drawing the bar and row), `Sculpting::selecting` (Q; a brush picked anywhere puts it down), the Sculpt tab in folds with their asides (`sculpt_tab::panel`), the viewport's `sculpting` holding the `SculptLook` and `sculpt_look_chosen` from the Look and Show lists (`paint_row::sculpt_looks`, `chrome::entries_after_cavity`).
- **Tests:** the Sculpt layout's arrangement matching Paint's places, an old saved layout opened in the new arrangement, a new one kept; in the window (`sculpt_page_tests.rs`): the plain page and its return on leaving, one view and the Grid switch, the tool row's buttons and place, the select arrow selecting instead of sculpting, the left bar's column, the Look and Show lists changing the matcap and cavity, the bar at the view's top with its switches, the folds closed and opening; the row's buttons in `sculpt_tools`; a new reference picture, `sculpt_mode.png`.
#### What milestone 5 built

([decision 0312](../decisions/0312-remesh-for-sculpting.md), pull request in the [history](../PROGRESS.md#history).)

- **`mesh::remesh`:** the grid kept only near the surface (`sparse`: blocks of 8 × 8 × 8 points within a step of a triangle, worked out on every core from the triangles near each; `field::Rows`, every row's crossings sorted, telling the side of any other point; `Cube`, a block and the points past it, for the cells; corner-only touches filled from a list), surface nets, relaxing (neighbours packed) and laying back on the surface block by block and on every core (`nets`); distances kept within one step (was one and a half). The Remesh modifier uses it too, with its limit. `remesh_for_sculpting` (`sculpting`): `SculptRemeshOptions` (voxel size, Keep detail, Fix holes, smoothing), `projected_area`, `polygons_from` and `voxel_for` (the polygons a voxel size makes, worked out before it starts), `MAX_SCULPT_POLYGONS` 8 million and `HEAVY_POLYGONS` 3 million, `Progress` (how far, stop), labels carried per polygon, no UVs; `holes` (open edges by id then by position, each loop closed with a fan). `parallel::in_parallel_from` for work in bigger pieces.
- **Scene:** `Command::RemeshForSculpting` (`command/sculpting.rs`: the edit layers removed, the new base, a fresh Sculpt layer at the bottom, the joined objects deleted as Join deletes them); `Scene::joined_shape` (Join's gathering and material merging, which Join now uses).
- **Interface:** `SculptAction::Remesh` (Ctrl + R, first in the Sculpt menu, off the tool ring), `sculpt_remesh` (`RemeshSettings`; the bar's Voxel group with its Remesh button; the Sculpt tab's Remesh section), `workbench::sculpt_remeshing` (the order made ready and checked, the question past 3 million, the job on another thread, the progress window with Cancel and Esc, the result as one undo step or dropped when the shapes changed, the estimate from each shape's area cached by shape, the voxel grid), `viewport::SurfaceGrid`, the Keys window's row, `SCULPT_KEYS`.
- **Tests:** in `mesh` (`remesh/sculpt_tests.rs`): overlapping primitives become one closed surface; the same polygons as the modifier; the estimate against the result; a tiny voxel refused with the polygons and a size that fits; pieces far apart refused; an open shape closed first (and refused without Fix holes; a plane leaves nothing); pieces meeting by position count as closed; Keep detail keeping a bump within a voxel; labels; progress and stopping; the same result twice; odd voxel sizes; `sculpt_remesh_benchmark` (ignored). In `scene` (`sculpt_remesh_tests.rs`): the new base under a fresh Sculpt layer and undo giving the object back exactly; shapes merged, the others deleted with their children kept; materials by name; refusals. In the window (`sculpt_remesh_tests.rs`): Ctrl + R in one undo step and sculpting on after it; shapes merged; the question and the refusal; Cancel and strokes waiting; the grid and the estimate; the bar's button and the menu's command.
- **Heavy numbers** (`sculpt_remesh_benchmark`, release build, two cores with a load of about four from other builds): the heavy test shape (3 million polygons) remeshed to about 1 million polygons in 6.1 s and to about 3 million in 9.9 s; a block-out of three primitives to 1.5 million in 4.1 s. Before the sparse grid and the parallel work, the first two took 12.1 s and 19.9 s (and the old grid could not have held them at all: it stopped at 2 million points, about 50 000 polygons). The targets (2 s and 5 s, on an ordinary machine) are 17a.6's to meet: working out distances to millions of small triangles is the slowest part.
- **Left for later:** Keep sculpt groups' switch (17b.3); a symmetric remesh for Make symmetrical (the remesh is as symmetric as what goes in, to rounding); the heavy check's remesh steps (17a.6).

#### What milestone 6 built

([decision 0313](../decisions/0313-sculpting-speed.md), pull request in the [history](../PROGRESS.md#history).) Choices 65 to 68.

- **`sculpt`:** `parts` (a dab's work in fixed blocks of 4096 on every core: `in_blocks`, `sum`, `each`, so results are the same on any number of cores). `LiveSculpt`: the points in reach found on every core (each polygon's corners, then each point once in the order found), the plane and facing added up in blocks, the points placed at once and the boxes refitted round the polygons the dab found (`FaceTree::refit_faces`; `refit_all` on every core when half the shape or more moved), each moved point's place before the stroke recorded (`first`): `finish` works the moves out on every core and keeps the places before and after with the new sculpt (`Sculpt::keeping`, never saved, not compared, counted in `memory_size` and `memory_apart`), `follow` uses them for undo and redo of a stroke made on the same shape (`kept_way_to`), `cancel` puts the points back from them. `speed_benchmark`.
- **`mesh`:** `Mesh::set_positions` (each chunk copied once, on every core for many), point chunks of 1024 (were 4096: a dab copies less), `parallel::sort` and `sum_in_blocks`, `shading_reach` from a list of bits, `group_normals_each`, `moving_changes_hardness`. Remesh for sculpting: the triangles, open edges, area and the triangles' blocks on every core; a grid point skips a triangle whose ball is farther than the nearest found; material slots looked up only when the shape has them.
- **`render`:** `MeshGeometry::moved` and its reshading on every core, upload ranges from a list of bits, a mask changed over many points shaded in one pass; the heavy geometry check gains a big dab, the shading check and a mask.
- **`app`:** a heavy shape's shading by angle checked once its points have stayed still for 0.3 s (`SHADING_SETTLES`), not after every dab, and rebuilt in the background only then (choice 65).
- **`ui`:** a grabbing brush whose frame ran out of time dabs once a frame, straight to the mouse (choice 66); a frame's dabs stop before the next would overrun 11 ms (was 14, checked after each dab); the Remesh polygon estimate waits for a heavy shape to settle (choice 68); the picking index isn't built again in the background for a shape whose points only moved (it was, after every stroke, for nothing, taking both cores). The heavy sculpting check: every brush, undo and redo of a big stroke and its memory, the mask's actions and their undo, Remesh for sculpting to 1 and 3 million polygons and a 500 000-polygon sculpt to 1 million.
- **Tests:** blocks in order and sums block by block; many points set at once matching one at a time (and on several threads); refitting everything giving a fresh tree's boxes; a stroke's kept places for undo (counted, not compared, used only on the same shape, exact either way); the hardness check from the moved points; parallel sorting and block sums; the picking index not built again for moved points (a regression test); a long session of 1 000 strokes staying within a 24 MB undo budget, forgetting old steps, the last strokes undoing and redoing exactly.
- **Heavy numbers** (the heavy test shape, 3 million polygons, two cores, nothing else running; before this milestone and after, the slowest frame and the average): with about 140 000 to 200 000 points in reach, Draw 67.5 → 32.3 ms (14.3 → 8.8), Smooth 73.7 → 29.2 ms, Grab 42.8 → 12.5 ms, Snake hook 63.5 → 20.3 ms, a stamp 50.6 → 32.5 ms, Clay strips (280 000 points) 135 → 58.6 ms (20.9 → 13.1), a symmetric stroke 139 → 61.1 ms (19.5 → 15.9); every other brush 17 to 30 ms; the 20 000-point stroke 10.9 → 19.8 ms at most (6.5 on average); undo of a big stroke about 100 → 21.7 ms, redo 18.6 ms; masks 1 to 2 ms; Elastic grab with the whole shape in reach about 280 → 49 ms a frame on average (one dab a frame, 301 ms at most; not a target); Remesh for sculpting of the heavy shape to about 1 million polygons 5.9 → 3.0 s, to about 3 million 9.4 → 5.0 s, a 500 000-polygon sculpt to 1 million 1.2 s; saving 3.3 s and opening 2.6 s; a big stroke's undo step 25 MB (its touched chunks twice, and its kept places); the drawing's update after a big dab about 300 → 45.5 ms, its shading checked once after a stroke 62 ms (was about half a second after every dab). **Still missing on two cores:** the slowest frames of the biggest brushes (Clay strips with 280 000 points 58.6 ms and its first dab 71.5 ms, a symmetric stroke 61.1 ms and its first dab 81.9 ms, against 33 and 60 ms), the small brush's slowest frame (19.8 against 16 ms; its average is 6.5), and the drawing's update after a big dab (45.5 against 15 ms, so a big dab's frame in the app is about 30 + 45 ms). Every average meets its target; the work is shared between cores, so a computer with four or more should meet the rest.
- **Left for later:** the drawing's update after a big dab is the largest cost left (each polygon's facing is worked out once per corner; keeping facings between frames would cut it); symmetric dabs put their copies together on one core; Elastic grab with the whole shape in reach.

#### After 17a: the daily heavy check's misses

The daily heavy-mesh check on GitHub's runner (`.github/workflows/heavy.yml`, now switched off) missed three targets after milestone 6 (run 45174704700): Clay strips 36.2 ms a frame against 33, a symmetric stroke 42.7 ms against 33 ("Start a symmetric stroke" 69.3 and 70.2 ms against 60 on two earlier days), and the drawing's update after a big dab 21.0 ms against 15. No target was loosened. Measured with sculpt's `speed_benchmark` and callgrind, a dab was bound by how many instructions it ran: every corner of every polygon in reach was looked at, then points were taken once on one core, facings worked out in a second pass, and the tree's boxes refitted on one core and sorted.

- **`mesh`:** `parallel::cores()` asks for the core count once; the calling thread takes the first part of shared work; `with_cores(n, ..)` pretends another count for tests. `Mesh::set_positions` shares the work from 20 000 points a core, each core a run of chunks holding about as many points. `shading::reshade_moved` (`shading/moved.rs`): after a dab each turned polygon is looked at once on every core, then each point adds up its polygons; bit for bit what `group_normals_each` over `shading_reach` gives (kept as the reference it is tested against). Nothing kept between frames.
- **`sculpt::tree`:** a dab hands back the leaves it found (`near_leaves`, `leaf_faces`, `refit_leaves`, `refit_near`); leaves refitted on every core from 2 048 a core and the boxes above fitted going down from the top, no sort. Each leaf keeps the points it answers for (`leaf_points`), its polygons' facing (`leaf_facing`) and, with polygons of at most 8 corners, its points once and its patch's outline: a refit looks each point up once and adds up the outline's sides (the sides two polygons share drop out exactly). Timed against fitting polygon by polygon in one build, alternating, twice each: Draw 11.0 against 14.3 ms a dab, Clay strips 21.2 against 31.9, symmetric 23.4 against 28.7; kept. `near`, `refit_faces`, `holds` and `len` went (nothing used them).
- **`sculpt::live`:** `reach` goes through the leaves in blocks of 512 on every core: a leaf well inside the reach (`leaf_within`) gives its own points and kept facing, a leaf at the rim is asked polygon by polygon; the `seen` marks are gone. `place` and `place_together` (symmetry) find which points move on every core. `finish` refits the tree after setting the exact places.
- **Tests** (`live/kept_tests.rs`): a dab finds exactly the points in reach, each once, against looking at every polygon (a ball, an open grid, caps of many corners, a loose point, bad radii); the tree's boxes and kept facings match working them out afresh (and the outline's facings match polygon by polygon within rounding) after every brush, a cancelled stroke, symmetric strokes and grabs, a mask, the gizmo, undo and redo, and Make symmetrical; a session of eleven strokes gives the same bits on 1, 2, 3, 4, 7 and 32 pretended cores. In `mesh`, `reshade_moved` against the old way (both kinds of shading, hard edges, polygons of many corners, loose points, polygons with no area) and `set_positions` bunched on 1 to 64 cores.
- **Results** differ from before in the last bits (points come in another order, facings are added leaf by leaf), the same on any number of cores. Saved projects keep moves, not strokes, so they open as before. The live sculpt of the heavy shape holds roughly 50 MB more by estimate (the leaves' points, facings and outlines; `memory_size` counts them), and 12 MB of marks went.
- **Heavy numbers** (release builds, this machine: two cores, nothing else running, before and after, each the better of two runs; GitHub's runner was about 2.3 times quicker on the same steps): `speed_benchmark`'s average a dab, Draw 23.8 → 10.7 ms, Smooth 24.2 → 14.5, Clay strips 51.1 → 22.9, Clay 22.0 → 12.0, Grab 11.6 → 7.3, Mask 16.0 → 5.1, symmetric 54.4 → 22.2. The heavy sculpting check's slowest frame: a stroke with 200 000 points in reach 48.9 → 18.2 ms, Clay strips 80.9 → 27.9 (start 82.2 → 39.2), Smooth 31.1 → 29.3, Inflate 41.6 → 31.0, a dragged stamp 45.0 → 27.6, a symmetric stroke 77.2 → 34.1 (start 92.4 → 56.5). The drawing's update after a big dab 57.0 → 48.7 ms, against 15.
- **Left for the renderer overhaul:** the drawing's update after a big dab still misses its 15 ms by far (finding what moved, `moved_since`, compares every changed chunk on one core, and each moved point's vertices are found in a pass of their own); the viewport renderer's overhaul, next, takes it on, and its target stays as it is. **Done there** (the overhaul's milestone 2, [plan](viewport-overhaul.md#milestone-2-the-drawing-keeps-up-with-sculpting-)): 13.3 to 13.9 ms on this machine, against 30.6 to 32.0 the same hour for this fix as merged. A symmetric stroke's slowest frame is also still just over 33 ms on this machine.

**Gate 17a:** the project lead blocks out a stylised creature or tree stump from primitives, remeshes it into one surface, sculpts its forms with symmetry and masks, undoes freely, saves and reopens it, and sculpting the heavy test shape feels smooth.

### Phase 17b: detail and the game-asset finish

**17b.1 Detail levels.**
- Add a level, Page Up and Page Down, Delete higher and lower levels, Rebuild lower levels; export and bake choose a level; the **Relax** brush.
- *Controls:* **Page Up**, **Page Down**; the Detail level arrows in the Sculpt tab.
- *Tests:* sculpting on level 1 moves the detail on level 3 with it (normal); adding a level past the polygon warning asks first (edge); Delete lower levels keeps the shape within a tolerance (round trip); save and open with four levels (round trip); a broken level count in a file is refused (fuzz).
- *Heavy numbers:* changing levels with 3 million polygons on the top level; a stroke on level 2 under it.

**17b.2 Stylised hard edges.**
- **Trim**, **Polish**, **Line flatten**, **Box cut** and **Lasso cut** (the cuts through the app's booleans, then Remesh for sculpting).
- *Controls:* **8** Trim; the rest on the shelf and in **E**; a cut is drawn with a left drag, Esc cancels.
- *Tests:* Trim makes a flat facet on a sphere (normal); Polish keeps a cube's edges within a tolerance while smoothing its faces (normal); Line flatten on a line that misses the shape does nothing (edge); a cut that would leave nothing is refused (failure); a cut is one undo step (round trip).
- *Heavy numbers:* Trim and Polish with a big brush; a Box cut on 3 million polygons (in the background).

**17b.3 Sculpt groups.**
- The Group brush; groups from the mask, from pieces (after a remesh), from materials, by angle; hide, isolate, show; mask from a group; Polish and Smooth keep group borders (a switch); groups kept through remesh and detail levels.
- *Controls:* **Shift + H**, **Ctrl + H**, **Alt + H** on the group under the pointer; the rest in the Sculpt menu.
- *Tests:* groups by angle on a cube give six (normal); hiding every group leaves nothing to sculpt and a note (edge); groups survive a remesh (regression); save and open (round trip); a group number past the limit in a file is refused (fuzz).
- *Heavy numbers:* hide and isolate a group; groups by angle.

**17b.4 Low-poly and modelling on the sculpt.**
- **Make a low-poly** (to a triangle budget, the `_low` and `_high` names), **Snap to surface** for every modelling tool, the target drawn see-through.
- *Controls:* none new beyond the snapping list's entry and the menu command (Space finds them).
- *Tests:* the low-poly stays within a distance of the sculpt and within the budget (normal); a budget of 12 triangles still makes a closed shape (edge); snapping onto a shape with nothing under the mouse leaves the point where it was (edge); undo (round trip).
- *Heavy numbers:* making a low-poly of a 3-million-polygon sculpt (in the background, with progress); snapping while dragging.

**17b.5 Baking the sculpt.**
- **From its sculpt** in the Bake window (a detail level as the high, the shape under the sculpt or a chosen level as the low); the ID map from sculpt groups; bake checks for sculpts.
- *Tests:* a bake from its sculpt matches a two-object bake of the same shapes within a tolerance (normal); a sculpt with no detail bakes a flat normal map (edge); a low-poly with no UVs is explained before baking (failure); the settings saved with the project (round trip).
- *Heavy numbers:* baking a 3-million-polygon sculpt to a 2K normal map.

**17b.6 Automatic quads.**
- A quad remesher to a target count, following the shape's flow, guided by sculpt groups and creases, in the background; the result a new object, the sculpt untouched. Dropped from the phase (and the choice recorded) if it can't be made robust.
- *Tests:* a sphere and a cube give quads only, near the target count (normal); a shape with holes and thin parts gives a result or a plain refusal, never a crash (failure, fuzzed shapes); a benchmark at 1 million polygons in.
- *Heavy numbers:* remeshing a 3-million-polygon sculpt to 5 000 quads.

**Gate 17b:** the project lead sculpts a stylised prop (a treasure chest, a rock with chiselled facets, a mushroom) with detail levels and crisp planar edges, makes its low-poly, bakes the sculpt onto it, paints it in the app, and sees it right in Godot.

## Sources

- [Stylized character art: sculpting tips for beginners](https://80.lv/articles/stylized-character-art-sculpting-tips-for-beginners) (80.lv): blockout, DynaMesh, ClayBuildup, hPolish and Move, then baking.
- [Nomad Sculpt manual: Topology](https://nomadsculpt.com/manual/topology.html): detail levels, the voxel remesher, dynamic topology, decimation and quad remeshing, and how each wipes the others' levels.
- [SubD, Multires, Voxel Remesh and Dyntopo: which to use?](https://blenderartists.org/t/subd-multires-voxel-remesh-and-dyntopo-which-to-use/1225303) (Blender Artists): dynamic topology for blocking out, then remeshing; detail levels as the classic way.
- [ZBrush tip: a clean, controllable ClayBuildup workflow](https://novedge.com/blogs/design-news/zbrush-tip-clean-controllable-claybuildup-workflow) and [Creating stylised characters with ZBrush](https://80.lv/articles/creating-stylized-characters-with-zbrush-marmoset-toolbag).
- [Blender manual: sculpting tools](https://docs.blender.org/manual/en/2.82/sculpt_paint/sculpting/tools.html) and [Blender sculpting shortcuts](https://www.versluis.com/2024/03/blender-scultping-shortcuts/), for the keys other programs use.
- Published methods the brushes and remesher follow (our own code, no copied code): de Goes and James, *Regularized Kelvinlets* (2017), for Elastic grab; Jakob, Tarini, Panozzo and Sorkine-Hornung, *Instant Field-Aligned Meshes* (2015), for Automatic quads.

## Findings for the sculpting overhaul

From the heavy-mesh check at the end of the painter's overhaul (28 December 2026; three million polygons, two processor cores). The causes weren't looked for there; the first was found and mended since.

| Step | Whole check | Run again alone | Limit |
|---|---|---|---|
| Enter Sculpt mode (the shape is made ready on another thread) | 684.6 ms | 744.3 ms | 100 ms |
| Start a symmetric stroke | 64.9 ms | 63.2 ms | 60 ms |
| Symmetric stroke, the slowest frame | 34.5 ms | 42.1 ms | 33 ms |

**Entering Sculpt mode, found and mended on 30 December 2026** ([decision 0361](../decisions/0361-big-dabs-on-heavy-models.md)). Measured in turns on the same two cores: 31, 94 and 43 ms on the commit before the painter's overhaul, 855, 719 and 571 ms after it. It had nothing to do with the heavy shape. The ready brush pictures were all made when they were first shown, on the interface thread, and round 6 had raised them from 7 to 15. They are made on a thread as the app starts now, and entering takes 8 to 26 ms once they are. The two symmetric rows are still to be looked at.
