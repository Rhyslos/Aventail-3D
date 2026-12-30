# 0370. Bars and panels that fit

- **Status:** Accepted
- **Date:** 2026-12-30
- **Follows:** [0362](0362-settings-faults-first.md) (Interface size), [0368](0368-nothing-lost.md) (the smallest window)
- **Changes:** [0061](0061-drawn-keyboard.md) and [0056](0056-shortcut-viewer.md) (the Keys window in a small window), [0126](0126-rework-and-first-use.md) (Coordinates on one line), [0159](0159-struts.md) (the arrow at the column's foot can be clicked), [0310](0310-sculpt-symmetry-and-masks.md) (where the Sculpt menu stands), [0368](0368-nothing-lost.md) (menus on two lines)

## Problem

A person who sees little makes the interface larger. The accessibility review of December 2026 did so and tried every layout. **At 200% on a laptop of 1366 x 768 much of the app couldn't be reached,** and it began at 125%:

- Bars ended at the window's edge, and their last buttons with them: Symmetry and the command search, which is the way round when something else is missing.
- Bars that float over the view lay over each other. In Paint three did.
- Coordinates kept Rotation beside the panel, with nothing to say so.
- The panels all kept their share. The 3D view was 35 points high in the smallest window, and Attributes showed its heading and no setting.
- The Keys window made its text smaller to fit, so that twice the interface made it a fifth larger. In a small Scripts panel words lay over words.
- The Sculpt menu came in after UV and pushed four others along.

The project's own rule was that nothing is cut off at 960 x 600. It was checked by eye, at 100%.

## Decision

1. **A bar of buttons that has no room for all puts those used least behind a » button at its end.** They are a list there, in the bar's order, each with its picture and name, used with the mouse or with keys. What is in use now, and the command search, always stay on the bar. This holds for the tools along the top, the modes down the left, the painting and sculpting tools, every line of menus, and a panel's tabs.
2. **Bars of words take a second line:** Coordinates, and the bars over the material canvases.
3. **When a window is too small for its panels side by side, they share one place, with tabs.** Under 880 x 540 points that place is beside the view; under 620 points of width the view is one of the tabs too, and in front. Two views stay side by side while there is room for two.
4. **The person's own arrangement isn't touched by that.** It is what is saved, and it is back when the window is large enough. Panels shown or put away meanwhile are so afterwards.
5. **The brush bars take a third of a small view at most.** Their numbers stand one by one then, as many as fit, and a button at the end brings the rest and puts it away.
6. **In a window under 330 points high the menus are behind one button** beside the project's tabs. The view gets the line.
7. **What stands in the view's corners shows where it has room:** dice, camera, grid spacing and the choice of mouse buttons are all in the menus too.
8. **The Keys window never writes smaller than the rest of the app.** Where the drawn keyboard would need that, it lists every key; the keyboard can still be chosen, and scrolls.
9. **The Scripts panel shows one part at a time** when it is under 420 x 200 points.
10. **The Sculpt menu is the last before Help,** so that no menu changes its place.
11. **What opens over the window fits it too.** The radial menu is a list, with the same keys, in a window lower than the ring (426 points); a window's rows put a name over its control where they don't stand side by side; and lists, right clicks' menus and pop-ups scroll. A tool's settings and those of the object under them scroll as one where there is hardly any height left for the second.
12. **A test walks through every layout** at 75, 100, 125, 150, 175 and 200%, in the smallest window and in a laptop's, and fails with the place's name on anything that is cut off, covered or out of reach, and on a 3D view that is too low.

**At 100% in an ordinary window nothing has moved.**

## Options for the panels

1. **Everything scrolls.** Nothing is lost, but five panels of three rows each need five scroll bars, and the view stays a slit.
2. **Panels fold to their headings.** One more thing to learn and to undo, and every arrangement a person makes needs its own rules.
3. **Chosen: one place with tabs.** Tabs are there already. It costs one click to change the panel, and each panel is large enough to use.

## Consequences

- How to add to a bar stands in [CONTRIBUTING.md](../../CONTRIBUTING.md#bars-that-fit): `ui::overflow` has the parts.
- All of this goes by the window's size in points. A larger interface and a smaller window are the same to it, and so will a larger text be, when that becomes a setting of its own.
- Where Windows' own scale and Interface size are both 200%, the smallest window is 240 x 150 points. The buttons are still reached there, but no size under 480 x 300 points is promised or tested.
- In a small window a panel can't be dragged to another place. It can in a larger one.
- Attributes is on top in some layouts and below in others. Those are the project lead's own pictures, and stay.
- The smallest text is 10 to 11 points in a few places at 100%. That is the next half of this round, with text size.
