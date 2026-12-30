# Saving and opening projects

> Save your scene as a project file (`.avtl`) and open it again later, exactly as you left it.

![The File menu](../screenshots/2026-10-11-file-menu.png)

## When to use it

Whenever you want to keep your work. A project file holds everything in your scene:
- every object, its name, where it sits in the Objects panel, and whether it's hidden;
- each shape's settings (so a cube is still a cube with editable size and segments when you open it again);
- plain meshes made with Bake into shape;
- each object's smoothing (smoothed by angle, and its angle) and its symmetry;
- edits recorded on top of shapes;
- what was selected.

Project files are only for this app. To take a model into Substance Painter or Godot, you *export* it (see [Export and import](export-and-import.md)); the project file stays your working copy.

## How to use it

1. **Save** with **File → Save** or **Ctrl + S**. The first time, a window asks for a name and a folder; the app adds `.avtl` to the name if you leave it out. After that, Ctrl + S saves to the same file without asking.
2. **Save under a new name** (to keep the old version, say) with **File → Save As…** or **Ctrl + Shift + S**.
3. **Open** a project with **File → Open…** or **Ctrl + O**, or pick one from **File → Open recent**, which lists the last eight projects you saved or opened (hover over one to see where it is). It opens in a new [tab](working-on-several-projects.md), and the view frames it; if the project in use is empty and untouched, it opens there instead. (A setting makes Open replace the project in the tab in use; see [Working on several projects](working-on-several-projects.md#settings).)
4. **Start again** with **File → New** or **Ctrl + N**: an empty scene, in a new tab (or the tab in use, if its project is empty and untouched).

The project's name is shown on its [tab](working-on-several-projects.md) on the menu bar. When there are changes you haven't saved, a dot in the accent colour appears before it, and the window's title gets a dot in front and "(unsaved)" after the name (for example "● crate.avtl (unsaved) — Aventail 3D"), so you can see it even in the taskbar. Before the first save the project is called *Untitled*.

**Closing the app:** use **File → Quit** or the window's **×**. With unsaved changes in several tabs, it lists them first and then asks about each in turn (see [Working on several projects](working-on-several-projects.md)). There's no key for quitting, on purpose: the keys you use all the time shouldn't be able to close the app by accident.

**You won't lose changes by accident.** If you start a new project, open another, or close the app with unsaved changes, the app asks first:

![The question asked before unsaved changes would be lost](../screenshots/2026-10-11-save-changes.png)

- **Save** (or **Enter**) saves, then carries on. If the project has never been saved, it asks where first; closing that window without choosing cancels everything.
- **Don't save** (or **Alt + N**) throws the changes away and carries on.
- **Cancel** (or **Esc**) goes back to your work.

**If a save fails, a bar over the view says so, and stays.** It says what is wrong in plain words, for example that there is no room left on the disk, and what you can do. Your work is still open; nothing of it is lost yet, and your last save is as it was.

- **Save as…** saves under another name or in another folder, such as on another disk.
- **Try again** saves to the same file once more, after you have made room or plugged the drive in.
- **Details** shows what the computer says about it, for somebody who helps you.
- **×** closes the bar. It goes by itself once the project is saved.

If the failed save was in another [tab](working-on-several-projects.md), the bar shows where you are, with **Go to its tab**. Without a mouse: `Tab` goes to the bar's buttons when you had pressed Ctrl + S, and `Esc` leaves them. Later, press `Space` and type *message at the top*.

**You can keep working while it saves.** A big project takes a few seconds to save, because the app reads every save back to check it opens. That happens in the background: the status bar says *Saving crate.avtl…* and, after a moment, how far it is, the window keeps drawing, and you can go on modelling. When it's done it says *Saved crate.avtl.* (or why it couldn't).

The save holds the project as it was when you pressed Ctrl + S: anything you change meanwhile isn't in it yet, so the title keeps its unsaved dot and the note says *Changes made while it was saving aren't in it yet.* Save again when you're ready.

While a save runs, another save, Open, New, Import or an export waits: the status bar says *Try again when it's done.* Closing the app waits for the save too, then closes (if the save failed, the app stays open so you can see why).

**Opening a big project happens in the background too.** The status bar says *Opening crate.avtl…*, and you can go on in the tab you have; **Stop** at the right end calls it off. If the project was to take the place of the one you have, and you change something meanwhile, it opens in a tab of its own instead, so your change isn't lost.

**When the file window doesn't open, you type the path.** Save, Save As, Open, Export…, Import… and Choose folder ask your computer for its own file window. On Linux that window comes from the desktop (its *file portal*, or a program called *zenity*); on a desktop with neither, nothing would come up. The app notices (the window gives nothing back at once, faster than anyone could close one) and says so in the status bar: *The system's file window didn't open…*. A small window opens instead with a box to type the path in, starting with the folder and name the file window would have offered:

- Type the full path, such as `/home/you/Models/crate`. **`~`** stands for your home folder (`~/Models/crate`). A project gets `.avtl` added if you leave it out, an export its format's ending (`.glb`, `.obj`).
- The line under the box says what's wrong while the path can't be used yet (*There's no folder there.*, *The folder … doesn't exist.*, *There's no file there.*), or warns *… is there already: it will be replaced.*
- **Save** (or Open, Export, Choose folder) or **Enter** uses it; **Cancel** or **Esc** calls it off, and with it whatever was waiting for the save (closing the app, say).

If you only closed the system's window quickly, the path window opens too: just cancel it.

**Saving is safe.** The app writes the new file next to the old one, checks it arrived whole, and only then puts it in place. So a crash or a full disk while saving never leaves you with a damaged project. The previous save is kept as a backup beside it, named like `crate.avtl.bak`: the app offers it by itself if the project is ever damaged. To open it at another time, rename it to end in `.avtl`.

**If the file was changed by something else, the app asks.** The same project may be open in a second window of the app, or a sync may have brought in a version from another computer. Saving over it would lose that work, so Save asks first (*crate.avtl has changed*):

- **Save as…** (or **Enter**) saves yours under another name, so both are kept. This is the safe choice.
- **Cancel** (or **Esc**) saves nothing for now.
- **Save over it** replaces the file with yours. It has no key, so it can't happen by accident. What was there is kept as `crate.avtl.bak`, until the next save.

**Backup copies cover the time between saves.** While you work, the app also saves backup copies of your scene in the background (every 5 minutes as standard, only when something changed). They never replace your project file. If the app ever closes without saving, it offers them back the next time it starts. See [Backup copies and crash recovery](autosave.md).

**Saving can export too.** When the project has a game project folder with **Export on every save** ticked, each save also exports the model into that folder, so Godot, Unity or Unreal Engine picks up the change. See [Export into a game project](export-and-import.md#export-into-a-game-project).

**Any amount of painting can be saved.** However many layers and maps you paint, what fits in your computer's memory can be saved, backed up and opened again. Heavily painted projects take longer: twenty layers painted all over at 4096 pixels take about 8 seconds to save on a slow computer, in the background while you go on working.

**Undo starts fresh** when you open a project: the undo history isn't saved in the file (yet). Saving doesn't clear it, so you can still undo after saving.

You can also open a project by giving it to the app when it starts (for example, from a terminal: `aventail crate.avtl`). Once the app is [installed](installing-and-updating.md), double-clicking a project file does the same.

## Settings

None of its own. Your preferences (accent colour, navigation and so on) are not part of a project: they belong to you, not the scene, and are kept in [Settings](settings.md). A few things that are part of the model are saved with it: the project's **units** (metres or centimetres), where every object's **pivot** sits ([Pivots and Edit pivot](pivots.md)), its [materials](materials.md), and its **game project folder** ([Export and import](export-and-import.md#export-into-a-game-project)). A new project starts in the units chosen in Settings.

## Shortcuts

| Action | Shortcut |
|---|---|
| New project | `Ctrl + N` |
| Open | `Ctrl + O` |
| Save | `Ctrl + S` |
| Save As | `Ctrl + Shift + S` |
| In "Save changes?": save / don't save / cancel | `Enter` / `Alt + N` / `Esc` |
| In "… has changed": save as another file / cancel | `Enter` / `Esc` |

On macOS, use `Cmd` instead of `Ctrl`.

## Tips and common problems

- **Problem:** a small *Save project as* (or *Open project*, *Export to*) window asks you to type a path. **Why:** your computer's own file window couldn't open: on Linux the app needs the desktop's file portal (`xdg-desktop-portal` with a desktop's portal package) or `zenity`. **Fix:** type the path there; to get the usual file window back, install one of those (your system's package manager has them).
- **Problem:** pressing Ctrl + S (or Open, or Export) does nothing but say *… Try again when it's done.* **Why:** a save or export is still running in the background, or a file is still being read, and the app does one at a time, so two can't get in each other's way. **Fix:** wait for the turning wheel in the status bar to stop, then try again.
- **Problem:** the bar says that the project isn't saved because "the file wouldn't have opened again". **Why:** a bug made the project into something the app couldn't read back, and the save was stopped before it could replace your previous save. **Fix:** your previous save is untouched, and your work is still open. Try undoing the last step and saving again, or use Save As under a new name. A copy of the unreadable save is kept beside the project (`name.avtl.unreadable`); please report the problem with it (**Report a problem…** in the bar, or **Help → Report a problem…**).
- **Problem:** Save says the file has changed, but you didn't change it. **Why:** another window of the app, a sync (OneDrive, Dropbox) or another program wrote to it after you opened or saved it here. **Fix:** choose **Save as…** with a new name, open the other version beside it, and keep what you need from each (copying between [tabs](working-on-several-projects.md#copying-between-projects) works).
- **Tip:** save often, and use Save As with a number (crate-01.avtl, crate-02.avtl) before big changes, so you can always go back.
- **Problem:** "Couldn't open … it was saved by a newer version of the app". **Why:** the project was saved by a newer version, in a format this version doesn't know yet. **Fix:** update the app.

  Projects open in every newer version, but once saved by a newer version they may not open in an older one: this version saves in format 115, which holds your painting, materials and scripts too, and each object's own smoothing, mirrors that belong to the object, [booleans](booleans.md), [curves](curves.md), improved [bevels](bevel.md), [modifiers](modifiers.md), and the [Subdivide](subdivide.md) modifier with its creases.

  (Newer versions always open projects from older ones. Projects with extrudes, insets, bevels, loop cuts, slits, pipe bends, Connect, Bridge, Weld, clean-up edits, hard and soft edges, instances, slides, symmetry or spirals need a version from October 2026 on.)
- **Problem:** the bar says that a project "is damaged and can't be opened". **Why:** the file was cut short or changed by something else (a power cut, an interrupted copy, a sync tool). **Fix:** press **Open the save before**. It opens the project as it was at the save before the last, and the bar says how old that is. Nothing is written until you save it. If there is no such save, look in the folder of the [backup copies](autosave.md).
- **Problem:** "Couldn't open … it holds more than the app can open" (or too many objects, edits or polygons). **Why:** the app sets limits on what a project may ask of your computer, so a damaged file, or one made to cause trouble, can't freeze it or use up its memory. The limits are far above anything you can make in the app: up to 100,000 objects, a million recorded edits, and about 30 million polygons in all. **Fix:** if it's your own project, open the backup (`name.avtl.bak`). If someone sent it, ask them to send it again; the copy may have been damaged on the way.
- **Problem:** the app crashed, or the power went, before you saved. **Fix:** start the app again: it offers the backup copies it saved in the background ([Backup copies and crash recovery](autosave.md)).
- **Problem:** "Couldn't open … it isn't a project file". **Why:** the file isn't one of this app's projects. **Fix:** to bring in a model from elsewhere, use **File → Import…** ([Export and import](export-and-import.md)).
- **Problem:** a project in Open recent is gone from the list. **Why:** it couldn't be found when you tried to open it (moved, renamed or deleted). **Fix:** use **File → Open…** to find it where it is now.

## Related

- [The Objects panel](objects.md): undo and redo.
- [Backup copies and crash recovery](autosave.md): autosave, and what happens after a crash.
- [Export and import](export-and-import.md): exporting into a game project on every save.
- [Settings](settings.md): preferences that belong to you, not the project.
- [Concepts](concepts.md): [project file](concepts.md#objects-and-scenes).
