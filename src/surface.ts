import { useEffect } from "react";

// Один уменьшенный отпечаток фона на всё окно. Браузер повторно использует
// одну текстуру. Перемещение кнопок не читает пиксели и не кодирует PNG.
export function useSurface(src: string | null) {
  useEffect(() => {
    if (!src) return;
    let live = true;
    const picture = new Image();
    picture.src = src;
    const root = document.documentElement;
    picture
      .decode()
      .then(() => {
        if (!live) return;
        const sample = document.createElement("canvas");
        sample.width = 80;
        sample.height = Math.round((80 * innerHeight) / innerWidth);
        const ctx = sample.getContext("2d");
        if (!ctx) return;
        ctx.imageSmoothingQuality = "high";
        ctx.drawImage(picture, 0, 0, sample.width, sample.height);
        root.style.setProperty("--frost", `url("${sample.toDataURL("image/jpeg", 0.88)}")`);
      })
      .catch(() => {
        /* Стекло остаётся читаемым и без текстуры. */
      });
    return () => {
      live = false;
      root.style.removeProperty("--frost");
    };
  }, [src]);
}
