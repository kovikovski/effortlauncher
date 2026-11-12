// Оформление, которое человек выбирает сам: акцентный цвет и картинка на фоне.
// Цвета интерфейса — переменные CSS (App.css), здесь они переписываются на лету.

import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getBackground, type Appearance } from "./api";
import type { Key } from "./i18n";

/** Как в бэкенде (`Appearance::default`): пока настройки не прочитаны и для «сбросить». */
export const DEFAULT_APPEARANCE: Appearance = {
  accent: "#4ee38a",
  background: null,
  backgroundDim: 55,
  backgroundBlur: 0,
  panelOpacity: 78,
  font: "jetbrains",
  scale: 100,
  corners: "sharp",
  railSide: "left",
  animations: true,
  glow: true,
  cursorBlink: true,
  player: "bottom",
};

/** Варианты масштаба. Ползунком неудобно: интерфейс растёт прямо под курсором. */
export const SCALES = [80, 90, 100, 110, 125, 150];

/**
 * Применяет оформление к окну. Цвета — переменными CSS, остальное — атрибутами `data-*`
 * на корне документа, по которым App.css включает нужные правила. Масштаб — настоящим
 * масштабом окна (как Ctrl+колесо в браузере), чтобы вся раскладка пересчиталась честно.
 */
export function applyAppearance(appearance: Appearance) {
  const root = document.documentElement;
  for (const [name, value] of Object.entries(accentVariables(appearance.accent))) {
    root.style.setProperty(name, value);
  }
  root.style.setProperty("--panel-alpha", String(appearance.panelOpacity / 100));
  root.dataset.font = appearance.font;
  root.dataset.corners = appearance.corners;
  root.dataset.rail = appearance.railSide;
  root.dataset.animations = appearance.animations ? "on" : "off";
  root.dataset.glow = appearance.glow ? "on" : "off";
  root.dataset.cursorBlink = appearance.cursorBlink ? "on" : "off";
  root.dataset.player = appearance.player;
}

export function applyScale(scale: number) {
  getCurrentWebview()
    .setZoom(scale / 100)
    .catch((err) => console.error("не удалось поменять масштаб окна", err));
}

/** Готовые акценты; любой другой — через «свой цвет». */
export const ACCENT_PRESETS: [color: string, name: Key][] = [
  ["#4ee38a", "accent.green"],
  ["#b05c5c", "accent.red"],
  ["#d97757", "accent.terracotta"],
  ["#f2c94c", "accent.amber"],
  ["#5aa9e6", "accent.blue"],
  ["#b48cf2", "accent.purple"],
  ["#f28cb1", "accent.pink"],
  ["#e8e8e8", "accent.white"],
];

/**
 * Переменные CSS для акцента. Кроме самого цвета — его светлая версия для наведения,
 * прозрачная для свечения и цвет текста на акцентных кнопках: тёмный или белый, смотря
 * что контрастнее. Иначе на тёмно-синем акценте тёмный текст «играть» было бы не прочесть.
 */
export function accentVariables(accent: string): Record<string, string> {
  const [r, g, b] = [1, 3, 5].map((start) => parseInt(accent.slice(start, start + 2), 16));
  const lighter = (channel: number) => Math.round(channel + (255 - channel) * 0.3);
  return {
    "--accent": accent,
    "--accent-hover": `rgb(${lighter(r)}, ${lighter(g)}, ${lighter(b)})`,
    "--accent-soft": `rgba(${r}, ${g}, ${b}, 0.14)`,
    "--on-accent": darkTextReadsBetter(r, g, b) ? "#0a0a0a" : "#ffffff",
  };
}

/** Сравнение контраста по формуле WCAG: что лучше читается на этом цвете. */
function darkTextReadsBetter(r: number, g: number, b: number): boolean {
  const linear = (channel: number) => {
    const c = channel / 255;
    return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  };
  const luminance = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
  const withDark = (luminance + 0.05) / (0.0033 + 0.05); // #0a0a0a почти чёрный
  const withWhite = 1.05 / (luminance + 0.05);
  return withDark >= withWhite;
}

const MIME_TYPES: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  webp: "image/webp",
  gif: "image/gif",
};

/**
 * Адрес картинки фона для CSS. Байты берутся у бэкенда и живут в памяти окна как
 * blob-адрес; когда картинка меняется, старый адрес освобождается.
 */
export function useBackgroundUrl(name: string | null): string | null {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    if (!name) {
      setUrl(null);
      return;
    }
    let cancelled = false;
    let created: string | null = null;
    getBackground()
      .then((bytes) => {
        if (cancelled) return;
        const type = MIME_TYPES[name.split(".").pop() ?? ""] ?? "";
        created = URL.createObjectURL(new Blob([bytes], { type }));
        setUrl(created);
      })
      .catch((err) => console.error("не удалось загрузить картинку фона", err));
    return () => {
      cancelled = true;
      if (created) URL.revokeObjectURL(created);
    };
  }, [name]);

  return url;
}

/**
 * Картинка фона с размытием, посчитанным один раз. CSS-фильтр `blur()` на весь экран
 * WebKit пересчитывает при каждой перерисовке окна (мигнул курсор, сдвинулся прогресс
 * плеера), и интерфейс проседал до 30 кадров в секунду. Готовая размытая картинка
 * рисуется так же дёшево, как обычная.
 *
 * Пока новая версия считается, показывается прежняя, чтобы ползунок не мигал.
 * У GIF размытой остаётся только первая картинка — анимация с размытием слишком дорогая.
 */
export function useBlurredUrl(url: string | null, blur: number): string | null {
  const [blurred, setBlurred] = useState<{ source: string; url: string } | null>(null);

  useEffect(() => {
    if (!url || blur <= 0) {
      // Размытая копия больше не нужна — освобождаем память сразу.
      setBlurred((previous) => {
        if (previous) URL.revokeObjectURL(previous.url);
        return null;
      });
      return;
    }
    let cancelled = false;
    // Ползунок шлёт значения пачкой — считаем, когда он остановился.
    const timer = window.setTimeout(() => {
      blurImage(url, blur)
        .then((blob) => {
          if (cancelled) return;
          const created = URL.createObjectURL(blob);
          setBlurred((previous) => {
            if (previous) URL.revokeObjectURL(previous.url);
            return { source: url, url: created };
          });
        })
        .catch((err) => console.error("не удалось размыть картинку фона", err));
    }, BLUR_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [url, blur]);

  if (!url || blur <= 0) return url;
  return blurred?.source === url ? blurred.url : url;
}

const BLUR_DELAY_MS = 120;

export async function blurImage(url: string, blur: number): Promise<Blob> {
  const image = new Image();
  image.src = url;
  await image.decode();

  // Считаем под размер экрана (окно может развернуться на весь), а не под исходник:
  // фото с телефона бывает 4000 px в ширину. Сильно размытой картинке полное разрешение
  // ни к чему — берём уменьшенную копию, при растягивании она размоется ещё мягче.
  const cover = Math.max(screen.width / image.naturalWidth, screen.height / image.naturalHeight);
  const shrink = Math.min(Math.max(blur / 2, 1), 4);
  const pixelsPerCss = devicePixelRatio / shrink;
  const width = Math.max(1, Math.round(image.naturalWidth * cover * pixelsPerCss));
  const height = Math.max(1, Math.round(image.naturalHeight * cover * pixelsPerCss));

  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas недоступен");
  context.drawImage(image, 0, 0, width, height);
  const pixels = context.getImageData(0, 0, width, height);
  gaussianBlur(pixels.data, width, height, blur * pixelsPerCss);
  context.putImageData(pixels, 0, 0);

  return new Promise((resolve, reject) =>
    canvas.toBlob(
      (blob) => (blob ? resolve(blob) : reject(new Error("не удалось сохранить картинку"))),
      "image/jpeg",
      0.92,
    ),
  );
}

/**
 * Размытие по Гауссу тремя проходами «среднего по окну»: на глаз неотличимо, а время
 * не зависит от силы размытия. Края не становятся прозрачными: за краем картинки
 * повторяется крайний пиксель.
 */
function gaussianBlur(data: Uint8ClampedArray, width: number, height: number, sigma: number) {
  let source: Uint8ClampedArray = data;
  let target: Uint8ClampedArray = new Uint8ClampedArray(data.length);
  for (const radius of boxRadii(sigma)) {
    if (radius < 1) continue;
    for (let y = 0; y < height; y++) boxLine(source, target, y * width * 4, 4, width, radius);
    [source, target] = [target, source];
    for (let x = 0; x < width; x++) boxLine(source, target, x * 4, width * 4, height, radius);
    [source, target] = [target, source];
  }
  if (source !== data) data.set(source);
}

/** Радиусы трёх окон, которые вместе дают гауссово размытие с этой сигмой. */
function boxRadii(sigma: number): number[] {
  const passes = 3;
  const ideal = Math.sqrt((12 * sigma * sigma) / passes + 1);
  let lower = Math.floor(ideal);
  if (lower % 2 === 0) lower--;
  const upper = lower + 2;
  const lowerCount = Math.round(
    (12 * sigma * sigma - passes * lower * lower - 4 * passes * lower - 3 * passes) /
      (-4 * lower - 4),
  );
  return Array.from({ length: passes }, (_, i) => ((i < lowerCount ? lower : upper) - 1) / 2);
}

/** Среднее по окну `2 × radius + 1` вдоль одной строки или столбца, по всем четырём каналам. */
function boxLine(
  source: Uint8ClampedArray,
  target: Uint8ClampedArray,
  start: number,
  step: number,
  length: number,
  radius: number,
) {
  const last = length - 1;
  const scale = 1 / (2 * radius + 1);
  for (let channel = 0; channel < 4; channel++) {
    const at = (i: number) => source[start + Math.min(Math.max(i, 0), last) * step + channel];
    let sum = 0;
    for (let i = -radius; i <= radius; i++) sum += at(i);
    for (let i = 0; i < length; i++) {
      target[start + i * step + channel] = sum * scale;
      sum += at(i + radius + 1) - at(i - radius);
    }
  }
}
