# The notch, the cat and the cards

All of it is off until it is switched on under **Settings > Desktop**, or in `config.toml` as below.

## The notch

A black pill at the middle of the top edge. It shows what plays, a timer that runs or a use of the microphone, and the time otherwise. A click opens its panel, which is the popup `notch`; a `[[key]]` with the action `popup` and `arg = "notch"` opens it too.

```toml
[notch]
enabled = true
displays = "all"        # "primary" without the key; the values of `displays` of a [[surface]]
tabs = ["music", "sound", "timer", "tasks", "clipboard", "files", "apps", "call"]
equalizer = true        # bars beside the title that move with the loudness of the sound
tint = true             # the panel takes a color from the cover
lyrics = false          # asks lrclib.net for the words of the song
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
