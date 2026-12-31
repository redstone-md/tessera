import { useContent } from "@/content/content";
import { Anatomy } from "@/features/anatomy/Anatomy";
import { Desktops } from "@/features/desktops/Desktops";
import { Install } from "@/features/install/Install";
import { Questions } from "@/features/install/Questions";
import { Memory } from "@/features/memory/Memory";
import { Plugins } from "@/features/plugins/Plugins";
import { Themes } from "@/features/themes/Themes";
import { ThemeProvider } from "@/shared/theme-context";

import { Footer } from "./Footer";
import { Header } from "./Header";
import { Hero } from "./Hero";

export function LandingPage() {
  const text = useContent();
  return (
    <ThemeProvider>
      <Header text={text.nav} />
      <main id="content">
        <Hero text={text.hero} />
        <Anatomy text={text.parts} />
        <Desktops text={text.desktops} />
        <Themes text={text.themes} />
        <Memory text={text.memory} />
        <Plugins text={text.plugins} />
        <Install text={text.install} />
        <Questions text={text.questions} />
      </main>
      <Footer text={text.footer} />
    </ThemeProvider>
  );
}
