import { useRef } from "react";

import type { Content } from "@/content/content";
import { useInView } from "@/shared/hooks";
import { Section } from "@/shared/Section";
import { LINKS } from "@/shared/site";

import styles from "./memory.module.css";

/** Megabytes, the lowest and the highest of the runs in docs/FEATURES.md. */
const RUNS = [
  [120, 123],
  [130, 130],
  [132, 134],
  [160, 163],
];
const LIMIT = 200;

export function Memory({ text }: { text: Content["memory"] }) {
  const chart = useRef<HTMLDListElement>(null);
  const seen = useInView(chart, "0px 0px -20% 0px");
  return (
    <Section id="memory" title={text.title} lead={text.lead}>
      <dl ref={chart} className={styles.chart} data-seen={seen || undefined}>
        {RUNS.map(([low, high], index) => (
          <div key={text.rows[index]}>
            <dt>{text.rows[index]}</dt>
            <dd>
              <i style={{ width: `${(high / LIMIT) * 100}%` }} />
              <b>
                {low === high ? high : `${low}–${high}`} {text.unit}
              </b>
            </dd>
          </div>
        ))}
      </dl>
      <p className={styles.limit}>{text.limit}</p>
      <p className={styles.note}>
        {text.note} <a href={LINKS.docs("FEATURES")}>{text.link}</a>
      </p>
    </Section>
  );
}
