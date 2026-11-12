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
