import { useEffect, useRef, useState } from "react";

import type { Content } from "@/content/content";
import { Icon } from "@/features/desktop/icons";
import { catalog } from "@/shared/catalog";
import { useInView, useReducedMotion } from "@/shared/hooks";
import { themeStyle, useTheme } from "@/shared/theme-context";

import styles from "./picker.module.css";

/** What the page tries on by itself until a theme is chosen. */
const TOUR = ["forest", "sandstone", "ocean", "lilac", "synthwave", "matcha", "mocha", "glacier"];
const TOUR_SECONDS = 6;

/** Every theme that comes with Tessera, each drawn in its own colors. */
export function ThemePicker({ text }: { text: Content["hero"] }) {
  const { theme, choose } = useTheme();
  const [touring, setTouring] = useState(true);
  const list = useRef<HTMLDivElement>(null);
  const inView = useInView(list);
  const still = useReducedMotion();
  const tours = touring && !still;

  useEffect(() => {
    if (!tours || !inView) return;
    const next = TOUR[(TOUR.indexOf(theme.id) + 1) % TOUR.length];
    const timer = setTimeout(() => choose(next), TOUR_SECONDS * 1000);
    return () => clearTimeout(timer);
  }, [tours, inView, theme, choose]);

  return (
    <div className={styles.picker}>
      <div className={styles.head}>
        <p>
          <b>{theme.name}</b> {text.themes(catalog.themes.length)}
        </p>
        {!still && (
          <button type="button" onClick={() => setTouring(!touring)} className={styles.tour}>
            <Icon name={tours ? "pause" : "play"} />
            {tours ? text.pause : text.play}
          </button>
        )}
      </div>
      <div ref={list} className={styles.list} role="group" aria-label={text.pick}>
        {catalog.themes.map((one) => (
          <button
            key={one.id}
            type="button"
            aria-pressed={one.id === theme.id}
            aria-label={one.name}
            title={one.name}
            style={themeStyle(one)}
            onClick={() => {
              setTouring(false);
              choose(one.id);
            }}
          >
            <i />
            <i />
            <i />
            <i />
          </button>
        ))}
      </div>
    </div>
  );
}
