# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Tessera contributors.
"""The symbols of Phosphor Icons, read from the files of its package."""

import re
from functools import cache
from pathlib import Path

# The side of the square the symbols, and the icons here, are drawn on.
SIZE = 256


class Symbols:
    def __init__(self, package: Path):
        self.package = package

    @cache
    def shapes(self, name, weight):
        """What the picture of a symbol holds, without the picture itself."""
        suffix = "" if weight == "regular" else f"-{weight}"
        text = (self.package / "assets" / weight / f"{name}{suffix}.svg").read_text()
        return re.fullmatch(r"<svg[^>]*>(.*)</svg>", text.strip(), re.S)[1]

    def placed(self, name, weight, size, center, **attributes):
        """The symbol as high as `size` with its middle at `center`."""
        scale = size / SIZE
        x, y = (at - size / 2 for at in center)
        extra = "".join(f' {key.replace("_", "-")}="{value}"' for key, value in attributes.items())
        move = f"translate({x:g} {y:g}) scale({scale:.4g})"
        return f'<g transform="{move}"{extra}>{self.shapes(name, weight)}</g>'
