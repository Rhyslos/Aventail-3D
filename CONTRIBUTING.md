# Contributing to Aventail 3D

Thanks for your interest. Aventail 3D is a hobby project with high standards for stability and feel; these rules keep it that way.

## Who can contribute

**Aventail 3D isn't accepting outside contributions: it is too early in development.** The design still changes quickly, and the project is built by its creator with AI assistance. Pull requests from others won't be merged; please don't spend time on them.

**Bug reports and ideas are welcome** through Issues.

Keeping the copyright in one place keeps every future option open for the project (see [decision 0004](docs/decisions/0004-gpl-license.md)). If that changes, contributors will be asked to sign a Contributor License Agreement first, and this section will say so.

The rest of this guide describes how the project itself is developed.

## Setting up

1. Install Rust with [rustup](https://rustup.rs). The exact Rust version is pinned in `rust-toolchain.toml` and installs automatically.
2. Clone the repository and run the commands below in its folder. The first build downloads the dependencies and takes a few minutes.

```
cargo run -p app                # build and start the app
cargo test --workspace          # run all tests
cargo clippy --workspace --all-targets -- -D warnings   # lint
cargo fmt --all                 # format
cargo doc --workspace --no-deps --open                  # read the API docs
cargo run -p user-guide -- --check                     # check the manual makes a good user guide
cargo run -p user-guide -- target/user-guide           # build it, then open target/user-guide/index.html
cargo test -p user-guide                               # its tests; the one in a browser needs Chrome (GUIDE_BROWSER names another)
```

You don't have to build it to try a change: Windows builds are attached to every pull request and change on GitHub, under the Actions tab.

Optional, matching CI: `cargo install cargo-deny` and run `cargo deny check`.

GPU rendering tests (`cargo test -p render --test gpu`) draw real frames and check their pixels. Without a GPU they skip with a note; set `REQUIRE_GPU=1` to make a missing GPU a failure instead, as CI does.

The window smoke test (Linux only) opens the real window on a virtual screen, as CI does: it checks the 3D view (background and the test cube), picks a mode with a click, quits with File > Quit (answering the unsaved-changes question), checks the panel layout was saved, and opens a project given on the command line. Pass the app's name (`APP_NAME` in `crates/app/src/branding.rs`) as the window title:

```
sudo apt-get install xvfb xdotool imagemagick mesa-vulkan-drivers libxkbcommon-x11-0
cargo build -p app
xvfb-run -s "-screen 0 1440x900x24" tools/smoke/window-smoke.sh target/debug/aventail "Aventail 3D" smoke-output
```

The exported-file checks (the glTF Validator and a Godot import, run by CI on every pull request) can be run locally too: see *Checks* in `ARCHITECTURE.md`.

## What is written where

- [User manual](docs/manual/SUMMARY.md): how to use the app
- [docs/PROGRESS.md](docs/PROGRESS.md): what is done, what comes next, and the history
- [DESIGN.md](DESIGN.md): what the app is, the interface plan and the full roadmap
- [ARCHITECTURE.md](ARCHITECTURE.md): how the app is put together
- [CHANGELOG.md](CHANGELOG.md): what changed
- [docs/decisions](docs/decisions/README.md): why major choices were made
- [docs/SPEC.md](docs/SPEC.md) and [docs/RULES.md](docs/RULES.md): what the app does now, in short, and a one-page digest of the rules in force
- [SECURITY.md](SECURITY.md): how to report a vulnerability

## Third-party material

Anything embedded in the program itself (fonts, icons, images) needs its license text in `licenses/`, listed in `licenses/README.md`; that folder ships with every build. Code libraries are covered by `cargo deny`, and must use a permissive license even though the app itself is GPL.

Never add material copied from Cinema 4D, 3ds Max or any other proprietary software. Recreating layout and behaviour is fine; copying icons, images, names or code is not.

## Ground rules

A pull request that breaks one of these is sent back, however good the feature.

**Structure**

1. **One crate, one job.** New code goes in the crate whose job it is (see each crate's README). If none fits, propose a new crate first.
2. **Dependencies point down only.** The mesh knows nothing of the scene; the core knows nothing of the GPU or UI; tools and the UI change the scene only through commands. `tools/layer-check` enforces this.
3. **Small units.** As a guide: files under about 500 lines, functions under about 60.
4. **Narrow public surface.** Expose as little as possible from each crate.
5. **Reuse before writing.** Check whether a crate already does it.

**Safety**

6. **No `unsafe` code** without a decision record. The workspace denies it; the only exception so far is the Windows keyboard-focus fix in `app/src/platform.rs` ([decision 0026](docs/decisions/0026-windows-keyboard-focus.md)) and what else is asked of Windows there (decisions 0267 and [0359](docs/decisions/0359-colours-from-any-screen.md)), which allows it on that one module.
7. **No crashes on bad input.** Library code never uses `unwrap`, `expect` or `panic!` outside tests (enforced by clippy). Return errors that explain the problem in plain words.
8. **Untrusted files are hostile.** Every reader checks sizes and counts before allocating, and gets a fuzz test.
9. **One owner for the scene.** Only the interface thread changes it, through commands; background jobs send messages.
10. **Never lose work.** Saving writes to a temporary file and swaps it in; edits are undoable; base object settings stay editable.

**Working with existing code**

11. **Read before changing:** the crate's README and tests first.
12. **Change the smallest thing that works.** Refactors get their own pull request.
13. **Tests move with the code.** Bug fixes add a test that reproduces the bug; features add tests for their behaviour.
14. **Documentation changes with the code.** See below.
15. **The app's name lives in `branding.rs`.** Never hardcode it; see `RENAMING.md`.

**Feel**

16. **Drags follow the pull.** A viewport drag is measured from what it changes (its facing, axis or middle), not a fixed screen direction; "right for more" is only the fallback when there is no way to follow ([decision 0039](docs/decisions/0039-drags-follow-the-pull.md)). New tools follow this, and their pull request says how.

## Every control says what it is

A screen reader has to be told what everybody else sees: a control's **name**, its **kind**, its **value** with the unit, whether it is **on, chosen or open**, and **why** it is greyed out ([decision 0369](docs/decisions/0369-every-control-says-what-it-is.md)). A test walks through the whole app and fails with the place of any control that doesn't.

**Nothing to do** for the toolkit's own controls with a label before them (`ui.label`, then `NumberField`, `NumberSlider`, a drop-down, a tick or a text field, on one line): the label names them. `dialog::row`, `segmented`, `drop_down`, `paint_bar::fill_field`, `palette::icon_button` and the steppers do all of it too.

| What you make | How it is told |
| --- | --- |
| A control drawn by hand | `response.widget_info(...)` with its kind and name, right after `allocate` or `interact` |
| One whose words say nothing alone ("16", "×") | `focus::call(response, "Remove row 2")` |
| A switch, or one of several tools | `WidgetInfo::selected`; on the palettes `ButtonState::Active` and `Off` |
| A choice, name and value apart | `focus::tell_choice` |
| Something that is greyed out | `ui.add_when(ready, why, widget)`, `ui.show_when(ready, why, ...)`, or `.greyed_because(why)` |
| A section that folds, a button that opens a list | `show_told` for a `CollapsingHeader`, `focus::tell_open`, `focus::tell_menu` |
| A list or a tree | `focus::tell_rows` for the whole, `focus::tell_entry` for each row, `focus::tell_about` for what else the row shows |
| A bar or a panel | `focus::part`, with a name no control has |
| A canvas | `focus::tell_canvas`, with a sentence that says what is on it |
| Words that go somewhere | `focus::tell_link` |
| A line or a ground that is only drawn | `focus::quiet` |
| A colour | `colour_words::named` |

**The keyboard** ([decision 0371](docs/decisions/0371-the-keyboard-kept.md)). The frame, `Tab` and scrolling come by themselves. What you say:

| What you make | How |
| --- | --- |
| A row of buttons, a shelf of cards | One stop for `Tab`, by itself for what is drawn straight into a `focus::part` with the role of a toolbar; `focus::together(ui)` for what is drawn straight into any other `ui`; else inside `focus::one_stop` |
| Many like parts, each with settings of its own (levels of detail) | Each inside `focus::one_of_many`: `Tab` goes through the one in use |
| A menu, or a list in one | `dialog::menu` or `focus::menu_button` instead of `ui.menu_button` (a test fails on any other) |
| A part that scrolls | `show_in_sight` instead of `show` (a test fails on any other) |
| A bar or a panel | Drawn inside `focus::in_part`, with a `focus::Part`: `F6` goes to it ([decision 0375](docs/decisions/0375-into-the-interface.md)). A panel of the dock and what floats over a view are parts by themselves |
| What a right click opens | `right_click_menu` instead of `context_menu` (a test fails on any other): `Shift + F10` opens it too. A row that a right click chooses asks `focus::right_clicked` |
| A key that means something else in one part than in the rest | Asked for with `focus::keys_go_to`, never by where the mouse is, and named in `Workbench::own_keys` |
| A key of the app | Read unless `focus::typing` (not `in_use`): it works with the keyboard on a button |
| A control that uses the arrow keys itself | Drawn inside `focus::with_arrows`; `NumberField` and `NumberSlider` are |
| A field that is there only while something is typed | `focus::then_to(ctx, field, row)`: who gets the keyboard afterwards |
| A small button that repeats what a key does on its neighbour | `focus::for_the_mouse` |

A new panel, window, tool or page is opened in `crates/ui/src/workbench/access_tests/` (`places.rs`, or `second.rs`), so that the walk comes past it.

## Bars that fit

A larger interface leaves a bar less room. **Nothing may be cut off, covered or out of reach** at any interface size from 75 to 200%, down to a window of 480 x 300 points ([decision 0370](docs/decisions/0370-bars-that-fit.md)). A test walks through every layout at every size and fails with the place (`access_tests/fits.rs`); `every_place_fits` does so for every window and menu, by hand at the end of a phase.

| What you make | How it fits |
| --- | --- |
| A button on a palette or a tool row | Give it its `overflow::Use` (how much it is used); it goes behind » by itself |
| A new bar of buttons | `overflow::fitting` says which have room, `overflow::more` draws the » button and its list, `overflow::entry` a row in it |
| A menu on a menu line | `dialog::menu`; anything else on such a line asks `overflow::has_room` first |
| A bar of words over a canvas | `overflow::WordBar`: a second line when one is too short |
| A row in a side panel | `ui.horizontal_wrapped`, `fitting::settings_grid` or `fitting::side_row`; a drop-down with `.truncate()` |
| Something in a corner of the view | Ask `viewport::chrome::Room`, and have it in a menu too |
| A window | `dialog::Dialog`: it scrolls by itself |
| A new panel | Say in `layout::folded` whether it is a view; the others share a place in a small window |

## Documentation rule

A change is not done until its documentation is.

| Document | Update when |
| --- | --- |
| Code comments (`///` and `//!`) | The item changes. Missing docs fail the build. |
| Crate `README.md` | The crate's purpose or limits change |
| `ARCHITECTURE.md` | A crate is added, removed or moved, or a data flow changes |
| `CONTRIBUTING.md` | Tooling or rules change |
| `DESIGN.md` | Scope, the UI spec or the roadmap changes |
| `docs/decisions/` | A major choice is made or reversed |
| User manual (`docs/manual/`) | Anything a user would notice. Follow `docs/manual/_template.md`. |
| `CHANGELOG.md` | Any change a user would notice |
| `docs/PROGRESS.md` (progress tracker and history) | A milestone or gate is completed |
| `README.md` (the front page) | The project lead asks for it: every word on it is theirs to decide. Under 400 words, and its links and pictures must exist (`cargo test -p user-guide --test front_page`, [decision 0373](docs/decisions/0373-the-front-page.md)) |
| `RENAMING.md` | The app's name appears somewhere new |
| `docs/SPEC.md` and `docs/RULES.md` | Something a user would notice is added or changed (SPEC), or a rule changes (RULES) |

## Testing: two sign-offs per pull request

1. **Code tests** by the author: normal cases, edge cases, failure cases (bad input gives an error, never a crash), a regression test for every bug fixed, round trips for anything that reads and writes a format, fuzz targets for new file readers, benchmarks for code on a performance path. The heavy-mesh check (`tools/heavy/heavy-check.sh`, a 3-million-polygon object, DESIGN.md §4.8) is not run on every pull request: it runs at the end of each phase as part of the gate, and whenever the project lead asks ([decision 0033](docs/decisions/0033-heavy-mesh-safeguard.md)). Run formatting, lint and the tests of the crates you changed, and report the results in the pull request; CI runs the full suite, and nothing merges unless all of it passes ([decision 0352](docs/decisions/0352-faster-rounds.md)).
2. **Functional test** by the project lead: the "how to test" list in the pull request, tried in the app (and in Substance Painter or Godot when export is involved).

Both must pass before merging.

## Pull requests

- One milestone or one fix per pull request, on its own branch (for example `phase1/viewport-camera`).
- Fill in the pull request template: what changed, test results, docs updated, how to test.
- All CI checks must be green, on a branch that holds the newest `main`: the Windows build goes out straight after the merge ([decision 0352](docs/decisions/0352-faster-rounds.md)).
- Commit messages: a short summary line in the imperative ("Add extrude tool"), then details if needed.

## AI assistance

Much of the code is written with AI assistance (Claude by Anthropic), and commits say so with a `Co-Authored-By` line. AI-written changes follow exactly the same rules and reviews as anyone else's.

## Licensing

The project is licensed under the GNU General Public License v3.0 or later; see [LICENSE](LICENSE) and [NOTICE](NOTICE). You may use, change, share and sell the app, as long as versions you distribute stay open under the same license. Anything you make with it is yours. Write your own code: nothing copied from proprietary 3D software. File formats are implemented from public specifications.
