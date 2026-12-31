import type { Content } from "@/content/content";
import { Section } from "@/shared/Section";

import styles from "./install.module.css";

export function Questions({ text }: { text: Content["questions"] }) {
  return (
    <Section id="questions" title={text.title}>
      <div className={styles.questions}>
        {text.items.map(([question, answer]) => (
          <details key={question}>
            <summary>{question}</summary>
            <p>{answer}</p>
          </details>
        ))}
      </div>
    </Section>
  );
}
