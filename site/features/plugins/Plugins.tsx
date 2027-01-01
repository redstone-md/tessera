import { useState } from "react";

import type { Content } from "@/content/content";
import { Icon } from "@/features/desktop/icons";
import { catalog, type Plugin } from "@/shared/catalog";
import { Section } from "@/shared/Section";
import { asset, LINKS } from "@/shared/site";

import styles from "./plugins.module.css";

function Picture({ plugin }: { plugin: Plugin }) {
  if (plugin.icon) return <img src={asset(`/plugins/${plugin.id}.png`)} alt="" width={256} height={256} loading="lazy" />;
  return (
    <span className={styles.bare}>
      <Icon name="terminal" />
    </span>
  );
}

function Permissions({ plugin, text }: { plugin: Plugin; text: Content["plugins"] }) {
  const asked = Object.entries(plugin.permissions) as [keyof typeof text.kinds, string[]][];
  return (
    <div className={styles.asks}>
      <b>
        <Icon name="shield" />
        {text.asks}
      </b>
      {asked.length === 0 && <p>{text.nothing}</p>}
      {asked.map(([kind, names]) => (
        <p key={kind}>
          {text.kinds[kind]}
          {names.map((name) => (
            <code key={name}>{name}</code>
          ))}
        </p>
      ))}
    </div>
  );
}

/** The plugins of the registry and what the manifest of each one asks for. */
export function Plugins({ text }: { text: Content["plugins"] }) {
  const { plugins } = catalog;
  const [id, setId] = useState("weather");
  const plugin = plugins.find((one) => one.id === id) ?? plugins[0];
  return (
    <Section id="plugins" title={text.title} lead={text.lead(plugins.length)}>
      <div className={styles.pair}>
        <div className={styles.grid} role="group" aria-label={text.title}>
          {plugins.map((one) => (
            <button key={one.id} type="button" aria-pressed={one.id === id} onClick={() => setId(one.id)}>
              <Picture plugin={one} />
              {one.name}
            </button>
          ))}
        </div>
        <div className={styles.detail} aria-live="polite">
          <Picture plugin={plugin} />
          <h3>{plugin.name}</h3>
          <p>{text.descriptions[plugin.id] ?? plugin.description}</p>
          <Permissions plugin={plugin} text={text} />
        </div>
      </div>
      <a href={LINKS.docs("EXTENSIONS")} className={styles.write}>
        {text.write}
        <Icon name="arrow" />
      </a>
    </Section>
  );
}
