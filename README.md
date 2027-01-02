<h1 align="center">
  <img src="assets/logo.svg" width="72" alt=""><br>
  Tessera
</h1>

<p align="center">
  <b>Retile your Windows desktop.</b><br>
  Bars, a dock, a Start menu, a file manager, tiling, widgets and themes for Windows 11,<br>
  in one Rust process drawn on the GPU. No WebView, no Electron, no injected DLLs.
</p>

<p align="center">
  <a href="https://github.com/redstone-md/tessera/releases/latest"><img alt="Release" src="https://img.shields.io/github/v/release/redstone-md/tessera?include_prereleases&style=flat-square&color=3f8f4f"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-3d4560?style=flat-square"></a>
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-2b5797?style=flat-square">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-b7410e?style=flat-square">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-1f8a70?style=flat-square">
</p>

<p align="center">
  <a href="https://github.com/redstone-md/tessera/releases/latest/download/tessera-setup.exe"><b>Download for Windows 11</b></a>
  &nbsp;·&nbsp; <a href="https://tessera.but.red/">Website</a>
  &nbsp;·&nbsp; <a href="https://tessera.but.red/ru/">Сайт на русском</a>
  &nbsp;·&nbsp; <a href="docs/FEATURES.md">Every feature</a>
</p>

<p align="center">
  <a href="https://tessera.but.red/"><img src="assets/readme/mosaic.webp" width="760" alt="A desktop made of tiles that turn over from the Forest theme to Sandstone and to Synthwave"></a>
</p>

> [!NOTE]
> Tessera is young and moves fast. Everything listed below exists in the code; [docs/FEATURES.md](docs/FEATURES.md) records, feature by feature, what was tried on a running shell and what was not. The desktops pictured here are drawn from the theme and layout files, they are not screenshots.

## Contents

- [What it replaces](#what-it-replaces)
- [Ready desktops](#ready-desktops)
- [Features](#features)
- [How it works](#how-it-works)
- [Memory](#memory)
- [File manager](#file-manager)
- [Themes](#themes)
- [Plugins](#plugins)
- [Install](#install)
- [Configure](#configure)
- [Build from source](#build-from-source)
- [Documentation](#documentation)
- [Contributing](#contributing) · [License](#license)

## What it replaces

<img src="assets/readme/layers.webp" width="100%" alt="The layers of a desktop drawn apart: wallpaper, cards, the file manager, bars, the Start menu and a popup of a plugin">

Every layer is a separate surface you can move, change or switch off. A control that cannot do something says so, and a watchdog brings the Windows taskbar back however Tessera exits.

## Ready desktops

One click under **Settings → Desktop** sets the bars, the Start menu, the cards and the theme. Your pinned apps and wallpaper stay.

<table>
<tr>
<td width="33%"><img src="assets/readme/desktop-tessera.webp" alt="Fields at the top, a dock below, a greeting and a calendar at the side"><br><b>Tessera</b> · fields above, a dock below</td>
<td width="33%"><img src="assets/readme/desktop-macos.webp" alt="A menu bar with menus, a dock, an analog clock and system rings"><br><b>macOS</b> · a menu bar and a dock that grows</td>
<td width="33%"><img src="assets/readme/desktop-macos-dark.webp" alt="The same desktop in dark over a violet wallpaper"><br><b>macOS Dark</b> · the same in dark</td>
</tr>
<tr>
<td><img src="assets/readme/desktop-studio.webp" alt="A notch, cards with a song, tasks, the moon, water and notes, and a clock of dots"><br><b>Studio</b> · your day on cards, a notch, a cat</td>
<td><img src="assets/readme/desktop-board.webp" alt="Photographs, a mood board, habits and a book over red rocks"><br><b>Board</b> · photographs and a mood board</td>
<td><img src="assets/readme/desktop-windows.webp" alt="One bar at the bottom and a large clock"><br><b>Windows 11</b> · one bar, a large clock</td>
</tr>
<tr>
<td><img src="assets/readme/desktop-neon.webp" alt="An island at the bottom, a clock, a calendar and system rings over a neon sunset"><br><b>Neon</b> · everything in one island</td>
<td><img src="assets/readme/desktop-control.webp" alt="A dock at the left, a clock and system rings"><br><b>Control room</b> · a dock at the left, meters</td>
<td><img src="assets/readme/desktop-quiet.webp" alt="A clock over a forest, the bars almost hidden"><br><b>Quiet</b> · bars slide away</td>
</tr>
<tr>
<td><img src="assets/readme/desktop-dusk.webp" alt="An island at the top and cards of dark glass at both sides over dunes at dusk"><br><b>Dusk</b> · an island, cards at both sides</td>
<td><img src="assets/readme/desktop-morning.webp" alt="Cards at both sides over green hills, fields at the top, a dock below"><br><b>Morning</b> · the same cards by day</td>
<td><img src="assets/readme/desktop-terminal.webp" alt="Flat bars, a clock and system rings in green on black"><br><b>Terminal</b> · flat bars, phosphor green</td>
</tr>
</table>

## Features

| Area | What you get |
| --- | --- |
| **Top bar & dock** | Floating pills or flat bars at the top or bottom of every display, auto-hide, game-aware hiding, drag-and-drop widget arrangement, pinned apps with notification badges and jump lists, window previews. |
| **Launcher & Start** | Six Start menus to choose from: pinned apps, two columns, categories, full screen or search only. Apps from the Start menu and the Store, files through an index of Tessera's own that needs no Windows service, with filters and a preview, settings pages, calculations and commands. |
| **File manager** | A replacement for Explorer windows: details and tiles views, the Shell's own copy/move/delete, the shared clipboard of files, rename in place, properties, terminal here. [More below.](#file-manager) |
| **Window management** | Floating by default; optional tiling (`master`, `columns`, `rows`, `grid`, `monocle`) with gaps and animated moves; focus and swap by direction; own workspaces or Windows virtual desktops with an overview. |
| **Switcher** | Alt+Tab replacement with live window thumbnails. |
| **Quick settings** | Wi‑Fi (join, password), VPN, Bluetooth, volume per app and device, microphone, brightness over DDC/CI, HDR, power plan, light/dark mode. |
| **Status** | Clock and calendar, notification centre and banners, media controls with artwork, tray icons, CPU, memory, battery, disk and network meters, keyboard layout, Recycle Bin, updates. |
| **Desktop** | Fourteen ready desktops that set bars, Start menu, widgets and theme in one click; cards with clocks, a calendar, system rings, tasks, habits, notes, what plays, photographs and a mood board; [an island or a notch, with a player, your own buttons and an assistant to talk to, and a cat on the dock](docs/NOTCH-AND-CARDS.md); wallpapers (pictures, slideshows, video). |
| **Customisation** | 35 themes, colour from the Windows accent, WCAG contrast guard, springs for every motion, icon replacements, six interface languages. |
| **Automation** | Global key bindings and a command line (`tessera popup`, `tiling`, `focus`, `move`, `dock`, `files`, `restart`, `quit`). |
| **Updates** | Checks for releases, verifies the checksum, puts the new version in place and offers a restart; every step can be switched off. |
| **Marketplace** | 17 plugins and 35 themes to install from registries, with pictures, checksums and a permission prompt. |

## How it works

```mermaid
flowchart LR
  subgraph files["Text files, applied live"]
    config["config.toml"]
    layouts["Layouts"]
    themes["Themes"]
    languages["Languages"]
  end
  subgraph tessera["Tessera, one process"]
    shell["Shell"]
    gpui["GPUI, drawn on the GPU"]
    sandbox["Wasmtime sandbox"]
  end
  files --> shell
  shell --> gpui --> surfaces["Bars, dock, Start, Files, cards, popups"]
  plugins["Plugins, WebAssembly"] --> sandbox --> shell
  sandbox -. "only what the manifest names" .-> outside["Hosts and files"]
  shell <--> windows["Windows 11"]
  watchdog["Watchdog, a second process"] -. "brings the taskbar back" .-> windows
```

- **Native and light.** Written in Rust on [GPUI](https://www.gpui.rs), the UI framework of Zed. Bars redraw only when what they show changes; lists draw only the rows in sight.
- **Modular.** Every surface is a set of widgets placed by a TOML layout. Rearrange them by dragging, or write the layout by hand.
- **Extensible, safely.** Plugins are WebAssembly components in a [Wasmtime](https://wasmtime.dev) sandbox with explicit, per-host and per-file permissions. Nothing is injected into other processes.

Tessera takes [Seelen UI](https://github.com/eythaann/Seelen-UI) as its functional reference and is implemented independently, with a Material 3 Expressive look.

## Memory

Private memory of the shell with six bars and six cards on three displays:

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="assets/readme/memory-dark.webp">
  <img src="assets/readme/memory-light.webp" alt="At rest 120 to 123 MB, with a popup open 130 MB, with the launcher open and scrolled 132 to 134 MB, at most 160 to 163 MB during the start; the limit Tessera sets itself is 200 MB">
</picture>

Measured on one machine with a release build. [docs/FEATURES.md](docs/FEATURES.md) has the method, the other runs and what was not measured.

## File manager

<img src="assets/files.png" width="72" align="right" alt="">

Tessera has its own file manager, built to take over from Explorer windows entirely.

- **Open it** as the app **Tessera Files** from the Start menu, the search or the dock, with `Win+E` (one switch in **Settings → Files**), the `files` widget or `tessera files [folder]`; it can also take the folders other programs open.
- **Navigate** with back and forward, clickable path steps or a typed path (`Ctrl+L`), a live filter (`Ctrl+F`), and places and drives at the side, each drive with a usage bar.
- **Work with files** as in Explorer: open, cut/copy/paste (interoperates with Explorer's clipboard both ways), Recycle Bin or permanent delete, rename in place (`F2`), new folder (`Ctrl+Shift+N`), properties (`Alt+Enter`), open in terminal, show hidden files (`Ctrl+H`), several windows (`Ctrl+N`).
- **Fast** on large folders: folders are read off the UI thread, only visible rows are drawn, icons are cached per file type and loaded a dozen per frame, and a folder is re-read only when Windows says it changed.
- **Safe**: copy, move and delete go through the Windows Shell, so its progress and conflict dialogs appear and every operation can be undone in Explorer.

Tabs, drag and drop, picture previews and deep search are next. See [docs/FEATURES.md](docs/FEATURES.md) for the full list and what is not done yet.

## Themes

Every theme sets colours, shapes, spacing, type and motion. Install them from **Settings → Themes**, or copy a file from [`themes/`](themes) to `%APPDATA%\tessera\themes\`. Each comes with a matching wallpaper in [`registry/wallpapers/`](registry/wallpapers).

<a href="https://tessera.but.red/#themes"><img src="assets/readme/themes.webp" width="100%" alt="A wall of themes, among them Sandstone, Aurora, Paper, Glacier, Synthwave, Citrus, Ocean, High Contrast, Lilac, Ember and Matcha"></a>

The [website](https://tessera.but.red/) puts any of them on with a click.

<details>
<summary><b>All 35 themes</b></summary>

| Theme | Scheme | Character |
| --- | --- | --- |
| [Adwaita](registry/previews/adwaita.jpg) | dark | GNOME, neutral greys |
| [Arcade](registry/previews/arcade.jpg) | dark | square pixels, red neon and teal |
| [Aurora](registry/previews/aurora.jpg) | dark | night teal and violet |
| [Breeze](registry/previews/breeze.jpg) | dark | KDE Plasma, cool charcoal |
| [Citrus](registry/previews/citrus.jpg) | light | lemon and lime, playful |
| [Compact](registry/previews/compact.jpg) | dark | small, square, calm |
| [Coral](registry/previews/coral.jpg) | light | coral and sea foam |
| [Dusk](registry/previews/dusk.jpg) | dark | dark glass, amber light |
| [Ember](registry/previews/ember.jpg) | dark | charcoal and glowing orange |
| [Expressive](registry/previews/expressive.jpg) | dark | larger, rounder, livelier |
| [Fjord](registry/previews/fjord.jpg) | dark | muted blue-grey |
| [Fluent Dark](registry/previews/fluent.jpg) | dark | Windows 11, light blue |
| [Fluent Light](registry/previews/fluent-light.jpg) | light | Windows 11 by day |
| [Forest](registry/previews/forest.jpg) | dark | moss greens |
| [Glacier](registry/previews/glacier.jpg) | light | ice blues |
| [Graphite](registry/previews/graphite.jpg) | dark | neutral greys |
| [Greybird](registry/previews/greybird.jpg) | dark | Xfce, plain greys |
| [High Contrast](registry/previews/contrast.jpg) | dark | black and signal yellow |
| [Lilac](registry/previews/lilac.jpg) | light | lavender pastels |
| [macOS Dark](registry/previews/macos-dark.jpg) | dark | soft charcoal, bright blue |
| [macOS Light](registry/previews/macos.jpg) | light | neutral greys, calm blue |
| [Matcha](registry/previews/matcha.jpg) | light | green tea on cream |
| [Midnight](registry/previews/midnight.jpg) | dark | deep indigo |
| [Mocha](registry/previews/mocha.jpg) | dark | coffee and caramel |
| [Nebula](registry/previews/nebula.jpg) | dark | magenta and indigo |
| [Ocean](registry/previews/ocean.jpg) | dark | navy and aqua |
| [OLED](registry/previews/oled.jpg) | dark | true black, flat |
| [Paper](registry/previews/paper.jpg) | light | ink on paper, flat |
| [Rosewood](registry/previews/rosewood.jpg) | dark | dusty rose and old gold |
| [Sakura](registry/previews/sakura.jpg) | light | blossom pinks |
| [Sandstone](registry/previews/sandstone.jpg) | light | terracotta and sand |
| [Sunset](registry/previews/sunset.jpg) | dark | orange under purple |
| [Synthwave](registry/previews/synthwave.jpg) | dark | neon pink and cyan |
| [Terminal](registry/previews/terminal.jpg) | dark | phosphor green, monospace |
| [Void](registry/previews/void.jpg) | dark | Void Linux, near black and green |

</details>

Previews are mock-ups rendered from each theme file by [`registry/preview.py`](registry/preview.py), not screenshots.

## Plugins

Plugins add widgets and popups. They run sandboxed and may reach only the hosts and files their manifest names; the marketplace shows those permissions before installing.

<table>
<tr>
<td width="25%" valign="top"><img src="registry/weather/icon.png" width="56" alt=""><br><b>Weather</b><br><sub>The weather now and on the next days at a place named in the configuration, from Open-Meteo.</sub><br><code>weather</code></td>
<td width="25%" valign="top"><img src="registry/air-quality/icon.png" width="56" alt=""><br><b>Air quality</b><br><sub>The European Air Quality Index, particles and ozone at a place named in the configuration, from Open-Meteo.</sub><br><code>air-quality</code></td>
<td width="25%" valign="top"><img src="registry/pomodoro/icon.png" width="56" alt=""><br><b>Pomodoro</b><br><sub>A focus timer of work and breaks for the bar, counting the rounds done today; it keeps time across restarts.</sub><br><code>pomodoro</code></td>
<td width="25%" valign="top"><img src="registry/breaks/icon.png" width="56" alt=""><br><b>Eye breaks</b><br><sub>Reminders to look away from the screen for a moment, every twenty minutes unless set otherwise.</sub><br><code>breaks</code></td>
</tr>
<tr>
<td width="25%" valign="top"><img src="registry/habits/icon.png" width="56" alt=""><br><b>Habits</b><br><sub>Daily habits to check off in a popup, with streaks kept across restarts.</sub><br><code>habits</code></td>
<td width="25%" valign="top"><img src="registry/countdown/icon.png" width="56" alt=""><br><b>Countdown</b><br><sub>The time left until named dates of the configuration, the nearest one in the bar.</sub><br><code>countdown</code></td>
<td width="25%" valign="top"><img src="registry/world-clock/icon.png" width="56" alt=""><br><b>World clock</b><br><sub>The time in other places, at fixed offsets from UTC named in the configuration.</sub><br><code>world-clock</code></td>
<td width="25%" valign="top"><img src="registry/moon/icon.png" width="56" alt=""><br><b>Moon</b><br><sub>The phase of the moon, how much of it is lit and when it is next full or new, worked out offline.</sub><br><code>moon</code></td>
</tr>
<tr>
<td width="25%" valign="top"><img src="registry/crypto/icon.png" width="56" alt=""><br><b>Crypto prices</b><br><sub>Prices of coins and their change over a day, from CoinGecko.</sub><br><code>crypto</code></td>
<td width="25%" valign="top"><img src="registry/exchange/icon.png" width="56" alt=""><br><b>Exchange rates</b><br><sub>Currency exchange rates against a base currency, from ExchangeRate-API, updated daily.</sub><br><code>exchange</code></td>
<td width="25%" valign="top"><img src="registry/github-stats/icon.png" width="56" alt=""><br><b>GitHub stats</b><br><sub>Stars, forks and open issues of GitHub repositories named in the configuration.</sub><br><code>github-stats</code></td>
<td width="25%" valign="top"><img src="registry/hacker-news/icon.png" width="56" alt=""><br><b>Hacker News</b><br><sub>The top stories of Hacker News with their points and comments.</sub><br><code>hacker-news</code></td>
</tr>
<tr>
<td width="25%" valign="top"><img src="registry/ai-limits/icon.png" width="56" alt=""><br><b>AI limits</b><br><sub>What is left of the usage limits of Claude, Codex, OpenRouter and DeepSeek, and when they reset.</sub><br><code>ai-limits</code></td>
<td width="25%" valign="top"><img src="registry/device-battery/icon.png" width="56" alt=""><br><b>Device battery</b><br><sub>An example: the charge of a Bluetooth device in the bar, and every paired device in a popup.</sub><br><code>device-battery</code></td>
<td width="25%" valign="top"><img src="registry/dice/icon.png" width="56" alt=""><br><b>Dice</b><br><sub>Dice, a coin and answers to questions asked in silence, offline.</sub><br><code>dice</code></td>
<td width="25%" valign="top"><img src="registry/counter/icon.png" width="56" alt=""><br><b>Counter</b><br><sub>An example: counts presses of its buttons, in a bar and in a popup of its own.</sub><br><code>counter</code></td>
</tr>
<tr>
<td width="25%" valign="top"><b>System monitor</b><br><sub>An example: the processor and the memory in the bar; the network, the battery, what plays and the open windows in a popup.</sub><br><code>system-monitor</code></td>
</tr>
</table>

Write your own in any language that compiles to a WebAssembly component; [`extensions/kit`](extensions/kit) gives Rust plugins the bindings and a small UI builder. See [docs/EXTENSIONS.md](docs/EXTENSIONS.md).

## Install

1. Run `tessera-setup.exe` from the [latest release](https://github.com/redstone-md/tessera/releases). It installs for your account, without administrator rights, and can start Tessera with Windows. It is not signed, so SmartScreen may ask first. Releases up to 0.6.2 have only the archive.
2. The Windows taskbar hides while Tessera runs and comes back when it exits.
3. Open the gear in the bar for **Settings**: pick a ready desktop under **Appearance**, or a bar arrangement, a Start menu, a theme and a language each on its own.

Prefer no installer? Unpack `tessera-win64.zip` anywhere and run `tessera.exe`.

Tessera looks for a newer release once a day and installs it for the next start; **Settings → General → Updates** changes that. To leave, use **Quit** at the bottom of the settings or run `tessera quit`; uninstall from the Windows settings. Requires Windows 11.

## Configure

The settings window has a control for the options of every widget, for bars, popups, rules and for the tokens of a theme; it writes `%APPDATA%\tessera\config.toml`. Tessera reads that file and applies every change within about two seconds, without a restart; only a running extension keeps the settings it was started with until Tessera starts again.

```toml
theme = "aurora"
windows_key = "launcher"

[[surface]]
edge = "top"
thickness = 44
start  = ["workspaces", "focused"]
center = [{ widget = "clock", popup = "calendar" }]
end    = ["tray", "files", "network", { widget = "volume", popup = "sound" }, "disk", "battery"]

[[key]]
press = "win+e"
files = "~"

[tiling]
enabled = true
layout = "master"
```

The annotated [default configuration](crates/tessera/src/default_config.toml) lists every option; [docs/CONFIGURATION.md](docs/CONFIGURATION.md) explains layouts, popups, cards, themes and languages.

## Build from source

Requires stable Rust with the MSVC toolchain and the Windows SDK.

```sh
cargo run --release
```

Plugins build separately for WebAssembly:

```sh
rustup target add wasm32-unknown-unknown
sh registry/update.sh
```

The website is a separate project in [`site/`](site), and its [README](site/README.md) says how to run it.

The installer is made by [Inno Setup 6](https://jrsoftware.org/isinfo.php) from [`packaging/tessera.iss`](packaging/tessera.iss), whose head says how. Releases are built and published by CI only when a tag such as `v0.3.0` is pushed; the workflow checks formatting, lints, runs the tests and builds every plugin first.

## Documentation

| Document | Contents |
| --- | --- |
| [docs/FEATURES.md](docs/FEATURES.md) | Every surface and widget in detail, with what was tried and what was not |
| [docs/CONFIGURATION.md](docs/CONFIGURATION.md) | Layouts, popups, cards, themes, languages, the file manager |
| [docs/NOTCH-AND-CARDS.md](docs/NOTCH-AND-CARDS.md) | The island, the notch, the assistant, the cat and the cards of a day |
| [docs/MACOS.md](docs/MACOS.md) | The desktop of a Mac: menus, dock, Control Center |
| [docs/EXTENSIONS.md](docs/EXTENSIONS.md) | The plugin model, permissions, registries and the examples |
| [docs/DECLARED-SETTINGS.md](docs/DECLARED-SETTINGS.md) | The settings extensions and themes declare, and how the settings show them |
| [docs/THEMES.md](docs/THEMES.md) | Theme files, layers of themes and their settings |
| [CONTEXT.md](CONTEXT.md) | The vocabulary of the project |

## Contributing

Issues and pull requests are welcome. English is the project language; please read the [contribution guide](CONTRIBUTING.md), the [Code of Conduct](CODE_OF_CONDUCT.md) and the [security policy](SECURITY.md).

The previous Slint-based implementation remains at the [`v0.1.0-alpha.22`](https://github.com/redstone-md/tessera/releases/tag/v0.1.0-alpha.22) tag; it is unmaintained.

## License

Copyright © 2026 Tessera contributors. Licensed under the **GNU General Public License, version 3 only** — see [LICENSE](LICENSE). Third-party components keep their own licenses.
