import type { Content } from "@/content/content";
import { Mark } from "@/features/desktop/icons";
import { LINKS } from "@/shared/site";

import styles from "./page.module.css";

export function Footer({ text }: { text: Content["footer"] }) {
  const { links } = text;
  return (
    <footer className={styles.footer}>
      <div className={styles.about}>
        <Mark />
        <p>{text.line}</p>
      </div>
      <nav aria-label={text.docs}>
        <b>{text.docs}</b>
        <a href={LINKS.docs("FEATURES")}>{links.features}</a>
        <a href={LINKS.docs("CONFIGURATION")}>{links.configuration}</a>
        <a href={LINKS.docs("THEMES")}>{links.themes}</a>
        <a href={LINKS.docs("EXTENSIONS")}>{links.extensions}</a>
      </nav>
      <nav aria-label={text.project}>
        <b>{text.project}</b>
        <a href={LINKS.releases}>{links.releases}</a>
        <a href={LINKS.issues}>{links.issues}</a>
        <a href={LINKS.contributing}>{links.contributing}</a>
        <a href={LINKS.license}>{links.license}</a>
      </nav>
      <p className={styles.base}>
        {text.pictures} <a href="https://volt.but.red">{text.made}</a>.
      </p>
    </footer>
  );
}
