import { useEffect } from "react";

// Берём цвет реальной сцены вдоль скруглённого края. При приближении к краю
// луч сильнее отклоняется к центру. В покое нет таймеров или кадров анимации.
export function useRefraction(
  source: string | null,
  scene: boolean,
  enabled: boolean,
  selectedId: string | null,
) {
  useEffect(() => {
    if (!source || !enabled) return;
    const image = new Image();
    image.src = source;
    let cancelled = false;
    let timer: number;
    const targets = new Set<HTMLElement>();
    const observer = new ResizeObserver(schedule);
    function schedule() {
      clearTimeout(timer);
      timer = window.setTimeout(paint, 140);
    }
    function paint() {
      if (cancelled || !image.naturalWidth) return;
      const sample = document.createElement("canvas");
      // Свет в кромке слегка рассеян, четверти разрешения фона достаточно.
      sample.width = Math.ceil(innerWidth / 4);
      sample.height = Math.ceil(innerHeight / 4);
      const ctx = sample.getContext("2d");
      if (!ctx) return;
      ctx.drawImage(image, 0, 0, sample.width, sample.height);
      const pixels = ctx.getImageData(0, 0, sample.width, sample.height);
      for (const el of targets) {
        const { x, y, width, height } = el.getBoundingClientRect();
        const radius = parseFloat(getComputedStyle(el).borderTopLeftRadius);
        if (!width || !height || !radius) continue;
        const texture = lens(pixels, x, y, Math.round(width), Math.round(height), radius);
        if (texture) el.style.setProperty("--refraction", `url("${texture}")`);
      }
    }
    image
      .decode()
      .then(() => {
        if (cancelled) return;
        document
          .querySelectorAll<HTMLElement>(scene ? ".mast .glass,.scene .glass" : ".mast .glass")
          .forEach((el) => {
            targets.add(el);
            observer.observe(el);
          });
        schedule();
      })
      .catch(() => {
        /* Останется обычная полупрозрачная кромка. */
      });
    window.addEventListener("resize", schedule);
    return () => {
      cancelled = true;
      observer.disconnect();
      window.removeEventListener("resize", schedule);
      clearTimeout(timer);
      for (const el of targets) el.style.removeProperty("--refraction");
    };
  }, [source, scene, enabled, selectedId]);
}

function lens(pixels: ImageData, left: number, top: number, w: number, h: number, radius: number) {
  const tile = document.createElement("canvas");
  tile.width = w;
  tile.height = h;
  const ctx = tile.getContext("2d");
  if (!ctx) return;
  const result = ctx.createImageData(w, h);
  const r = Math.min(w / 2, h / 2, radius);
  const rim = Math.min(r, 8);
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const dx = x + 0.5 - w / 2,
        dy = y + 0.5 - h / 2;
      const nx = Math.max(0, Math.abs(dx) - w / 2 + r) * Math.sign(dx);
      const ny = Math.max(0, Math.abs(dy) - h / 2 + r) * Math.sign(dy);
      const length = Math.hypot(nx, ny);
      const depth = r - length;
      if (depth < 0 || depth >= rim || !length) continue;
      const k = 1 - depth / rim;
      const bend = (k * k * 24) / length;
      const sx = Math.max(0, Math.min(pixels.width - 1, Math.floor((left + x - nx * bend) / 4)));
      const sy = Math.max(0, Math.min(pixels.height - 1, Math.floor((top + y - ny * bend) / 4)));
      const at = (y * w + x) * 4,
        offset = (sy * pixels.width + sx) * 4;
      const light = 24 + 55 * Math.abs((nx + ny * 0.75) / length);
      for (let i = 0; i < 3; i++) result.data[at + i] = pixels.data[offset + i] * 1.18 + light;
      result.data[at + 3] = Math.round(115 * k * k);
    }
  ctx.putImageData(result, 0, 0);
  return tile.toDataURL();
}
