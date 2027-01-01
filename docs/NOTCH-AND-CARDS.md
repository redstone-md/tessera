# The island, the cat and the cards

All of it is off until it is switched on under **Settings > Island** or **Settings > Desktop**, or in `config.toml` as below.

## The island

A black pill at the middle of the top edge that hangs from it as a notch or floats under it as an island. At rest it shows the readings it is given, what plays, a timer that runs and a use of the microphone, and the time when there is nothing else.

- Under the pointer it grows into a card with a player: the cover, the title, a line to go along, previous, play, next, shuffle and the outputs, over a row of buttons. While nothing plays the card shows the time and the date.
- For a moment it shows another song, the end of a timer, the charger, and the volume, brightness, microphone, lock keys and input language where their [flyouts](CONFIGURATION.md) are switched on; those flyouts do not open then.
- A click opens its panel, which is the popup `notch`.
- It goes below an application that fills its display.

```toml
[notch]
enabled = true
shape = "island"        # "notch" without the key
gap = 8                 # how far the island is from the edge, 0 to 60
displays = "all"        # "primary" without the key; the values of `displays` of a [[surface]]
left = ["clock"]        # "clock", "date", "battery", "cpu", "memory", "gpu", "network"
right = ["battery"]
title = true            # the title beside the cover
expand = "hover"        # "never": the card opens by an action alone
announce = true         # shows changes for a moment
buttons = ["timer", "quiet", { icon = "\ue756", title = "Terminal", run = "open wt.exe" }]
tabs = ["music", "sound", "timer", "tasks", "clipboard", "files", "apps", "call"]
equalizer = true        # bars beside the title that move with the loudness of the sound
tint = true             # the panel takes a color from the cover
lyrics = false          # asks lrclib.net for the words of the song

[notch.gestures]
click = "notch open"
double-click = "screenshot"
middle-click = "media toggle"
right-click = "popup settings"
hold = "notch expand"
wheel-up = "volume up"
wheel-down = "volume down"
swipe-left = "media next"
swipe-right = "media previous"
```

A gesture and the `run` of a button name an [action](CONFIGURATION.md) and what it is given, as a `[[key]]` does in `action` and `arg`; an empty text does nothing. The gestures above are those without the table, except `double-click`, which does nothing. With a `double-click` a single one is done a quarter of a second later. A swipe is two fingers moved sideways on a touchpad.

The buttons Tessera knows are `timer` (5 minutes), `quiet`, `night-light`, `microphone`, `screenshot`, `search`, `sound`, `tasks`, `clipboard`, `settings` and `shape`.

The action `notch` does by a key what the pointer does: `open`, `expand`, `shape` (from notch to island and back), `island`, `notch`, or the name of a tab:

```toml
[[key]]
press = "ctrl+alt+i"
action = "notch"
arg = "expand"
```

| Tab | What it holds |
| --- | --- |
| `music` | the cover, the title, a bar to seek on, the buttons, the words of the song |
| `sound` | the volume, the outputs and the volume of each application |
| `timer` | a timer: lengths to choose, pause, stop |
| `tasks` | what is to be done today, with a field for more |
| `clipboard` | the history of the clipboard |
| `files` | the files used last |
| `apps` | the applications of the launcher |
| `call` | which application uses the microphone and for how long, and buttons that mute the microphone and the sound of the computer |

`lyrics` is on unless the key says `false`; the words are asked for only once the user opens them, and lrclib.net is told the title and the artist. The `call` tab sees what Windows tells. Who takes part, and hanging up, stay with the application of the call.

## The cat

```toml
[cat]
enabled = true
fur = "gray"      # "ginger" without the key; also "black" and "white"
size = 4          # the side of one of its dots in logical pixels, 2 to 6 (3)
still = false     # true keeps it where it is
```

It walks on the dock of the primary display, sits, blinks and sleeps, and a click pleases it. Where no dock is shown at the bottom it walks at the lower edge of what the bars leave.

## Cards

**Settings > Desktop > Widgets one by one** lays a widget on the desktop where there is room, or takes it off. In `config.toml` each is a [`[[card]]`](CONFIGURATION.md#cards-and-ready-desktops):

| Widget | What it shows | Options |
| --- | --- | --- |
| `now-playing` | the cover, the title, a bar to seek on, the buttons | `lyrics = true` adds the words of the song |
| `dot-clock` | the time in dots over the date | `format`, `date` (strftime), `height` of the digits, 14 to 240 (64), `on_wallpaper = true` for white over a shadow |
| `moon` | the moon as it is lit now and the days until it is full | `south = true` for the southern half of the earth |
| `line-of-the-day` | another line every day | `lines`, a list of your own |
| `photos` | pictures as instant photographs; a click lays out the next ones | `folder` (Pictures), `count`, 1 to 6 (3) |
| `mood-board` | pictures as a collage; a click lays out the next ones | `folder` (Pictures), `count`, 1 to 6 (3) |
| `tasks` | the tasks of today | `write = true` adds a field for a new one |
| `habits` | habits and the days of this week they were kept on | |
| `water` | cups of water today | |
| `countdown` | the days until a day you wait for | |
| `notes` | short notes | |
| `book` | the book you read and the page you are on | |
| `timer` | a timer | |
| `call` | who uses the microphone, with buttons to mute | |
| `planner` | the week in columns | |

The pencil on a card opens the editor of all of them (the popup `day-editor`); `tasks` opens the week (the popup `planner`). What is written there is kept in `day.toml` beside `config.toml` and is sent nowhere.

The action `timer` starts a timer of as many minutes as its `arg` says, or does `pause` or `stop`:

```toml
[[key]]
press = "ctrl+alt+t"
action = "timer"
arg = "25"
```
