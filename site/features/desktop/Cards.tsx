import type { CSSProperties } from "react";

import { type CardSpec, type SurfaceSpec, widgetName } from "@/shared/catalog";

import styles from "./desktop.module.css";
import { DAY_CARDS } from "./DayCards";
import { box, SCREEN, u } from "./units";

const MARGIN = 24;
const METERS = [
  { name: "CPU", share: 34 },
  { name: "RAM", share: 58 },
  { name: "GPU", share: 21 },
  { name: "Disk", share: 73 },
];

function Rings({ count }: { count: number }) {
  return (
    <div className={styles.rings}>
      {METERS.slice(0, count).map(({ name, share }) => (
        <span key={name}>
          <svg viewBox="0 0 40 40" aria-hidden="true">
            <circle cx="20" cy="20" r="16" className={styles.track} />
            <circle cx="20" cy="20" r="16" pathLength="100" strokeDasharray={`${share} 100`} />
          </svg>
          <b>{share}%</b>
          <small>{name}</small>
        </span>
      ))}
    </div>
  );
}

function AnalogClock() {
  return (
    <svg viewBox="0 0 100 100" className={styles.analog} aria-hidden="true">
      <circle cx="50" cy="50" r="46" />
      {Array.from({ length: 12 }, (_, hour) => (
        <path key={hour} d="M50 9v5" transform={`rotate(${hour * 30} 50 50)`} />
      ))}
      <path d="M50 50V26" transform="rotate(76 50 50)" className={styles.hour} />
      <path d="M50 50V15" transform="rotate(192 50 50)" className={styles.minute} />
    </svg>
  );
}

/** November 2026 starts on a Sunday. */
export function Calendar() {
  return (
    <div className={styles.calendar}>
      <b>November 2026</b>
      <ol>
        {Array.from({ length: 30 }, (_, day) => (
          <li key={day} style={day ? undefined : { gridColumn: 7 }} data-today={day === 25 || undefined}>
            {day + 1}
          </li>
        ))}
      </ol>
    </div>
  );
}

export function Greeting() {
  return (
    <div className={styles.greeting}>
      <b>Good afternoon</b>
      <span>Thursday, 26 November</span>
    </div>
  );
}

function LargeClock({ options }: { options: Record<string, unknown> }) {
  const day = options.time === "%-d";
  return (
    <div className={styles.large} style={{ "--digits": u(Number(options.size ?? 72)) } as CSSProperties}>
      <b>{day ? "26" : "14:32"}</b>
      <span>{day ? "Thursday" : "Thursday, 26 November"}</span>
    </div>
  );
}

function Content({ card }: { card: CardSpec }) {
  const [spec] = card.content;
  const name = widgetName(spec);
  const options: Record<string, unknown> = typeof spec === "string" ? {} : spec;
  if (name === "rings") return <Rings count={Array.isArray(options.show) ? options.show.length : 3} />;
  if (name === "analog-clock") return <AnalogClock />;
  if (name === "calendar") return <Calendar />;
  if (name === "greeting") return <Greeting />;
  const Day = DAY_CARDS[name];
  return Day ? <Day /> : <LargeClock options={options} />;
}

/** How deep the surfaces that keep their edge reach into the screen. */
function kept(surfaces: SurfaceSpec[], edge: SurfaceSpec["edge"]) {
  const deep = surfaces.filter((surface) => surface.edge === edge && !surface.hide);
  return deep.reduce((sum, { thickness }) => sum + thickness, 0);
}

function place(card: CardSpec, surfaces: SurfaceSpec[]): CSSProperties {
  const { width, height, corner } = card;
  const [top, bottom] = [kept(surfaces, "top"), kept(surfaces, "bottom")];
  if (corner === "center") {
    const middle = top + (SCREEN.height - top - bottom) / 2;
    return box((SCREEN.width - width) / 2 + (card.x ?? 0), middle - height / 2 + (card.y ?? 0), width, height);
  }
  const along = card.x ?? MARGIN;
  const x = corner === "top-left" ? along : SCREEN.width - width - along;
  const y = card.y ?? MARGIN;
  return box(x, corner !== "bottom-right" ? top + y : SCREEN.height - bottom - height - y, width, height);
}

/** A card on the desktop, placed in the room the surfaces leave. */
export function Card({ card, surfaces }: { card: CardSpec; surfaces: SurfaceSpec[] }) {
  return (
    <div className={styles.card} data-bare={card.panel === false || undefined} style={place(card, surfaces)}>
      <Content card={card} />
    </div>
  );
}
