import { type WidgetSpec, widgetName } from "@/shared/catalog";
import { asset } from "@/shared/site";

import styles from "./desktop.module.css";
import { Icon, type IconName, Mark } from "./icons";

const GLYPHS: Record<string, IconName> = {
  "bluetooth-button": "bluetooth",
  network: "wifi",
  volume: "volume",
  battery: "battery",
  keyboard: "keyboard",
  trash: "trash",
};

const APPS: IconName[] = ["globe", "code", "mail", "music", "terminal"];

function Workspaces() {
  return (
    <span className={styles.workspaces}>
      <i />
      <i data-on />
      <i />
    </span>
  );
}

/** The applications of the dock, Tessera Files first as it is pinned. */
export function Apps({ start }: { start: boolean }) {
  return (
    <span className={styles.apps}>
      {start && (
        <span className={styles.app}>
          <Mark />
        </span>
      )}
      <img src={asset("/files.png")} alt="" className={styles.app} />
      {APPS.map((name, index) => (
        <span key={name} className={styles.app} data-open={index < 2 || undefined}>
          <Icon name={name} />
        </span>
      ))}
    </span>
  );
}

function clock(spec: WidgetSpec) {
  const format = typeof spec === "string" ? undefined : spec.format;
  return format === "%H:%M" ? "14:32" : "Thu 26 Nov  14:32";
}

/** The menus of Tessera Files, which is in front. */
function Menus() {
  return (
    <span className={styles.menus}>
      <Mark />
      <b>Tessera Files</b>
      <span>File</span>
      <span>Go</span>
      <span>Help</span>
    </span>
  );
}

/** One widget of a bar; those that show nothing by default draw nothing. */
export function BarWidget({ spec }: { spec: WidgetSpec }) {
  const name = widgetName(spec);
  if (name === "clock") return <span className={styles.label}>{clock(spec)}</span>;
  if (name === "menu-bar") return <Menus />;
  if (name === "workspaces") return <Workspaces />;
  if (name === "windows") return <Apps start={typeof spec !== "string" && "start" in spec} />;
  if (name === "cpu" || name === "memory") {
    return (
      <span className={styles.meter}>
        <i style={{ width: name === "cpu" ? "34%" : "58%" }} />
      </span>
    );
  }
  if (name === "focused") return <span className={styles.label}>Files</span>;
  if (name === "label" && typeof spec !== "string") {
    return <span className={styles.glyph}>{spec.icon === "tessera" ? <Mark /> : <Icon name="settings" />}</span>;
  }
  const glyph = GLYPHS[name];
  return glyph ? (
    <span className={styles.glyph}>
      <Icon name={glyph} />
    </span>
  ) : null;
}
