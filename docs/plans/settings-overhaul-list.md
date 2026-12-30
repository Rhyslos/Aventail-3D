# The settings overhaul: every setting, and how it works in detail

The long half of [the plan](settings-overhaul.md): look things up here by searching. Part 1 is every setting other programs have, with what this app has, will have or leaves out, and why; parts 2 to 4 are the window, one's own keys and the code; part 7 is what the study didn't read.

**How to read the tables:** line numbers, counts and "today" are of 27 December 2026, before the first round; check them before use. *With 1* means the row is part of the setting in row 1. *Size* is the work. `ui/`, `app/`, `tools/`, `render/`, `scene/`, `mesh/`, `paint/` and `fileio/` are `crates/<name>/src/`; a file without a folder is in `ui/`; `egui` is the drawing library. W, R and C numbers are from the study of this app's own settings: W the ones in the Settings window, R those remembered elsewhere, C those fixed in the code; each row says in words what it is. Four-figure numbers are decisions.

---

# Part 1. Every setting

## 1.1 By page

### General

**Already there (3)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 429 | Warning before something very heavy | Questions | Always: what would not fit in memory is asked about first (0327) |
| 466 | Whether the program may use the web | Updates | W10 is the only thing that uses the internet; the page says so |
| 467 | Look for updates at start | Updates | W10 |

**Add (24)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 1 | Start page or splash with recent files | Start | **When the app opens**: An empty project, The start page, The last project, Every tab from last time. The start page lists recent projects over the empty view (rows 1, 2, 4 and 7 are this one setting) | An empty project (`app/window.rs:264`, `steps`) | medium | 8 |
| 2 | Open at start: empty, sample, own file, or last project | Start | With 1 | as 1 | medium | 8 |
| 3 | Own start scene ("save as my start file") | Start | **New projects start from**: Empty, or a project of yours (**Use this project for new ones** in the File menu) | Empty (`workbench/preferences.rs:25`) | medium | 8 |
| 4 | Reopen everything that was open last time (tabs too) | Start | With 1: Every tab from last time | as 1 | medium | 8 |
| 5 | Number of recent files | Projects | **Recent projects listed**: 0 to 50 (0 remembers none); the list itself is R93 | 8 (`ui/project.rs:24`) | easy | 8 |
| 6 | Clear the recent list; keep favourites in it | Projects | **Clear the list** beside 5 and in File → Open recent; a pin on a project keeps it in the list | no pins, no clearing | easy | 8 |
| 7 | Pictures of recent files on the start page | Start | With 1 and 25: the start page shows each project's picture | none | medium | 8 |
| 31 | Standard folder: projects | Folders | **Folder for projects**: As last used, or one of yours | the open project's, else what Windows offers (`app/project.rs:101`) | easy | 8 |
| 50 | Length unit shown | Units and numbers | W7 and W8 have metres and centimetres; adds **Millimetres, Inches, Feet** to both (the audit's C28 is this row) | Metres (`ui/units.rs:13`) | medium | 8 |
| 51 | Unit names after numbers | Units and numbers | **Show the unit after numbers**: on or off | on (`ui/units.rs:80`) | easy | 8 |
| 52 | Switch unit for tiny or huge values | Units and numbers, More | **Small and big lengths change unit by themselves** (4 mm, 1.2 km): on or off | off | medium | 8 |
| 53 | Unit of angles | Units and numbers, More | **Angles in**: Degrees, Radians (as engine code wants them) | Degrees (`ui/units.rs`, `degrees_text`) | easy | 8 |
| 74 | Decimals in number fields | Units and numbers | **Decimals shown**: Fewer, Standard, More, All | Standard: 3 in m, 1 in cm (`ui/units.rs:74`), 2 in degrees | easy | 8 |
| 75 | Step of a number's arrows | Units and numbers | **A step of the little arrows** (0.1 to 100 cm) and, under More, **Speed of dragging a number** (25 to 400%) | 1 cm; 0.5 cm a pixel (`ui/units.rs:62-71`) | easy | 8 |
| 76 | Arrows in number fields shown | Units and numbers, More | **Little arrows beside numbers**: on or off | on (`attributes/stepper.rs`) | easy | 8 |
| 78 | Share shown as 0 to 1, or percent | Units and numbers, More | **Shares shown as**: Percent, 0 to 1 | Percent in brushes and snapping, 0 to 1 for creases: the standard is "as each is today" | medium | 8 |
| 137 | Messages: where and how long | Notices | **A notice stays**: Until the next one, 5, 10, 30 s; **and shows**: In the status bar, Over the view as well | Until the next one, in the status bar (`workbench/status_line.rs`) | easy | 8 |
| 144 | Warnings before something can't be taken back | Questions | **Questions the app asks**: a list, each with a switch: dissolving across a sharp corner (W9), deleting a material used elsewhere, a heavy remesh, sculpting under modifiers, Bake into shape. Unsaved work, recovery, a file changed by something else and what scripts may do can't be switched off | as today: all ask but Bake into shape | easy | 8 |
| 344 | Sums in number fields | Units and numbers | **Sums in number fields** (1/3 + 0.2, 2 * 30 cm): always there, no switch; the row is a line in the manual | only plain numbers (`ui/number_field.rs:50`) | easy | 8 |
| 349 | Warning before the stack is flattened or upset | Questions | With 144: **Before Bake into shape** | off: one Ctrl + Z takes it back | easy | 8 |
| 435 | Dropped file: add, open or ask | Files | **A file dropped on the window**: projects open, shapes come in, pictures go where they were dropped: Do it, Ask, Nothing | Nothing: drops are not taken | medium | 13 |
| 469 | Install updates by itself, or ask | Updates | **A new version**: Ask, Put it in when I close, Only tell me; **look** At every start and each 6 hours, Once a day, Once a week | Ask; at the start and each 6 hours (`app/updates.rs:36`) | easy | 8 |
| 473 | Recent files not remembered | Projects | With 5: 0 remembers none | 8 | easy | 8 |
| 482 | Sounds for messages | Notices | **Sound**: Never, When long work is done, For every question; and a flash on the taskbar when the app is behind others | Never; no flash | easy | 8 |

**Left out (8)**

| # | Theirs | Why |
|---|---|---|
| 34 | Standard folder: fonts | No text objects, so no folder of fonts |
| 35 | Standard folder: sounds | No sound in projects |
| 36 | Temporary and cache folder | Nothing large is written outside the project: sleeping tabs and material pictures stay in memory (426) |
| 73 | Date order; 12 or 24 hours | No dates are shown: copies say "3 minutes ago" (`ui/autosave.rs:181`). Unwrap History will follow Windows' order |
| 468 | Only finished versions, or also trial ones | One kind of version: each has passed every check |
| 470 | Crash reports: send, ask, never; scene attached or not | Nothing is ever sent. After a crash the work is offered back; the record (463) is there to attach to a report by hand |
| 471 | Usage statistics | No numbers are collected, and the page says so |
| 472 | Network wait time, connections, proxy | One question to one address with an 8-second limit, through what Windows itself uses |

### Interface

**Already there (9)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 62 | Size follows Windows | Size | Always: Windows' scale is followed, and the size above goes on top of it (`pixels_per_point` = zoom × Windows' own) |
| 64 | Size changes at once, without a restart | Size | Always at once |
| 99 | Key shown in tips and menus | Help | Always: every tip and menu names its key, and will name yours |
| 123 | Lists glide after scrolling | Bars and panels | Always: lists glide with the wheel (egui); Less movement (475) stops it |
| 125 | Remember window size and place | Layouts | Always (`app.ron`) |
| 126 | Remember panels on exit | Layouts | Always, one for each layout (R76 to R80) |
| 130 | Reset the layout | Layouts | View → Reset panel layout; on this page too from round 3 |
| 146 | Help from the web or a local copy; where it opens | Help | Always the copy that came with the app, without internet (0297) |
| 480 | Screen reader | Keyboard | Always: names are given to Windows' screen readers through AccessKit. **Not tried** with one; round 4 tries it |

**Add (44)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 47 | Load the file's own panel layout | Layouts | **Keep the panel layout with each project**: on or off. On, it is saved in the project and comes back with it (rows 47 and 48) | off (`app/window.rs`, five layout keys) | medium | 14 |
| 48 | Save the panel layout with the file | Layouts | With 47 | off | medium | 14 |
| 61 | Size of the whole interface | Size | **Interface size**: 75 to 200%, in steps of 5; shown on the row with − and + | 100% (egui `zoom_factor`, `memory/mod.rs:240`) | easy | 1 and 4 |
| 63 | Text size apart from interface size | Size | **Text size**: Small, Standard, Large, Largest (90, 100, 115, 130%) | Standard: 11, 12.5, 16 and 12 points (`ui/theme.rs:345`) | medium | 4 |
| 65 | Row spacing: compact or roomy | Size | **Rows**: Compact, Standard, Roomy; Objects, layers, Attributes and menus | Standard: 22 and 36 points (`objects.rs:22`, `paint_layers.rs:49`, `theme.rs`, `interact_size`) | medium | 4 |
| 67 | Interface font | Size, More | **Font**: The app's own, or a font file of yours | Inter (`ui/theme.rs`, `fonts`) | medium | 4 |
| 69 | Text smoothing, sub-pixel, hinting | Size, More | **Text on the pixel grid** (sharper) and **Even spacing** (softer): on or off each | both on (egui `TextOptions`: `font_hinting`, `subpixel_binning`) | easy | 4 |
| 70 | Weight and shadow of text | Size, More | **Bolder text**: on or off (the app's heavier cut for ordinary text). No shadows: they blur small text | off | easy | 4 |
| 95 | Tooltips on or off | Help | **Tips when the mouse rests**: on or off (off says that the app explains itself in them; holding Alt shows one anyway) | on | easy | 4 |
| 96 | Tooltip delay | Help | **Wait before a tip**: 0 to 2 s | 0.5 s, 0.2 s after another (egui `style.rs:1486`) | easy | 4 |
| 97 | Short tip first, long explanation after a while or with a key | Help | **Tips say**: Everything at once, The name first and the rest after a moment | Everything at once | medium | 4 |
| 100 | Icons in menus | Bars and panels | **Pictures in menus**: on or off | off | easy | 4 |
| 101 | Highlight what's new since a version, with colour | Help | **Mark what's new after an update**: on or off; a small dot on new entries and settings until pointed at | off (only the link What's new in this build) | medium | 8 |
| 102 | Button size: small or large | Bars and panels | **Button size**: Small, Standard, Big | 32 points, pictures 18 (`ui/palette.rs:19-21`) | medium | 4 |
| 103 | Buttons as icons, text or both | Bars and panels | **Buttons show**: Pictures, Pictures and names | Pictures (0140, 0167) | medium | 16 |
| 104 | Tool panel in one or more columns | Bars and panels | **Left column**: One, Two columns | One | medium | 16 |
| 105 | Side tabs as icons only | Bars and panels | **Panel tabs show**: Names, Pictures, Both (rows 105 and 124) | Names | medium | 4 |
| 107 | Menus open on hover, and delay | Menus | **Menus open when pointed at**, and after how long (0 to 1 s) | off: a click | medium | 4 |
| 108 | Menus close when the pointer leaves | Menus | **Menus close when the mouse leaves them**: on or off | off: a click elsewhere, or Esc | easy | 4 |
| 109 | Menus open to the left (pen hand) | Menus | **Menus open**: To the right, To the left (away from a pen hand) | To the right | medium | 4 |
| 110 | Round menus: size, delay, confirm distance, animation | Tool menu | W12 to W14 are there; adds **Size of the ring** (75 to 150%) and, under More, **How far to point** before a tool is chosen | 100%, radius 140 (`ui/tool_menu.rs:641`) | easy | 4 |
| 120 | Header at top or bottom | Bars and panels | **The view's menu line**: At the top, At the bottom, Hidden | At the top (`viewport/chrome.rs`) | medium | 4 |
| 121 | Which bars show: menu, title, tool, side | Bars and panels | **Shown**: ticks for the status bar, the command palette, the mode column, the modifiers column, Coordinates; also in the View menu | all | medium | 4 |
| 122 | Scroll bars: size, hide | Bars and panels, More | **Scroll bars**: Shown when used, Always, Wide | Shown when used (egui `ScrollStyle`) | easy | 4 |
| 124 | Tab style: tabs or list; colours; icons | Bars and panels | With 105 | Names | medium | 4 |
| 127 | Own layouts: save, name, share | Layouts | **Layouts of your own**: save as, rename, order, take out, share in a file; buttons beside the five | five fixed (`ui/layout.rs`) | medium | 14 |
| 128 | Standard layout at start | Layouts | **Layout at start**: Standard, The last one, or one by name (rows 128 and 129) | Standard (`workbench/sharing.rs:19`) | easy | 8 |
| 129 | New project keeps the layout or uses a named one | Layouts | With 128: the same for a new project's tab | Standard | easy | 8 |
| 131 | Where windows open: new window, panel, full | Layouts | **Panels in windows of their own**: a panel's tab dragged out of the app becomes a window | not possible | hard | 20 |
| 132 | Floating windows stay on top | Layouts, More | With 131: **stay on top of the app** | - | easy | 20 |
| 133 | Several monitors: windows go back to the right one | Layouts | With 131: each window comes back to its own screen, or to the main one if that is gone | - | medium | 20 |
| 134 | Status bar: on, counts | Bars and panels | **The status bar shows**: ticks for the mode, what is selected, under the mouse, counts, memory, version (rows 134 to 136) | the mode, selected, under the mouse (`workbench/bars.rs:48`) | easy | 4 |
| 135 | Status bar: memory and graphics memory | Bars and panels | With 134: the app's memory, and undo's share | not shown | easy | 4 |
| 136 | Status bar: version, updates | Bars and panels | With 134: version, and "a new one is ready" | not shown | easy | 4 |
| 138 | Tool options near the pointer or in the view | Bars and panels | **The tool's numbers beside what you work on**: on or off, a small bar with the tool's two or three main numbers (rows 138 and 139) | off: they are in Attributes | medium | 16 |
| 139 | Tool options in the view: size, place, colours | Bars and panels, More | With 138: its place (by the mouse, a corner) and size | - | easy | 16 |
| 140 | Command search: last used first | Command search | **Used lately first**: on or off | off: best match first (`command_search.rs`) | easy | 4 |
| 141 | Command search opens at the pointer | Command search | **Opens**: Near the top, By the mouse | Near the top (`command_search.rs:1086`) | easy | 4 |
| 143 | Dim the view behind dialogs | Help | **Dim the app behind questions**: on or off | on (egui `Modal`) | easy | 4 |
| 304 | Own menus and right-click menus | Bars and menus of your own | **The quad menu**: its entries added, moved and taken out, for each mode | fixed (`commands.rs:1169-1411`) | hard | 16 |
| 305 | Own toolbars and buttons | Bars and menus of your own | **The palettes' buttons**: added, moved and taken out, by dragging while the page is open; sets of them saved | fixed (`palette.rs:557, 958`) | hard | 16 |
| 306 | Favourites menu | Bars and menus of your own | **Favourites**: a menu of your own, filled by right-click → Add to favourites; a command without a key | not there | medium | 16 |
| 475 | Less motion | Movement | **Less movement**: on or off; stops sliding panels, gliding views and lists, and spinning wheels; follows Windows' switch the first time | off: 0.2 s (egui `style.rs:1440`) | easy | 4 |
| 479 | Keyboard only: visible focus, order | Keyboard | **Show where the keyboard is**: a clear frame round what Tab has reached; every row of this window and the menus can be reached and changed without a mouse | a thin line; the side list can't be reached with the arrows | medium | 4 |

**Left out (6)**

| # | Theirs | Why |
|---|---|---|
| 71 | Language | English is the only language so far (0117, 0119). The row comes with the first translation; its place is General |
| 72 | Language of tips, controls, messages and new names apart | As 71 |
| 98 | Script name shown in the tip | A button has no name in scripts: scripts use calls of their own, in the Script reference |
| 106 | Hold time before a button shows its group | Groups open from the small arrow beside a button, at once: there is no holding time to set |
| 118 | Handles in panel corners; drag to split | Panels are moved by their tabs and dropped where the highlight shows; there are no corner handles to set |
| 119 | Panels lie see-through over the view | Panels sit beside the view, never over it; what floats on the Paint and Sculpt pages can go in the left bar (W16) |

### Keys

**Already there (3)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 266 | Panel under the pointer takes the keys | the list of keys | Always where it matters: the graph, UV Editor and shape canvas take the keys while the mouse is over them |
| 285 | Search by name | the list of keys | The Keys window's field; it lists every command from round 7, with a key or without |
| 297 | Number row as number pad | the list of keys | Always: the number row and the number pad count as the same keys |

**Add (20)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 167 | Step when turning the view by key | the list of keys | Commands **Turn the view left, right, up, down**, and **by how much** (5 to 90°), without keys as standard | no such commands; 15° offered | medium | 7 |
| 206 | Hide the gizmo while a key is held | the list of keys | A command, **Hide the gizmo while held**, without a key as standard | no such command | medium | 7 |
| 283 | Key sets like other programs | top of the page | **Ready sets**: Standard; W E R moves, turns, sizes; G R S with the keys pressed one after another; Left hand on the right side. Part 3 has the details | Standard | medium | 7 |
| 284 | Own key sets: copy, name, switch | top of the page | **Sets of your own**: save as, rename, switch, take out | none | medium | 7 |
| 286 | Search by pressing the key | the list of keys | **Find by pressing the key** | not there | easy | 7 |
| 287 | Clashes shown while setting a key | the list of keys | **Clashes said at once**, with Take it from the other, Keep both (in different modes), Cancel | only for scripts' keys | medium | 7 |
| 288 | Filter: with keys, changed, unsaved | the list of keys | Chips: **With a key, Without, Changed, Clashing**, beside the modes' chips | only the modes' chips | easy | 7 |
| 289 | Several keys for one command | the list of keys | **A second key** for a command | one, but for Redo and a few | easy | 7 |
| 290 | Reset one key, or all | the list of keys | **Back to standard** for one key, a mode, or all | only one set | easy | 7 |
| 291 | Export and import keys | top of the page | **Save the keys to a file, Load** | not there | easy | 7 |
| 292 | New commands reach own key sets after an update | the list of keys | Always, by the way it is kept: only what you changed is saved, so a new command brings its key along; if you use that key already, it comes without one and is marked **New** | - | medium | 7 |
| 293 | Hold for a moment, release to go back | the list of keys, More | **Hold to use, let go to go back**: on or off for the tool keys | off: a key switches (E can be held, W14) | medium | 7 |
| 295 | Keys per panel or mode | the list of keys | **A key for each mode**: the same key can do another thing in the Points, Edges, Paint or Material mode | fixed (`workbench/shortcuts.rs`, `Situation`) | medium | 7 |
| 296 | Mouse buttons set like keys | the list of keys | **The mouse's side buttons** as keys (the left, middle and right stay as they are) | nothing | medium | 7 |
| 298 | Space bar's job | the list of keys | **Space** is a key in the list like any other | Command search | easy | 7 |
| 300 | Keys shown while Ctrl, Shift or Alt is held | Keys on screen | **Show the keys that go with a held Ctrl, Shift or Alt**: on or off, at the foot of the view | off | medium | 7 |
| 301 | Pressed keys shown on screen | Keys on screen | **Show the keys I press**: on or off, for films and teaching; size and place | off | easy | 7 |
| 302 | Printable list of keys | top of the page | **Print**: a page with every key as it is now, opened in the browser | not there | easy | 7 |
| 303 | Set a key straight from a button or menu | the list of keys | **Give it a key…** on a right-click on any button or menu entry (as scripts' commands have) | only scripts' commands | medium | 7 |
| 483 | One-handed use, left-handed keys and menus | top of the page | With 283 and 109: one choice **For the left hand** sets keys on the right side and menus to the left | - | medium | 7 |

**Left out (1)**

| # | Theirs | Why |
|---|---|---|
| 294 | Two-key sequences | Keys pressed one after another: Space and a few letters finds any command as fast, and pauses would make single keys slow. Put to the project lead in part 6 |

### Mouse and pen

**Already there (8)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 147 | Mouse habits of other programs, as one choice | Moving the view | W31: five ways, named by what the hands do |
| 153 | Show the turning point | Moving the view | W35 |
| 159 | Zoom to the pointer | Moving the view | W33; set apart from turning (151) in round 5 |
| 162 | Reverse turning | Moving the view | W34; sideways and up-down apart is +35 in part 1.3 |
| 164 | Zoom eases off near a surface | Moving the view | Always: each step is a share of the distance, so it eases off near a surface (down to 10 cm, then it goes on evenly and never stalls) |
| 166 | Snap to straight views while turning, with a key | Moving the view | Always: hold Ctrl while turning (Navigating the view) |
| 259 | Letting go ends a move | Drags | Always: letting go ends it, Esc or a right-click takes it back |
| 262 | Alt plus left as middle button | Moving the view | W32 and the way Alt + mouse: Alt and the left button turn the view, so two buttons are enough |

**Add (47)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 77 | Pointer wraps while dragging a number | Drags | **The mouse comes round at the screen's edge** while dragging a number, a gizmo or the view (rows 77 and 258) | off: it stops at the edge | medium | 5 |
| 142 | Pointer shows the tool | Clicks | **The mouse pointer shows the tool**: on or off, a small picture beside the arrow | off, but for navigation (`viewport/input.rs`, `cursor_for`) | easy | 5 |
| 148 | Each view move (turn, slide, zoom) set freely | Moving the view | A sixth way, **Your own**: a button and keys for each of turn, slide and zoom, with a word when two are the same | Mouse only (`tools/controls.rs:148`) | medium | 5 |
| 149 | Turn upright or freely | Moving the view, More | **Turning**: Level, Free (the horizon can tilt; **Level again** puts it back) (rows 149, 150 and 172) | Level (`tools/camera.rs`) | hard | 18 |
| 150 | Stop at the poles | Moving the view, More | With 149: Level stops just short of straight up and down, Free goes on over the top | stops at 89° (`tools/camera.rs:15`) | hard | 18 |
| 151 | Turn around: selection, pointer, screen centre, scene | Moving the view | **Turn round**: What is under the mouse, The selection, The middle of the view, The last stroke (rows 151, 152 and 154); W33 becomes this and 159 | Under the mouse (`tools/controls.rs:158`) | medium | 5 |
| 152 | Last brush stroke as the turning point | Moving the view | With 151: The last stroke | - | medium | 5 |
| 154 | Choosing something moves the turning point | Moving the view | With 151: The selection | - | medium | 5 |
| 155 | Speed of turning | Speeds | **Turning**: 25 to 400% | 100%, 0.3° a pixel (`tools/navigation.rs:26`) | easy | 5 |
| 156 | Speed of sliding | Speeds, More | **Sliding**: 25 to 400% | 100%, exactly with the mouse | easy | 5 |
| 157 | Speed of zooming by dragging | Speeds | **Zooming by dragging**: 25 to 400% | 100%, 0.005 (`tools/navigation.rs:29`) | easy | 5 |
| 158 | Speed of the wheel | Speeds | **Zooming with the wheel**: 25 to 400%, in the view, the UV Editor and the graph alike | 100%, 0.003 (`tools/navigation.rs:33`), 0.0025, 1.12 | easy | 5 |
| 160 | Zoom style: steps, constant, by distance | Moving the view, More | **Zoom by dragging**: By distance, Goes on while held | By distance | medium | 5 |
| 161 | Zoom drag up-down or sideways | Moving the view, More | **Drag to zoom**: Up or right, Up and down only, Sideways only | Up or right (`tools/navigation.rs`, `drag`) | easy | 5 |
| 163 | Reverse zoom drag; reverse wheel | Moving the view | **The wheel the other way round**, and under More **Drag to zoom the other way** | off, off (`viewport/input.rs:178`) | easy | 5 |
| 168 | Smooth glide between views, and time | Speeds | **Glide between views**: 0 to 1 s | 0.2 s (`viewport/view.rs:82`) | easy | 5 |
| 169 | "Frame" fills how much of the view; glide | Speeds, More | **Framing fills**: 50 to 100% of the view | 87% (a margin of 1.15, `tools/navigation.rs:46`) | easy | 5 |
| 171 | Fly or walk: speed, reverse, smooth, gravity, height | Moving the view, More | **Fly**: hold a key of yours and steer with the mouse and four keys; speed, and slower or faster with the wheel. No gravity: there is nothing to walk on | not there | hard | 18 |
| 172 | Keep the horizon level | Moving the view, More | With 149 | Level | hard | 18 |
| 208 | Grab distance round gizmo handles | Clicks | Part of 256: how near counts for the gizmo | 8 points (`tools/gizmo.rs:30`) | medium | 5 |
| 253 | Pixels before a click becomes a drag: mouse | Clicks | **A click becomes a drag after**: 1 to 20 points, one value for the whole app | 6 (egui `input_state`, 113; the app's own 4, 6 and 2 at `strip.rs:43`, `slit.rs:44` and others join it) | medium | 5 |
| 254 | The same for the pen | Pen | **The same for the pen**: 1 to 40 | 6, as the mouse | easy | 5 |
| 255 | Double-click time | Clicks | **Time for a double-click**: As Windows, or 0.2 to 1 s | 0.5 s (`workbench.rs:32`, `select.rs:211`, `starters.rs:250`), which is also Windows' standard | easy | 5 |
| 256 | Room round the pointer when choosing | Clicks | **How near the mouse must be**: 50 to 300%, for points, edges, the gizmo, UVs and snapping together (rows 208, 256, 257, 318, 359 and 481) | 100%: 10, 8, 8, 9 and 10 points (`tools/components.rs:32-35`, `tools/gizmo.rs:30`, `uv_editor/picking.rs:16`, `placing.rs:68`) | medium | 5 |
| 257 | Longest distance for hover to pick a point or edge | Clicks, More | With 256: points and edges by themselves | 10 and 8 | easy | 5 |
| 258 | Pointer wraps at the screen's edge | Drags | With 77 | off | medium | 5 |
| 260 | Drag moves at once, or choose first | Drags | **Drag a shape to select and move it in one go**: on or off (rows 260 and 332) | off: a drag away from the gizmo selects | medium | 5 |
| 261 | Middle button drags the gizmo from anywhere | Drags, More | **Drag anywhere to use the lit handle**: Off, With the middle button (only where the chosen way of moving the view leaves it free) | Off | medium | 5 |
| 264 | Wheel with Ctrl, Shift, Alt: a job each | Wheel | **The wheel with Ctrl, Shift, Alt**: for each, Nothing, Zoom, The tool's count or the brush's size (Ctrl today), Field of view, Exposure, Move sideways | Ctrl: the tool's count, the brush's size, grow and shrink (0048); Shift and Alt: nothing | medium | 5 |
| 265 | Wheel changes number fields on hover | Wheel | **The wheel over a number changes it**: on or off (Ctrl + wheel, so that lists still scroll) | off | easy | 5 |
| 267 | Pen system: automatic, Windows Ink, Wintab | Pen, More | **Pen through**: Automatic, The tablet's driver, Windows, As a plain mouse (rows 267 and 275) | Automatic: the driver, else Windows (`app/tablet.rs`) | medium | 18 |
| 268 | Pen pressure curve or softness | Pen | **How the pen answers**: Soft, Even, Firm, or a curve drawn by hand, for every brush; each brush can still have its own (rows 268 and 373) | Even (`ui/pen.rs`, `Curve`) | medium | 12 |
| 269 | Hardest press | Pen | **A full press is reached at**: 30 to 100% of the pen's | 100% | easy | 12 |
| 270 | Live pressure test | Pen | **Try the pen here**: a small field to draw in, with pressure, tilt and eraser shown live | none | easy | 12 |
| 274 | Ignore double taps of the pen | Pen, More | **Pass over double taps**: on or off | off | easy | 12 |
| 275 | Pen as a plain mouse (for trouble) | Pen, More | With 267: As a plain mouse | - | easy | 18 |
| 276 | Touch gestures on or off | Touch | **Fingers on the screen**: Off, Move the view (one turns, two slide and zoom) | a finger acts as a mouse | medium | 18 |
| 277 | Two fingers slide or turn; reverse; speed | Touch | **Two fingers on a touchpad**: Zoom, Turn, Slide; the other way round; speed; pinching zooms | Zoom, as a wheel | medium | 18 |
| 278 | 3D mouse: on, speeds | 3D mouse | **Use it**: on or off; **speeds** for sliding, turning, zooming | not there | hard | 18 |
| 279 | 3D mouse: moves object or camera; level horizon | 3D mouse | **It moves**: The view, The selection; **keep level**: on or off | not there | hard | 18 |
| 280 | 3D mouse: dead zone, reverse each axis | 3D mouse, More | **Rest zone**; **the other way round** for each of six axes | not there | hard | 18 |
| 281 | 3D mouse: turning point | 3D mouse, More | **Turn round**: as 151; shown or not | not there | hard | 18 |
| 282 | 3D mouse: its buttons | 3D mouse, More | **Its buttons**: any command of the list of keys | not there | hard | 18 |
| 299 | Choose with left or right button | Clicks | **Select with**: Left button, Right button (the left then turns or opens the menu) | Left button | medium | 5 |
| 332 | Grab and move an unselected part in one go | Drags | With 260 | off | medium | 5 |
| 373 | Pen feel for all brushes | Pen | With 268 | Even | medium | 12 |
| 481 | Larger pointer and grab areas | Clicks | Part of 256; and the edges of panels are easier to take hold of | 100% | easy | 5 |

### Viewport

**Already there (11)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 165 | Flat view when looking straight on | Camera | W44 (the view dice) |
| 182 | Backdrop: one colour, gradient, two colours | Look | W17 to W21 (one colour: the same one three times) |
| 201 | Centre box: free move on the screen | Gizmo | Always: the centre dot moves freely, facing you |
| 207 | Gizmo off altogether | Gizmo | Always: Select (`Q`) puts the gizmo away |
| 226 | Smoothed lines on wires | Shown over shapes | Always smooth (0316) |
| 231 | Show triangles | Shown over shapes | W43 |
| 233 | Vertex colours: show, which channel | Shown over shapes | R14, Surface → Vertex colours; a shape has one set |
| 236 | Lights: standard, scene, how many | Look | W24 to W27: the look's lights; the scene holds none |
| 246 | Less banding | Look | Always (0316, `viewport.wgsl:136`) |
| 248 | Checker pattern on everything | Preview | R14, Surface → Checker and Numbered checker, on everything |
| 250 | Apply the look to all views | Look | Always: one look for every view |

**Add (46)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 170 | Flat views follow each other | Camera, More | **The flat views move together**: on or off, in four views | off | medium | 10 |
| 173 | What "home" shows | Camera | **Use this view as the opening view**, and Back to standard | (560, -980, 330) looking 1 m up (`tools/camera.rs:26-29`) | easy | 10 |
| 174 | View cube: show, corner, size, opacity | Camera | **View dice**: shown, size 50 to 200%, corner, strength, letters (rows 174 and 190) | shown, 100% (`viewport/dice.rs:22`), bottom left, full | medium | 10 |
| 175 | View cube: snap, keep upright, frame on change | Camera, More | **Frame the selection when the dice is clicked**: on or off. (Keeping upright and snapping are always there) | off | easy | 10 |
| 176 | On-screen move, zoom and turn buttons, and size | Camera, More | **Buttons for moving the view**: on or off, size | on, 26 points (`viewport/chrome.rs:488`) | easy | 10 |
| 177 | Field of view (lens) of the working camera | Camera | **Field of view**: 10 to 120°, also as a lens in millimetres | 45° (`tools/camera.rs:23`) | medium | 10 |
| 178 | Nearest and farthest distance drawn | Camera, More | **Nearest shown**: 0.1 to 10 cm (the farthest stays 5 km: more makes surfaces flicker) | 1 cm (`tools/camera.rs:17`) | medium | 10 |
| 183 | Backdrop: picture or lighting picture | Look | **A picture behind**: none, a picture of yours, stretched, fitted or tiled; the light pictures of 237 can stand behind too | none | hard | 17 |
| 184 | Grid: show | Grid and axes | **Show the grid** (R13, the same for the Paint and Sculpt pages, beside it) | on; off on those pages | easy | 10 |
| 185 | Grid: size, parts, main lines | Grid and axes | W36 has three steps; adds **A step of your own** (1 mm to 100 m), **A stronger line every** (2 to 20) and **How far it reaches**. Grid snapping follows | 1 m, 10, 18 m (`render/frame.rs:9-28`) | medium | 10 |
| 186 | Grid: colours and strength | Grid and axes | **Grid colour** and **strength** for every look, not only Custom (W22, W23) | the look's own | easy | 10 |
| 187 | Grid never covers objects | Grid and axes, More | **The grid stays behind the shapes**: on or off | off: it lies on the ground, and covers what is under it | easy | 10 |
| 188 | Grid step as you zoom | Grid and axes, More | **The step follows the zoom**: on or off | off | medium | 10 |
| 189 | Move the grid by keys, and step | Grid and axes, More | **Height of the grid**; new shapes stand on it and grid snapping follows; back to 0 when the app closes (rows 189 and 351) | 0 | medium | 10 |
| 190 | Axis in the corner: show, kind, size, brightness, letters | Camera | With 174: X, Y and Z written on the dice, and its strength | on, full | easy | 10 |
| 191 | Axis at the world's centre | Grid and axes | **Show the world's axes**: on or off | on, always with the grid (`render/geometry.rs:138`) | easy | 10 |
| 193 | Text in the view: name, view, frame rate | Written in the view | **Show in the view**: ticks for the view's name, the camera, the grid step, pictures a second | name, camera, grid step (`viewport/chrome.rs`, `overlays`) | easy | 10 |
| 194 | Counts in the view (points, faces, triangles) | Written in the view | **Counts**: points, edges, polygons, triangles; of the selection, everything, or both | not shown in the view | medium | 10 |
| 195 | Names on hover | Written in the view | **Name of what is under the mouse**: on or off, after a short rest | off (the status bar says it) | easy | 10 |
| 196 | Crosshair across the view | Written in the view, More | **Lines across the view through the mouse**: on or off | off | easy | 10 |
| 197 | Size of gizmos | Gizmo | **Size**: 50 to 200%, the same in the UV Editor and on the shape canvas | 100%, 90 points (`tools/gizmo.rs:28`; UV 80, `uv_editor/gizmo.rs:24`) | medium | 10 |
| 198 | Gizmo size apart for move, rotate, scale | Gizmo, More | **Move, Rotate and Scale apart**: three sizes on top of it | 100% each | medium | 10 |
| 199 | Gizmo line thickness, handle size | Gizmo | **Thickness** of its lines, and under More of its arrow heads | 2, lit 3 (`viewport/gizmo.rs:23`) | easy | 10 |
| 200 | Two-axis handles: show, size, offset | Gizmo, More | **Squares for two axes**: shown, size, distance from the middle (rows 200 and 203) | shown, from 22 to 42% of the arrow (`tools/gizmo.rs:36`) | medium | 10 |
| 202 | Rotate gizmo: free ball, outer ring, slice, angle shown | Gizmo, More | **Rotate shows**: outer ring, a ball to turn freely, the slice turned, the angle as text | outer ring only; the angle is in the status bar | medium | 10 |
| 203 | Scale gizmo: size of the middle and side handles | Gizmo, More | With 200: size of the scale boxes and the centre | 5 and 7 points (`tools/gizmo.rs:47`) | easy | 10 |
| 204 | Letters on the gizmo | Gizmo, More | **X, Y and Z on the gizmo**: on or off | off | easy | 10 |
| 219 | Points shown while working with edges or faces | Shown over shapes, More | **Points in the Edges and Polygons modes too**: on or off | off | easy | 10 |
| 220 | Dots in the middle of faces | Shown over shapes, More | **A dot in the middle of each polygon**: on or off (with 327) | off | medium | 17 |
| 224 | Wires on solid objects: all, fewer, none; strength | Shown over shapes | R12 (Edges on or off) is there; adds **How strong**, 10 to 100% | 40% (`app/gpu.rs:68`) | medium | 10 |
| 225 | Wires that face you fade | Shown over shapes, More | **Edges that face you fade**: on or off | off | medium | 10 |
| 227 | Hide faces turned away (also only wires, or new objects only) | Shown over shapes | **Hide polygons that face away**: Never, In wireframe, Always (rows 227 and 314) | Never: both sides are drawn (0316) | medium | 17 |
| 228 | Colour faces turned the wrong way | Shown over shapes | **Colour polygons that face the wrong way**: on or off; also in Display → Surface, as **Facing** | not there (Select flipped finds them) | medium | 17 |
| 229 | Normals: show, length, colour | Shown over shapes | W41 is there; adds **Length** (25 to 400%); the colour is in 222's list | 100%, worked out from the shape (`ui/components.rs`) | easy | 10 |
| 230 | Mark faces that aren't flat | Shown over shapes, More | **Mark polygons that aren't flat**, bent more than (0.1 to 30°) | off, 1° offered | medium | 17 |
| 232 | Numbers on points, edges, faces | Shown over shapes, More | **Numbers on**: Points, Edges, Polygons (for script writers); only near ones, so a heavy shape stays readable | off | medium | 17 |
| 235 | Origin and pivot marks: show, size | Shown over shapes | **Pivot marks**: Off, Selected shapes, Every shape; size | Off, but for Edit pivot | medium | 10 |
| 237 | Own lighting pictures, clay looks and lights | Look | **Looks of your own from pictures**: a folder of clay balls (matcaps), and light pictures (`.hdr`, or an ordinary picture) for the Realistic preview | five built-in clays, three surroundings (`viewport/options.rs`, `Environment`) | hard | 17 |
| 239 | Shadows: on, strength, quality, count | Look | W28 (on or off) is there; adds **Strength**; how many stays 16, since more costs without being seen | the look's own (`render/frame.rs:31`) | medium | 10 |
| 240 | Dark corners (ambient occlusion): on, radius, strength | Shown over shapes | W38 is there; adds **Strength** and **Reach**, and **Strength** for Cavity (W37) | 100% each; 8% of the view, 6 to 160 pixels (`render/frame.rs:501`) | medium | 10 |
| 241 | Glow, reflections, depth effects | Preview, More | **Glow in the Realistic and Godot previews**: strength, 0 to 200%. Reflections are always there; blur by distance was turned down (0316) | 100% (`render/glow.rs`) | easy | 10 |
| 243 | Texture pixels hard or smooth | Preview | **Texture pixels**: Smooth, Sharp (for pixel art), for painted textures and pictures | Smooth (`render/renderer.rs:673`) | medium | 10 |
| 244 | Colour: monitor profile, tone mapping, gamma | Preview, More | R18 (exposure) is there; adds **Bright spots**: Fade to white, Cut off; and **Brightness of the view**, 50 to 150%, for dark screens | Fade, but in Classic (0316); 100% | medium | 10 |
| 251 | View settings reset or stay for a new project | top of the page | **The view's switches at the start**: As I left them, As standard. Locked axes and the player view always start off (audit 2.6) | As I left them | easy | 1 and 3 |
| 314 | New faces hidden from behind | Shown over shapes | With 227 | both sides | medium | 17 |
| 351 | Construction plane: automatic, nudge | Grid and axes, More | With 189 | 0 | medium | 10 |

**Left out (1)**

| # | Theirs | Why |
|---|---|---|
| 205 | One gizmo per object | One gizmo moves them all, from the middle; pivot marks (235) show each shape's own |

### Colours and sizes

**Already there (1)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 81 | Accent colour | Interface | W1, seven accents; one of your own is +29 in part 1.3 |

**Add (40)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 66 | Line and outline thickness | Interface, More | **Lines round fields and panels**: None, Thin, Thick | Thin, 1 point (`ui/theme.rs`, `visuals`) | easy | 9 |
| 79 | Ready themes: dark, grey, light | Interface | **Interface**: Darker, Standard, Lighter grey (round 9); **Light** (round 19) | Standard dark (`ui/theme.rs:19-52`) | hard | 9 and 19 |
| 80 | Theme follows Windows' light or dark | Interface | With 79: **As Windows**, following its light or dark | off: always dark (`ui/theme.rs`, `apply`) | medium | 19 |
| 82 | Theme from a few base colours | Interface | **Three colours that make the rest**: Panels, Text, Accent; every other shade is worked out from them and kept readable (4.5 to 1) | today's three | medium | 9 |
| 83 | Every interface colour, one by one | Every colour (More) | **Every colour by itself**, in groups, each with a dot and Back to standard | today's constants (`ui/theme.rs:19-52`) | medium | 9 |
| 84 | Colours for normal, hover, pressed, off | Every colour (More) | With 83: at rest, under the mouse, pressed, off | `ui/theme.rs`, `visuals` | medium | 9 |
| 85 | Colours for error, warning, notice, success | Every colour (More) | With 83: warning, mistake, notice, done | `ui/theme.rs`, `WARNING` and others | easy | 9 |
| 86 | Roundness of corners; shading of buttons | Interface, More | **Corners**: Square, Standard, Round. (Buttons stay flat: shading them would fight the look) | Standard, 4 and 6 points (`ui/theme.rs`) | easy | 9 |
| 87 | Icon colours by kind; strength; saturation | Interface, More | **Icons**: strength 50 to 100%; **Colour by kind**: on or off | 100%; off (`ui/theme.rs:224`) | medium | 9 |
| 88 | Menu shadows; borders between panels | Interface, More | **Shadows under menus and windows**: on or off | on (`ui/theme.rs`, `window_shadow`) | easy | 9 |
| 89 | Checkerboard behind see-through: colours and size | Painting | **Behind see-through paint and pictures**: two colours and a size | a plain dark ground, no checkerboard | easy | 9 |
| 90 | Syntax colours in the script editor | Scripts | **Script colours**: eight | `ui/theme.rs:246-262` | easy | 9 |
| 91 | Labels to colour things in lists | Objects | **Colour labels in Objects**: right-click → Label, seven colours, kept in the project (names of the labels are the setting) | none | medium | 16 |
| 92 | Themes saved, loaded and shared as files | top of the page | **Colour sets**: save, name, load from a file, share | none | medium | 14 |
| 93 | Reset one colour | on every row | Part of 489 | - | easy | 3 |
| 94 | Reset all colours | top of the page | Part of 490 | - | easy | 3 |
| 117 | Width of the gap between panels | Interface, More | **Gap between panels**: 1 to 8 points | 2 (`ui/theme.rs:476`) | easy | 9 |
| 192 | Colours of X, Y and Z | Axes | **Axis colours**: X red, Y blue, Z green; X red, Y green, Z blue (as most programs); Easy to tell apart; or three of your own. One value for the gizmo, the axes, the dice and the UV gizmo | the first (`ui/theme.rs:228`, `render/geometry.rs:131`) | medium | 9 |
| 209 | Colour of what's selected and active | Selection | **Selected**: The accent colour, or one of your own; **first selected** in a lighter shade: on or off | the accent; off (`app/gpu.rs:149`) | medium | 9 |
| 210 | Selection shown as outline, fill, wire or box | Selection | **A selected shape is shown by**: Outline, Tint, Its edges, A box (any of them together) | Outline | medium | 9 |
| 211 | Outline thickness and strength | Selection | **Outline**: 1 to 6 points | 2 (`app/gpu.rs:43`) | easy | 9 |
| 212 | Highlight under the pointer: outline, fill, off | Selection | **Under the mouse**: colour, **shown by** Tint, Outline or Nothing, and strength | a lighter accent, tint 30% (`app/gpu.rs:63, 126`) | medium | 9 |
| 213 | Children of the chosen object also marked | Selection, More | **What is inside a selected group is marked too**: on or off | off: only the group itself, which has no shape (`ui/drawing.rs:646`) | easy | 9 |
| 214 | Point size | Points and lines | **Points**: 50 to 250%, keeping plain, lit and selected apart | 100%: 6, 10 and 11 points (`app/gpu.rs:22-27`) | medium | 9 |
| 215 | Size of selected points apart | Points and lines, More | **Selected points** by themselves | 11 points | easy | 9 |
| 216 | Edge thickness | Points and lines | **Lines**: 50 to 300% | 100%: 1, lit 4, selected 4.5 (`app/gpu.rs:29-47`) | medium | 9 |
| 217 | Thickness of selected edges apart | Points and lines, More | **Selected edges** by themselves | 4.5 points | easy | 9 |
| 218 | Curve thickness and handle size | Points and lines, More | **Curves** and **their handles**: thickness and size | 2, 3 selected, handles 1.25 (`app/gpu.rs:105-110`) | easy | 9 |
| 221 | Colours: points, edges, faces, chosen and active | Points and lines | **Points**, **Edges**, **Polygons** at rest and selected: five colours | `app/gpu.rs:54-73` | medium | 9 |
| 222 | Colours: seams, sharp, creased, open edges | Marks | **Hard edges, Seams, Preferred, Never, Creases, Bevel weights, Bake seams, Open edges**: a colour each, the same in the view and the UV Editor | `app/gpu.rs:78-98`; open edges are not marked | medium | 9 |
| 223 | Open, creased and seam edges thicker | Marks, More | **Thickness of marks**: 50 to 300% | 100%, 2 points (`app/gpu.rs:79`) | easy | 9 |
| 354 | UV view: line width | UV Editor | **Lines** and **their edges round pieces**: 50 to 300% each (rows 354 and 364) | 100% (`ui/theme.rs:560-562`) | medium | 9 |
| 355 | UV view: point size | UV Editor | **Points**: 50 to 250% | 100% | medium | 9 |
| 356 | UV view: colours (chosen, seams, shadow, stitch) | UV Editor | **Colours**: background, square, grid, edges, pieces' edges, overlapping, mirrored, outside, pins, locked, history, measure | `ui/theme.rs:552-607` | medium | 9 |
| 357 | UV view: colours for stretch | UV Editor | **Stretch**: four colours; Easy to tell apart (blue to orange) in one click | green, yellow, red, violet (`ui/theme.rs:610-616`) | easy | 9 |
| 364 | Borders of islands thicker | UV Editor | With 354 | as the lines | easy | 9 |
| 366 | Brush pointer: colour | Brush | **Brush ring**: colour, thickness, dark rim on or off; Against what is under it (light on dark, dark on light) | white 86%, black rim, 1 point (`viewport/brush.rs:215-260`) | easy | 9 |
| 476 | High contrast; contrast of everything | top of the page | W6 is there for the selection; adds **Contrast**: Soft, Standard, High, for text and panels | Standard | medium | 9 |
| 477 | Themes for colour blindness, axis colours too | top of the page | **Easy to tell apart**: three sets (red and green, blue and yellow, no colours at all), for marks, axes, stretch and the bake's problems | off | medium | 9 |
| 478 | Shapes or patterns beside colours | Marks | **Lines by kind**: seams dashed, creases dotted, hard edges whole, beside their colours: on or off | off | medium | 9 |

### Selecting and snapping

**Already there (9)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 317 | Snapping: on at start, what to | Snapping | W48 and W50 to W53: on, and what to (points, edges, polygons, grid) |
| 320 | Steps for moving, turning, scaling | Snapping | W36, W55, W56: moves by the grid, turns, sizes |
| 324 | Only what's visible, or through | Selecting | W45 |
| 325 | Points, edges and faces each keep their selection | Selecting | Always: points, edges and polygons each keep their own (`mesh/selection.rs:85`) |
| 326 | Object stays chosen when going to points | Selecting | Always: the shape stays selected in every mode |
| 330 | Shift adds, Ctrl takes away, or as in others | Selecting | W47, four ways |
| 333 | Order of selection remembered | Selecting | Always, for shapes: the first one selected is the one a boolean keeps |
| 336 | Switch to points by itself when needed | Selecting | Always: selecting seams or by material opens the mode it is about |
| 340 | Move, rotate and scale share one coordinate system | Axes | Always: one switch (L) for all three |

**Add (11)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 318 | Snapping: distance | Snapping | Part of 256; by itself under More | 10 points (`placing.rs:68`) | medium | 5 |
| 319 | Extra snap points along edges | Snapping, More | **Along an edge, snap to**: Anywhere, Its middle, Its thirds, Its quarters | Anywhere | medium | 11 |
| 322 | Box selection: inside or touching; by direction | Selecting | **A box or lasso takes**: What is inside, What it touches, By the way you drag (to the right inside, to the left touching) | inside for edges (both ends) and polygons (the middle), touching for whole shapes: "as today" | medium | 11 |
| 323 | Box, brush or lasso at start; brush size | Selecting | **Selecting starts with**: Box, Lasso, Paint select, The last one; **size of Paint select** 4 to 200 | Box; 20 (`ui/selecting.rs:47`) | easy | 11 |
| 327 | Faces chosen anywhere, or by the dot | Selecting, More | **Polygons are chosen**: Anywhere on them, By the dot in their middle (with 220) | Anywhere | medium | 17 |
| 328 | List when things overlap | Selecting, More | **When things lie behind each other**: Take the nearest, Click again for the next one, Show a list | Take the nearest | medium | 11 |
| 331 | Protect the selection from stray clicks | Selecting | **A click on nothing**: Clears the selection, Keeps it (Esc still clears) | Clears it | easy | 11 |
| 337 | What stays chosen after a tool or a delete | Selecting, More | **After Delete**: Nothing is selected, What lies round the hole is | Nothing | medium | 11 |
| 341 | Gizmo's coordinate system: remember or reset | Axes | **Axes at the start**: The last used, World, The object's; R4 itself is on this page | The last used (`viewport/options.rs:732`) | easy | 11 |
| 345 | Typed numbers during a move | Moving things | **Type a number while dragging**: on or off (12 Enter moves 12 in the project's unit) | off: keys pressed in a drag are passed over (0328) | medium | 11 |
| 359 | UV snapping distance | Snapping | Part of 256: pieces, corners and rows | 10 points | medium | 5 |

**Left out (6)**

| # | Theirs | Why |
|---|---|---|
| 321 | Soft selection: standard size and fall-off | The app has no soft selection. It is a tool, not a setting, and well worth having: put to the project lead in part 6 |
| 329 | What wins when things overlap | Each mode selects one kind, so points and edges never compete |
| 334 | Commands act at once, or wait for the mouse | Tools wait for a drag, commands act at once: one habit throughout (Interface tour, "Drags follow the pull") |
| 335 | Tools start by themselves from the selection | Same reason: nothing starts because something was clicked |
| 342 | Which axis is active after a change of tool | No axis stays active: a drag takes the handle under it, and locks (Shift + X, Y, Z) do the rest |
| 343 | Turn per pixel; how a drag maps to space | A turn follows the mouse round its ring exactly, so there is no speed to set; Shift makes it ten times finer |

### Modelling

**Already there (2)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 339 | Leftover points removed on delete | Tools | Always: Delete takes the polygons and what only they used |
| 346 | How normals are weighed | Shading | By the Weighted normals modifier, on the shapes that want it (0148) |

**Add (11)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 308 | New objects: at the world's centre, view centre or cursor | New shapes | **New shapes go**: In the middle of the world, Where the view looks (on the ground), Under the mouse (from the B list) | In the middle (`scene/object.rs:152`) | easy | 11 |
| 309 | New objects turned to world, view or cursor | New shapes, More | **New shapes stand**: Straight, As the selected shape, On the surface under them | Straight | medium | 11 |
| 310 | New object: straight into editing | New shapes | **After making one**: Stay in the Model mode, Go to Points, Edges or Polygons | Stay | easy | 11 |
| 311 | New, pasted and copied objects: place in the list | New shapes, More | **In the Objects list they go**: On top, Above the selected one, Inside the selected group; the same for pasted and brought in | On top | easy | 11 |
| 312 | Standard sizes and segments of new shapes | New shapes | **Size and detail of each kind of new shape** (18 kinds, and curves): on the shape itself, ··· → **Use as standard**, and a list here with Back to standard (rows 312 and 352) | `mesh/primitives.rs:61-501` | easy | 11 |
| 313 | New objects smooth or flat | New shapes | **Smooth new shapes by angle**: on or off, 1 to 180° | on, 30° (`scene/object.rs:442`) | easy | 11 |
| 315 | What a copy shares with the first (material, mesh) | Copies | **A copy**: Shares its material, Gets one of its own | Shares it (its first paint makes one of its own, 0232) | medium | 11 |
| 316 | Origin of new objects | New shapes, More | **The pivot of new shapes**: At the bottom, In the middle | At the bottom | easy | 11 |
| 338 | Faces kept together by extrude and others | Tools | **Tools remember how they were last used**: on or off; holds Keep together, extrude, bevel, groove, loop cut, connect, bridge, weld, quadify | off after closing: each starts as standard (`attributes/tool_section.rs:20-120`) | easy | 11 |
| 352 | Accuracy of curves | New shapes | With 312 | each curve has its own detail | easy | 11 |
| 391 | Counts beside names in the sculpt list | Objects list | **Counts beside names in Objects**: Off, Polygons, Triangles | Off | easy | 11 |

**Left out (1)**

| # | Theirs | Why |
|---|---|---|
| 347 | Tangent method | Always MikkTSpace, what every game engine and painter agrees on (0073); another would only make bakes wrong |

### UVs

**Already there (3)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 353 | UV view: line smoothing | The UV Editor | Always smooth |
| 360 | UV snap to pixels | The UV Editor | Snap → Texture pixels; kept between days from round 12 (+50 in part 1.3) |
| 362 | Standard gap between islands | Packing | R26, 8 pixels (16 is put to the project lead already; the description takes what he says) |

**Add (1)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 358 | UV view: backdrop, strength of the picture | The UV Editor | **Strength of the picture behind the UVs**: 10 to 100%, and **the plain background's grey** | full, tinted 150 of 255 for the checker (`ui/theme.rs:570`) | easy | 12 |

### Painting

**Already there (5)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 271 | Pressure on or off for size and strength | Pen and smoothing | Pressure → size, flow and (Sculpt) strength, each on or off; kept between days with 374 |
| 272 | Pen tilt and turning | Pen and smoothing | Tilt works on Bristle and Dry brush, by itself (0337). Turning the pen isn't told by the driver call the app uses |
| 273 | Eraser end of the pen | Pen and smoothing | Always: the eraser end erases (`ui/pen.rs:21`) |
| 375 | Paint overlapped UVs once per stroke | Brushes | Always: a stroke covers each texture pixel once, however many pieces lie on it (`paint/stroke.rs:12`) |
| 380 | Paint on copies, not the first pictures | Layers | Always: a picture brought in is copied, and each shape gets its own texture at its first paint (0232) |

**Add (18)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 111 | Colour picker: shape (circle or square) | Colour picker | **Picker**: Wheel, Sliders, Square with a bar; remembered (rows 111 to 113) | Wheel, forgotten at closing (`attributes/colour_picker.rs`, `PickerMode`) | easy | 12 |
| 112 | Colour picker: parts shown and their size | Colour picker | With 111: which parts show (lightness, palettes, numbers), and the wheel's size | all; 128 points (`WHEEL`) | easy | 12 |
| 113 | Colour picker: remember its last form | Colour picker | With 111: remembered | forgotten | easy | 12 |
| 114 | Colour numbers: 0 to 1, percent, 0 to 255 | Colour picker | **Colour numbers**: 0 to 255, 0 to 1, Percent | 0 to 255, and hex | easy | 12 |
| 115 | Colour numbers linear or as on screen | Colour picker, More | **Numbers are**: As on screen, Linear (as shaders count) | As on screen | easy | 12 |
| 367 | Brush pointer: hide while drawing | The brush in the view | **Hide the ring while painting**: on or off; the same for Sculpt | off | easy | 12 |
| 368 | Brush pointer: centre dot | The brush in the view | **A dot in the middle**: on or off | off | easy | 12 |
| 369 | Brush pointer: brush picture and fall-off shown | The brush in the view | **Show the tip on the surface before painting**: Ring only, The tip's picture, The colour it would leave; strength and colour (rows 369 and 370) | Ring only | medium | 12 |
| 370 | Colour of the picture lying on the surface | The brush in the view, More | With 369 | - | easy | 12 |
| 371 | Each tool remembers its own size | Brushes | **Each tool keeps its own**: Size, Size and tip, Everything, Nothing (rows 371 and 372) | Nothing: brush, eraser and effects share one (`brush_rows.rs:76`); Sculpt's brushes already keep their own | medium | 12 |
| 372 | Each tool remembers its brush | Brushes | With 371 | - | medium | 12 |
| 374 | Stroke smoothing at start | Brushes | **The brush at the start**: As I left it, As standard, One of my brushes; with it smoothing, mirror, pressure, trim row, second colour (C108) | As standard: smoothing off, 30% when on (`brush_rows.rs:226`) | easy | 12 |
| 376 | Repeat of new fills | Layers | **Tiling of new graph fills**: ×⅛ to ×32 | ×1 (0270) | easy | 12 |
| 377 | Layer pictures or plain icons | Layers | **Layer pictures**: Small, Big, None | Small, 26 points (`ui/paint_layers.rs:52`) | easy | 12 |
| 378 | Only the active texture set shown | The view while painting | **Show only the material being painted**; the others: As they are, Pale, Hidden | As they are | medium | 12 |
| 382 | Missing baked maps: make, ask, skip | Layers | **When a mask or graph needs a map that isn't baked**: Make it, Ask, Leave it out and say so | as today in each place; the builder writes down which | medium | 12 |
| 384 | Mirror marks: strength | The view while painting | **The mirror's sheet and line**: strength 0 to 100%, the same for Symmetry and Sculpt | 100% (`viewport/mirror_plane.rs:13-15`) | easy | 12 |
| 386 | Brushes only touch what's selected | Brushes | **Paint only the selected polygons**, when there are any: on or off; the same for Sculpt | off: a mask does it | medium | 12 |

### Sculpting

**Already there (1)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 387 | Live view through smoothing while sculpting | Shown | Asked at the first stroke: Bake into the shape, or Sculpt under the modifiers, with them hidden |

**Add (1)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 385 | Protected (masked) area: colour, strength, pattern | Shown | **The mask's shade**: colour, strength | darker (`app/gpu.rs:1341`) | medium | 12 |

**Left out (2)**

| # | Theirs | Why |
|---|---|---|
| 389 | Stamp grey; stamp size from materials | An alpha's black does nothing and its white everything; there is no middle grey to shift |
| 390 | Soft joining and voxel options | Remesh for sculpting has its own settings, kept between days with C111 |

### Materials

**Already there (2)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 393 | Preview: size | Preview | The preview is as big as its panel; library cards are +32 in part 1.3 |
| 402 | Nodes: make room when inserting | The canvas | Always: boxes make room, in the same undo step |

**Add (8)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 392 | Standard material for new objects | New materials | **A new shape gets**: Default, or a material of yours; **colours of new ones** (the eight in turn) | Default grey (`scene/object.rs:584`, `materials.rs:27`) | easy | 12 |
| 394 | Preview: which shape or scene | Preview | **At the start**: shape (ball, cube, flat, model), look, backdrop, light, exposure: As I left them, As standard | As standard: forgotten at closing (`material/preview_options.rs`) | easy | 12 |
| 395 | Preview: made as you go, or on request | Boxes | **Work out pictures**: As I go, After I let go, When asked | As I go | easy | 12 |
| 400 | Nodes: grid, snap, map, info, errors | The canvas | **The small map**, **the grid of dots**: on or off, kept between days. Columns, refusals and checks are always there | map on, forgotten; dots as today | easy | 12 |
| 401 | Nodes: wire curve, thickness, colours | The canvas | **Wires**: Curved, Straight, Stepped; thickness 50 to 300%; colours by kind under Colours and sizes | Curved, 100% | easy | 12 |
| 403 | Nodes: previews on new ones, size | The canvas | **Pictures on new boxes**: on or off; **size** Small, Standard, Big | on; 128 pixels (`material/pictures.rs:23`) | easy | 12 |
| 404 | Nodes: cost shown by colour | The canvas | **Show how long each box takes**, by colour: on or off | off | medium | 12 |
| 405 | Nodes: shake to unhook | The canvas, More | **Shake a box to take it off its wires**: on or off | off (Bypass does nearly the same) | medium | 12 |

### Baking and exporting

**Already there (8)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 381 | Baking: graphics card, live preview, keep prepared meshes | Baking | Preview on the model is there (0252). Bakes are worked out by the processor, in the background; prepared shapes needn't be kept |
| 398 | Normal map style: OpenGL or DirectX | Export | R72 (green up or down), and by engine; the bake follows |
| 432 | Ask each time, or use saved choices | Export | Always: Export… asks, Export again and every save use what was chosen |
| 436 | Frame everything after an import | Import | Always: what came in is selected and framed |
| 439 | Textures inside the file, or beside it | Export | By kind of file: inside a `.glb`, beside an `.obj` |
| 440 | Triangles on export; how four-sided faces split | Export | R67; always split as the view does (0073) |
| 441 | Tangents: MikkTSpace | Export | Always MikkTSpace (0073) |
| 442 | Border colour past the islands: width, method | Export | R70, 16 pixels; Blend seams chooses how they meet |

**Add (10)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 27 | Outside pictures: copy in, link or ask | Pictures | **Pictures you bring in**: A copy in the project, A copy that follows its file. Following, the file's path is kept beside the copy, and a changed file is fetched again (rows 27 and 59 are this one setting) | A copy in the project (0244, 0284, 0285) | hard | 13 |
| 32 | Standard folder: textures | Folders | **Folder for textures and pictures** | as 31 | easy | 8 |
| 33 | Standard folder: exports | Folders | **Folder for exports** | as 31 (`app/project.rs:95-334`) | easy | 8 |
| 39 | Outside picture editor | Pictures | **Program for pictures**: Windows' choice, or one of yours; **Open in another program** on a picture or a paint layer, fetched back when it is saved there (needs 27) | no such command | medium | 13 |
| 59 | Fetch changed pictures again by themselves | Pictures | With 27; a followed file's change shows within a second or so, as one undo step | not fetched | hard | 13 |
| 433 | Remember the last choices for each format | Export | **Each Made for remembers its own choices**: on or off (rows 433 and 434) | off: only the last export's are kept (`exporting.rs:150`) | medium | 13 |
| 434 | Named export presets | Export | **Presets of your own**: name, use, take out, share; in Made for under the ready ones | not there | medium | 13 |
| 437 | Unit and scale on import and export | Import | Export has units (R65). For import: **Read OBJ as**: Metres, Centimetres, Millimetres, Inches; Ask (rows 437 and 438) | Metres, unless the file says (`fileio/obj.rs`) | easy | 13 |
| 438 | Axis on import and export | Import | With 437: **Y up, Z up** | Y up | easy | 13 |
| 443 | When a file exists: ask, replace, next number | Export | **When the file is there already**: Ask, Replace it, Next number | Ask, by Windows; Export again replaces it | easy | 13 |

**Left out (7)**

| # | Theirs | Why |
|---|---|---|
| 28 | Link paths: relative or full | The copy is always in the project; a followed file's path (27) is kept from the project's folder by itself when it can be |
| 29 | Network paths written in full | Companies' shared drives; Windows' own paths already work |
| 30 | Extra folders searched for missing textures | Nothing goes missing: the picture itself is in the project |
| 430 | Cut-off for see-through pixels | Always a half, the same as the material written for the engine; another number here would show something else than the game |
| 444 | Colour of imported and exported pictures | A picture's use decides: colours as screen colours, the rest as plain numbers, as every engine reads them |
| 446 | Link to another running program (Blender, game engine) | Exporting into the game project at every save does this for engines; a link to another modeller would be a program of its own |
| 447 | 3D-print size and layer height | The slicer's job; the Export window shows the print's size and checks it |

### Scripts

**Already there (7)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 448 | Scripts in files: never, ask, trusted folders | Safety | R86: a project's scripts stay off until turned on, and again when they change |
| 450 | Which dangerous commands are stopped | Safety | Always: scripts can't reach the internet or other programs, and files only where allowed |
| 451 | Notice when something was stopped | Safety | Always: a bar, the status bar and the output say so |
| 452 | Record of what was stopped | Safety | Always, in the Scripts panel's output, until the app closes; kept in the record of 463 |
| 455 | Scripts at start, on or off; warn when changed | Moments | R87, in the Script manager |
| 456 | Add-ons: list, search, on or off, own settings | Scripts | R83, R84: the Script manager's list, on or off, each with its settings; search comes with round 12 |
| 462 | Script memory and time limits | Limits | W61, W62 |

**Add (11)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 37 | Asset library folders | Your files | **More folders to read from**: a list, for scripts, sculpting alphas and own boxes, beside the app's own (rows 37 and 454) | only the app's folder (`app/lib.rs:55-61`) | medium | 14 |
| 40 | Outside text editor, with line number | Script editor | **Editor for scripts**: Windows' choice, or one of yours, with where to put the file and line in its call | **Open in your own editor** uses Windows' choice (`app/platform.rs:42`) | easy | 12 |
| 68 | Script font (fixed width) and size | Script editor | **Font** and **Text size** (8 to 32) of the editor and output | egui's own, 12 (`theme.rs:353`) | easy | 12 |
| 307 | Actions recorded as a button | What you do | **Keep what I do as a script** (and put it on a button): a new kind of work, see 461 | not there | hard | 21 |
| 449 | Forget earlier answers | Safety | **Forget every permission given**, beside the list in the Script manager | one by one only | easy | 12 |
| 454 | Script folders | Your files | With 37 | only the app's folder | medium | 14 |
| 458 | Script editor: wrap, brackets, tabs, line numbers, zoom | Script editor | **Long lines go on below**, **Line numbers**, **Close brackets**, **Spaces for a tab** (2, 4, 8): colours in 90, size in 68 | as today: line numbers on; the builder writes down the rest (`scripts_panel/editor.rs`) | easy | 12 |
| 459 | Script window opens on output or on an error | Script editor | **Show the output when**: A script says something, Something is wrong, Never | as today: only in the panel | easy | 12 |
| 460 | Lines kept in the console | Script editor, More | **Lines kept in the output**: 500 to 50,000 | 5,000 (`scripts_panel.rs:37`) | easy | 12 |
| 461 | Actions shown as script; what is recorded | What you do | With 307: **Show what I do as script lines** in the output, to learn from and copy | not there | hard | 21 |
| 519 | Settings from scripts | Settings from scripts | Scripts can read any setting, and change those marked harmless, after being allowed (`Settings:get`, `Settings:set`) | not there | medium | 14 |

**Left out (2)**

| # | Theirs | Why |
|---|---|---|
| 453 | Trusted folders for add-ons | Trust goes by what a script holds, not by where it lies, which is safer |
| 457 | Add-on sources, updates, access keys | No shop online |

### Saving and backups

**Already there (14)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 8 | Autosave on or off | Backup copies | W58 |
| 9 | Minutes between autosaves | Backup copies | W59, 1 to 30 minutes |
| 10 | Number of autosaves kept | Backup copies | W60, 1 to 20 |
| 15 | Autosave only after a change | Backup copies | Always: no copy without a change (`ui/autosave.rs`, `tick`) |
| 20 | Offer the rescued file after a crash | Backup copies | Always: the question after a crash, and an emergency copy (0036) |
| 21 | Show where unsaved work is kept | Backup copies | The folder is shown on today's Autosave page |
| 22 | Ask before closing unsaved work | Saved files | Always asked; no switch, on purpose: it is what stands between a slip and lost work |
| 23 | Smaller (packed) project files | Saved files | Always packed (`fileio/project.rs:387`); nothing to choose, as nobody would feel it |
| 24 | Packed autosaves | Saved files | Always packed, as 23 |
| 38 | Open double-clicked files with the program, for all users | Saved files | Always: the setup program ties `.avtl` to the app (`installer/windows/setup.iss:72`), for the person or for everyone |
| 503 | Saved at once, on exit, or by a button | Settings file | Always by themselves: within 30 seconds, and at closing (0320) |
| 506 | Take over from an older version | Settings file | Always: older files are read as they are (0320), and round 2 keeps to it |
| 508 | Broken settings file: start anyway, say so, keep the old | Settings file | Always for the file as a whole (0320); from round 1 also for one bad value in it |
| 520 | Settings as a readable text file | Settings file | `settings.json` is text; from round 2 each setting has its own line |

**Add (18)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 11 | Autosave folder: beside the project, shared, own | Backup copies | **Where backup copies go**: The app's folder, Beside the project, A folder of yours. Leftovers are looked for in the old place too | The app's folder (`app/backups.rs:19`) | medium | 8 |
| 12 | Autosave name; scene's name in it | Backup copies | With 11: beside a project a copy is named after it with its date and time, so it can be found by hand | the app's own names | easy | 8 |
| 14 | Countdown to the next autosave in the status bar | Backup copies | **Say in the status bar when the next copy comes**: on or off | off | easy | 8 |
| 16 | Autosave when idle, so it never interrupts drawing | Backup copies, More | **Wait until the mouse is still**: on or off. A copy never starts in the middle of a drag or stroke | off (`ui/autosave.rs`, `tick`) | easy | 8 |
| 17 | Save over the project, or only a side copy | Backup copies, More | **Save the project too**: on or off. Off, only a side copy is made | off (0036) | medium | 8 |
| 18 | Older versions kept at each save | Saved files | **Older versions kept at each save**: 0 to 20 | 1, `name.avtl.bak` (`fileio/project.rs:1126`) | easy | 8 |
| 19 | Next numbered file at each save | Saved files | **Ctrl + S saves**: Over the same file, As the next number (`crate_002`); also a command of its own, **Save as the next number**, without a key | Over the same file | easy | 8 |
| 25 | Picture inside the file: none, view, camera | Saved files | **Keep a small picture of the view in the project**: on or off, for the start page | off, none is kept today | medium | 8 |
| 44 | Notice when opening an older file | Saved files | **Say when a project was made by an older version**, and that saving brings it up to date: on or off | off: nothing is said | easy | 8 |
| 463 | Log: level, days or size kept, open its folder | Records | **A record of what the app does** (what started, what failed, no names of files unless ticked): Off, Faults, Everything; days kept; **Open its folder** | not there | medium | 15 |
| 504 | Export and import everything as one file | Settings file | **Save to a file…**, **Load from a file…** | only by copying `settings.json` | medium | 14 |
| 505 | Choose what to take in (keys, colours, layout, rest) | Settings file | With 504: ticks for settings, colours, keys, layouts, brushes and boxes, looks | - | medium | 14 |
| 507 | Backups of settings by themselves, and a way back | Settings file | **Go back to an earlier copy**: the ten last days that differ, by date | one, for damage only (`settings.json.bak`) | easy | 14 |
| 509 | Safe start: standard settings, no add-ons | Settings file | **Start with standard settings once**: hold Shift while the start picture shows, or `--safe`; scripts and own fonts stay off | not there | easy | 15 |
| 510 | Profiles: several complete setups | Setups | **Setups**: several complete ones, by name, switched here or by command search | one | medium | 14 |
| 512 | Portable: everything beside the program | Settings file, More | **Beside the program**: a file named `portable` there keeps everything in its folder | Windows' folder for app data | medium | 14 |
| 513 | Own folder for settings | Settings file, More | **Folder for settings**, moved with everything in it; also `--settings <folder>` | as 512 (`eframe::storage_dir`) | medium | 14 |
| 514 | Open the settings folder | Settings file | **Open the folder**, for settings and for backup copies | the path is shown for copies | easy | 3 |

**Left out (2)**

| # | Theirs | Why |
|---|---|---|
| 13 | Ask before each autosave | A copy is made in the background without stopping your work, so there is nothing to agree to; 14 and 16 do the job |
| 511 | Between computers | No accounts or servers; a folder that is copied between computers does it (513), or a file (504) |

### Speed and memory

**Already there (6)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 180 | Edge smoothing of lines apart | Drawing | Always: lines and dots are smoothed on their own (0316) |
| 388 | Simpler shading above a count | Drawing | Always: a heavy shape is drawn simpler where nobody can see it (0316) |
| 407 | Memory for undo | Undo | W57 |
| 421 | When unused graphics memory is freed | Memory | W5: sleeping tabs free it |
| 427 | Textures load in the background | Drawing | Always, in the background |
| 428 | Heavy scenes open with the view paused | Drawing | Always: a heavy shape is made ready in the background while everything else works |

**Add (16)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 179 | Edge smoothing, and how much | Drawing | W29 is there, renamed **Smooth outlines**; adds **2×** and, where the card can, **8×** | Automatic (`viewport/options.rs:463`) | medium | 15 |
| 181 | Resolution of the view: full, half, while moving | Drawing | **Sharpness of the view**: Full, Three quarters, Half; and **Only while it moves** | Full | medium | 15 |
| 249 | Quality in one choice: fast, standard, best | top of the page | **In one choice**: Fast, Standard, Best; sets 179, 181, 418, 419, soft corners and 416, and says so (rows 249 and 431) | Standard | medium | 15 |
| 406 | Number of steps | Undo | **At most this many steps**: No limit, 10 to 10,000 | No limit: only memory counts (0022) | easy | 15 |
| 408 | Steps always kept, whatever the memory | Undo, More | **Always keep the last**: 0 to 100 steps, whatever they weigh | none kept for sure (`scene/history.rs:36`); a warning says when a step alone is too big | medium | 15 |
| 411 | Undo covers selections or view moves | Undo | **Undo goes back over**: Everything, Changes only (selections come along with them); **moves of the view too**: on or off | Everything; off (0029, `scene/history.rs`) | medium | 15 |
| 413 | Which graphics card | Graphics | **Graphics card**: Windows' choice, or one by name; after a restart, with a way back if the window doesn't open (496) | Windows' choice (`app/gpu.rs:1079`) | medium | 15 |
| 414 | Drawing system (Vulkan, DirectX, OpenGL) | Graphics | **Drawn through**: Automatic, Vulkan, DirectX 12; as 413 | Automatic | medium | 15 |
| 415 | Processor cores used | Processor | **Processor cores used**: All, All but one, Half, or a number | All (`mesh/parallel.rs:23`) | easy | 15 |
| 416 | Frame rate limit; vertical sync | Drawing | **Pictures a second, at most**: The screen's, 30, 60, 120; **wait for the screen**: on or off | The screen's, on | medium | 15 |
| 417 | Quiet views drawn less often; stop when hidden | Drawing | **When the app is behind others**: Draw less, As usual, Stop | As usual | easy | 15 |
| 418 | Texture size limit in the view | Memory | **Textures in the view, at most**: Full size, 4096, 2048, 1024, 512 (only as shown; files are untouched) | Full size | medium | 15 |
| 419 | Texture sharpness at a slant | Drawing, More | **Textures seen at a slant**: 1, 2, 4, 8, 16× | 1×: none is asked for (`render/renderer.rs:673`) | easy | 15 |
| 426 | Largest thumbnail made by itself; cache size | Memory | **Memory for material pictures**: 128 MB to 4 GB | 512 MB (`matgraph/cache.rs:41`) | easy | 15 |
| 431 | Measure my computer and suggest settings | top of the page | With 249: **Measure this computer** draws a test scene for some seconds and sets the one choice | not there | medium | 15 |
| 464 | Maker's extras | Drawing, More | **Numbers for makers**: time a frame takes, what it draws, in the view | not there (`render`, `FrameStats` counts them) | easy | 15 |

**Left out (8)**

| # | Theirs | Why |
|---|---|---|
| 409 | Undo for painting apart | One history, in the order you worked: two would let paint and shape fall out of step |
| 410 | Undo off | A way to lose work; a small undo memory does the job |
| 412 | Undo history kept in the project | Projects would grow by up to the undo memory, and old steps would have to be read for ever |
| 420 | Graphics memory limit | No program can ask Windows for a fixed share safely through this drawing library; 418 and 179 are what lowers it |
| 422 | Shader cache; clear it | Shaders are made in a moment at the start; none are kept on disk, so nothing needs clearing |
| 423 | How shaders are built | As 422 |
| 424 | Smoothing on the graphics card | Subdivide is worked out as the export needs it, so the view shows what goes out |
| 425 | Ray tracing | No ray tracing in the view |

### This project

**Already there (1)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 361 | Real-size textures instead of stretched ones | This project | Always: shapes come with UVs at their real size, aim set in pixels a metre |

**Add (4)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 26 | Author and notes in the file | This project | **Notes**: a text field kept in the project, never written to exported files. No author's name (exports hold no names, RULES.md) | empty | easy | 13 |
| 363 | Standard texture size for density | For new projects | **Texture size** and **pixels a metre** for new projects (rows 363 and 365; the audit's C106) | 2048 and 512 (`scene/units.rs:76`) | easy | 12 |
| 365 | Standard texture size and maps of new paint projects | For new projects | With 363; and which maps a new painting has (Colour, Roughness, Metal, Glow, Height) | colour, roughness and metal (`attributes/brush_rows.rs:258`) | easy | 12 |
| 515 | For everyone, or for this project | This project | **This project** as a page of its own, each value with its twin **For new projects** | only units have one | easy | 3 and 12 |

**Left out (1)**

| # | Theirs | Why |
|---|---|---|
| 55 | Which axis is up | Up is Z throughout, in tools, files and scripts; the export turns it (Export → Up axis, R66). Colours can be changed to the usual ones (192) |

## 1.2 The window itself, and what belongs to no page

### The window itself

**Already there (2)**

| # | Theirs | Section | Ours |
|---|---|---|---|
| 493 | Reset windows and layout alone | Reset | View → Reset panel layout; it moves into the ticks of 491 too |
| 494 | Changes apply at once | Rows | Always |

**Add (19)**

| # | Theirs | Section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|---|
| 485 | Search over names and explanations | Search | One field over names, sentences, choices and other words for the same thing | none | easy | 3 |
| 486 | Found word marked; other pages show how many hits | Search | The word found is marked; each page in the side list shows how many it holds | none | easy | 3 |
| 487 | Only what I changed | Search | A chip: **Changed** | none | easy | 3 |
| 488 | Mark beside each changed setting | Rows | A dot in the accent colour, and a number on the page | none | easy | 3 |
| 489 | Reset one setting | Reset | The dot, or right-click → **Back to standard** | none | easy | 3 |
| 490 | Reset one page | Reset | **This page back to standard** | none | easy | 3 |
| 491 | Reset everything, with a copy kept | Reset | **Everything back to standard**, after a question with ticks, with a copy kept | there, but it misses 9 of 62 and asks nothing (`settings.rs:232`) | easy | 1 and 3 |
| 492 | Reset hints and "don't ask again" | Reset | **Ask every question again**, on General | only the dissolve question | easy | 8 |
| 495 | Undo of a change in settings | Reset | **Undo the last change** at the foot of the window: Ctrl + Z while the window has the keyboard, back to where it was opened | none | easy | 3 |
| 496 | Try it, then keep or go back (risky ones) | Rows | For size, graphics card and drawing system: **Keep this?**, going back by itself after 15 s | none | medium | 4 and 15 |
| 497 | Says when a restart is needed, with a button | Rows | **After a restart** on the row, and **Restart now** at the foot (work is saved or asked about first) | nothing needs one today | easy | 15 |
| 498 | Standard value shown in the tip | Rows | In the tip: *Standard: 100%* | in a few texts only | easy | 3 |
| 499 | Plain explanation with every setting | Rows | Every setting has a sentence, under its name or in its tip | most; eight have none (audit 2.5) | easy | 3 |
| 500 | Small picture or live example beside a setting | Rows | Small pictures for the choices that are looks (tool menu, layouts, outline, wires, scroll bars), drawn by the app itself, and the pen's field (270) | the accents only | medium | 9 |
| 501 | Often-used settings first | Pages | What people change most comes first on each page, and **Often changed** at the top of General | by age | easy | 3 |
| 502 | Rare settings hidden until asked for | Pages | **More** at the foot of each section, closed | none | easy | 3 |
| 518 | Link or name to point at a setting | Rows | Right-click → **Copy its name**; command search opens a setting by name | search finds 13 switches | easy | 3 |
| 521 | Welcome: "which program do you come from?" | Start | **Welcome** at the first start, and at any time from Help: how do you move the view, which keys do you know, how big shall it be | none | medium | 14 |
| 522 | Settings reached from where they apply (right click) | Rows | Right-click on a control elsewhere → **Its setting…**; the menus' **All settings…** open their own page | the menus open the page last seen | medium | 3 |

### No page: nothing in the app they would belong to

**Left out (45)**

| # | Theirs | Why |
|---|---|---|
| 41 | Outside player for films | No films |
| 42 | Outside compare program for files | A project is one packed file, so a program that compares texts would show nothing |
| 43 | Outside zip program | Packing is built in |
| 45 | Ignore a file's version | Unsafe: older files are read properly, newer ones refused with the reason |
| 46 | Text language of old files | No old files with another alphabet; everything is Unicode |
| 49 | Delay loading outside parts; unload on save | Projects can't link to each other |
| 54 | Fixed scale for new scenes | One unit is a centimetre everywhere in the app; the units above are only how it is shown |
| 56 | Text or packed file format | One project format |
| 57 | Windows' own file window or the program's | Windows' own file window is used, with everything a person has set in it |
| 58 | File window: recent folders, only fitting files, hidden files, endings, thumbnails | As 57: no file window of our own |
| 60 | Folder watched for new files | 27 follows the files that matter; importing whatever lands in a folder would fill a project by surprise |
| 116 | Size of gradients | Gradient bars follow the panel's width and the interface size |
| 145 | Editable limit when much is chosen | Attributes changes any number of shapes at once; there is no limit to raise |
| 234 | Size of lights, cameras and helpers | No lights or cameras in the scene, and helpers have a real size of their own |
| 238 | Size of the light-preview ball | There is no preview ball in the view; the Material page's preview has its own size (393) |
| 242 | Correct sorting of see-through layers | Surfaces in the view are whole or cut out, never half see-through over each other, so there is nothing to sort |
| 245 | HDR screen | The window is drawn in ordinary range (`Rgba8UnormSrgb`, `render/renderer.rs:33`), and games' textures are checked in it |
| 247 | Stretched screens corrected | Screens have square pixels |
| 252 | Render frame: blank outside it | No render camera to frame for |
| 263 | Ctrl-click as right click | A Mac habit; the app is for Windows and Ctrl + click adds to the selection |
| 348 | Smoothing method | One method |
| 350 | Layers: new objects take the layer's settings | Objects have groups, not layers with settings |
| 379 | Save changed pictures: ask, always, never | Painted pictures are in the project and saved with it, so none is left over to ask about |
| 383 | Weight colours | No bones, so no weights |
| 396 | Several materials made by dropping on faces | Polygons get a material by being selected; the slots are made by themselves |
| 397 | Material sits on the mesh or the object | One way: the material belongs to the shape's polygons |
| 399 | Double click opens nodes or the plain editor | A material's settings are open in Attributes as soon as it is chosen, with a button to its graph |
| 445 | Layers matched by name on import | No layers; shapes come in by name |
| 465 | Trial features, each on or off | No feature is let out half done, so there is nothing to switch |
| 474 | AI helper or connections from other programs, on or off | There is none in the app, and nothing outside can steer it |
| 484 | Sticky Ctrl, Shift and Alt | Windows' own Sticky Keys does it, for every program alike |
| 516 | Shows which project or company setting wins | A project's value and the one for new projects never compete, so there is nothing to win |
| 517 | Locked by a company | Made for one person, not for a company's rules |
| 523 | Timeline, keys, curves, ghosts, playback | No animation (0123, later phases) |
| 524 | Units of time, frame rate | No animation |
| 525 | Sound | No sound |
| 526 | Bones and inverse kinematics | No bones yet |
| 527 | Simulation and caches | No simulation (0283) |
| 528 | Video strips | No video |
| 529 | Renderer choice; render devices; render output | The app makes no finished pictures yet (0123). When its own renderer is built, its settings come with it, as a page under Work |
| 530 | Render folder and cache limits | As 529 |
| 531 | Radiosity and scene-description (USD) layers | Made for film |
| 532 | VR | A feature of its own, for another kind of work |
| 533 | Menu bar and trackpad on a Mac | Windows only (0317) |
| 534 | Notes drawn in the view: colour, eraser size | No notes drawn in the view; frames with notes are on the material canvas |

## 1.3 The audit's own: what no other program's list has

What Aventail has or could have that none of the 534 rows covers. Numbered with a plus.

**Already there (28)**

| # | Page, section | Ours |
|---|---|---|
| +1 | Interface, Bars and panels | W2, layout buttons or small tabs. **Help → Try the small layout tabs** goes (audit 2.2) |
| +2 | Interface, Bars and panels | W3, where project tabs sit |
| +3 | General, Projects | W4, New and Open start a new tab |
| +4 | General, Updates | W11, the version skipped, Ask about it again |
| +5 | Interface, Menus | W15, right-click opens the quad menu (its tip is mended in round 1) |
| +6 | Interface, Bars and panels | W16, the paint and sculpt tools in the left bar |
| +7 | Speed and memory, Drawing | W30, steady frame rate; from round 1 **While painting** counts Sculpt too |
| +8 | Viewport, Shown over shapes | W39 hard edges, W40 seams |
| +9 | Viewport, Shown over shapes | W42, collision |
| +10 | Selecting and snapping, Selecting | W46, back to the Model mode when nothing is selected |
| +11 | Selecting and snapping, Snapping | W49, Ctrl flips snapping while dragging |
| +12 | Selecting and snapping, Snapping | W54, the kit grid |
| +13 | Selecting and snapping, Moving things | R2, texture lock |
| +14 | Selecting and snapping, Axes | R3, locked axes: shown here, and always free at the start from round 1 |
| +15 | Viewport, Shown over shapes | R5, bake seams |
| +16 | Materials, Preview | R6, a numbered checker for each object |
| +17 | UVs, The UV Editor | R7, the mip level of the texture picture: stays in UV → Texture picture, being about one picture |
| +18 | Modelling, Copies | R8 to R10, the live mirror's axes, offset and welding |
| +19 | Viewport, Shown over shapes | R11, shaded or wireframe: stays a button in the view, shown here too |
| +20 | Viewport, Preview | R15 to R17, the paint preview, its light and surroundings |
| +21 | Viewport, Preview | R19 to R22, as the player will see it; the switch is always off at the start from round 1 |
| +22 | Keys, Keys on screen | R23, which keyboard is drawn |
| +23 | UVs, six groups, as in UV → Settings | R24 to R62, the 39 values of the UV tools: the same values in both places |
| +24 | Baking and exporting, Export | R63, R64, R68, R69, R71, R73 to R75: the rest of what the last export used. Made for lists what the app has then: Solis is gone by that time, Cascade joins when it can read models |
| +25 | Scripts, Scripts | R81, R82, R85: palette buttons, keys and permissions, in the Script manager, linked from the page (keys also on Keys) |
| +26 | Saving and backups, Settings file | R88 to R92, your brushes, boxes, graphs, recipes and used colours: no settings, but ticks in Save to a file |
| +27 | This project, This project | The project's own (audit 1.4): kit grid, kit-sized shapes, mending, trim sheet, game project folder and export on every save, bake settings |
| +28 | Viewport, Camera | R1, four views: stays F5, a middle click and the Panel menu; +37 is about the start |

**Add (26)**

| # | Page, section | In the app: name and choices | Standard, as today | Size | Round |
|---|---|---|---|---|---|
| +29 | Colours and sizes, Interface | **An accent of your own** (C3): a colour, its light and text shades worked out and kept readable | seven ready ones (`ui/theme.rs:69`) | easy | 9 |
| +30 | Colours and sizes, Interface | **Accent on the Paint and Sculpt pages** (C4): Quiet grey-blue, The same as everywhere | Quiet grey-blue (`workbench.rs:996`) | easy | 4 |
| +31 | Interface, Bars and panels | **Cards on the brush shelf** (C14): Small, Standard, Big | 76 × 70 (`shelf_cards.rs:13`) | easy | 4 |
| +32 | Materials, The library | **Cards in the library** (C15): Small, Standard, Big | 112 × 140 (`library.rs:53`) | easy | 12 |
| +33 | Interface, Layouts | **The layout follows the mode** (C23): on or off | on (`workbench/layouts.rs:300`) | easy | 4 |
| +34 | Interface, Layouts | **Edit layers and Levels come up by themselves** (C24): on or off each | on (`workbench/levels.rs`, `layouts.rs`) | easy | 4 |
| +35 | Mouse and pen, Moving the view, More | **Turn the other way**: Neither, Sideways, Up and down, Both (C36); W34 becomes this | Neither (`tools/controls.rs:189`) | easy | 5 |
| +36 | Mouse and pen, Moving the view, More | **Slide the other way** (C37): on or off | off | easy | 5 |
| +37 | General, Start | **Views at the start** (C48): As I left them, One, Four | As I left them (`viewport/options.rs:714`) | easy | 8 |
| +38 | Colours and sizes, Marks | **Normals, Collision, Helpers, Curves, Handles, Cage, Triangles** (C55): a colour each | `app/gpu.rs:89-122` | medium | 9 |
| +39 | Colours and sizes, Selection | **Strength of the tint on selected polygons** (C58): 0 to 100% | 45% (`app/gpu.rs:62`) | easy | 9 |
| +40 | Colours and sizes, Axes | **The handle under the mouse** (C62): its colour, on the gizmo in the view and the UV Editor | yellow (`viewport/gizmo.rs:19`, `uv_editor/gizmo.rs:45`) | easy | 9 |
| +41 | Viewport, Look | **Looks of your own, by name** (C68): save as, rename, take out; Custom becomes the first | one Custom (`viewport/options.rs:835`) | medium | 10 |
| +42 | Viewport, Look | **A look for the Paint and Sculpt pages** (C70): The same, or one of the list | The same | easy | 10 |
| +43 | Speed and memory, Memory | **Undo memory is for** (C84): Each project, All together | Each project (`workbench/preferences.rs:86`) | medium | 15 |
| +44 | General, Start, More | **The start picture stays** (C90): As short as can be, Long enough to see | at least 0.6 s (`app/window.rs:164`). It always waits for the question about a new version | easy | 8 |
| +45 | Saving and backups, Backup copies, More | **Keep the last copies after closing** (C94): 0 to 20 | 0: a normal close clears them (0036) | easy | 8 |
| +46 | Modelling, Tools | **Modifiers start as** (C105): ··· on a modifier → **Use as standard**, for 17 kinds, listed here with Back to standard | `mesh/*.rs`, `Default` | medium | 11 |
| +47 | This project, For new projects | **Kit grid**, **kit-sized shapes**, **mending**, **bake settings** and **game project folder** for new projects (C106, C113) | 1 m, off, on, 2% and 32 rays, none (`scene/kit.rs:29`, `uv/mend.rs:76`) | easy | 12 |
| +48 | Mouse and pen, Pen, More | **Longest string when smoothing**, **how far Ctrl + drag goes** and **a step of the size keys** (C109) | 60 points, 300 points, 1.15 (`ui/pen.rs:215`, `viewport/brush.rs:75`) | easy | 12 |
| +49 | Sculpting, Brushes | **Sculpt starts**: As I left it, As standard (C111): brush, each one's numbers, look, cavity, symmetry, remesh | As standard (`ui/sculpt_tab.rs:205`) | easy | 12 |
| +50 | UVs, The UV Editor | **The UV Editor starts**: As I left it, As standard (audit 1.5): snapping, grid step, pivot, pixels or 0 to 1, numbers on pieces | As standard: forgotten (`uv_editor.rs:85`) | easy | 12 |
| +51 | Selecting and snapping, Moving things | **The Align window starts**: As I left it, As standard (audit 1.5) | As standard | easy | 11 |
| +52 | Painting, Baking the guides | **Quality of the painter's bakes** at the start (audit 1.5): Draft, Good, Best, The last one | Good | easy | 12 |
| +53 | Modelling, New shapes, More | **Levels of detail for a new set** (C114): how much of the shape is kept, from how far | 50, 25, 12% at 10, 20, 40 m (`scene/lod.rs:217`) | easy | 11 |
| +54 | Painting, Colour picker, More | **Colours used lately, kept** (C116): 8 to 64 | 16 (`ui/colour_shelf.rs:15`) | easy | 12 |

**Left out (10)**

| # | What and why |
|---|---|
| +55 | C17, the width of project tabs: worked out from the room there is |
| +56 | C45, the nearest and farthest zoom: nobody meets them |
| +57 | C48, the order of the four views: little asked for, and the manual's pictures and words would no longer fit |
| +58 | C59, the growth of High contrast: 209 to 223 set each part |
| +59 | C69's other half, reference pictures standing in the views: a feature worth planning by itself, put to the project lead in part 6 |
| +60 | C77, the numbered checker's colours: the project lead chose one checker for everybody (0131) |
| +61 | C83, when a far shape is drawn simpler: chosen so that it can't be seen |
| +62 | C86, when memory counts as low: a safety value |
| +63 | C87, when work moves to the background: tuning, not taste |
| +64 | C88, the most a project may hold: a safety rule (0045) |

**Where each of the audit's 116 went** (row, or + number): C1 61 · C2 63 · C3 +29 · C4 +30 · C5 79 · C6 79 · C7 476 · C8 96 · C9 95 · C10 475 · C11 255 · C12 253 · C13 102 · C14 +31 · C15 +32 · C16 65 · C17 +55 · C18 305 · C19 304 · C20 110 · C21 128 · C22 127 · C23 +33 · C24 +34 · C25 134 · C26 74 · C27 75 · C28 50 · C29 71 · C30 283 to 303 · C31 155 · C32 158 · C33 157 · C34 156 · C35 163 · C36 +35 · C37 163, +36 · C38 151 · C39 151 · C40 149 · C41 168 · C42 169 · C43 177 · C44 178 · C45 +56 · C46 173 · C47 174 · C48 +37, +57 · C49 276 to 282 · C50 209 · C51 212 · C52 221 · C53 221, 224 · C54 222 · C55 +38 · C56 214 · C57 216 · C58 +39 · C59 +58 · C60 192 · C61 197 · C62 199, +40 · C63 256 · C64 185 · C65 185 · C66 186 · C67 191 · C68 +41 · C69 183, +59 · C70 +42 · C71 240 · C72 240 · C73 239 · C74 229 · C75 366 · C76 356 · C77 +60 · C78 193 · C79 179 · C80 416 · C81 413 · C82 415 · C83 +61 · C84 +43 · C85 426 · C86 +62 · C87 +63 · C88 +64 · C89 2 · C90 +44 · C91 5 · C92 31 to 33 · C93 11 · C94 +45 · C95 18 · C96 23 · C97 469 · C98 144 · C99 137, 482 · C100 26 · C101 312 · C102 308 · C103 313 · C104 338 · C105 +46 · C106 363, +47 · C107 392 · C108 374 · C109 +48 · C110 268 · C111 +49 · C112 +23 · C113 +47, +52 · C114 +53 · C115 68, 458 · C116 +54

## 1.4 The counts

| | There | Added | Left out | Together |
|---|---|---|---|---|
| General | 3 | 24 | 8 | 35 |
| Interface | 9 | 44 | 6 | 59 |
| Keys | 3 | 20 | 1 | 24 |
| Mouse and pen | 8 | 47 | 0 | 55 |
| Viewport | 11 | 46 | 1 | 58 |
| Colours and sizes | 1 | 40 | 0 | 41 |
| Selecting and snapping | 9 | 11 | 6 | 26 |
| Modelling | 2 | 11 | 1 | 14 |
| UVs | 3 | 1 | 0 | 4 |
| Painting | 5 | 18 | 0 | 23 |
| Sculpting | 1 | 1 | 2 | 4 |
| Materials | 2 | 8 | 0 | 10 |
| Baking and exporting | 8 | 10 | 7 | 25 |
| Scripts | 7 | 11 | 2 | 20 |
| Saving and backups | 14 | 18 | 2 | 34 |
| Speed and memory | 6 | 16 | 8 | 30 |
| This project | 1 | 4 | 1 | 6 |
| The window itself | 2 | 19 | 0 | 21 |
| No page | 0 | 0 | 45 | 45 |
| **The 534** | **95** | **349** | **90** | **534** |
| The audit's own | 28 | 26 | 10 | 64 |
| **All** | **123** | **375** | **100** | **598** |

- *There* counts a setting, and also what the app always does without a switch when nobody would want it otherwise. A row that is half there counts as added, and says what is there.
- Of the 375 added: 195 easy, 161 medium, 19 hard. 50 of them are parts of another row's setting.
- Added rows by the round that starts them: 1: 3, 3: 17, 4: 32, 5: 33, 7: 20, 8: 41, 9: 40, 10: 39, 11: 22, 12: 48, 13: 10, 14: 14, 15: 20, 16: 8, 17: 9, 18: 13, 19: 1, 20: 3, 21: 2. Rounds 2, 6 and 19 to 21 are mostly work underneath, or one large thing.
- The 32 rows the study was unsure about were looked up in the code: 2 there, 5 added, 25 left out.

---

# Part 2. The settings window

## 2.1 How it works

**It opens** with `Ctrl + ,`, from Edit → Settings…, from any menu's **All settings…** (on the page it is about, not the page last seen), from command search (a setting's name opens its row, lit for a moment), and by right-click → **Its setting…** on a control that has one.

**It looks** like the app's other windows (0087): title bar, side list, rows, footer. New:

- **Size and place.** 860 × 620 points the first time, to the right of the middle, so the view stays in sight. Moved by its title, resized by its edges and corner (at least 620 × 420), and it comes back where it was, on the page it was on. `ui::dialog` sets `resizable(false)` and `.anchor` for every window (`dialog.rs`, `show`), so it gains a `movable()` kind: Settings is the first, Keys follows in round 7. One window for the app, not one in each tab.
- **Live.** Everything applies at once, with no OK button. **While a slider or colour is being dragged** on Viewport, Colours and sizes, or Interface, the window turns nearly clear but for the row in hand, so the change is seen on your own model.
- **Risky ones ask** *Keep this?* and go back by themselves after 15 seconds: interface size, graphics card, drawing system. `Esc` goes back too.
- **After a restart** stands on the rows that need one (card, drawing system), with **Restart now** at the foot, which saves or asks first, and opens the same projects again.

**The search field** at the top holds the keyboard as the window opens. It looks through names, sentences, choices and a list of other words for the same thing ("MSAA", "ambient occlusion", "gimbal", "lazy mouse", "zoom to cursor"). What it finds is shown as real rows, grouped by page, ready to change. The word is marked, the side list shows how many each page holds, and rows under More are found as well. Nothing found: the nearest three, and "Did you mean a key? Look in Keys".

**Three chips** beside the field: **Changed** (only what isn't standard), **Easier to see and use** (interface size, text size, contrast, less movement, colours easy to tell apart, how near the mouse must be, sounds, left hand), and **New** (since the last update).

**A row** is: the name; the control; the value in its unit. Its sentence is under the name when it says something the name doesn't, otherwise in the tip, which always ends with *Standard: …*. **A dot in the accent colour** stands before the name when the value isn't standard: click it for Back to standard. Right-click a row: **Back to standard · Copy its name · Open its manual page**.

**Going back:**

| What | Where | Asks? |
|---|---|---|
| One setting | its dot | no |
| A page | ··· at the page's top, *This page back to standard* | no, but the foot offers **Undo** |
| Everything | Saving and backups, and ··· on every page | yes, with ticks: settings (ticked), colours (ticked), keys, panel layouts, hidden questions, windows' places. A copy of the settings file is kept first |
| The last change, one by one | **Undo** at the foot, or `Ctrl + Z` while the window has the keyboard; back to when it was opened | no |

Your looks, layouts, brushes, boxes, graphs and scripts' permissions are never touched. The project's own values (This project) aren't either.

**More.** Each section shows what many people change, about six rows and never more than eight. The rest stands under **More** at its foot, closed, with a number (*More (4)*); a dot shows when something in it has been changed. What is open stays open.

**Keyboard.** `Tab` and `Shift + Tab` go from field to list to rows; `Up` and `Down` in the side list change the page; `Left` and `Right` change a choice or a slider (`Shift` for ten steps); `Space` ticks; `Backspace` on a row puts it back to standard; `Ctrl + F` goes to the field; `Esc` empties the field, then closes; `Enter` closes unless something is being typed. A clear frame shows where you are. Every row has a name for screen readers, as today's do. (These work only inside this window; see part 6.)

**Sharp screens.** Windows' scale is followed already; **Interface size** goes on top of it (75 to 200% on the slider, 50 to 300% typed, so nobody who set another with today's hidden keys loses it), and **Text size** beside it. The Welcome asks which size reads best, with three samples; the app never changes it by itself. Every page, panel and window is checked at 75, 100, 125, 150 and 200% (round 4).

**Often changed**, at the top of General, repeats eight rows (the same values, not copies): Interface size, How you move the view, Turning speed, Zoom speed, Keys, Accent, Snapping, Backup copies.

## 2.2 Setups, files, and people from other programs

- **Setups** (*Saving and backups*): several complete sets of settings, colours, keys and layouts, with a name ("Pen", "Mouse", "Small screen"). The one in use is named at the window's top when there is more than one; it is switched there or with command search. A new one starts as a copy. Project files, brushes and recent projects are shared by all.
- **Save to a file… and Load from a file…** (`.aventail-settings`, one readable file; the ending comes from `branding.rs`) with ticks: settings, colours, keys, layouts, looks, brushes and boxes. Never recent projects, folders, permissions, trusted scripts or skipped versions, and the window says so. Loading shows what it holds and what would change ("41 settings, 6 keys; 12 differ from yours"), then: **Use it**, or **Keep it as a new setup**. The settings before are kept as a copy.
- **Starting points** (*Welcome*, Help → Welcome, and ··· on Mouse and pen, and on Keys). By what the hands do, never by a program's name (0014, 0046):
  1. *How do you move the view?* Five moving pictures of a mouse, one for each way there is; **Try it here** on a small cube.
  2. *Which keys move, turn and size?* `W R S` (Standard), `W E R`, `G R S`, `E R T`; the same with a pen in the left hand.
  3. *How big shall it be?* Three samples.
  4. *Dark, darker, lighter?*
  Each answer sets a handful of ordinary settings and lists them, so nothing about it is hidden. "Leave everything as it is" is the first button. It is shown once to new people; those who already use the app only get one line in the status bar about it.
  "Axis colours as most programs have them" belongs to question 2's list, unticked.
- **This project** stands last in the side list, under a line, with the project's name and a grey square before each row, no dot: these values belong to the file and an undo step takes them back. Beside each: **For new projects**, which is a setting like the others.

## 2.3 Every page, drawn in words

Side list, with four small headings: **App** General, Interface, Keys, Mouse and pen · **View** Viewport, Colours and sizes, Selecting and snapping · **Work** Modelling, UVs, Painting, Sculpting, Materials, Baking and exporting, Scripts · **Computer** Saving and backups, Speed and memory · *(line)* **This project**.

**General**
- *Often changed:* the eight rows above.
- *Start:* When the app opens · New projects start from · Views at the start. **More:** The start picture stays
- *Projects:* New and Open start a new tab · Recent projects listed, Clear the list · Folder for projects
- *Units and numbers:* New projects in · Show the unit · Decimals · Step of the little arrows. **More:** Speed of dragging a number · Little arrows · Lengths change unit by themselves · Angles in · Shares shown as
- *Questions:* a tick each, Ask every question again
- *Notices:* A notice stays, and shows · Sound · Flash on the taskbar
- *Files:* A file dropped on the window
- *Updates:* Look for new versions · How often · A new version · the one skipped · "Nothing else ever uses the internet, and nothing about you or your work is sent."

**Interface**
- *Size:* Interface size · Text size · Rows. **More:** Bolder text · Text on the pixel grid · Even spacing · Font
- *Help:* Tips · Wait before a tip · Tips say · Mark what's new. **More:** Dim the app behind questions
- *Bars and panels:* Shown · The status bar shows · Layout buttons · Project tabs · Button size · Paint tools in the left bar. **More:** The view's menu line · Panel tabs show · Left column · Buttons show · Cards on the shelf · Pictures in menus · Scroll bars · Tool's numbers by the work
- *Menus:* Right-click opens the quad menu · Menus open to the. **More:** When pointed at · Close when the mouse leaves
- *Tool menu:* Look · Size · Keys around the ring · Tap E to open. **More:** How far to point
- *Command search:* Used lately first · Opens
- *Layouts:* yours, with Save this one as… · Layout at start · The layout follows the mode · Reset. **More:** Kept with each project · Edit layers and Levels by themselves · Panels in windows of their own
- *Bars and menus of your own:* Change the buttons… · Change the quad menu… · Favourites
- *Movement and keyboard:* Less movement · Show where the keyboard is

**Keys** (part 3 describes it)
- the drawn keyboard and the list, sharing one field; the set in use, Save as, Load, Print
- *Adding to a selection:* the four ways (W47)
- *Keys on screen:* Show the keys that go with Ctrl, Shift, Alt · Show the keys I press · Which keyboard is drawn

**Mouse and pen**
- *Moving the view:* How (six ways, with a picture each) · Alt + mouse everywhere · Turn round · Zoom to the mouse · Show the turning point · The wheel the other way. **More:** Turning level or free · Turn, slide or zoom the other way · Drag to zoom by · Zoom goes on while held · Fly
- *Speeds:* Turning · Zooming with the wheel · Zooming by dragging · Glide between views. **More:** Sliding · Framing fills
- *Clicks:* Double-click time · A click becomes a drag after · How near the mouse must be · Select with. **More:** Points, edges, gizmo and snapping by themselves · Pointer shows the tool
- *Drags:* Comes round at the screen's edge · Drag a shape to move it in one go. **More:** Drag anywhere with the middle button
- *Wheel:* with Ctrl · with Shift · with Alt · over a number
- *Pen:* How it answers · A full press at · Try the pen here. **More:** Pen through · A click becomes a drag after · Pass over double taps · String, drag and steps
- *Touch* and *3D mouse:* shown only when the computer has one, or by search

**Viewport**
- *The view's switches at the start.*
- *Look:* the looks as small pictures, yours after them, Start from · a picture behind · for the Paint and Sculpt pages; a chosen look of yours opens its ten rows
- *Grid and axes:* Show the grid · Lines every · Colour and strength · World's axes. **More:** A stronger line every · How far · Height · Follows the zoom · Behind the shapes
- *Camera:* Field of view · Use this view as the opening one · View dice: shown, size, corner. **More:** Nearest shown · Clicking the dice goes flat · frames the selection · Flat views move together · Buttons for moving
- *Shown over shapes:* Cavity and its strength · Soft corners, strength, reach · Edges, how strong · Hard edges · Seams · Normals, length · Triangles · Polygons facing the wrong way. **More:** Hide those that face away · Collision · Bake seams · Pivot marks · Points in every mode · Dots in polygons · Numbers · Not flat · Edges facing you fade
- *Written in the view:* Name, camera, grid step · Counts. **More:** Pictures a second · Name under the mouse · Lines through the mouse
- *Gizmo:* Size · Thickness. **More:** Three sizes · Squares and boxes · What Rotate shows · X Y Z
- *Preview:* Light turned, surroundings, exposure · As the player will see it · Texture pixels. **More:** Glow · Bright spots · Brightness

**Colours and sizes**
- *The top:* Colour set · Contrast · Easy to tell apart
- *Interface:* Darker, Standard, Lighter, Light, As Windows · Accent, one of your own · Accent on the Paint and Sculpt pages. **More:** Three colours that make the rest · Every colour… · Corners · Lines · Icons · Shadows · Gap between panels
- *Selection:* High contrast · Selected · Under the mouse · A selected shape is shown by · Outline · Tint. **More:** What is inside a group too
- *Points and lines:* Points · Lines · five colours. **More:** Selected ones by themselves · Curves and handles
- *Marks:* eight colours in a grid · Lines by kind. **More:** Thickness · seven more colours
- *Axes:* the four ways · the lit handle
- *UV Editor:* Points · Lines · Colours… · Stretch
- *Painting and scripts:* Brush ring · Behind see-through · Script colours…

**Selecting and snapping**
- *Selecting:* Only what is visible · Selecting starts with, brush size · A box takes · A click on nothing. **More:** Back to the Model mode · Things behind each other · Polygons by their dot · After Delete
- *Snapping:* On · To points, edges, polygons, grid · Kit grid · Turns every · Sizes every · Ctrl flips it. **More:** Along an edge · Snapping distance
- *Moving things:* Texture lock · Type a number while dragging · Align starts
- *Axes:* World or the object's · at the start · Locks (always free at the start)

**Modelling**
- *New shapes:* Go · After making one · Smooth by angle · Their sizes and detail… **More:** Stand · Pivot · In the list · Levels of detail
- *Tools:* Remember how they were last used · Modifiers start as…
- *Copies:* Share their material · the live mirror's axes, offset, welding
- *Shading and the Objects list:* counts beside names

**UVs**
- the six groups of UV → Settings, with the same names: Seam suggestions, Unwrapping, Packing, Relax and fit, Player view, Auto-unwrap; the padding is called **Space between pieces**, so it no longer shares a name with the export's
- *The UV Editor:* starts as · Strength of the picture behind

**Painting**
- *Brushes:* The brush at the start · Each tool keeps its own · Paint only the selected polygons
- *The brush in the view:* Show the tip before painting · Hide the ring while painting · Dot in the middle
- *The view while painting:* Only the material being painted · Mirror's sheet
- *Colour picker:* Wheel, sliders or square · Colour numbers. **More:** Parts shown · As on screen or linear · Colours kept
- *Layers:* Layer pictures · Tiling of new fills · When a map isn't baked · Quality of bakes

**Sculpting**
- *Brushes:* Sculpt starts · Hide the ring · *Shown:* The clay · Cavity · Mask's shade

**Materials**
- *New materials* · *Preview* at the start, a checker for each object · *The canvas:* Small map · Dots · Pictures on boxes, size · Work out pictures. **More:** Wires · Time each box takes · Shake to unhook · *The library:* cards

**Baking and exporting**
- *Export:* the last export's choices · Each Made for remembers its own · Presets of your own · When the file is there · **Space painted beyond pieces**
- *Import:* Read OBJ as, up · *Pictures:* a copy, or a copy that follows · Program for pictures · *Folders* · *Baking:* quality

**Scripts**
- *Limits* · *Script editor:* Font, size, colours, long lines, line numbers, tab · Editor for scripts · Output. *Safety:* Forget every permission, Script manager… · *Your files* · *Settings from scripts*

**Saving and backups**
- *Backup copies:* On · Every · Keep · Where, Open the folder · Say when. **More:** Wait until the mouse is still · Save the project too · Keep the last after closing
- *Saved files:* Older versions kept · Ctrl + S saves · Picture in the project · Older version notice
- *Setups* · *Settings file:* Save to a file, Load, Go back to an earlier copy, Open the folder, Everything back to standard. **More:** Beside the program, Folder · *Records*

**Speed and memory**
- *The top:* Fast, Standard, Best · Measure this computer
- *Drawing:* Smooth outlines · Sharpness of the view · Steady frame rate · Pictures a second · Behind others. **More:** At a slant · Numbers for makers
- *Graphics* · *Processor* · *Memory:* Sleeping tabs, Textures at most, Material pictures · *Undo:* Memory, For each project or all, Steps. **More:** Always keep the last · Undo goes back over

**This project** Units · Texture size, pixels a metre · Kit grid, kit-sized shapes · Mending · Trim sheet · Game project folder, export on every save · Bake settings · Notes; each with **For new projects** beside it where that means something.

**What keeps it from frightening anyone:** a page shows between 6 and 25 rows and never more than eight in a section; the first page anyone sees is Often changed; everything has a standard that already works; and the window never needs to be opened at all.

---

# Part 3. Keys of your own

DESIGN.md §5.4 has promised this from the start ("every action is a named command with a configurable hotkey"). It is the biggest gap against the other programs, and the largest piece here: rounds 6 and 7.

## 3.1 What there is today

- **95** commands in one list (`CommandId`, `ui/commands.rs:20`), each with a name, a picture, its key and its help; **110** more actions in command search (`command_search.rs`).
- Keys are **read in 51 files, in 130 places**, from about 50 constants and many keys written out on the spot. The Keys window lists them from the constants and by hand (`workbench/shortcuts.rs`, 1,597 lines).
- **263 of the app's 7,160 texts name a key** ("hold Ctrl", "Extrude (D)"). With keys of one's own they would be wrong. The language layer already swaps `[` and `]` for what the person's keyboard prints (`words::use_brackets`), which is the way out: a text says `{key:extrude}`, and the layer puts in the key as it is now, or leaves the brackets out when there is none.
- Scripts' commands do have keys of their own, with a saved form that works (`SavedKey`, `script_commands.rs:53`) and a warning when one is taken (`taken_by`, `script_manager.rs:28`). Both are used again.

## 3.2 The page

The **Keys** page and the window behind the **Keys** button become one: the drawn keyboard above, the list of commands below, one field for both.

- **The list:** every command, with a key or without, in groups (File, Select, Move, turn and size, Modelling, UVs, Painting, Sculpting, Materials, View, Windows, Scripts). Each row: picture, name, where it works (the coloured dots there are today), its keys as buttons, a dot when changed.
- **Giving a key:** click the key (or **+** for a second one) and press the new one. `Esc` cancels, `Backspace` leaves the command without a key. Right-click a key on the drawing: *Give it to…*. Right-click any button or menu entry in the app: **Give it a key…**.
- **Finding by key:** the small keyboard button in the field: the next key pressed is looked for, not run. The drawing works too: click a key.
- **Clashes, said before anything is saved.** "Ctrl + B is Brighter in the Paint mode": **Take it** (the other is left without, and marked), **Keep both** (only when they work in different places and can never meet), **Cancel**. The rule for "can meet" is the situations' own: Anywhere meets everything, Dragging meets nothing else, the Points, Edges and Polygons modes are three places from round 6 (today they are one).
- **Chips:** With a key · Without · Changed · Clashing · New, beside the places' chips.
- **Going back:** one key by its dot, a group, or all.

## 3.3 Ready sets

A set is a short list of differences from Standard, so a new command reaches every set by itself. Named by their keys, with a sentence saying whom they suit without naming a program.

| Set | What it says | What changes |
|---|---|---|
| **Standard** | The app's own | nothing |
| **W E R** | If your hands know W, E and R for moving, turning and sizing | E turns, R sizes; the tool menu goes from E to S, which is free then; Q and W stay |
| **G R S** | If you press G to move, R to turn, S to size | G moves, X deletes beside Delete, Shift + D copies; Slit, which has X today, gets a free key |
| **E R T** | If E moves, R turns and T sizes | E moves, T sizes, S shows all three gizmos, the tool menu goes to W |
| **For the left hand** | If the mouse or pen is in your left hand | the tools' keys are mirrored to the right half: P for Q, O for W and so on, by place; menus open to the left (109) |

The pairs above are the recommendation; the builder settles the rest of each set, and a test proves that no set has a clash or leaves a command it moves without a key. **Your own:** any change makes "Standard, changed"; **Save as…** gives it a name; as many as you like.

## 3.4 Files

**Save to a file…** writes the names of commands and keys as readable text, only what differs. **Load…** shows what is new, changed and clashing first. A command the app doesn't know (a newer version's, or a script you don't have) is kept and shown grey, never thrown away. **Print** opens a page in the browser, by place, as the keys are now.

## 3.5 What stays fixed, and why

| Fixed | Why |
|---|---|
| `Esc`, `Enter`, `Tab` in windows, fields and questions; `Esc` ends a drag | The way out of anything must be the same for everybody, also when a set went wrong |
| Arrows, `Home`, `End`, `Backspace`, `Delete`, and `Ctrl + A, C, V, X, Z, Y` **while typing** | Windows' own habits in every field. Outside fields these are commands like any other |
| `Shift` finer and `Ctrl` snap **while dragging** | They are held, not pressed, and every tool uses them alike. What `Ctrl` does is switched by W49; the ways to add to a selection are W47 |
| The left, middle and right mouse button | They have their own page (147, 148, 299). The side buttons are free (296) |
| `Alt + F4`, `Alt + Tab`, the Windows key, `Print Screen` | Windows takes them first; the page says so when one is pressed |
| Edit → Settings… is always in the menu | So keys can be put right even when `Ctrl + ,` was given away |

Letters go by what is printed on them, and the two brush size keys by their place, as today; a saved key keeps that. Keys that a keyboard can't type on its own (a German `+`, a French number) are said while setting one.

## 3.6 Hold to use

For the tool keys (move, turn, size, select, loop cut and so on), **Hold to use, let go to go back** (293): a tap switches as today; held for more than 0.2 s and let go after use, the tool before comes back. Off as standard. It is worked out in one place (round 6's table), so no tool needs to know.

---

# Part 4. How the code carries it

*Built in round 2, more simply than this: [decision 0363](../decisions/0363-each-setting-on-its-own.md) says what and why.*

Checked against the code on `main` at 642ada0e. The audit's 5.3 holds; these are the exact shapes, and four things it didn't say (marked **New**).

## 4.1 The description, in `crates/config`

`config` is empty and at layer 1; it may use only `words` (layer 0). So it can hold no type of `tools` or `ui`, and choices are kept as plain words:

```rust
pub struct Setting<T: 'static> {
    pub id: &'static str,            // "mouse.turn_speed": never changes, never used again
    pub page: Page, pub section: &'static str, pub more: bool,
    pub name: &'static str,          // text!(…), shown with tr
    pub why: &'static str,           // one or two sentences
    pub words: &'static [&'static str], // other words for it: searched, never shown
    pub standard: T,
    pub kind: Kind<T>,               // Switch, Choice(&[Choice]), Whole{range, step}, Number{range, step, unit}, Colour, Text, Folder, File, List
    pub scope: Scope,                // App, NewProjects
    pub now: When,                   // AtOnce, KeepAsked, AfterRestart
    pub harmless: bool,              // a script may set it
    pub since: u32,                  // the build it came in: the New chip
}
pub struct Choice { pub word: &'static str, pub name: &'static str, pub why: &'static str, pub picture: Option<Picture> }
```

- One `const` for each, in one file a page (`config/src/pages/mouse.rs`), listed once in `ALL: &[&dyn Described]`. A setting that is not in `ALL` is found by a test that reads the source, as `text_checks` reads it for texts.
- **An enum of another crate** (`tools::Scheme`, `ui::LookChoice`) gets `word()` and `from_word()` where it lives; a test holds its `ALL` against the description's choices, both ways.
- **Speeds and sizes are whole percents** (`u16`) of today's constants, which stay where they are as the 100%. That keeps `NavigationSettings` comparable as it is now (`Eq`, `tools/controls.rs:147`), and "100%" is exactly today.

## 4.2 The store

```rust
pub struct Settings { changed: BTreeMap<&'static str, Value>, unread: BTreeMap<String, String> }
impl Settings {
    pub fn get<T: Kept>(&self, s: &Setting<T>) -> T;   // checked, or the standard
    pub fn set<T: Kept>(&mut self, s: &Setting<T>, v: T);  // equal to the standard: taken out
    pub fn is_changed(&self, id: &str) -> bool;
    pub fn back(&mut self, what: What);                // One(id), Page, Everything(ticks)
}
```

- **Only what differs from the standard is kept.** **New:** today every value is written, so a better standard reaches nobody; the app twice had to rename a saved field to get round it (`select_visible`, `right_click_menu`; 0126). Kept this way, a new standard reaches everyone who never chose otherwise. A person who *chose* today's standard can't be told from one who never looked, and that is accepted.
- `unread` holds entries this version doesn't know or can't read, as they were, and writes them back untouched.
- **One owner:** `SceneTabs` holds the store. Each frame the tab in use gets it as `Arc<Settings>` (also in egui's data, as the accent and the pen are handed down today), and gives back a list of changes, applied before the next frame. `take_shared_from` (`workbench/sharing.rs:36`) loses its lines for settings, and with them the fault of forgetting one.
- **Inner code doesn't change:** once a frame, and only when the store changed, small functions fill the structs drawing and tools already read (`NavigationSettings`, `SnapSettings`, `SceneLook`, `ViewOptions` while it lasts). What a person switches while working (shading, surface, mip level) stays in `ViewOptions`.
- Anything the view draws by must be a field of `ViewportView`, whose comparisons name every field (`viewport/renderer.rs:146, 240`), or the last picture is shown again after a change.

## 4.3 The file

- `settings.json` stays as 0320 made it: written whole on another thread, with a copy, joined between two windows key by key. Each setting becomes **one entry**: `"set.mouse.turn_speed": "150"`. So one bad value loses one setting; two windows changing two things both win; unknown entries are kept, as `joined` starts from what the file holds.
- **New: taking out must be joined too.** `joined` (`settings_file.rs:209`) only adds and replaces: it goes through what this window has. When Back to standard removes an entry, the old value would stay in the file and come back at the next start. It has to take out what `before` had and `ours` hasn't, unless the other window changed it since. This is the first thing to build and test in round 2.
- **Bad values are said**, once, in the status bar with the settings' names, and kept in the file under `unread` until the person sets something else.

## 4.4 Moving today's file over

1. A file without `"settings_form"` is of today's form. It is first copied to `settings.json.before-<build>`, once, and never deleted by the app.
2. The nine blocks (`view_options`, `accent`, `units`, `undo_memory`, `autosave`, `tool_menu`, `uv_tools`, `export_settings` and the limits in `scripts`) are read **field by field** (4.5), and what isn't standard becomes entries. What stays as blocks: the five layouts, the lists, the rest of `scripts`, and the few values of `ViewOptions` that aren't settings.
3. The old blocks **stay in the file, unread from then on**, so an older version still starts with the settings it knew. `settings_form` says which form was moved, so nothing is moved twice.
4. The interface scale is read from egui's memory (`app.ron`) that one time and becomes an entry; from then on the app sets it each start.
5. **Proof that nobody loses anything:** a real file of today, with every one of the 62 and the remembered ones set to something else than standard, is kept as a test file; moved, saved, read again, each value is compared by hand-written expectations, then the app is drawn before and after and the pictures compared.

## 4.5 Reading a block field by field (round 1, used again in round 2)

**New, and simple:** every block has `#[serde(default)]` (checked: the six that are structs, and the structs inside them; accent, units and undo memory are single words), so a text with only one field, `(tab_sleep:Never)`, is a whole block. A small reader splits the block's text at its top commas (minding brackets, quotes and nesting), tries each field alone, keeps those that read, tries again one level down in those that don't, and reads the joined rest. About 80 lines in `app/settings_file.rs`, no knowledge of any setting, and it mends fault 2 for every block at once. It is fuzzed with cut, doubled and random texts: it may never panic, and never give less than the whole text would.

**Solis shows why it matters:** it leaves Made for before this overhaul (its own small pull request, between the painter's rounds 4 and 5), and `preset: Some(Solis)` in a person's `export_settings` would throw away all their export settings the day the name goes. That pull request guards that one word itself; if it hasn't been built yet, this reader is the better guard, and can go into it. From round 1 every word is guarded, so Cascade's preset can come and go freely.

## 4.6 Tests that need no upkeep

Over every description, so a new setting is covered the day it is written:

| Test | Fails when |
|---|---|
| `each_reads_well` | no name, no sentence, a name used twice on a page, an id used twice, another program's name in a shown text |
| `each_standard_is_allowed` | the standard is outside its range or choices |
| `standards_are_today` | the structs filled from an untouched store differ from their own `Default` (the proof that new settings change nothing) |
| `each_survives` | saved, read, moved between tabs, or joined from two windows it isn't the same; unknown, wrong, too long and random values don't fall back alone |
| `each_goes_back` | one, its page, or everything back to standard leaves it changed |
| `each_is_found` | search doesn't find it by its name and each of its words, or command search can't open its row |
| `each_does_something` | nothing in the source reads it (its `const` is named only in `config`) |
| `each_is_drawn` | the window, opened on its page with More open, has no control with its name; or it can't be reached with `Tab` |
| `both_places_agree` | a quick switch elsewhere and the row show different values |
| `old_ids_stay_dead` | an id once taken out is used again (a list of them is kept) |

Beside them: reference pictures of the window (three pages, 100 and 150%), and the heavy-mesh check once in rounds 10 and 15.

## 4.7 The manual written from the descriptions

`docs/manual/settings.md` keeps its words by hand, with a table for each page between two marks. A test writes them (`UPDATE_SETTINGS=1`, as `UPDATE_LANG=1` does for texts): name, what it does, choices or range, standard, More or not. Without it, the test fails when they differ. The keys' table in `keyboard-shortcuts.md` is written from round 6's list in the same way. Links to a setting's own page are a field of the description, checked by the user guide's build.

## 4.8 Adding a setting afterwards

One `const` with its sentence and standard; one place that reads it; its words in the manual where the feature is explained; the CHANGELOG. (Today: 10 to 20 places, four of which fail without a word.)

## 4.9 Colours, constants, keys

- **Colours** (round 9): `theme.rs`'s constants (the interface, icons, scripts, about 60 for the UV Editor and stretch) and `gpu.rs`'s 30 become two plain structs, `InterfaceColours` and `ViewColours`, made from the settings when they change. First commit: the same numbers through the structs, with every reference picture unchanged; only then the page.
- **Constants in `tools`** (`GIZMO_SIZE`, `GRAB_DISTANCE`, `POINT_RADIUS`, `EDGE_RADIUS`, the speeds, `NEAR_PLANE`, `DEFAULT_FOV_Y`) become arguments or fields, with the constant as the standard.
- **Keys** (round 6): `config::keys` holds `Command { id, name, places, standard: &[Keys] }` for every action (the 95, the 110, and what is written out on the spot), and `Keymap` answers one question, `pressed(ui, command)`. A test forbids `consume_key`, `consume_shortcut` and `key_pressed` outside it and the fields, the way one forbids egui's own number fields today (`number_field.rs`). Moved over with no key changed: `bindings()` before and after give the same list.
- **Files under 500 lines** (CONTRIBUTING.md, rule 3): `ui/settings.rs` (1,059) becomes `ui/settings/` with the window, rows, search and the few rows drawn by hand (looks, accent, folder, pen field, keys).

---

# Part 7. What the unread pages could still hide

A last look at these before the round named, when somebody is awake to allow pages. None would change the plan's shape; each could add a row or two.

| Before round | Where | What it might add |
|---|---|---|
| 5 | 3ds Max's **Mouse** window; ZBrush's **Edit** and **Tablet** groups (from memory only) | ways of moving, pen sensitivity, resistance at the edge |
| 7 | the key editors of **Cinema 4D** and **Maya** (from memory only) | how clashes and several keys are shown, keys for each panel |
| 8 | 3ds Max's **Units** window and **Help** panel; Blender's real **standard values** | fractions of inches, rounding of what is shown |
| 9 | Cinema 4D's **Scheme Colors**, Maya's **colour editor**, the first part of Blender's **3D view colours** | colours of things we show that no list named |
| 10 and 11 | 3ds Max's **Grid and Snap** window and the other **viewport tabs**; Maya's **Subdivs** and **Font** | strength of snapping, snapping to frozen or hidden things, statistics written in the view |
| 12 | Maya's **Node Editor** and **Hypershade**; **Marmoset Toolbag** (all from memory); 3ds Max's **Color Management** | canvas habits, preview scenes |
| 13 | the choices of **each file format** in Cinema 4D | what people expect when a file comes in |
| 14 | Maya's **Search** and **Help** pages | nothing much |

Also thin: what people *say* about pen settings, autosave and accessibility (never searched for). Worth ten minutes before rounds 4, 8 and 12. And the tool that read the pages sums them up, so where a range is copied from another program rather than chosen here, it should be checked at its page.
