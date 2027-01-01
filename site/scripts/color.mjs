// Keeps the text of a theme readable on the page, as Tessera's own contrast
// guard does: a color moves towards black or white until WCAG AA is met.

const parse = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
const print = (rgb) => `#${rgb.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("")}`;

export const mix = (from, to, share) =>
  print(parse(from).map((c, i) => c + (parse(to)[i] - c) * share));

function luminance(hex) {
  const [r, g, b] = parse(hex).map((c) => {
    const v = c / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

export function contrast(a, b) {
  const [low, high] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (high + 0.05) / (low + 0.05);
}

/** `color`, moved as little as gives it `ratio` against every background. */
export function readable(color, backgrounds, ratio = 4.5) {
  const target = luminance(backgrounds[0]) > 0.3 ? "#000000" : "#ffffff";
  for (let share = 0; share <= 1; share += 0.04) {
    const candidate = mix(color, target, share);
    if (backgrounds.every((background) => contrast(candidate, background) >= ratio)) return candidate;
  }
  return target;
}

/** Black or white, whichever reads better on `background`. */
export const inkOn = (background) =>
  contrast("#0b0d0a", background) >= contrast("#ffffff", background) ? "#0b0d0a" : "#ffffff";
