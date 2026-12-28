# 0359. Colours from any screen

- **Status:** Accepted
- **Date:** 2026-12-28

Builds on picking colours ([0183](0183-colour.md)). Adds one more thing the app asks of Windows directly, by the rule of [0005](0005-safety-lints.md) and [0026](0026-windows-keyboard-focus.md).

## Problem

The project lead, on 28 December 2026: "if possible, if we can extend the color picker to pick any color on any monitor outside the app, so if there is a specific color i find on google, or any color pixel from an image, it can be selected". `P` takes colours only from the model, the UV Editor and the reference picture ([0355](0355-a-reference-picture.md)).

## Options

1. **Hold the eyedropper and drag to the spot** (chosen). While a mouse button is held, Windows keeps giving the mouse to the window it was pressed in, so the program under it gets no click. A plain click on the button, and `P`, work as they did.
2. **Click the button, then click the spot.** That second click would land in the other program: a link followed, a window raised. Preventing it takes an invisible window over all screens.
3. **A picture of all screens to pick from:** more to build, and it reads far more of the screen than one pixel.

## Decision

- **Hold an eyedropper, drag anywhere, let go.** That is the eyedropper in the tool row (or the left bar) and **Pick (P)** in the colour picker. While it is held, a patch in the app's window shows the colour under the mouse and its hex number, beside the mouse or at the window's edge nearest to it. **Esc** ends it without a colour, and so does the app losing the keyboard.
- **It takes what is on the screen,** light and shading included, over the app's own views too. For the paint's own colour there is `P`.
- **The call to Windows** is in `crates/app/src/platform.rs`, the one place for such calls: where the mouse is (`GetCursorPos`) and one pixel of the screens (`GetDC`, `GetPixel`, `ReleaseDC`), through `windows-sys`, which the app has. What the answer means is worked out in `screen_colour.rs`, without `unsafe`.
- **It is read only while the button is held and dragged,** one pixel for each picture the app draws. Nothing of it is kept, written or sent, but the colour he takes.

**Several screens.** The window library makes the app aware of each screen's scaling, so the mouse's place and the screens' picture count the same pixels, below zero on a screen left of or above the first one.

## Not known

- **It hasn't been tried on Windows.** The machine it was built on has none. The drag, Esc and the colours' order are tested there with the reading stood in for; that the mouse stays with the window was read in the window library's source.
- **HDR screens.** Windows hands programs like this one a version of the screen turned into ordinary colours, so a colour can be a little off there.

## Consequences

- On Linux and in tests the eyedropper only works by click, as before.
- A program may protect its window from being read (some video players do). There the colour comes out black.
