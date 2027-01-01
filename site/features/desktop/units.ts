import type { CSSProperties } from "react";

/** The size of the drawn screen, in its own pixels. */
export const SCREEN = { width: 1280, height: 800 };

/** `value` pixels of the drawn screen, at whatever size the screen is shown. */
export const u = (value: number) => `calc(${value} * var(--u))`;

export const box = (x: number, y: number, width: number, height: number): CSSProperties => ({
  left: u(x),
  top: u(y),
  width: u(width),
  height: u(height),
});
