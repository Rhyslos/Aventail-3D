# 0325. Apply transforms keeps its promise, or says why not

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0089](0089-apply-transforms.md)

## Problem

Apply transforms promises that the object looks exactly the same (0089). It changed the shape and left the live mirror, the modifiers and the instances as they were, though all three work in the shape's own space (review finding C12): a mirrored half jumped, a 2 cm bevel on an object scaled three times became a third as wide, and instances changed size and place with the shape.

## Options

1. **Refuse on anything with a mirror, a modifier or an instance.** Safe, but most objects worth applying have one.
2. **Bake them all in first.** Keeps the look and loses what makes them live, unasked.
3. **Give each the same change where it can take it, and refuse with the reason where it can't (chosen).**

## Decision

- **Live mirror:** its planes move with the shape. Refused when they would no longer lie along the object's axes (a turn that isn't a quarter one, a lean).
- **Modifiers:** lengths grow with the scale (a bevel's width, a shell's thickness, a voxel's size). Subdivide and Lattice follow anything. The others are refused under an uneven scale, and those that work along the shape's axes (Displace's noise, Bend, Array, Remesh, Scatter) under a turn too. One that is switched off never stands in the way; it stays as it is.
- **Levels of detail** with modifier settings of their own are treated the same.
- **Instances** of the object are placed so they stay as they look. Refused when one would have to lean.
- The refusal says which one, why, and what to do. Nothing is changed, for any of the objects selected.

## Consequences

- What was applied before stays as it is.
- With a refused object among several, none is applied: take it out of the selection, or do what the message says.
