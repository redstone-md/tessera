import type { Content } from "@/content/content";
import page from "@/features/page/page.module.css";
import { Section } from "@/shared/Section";
import { LINKS } from "@/shared/site";

import styles from "./install.module.css";

export function Install({ text }: { text: Content["install"] }) {
  return (
    <Section id="install" title={text.title}>
      <ol className={styles.steps}>
        {text.steps.map(([title, copy]) => (
          <li key={title}>
            <h3>{title}</h3>
            <p>{copy}</p>
          </li>
        ))}
      </ol>
      <div className={styles.actions}>
        <a href={LINKS.installer} className={page.primary}>
          {text.download}
        </a>
        <a href={LINKS.archive}>{text.archive}</a>
      </div>
    </Section>
  );
}
