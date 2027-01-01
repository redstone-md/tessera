import { Geologica, JetBrains_Mono } from "next/font/google";
import type { LayoutProps } from "volt-rs";
import { useLocale } from "volt-rs/navigation";

import { themeOf } from "@/shared/catalog";
import { asset } from "@/shared/site";
import { FIRST_THEME, themeStyle } from "@/shared/theme-context";
import "./globals.css";

const text = Geologica({ subsets: ["latin", "cyrillic"], variable: "--font-text", display: "swap" });
const code = JetBrains_Mono({ subsets: ["latin"], variable: "--font-code", display: "swap", preload: false });

const first = themeOf(FIRST_THEME);

export const metadata = { icons: asset("/logo.svg") };

export const viewport = { themeColor: first.surface };

export default function RootLayout({ children }: LayoutProps) {
  return (
    <html lang={useLocale()} className={`${text.variable} ${code.variable}`} style={themeStyle(first)}>
      <body>{children}</body>
    </html>
  );
}
