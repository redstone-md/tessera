import type { Content } from "@/content/content";
import { catalog } from "@/shared/catalog";
import { Section } from "@/shared/Section";
import { asset } from "@/shared/site";
import { useTheme } from "@/shared/theme-context";

import styles from "./themes.module.css";

/** Light and dark beside one another, the most unlike ones next to each other. */
const ROWS = [
  ["sakura", "terminal", "sandstone", "aurora", "paper", "nebula"],
  ["mocha", "glacier", "synthwave", "citrus", "ocean", "coral"],
  ["fjord", "contrast", "lilac", "ember", "matcha", "arcade"],
];

const nameOf = (id: string) => catalog.themes.find((theme) => theme.id === id)?.name ?? id;

/** A wall of themes that leans back and slides as the page is scrolled. */
export function Themes({ text }: { text: Content["themes"] }) {
  const { theme, choose } = useTheme();
  return (
    <Section id="themes" title={text.title} lead={text.lead(catalog.themes.length)}>
      <div className={styles.band}>
        <div className={styles.wall}>
          {ROWS.map((row) => (
            <div key={row[0]} className={styles.row}>
              {row.map((id) => (
                <button key={id} type="button" aria-pressed={theme.id === id} onClick={() => choose(id)}>
                  <img src={asset(`/previews/${id}.jpg`)} alt="" width={1280} height={800} loading="lazy" />
                  <span>{nameOf(id)}</span>
                </button>
              ))}
            </div>
          ))}
        </div>
      </div>
    </Section>
  );
}
