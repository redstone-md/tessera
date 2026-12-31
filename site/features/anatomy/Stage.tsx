import type { CSSProperties, ReactNode } from "react";

import type { Content } from "@/content/content";
import { Card } from "@/features/desktop/Cards";
import { Surface } from "@/features/desktop/Surface";
import { FilesWindow, StartMenu, WeatherPopup } from "@/features/desktop/Windows";
import { catalog } from "@/shared/catalog";
import { asset } from "@/shared/site";
import { useTheme } from "@/shared/theme-context";

import styles from "./anatomy.module.css";

export type Layer = keyof Content["parts"]["layers"];

const [{ surfaces }] = catalog.scenes;
const CARDS = catalog.scenes[3].cards;

/** From the wallpaper up, with what each layer holds. */
const LAYERS: [Layer, ReactNode][] = [
  ["wallpaper", null],
  ["cards", CARDS.slice(0, 3).map((card, index) => <Card key={index} card={card} surfaces={surfaces} />)],
  ["files", <FilesWindow key="files" />],
  ["bars", surfaces.map((spec) => <Surface key={spec.edge} spec={spec} />)],
  ["start", <StartMenu key="start" />],
  ["plugins", <WeatherPopup key="weather" />],
];

/** Where the camera looks: a shift in shares of the stage, and a scale. */
const VIEWS: Record<Layer | "whole", { x: number; y: number; scale: number }> = {
  whole: { x: 0, y: 0, scale: 1.22 },
  wallpaper: { x: 0, y: 0, scale: 1 },
  cards: { x: 4, y: -10, scale: 1.12 },
  files: { x: 13, y: 0, scale: 1.2 },
  bars: { x: 6, y: 8, scale: 1.1 },
  start: { x: 7, y: 14, scale: 1.2 },
  plugins: { x: 3, y: 22, scale: 1.08 },
};

/** The desktop in space: flat before the story, its layers apart during it. */
export function Stage({ active, names }: { active: Layer | null; names: Content["parts"]["layers"] }) {
  const { theme } = useTheme();
  const view = VIEWS[active ?? "whole"];
  const wallpaper = theme.id === "built-in" ? "void" : theme.id;
  const camera = { "--x": `${view.x}%`, "--y": `${view.y}%`, "--scale": view.scale } as CSSProperties;
  return (
    <div className={styles.stage} data-apart={active !== null || undefined} aria-hidden="true">
      <div className={styles.camera} style={camera}>
        <div className={styles.desk}>
          {LAYERS.map(([layer, content], index) => (
            <div
              key={layer}
              className={styles.layer}
              data-layer={layer}
              data-dim={(active !== null && active !== layer) || undefined}
              style={{ "--level": index } as CSSProperties}
            >
              {layer === "wallpaper" && (
                <img src={asset(`/wallpapers/${wallpaper}.jpg`)} alt="" width={1536} height={1024} loading="lazy" />
              )}
              {content}
              <span className={styles.tag}>{names[layer]}</span>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
