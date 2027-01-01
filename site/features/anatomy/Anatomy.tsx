import { useEffect, useRef, useState } from "react";

import type { Content } from "@/content/content";

import styles from "./anatomy.module.css";
import { type Layer, Stage } from "./Stage";

/** The desktop taken apart: each chapter lifts out the layer it is about. */
export function Anatomy({ text }: { text: Content["parts"] }) {
  const [active, setActive] = useState<Layer | null>(null);
  const chapters = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const steps = chapters.current?.querySelectorAll<HTMLElement>("[data-step]");
    if (!steps) return;
    // A chapter is read while it crosses the middle of the window.
    const observer = new IntersectionObserver(
      (entries) => {
        const entry = entries.find(({ isIntersecting }) => isIntersecting);
        if (entry) setActive(((entry.target as HTMLElement).dataset.step || null) as Layer | null);
      },
      { rootMargin: "-50% 0px -50% 0px" },
    );
    steps.forEach((step) => observer.observe(step));
    return () => observer.disconnect();
  }, []);

  return (
    <section id="parts" className={styles.anatomy}>
      <div className={styles.sheet}>
        <Stage active={active} names={text.layers} />
      </div>
      <div ref={chapters} className={styles.chapters}>
        <div className={styles.chapter} data-step="">
          <h2>{text.title}</h2>
          <p>{text.lead}</p>
        </div>
        {text.chapters.map(({ layer, title, text: copy, facts }) => (
          <article key={layer} className={styles.chapter} data-step={layer} data-on={active === layer || undefined}>
            <h3>{title}</h3>
            <p>{copy}</p>
            <dl>
              {facts.map(([name, value]) => (
                <div key={name}>
                  <dt>{name}</dt>
                  <dd>{value}</dd>
                </div>
              ))}
            </dl>
          </article>
        ))}
      </div>
    </section>
  );
}
