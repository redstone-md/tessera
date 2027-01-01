import { contentFor } from "@/content/content";
import { LandingPage } from "@/features/page/LandingPage";

export function generateMetadata({ locale }: { locale?: string }) {
  const { title, description } = contentFor(locale).meta;
  const picture = "https://redstone-md.github.io/tessera/og.jpg";
  return {
    title,
    description,
    openGraph: { title, description, type: "website", images: [{ url: picture, width: 1200, height: 630 }] },
    twitter: { card: "summary_large_image", title, description, images: [picture] },
  };
}

export default function Home() {
  return <LandingPage />;
}
