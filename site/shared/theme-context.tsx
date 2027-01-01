import { createContext, type CSSProperties, type ReactNode, useContext, useEffect, useState } from "react";

import { type Theme, themeOf } from "./catalog";

/** The theme the page opens with: near the colors of the mark. */
export const FIRST_THEME = "forest";

export function themeStyle(theme: Theme): CSSProperties {
  return {
    "--surface": theme.surface,
    "--raised": theme.raised,
    "--high": theme.high,
    "--ink": theme.ink,
    "--muted": theme.muted,
    "--line": theme.line,
    "--accent": theme.accent,
    "--accent-ink": theme.accentInk,
    "--on-accent": theme.onAccent,
    "--chosen": theme.chosen,
    "--on-chosen": theme.onChosen,
    "--radius": theme.radius,
    colorScheme: theme.light ? "light" : "dark",
  } as CSSProperties;
}

interface ThemeChoice {
  theme: Theme;
  choose: (id: string | null) => void;
}

const ThemeContext = createContext<ThemeChoice>({ theme: themeOf(FIRST_THEME), choose: () => {} });

export const useTheme = () => useContext(ThemeContext);

/** Dresses the whole page in the chosen theme of Tessera. */
export function ThemeProvider({ children }: { children: ReactNode }) {
  const [id, choose] = useState<string | null>(FIRST_THEME);
  const theme = themeOf(id);

  useEffect(() => {
    const root = document.documentElement.style;
    for (const [name, value] of Object.entries(themeStyle(theme))) {
      if (name.startsWith("--")) root.setProperty(name, String(value));
      else root.colorScheme = String(value);
    }
    document.querySelector('meta[name="theme-color"]')?.setAttribute("content", theme.surface);
  }, [theme]);

  return <ThemeContext value={{ theme, choose }}>{children}</ThemeContext>;
}
