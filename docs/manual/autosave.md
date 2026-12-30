# Backup copies and crash recovery

> While you work, the app saves backup copies of your scene in the background. If it ever closes without saving (a crash, a power cut, a frozen computer), it offers them back the next time it starts. If the app itself crashes, it also saves an [emergency copy](concepts.md#objects-and-scenes) of your work as it was a moment before.

![The question the app asks after a crash](../screenshots/2026-10-12-recover-unsaved-work.png)

## When to use it

You don't have to do anything: backups are on as standard. Every 5 minutes, *if something changed since the last copy*, the app saves a [backup copy](concepts.md#objects-and-scenes) of the whole scene. A project's first copy comes sooner, a minute after its first change, so a new project is never long without one. The app's clock is separate from saving: pressing Ctrl + S doesn't restart the countdown. It keeps the newest 5. It works for scenes you have never saved (*Untitled*) as well as for projects.

Backups are a safety net, not a way of saving:
- **They never replace your project file.** Only **File → Save** (Ctrl + S) changes that. If you close the app and choose *Don't save*, your changes are gone, as you asked.
- **They are deleted when the app closes normally.** They only stay behind when the app didn't get the chance to close properly, which is exactly when you need them.

So keep saving as usual. Backups cover the minutes between your saves.

## How to use it

**Each tab has its own backup copies** when several projects are open ([Working on several projects](working-on-several-projects.md)). When you switch away from a tab with changes not yet in a backup copy, one is made straight away. Closing a tab deletes its copies (its work was saved, or you chose not to), and a crash saves an emergency copy of every tab.

**After a crash**, start the app again. If it finds backup copies left behind, it asks **Recover unsaved work?** before you do anything else. (If you had saved the project after its last backup copy, the copies hold nothing new: they are put away without asking.) The window names the project (or says *an unsaved scene*) and says how many objects it holds, and lists its copies, newest first, with how long ago each was saved. When several projects had unsaved work it says which this is (*Project 1 of 2*), so you can tell the questions apart.

1. **Choose a copy.** The newest is chosen already, and is usually the one you want. Pick an older one if the newest has a mistake in it, such as something you deleted just before the crash.
2. **Choose what to do with it:**
   - **Restore** (or **Enter**) brings that copy back. It opens as *unsaved* work, marked as unsaved (the dot on its tab), and keeps the project's name. It takes the tab you're in only while that tab is empty and untouched, or the tab that has the same project open with nothing unsaved in it; otherwise it opens in a tab of its own, so it never replaces anything. Look it over, then press **Ctrl + S** to save it over your project. The status bar says which copy it was ("Restored your work from 4 minutes ago").
   - **Open as saved** ignores the copies and opens the project as you last saved it. It's only offered when the project had been saved somewhere. The copies are put away only once the project has opened: if it can't be opened (it was moved, or it's on a USB drive that isn't plugged in), the status bar says so, the copies are kept and the question is asked again.
   - **Not now** (or **Esc**) leaves everything as it is. You are asked again at the next start, so you never have to decide in a hurry.
   - **Discard** starts afresh. The copies aren't deleted at once: they are put away in a folder for **a week**, and the status bar says where. If you change your mind, open the newest one there with **File → Open…** (see [Settings](#settings) for the folder).

   After Restore, that work's old copies are deleted; after Open as saved and Discard they are put away for a week. If two runs crashed (two windows open, say), or several [tabs](working-on-several-projects.md) had unsaved work, the app asks about each in turn, and each piece of work you restore gets a tab of its own. If you close the app before you've answered them all, the ones left are asked about at the next start.

A copy made while a save was still running is offered too, as it can hold work the save doesn't.

A restored copy is protected straight away: it is copied into this run's own backups before the old copy is deleted, so if the app crashes again before you save, the next start offers it again. If it can't be copied (a full disk, say), the status bar says so and the old copy stays.

### The emergency copy

Backup copies are saved every few minutes, so on their own a crash could still cost up to those few minutes of work. To close that gap, when the app crashes because of a fault in the app itself (an error it can't recover from), it saves one more copy on its way out: the **emergency copy**, holding your scene as it was a moment before the crash, usually less than a second. It goes into the same backup folder as the other copies, as the newest one, and no older copy is deleted to make room.

You don't have to do anything. At the next start, **Recover unsaved work?** lists it first, as the newest copy, already chosen: press **Restore** (or **Enter**). The status bar then says it was the emergency copy ("Restored your work from the emergency copy saved as the app crashed …"). Save it with **Ctrl + S** as usual.

Why "a moment before" and not the very last thing you did: a crash usually happens *during* something, such as halfway through an edit. Work caught halfway could be broken, so the app instead keeps a copy of your scene from between two steps, when it is always whole, refreshed whenever it changes (at most twice a second). That copy is what the emergency copy saves.

What it can't cover: a power cut, the computer freezing, or the app being ended from outside (Task Manager's *Details* tab, `taskkill /F`). Then there is no moment to save anything, and the backup copies from the timer are what you get back. It is also only made when there is unsaved work: if everything was saved, there is nothing to rescue, and your project file is as you left it.

### When the graphics card stops

Now and then the graphics card stops answering: its driver updates or restarts itself, a laptop changes cards, or a remote session takes over the screen. The app's window then closes and opens again by itself, usually within seconds, and the status bar says *The graphics card stopped answering … Nothing is lost.* Every tab is as it was, with its undo steps and unsaved work. The shapes may take a moment to show, as they are sent to the card again.

If it keeps happening (five times within two minutes), the app saves an emergency copy of what isn't saved, says so and closes. Restarting the computer or updating the graphics driver usually helps.

**Changing how backups are made:** open **Edit → Settings…** (Ctrl + ,) and choose **Saving and backups**.

![Settings → Saving and backups: the switch, how often, how many, and Open the folder](../screenshots/2026-12-30-settings-saving.png)

## Settings

In **Edit → Settings… → Saving and backups**:

| Setting | What it does |
|---|---|
| **Save backup copies in the background** | On as standard. Switch it off only if you have a reason, such as a very slow disk. Your project file is saved the same either way. |
| **Every … minutes** | Minutes between copies, counted from the last copy: 1 to 30, 5 as standard. A shorter time loses less work in a crash; a longer one writes to the disk less often. When nothing has changed since the last copy, nothing is saved. |
| **Keep the newest … copies** | How many copies to keep, 1 to 20, 5 as standard. More copies let you go further back if the newest has a mistake in it. Each copy is as large as a saved project, so heavy scenes with many copies take more disk space. |
| **Where they go** | Shows the folder the copies are kept in. It's the app's own folder, not your project folder, so your project folders stay tidy. |

The folder depends on your system:
- **Windows:** `%LOCALAPPDATA%\aventail\autosave`. Paste that into File Explorer's address bar to open it. It's the *local* application data folder, not the roaming one, because copies of heavy scenes can be large.
- **Linux:** `~/.local/share/aventail/autosave`.
- **macOS:** `~/Library/Application Support/aventail/autosave`.

Inside, each run of the app has its own `session-…` folder. The copies are ordinary project files (`copy-1.avtl`, `copy-2.avtl` and so on, the highest number the newest), so in an emergency you can open one with **File → Open…**. Copies you discarded are in `discarded`, in the same place, for a week.

## Shortcuts

| Action | Shortcut |
|---|---|
| In "Recover unsaved work?": restore the chosen copy | `Enter` |
| In "Recover unsaved work?": not now, ask at the next start | `Esc` |
| Open Settings | `Ctrl + ,` (`Cmd + ,` on macOS) |

## Tips and common problems

- **Tip:** after restoring, check the scene before saving over your project. If something is missing, use **File → Open…** to look at your last save, or open an older copy from the backup folder.
- **Problem:** you pressed **Discard** and want the work after all. **Fix:** within a week, open the `discarded` folder inside the backup folder, then the `session-…` folder in it, and open the copy with the highest number with **File → Open…**.
- **Problem:** a bar over the view says "No backup copies … can be written". **Why:** the folder for them couldn't be written to, for example because the disk is full. **Fix:** press **Save the project**, so what you have done is safe. Then make room on the disk and press **Try again**. The app also tries by itself at the next interval. If you close the bar, it stays away until copies can be written again.
- **Problem:** the app didn't offer anything after a crash. **Why:** either the app was stopped from outside (a power cut, a frozen computer, ending it in Task Manager's *Details* tab) before the first copy was due, so nothing had been copied yet; or everything was saved, so there was nothing to rescue; or it didn't really crash: it closed normally and tidied its copies away. A crash of the app itself always leaves an emergency copy if there was unsaved work. **Fix:** open the project as usual. A shorter interval in Settings narrows that window.
- **Problem:** the emergency copy is missing something you did just before the crash. **Why:** it holds the scene from a moment before (see [The emergency copy](#the-emergency-copy)); the very last step, often the one that crashed, isn't in it. **Fix:** do that step again, and save. If that step makes the app crash again, please report it (**Help → Report a problem…**), saying what you did.
- **Testing it yourself on Windows:** Task Manager's **End task** on the *Processes* tab doesn't crash the app. It asks the app to close, like clicking ×, so the app closes normally and deletes its copies. To end it the hard way, as a crash would, use the *Details* tab instead (right-click the app → **End task**), or type `taskkill /F /IM aventail.exe` in a Command Prompt.
- **Problem:** the status bar says your work was restored "as a project of its own, because … is open in another tab with changes". **Why:** you restored two versions of the same project. With the same name, saving one would silently replace the other. **Fix:** compare the two tabs, then save the untitled one under a new name, or close the one you don't need.
- **Problem:** "Couldn't restore the backup copy: …". **Why:** the copy was damaged or deleted. **Fix:** the copies are kept when this happens: start the app again and choose an older one, or Open as saved.
- **Problem:** the question says "One newer copy is left out: restoring it closed the app last time". **Why:** that copy closed the app while it was being restored, so it isn't offered again, and you won't get stuck in a loop. The file itself is kept in the backup folder. **Fix:** restore one of the copies offered, or open the project as saved.

## Related

- [Saving and opening projects](saving-and-opening.md): saving, and the `.bak` copy kept beside each project.
- [Settings](settings.md): every preference.
- [Concepts](concepts.md): [backup copy](concepts.md#objects-and-scenes), [project file](concepts.md#objects-and-scenes).
