# Notes for Claude sessions

Aventail 3D is developed largely by Claude, steered by the project lead (Rhyslos), who is not a programmer and is relearning 3D modelling along the way. Read this before any work.

## Start of every session

1. Read `docs/PROGRESS.md` (the progress tracker: what is done and what is next), `DESIGN.md` (scope, UI spec, roadmap), `ARCHITECTURE.md` and `CONTRIBUTING.md`.
2. Read the README of every crate you will touch.
3. Check `docs/decisions/` before changing anything a decision covers.
4. For a phase with a working plan in `docs/plans/` (Phase 8: `docs/plans/phase-8.md`; Phase 11, the texture painter: `docs/plans/phase-11.md`; the paint interface overhaul after it: `docs/plans/paint-interface.md`; the painter's own overhaul, under way: `docs/plans/painter-overhaul.md`; Phase 12, materials: `docs/plans/phase-12.md`; scene tabs, several projects in one window: `docs/plans/scene-tabs.md`; seam blending in the painter, after Phase 12: `docs/plans/seam-blending.md`; Phase 14, scripting: `docs/plans/phase-14.md`, whose choices wait for the project lead's review; Phase 17, sculpting: `docs/plans/phase-17.md`, whose "Choices to review" are still to go through with the project lead; the settings overhaul, under way: `docs/plans/settings-overhaul.md` (every setting: `docs/plans/settings-overhaul-list.md`); the viewport overhaul, next: `docs/plans/viewport-overhaul.md`, whose choices also wait for review), read it: what is built, how the work is done, the controls already chosen, and the plan for each milestone left.

## Rules that are easy to forget

- One milestone per branch and pull request. Never push to `main`.
- A new tool with a count (segments, cuts, sides) gets **Ctrl + wheel** for it while the tool is in use ([decision 0048](docs/decisions/0048-ctrl-wheel-changes-a-tools-count.md)): add it to `Tool::has_wheel_count` and `Workbench::wheel_count`, and list it in its manual page.
- Follow every ground rule in `CONTRIBUTING.md`; CI enforces many of them, review enforces the rest.
- Write tests for every batch (normal, edge, failure, regression, round trip, fuzz, benchmarks as relevant), run formatting, lint and the tests of the crates you changed, and report results in the pull request. GitHub runs the whole suite, once, on the pull request, and nothing merges unless all of it passes ([decision 0352](docs/decisions/0352-faster-rounds.md)).
- Update documentation in the same pull request: code comments, crate READMEs, `ARCHITECTURE.md`, `CHANGELOG.md`, the **user manual** (`docs/manual/`), and the progress tracker and history in `docs/PROGRESS.md` when a milestone completes.
- **`README.md` is the front page, not the tracker** ([decision 0373](docs/decisions/0373-the-front-page.md)). Every word on it is the project lead's to decide: propose a change, never just make it. It stays under 400 words, which a test checks.
- The pull request's "How to test" list covers what automated tests cannot: feel, visuals, the export pipeline into Substance Painter and Godot. Write it for a non-programmer.
- Explain decisions to the project lead in plain words.
- At the end of each phase (from Phase 4) and whenever the project lead asks, run the heavy-mesh check (`tools/heavy/heavy-check.sh`) and put its numbers in the pull request (DESIGN.md §4.8, [decision 0033](docs/decisions/0033-heavy-mesh-safeguard.md)). Not on every pull request.

## Specific to this project

- **The user manual is required.** Any change a user would notice updates `docs/manual/` in the same pull request, following the page shape in DESIGN.md §11 and `docs/manual/_template.md`. Write for someone rusty at 3D: explain *why* as well as *how*, and link terms to `docs/manual/concepts.md` (add new terms there). The manual describes only what exists in `main`.
- **Keep renaming cheap.** Never hardcode the app's name in code: use `crates/app/src/branding.rs`. Crate and module names stay generic. Any new place the name must appear (Cargo metadata, CI artifacts, installer, icons, docs) gets added to `RENAMING.md` in the same pull request.
- **Tools never change meshes or the scene directly.** They produce operations and commands (DESIGN.md §4.2–4.4, [decision 0006](docs/decisions/0006-base-plus-operation-stack.md)), which keeps undo and the future Edit Layers stack working.
- **Only the tool keys come from Halberd** ([decision 0019](docs/decisions/0019-only-the-tool-keys-come-from-halberd.md)): `Q` select, `W` move, `S` scale, `R` rotate, `T` all gizmos, `B` new shape. **Ask the project lead what the controls should be before building a feature that adds keys or mouse actions** ([decision 0028](docs/decisions/0028-ask-about-controls.md)): offer a recommended choice (common in 3D programs, no clashes) and alternatives, and explain anything easy to confuse. When they can't answer, use the recommended choices and say so at the top of the pull request. Don't base anything else on Halberd (keys or features) unless the project lead names that specific thing. Viewport navigation keeps its own schemes.
- **Dependencies stay permissive** even though the app is GPL ([decision 0004](docs/decisions/0004-gpl-license.md)).
- **Copy behaviour, never assets:** nothing from Cinema 4D, 3ds Max or other proprietary software (icons, images, names) goes into the repository.

## Local environment notes

- If rustup cannot download the pinned toolchain, run commands with `RUSTUP_TOOLCHAIN=stable` when the installed stable version matches `rust-toolchain.toml`.
