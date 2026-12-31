import type { Content } from "@/content/content";
import { Mosaic } from "@/features/mosaic/Mosaic";
import { ThemePicker } from "@/features/mosaic/ThemePicker";
import { catalog } from "@/shared/catalog";
import { LINKS } from "@/shared/site";

import styles from "./page.module.css";

export function Hero({ text }: { text: Content["hero"] }) {
  return (
    <section id="top" className={styles.hero}>
      <div className={styles.copy}>
        <h1>{text.title}</h1>
        <p className={styles.lead}>{text.lead}</p>
        <div className={styles.actions}>
          <a href={LINKS.installer} className={styles.primary}>
            {text.download}
          </a>
          <a href={LINKS.repository} className={styles.secondary}>
            {text.source}
          </a>
        </div>
        <p className={styles.note}>{text.note(catalog.version)}</p>
      </div>
      <div className={styles.mosaic}>
        <Mosaic label={text.picture} />
      </div>
      <div className={styles.themes}>
        <ThemePicker text={text} />
      </div>
    </section>
  );
}
