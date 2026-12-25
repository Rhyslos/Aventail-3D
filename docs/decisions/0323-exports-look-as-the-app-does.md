# 0323. Exports look as the app does

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0072](0072-gltf-export.md), [0201](0201-outlines.md), [0205](0205-vertex-colour-painting.md), [0211](0211-height-and-normal-painting.md)

## Problem

The December 2026 review compared what the viewport shows with what the exported files say, and found places where the two part (C5, C11, C18, C19). In each the app's own picture is what the person made, so the file has to follow it.

## Vertex colours (C5)

The app lays vertex colours over the material's colour, by their alpha (Display → Surface → Vertex colours). glTF multiplies them with it, and with its texture. Green painted on a red material was black, the standard grey darkened everything, and after *From the texture* the picture was multiplied by itself.

Options:

1. **Export what the app shows (chosen).** The vertex colours are the colour: the material they go out with is white.
2. **Multiply in the viewport too.** It would change how every shape with vertex colours looks in the app, and green on red would be black there as well.
3. **Divide the material's colour out of the vertex colours.** Impossible where the material is dark, and dull where it isn't.

Decided:

- Each vertex colour goes out laid over its material's colour; its alpha stays beside it for a game's own shaders.
- The material is white for those shapes. When other shapes use the same material without vertex colours, it keeps its colour and name, and the white one is written beside it as `name-vertex-colours`.
- **A painted texture wins:** where a material has one, the shape goes out with the texture alone, as **Painted** shows it, and without its vertex colours. With **Textures → Leave out**, the vertex colours go out instead.

## The strength of a normal map (C11)

A painted height is so many millimetres of surface (`HEIGHT_DEPTH`, 0.5 cm from black to white), and the viewport shows it so. The exported normal map took the project's texel density for the size of a texel, whatever the shape: the same map for a 20 cm cube and a 5 m one, from 2.7 times too weak to 9 times too strong.

- The slope is worked out **where the texture lies on the shapes**: for each triangle, how far a texel right and a texel up go over it, with the object's own size and scale, and with leaning or stretched UVs.
- Where two shapes share the same texels at different sizes, the first in the Objects panel counts. Texels no shape covers keep the project's density.
- Maps baked in **File → Bake…** come from real shapes, and were right already.

## Outlines on scaled objects (C18)

The shell's thickness was multiplied by the object's scale in glTF (three times too thick on an object three times as big), though not in OBJ or the viewport. The shell is now pushed out by the width divided by what the node does to it, along each axis; the Godot shader beside the file does the same.

## Leaning objects (C19)

A turned object inside an unevenly scaled one leans: its axes are no longer square to each other. A glTF node holds a place, a turn and a scale, and glTF forbids any other matrix. Such an object's node is now only placed and turned (and mirrored if it was), and its points carry the size and the lean. Every other object's node keeps its scale, as before.

## Consequences

- Models exported before look different after the next export: truer to the app. Nothing in the project changes.
- **Godot 4.7, 4.7.1 and 4.7.2** import a mesh of one material with its vertex colours turned off (found while checking this in Godot 4.7.2; 4.6 and Godot's newest source are right). The manual says what to tick.
- Between two corners of different colours, engines blend in light and the viewport in the colours as seen on screen, so the middle of a blend is a little lighter in a game. Left as it is: changing it would change the viewport's look.
