# Reference pictures

Small pictures (256 × 160) of fixed scenes, drawn by the renderer and compared with these PNGs by `tests/pictures.rs` (the viewport overhaul, [decision 0316](../../../../docs/decisions/0316-viewport-overhaul-plan.md)). They prove that a change to how the viewport draws changes nothing you can see, or show exactly what it changes.

Each file is one scene of `scenes()` in `tests/pictures.rs`, named after it: every look (`classic`, `standard_look`, `studio_look` and `dusk_look`, the last two with their round soft shadows), `cavity` and `cavity_close` (a smooth ball seen close, where a coarse facing image would show bands), `selection_outline`, `edges`, `wireframe`, `points`, `overlay`, `painted`, `checker` (with the numbered checker), `stretch`, `matcaps` (with a mask), `outlines`, `vertex_colours` (two materials on each shape and corner colours over them, a red band doubling the smooth ball's vertices), a flat view (`flat_front`) and an `empty` view.

- **Tolerance:** each pixel within 3 levels (of 255), with at most 0.5% of pixels further off, since Mesa versions draw very slightly differently.
- **Making them again:** `REQUIRE_GPU=1 BLESS_PICTURES=1 cargo test -p render --test pictures` writes what is drawn now. Only do this on purpose, look at every changed picture, and say why in the pull request.
- **When one fails:** the picture drawn and an image of where it differs are saved in the build folder's `pictures-failed/`.
- They are drawn with Mesa's software Vulkan driver (lavapipe), as CI does. A real graphics card may differ by more than the tolerance; the pictures are checked on lavapipe only.
- The first set was made on 2026-12-23 from the renderer as it was before the overhaul (`cavity_close` too, drawn by that renderer afterwards), so the overhaul's milestones are checked against today's drawing. `vertex_colours` was drawn the same day by the renderer of milestone 1, before a mesh's vertices became two streams (milestone 2), which no other picture checked for materials and corner colours.
