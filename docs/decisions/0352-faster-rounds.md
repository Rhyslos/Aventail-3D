# 0352. Faster rounds

- **Status:** Accepted. Replaces part of [0169](0169-installer-and-updates.md) (when a build is published)
- **Date:** 2026-12-28

## Problem

A round of work took about five hours, and little of that was making the thing. Measured on the painter's seventh round (4 hours 50 minutes): about 25 minutes writing the code, 40 minutes waiting for the round before to finish its checks, 35 minutes on the heavy-mesh check, 75 on example pictures and 50 on running every test on the development machine, which has two processor cores.

GitHub then ran the same tests again. Everything there was done in about 14 minutes except the tests on Windows, which took 41 to 46: about 10 to compile and 31 to run, unoptimised, 15 of them for the interface and 9 for the files. After the merge it ran them a third time, and only then made the Windows build.

The project lead asked for this to be faster, and said yes to all four changes below (2026-12-28).

## Options

1. **Fewer tests.** Rejected: the tests are why the app feels solid.
2. **The same tests, run once and on more machines (chosen).** GitHub's machines are free for a public project.

## Decision

1. **The whole suite runs once per pull request, on GitHub.** On the development machine: formatting, lint and the tests of the crates that changed. Nothing merges unless every check on GitHub is green, on a branch that holds the newest `main`.
2. **The Windows tests are split over three machines** (`ci.yml`): the interface; files, paint and rendering; and everything else, which is written as "all but the others", so a new crate can't be forgotten. They are built with `opt-level` 1; debug assertions and overflow checks stay on.
3. **The Windows build is made and published straight after a merge** (`release.yml`), while the checks run on `main` beside it.
4. **The heavy-mesh check and full sets of pictures are made once a phase,** as [0033](0033-heavy-mesh-safeguard.md) says, not every round. A round still gets one or two pictures of the running app, and its manual page.

Measured on GitHub, the first run of the split against the one before it, the same tests:

| | Before | After |
| --- | --- | --- |
| The Windows tests, start to end | 46 min | 21 min (the longest part) |
| Running the interface's 2,347 tests | 895 s | 143 s |
| Running the files' 847 tests | 525 s | 62 s |
| Running painting's 326 tests | 99 s | 18 s |

About 14 to 16 of the 21 minutes were compiling with nothing kept from earlier runs; later runs start from what this one kept.

## Consequences

- A mistake in a crate nobody meant to touch shows up on GitHub, some minutes later, instead of on the development machine.
- A slowdown on heavy shapes may not be seen until the end of the phase, when it is harder to tell which round caused it. A round that knows it touches such a place says so in the plan.
- A build can be published before `main`'s own checks finish. They passed on the same code in the pull request, which is why the branch must hold the newest `main` first. If they fail on `main` all the same, the next build mends it.
