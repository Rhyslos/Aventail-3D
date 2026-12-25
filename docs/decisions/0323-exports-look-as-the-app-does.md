# 0323. Exports look as the app does

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0072](0072-gltf-export.md), [0201](0201-outlines.md), [0205](0205-vertex-colour-painting.md), [0211](0211-height-and-normal-maps.md)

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
