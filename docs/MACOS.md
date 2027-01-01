# The desktop of a Mac

**Settings > Desktop > Ready-made desktops > macOS** sets the bars, the popups and the theme at once; **macOS Dark** beside it is the same in dark. Tessera draws everything itself and holds no artwork of Apple: the mark in the corner is that of Tessera.

## What does what

| On a Mac | In Tessera |
| --- | --- |
| The Apple menu | the mark of Tessera: about this PC, settings, the Microsoft Store, the task manager, sleep, restart, lock, sign out |
| The name of the program and its menus | the same, at the start of the menu bar |
| Spotlight, ⌘Space | the magnifier in the menu bar, Win+S where `windows_keys` is on, Alt+Space with the keys of a Mac |
| Control Center | the switches in the menu bar: Wi‑Fi, Bluetooth, hotspot, focus, what plays, brightness, sound, dark mode, calculator, timer, screenshot |
| Notification Center | the clock: the notifications, those of a program in one stack that a click spreads, over the calendar |
| Launchpad | the first tile of the dock |
| The dock | icons grow under the pointer and jump while a program starts; Downloads and the Recycle Bin stand at the end |
| Mission Control | [Task View](CONFIGURATION.md#task-view) |
| Finder | [the file manager of Tessera](CONFIGURATION.md#the-file-manager) |

## The keys

**Settings > Windows and keys > Keys of a Mac**, or `mac_keys = true` at the top of `config.toml`, has Alt do what Command does. Alt is where Command is on a keyboard of Apple.

| Keys | What they do |
| --- | --- |
| Alt with A, B, C, F, I, K, L, N, O, P, R, S, T, U, V, W, X, Z, 0, +, − or , | the same with Ctrl in the window in front |
| Alt+Shift with N, S, T or V; Alt+Shift+Z | the same with Ctrl+Shift; redo |
| Alt+Space | the search |
| Alt+Tab, Alt+` | the next window, the next window of the program |
| Alt+Q, Alt+H, Alt+M | quits or hides the program, minimizes the window |
| Ctrl+Up, Ctrl+Down | Task View, the windows of the program |
| Alt+Shift+3; 4 or 5 | saves a picture of the displays; picks a part of them |
| Ctrl+Alt+Space | the emoji of Windows |
| Win+Alt+Esc | the task manager |

These keys no longer open the menus of a program by their letters, and in a terminal Alt+C with nothing selected interrupts, as Ctrl+C does. A `[[key]]` that presses the same keys comes first. Win+L locks the session.

## The icons

With the controls of macOS an icon that does not fill its square stands on a rounded plate in the dock and the launcher, a light icon on a dark one. The icons of the tray are drawn in grey.

## The hot corners

**Settings > Windows and keys > Hot corners** gives each corner of the displays something to do. [`[[corner]]`](CONFIGURATION.md#snapping-window-rules-and-hot-corners) in `config.toml` takes any action, popup or program.

## The menu bar

The widget `menu-bar`, at the start of a bar. A program with a menu bar of the classic kind, as Notepad++ or a program of the Win32 or WinForms kind has, shows its own menus there. Windows has no way to read the menus of any other program. For those the menus hold what nearly all of them understand by its keys: New window, Open, Save, Print, Undo, Copy, Paste, Find, Zoom. `program-menus = false` shows these for every program.

## The menus

With the controls of macOS a menu is there at once, marks the entry under the pointer with the accent and opens a further list beside it. In every style the arrow keys, Home, End, Enter, Esc and the first letter of an entry work. The menu of a program in the dock has its windows at the top and, as on a Mac, **Options** (Keep in the Dock, its file, ending it), **Show all windows**, **Hide**, which minimizes its windows, and **Quit**, which closes them.

## The Notification Center

The widget `notification-center` stands on the desktop without a panel, in the popup of the same name that the clock opens. `widgets` names what stands under the notifications.

```toml
[[popup]]
name = "notification-center"
width = 356
height = 1000
content = [{ widget = "notification-center", widgets = ["calendar"] }]
```

## Controls

The theme gives the switches, the sliders and the choices their shape. **Settings > Appearance > Controls**, or `controls` at the top of `config.toml`, sets it for any theme: `"material"`, `"macos"` or `"fluent"`.

## The Control Center

The widget `control-center` lays tiles on a grid four cells wide. It stands on the desktop without a panel.

```toml
[[popup]]
name = "quick-settings"
width = 292
height = 600
[[popup.content]]
widget = "control-center"
tiles = [
    { widget = "radio-tile", radio = "wifi", look = "pill", opens = "network", size = [2, 1] },
    { widget = "media-tile", size = [2, 2] },
    { widget = "volume-slider", title = "Sound", size = [4, 1] },
    { widget = "action-tile", look = "round", icon = "\ue8ef", name = "Calculator", action = "open", arg = "calc.exe" },
]
```

| Key of a tile | What it says |
| --- | --- |
| `size` | how many cells it is wide and high, `[1, 1]` without the key |
| `title` | a heading over it |
| `look` | `"row"` (icon and text), `"pill"` (a circle and text) or `"round"` (a circle alone), for the tiles that switch |
| `name` | what its tip says |
| `opens` | the popup a click beside the circle of a `"pill"` opens, or the button after a `volume-slider` |
| `quiet` | with `true`, a `"pill"` says nothing under its title while it is off |

`focus-tile` holds banners back, `dark-tile` switches Windows between light and dark, `media-tile` shows what plays, and `action-tile` does the [action](CONFIGURATION.md#actions) `action` with `arg`, under the glyph `icon`. Every [tile of the quick settings](CONFIGURATION.md#quick-settings) can stand there as well.

On a theme of glass the tiles are clear: they show what the screen showed under them when the popup opened, blurred, and their text is white or black, whichever is read there.

## What Windows does not allow

- The buttons of the windows of other programs stay where the program draws them.
- Glass does not follow what moves behind it: Windows blurs only behind whole windows. A popup or a menu shows what was there when it opened; the bars and the dock show the wallpaper, softened, also over another window.
- AirDrop and Stage Manager have no counterpart. Their places in the Control Center hold the mobile hotspot and the desktop.
