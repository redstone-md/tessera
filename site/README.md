# The website

The page at <https://redstone-md.github.io/tessera/>, in English and Russian. It is built with [Volt](https://github.com/redstone-md/volt.rs) and [three.js](https://threejs.org) and published by [`site.yml`](../.github/workflows/site.yml) on every push to `main` that touches the page or what it shows.

```sh
npm ci
npm run dev        # with reload, at the address it prints
npm run typecheck
npm run build      # to out/
```

Node 22 is enough for all of it.

## Where things are

| Path | Contents |
| --- | --- |
| `app/` | The document, the page, the global styles |
| `content/` | All texts, one file per language; the type of the Russian one is that of the English one |
| `features/` | One folder per part of the page |
| `features/desktop/` | Bars, cards and windows of Tessera drawn from a layout file |
| `features/mosaic/` | The board of tiles in WebGL and the choice of a theme |
| `shared/` | The catalog, the chosen theme, links |
| `scripts/data.mjs` | Reads the themes, plugins, layouts and the version of the repository into `data/catalog.json` and copies their pictures |

Themes, plugins, layouts and the version are never written by hand here: change them in the repository and the page follows. The memory chart is the exception; its numbers in `features/memory/Memory.tsx` come from [docs/FEATURES.md](../docs/FEATURES.md).

## Pictures of the README

`npm run build && npm run pictures` draws `assets/readme/` and `public/og.jpg` from the built page. It needs Playwright with Chromium and ffmpeg. Names after it draw only some: `npm run pictures layers memory`.
