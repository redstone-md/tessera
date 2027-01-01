import { type CSSProperties, useState } from "react";

import type { Content } from "@/content/content";
import { Card } from "@/features/desktop/Cards";
import { Surface } from "@/features/desktop/Surface";
import { catalog, themeOf } from "@/shared/catalog";
import { Section } from "@/shared/Section";
import { asset } from "@/shared/site";
import { themeStyle, useTheme } from "@/shared/theme-context";

import styles from "./desktops.module.css";
import { Toml } from "./Toml";

/** The ready desktops, drawn from their layout files, with the file beside. */
export function Desktops({ text }: { text: Content["desktops"] }) {
  const [chosen, setChosen] = useState(1);
  const { choose } = useTheme();
  const scene = catalog.scenes[chosen];

  return (
    <Section id="desktops" title={text.title} lead={text.lead}>
      <div className={styles.choices} role="group" aria-label={text.pick}>
        {catalog.scenes.map(({ id, theme }, index) => (
          <button
            key={id}
            type="button"
            aria-pressed={index === chosen}
            onClick={() => {
              setChosen(index);
              choose(theme);
            }}
          >
            {text.names[id]}
          </button>
        ))}
      </div>
      <div className={styles.pair}>
        <div className={styles.screen}>
          <div className={styles.inside} style={themeStyle(themeOf(scene.theme))} aria-hidden="true">
            <img key={scene.wallpaper} src={asset(`/wallpapers/${scene.wallpaper}.jpg`)} alt="" loading="lazy" />
            {scene.cards.map((card, index) => (
              <Card key={index} card={card} surfaces={scene.surfaces} />
            ))}
            {scene.surfaces.map((spec, index) => (
              <Surface key={index} spec={spec} />
            ))}
            {scene.top && <i className={styles[scene.top]} />}
          </div>
        </div>
        <figure className={styles.file} style={{ "--lines": 24 } as CSSProperties}>
          <figcaption>{scene.layout}.toml</figcaption>
          <Toml source={scene.source} />
        </figure>
      </div>
      <p className={styles.note} aria-live="polite">
        <b>{text.names[scene.id]}.</b> {text.notes[scene.id]} {text.source}
      </p>
    </Section>
  );
}
