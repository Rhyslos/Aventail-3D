# 0317. Made for Windows only

- **Status:** Accepted
- **Date:** 2026-12-23

## Problem

Every pull request built and tested the app on Windows, Linux and macOS (since Phase 0, [decision 0001](0001-record-decisions.md)'s workflow). GitHub often has no Mac machine free: its Mac jobs were cancelled or left waiting again and again, holding finished work back for hours, and each had to be run again by hand.

On 2026-12-23 the project lead said to stop: "This software is never gonna run on those machines. It's only me who'll run it on my windows machine."

## Options

1. **Windows only in the automatic checks (chosen).** The tests and the program are built on Windows. The checks that only happen to run on a Linux machine stay there.
2. Keep Linux, drop only macOS. Rejected: nobody uses a Linux build either.
3. Move every check to Windows machines. Rejected: they are slower to get, and they have no software graphics driver set up for the window and GPU tests, which are the only automatic check of what the viewport draws.

## Decision

- **The app is made for Windows.** No Linux or macOS builds are made, tested or handed out.
- **CI:** `Tests (Windows)` and `Build (Windows)` replace the three-platform jobs. Releases were Windows only already ([decision 0169](0169-installing-and-updating.md)).
- **These checks stay on Linux machines,** because those are the quickest to get: formatting, lint, the API documentation and user guide, licences and security, the exported-files check (glTF Validator and Godot), the nightly heavy-mesh check, and the window and GPU tests, which need Mesa's software graphics driver. None of them makes a build for anyone to use.
- **The code still has to build on Linux,** because the development machine Claude works on is Linux and those checks run there. So nothing is taken out of the code, and platform-specific code keeps its `cfg` lines.
- **The manual** no longer offers Linux and macOS downloads. Its notes on Linux and macOS keys and folders stay until a later tidy-up; they are harmless and true of the code.

## Consequences

- Pull requests no longer wait for a Mac machine.
- A mistake that only breaks macOS won't be noticed. One that breaks the Linux build still is, by the lint and window jobs.
- Bringing either platform back is adding it to two lists in `ci.yml`, then fixing whatever broke meanwhile.
