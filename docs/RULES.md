# The rules in force

Every rule that applies to work on this repository, one line each, with where it comes from. The sources stay the authority: this page is a digest, so when a source changes, change its line here in the same pull request.

Abbreviations: **CLAUDE** is [CLAUDE.md](../CLAUDE.md) in the repository; **workspace CLAUDE** is the general `CLAUDE.md` in the folder above the repository (not in git); **CR n** is ground rule n in [CONTRIBUTING.md](../CONTRIBUTING.md#ground-rules); **0028** and the like are [decision records](decisions/README.md).

## When sources disagree

- A newer decision record replaces an older one where it says so ("Replaces part of"); records are never renumbered ([decisions README](decisions/README.md)).
- Decision records and CLAUDE beat older wording in DESIGN.md, ARCHITECTURE.md and the manual, which may lag behind; fix the lagging text when you touch it.
- Where the workspace CLAUDE differs from the repository's own CLAUDE (it names `docs/CHANGELOG.md`, a `ORG_NAME` constant and "phase order"), follow the repository's CLAUDE and the decisions: it is specific to this project and newer.
- The project lead's explicit request in a session beats all of these; record it as a decision if it changes a rule ([0001](decisions/0001-record-decisions.md)).
- Solis's rules (its limited CI, Windows only) belong to the Solis repository, not this one.

## How work is done

- Start each session by reading [PROGRESS.md](PROGRESS.md) (the tracker), DESIGN.md, ARCHITECTURE.md, CONTRIBUTING.md, the READMEs of the crates you'll touch, the relevant decisions and the phase plan in `docs/plans/` (CLAUDE).
- One milestone (or one fix) per branch and pull request; never push to `main` (CLAUDE; [CONTRIBUTING](../CONTRIBUTING.md#pull-requests)). Phase 9 is the exception the project lead asked for: one branch and one pull request, a commit per milestone ([phase 9 plan](plans/phase-9.md), [0126](decisions/0126-rework-and-first-use.md)).
- Work in roadmap order: Phase 9, then Phase 10, then the rest of Phase 8, then Phase 11 ([0125](decisions/0125-modelling-before-the-rest-of-the-uvs.md), [0121](decisions/0121-rework-before-the-rest-of-phase-8.md)).
- The app must build and launch after every pull request; unfinished work stays on a branch or behind a switch (workspace CLAUDE).
- Two sign-offs before merging: the author's code tests and the project lead's functional test ([CONTRIBUTING](../CONTRIBUTING.md#testing-two-sign-offs-per-pull-request)).
- Fill in the [pull request template](../.github/pull_request_template.md): what changed, test results, documents updated, how to test, and the newcomer check for anything a user would notice.
- "How to test" covers what tests can't (feel, looks, export into Substance Painter and Godot), written for a non-programmer (CLAUDE).
- Test the crates you changed on the development machine; GitHub runs the whole suite, and nothing merges unless all of it is green on a branch holding the newest `main` ([0352](decisions/0352-faster-rounds.md)).
- Explain decisions to the project lead in plain words (CLAUDE).
- A major choice, or an exception to a ground rule, gets a decision record and a line in DESIGN.md §13 ([0001](decisions/0001-record-decisions.md), [DESIGN.md](../DESIGN.md) §13).
- Scope, interface or roadmap changes go into DESIGN.md first ([CONTRIBUTING](../CONTRIBUTING.md#documentation-rule)).
- Each phase ends with a gate the project lead tries by hand; from Phase 4, the gate includes the heavy-mesh check, run also on request, not on every pull request, its numbers in the pull request ([0033](decisions/0033-heavy-mesh-safeguard.md), CLAUDE, DESIGN.md §4.8).
- Commit messages: a short summary in the imperative, details after; AI-written commits carry a `Co-Authored-By` line ([CONTRIBUTING](../CONTRIBUTING.md#ai-assistance)).
- No code contributions from others for now; ideas and bug reports are welcome ([0004](decisions/0004-gpl-license.md), [CONTRIBUTING](../CONTRIBUTING.md#who-can-contribute)).

## Code and architecture

- One crate, one job; propose a new crate before adding one (CR 1).
- Dependencies point down only (mesh → core → services → front end → app); `tools/layer-check` enforces it (CR 2, [0003](decisions/0003-layered-crates.md), [ARCHITECTURE.md](../ARCHITECTURE.md)).
- `mesh` and `scene` never depend on `wgpu`, `egui` or any interface or rendering crate (workspace CLAUDE).
- Small units: files under about 500 lines, functions under about 60 (CR 3). Narrow public surface (CR 4). Reuse before writing (CR 5).
- Read a crate's README and tests before changing it (CR 11). Change the smallest thing that works; refactors get their own pull request (CR 12). Prefer clear code to clever code (workspace CLAUDE).
- No `unsafe` without a decision record; the only exception is `app/src/platform.rs` (CR 6, [0005](decisions/0005-safety-lints.md), [0026](decisions/0026-windows-keyboard-focus.md)).
- No `unwrap`, `expect`, `panic!`, `todo!` or `dbg!` outside tests; every public item documented (CR 7, [0005](decisions/0005-safety-lints.md)).
- Files from outside are hostile: check sizes and counts before allocating, within the limits rulebook, and add a fuzz test (CR 8, [0045](decisions/0045-limits-for-files.md)).
- Only the interface thread changes the scene, through commands; background jobs send messages (CR 9).
- Background work goes through `scene::caught`, and a fault is kept with what it was worked out from, so it isn't started again every frame ([0327](decisions/0327-room-in-memory.md)).
- Work that can take long is a `ui::background::Task`: its loops ask `mesh::watch::stopped()`, what it relies on is protected (`Document::protect`), commands go through `Workbench::do_away`, changes to a shape's settings and edits through `Workbench::run_or_rework`, and what a window counts through `background::Answer` ([0330](decisions/0330-long-work-in-the-background.md)).
- A modifier says how many polygons it will make (`polygons_made`), so it can be refused before it fills the memory ([0327](decisions/0327-room-in-memory.md)).
- Buffers whose size follows the scene are made with `render::upload`, never with `create_buffer` alone ([0326](decisions/0326-the-graphics-cards-limits-and-its-loss.md)).
- Never lose work: save to a temporary file, check it opens, then swap; every edit undoable; base settings stay editable (CR 10, [0041](decisions/0041-saves-that-always-reopen.md)).
- Tools never change meshes or the scene directly: they produce operations and commands (CLAUDE, [0006](decisions/0006-base-plus-operation-stack.md), DESIGN.md §4.2–4.4).
- Element IDs are stable and made deterministically by operations ([0090](decisions/0090-stable-element-names.md), workspace CLAUDE).
- Automatic tools show all their settings and give the same result for the same model and settings, never a random one ([0110](decisions/0110-controllable-automation.md)).
- Commands are listed once in `ui::commands`; menus, the tool menu, the palette, keys and command search read from that list ([0037](decisions/0037-tool-menu-and-command-list.md)).
- Every number field is a `NumberField` or `NumberSlider` (`ui::number_field`), so typed numbers read alike everywhere; a test fails on any other ([0321](decisions/0321-one-reader-for-typed-numbers.md)).
- Clicks, drags and held keys: the distance between a click and a drag is `ui::hands::CLICK_SLIP`, nowhere a number of its own; nothing takes the length of a press or a key's repeats into account itself ([0365](decisions/0365-dangers-first.md)).
- A control dragged in a panel keeps its old value with `number_field::held`, so Esc puts it back ([0365](decisions/0365-dangers-first.md)).
- What is deleted from the app rather than from a project can be brought back (`workbench::deleted::TakenOut`), or is asked about first ([0365](decisions/0365-dangers-first.md)).
- A tool that replaces or drops its last result when the mouse button may have been let go of uses `Workbench::take_back`, never `Document::abandon` ([0365](decisions/0365-dangers-first.md)).
- Nothing the app shows by itself flashes more than three times a second ([0365](decisions/0365-dangers-first.md)).
- A new window takes Enter and Esc through `dialog::enter_or_escape`, is named in `Workbench::window_takes_esc` and gets its line in `window_keys_tests.rs` ([0332](decisions/0332-delete-esc-and-enter-act-on-what-you-are-doing.md)).
- What opens over the app is drawn with `dialog::Dialog`, or says that it is there with `focus::keep`; a pop-up is shown with `show_with_keys` (a test fails on any other); a question whose main button is better thought over has a `dialog::safe_button`; its buttons read Enter through `dialog::enter_or_escape` alone. News that isn't in the status bar's note is told with `ui::announcing`, and a note about a failure is marked with `note_is_a_mistake` ([0367](decisions/0367-windows-by-keys.md)).
- What is drawn over a model or a texture is drawn with `ui::marks::Marks` (the interface) or `render::Mark` (the graphics card), which give it its dark rim; words over a picture with `marks::words`; an axis is never told by its colour alone ([0372](decisions/0372-marks-seen-on-any-model.md)).
- A control tells its name, kind, value, state and why it is greyed out; a test walks through the app and fails on any that doesn't, and every new place is opened in it ([CONTRIBUTING](../CONTRIBUTING.md#every-control-says-what-it-is), [0369](decisions/0369-every-control-says-what-it-is.md)).
- What belongs together is one stop for `Tab` (`focus::one_stop` or `together`, or by itself in a `focus::part` toolbar and a told list); a part that scrolls is shown with `show_in_sight` and a menu made with `focus::menu_button` or `dialog::menu` (tests fail on any other); a field that is there only for a while says who gets the keyboard afterwards (`focus::then_to`) ([0371](decisions/0371-the-keyboard-kept.md)).
- Nothing is cut off, covered or out of reach from 75 to 200% in any window; a bar puts what has no room behind » (`ui::overflow`), and a test walks every layout at every size ([CONTRIBUTING](../CONTRIBUTING.md#bars-that-fit), [0370](decisions/0370-bars-that-fit.md)).
- A tool that is dragged can also be used by number: its amount is a field at the top of the Tool section, Do it (Enter) does exactly what the drag would, and until then the result is only drawn (`workbench::by_number`); a new one gets a line in the test that typed equals dragged ([0374](decisions/0374-tools-by-number.md)).
- What costs a person work if it is missed is said by the bar that stays (`workbench::news_bar`), with a button that mends it; what else goes wrong is a note marked with `note_is_a_mistake` ([0368](decisions/0368-nothing-lost.md)).
- Files that belong together are written with `fileio::writing::write_together`, and long work on files says how far it is and asks whether to stop through `mesh::watch` ([0368](decisions/0368-nothing-lost.md)).
- A window that asks where a file goes comes up as it is asked for; only the work after it may wait (`WorkbenchAction::asks_first`, [0368](decisions/0368-nothing-lost.md)).
- A counted thing has its word for one: `{box|boxes}` after the number; a key named after a command is that command's (tests hold both) ([0368](decisions/0368-nothing-lost.md)).
- A command that changes an object's group keeps the object where it is, through `move_staying` ([0331](decisions/0331-regrouped-shapes-stay-where-they-are.md)).
- Drags follow the pull: measured from what they change; "right for more" only as a fallback (CR 16, [0039](decisions/0039-drags-follow-the-pull.md)).
- A new kind of drag is named in `Workbench::drag_under_way`, so no key can tangle it ([0328](decisions/0328-keys-while-dragging.md)).
- Z is up everywhere; only `fileio` converts on export ([0012](decisions/0012-z-up-axes.md)).
- One development file format (CBOR) until the first public release: new settings get a standard value instead of a new version; older files still open. This replaces DESIGN.md §8's "every change bumps the version" for now ([0126](decisions/0126-rework-and-first-use.md)). A feature an older app would drop without a word on saving gets a new version instead (booleans: version 40, [0135](decisions/0135-live-booleans.md); curves: version 41, [0138](decisions/0138-curves-sweep-lathe.md); extended in place with point handle kinds before its release, [0139](decisions/0139-spline-editing.md); improved bevels: version 42, [0141](decisions/0141-improved-bevel.md); the modifier stack: version 43, and one more for each new kind of modifier, [0142](decisions/0142-modifier-stack-and-remesh.md); collision in parts: version 52, [0151](decisions/0151-collision-hulls.md); the project's kit grid: version 61, [0160](decisions/0160-kit-helpers.md); modifier ids and the Levels panel's levels: version 63, [0165](decisions/0165-levels-panel.md)).
- No "arrives later" placeholders on screen, and menu paths in tooltips must exist; `ui/src/text_checks.rs` and `workbench/menu_walk_tests.rs` (every "A → B" in the app and the manual, against the real menus) test both ([0126](decisions/0126-rework-and-first-use.md)).
- Exported files hold no usernames or local paths; no telemetry ([ARCHITECTURE.md](../ARCHITECTURE.md#security)).

## Tests

- Every batch gets tests: normal, edge, failure, regression, round trip, fuzz and benchmarks as relevant (CLAUDE, [CONTRIBUTING](../CONTRIBUTING.md#testing-two-sign-offs-per-pull-request)).
- A bug fix adds a test that reproduces the bug; a feature adds tests for its behaviour (CR 13).
- Every mesh operation is tested on degenerate input too: n-gons, zero-length edges, open borders, non-manifold shapes (workspace CLAUDE).
- Anything that reads a file format gets a round trip and a fuzz target (CR 8, CONTRIBUTING).
- Run the whole suite and report the results in the pull request (CLAUDE).
- Before a pull request: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, `cargo deny check` (workspace CLAUDE, [CONTRIBUTING](../CONTRIBUTING.md#setting-up)); GPU tests with `REQUIRE_GPU=1` and the window smoke test where possible.
- If rustup can't download the pinned toolchain, use `RUSTUP_TOOLCHAIN=stable` when the versions match (CLAUDE).

## Documentation

- A change isn't done until its documents are: code comments, crate READMEs, ARCHITECTURE.md, CONTRIBUTING.md, DESIGN.md, decisions, manual, CHANGELOG.md, the tracker and history in [PROGRESS.md](PROGRESS.md), RENAMING.md, and this page and [SPEC.md](SPEC.md) as the table says (CR 14, [CONTRIBUTING](../CONTRIBUTING.md#documentation-rule)).
- The user manual is required for anything a user would notice, in the same pull request, following [the template](manual/_template.md) and DESIGN.md §11's page shape (CLAUDE).
- The manual describes only what exists in `main`; plans live in DESIGN.md (DESIGN.md §11).
- Write for someone rusty at 3D: explain why as well as how, and link terms to [concepts](manual/concepts.md), adding new ones there (CLAUDE).
- One plain-language line in the root `CHANGELOG.md` per user-facing change; CI fails a code change without one (DESIGN.md §11, `ci.yml`).
- Update the progress tracker and history in [PROGRESS.md](PROGRESS.md) when a milestone completes (CLAUDE).
- The front page (`README.md`) says what the app is and how to get it, in under 400 words, and every word on it is the project lead's to decide ([0373](decisions/0373-the-front-page.md)).
- Use the app's own names (Attributes panel, Objects panel, Paint select, Snap to), one meaning per label, and "pieces", not "islands" ([0046](decisions/0046-our-own-names.md), [0126](decisions/0126-rework-and-first-use.md)).

## Naming and renaming

- Never hardcode the app's name: use `crates/app/src/branding.rs` (`APP_NAME`, `APP_SHORT_NAME`, `APP_ID`, `PROJECT_EXTENSION`, `MANUAL_URL`) (CR 15, CLAUDE).
- Crate and module names stay generic (`mesh`, `scene`, `uv` and so on) ([0003](decisions/0003-layered-crates.md)).
- Any new place the name must appear gets a line in [RENAMING.md](../RENAMING.md) in the same pull request (CLAUDE).
- In documents, write "the app" except where the name reads naturally (workspace CLAUDE).
- The app never shows another program's name in its commands, schemes or settings (DESIGN.md §5.1).

## Licensing and assets

- The app is GPL-3.0-or-later; every crate's `Cargo.toml` says so ([0004](decisions/0004-gpl-license.md), workspace CLAUDE).
- Dependencies stay permissive: MIT, Apache-2.0, BSD, Zlib, ISC, Unicode, BSL-1.0, OFL for fonts ([0004](decisions/0004-gpl-license.md), DESIGN.md §9, [deny.toml](../deny.toml)).
- Never GPL, LGPL, AGPL, non-commercial-only licences or the Autodesk FBX SDK (DESIGN.md §9).
- Check a crate's licence before adding it, and keep `cargo deny` passing (workspace CLAUDE).
- Fonts, icons and images built into the app need their licence text in `licenses/`, listed in [licenses/README.md](../licenses/README.md) ([CONTRIBUTING](../CONTRIBUTING.md#third-party-material)).
- Copy behaviour, never assets: no icons, images, names or code from Cinema 4D, 3ds Max or other proprietary software (CLAUDE, [CONTRIBUTING](../CONTRIBUTING.md#licensing), DESIGN.md §5.2). File formats come from public specifications.

## Controls and keys

- Only the tool keys come from Halberd: Q select, W move, S scale, R rotate, T all gizmos, B new shape ([0019](decisions/0019-only-the-tool-keys-come-from-halberd.md)).
- Ask the project lead before adding keys or mouse actions: a recommended choice (common in 3D programs, no clashes), alternatives, and anything easy to confuse explained ([0028](decisions/0028-ask-about-controls.md)).
- If the project lead can't answer, use the recommended choices and say so at the top of the pull request ([0028](decisions/0028-ask-about-controls.md)).
- Keys already built stay unless the project lead asks; further key changes wait for the key audit document's ticks ([0028](decisions/0028-ask-about-controls.md), [0126](decisions/0126-rework-and-first-use.md)).
- Ctrl adds to the selection and Shift removes, as standard; fixed (DESIGN.md §10, Phase 9).
- A tool with a count gets Ctrl + wheel while in use: add it to `Tool::has_wheel_count` and `Workbench::wheel_count`, and list it on its manual page ([0048](decisions/0048-ctrl-wheel-changes-a-tools-count.md)).
- Viewport navigation keeps its own schemes ([0015](decisions/0015-navigation-schemes.md)).
- A new command can be found: in command search (a test walks every menu and looks for each entry) and on a manual page (the [pull request template](../.github/pull_request_template.md)'s newcomer check).

## Builds and CI

- `ci.yml` runs on every pull request and every change to `main`: formatting, clippy, tests on Windows, Linux and macOS, API docs, the window and GPU test, the glTF Validator and Godot import of exported files, `cargo deny`, release builds and the changelog check. All must be green to merge ([ARCHITECTURE.md](../ARCHITECTURE.md#checks), [CONTRIBUTING](../CONTRIBUTING.md#pull-requests)).
- `heavy.yml` runs the heavy-mesh check when started by hand (at the end of each phase and when the project lead asks), never on a schedule or on pull requests ([ARCHITECTURE.md](../ARCHITECTURE.md#checks)).
- `docs.yml` publishes the API reference when `main` changes.
- Each pull request's builds are kept as artifacts for the project lead to try (pull request template).
