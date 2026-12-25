# 0330. Long work is done in the background, one way for all of it

- **Status:** Accepted
- **Date:** 2026-12-25
- **Follows:** [0163](0163-saving-and-exporting-in-the-background.md), [0189](0189-paint-follows-the-model.md), [0191](0191-texture-size-without-blur.md), [0245](0245-explained-auto-unwrap.md), [0302](0302-scripts-change-the-scene.md), [0327](0327-room-in-memory.md)

## Problem

Some work took seconds to minutes with the window standing still, nothing said and no way to stop it, so it looked like a crash (the December 2026 review, P1, P4, P5, P7 and others): moving paint with a shape that was changed, unwrapping, suggesting seams, lightmaps, packing, and mixing a big texture at every step of an opacity slider. Graph fills, saves, heavy modifiers and texture bakes were in the background already, each with its own thread, progress and way of taking the result in.

## Options

1. **Give each its own background job,** as before: more ways of doing the same, each with its own gaps (what if the shape changes meanwhile?).
2. **Hold the whole project while work runs,** as scripts do ([0302](0302-scripts-change-the-scene.md)): simple and right, but nothing else can be done.
3. **One shared way, holding only what the work relies on (chosen).**

## Decision

**The shared piece.** `ui::background::Task` does one piece of work on a thread of its own, through `scene::caught`. `mesh::watch` is how the work says what it is doing and how far it is, and hears Stop: functions deep in the work ask `mesh::watch::stopped()` in their loops, and the same functions run unwatched anywhere else. A task nobody waits for any more stops.

**Short work stays immediate.** Work is started at once and the window waits up to 50 ms for it: done by then, it lands in the same frame. The status bar shows it only after a quarter of a second, so nothing flashes.

**Commands** (the UV tools, seams, Pack, lightmaps, Auto-unwrap, recipes, the bake check's fixes) run on a workbench of their own with a copy of the project (`Workbench::do_away`): the very code that ran before, so the very same result. What they did lands as one undo step (`Document::land`), with the shapes worked out there, so nothing is worked out twice. One runs at a time.

**Work that belongs to a change** (paint following the shape or the texture size) joins the undo step of that change, whatever was done since (`Document::execute_in_step`).

**What the work relies on is protected** (`Document::protect`): the objects a command works on; the paint, its shapes and what they are made from. A change to those is turned away with the reason; everything else goes on. So a result never lands on something newer than it was worked out from.

**Stop** is in the status bar, beside the progress, as for scripts. Esc doesn't stop it: it goes on doing what it does.

**A picture that takes long** (a whole big texture mixed again) isn't a job to stop: a small copy is mixed and shown at once, and the exact one once the setting has been left alone for a moment. A change of a small part of the texture (a stroke) is always mixed exactly, at once.

While work runs:

| What the person does | What happens |
|---|---|
| Changes the same object | Turned away, with the reason |
| Changes something else | Goes on; both stay, each its own undo step |
| Undo | The newest thing goes first: a command with nothing done since simply stops. Undoing the change that paint follows stops the paint's work too; redoing it starts it again |
| Deletes the object | Turned away, with the reason |
| Switches tab | The work goes on and lands in its own tab, which stays awake meanwhile |
| Closes the tab, opens another project, quits | The work ends; nothing of it is kept |
| Saves or exports | A command: the project as it is, without it. Paint still behind its shape: the save waits, says so, and starts by itself |
| A backup or emergency copy is due | The same: none is made of a shape without its paint |
| Starts another command, or a script | Turned away, with the reason |
| The work goes wrong | Nothing changes, the status bar says so, and it isn't tried again by itself |

## Choices to check

Made for the project lead (decision 0028):

- **Stop while paint follows a change** leaves the change and leaves the paint where it was on the texture; Ctrl + Z then takes the change back. (Undoing the change along with the paint would throw away modelling nobody asked to lose.)
- **Ctrl + Z while a command is worked out** stops it, as the newest thing done.
- **Changing the same object is turned away,** not queued.
- No new keys or mouse actions.

## Consequences

- New long work goes through `Task`, and its loops ask `mesh::watch::stopped()`.
- Undo steps have numbers (`StepId`), kept through undo and redo.
- A layer of edits that took over 50 ms to work out is kept when it changes (four an object), so undo and redo of an unwrap are immediate.
- Tests of everything else wait for the work; those of what happens meanwhile hold it at a gate (`ui`'s `long_work_tests`).
- Still on the interface thread: working recorded UV edits out again when an edit *below* them changes.
