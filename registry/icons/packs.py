#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Tessera contributors.
"""Writes the icon packs of registry/icon-packs/ that are drawn by a rule.

Each look of styles.py is a pack with an icon for everything catalog.py
names. The symbols come from Phosphor Icons (MIT), whose notice goes into
every manifest; the plates, colors and sheets are Tessera's own.

    npm pack @phosphor-icons/core@2.1.1 && tar xf phosphor-icons-core-2.1.1.tgz
    python3 registry/icons/packs.py package

Needs Node with Playwright for the previews; `--no-previews` leaves them.
Run registry/update.sh afterwards: it lists the packs with their checksums.
"""

import argparse
import shutil
import subprocess
import tempfile
from pathlib import Path

from catalog import APPS, FILES, PLACES, YELLOW
from styles import STYLES
from symbols import SIZE, Symbols

PACKS = Path(__file__).resolve().parent.parent / "icon-packs"
VERSION = "1.0.0"

MANIFEST = """# SPDX-License-Identifier: GPL-3.0-only AND MIT
# Copyright (C) 2026 Tessera contributors.
#
# Written by registry/icons/packs.py. The symbols are those of Phosphor
# Icons, under this license:
#
{notice}
id = "{id}"
name = "{name}"
author = "Tessera contributors, Phosphor Icons"
version = "{version}"
description = "{about}"
"""


class Pack:
    def __init__(self, identifier, symbols):
        look, self.name, self.about = STYLES[identifier]
        self.id = identifier
        self.style = look(symbols)
        self.directory = PACKS / identifier
        self.pictures = {}

    def draw(self):
        for key, (symbol, colors, _) in APPS.items():
            self.pictures[f"apps/{key}.svg"] = self.style.app(symbol, colors)
        for key, (symbol, colors, _) in FILES.items():
            self.pictures[f"files/{key}.svg"] = self.style.file(symbol, colors)
        for key, (symbol, colors) in PLACES.items():
            self.pictures[f"files/{key}.svg"] = self.style.place(symbol, colors)
        self.pictures["files/folder.svg"] = self.style.folder(YELLOW)

    def write(self, notice: Path):
        shutil.rmtree(self.directory, ignore_errors=True)
        for path, drawn in self.pictures.items():
            target = self.directory / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(picture(drawn) + "\n")
        (self.directory / "icon-pack.toml").write_text(self.manifest(notice.read_text()))

    def manifest(self, license_text):
        notice = "\n".join(f"# {line}".rstrip() for line in license_text.strip().splitlines())
        head = MANIFEST.format(notice=notice, id=self.id, name=self.name, version=VERSION, about=self.about)
        apps = [self.line(f'"{name}"', f"apps/{key}.svg") for key, (*_, names) in APPS.items() for name in names]
        files = [self.line(key, f"files/{key}.svg") for key in ("folder", *PLACES)]
        files += [self.line(kind, f"files/{key}.svg") for key, (*_, kinds) in FILES.items() for kind in kinds.split()]
        return "\n".join([head, "[apps]", *apps, "", "[files]", *files, ""])

    def line(self, name, path):
        if self.style.monochrome:
            return f'{name} = {{ icon = "{path}", monochrome = true }}'
        return f'{name} = "{path}"'

    def page(self):
        """The preview: the icons of the pack in rows on a quiet ground."""
        shown = list(self.pictures)[:40] + [path for path in self.pictures if path.startswith("files/")][:10]
        cells = "".join(f"<i>{picture(own_names(self.pictures[path], n))}</i>" for n, path in enumerate(shown))
        ink = "filter:invert(1) brightness(.93);" if self.style.monochrome else ""
        return (
            "<style>body{margin:0;width:1280px;height:800px;display:grid;grid-template-columns:repeat(10,88px);gap:44px 28px;"
            "place-content:center;background:#2b3345}"
            f"svg{{width:88px;height:88px;display:block;{ink}}}</style>{cells}"
        )


def picture(drawn):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {SIZE} {SIZE}">{drawn}</svg>'


def own_names(drawn, number):
    """`drawn` with names of its own, as many pictures stand on one page."""
    for name in "gpcm":
        drawn = drawn.replace(f'id="{name}"', f'id="{name}{number}"').replace(f"url(#{name})", f"url(#{name}{number})")
    return drawn


def shoot(packs):
    script = (
        "const{chromium}=require('playwright');(async()=>{const b=await chromium.launch();"
        "const p=await b.newPage({viewport:{width:1280,height:800}});const a=process.argv.slice(1);"
        "for(let i=0;i<a.length;i+=2){await p.goto('file://'+a[i]);await p.screenshot({path:a[i+1]})}await b.close()})()"
    )
    with tempfile.TemporaryDirectory() as scratch:
        arguments = []
        for pack in packs:
            page = Path(scratch) / f"{pack.id}.html"
            page.write_text(pack.page())
            arguments += [str(page), str(PACKS / f"{pack.id}.png")]
        subprocess.run(["node", "-e", script, *arguments], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("package", type=Path, help="the unpacked package @phosphor-icons/core")
    parser.add_argument("--no-previews", action="store_true")
    chosen = parser.parse_args()
    symbols = Symbols(chosen.package)
    packs = [Pack(identifier, symbols) for identifier in STYLES]
    for pack in packs:
        pack.draw()
        pack.write(chosen.package / "LICENSE")
        print("icon pack", pack.id, len(pack.pictures))
    if not chosen.no_previews:
        shoot(packs)


if __name__ == "__main__":
    main()
