# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Tessera contributors.
"""What the icon packs of packs.py have an icon for.

An application is a symbol of Phosphor Icons, the two colors its icon is
made of and the names Tessera may know it by: the file names of its
program, the identifier of its package or the name of its shortcut. The
symbols say what a program does; no mark of a maker is drawn.
"""

BLUE = ("#5ab0ff", "#1f6fe5")
SKY = ("#7fd6f7", "#1e9bd7")
CYAN = ("#5fe0dc", "#0f9aa8")
GREEN = ("#7fe08a", "#1fa04b")
LIME = ("#c3e86a", "#6aa51e")
YELLOW = ("#ffdc6b", "#f0a31c")
ORANGE = ("#ffb25c", "#f0701f")
RED = ("#ff8a80", "#e0362f")
PINK = ("#ff9ecb", "#e0458f")
PURPLE = ("#c3a0ff", "#7b4be0")
INDIGO = ("#99a6ff", "#4a55d6")
SLATE = ("#a9b6c6", "#566577")
INK = ("#5b6472", "#232a35")

APPS = {
    "browser": ("globe", BLUE, ["msedge.exe", "chrome.exe", "chromium.exe", "brave.exe", "opera.exe", "vivaldi.exe"]),
    "fox-browser": ("compass", ORANGE, ["firefox.exe", "librewolf.exe", "zen.exe", "waterfox.exe"]),
    "files": ("folder", YELLOW, ["explorer.exe", "Tessera Files", "totalcmd64.exe", "doublecmd.exe", "files.exe"]),
    "terminal": ("terminal-window", INK, ["cmd.exe", "powershell.exe", "pwsh.exe", "windowsterminal.exe", "wezterm-gui.exe", "alacritty.exe", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"]),
    "code": ("code", INDIGO, ["code.exe", "vscodium.exe", "cursor.exe", "zed.exe", "sublime_text.exe", "Visual Studio Code"]),
    "studio": ("brackets-curly", PURPLE, ["devenv.exe", "idea64.exe", "pycharm64.exe", "webstorm64.exe", "rider64.exe", "clion64.exe", "rustrover64.exe", "studio64.exe"]),
    "notes": ("note-pencil", YELLOW, ["notepad.exe", "notepad++.exe", "obsidian.exe", "notion.exe", "onenote.exe", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.MicrosoftStickyNotes_8wekyb3d8bbwe!App"]),
    "calculator": ("calculator", SLATE, ["calc.exe", "calculatorapp.exe", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"]),
    "settings": ("gear-six", SLATE, ["systemsettings.exe", "control.exe", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"]),
    "mail": ("envelope-simple", SKY, ["outlook.exe", "olk.exe", "thunderbird.exe", "Microsoft.OutlookForWindows_8wekyb3d8bbwe!Microsoft.OutlookforWindows"]),
    "chat": ("chat-circle-dots", INDIGO, ["discord.exe", "slack.exe", "ms-teams.exe", "element.exe", "MSTeams_8wekyb3d8bbwe!MSTeams"]),
    "messenger": ("paper-plane-tilt", SKY, ["telegram.exe", "ayugram.exe", "signal.exe", "viber.exe"]),
    "phone-chat": ("phone", GREEN, ["whatsapp.exe", "5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App"]),
    "meeting": ("video-camera", BLUE, ["zoom.exe", "webex.exe", "skype.exe"]),
    "music": ("music-notes", PINK, ["spotify.exe", "foobar2000.exe", "aimp.exe", "itunes.exe", "musicbee.exe", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"]),
    "player": ("play-circle", ORANGE, ["vlc.exe", "mpv.exe", "mpc-hc64.exe", "mpc-be64.exe", "potplayermini64.exe", "Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic"]),
    "photos": ("image", CYAN, ["photos.exe", "irfanview.exe", "i_view64.exe", "imageglass.exe", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App"]),
    "camera": ("camera", SLATE, ["windowscamera.exe", "Microsoft.WindowsCamera_8wekyb3d8bbwe!App"]),
    "paint": ("paint-brush", PINK, ["mspaint.exe", "krita.exe", "paintdotnet.exe", "Microsoft.Paint_8wekyb3d8bbwe!App"]),
    "image-editor": ("palette", INDIGO, ["photoshop.exe", "gimp.exe", "gimp-3.exe", "affinity.exe", "photo.exe"]),
    "drawing": ("pen-nib", ORANGE, ["illustrator.exe", "inkscape.exe", "figma.exe", "designer.exe"]),
    "modeling": ("cube", ORANGE, ["blender.exe", "blender-launcher.exe", "3dsmax.exe", "maya.exe", "cinema 4d.exe"]),
    "film": ("film-strip", PURPLE, ["resolve.exe", "adobe premiere pro.exe", "capcut.exe", "afterfx.exe", "kdenlive.exe"]),
    "broadcast": ("broadcast", INK, ["obs64.exe", "streamlabs obs.exe"]),
    "audio-editor": ("waveform", CYAN, ["audacity.exe", "reaper.exe", "fl64.exe", "ableton live 12 suite.exe"]),
    "recorder": ("microphone", RED, ["soundrecorder.exe", "Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe!App"]),
    "calendar": ("calendar-blank", RED, ["hxcalendarappimm.exe"]),
    "clock": ("clock", INK, ["time.exe", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"]),
    "weather": ("cloud-sun", SKY, ["Microsoft.BingWeather_8wekyb3d8bbwe!App"]),
    "maps": ("map-trifold", GREEN, ["maps.exe", "Microsoft.WindowsMaps_8wekyb3d8bbwe!App"]),
    "writer": ("file-text", BLUE, ["winword.exe", "swriter.exe", "wordpad.exe"]),
    "sheets": ("table", GREEN, ["excel.exe", "scalc.exe"]),
    "slides": ("presentation-chart", ORANGE, ["powerpnt.exe", "simpress.exe"]),
    "database": ("database", CYAN, ["dbeaver.exe", "datagrip64.exe", "pgadmin4.exe", "ssms.exe", "heidisql.exe"]),
    "reader": ("book-open", RED, ["acrobat.exe", "acrord32.exe", "sumatrapdf.exe", "foxitpdfreader.exe", "calibre.exe"]),
    "games": ("game-controller", INK, ["steam.exe", "epicgameslauncher.exe", "galaxyclient.exe", "xboxpcapp.exe", "battle.net.exe", "Microsoft.GamingApp_8wekyb3d8bbwe!Microsoft.Xbox.App"]),
    "blocks": ("cube-focus", LIME, ["minecraftlauncher.exe", "prismlauncher.exe", "minecraft.exe"]),
    "store": ("storefront", BLUE, ["winstore.app.exe", "Microsoft.WindowsStore_8wekyb3d8bbwe!App"]),
    "downloads": ("download-simple", GREEN, ["qbittorrent.exe", "transmission-qt.exe", "utorrent.exe", "fdm.exe"]),
    "archive": ("archive", YELLOW, ["7zfm.exe", "winrar.exe", "nanazipg.exe", "peazip.exe"]),
    "cloud": ("cloud", SKY, ["onedrive.exe", "dropbox.exe", "googledrivefs.exe", "nextcloud.exe"]),
    "security": ("shield-check", BLUE, ["securityhealthsystray.exe", "Microsoft.SecHealthUI_8wekyb3d8bbwe!SecHealthUI"]),
    "passwords": ("key", INDIGO, ["1password.exe", "bitwarden.exe", "keepassxc.exe", "keepass.exe"]),
    "monitor": ("gauge", GREEN, ["taskmgr.exe", "procexp64.exe", "hwinfo64.exe", "msiafterburner.exe"]),
    "registry": ("list-checks", CYAN, ["regedit.exe", "services.exe", "mmc.exe"]),
    "git": ("git-branch", ORANGE, ["githubdesktop.exe", "gitkraken.exe", "fork.exe", "sourcetree.exe"]),
    "containers": ("package", BLUE, ["docker desktop.exe", "podman desktop.exe"]),
    "machines": ("desktop", SLATE, ["virtualbox.exe", "vmware.exe", "vmconnect.exe", "mstsc.exe"]),
    "snip": ("scissors", PURPLE, ["snippingtool.exe", "sharex.exe", "flameshot.exe", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App"]),
    "translate": ("translate", BLUE, ["deepl.exe"]),
    "assistant": ("sparkle", ORANGE, ["claude.exe", "chatgpt.exe", "copilot.exe"]),
    "tasks": ("check-circle", BLUE, ["todo.exe", "todoist.exe", "ticktick.exe", "Microsoft.Todos_8wekyb3d8bbwe!App"]),
}

# Kinds of files: the symbol on the sheet, its color and the extensions.
FILES = {
    "text": ("text-align-left", SLATE, "txt log ini cfg conf"),
    "markdown": ("text-aa", INK, "md rst"),
    "code": ("code", INDIGO, "rs py js ts tsx jsx c cpp h cs go java kt php rb lua sh ps1 bat html css json toml yaml yml xml sql"),
    "document": ("text-columns", BLUE, "doc docx odt rtf"),
    "sheet": ("table", GREEN, "xls xlsx ods csv"),
    "slides": ("presentation-chart", ORANGE, "ppt pptx odp"),
    "pdf": ("book-open", RED, "pdf epub djvu"),
    "picture": ("image", CYAN, "png jpg jpeg gif webp svg bmp ico avif heic tiff psd"),
    "music": ("music-notes", PINK, "mp3 flac wav ogg m4a opus aac"),
    "video": ("film-strip", PURPLE, "mp4 mkv avi mov webm wmv"),
    "archive": ("archive", YELLOW, "zip 7z rar tar gz xz zst"),
    "disk": ("disc", SLATE, "iso img vhdx"),
    "font": ("text-t", INK, "ttf otf woff woff2"),
    "setup": ("package", SKY, "msi msix appx"),
}

# The places of the file manager, drawn as the applications are.
PLACES = {
    "drive": ("hard-drive", SLATE),
    "recycle-bin-empty": ("trash-simple", SLATE),
    "recycle-bin-full": ("trash", GREEN),
}
