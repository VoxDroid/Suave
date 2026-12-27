<p align="center"><img src="res/icon.svg" width="112" alt=""></p>
<h1 align="center">Suave</h1>
<p align="center">A liquid shell for Windows 11. It takes the place of the taskbar, the Start menu, quick settings,<br>notifications and Alt+Tab, in one program of 1.9 MB.</p>

<p align="center">
<a href="https://github.com/VoxDroid/Suave/releases/latest"><img src="https://img.shields.io/github/v/release/VoxDroid/Suave" alt="Newest release"></a>
<a href="https://github.com/VoxDroid/Suave/releases"><img src="https://img.shields.io/github/downloads/VoxDroid/Suave/suave.exe?label=downloads" alt="Downloads of suave.exe, all versions"></a>
<a href="https://github.com/VoxDroid/Suave/releases/latest"><img src="https://img.shields.io/github/downloads/VoxDroid/Suave/latest/suave.exe?label=newest%20version" alt="Downloads of suave.exe, newest version"></a>
<a href="LICENSE"><img src="https://img.shields.io/github/license/VoxDroid/Suave" alt="Licence: GPL-3.0"></a>
<a href="https://github.com/VoxDroid/Suave/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/VoxDroid/Suave/ci.yml?branch=main&amp;label=CI" alt="State of the checks"></a>
<img src="https://img.shields.io/badge/Windows-11-0078D4" alt="Windows 11">
<img src="https://img.shields.io/badge/Rust-1.90%2B-B7410E" alt="Rust 1.90 or newer">
</p>

<p align="center"><a href="https://voxdroid.github.io/Suave/">Website</a> · <a href="docs/README.md">Documentation</a> · <a href="https://github.com/VoxDroid/Suave/releases">Releases</a></p>

<p align="center"><img src="docs/images/open.webp" width="100%" alt="The bar grows into the home panel with music and a calendar, and flows back again"></p>

The bar, the dock and every panel are **one shape** around your screen. A panel is not a window that pops up: the edge of the screen swells
until there is room for it, and flows back when you are done. Everything takes its colour from your wallpaper.

> **0.2, early.** It has been tested with one screen; with several, it stands on the main one and the taskbar of Windows is hidden on all
> of them. It is careful with your taskbar and brings it back even after a crash, but expect rough edges.

**Contents:** [Install](#install) · [What is in it](#what-is-in-it) · [Keys](#keys) · [Light](#light) ·
[Your taskbar always comes back](#your-taskbar-always-comes-back) · [Documentation](#documentation) · [Build it](#build-it) ·
[What comes next](#what-comes-next) · [Support](#support) · [Contributing](#contributing) · [Licence](#licence)

## Install

Open PowerShell and paste this line. It asks before it changes anything and needs no administrator rights.

```powershell
irm https://raw.githubusercontent.com/VoxDroid/Suave/main/install.ps1 | iex
```

From then on Suave starts when you sign in, and the taskbar and Start menu of Windows stay away. There is no button to leave it by accident.
The same line updates and keeps your settings, and Suave can also update itself, in its settings, *About*. To remove it and have Windows back as it was:

```powershell
irm https://raw.githubusercontent.com/VoxDroid/Suave/main/uninstall.ps1 | iex
```

Suave is not signed yet, so Smart App Control blocks it where that is turned on.

**Just want a look?** Download `suave.exe` from the [releases](https://github.com/VoxDroid/Suave/releases) and start it. Windows warns you
about a program it does not know: choose *More info*, then *Run anyway*. Suave then runs beside the taskbar, and
<kbd>Alt</kbd>+<kbd>Space</kbd> opens its search. This line in PowerShell ends it, with the folder you saved it in:

```powershell
& "$HOME\Downloads\suave.exe" --quit
```

[Install, update and remove](docs/install.md) says what each line does, what is changed and how to check the download.

## What is in it

![The home panel over an evening in the dunes](docs/images/home.webp)

| | |
|---|---|
| ![Quick settings](docs/images/quick.webp) | ![Notifications](docs/images/news.webp) |
| **Quick settings.** Network, Bluetooth, dark mode, keep awake, volume, brightness and your wallpapers. The arrow beside the volume leads to outputs, the microphone and a volume for up to five programs that play. | **Notifications.** They hang from the bar for a moment and wait in a list. Your "do not disturb" and the choices you made for single apps still count. |
| ![Search with a sum](docs/images/sum.webp) | ![Settings](docs/images/look.webp) |
| **Search.** Apps, files, sums, addresses and the web. It forgives a typing mistake and knows initials. | **Make it yours.** Behind the gear: any colour, dark or light, clear glass, round or tight corners, what stands in the bar, the dock, the search. Six looks are one click away, and yours can be saved. |
| ![Two windows of File Explorer shown above the dock](docs/images/previews.webp) | ![A list of things to do beside the music](docs/images/todo.webp) |
| **A dock that does what a taskbar does.** Rest on an app to see its windows live, right click for its recent files, a new window, pin or close; pull icons to another place. | **A calendar to work with.** Choose a day, type "dentist 15:00", get reminded; other calendars can be read along. **To do, timer and stopwatch** stand beside it. A running timer counts in the bar. The search knows them too: `timer 10`, `todo buy milk`. |
| ![All desktops side by side](docs/images/desktops.webp) | ![The session screen with a warning about unsaved work](docs/images/session.webp) |
| **All desktops at once**, with their windows live: go to one, pull a window to another, close one, add or remove a desktop. Changing desktops, the windows glide while the wallpaper and the bar stand still. Both need Windows 11 24H2 or later. | **Session screen** behind the power button: lock, sleep, sign out, hibernate, restart, shut down. It says which programs mark unsaved work in their title or ask Windows to wait. |

![The bar: the desktops, the time with a running timer, the rings for processor and memory, and music beside the clock](docs/images/bar.webp)

- **Any side, any shape**: the bar and the dock stand at the top, bottom, left or right. The bar is part of the frame, a straight strip, a
  floating piece or three islands; the dock has a shape of its own, down to a bare row of icons.
- **Music in the bar**: what your computer plays moves in it, as bars, silk, an aurora, beads, a tide, dots or blocks, or as a liquid along the edge.
- **All icons of the notification area**, the hidden ones too, with the clicks and menus of their own programs.
- **Colour picker** in quick settings: a loupe follows the pointer on every screen, a click copies the pixel as `#RRGGBB`.
- **Alt+Tab** with large icons. A quick press changes the window without showing anything.
- **What a taskbar has**: the battery, the keyboard layout, a dot while a program listens or looks, and do not disturb. A right click on the
  mark, or <kbd>Win</kbd>+<kbd>X</kbd>, opens a menu with Task Manager, Settings, Terminal, Run and the rest.
- **Drag into the dock**: programs, folders, files and links, and drop a file on an app to open it. Explorer's menu can pin as well.
- **The dock keeps its own pins**, and an app that flashes for attention is marked on its icon.

The [guide](docs/guide.md) goes through all of it.

## Keys

| | |
|---|---|
| <kbd>Win</kbd>, <kbd>Win</kbd>+<kbd>S</kbd>, <kbd>Alt</kbd>+<kbd>Space</kbd> | Search |
| <kbd>Win</kbd>+<kbd>A</kbd>, <kbd>Win</kbd>+<kbd>N</kbd> | Quick settings, notifications |
| <kbd>Win</kbd>+<kbd>X</kbd>, or a right click on the mark | Task Manager, Settings, Terminal, Run, Power and more |
| <kbd>Win</kbd>+<kbd>1</kbd> … <kbd>9</kbd> | The apps in the dock |
| <kbd>Win</kbd>+<kbd>/</kbd> | Every shortcut, of Suave and of Windows; type to find one. Also in quick settings |
| <kbd>Win</kbd>+<kbd>Ctrl</kbd>+<kbd>←</kbd> <kbd>→</kbd> | The next desktop |
| <kbd>Win</kbd>+<kbd>Tab</kbd>, or a right click on the desktops | All desktops at once: arrows, <kbd>Tab</kbd>, <kbd>Enter</kbd>, <kbd>Del</kbd>, <kbd>Esc</kbd>; typing searches |
| <kbd>Alt</kbd>+<kbd>Tab</kbd>, then arrows, <kbd>Del</kbd>, <kbd>Esc</kbd> | Choose a window, close it, or change nothing |

If another program has <kbd>Alt</kbd>+<kbd>Space</kbd>, it is <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>Space</kbd>. While Suave only runs beside the
taskbar, that is its only key, and the others do what they always did. All of them are on the [shortcuts](docs/shortcuts.md) page.

## Light

Measured on a Ryzen 5 5600G with a GeForce RTX 5060 Ti, one screen of 1920 × 1080 at 180 Hz:

| | |
|---|---|
| The program | 2.4 MB, one file |
| Movement | 180 pictures a second; the work for one takes 1 to 3 of the 5.6 ms there are |
| Processor while nothing happens | about 0.1 % of one core, most of it a thread of the graphics driver |
| Processor while music plays in the bar | a little over 1 % of one core, with the listening |
| Memory in use | 4 MB at rest, 10 to 20 MB while music plays, up to 100 MB with everything open |
| Memory reserved | about 60 to 80 MB, most of it by the graphics driver |
| The guard | 1 MB |

No browser engine, no service, no account. The to-do list and your events are small files, `todo.txt` and `agenda.txt`, beside
the settings in `%LOCALAPPDATA%\Suave`. By itself Suave sends nothing anywhere. A calendar you add by its address is fetched from there, at
most once an hour. It opens your browser when you ask it to
search the web, and it asks github.com for a newer version when you press the button for that, or once a day if you turn that on
(it is off). GitHub then sees what it sees of any download: your internet address and the version of Suave.
[How it stays light](docs/performance.md), and [privacy](PRIVACY.md).

## Your taskbar always comes back

- What it was like is written down before it is hidden.
- A second, tiny copy of Suave only watches. If Suave falls over, it is back within a second. The third time within two minutes, the guard
  gives you the taskbar of Windows back instead.
- While Suave shows your notifications, the settings of Windows say that "do not disturb" is on. That is how Windows' own banners are kept
  away; it is as you had it as soon as Suave ends.
- No system files are changed, and nothing is loaded into other programs.

If something did go wrong, see [troubleshooting](docs/troubleshooting.md#the-taskbar-did-not-come-back).

## Documentation

| | |
|---|---|
| [Install](docs/install.md) | What is needed, what happens, updating and removing |
| [Guide](docs/guide.md) | Every part in daily use |
| [Settings](docs/settings.md) | Every setting and the files behind them |
| [Shortcuts](docs/shortcuts.md) | All keys, and what Windows keeps |
| [Troubleshooting](docs/troubleshooting.md) | When something is wrong |
| [Questions](docs/faq.md) | Screens, games, safety and more |
| [Performance](docs/performance.md) | How it stays light |
| [Design](docs/DESIGN.md) | How it works, and why |
| [Building](docs/building.md) | Tools, tests, the tour and releases |
| [Changes](CHANGELOG.md) | What each version brought |

## Build it

With [Rust](https://rustup.rs) 1.90 or newer:

```powershell
cargo build --release
cargo test
target\release\suave.exe
```

`target\release\suave.exe --help` lists the rest. See [building](docs/building.md).

## What comes next

Not there yet:

- more than one screen;
- tiling;
- the tasks that programs put into their taskbar list;
- names for screen readers.

Coming next: more things for the bar, other languages, and windows that look like Suave.

## Support

For help and questions see [SUPPORT.md](SUPPORT.md), and report a security problem in private as [SECURITY.md](SECURITY.md) says.

If Suave is of use to you, you can support the work:
[Ko-fi](https://ko-fi.com/izeno) · [Buy Me a Coffee](https://buymeacoffee.com/izeno) · [Liberapay](https://liberapay.com/izeno) ·
[Open Collective](https://opencollective.com/voxdroid)

## Contributing

Reports, ideas and changes are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) first.

## Licence

Copyright (C) 2026 VoxDroid. Suave is free software under the [GNU General Public License, version 3](LICENSE): use it, change it and pass it on, but
whoever passes on a changed version has to publish its code under the same licence.
