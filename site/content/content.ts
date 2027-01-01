import { useLocale } from "volt-rs/navigation";

import { en } from "./en";
import { ru } from "./ru";

export type Content = typeof en;

export const contentFor = (locale?: string): Content => (locale === "ru" ? ru : en);

export const useContent = () => contentFor(useLocale());
