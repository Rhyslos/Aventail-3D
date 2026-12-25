# 0331. Shapes stay where they are when they are grouped, ungrouped or dragged between groups

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0030](0030-transform-gizmos.md), [0325](0325-apply-transforms-keeps-its-promise.md)

## Problem

An object's place counts from the group it is in. Grouping, ungrouping and dragging a row to another group in the Objects panel kept the *numbers* (2 m to the right, turned 30°), so when the group itself had been moved, turned or scaled, the object jumped to somewhere else. The status bar said so, which explains a surprise but doesn't take it away. Every other 3D program keeps the shape where it is.

## Options

1. **Keep the numbers,** as before: simple, and right only while no group was ever moved.
2. **Ask each time,** or offer both: a question in the middle of tidying up.
3. **Keep the place and change the numbers (chosen).**

## Decision

**Group, Ungroup and dragging a row keep every object where it is seen.** The new position, rotation and scale are worked out from where the object is in the world and where its new group is (`Transform::placed_in`), in the same undo step. Of the ways to write a turn, the one nearest the old numbers is taken, so a turn of 370° doesn't become 10°.

**A move within the same group changes no numbers.**

**When it can't be exact.** A group that was turned *and* stretched more one way than another makes what is inside it lean. A position, a rotation and a scale can't say "leaning", so an object taken out of such a group is put as near as those three can, with its pivot exactly where it was, and the status bar says it is as near as can be. Applying the rotation and scale of the shapes first, then those of the group, keeps everything exactly ([the manual](../manual/objects.md) says how).

**A group flattened to nothing** (a scale of 0 one way) has no place inside it to work out, so the numbers are kept, as before.

**Live mirrors stay where they are.** A mirror's plane belongs to the shape and goes with it, so both halves stay in place.

**Instances stay where they are.** An instance has a place of its own. Regrouping the original doesn't move its instances, and regrouping an instance keeps that instance in place; both still follow the original's shape.

**Pasting** keeps the numbers, as before: a copy pasted into another group takes the place there that the original had in its own, and pasting into another project has no "where it was".

**Scripts** follow the same rule: `Scene:group` is the same command.

## Consequences

- One commit, which can be taken back alone.
- Old projects open just as they were saved: only what is regrouped from now on is worked out this way.
- `Command::Move`, `Group`, `Ungroup` and deleting a joined shape's original go through `move_staying` (`scene/src/command.rs`); a new command that changes an object's group uses it too.
- Tests: `scene/src/regroup_tests.rs` (groups in groups, turned, mirrored, stretched, flat, mirrors, instances, undo).
