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
color = "#1b2a4a"       # what it is drawn in; black without the key
displays = "all"        # "primary" without the key; the values of `displays` of a [[surface]]
left = ["clock"]        # "clock", "date", "battery", "cpu", "memory", "gpu", "network"
right = ["battery"]
title = true            # the title beside the cover
expand = "hover"        # "never": the card opens by an action alone
announce = true         # shows changes for a moment
buttons = ["timer", "quiet", "Terminal=open wt.exe"]
tiles = ["record", "cat", "look", "screenshot"] # what the tab "actions" holds
tile_columns = 4        # how many of them side by side, 2 to 6
home_columns = 4        # the same of the tab "home"
tabs = ["home", "music", "sound", "timer", "day", "tasks", "clipboard", "files", "apps", "call", "assistant", "actions"]
eyes = true             # two eyes beside the time that look at the pointer; off without the key
eyes_color = "#ffcc44"  # white without the key
bubble = true           # what plays goes into a circle beside the pill while a timer runs
bubble_side = "right"   # or "left"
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

A button of your own is written as its name, `=` and the action with what it is given. An icon of Segoe Fluent Icons and a space may stand before the name: `"\ue756 Terminal=open wt.exe"`. The table `{ icon = "\ue756", title = "Terminal", run = "open wt.exe" }` says the same.

The buttons Tessera knows are `timer` (5 minutes), `quiet`, `night-light`, `microphone`, `screenshot`, `search`, `sound`, `tasks`, `clipboard`, `settings`, `shape`, `assistant`, `record` (the recorder of Windows), `cat` (feeds the cat), `look` (the next [look](THEMES.md#looks)), `color` (the [color picker](CONFIGURATION.md)), `turbo` (everything for speed until the next click, lit while it holds), `open-file` (chooses a file and opens it) and `today` (the [window of the day](#the-window-of-the-day)). The tab `actions` shows those of `tiles`, written in the same way, as tiles with their names.

The action `notch` does by a key what the pointer does: `open`, `expand`, `shape` (from notch to island and back), `island`, `notch`, or the name of a tab:

```toml
[[key]]
press = "ctrl+alt+i"
action = "notch"
arg = "expand"
```

| Tab | What it holds |
| --- | --- |
| `home` | the other tabs as colored tiles, with what plays, what is left of a timer and the date |
| `music` | the cover, the title, a bar to seek on, the buttons, the words of the song |
| `sound` | the volume, the outputs and the volume of each application |
| `timer` | a timer: lengths to choose, a ruler to click on, pause, stop; see [`[timer]`](CONFIGURATION.md#the-timer-the-color-picker-and-the-looks) |
| `day` | the hours of today with the events of the calendars the widget `calendar` of the layout names |
| `tasks` | what is to be done today, with a field for more |
| `clipboard` | the history of the clipboard |
| `files` | the files used last |
| `apps` | the applications of the launcher |
| `call` | which application uses the microphone and for how long, and buttons that mute the microphone and the sound of the computer |
| `assistant` | the conversation with the [assistant](#the-assistant), a field to write in and a button to speak |
| `actions` | the tiles of `tiles` |

`lyrics` is on unless the key says `false`; the words are asked for only once the user opens them, and lrclib.net is told the title and the artist. The `call` tab sees what Windows tells. Who takes part, and hanging up, stay with the application of the call.

## The assistant

It is asked by voice or in writing, answers with a language model and can do things in Tessera: open a program of the Start menu or a web page, set the volume, start a timer, write a task down, and switch what plays, night light, do not disturb, the brightness, the wallpaper and a few more. It has no tool that deletes anything, runs a command line or reads files.

The action `assistant` listens, and the island shows what it hears and then the answer; a click on it then opens the conversation. A question that was spoken is answered aloud. Done again, the action ends what is being said, or gives up the answer. Give it to a gesture, a button or a key:

```toml
[notch.gestures]
hold = "assistant"

[[key]]
press = "ctrl+alt+space"
action = "assistant"     # arg: "listen" (without one too), "stop", "new", "ask what time is it"
```

The tab `assistant` of the panel and the popup `assistant` hold the conversation, also without the island. They ask for the key of the account first; Windows keeps it encrypted in its Credential Manager, as `Tessera/Claude` or `Tessera/OpenAI`, and it never stands in the configuration. The button with the key, before the first question, forgets it.

```toml
[assistant]
provider = "claude"     # "openai", or "ollama" for a model on this computer
model = ""              # claude-opus-5-6 for Claude; the other two need a name
url = ""                # another server with the same protocol, such as http://192.168.1.5:11434/v1
speak = "spoken"        # "always" or "never"
actions = true          # false: it answers and does nothing
```

What leaves the computer:

- Nothing, before a key is given or `ollama` is chosen, and nothing while it is not asked.
- The questions and answers of the conversation go to the provider; `new` begins another one. With them go the results of what the model has done: the time, what plays, the volume, the battery and the timer when it looks around, and the names of the programs of the Start menu when it looks for one that is not there.
- Speech is written down by the recognizer of Windows, which sends the sound to Microsoft; it works once **Online speech recognition** is switched on in the settings of Windows, and for the languages Windows has speech for. Answers are read out by a voice on the computer.
- Plain `http://` is used for servers of the local network only.

The provider bills the account of the key. `claude-opus-5-6` is not available to organizations without the retention of data for 30 days; name another model there.

## The cat

```toml
[cat]
enabled = true
fur = "gray"      # "ginger" without the key; also "black" and "white"
size = 4          # the side of one of its dots in logical pixels, 2 to 6 (3)
still = false     # true keeps it where it is
```

It walks on the dock of the primary display, sits, blinks and sleeps, and a click pleases it. The action `cat feed` gives it a bowl, and switches it on where it is off. Where no dock is shown at the bottom it walks at the lower edge of what the bars leave.

## The window of the day

The popup `today` has the greeting, what plays, the timer and the tasks in one column, the month and the notifications in the other. The button `today` of the island opens it, as do `popup today` in a `[[key]]` and `popup = "today"` of any widget of a bar:

```toml
[[key]]
press = "ctrl+alt+d"
action = "popup"
arg = "today"
```

**Settings > Bars and dock > Popups** puts it into your layout, where its widgets can be changed.

## Cards

**Settings > Desktop > Widgets one by one** lays a widget on the desktop where there is room, or takes it off. In `config.toml` each is a [`[[card]]`](CONFIGURATION.md#cards-and-ready-desktops):

| Widget | What it shows | Options |
| --- | --- | --- |
| `now-playing` | the cover, the title, a bar to seek on, the buttons | `lyrics = true` adds the words of the song |
| `dot-clock` | the time in dots over the date | `format`, `date` (strftime), `height` of the digits, 14 to 240 (64), `on_wallpaper = true` for white over a shadow |
| `moon` | the moon as it is lit now and the days until it is full | `south = true` for the southern half of the earth |
| `nixie-clock` | the time in glowing tubes | `height` of a tube, 40 to 260 (108), `seconds = true`, `twelve = true` for twelve hours, `color` of the glow |
| `vinyl` | what plays as a record that turns beside its sleeve, with its buttons | `size` of the sleeve, 80 to 320; `turn`, the seconds of one turn, 1 to 20 |
| `games` | the covers of the games of Steam played last; a click starts one | `count`, 1 to 12 (4) |
| `folder` | applications, games and files together, with a tab for each kind there is; without options the desktop and the games of Steam | `items`, names of applications and games, paths and addresses, each with a name of your own and `=` before it if you like; `path`, a folder whose files follow, or `desktop`, `documents`, `downloads`, `pictures`, `music`, `videos`; `games = true` adds all games of Steam; `title`; `tabs = false`; `names = false`; `size` of the icons, 24 to 96 (44); `count`, 1 to 96 (24) |
| `play-tonight` | draws one of the games of Steam by lot | `except`, the games it never draws |
| `top-programs` | the programs that take the most | `by`, `"cpu"` or `"memory"`; `count`, 1 to 20 (6); `interval`, the seconds between two readings |
| `day-line` | the hours of today with their events | `calendars`, as those of the widget `calendar`, which it takes them from without the key; `hours` shown, 2 to 24 (10); `hour_height`, 20 to 120 pixels (34) |
| `looks` | a strip of the [looks](THEMES.md#looks) with a button for a random one | |
| `line-of-the-day` | another line every day | `lines`, a list of your own |
| `photos` | pictures as instant photographs; a click lays out the next ones | `folder` (Pictures), `count`, 1 to 6 (3) |
| `mood-board` | pictures as a collage; a click lays out the next ones | `folder` (Pictures), `count`, 1 to 6 (3) |
| `tasks` | the tasks of today | `write = true` adds a field for a new one; `rows`, how many tasks a popup keeps room for, 0 to 20 (0) |
| `habits` | habits and the days of this week they were kept on | |
| `water` | cups of water today | |
| `countdown` | the days until a day you wait for | |
| `notes` | short notes | |
| `book` | the book you read and the page you are on | |
| `timer` | a timer | |
| `call` | who uses the microphone, with buttons to mute | |
| `planner` | the week in columns | |

The games are read from the files Steam keeps on this computer: its libraries, the names and the time each was played last, and the covers it has downloaded. Nothing is asked of the internet.

The pencil on a card opens the editor of all of them (the popup `day-editor`); `tasks` opens the week (the popup `planner`). What is written there is kept in `day.toml` beside `config.toml` and is sent nowhere.

The action `timer` starts a timer of as many minutes as its `arg` says, or does `pause` or `stop`:

```toml
[[key]]
press = "ctrl+alt+t"
action = "timer"
arg = "25"
```
