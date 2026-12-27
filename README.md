<p align="center"><img src="res/icon.svg" width="112" alt=""></p>
<h1 align="center">Suave</h1>
<p align="center">A liquid shell for Windows 11. It takes the place of the taskbar, the Start menu, quick settings,<br>notifications and Alt+Tab, in one program of 2 MB.</p>

<p align="center"><img src="docs/images/open.webp" width="100%" alt="The bar grows into the home panel with music and a calendar, and flows back again"></p>

The bar, the dock and every panel are **one shape** around your screen. A panel is not a window that pops up: the edge of the screen swells
until there is room for it, and flows back when you are done. Everything takes its colour from your wallpaper.

> **0.2, early.** It has been tested with one screen. It is careful with your taskbar and brings it back even after a crash, but expect rough edges.

## Install

Open PowerShell and paste this line. It asks before it does anything and needs no administrator rights.

```powershell
irm https://raw.githubusercontent.com/VoxDroid/Suave/main/install.ps1 | iex
```

From then on Suave starts when you sign in, and the taskbar and Start menu of Windows stay away. There is no button to leave it by accident.
The same line updates. It says which version you have, which one is out and what is new, keeps your settings and starts Suave
again. In a script of your own, `$env:SUAVE_DO = 'update'` (or `'install'`, `'remove'`) before the line does it without questions.

Suave can also update itself: in its settings, **About**, *Look for a new version*, then *Update*. `suave.exe --update` does the
same on the console. What it fetches is checked against the SHA-256 of the release before it is started.

To remove it and have Windows back as it was:

```powershell
irm https://raw.githubusercontent.com/VoxDroid/Suave/main/uninstall.ps1 | iex
```

Suave is not signed yet, so Smart App Control blocks it where that is turned on.

Just want a look? Download `suave.exe` from the [releases](https://github.com/VoxDroid/Suave/releases) and start it. Windows warns you
about a program it does not know: choose *More info*, then *Run anyway*. Suave then runs beside the taskbar, and
<kbd>Alt</kbd>+<kbd>Space</kbd> opens its search. This line in PowerShell ends it, with the folder you saved it in:

```powershell
& "$HOME\Downloads\suave.exe" --quit
```

## What is in it

![The home panel over an evening in the dunes](docs/images/home.webp)

| | |
|---|---|
| ![Quick settings](docs/images/quick.webp) | ![Notifications](docs/images/news.webp) |
| **Quick settings.** Network, Bluetooth, dark mode, keep awake, volume, brightness (external screens too) and your wallpapers. The arrow beside the volume leads to outputs, the microphone and a volume for every program. | **Notifications.** They hang from the bar for a moment and wait in a list. Your "do not disturb" and the choices you made for single apps still count. |
| ![Search with a sum](docs/images/sum.webp) | ![Settings](docs/images/look.webp) |
| **Search.** Apps, files, sums, addresses and the web. It forgives a typing mistake and knows initials. | **Make it yours.** Behind the gear: any colour, dark or light, clear glass, round or tight corners, where the bar and the dock stand and what is in them, the search. Four looks are one click away, and yours can be saved. |

![The dock](docs/images/dock.webp)

![Every shortcut on one sheet](docs/images/keys.webp)

- **Any side**: the bar at the top, the bottom, the left or the right, the dock across from it or at a side of its own. An upright
  bar stands its clock, its icons and its music on top of each other; panels grow out of it sideways. Its height can be chosen.
- **Music in the bar**: what your computer plays moves in it, beside the clock or as a liquid along the edge.
- **What a taskbar has**: the battery with its percent, if you like, and a word at 15 and 5 %; the keyboard layout in use, where
  there are two or more (click for the next, right click for the list); a dot while a program listens or looks, with its name;
  do not disturb, with a crossed bell while it is on.
- **A menu of the bar**: right click the mark, or press <kbd>Win</kbd>+<kbd>X</kbd>, for Task Manager, Settings, Terminal, Run and the
  rest; right click an empty place for the bar's settings, the desktop and do not disturb.
- **To do, timer and stopwatch** beside the calendar. Type to add a task, tick it, pull it into place. A running timer counts in
  the bar, and at its end rings at most three times. The search knows them too: `timer 10`, `10 min`, `todo buy milk`.
- **Session screen** behind the power button: lock, sleep, sign out, hibernate, restart, shut down, by mouse or arrow keys, with a
  second press for what ends the session. It says which programs mark unsaved work in their title or ask Windows to wait.
- **Colour picker** in quick settings: a loupe follows the pointer on every screen, a click copies the pixel as `#RRGGBB`.
- **Desktops** glide from one to the next while the wallpaper and the bar stand still.
- **All desktops at once**, with their windows live: go to one, pull a window to another, close one, add or remove a desktop.
- **A dock that does what a taskbar does.** Rest on an app to see its windows live, right click for its recent files, a new window, pin or
  close; pull icons to another place. The pins are Suave's own. An app that flashes for attention is marked on its icon.
  <kbd>Shift</kbd>+click gives one more window, with <kbd>Ctrl</kbd> as administrator.
- **All icons of the notification area**, the hidden ones too, with the clicks and menus of their own programs.
- **Alt+Tab** with large icons. A quick press changes the window without showing anything.

## Keys

| | |
|---|---|
| <kbd>Win</kbd>, <kbd>Win</kbd>+<kbd>S</kbd>, <kbd>Alt</kbd>+<kbd>Space</kbd> | Search |
| <kbd>Win</kbd>+<kbd>A</kbd>, <kbd>Win</kbd>+<kbd>N</kbd> | Quick settings, notifications |
| <kbd>Win</kbd>+<kbd>X</kbd>, or a right click on the mark | Task Manager, Settings, Terminal, Run, Power and more |
| <kbd>Win</kbd>+<kbd>1</kbd> … <kbd>9</kbd> | The apps in the dock; with <kbd>Shift</kbd>, one more window |
| <kbd>Win</kbd>+<kbd>/</kbd> | Every shortcut, of Suave and of Windows; type to find one. Also in quick settings |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>→</kbd> | The next desktop |
| <kbd>Win</kbd>+<kbd>Tab</kbd>, or a right click on the desktops | All desktops at once: arrows, <kbd>Tab</kbd>, <kbd>Enter</kbd>, <kbd>Del</kbd>, <kbd>Esc</kbd>; typing searches |
| <kbd>Alt</kbd>+<kbd>Tab</kbd>, then arrows, <kbd>Del</kbd>, <kbd>Esc</kbd> | Choose a window, close it, or change nothing |

If another program has <kbd>Alt</kbd>+<kbd>Space</kbd>, it is <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>. While Suave only runs beside the
taskbar, that is its only key, and the others do what they always did.

## Light

Measured on a Ryzen 5 5600G with a GeForce RTX 5060 Ti, one screen of 1920 × 1080 at 180 Hz:

| | |
|---|---|
| The program | 1.9 MB, one file |
| Movement | 180 pictures a second; the work for one takes 1 to 3 of the 5.6 ms there are |
| Processor while nothing happens | about 0.1 % of one core, most of it a thread of the graphics driver |
| Processor while music plays in the bar | a little over 1 % of one core, with the listening |
| Memory in use | 4 MB at rest, 10 to 20 MB while music plays, up to 100 MB with everything open |
| Memory reserved | about 60 to 80 MB, most of it by the graphics driver |
| The guard | 1 MB |

No browser engine, no service, no account. The to-do list is a small file, `todo.txt`, beside the settings in
`%LOCALAPPDATA%\Suave`. By itself Suave sends nothing anywhere. It opens your browser when you ask it to
search the web, and it asks github.com for a newer version when you press the button for that, or once a day if you turn that on
(it is off). GitHub then sees what it sees of any download: your internet address and the version of Suave.

## Your taskbar always comes back

- What it was like is written down before it is hidden.
- A second, tiny copy of Suave only watches. If Suave falls over, it is back within a second. The third time within two minutes, the guard
  gives you the taskbar of Windows back instead.
- While Suave shows your notifications, the settings of Windows say that "do not disturb" is on. That is how Windows' own banners are kept
  away; it is as you had it as soon as Suave ends.
- No system files are changed, and nothing is loaded into other programs.

## Build it

With [Rust](https://rustup.rs) 1.90 or newer:

```powershell
cargo build --release
cargo test
target\release\suave.exe
```

`target\release\suave.exe --help` lists the rest. How it works, and why, is in [docs/DESIGN.md](docs/DESIGN.md).

## Not there yet

More than one screen, tiling, the tasks that programs put into their taskbar list, and names for screen readers.

## Licence

Copyright (C) 2026 VoxDroid. Suave is free software under the [GNU General Public License, version 3](LICENSE): use it, change it and pass it on, but
whoever passes on a changed version has to publish its code under the same licence.
