# SPDX-License-Identifier: GPL-3.0-only
# Copyright (C) 2026 Tessera contributors.
"""The looks of the icon packs: how each draws an icon around a symbol."""

from catalog import INK
from symbols import SIZE, Symbols

# Stands for the near black of the catalog where the ground is dark.
CHALK = ("#dfe5ee", "#98a5b6")


class Style:
    """A look. `weight` is the weight of Phosphor Icons it draws with, and
    `monochrome` whether Tessera paints its icons in the color of text."""

    weight = "fill"
    monochrome = False

    def __init__(self, symbols: Symbols):
        self.symbols = symbols

    def symbol(self, name, size, center=(SIZE / 2, SIZE / 2), **attributes):
        return self.symbols.placed(name, self.weight, size, center, **attributes)

    def app(self, name, colors):
        raise NotImplementedError

    def file(self, name, colors):
        """A sheet of paper with its corner turned and the symbol below."""
        sheet = (
            '<path d="M76 20h74l46 46v152a18 18 0 0 1-18 18H76a18 18 0 0 1-18-18V38a18 18 0 0 1 18-18z" fill="#fbfcfe"/>'
            '<path d="M150 20l46 46h-34a12 12 0 0 1-12-12z" fill="#cfd6e0"/>'
        )
        return sheet + self.symbol(name, 92, (127, 150), fill=colors[1])

    def folder(self, colors):
        return (
            gradient("g", colors)
            + f'<path d="M24 66a18 18 0 0 1 18-18h50a18 18 0 0 1 13 6l15 16h94a18 18 0 0 1 18 18v20H24z" fill="{colors[1]}"/>'
            + '<path d="M24 96a16 16 0 0 1 16-16h176a16 16 0 0 1 16 16v98a18 18 0 0 1-18 18H42a18 18 0 0 1-18-18z" fill="url(#g)"/>'
        )

    def place(self, name, colors):
        return self.app(name, colors)


def gradient(name, colors, across=False):
    x = 1 if across else 0
    return (
        f'<defs><linearGradient id="{name}" x1="0" y1="0" x2="{x}" y2="1"><stop stop-color="{colors[0]}"/>'
        f'<stop offset="1" stop-color="{colors[1]}"/></linearGradient></defs>'
    )


def lit(colors):
    """`colors` as they are seen on a dark ground."""
    return CHALK if colors == INK else colors


def plate(radius, inset=16, **attributes):
    side = SIZE - inset * 2
    extra = "".join(f' {key.replace("_", "-")}="{value}"' for key, value in attributes.items())
    return f'<rect x="{inset}" y="{inset}" width="{side}" height="{side}" rx="{radius}"{extra}/>'


class Tiles(Style):
    """White symbols on rounded squares lit from above."""

    def app(self, name, colors):
        return (
            gradient("g", colors)
            + plate(52, fill="url(#g)")
            + '<rect x="17.5" y="17.5" width="221" height="221" rx="50.5" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="3"/>'
            + self.symbol(name, 136, fill="#fff")
        )


class Rounds(Style):
    """Deep symbols on pale circles."""

    def app(self, name, colors):
        disc = '<circle cx="128" cy="128" r="114" fill="#f6f8fb"/>'
        tint = f'<circle cx="128" cy="128" r="114" fill="{colors[0]}" fill-opacity=".42"/>'
        return disc + tint + self.symbol(name, 128, fill=colors[1])


class Shade(Style):
    """Flat squares on which the symbol throws a long shadow."""

    def app(self, name, colors):
        shadow = "".join(
            self.symbol(name, 132, (128 + step, 128 + step), fill="#000") for step in range(4, 100, 8)
        )
        return (
            f'<defs><clipPath id="c">{plate(30)}</clipPath></defs>'
            + plate(30, fill=colors[1])
            + f'<g clip-path="url(#c)"><g opacity=".14">{shadow}</g></g>'
            + '<path d="M16 46a30 30 0 0 1 30-30h164a30 30 0 0 1 30 30v3a30 30 0 0 0-30-30H46a30 30 0 0 0-30 30z" fill="#fff" fill-opacity=".3"/>'
            + self.symbol(name, 132, fill="#fff")
        )


class Smoke(Style):
    """Colored symbols on plates of dark glass."""

    def app(self, name, colors):
        return (
            gradient("g", lit(colors))
            + '<defs><linearGradient id="p" x1="0" y1="0" x2="0" y2="1"><stop stop-color="#3a414d"/><stop offset="1" stop-color="#171b22"/></linearGradient></defs>'
            + plate(56, fill="url(#p)", fill_opacity=".94")
            + '<rect x="17.5" y="17.5" width="221" height="221" rx="54.5" fill="none" stroke="#fff" stroke-opacity=".16" stroke-width="3"/>'
            + self.symbol(name, 140, fill="url(#g)")
        )

    def file(self, name, colors):
        return (
            '<path d="M76 20h74l46 46v152a18 18 0 0 1-18 18H76a18 18 0 0 1-18-18V38a18 18 0 0 1 18-18z" fill="#2a303a" stroke="#66717f" stroke-width="4"/>'
            '<path d="M150 20l46 46h-34a12 12 0 0 1-12-12z" fill="#66717f"/>'
            + self.symbol(name, 92, (127, 150), fill=lit(colors)[0])
        )


class Duo(Style):
    """Symbols in two strengths of one color, without a plate."""

    weight = "duotone"

    def app(self, name, colors):
        return self.symbol(name, 236, fill=lit(colors)[0])

    def file(self, name, colors):
        return self.symbol("file", 236, fill=lit(colors)[0]) + self.symbols.placed(
            name, "fill", 80, (128, 158), fill=lit(colors)[0]
        )

    def folder(self, colors):
        return self.symbol("folder", 236, fill=lit(colors)[0])


class Neon(Style):
    """Tubes of light: thin lines with a glow around them."""

    weight = "regular"

    def glowing(self, name, color, size=212, center=(128, 128)):
        halo = "".join(
            self.symbol(
                name, size, center, fill=color, stroke=color, stroke_width=width, stroke_linejoin="round", opacity=".16"
            )
            for width in (30, 18, 9)
        )
        return halo + self.symbol(name, size, center, fill=color) + self.symbols.placed(
            name, "thin", size, center, fill="#fff", opacity=".7"
        )

    def app(self, name, colors):
        return self.glowing(name, lit(colors)[0])

    def file(self, name, colors):
        return self.glowing("file", lit(colors)[0]) + self.symbols.placed(name, "fill", 76, (128, 156), fill=lit(colors)[0])

    def folder(self, colors):
        return self.glowing("folder", lit(colors)[0])


class Stamp(Style):
    """One color, the theme's: plates the symbols are cut out of."""

    monochrome = True

    def app(self, name, colors):
        return self.cut(plate(52, fill="#fff"), plate(52, fill="#000"), name, 140, (128, 128))

    def file(self, name, colors):
        sheet = '<path d="M76 20h66l54 54v144a18 18 0 0 1-18 18H76a18 18 0 0 1-18-18V38a18 18 0 0 1 18-18z" fill="{}"/>'
        return self.cut(sheet.format("#fff"), sheet.format("#000"), name, 96, (127, 150))

    def cut(self, kept, drawn, name, size, center):
        hole = self.symbol(name, size, center, fill="#000")
        area = f'x="0" y="0" width="{SIZE}" height="{SIZE}" maskUnits="userSpaceOnUse"'
        return f'<defs><mask id="m" {area}>{kept}{hole}</mask></defs><g mask="url(#m)">{drawn}</g>'

    def folder(self, colors):
        return self.symbol("folder", 236, fill="#000")


STYLES = {
    "tiles": (Tiles, "Tiles", "White symbols on rounded squares lit from above; at home in a dock."),
    "rounds": (Rounds, "Rounds", "Deep symbols on pale circles, soft and light."),
    "shade": (Shade, "Shade", "Flat squares with long shadows, for a panel of bright programs."),
    "smoke": (Smoke, "Smoke", "Colored symbols on plates of dark glass."),
    "duo": (Duo, "Duo", "Symbols in two strengths of one color, without plates."),
    "neon": (Neon, "Neon", "Tubes of light with a glow, for dark bars."),
    "stamp": (Stamp, "Stamp", "Solid plates with the symbols cut out, in the color of the theme."),
}
