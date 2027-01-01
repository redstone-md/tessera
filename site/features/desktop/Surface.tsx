import type { CSSProperties } from "react";

import { type SurfaceSpec, type WidgetSpec, widgetName } from "@/shared/catalog";

import styles from "./desktop.module.css";
import { box, SCREEN, u } from "./units";
import { BarWidget } from "./Widgets";

function place({ edge, thickness, length = 1 }: SurfaceSpec): CSSProperties {
  const { width, height } = SCREEN;
  if (edge === "left") return box(0, 0, thickness, height);
  if (edge === "right") return box(width - thickness, 0, thickness, height);
  const along = width * length;
  return box((width - along) / 2, edge === "top" ? 0 : height - thickness, along, thickness);
}

function Slot({ widgets = [], at }: { widgets?: WidgetSpec[]; at: string }) {
  const dock = widgets.some((spec) => widgetName(spec) === "windows");
  return (
    <span className={styles.slot} data-at={at} data-dock={dock || undefined}>
      {widgets.map((spec, index) => (
        <BarWidget key={`${widgetName(spec)}-${index}`} spec={spec} />
      ))}
    </span>
  );
}

/** A bar or a dock where its layout file puts it. */
export function Surface({ spec }: { spec: SurfaceSpec }) {
  return (
    <div
      className={styles.surface}
      data-edge={spec.edge}
      data-flat={spec.floating === false || undefined}
      data-hides={spec.hide === true || undefined}
      style={{ ...place(spec), "--thickness": u(spec.thickness) } as CSSProperties}
    >
      <Slot widgets={spec.start} at="start" />
      <Slot widgets={spec.center} at="center" />
      <Slot widgets={spec.end} at="end" />
    </div>
  );
}
