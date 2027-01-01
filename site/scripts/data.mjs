// Collects what the page shows from the files Tessera itself is built from,
// so the page cannot name a theme, a plugin or a layout that is not there.
// Writes data/catalog.json and copies the pictures into public/.

import { cpSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { parse } from "smol-toml";

import { inkOn, mix, readable } from "./color.mjs";

const SITE = dirname(dirname(fileURLToPath(import.meta.url)));
const ROOT = dirname(SITE);
const LAYOUTS = join(ROOT, "crates/tessera/src/layouts");
const read = (...path) => readFileSync(join(ROOT, ...path), "utf8");
const toml = (...path) => parse(read(...path));

/** The built-in theme, as `Theme::default` of the program sets it. */
const BUILT_IN = {
  surface_container: "#1e211a",
  surface_container_highest: "#33362e",
  on_surface: "#e2e3d9",
  on_surface_variant: "#c4c8ba",
  outline: "#8e9286",
  primary: "#add28e",
  secondary_container: "#404a36",
};

/** The ready desktops of config/scenes.rs, by the files they are made of. */
const SCENES = [
  { id: "tessera", layout: "tessera", start: "tessera", desk: "day", theme: null, wallpaper: "void" },
  { id: "macos", layout: "macos", start: "grid", desk: "tiles", theme: "macos" },
  { id: "macos-dark", layout: "macos", start: "grid", desk: "tiles", theme: "macos-dark" },
  { id: "windows", layout: "windows", start: "home", desk: "clock", theme: "fluent" },
  { id: "neon", layout: "island", start: "home", desk: "dashboard", theme: "synthwave" },
  { id: "control", layout: "side", start: "categories", desk: "system", theme: "graphite" },
  { id: "quiet", layout: "focus", start: "search", desk: "clock", theme: "forest" },
  { id: "studio", layout: "bento", start: "home", desk: "studio", theme: "rosewood", top: "notch" },
  { id: "board", layout: "bento", start: "home", desk: "board", theme: "sandstone", top: "notch" },
  { id: "dusk", layout: "dusk", start: "grid", desk: "sides", theme: "dusk", top: "island" },
  { id: "morning", layout: "tessera", start: "tessera", desk: "sides", theme: "matcha" },
  { id: "terminal", layout: "void", start: "search", desk: "system", theme: "terminal" },
];

function palette(colors, shape = {}) {
  const surface = colors.surface_container;
  const raised = mix(surface, colors.surface_container_highest, 0.5);
  const grounds = [surface, colors.surface_container_highest];
  return {
    surface,
    raised,
    high: colors.surface_container_highest,
    ink: readable(colors.on_surface, grounds),
    muted: readable(colors.on_surface_variant, grounds),
    line: mix(surface, colors.outline, 0.42),
    accent: colors.primary,
    accentInk: readable(colors.primary, grounds),
    onAccent: inkOn(colors.primary),
    chosen: colors.secondary_container,
    onChosen: readable(colors.on_surface, [colors.secondary_container]),
    radius: Math.min(shape.large ?? 24, 32),
  };
}

function themes() {
  const files = readdirSync(join(ROOT, "themes")).sort();
  // A theme without a wallpaper is a layer over others, with no look of its own.
  const whole = files.filter((file) =>
    existsSync(join(ROOT, "registry/wallpapers", file.replace(".toml", ".jpg"))),
  );
  return whole.map((file) => {
    const theme = toml("themes", file);
    return {
      id: file.replace(".toml", ""),
      name: theme.name,
      light: theme.scheme === "light",
      ...palette({ ...BUILT_IN, ...theme.colors }, theme.shape),
    };
  });
}

function plugins() {
  return toml("registry/registry.toml").extension.map(({ id, name, description, version }) => {
    const { permissions = {} } = toml("registry", id, "extension.toml");
    const icon = existsSync(join(ROOT, "registry", id, "icon.png"));
    return { id, name, description, version, icon, permissions };
  });
}

const withoutComments = (text) =>
  text
    .split("\n")
    .filter((line) => !line.startsWith("#"))
    .join("\n")
    .trim();

function scenes() {
  return SCENES.map((scene) => {
    const source = withoutComments(readFileSync(join(LAYOUTS, `${scene.layout}.toml`), "utf8"));
    const desk = readFileSync(join(LAYOUTS, "desk", `${scene.desk}.toml`), "utf8");
    return {
      ...scene,
      wallpaper: scene.wallpaper ?? scene.theme,
      source,
      surfaces: parse(source).surface,
      cards: parse(desk).card,
    };
  });
}

const catalog = {
  version: toml("Cargo.toml").workspace.package.version,
  languages: readdirSync(join(ROOT, "languages")).length + 2,
  builtIn: { id: "built-in", name: "Tessera", light: false, ...palette(BUILT_IN) },
  themes: themes(),
  plugins: plugins(),
  scenes: scenes(),
};

mkdirSync(join(SITE, "data"), { recursive: true });
writeFileSync(join(SITE, "data/catalog.json"), JSON.stringify(catalog, null, 2));

for (const { id } of catalog.themes) {
  for (const kind of ["previews", "wallpapers"]) {
    cpSync(join(ROOT, "registry", kind, `${id}.jpg`), join(SITE, "public", kind, `${id}.jpg`));
  }
}
for (const { id } of catalog.plugins.filter(({ icon }) => icon)) {
  cpSync(join(ROOT, "registry", id, "icon.png"), join(SITE, "public/plugins", `${id}.png`));
}
for (const file of ["logo.svg", "files.png"]) cpSync(join(ROOT, "assets", file), join(SITE, "public", file));

console.log(`${catalog.themes.length} themes, ${catalog.plugins.length} plugins, ${catalog.scenes.length} desktops`);
