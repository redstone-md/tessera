import { useEffect, useRef, useState } from "react";

import { useInView, useReducedMotion } from "@/shared/hooks";
import { asset } from "@/shared/site";
import { FIRST_THEME, useTheme } from "@/shared/theme-context";

import styles from "./mosaic.module.css";
import type { MosaicScene } from "./scene";

const preview = (id: string) => asset(`/previews/${id}.jpg`);

/** The picture of the chosen theme as a board of tiles. A plain picture
 *  stands in until the tiles are there, and stays where WebGL is not. */
export function Mosaic({ label }: { label: string }) {
  const { theme } = useTheme();
  const canvas = useRef<HTMLCanvasElement>(null);
  const [scene, setScene] = useState<MosaicScene | null>(null);
  const [ready, setReady] = useState(false);
  const inView = useInView(canvas, "100px");
  const still = useReducedMotion();
  // The built-in theme has no picture in the registry; "Void" is the nearest.
  const picture = preview(theme.id === "built-in" ? "void" : theme.id);

  useEffect(() => {
    const element = canvas.current;
    if (!element) return;
    let made: MosaicScene | undefined;
    let gone = false;
    const observer = new ResizeObserver(() => made?.resize());
    import("./scene")
      .then(({ MosaicScene }) => {
        if (gone) return;
        made = new MosaicScene(element, still);
        observer.observe(element);
        setScene(made);
      })
      .catch(() => setScene(null));
    return () => {
      gone = true;
      observer.disconnect();
      made?.dispose();
      setScene(null);
      setReady(false);
    };
  }, [still]);

  useEffect(() => {
    scene?.show(picture).then((shown) => shown && setReady(true), () => {});
  }, [scene, picture]);

  useEffect(() => {
    if (!scene) return;
    scene.visible = inView;
    if (inView) scene.wake();
  }, [scene, inView]);

  useEffect(() => {
    if (!scene || !inView || !matchMedia("(pointer: fine)").matches) return;
    const follow = (event: PointerEvent) => {
      const area = canvas.current?.getBoundingClientRect();
      if (!area) return;
      const at = { x: (event.clientX - area.left) / area.width, y: (event.clientY - area.top) / area.height };
      scene.point(at.x > 0 && at.x < 1 && at.y > 0 && at.y < 1 ? at : null);
    };
    addEventListener("pointermove", follow, { passive: true });
    return () => removeEventListener("pointermove", follow);
  }, [scene, inView]);

  return (
    <div className={styles.stage} data-ready={ready || undefined}>
      <img
        src={ready ? picture : preview(FIRST_THEME)}
        alt={label}
        width={1280}
        height={800}
        className={styles.picture}
        fetchPriority="high"
      />
      <canvas ref={canvas} className={styles.canvas} aria-hidden="true" />
    </div>
  );
}
