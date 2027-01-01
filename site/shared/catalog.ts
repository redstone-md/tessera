import data from "@/data/catalog.json";

export interface Theme {
  id: string;
  name: string;
  light: boolean;
  surface: string;
  raised: string;
  high: string;
  ink: string;
  muted: string;
  line: string;
  accent: string;
  accentInk: string;
  onAccent: string;
  chosen: string;
  onChosen: string;
  radius: number;
}

export interface Plugin {
  id: string;
  name: string;
  description: string;
  version: string;
  icon: boolean;
  permissions: { network?: string[]; files?: string[]; devices?: string[]; system?: string[] };
}

/** A widget of a layout: its name, or a table with the name and options. */
export type WidgetSpec = string | { widget: string; [option: string]: unknown };

export interface SurfaceSpec {
  edge: "top" | "bottom" | "left" | "right";
  thickness: number;
  floating?: boolean;
  length?: number;
  opacity?: number;
  hide?: boolean | string;
  start?: WidgetSpec[];
  center?: WidgetSpec[];
  end?: WidgetSpec[];
}

export interface CardSpec {
  corner: "center" | "top-left" | "top-right" | "bottom-right";
  x?: number;
  y?: number;
  width: number;
  height: number;
  panel?: boolean;
  content: WidgetSpec[];
}

export type SceneId = 
  | "tessera"
  | "macos"
  | "macos-dark"
  | "windows"
  | "neon"
  | "control"
  | "quiet"
  | "studio"
  | "board"
  | "dusk"
  | "morning"
  | "terminal";

export interface Scene {
  id: SceneId;
  layout: string;
  theme: string | null;
  wallpaper: string;
  /** What stands in the middle of the top edge, if anything does. */
  top?: "notch" | "island";
  source: string;
  surfaces: SurfaceSpec[];
  cards: CardSpec[];
}

interface Catalog {
  version: string;
  languages: number;
  builtIn: Theme;
  themes: Theme[];
  plugins: Plugin[];
  scenes: Scene[];
}

export const catalog = data as unknown as Catalog;

export const themeOf = (id: string | null): Theme =>
  catalog.themes.find((theme) => theme.id === id) ?? catalog.builtIn;

export const widgetName = (spec: WidgetSpec) => (typeof spec === "string" ? spec : spec.widget);
