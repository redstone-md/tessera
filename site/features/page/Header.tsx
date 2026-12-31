import { useI18n } from "volt-rs/navigation";

import type { Content } from "@/content/content";
import { Mark } from "@/features/desktop/icons";
import { BASE, LINKS } from "@/shared/site";

import styles from "./page.module.css";

/** Laid out as a bar of Tessera: three fields that float at the edge. */
export function Header({ text }: { text: Content["nav"] }) {
  const { locale } = useI18n();
  const other = locale === "ru" ? { code: "en", name: "English", path: "/" } : { code: "ru", name: "Русский", path: "/ru/" };
  return (
    <header className={styles.header}>
      <a href="#content" className={styles.skip}>
        {text.skip}
      </a>
      <a href="#top" className={styles.brand}>
        <Mark />
        Tessera
      </a>
      <nav>
        <a href="#parts">{text.parts}</a>
        <a href="#desktops">{text.desktops}</a>
        <a href="#plugins">{text.plugins}</a>
        <a href="#questions">{text.questions}</a>
      </nav>
      <div>
        <a href={`${BASE}${other.path}`} hrefLang={other.code} lang={other.code}>
          {other.name}
        </a>
        <a href={LINKS.installer} className={styles.get}>
          {text.download}
        </a>
      </div>
    </header>
  );
}
