// Оформление, которое человек выбирает сам: акцентный цвет и картинка на фоне.
// Цвета интерфейса — переменные CSS (App.css), здесь они переписываются на лету.

import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getBackground, type AnimationSpeed, type Appearance } from "./api";
import type { Key } from "./i18n";

/** Как в бэкенде (`Appearance::default`): пока настройки не прочитаны и для «сбросить». */
export const DEFAULT_APPEARANCE: Appearance = {
  accent: "#a5f8dc",
  background: null,
  backgroundDim: 6,
  backgroundBlur: 0,
  panelOpacity: 78,
  font: "manrope",
  scale: 100,
  corners: "rounded",
  railSide: "left",
  uiStyle: "modern",
  railStyle: "full",
  icons: true,
  animations: true,
  pageAnimation: "rise",
  animationSpeed: "normal",
  glow: true,
  cursorBlink: true,
  showPlayer: true,
  playerPlace: "top",
  visualizer: true,
  playerAutoHide: true,
};

/** Варианты масштаба. Ползунком неудобно: интерфейс растёт прямо под курсором. */
export const SCALES = [80, 90, 100, 110, 125, 150];

/** Заготовки «вида целиком» в настройках. */
export type LookPreset = "new" | "classic";

/** Что переключает «вид целиком» — всё, что появилось с большим обновлением интерфейса. */
type LookFields = Pick<
  Appearance,
  "uiStyle" | "railStyle" | "icons" | "pageAnimation" | "animationSpeed" | "playerAutoHide"
>;

/**
 * «Новый» — как по умолчанию; «как было» — интерфейс до обновления: «● ○» и флажки,
 * панель из надписей, вертикальный свайп страниц, островок висит всегда.
 * Цвет, фон, шрифт и остальное заготовки не трогают — это выбор человека.
 */
export const LOOK_PRESETS: Record<LookPreset, LookFields> = {
  new: {
    uiStyle: DEFAULT_APPEARANCE.uiStyle,
    railStyle: DEFAULT_APPEARANCE.railStyle,
    icons: DEFAULT_APPEARANCE.icons,
    pageAnimation: DEFAULT_APPEARANCE.pageAnimation,
    animationSpeed: DEFAULT_APPEARANCE.animationSpeed,
    playerAutoHide: DEFAULT_APPEARANCE.playerAutoHide,
  },
  classic: {
    uiStyle: "classic",
    railStyle: "text",
    icons: false,
    pageAnimation: "swipe",
    animationSpeed: "normal",
    playerAutoHide: false,
  },
};

/** Какой заготовке соответствует оформление; `null` — собрано вручную. */
export function lookPreset(appearance: Appearance): LookPreset | null {
  const presets = Object.entries(LOOK_PRESETS) as [LookPreset, LookFields][];
  const found = presets.find(([, fields]) =>
    (Object.keys(fields) as (keyof LookFields)[]).every((key) => fields[key] === appearance[key]),
  );
  return found?.[0] ?? null;
}

/** Во сколько раз дольше идут анимации. Тот же множитель — `--speed` в CSS. */
export const SPEED: Record<AnimationSpeed, number> = { slow: 1.5, normal: 1, fast: 0.6 };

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
  root.style.setProperty("--speed", String(SPEED[appearance.animationSpeed]));
  root.dataset.pageAnimation = appearance.pageAnimation;
  root.dataset.font = appearance.font;
  root.dataset.corners = appearance.corners;
  root.dataset.rail = appearance.railSide;
  root.dataset.railStyle = appearance.railStyle;
  root.dataset.style = appearance.uiStyle;
  root.dataset.animations = appearance.animations ? "on" : "off";
  root.dataset.glow = appearance.glow ? "on" : "off";
  root.dataset.cursorBlink = appearance.cursorBlink ? "on" : "off";
}

export function applyScale(scale: number) {
  getCurrentWebview()
    .setZoom(scale / 100)
    .catch((err) => console.error("не удалось поменять масштаб окна", err));
}

/** Готовые акценты; любой другой — через «свой цвет». */
export const ACCENT_PRESETS: [color: string, name: Key][] = [
  ["#a5f8dc", "accent.mint"],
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

/** Фон, готовый к показу. */
export interface Backdrop {
  url: string;
  /** Затемнение уже внутри картинки — отдельный тёмный слой поверх не нужен. */
  dimmed: boolean;
}

/**
 * Картинка фона, «запечённая» под окно: ужата ровно до его размера в пикселях, размыта
 * и затемнена — одной готовой картинкой. Так WebKitGTK под интерфейсом только копирует
 * пиксели, а не пересчитывает каждый кадр то, что можно посчитать один раз:
 * - CSS-фильтр `blur()` на весь экран ронял интерфейс до 7–19 кадров в секунду;
 * - даже без размытия масштабирование картинки под окно («cover») стоило на каждом
 *   кадре, пока над ней что-то двигалось: переключение страниц шло на 15–23 кадрах,
 *   с запечённой картинкой — на 69 (замерено на окне 937×1006 с картинкой 1920×1080).
 *
 * Пока новая версия считается, показывается прежняя, чтобы ползунки не мигали.
 * Анимированный GIF без размытия не запекается — иначе он замер бы на первом кадре.
 */
export function useBackdrop(
  url: string | null,
  blur: number,
  dim: number,
  animated: boolean,
): Backdrop | null {
  const [baked, setBaked] = useState<{ source: string; url: string } | null>(null);
  const size = useWindowSize();
  const live = !url || (animated && blur <= 0);

  useEffect(() => {
    if (!url || live) {
      // Запечённая копия больше не нужна — освобождаем память сразу.
      setBaked((previous) => {
        if (previous) URL.revokeObjectURL(previous.url);
        return null;
      });
      return;
    }
    let cancelled = false;
    // Ползунок шлёт значения пачкой — считаем, когда он остановился.
    const timer = window.setTimeout(() => {
      bakeBackdrop(url, blur, dim, size)
        .then((blob) => {
          if (cancelled) return;
          const created = URL.createObjectURL(blob);
          setBaked((previous) => {
            if (previous) URL.revokeObjectURL(previous.url);
            return { source: url, url: created };
          });
        })
        .catch((err) => console.error("не удалось подготовить картинку фона", err));
    }, BAKE_DELAY_MS);
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [url, blur, dim, size, live]);

  if (!url) return null;
  if (live || baked?.source !== url) return { url, dimmed: false };
  return { url: baked.url, dimmed: true };
}

const BAKE_DELAY_MS = 120;

interface WindowSize {
  width: number;
  height: number;
  /** Пикселей экрана на пиксель CSS (масштаб системы и лаунчера). */
  ratio: number;
}

/** Размер окна; при перетаскивании края обновляется, когда край остановился. */
function useWindowSize(): WindowSize {
  const [size, setSize] = useState(currentWindowSize);

  useEffect(() => {
    let timer: number | undefined;
    const onResize = () => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => {
        const next = currentWindowSize();
        setSize((previous) =>
          previous.width === next.width &&
          previous.height === next.height &&
          previous.ratio === next.ratio
            ? previous
            : next,
        );
      }, BAKE_DELAY_MS);
    };
    window.addEventListener("resize", onResize);
    return () => {
      window.removeEventListener("resize", onResize);
      window.clearTimeout(timer);
    };
  }, []);

  return size;
}

function currentWindowSize(): WindowSize {
  return { width: window.innerWidth, height: window.innerHeight, ratio: window.devicePixelRatio };
}

export async function bakeBackdrop(
  url: string,
  blur: number,
  dim: number,
  size: WindowSize,
): Promise<Blob> {
  const image = new Image();
  image.src = url;
  await image.decode();

  const width = Math.max(1, Math.round(size.width * size.ratio));
  const height = Math.max(1, Math.round(size.height * size.ratio));
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  const context = canvas.getContext("2d");
  if (!context) throw new Error("canvas недоступен");
  context.imageSmoothingQuality = "high";

  // Как background-size: cover — заполнить окно целиком, лишнее по краям обрезать.
  const cover = Math.max(width / image.naturalWidth, height / image.naturalHeight);
  const drawWidth = image.naturalWidth * cover;
  const drawHeight = image.naturalHeight * cover;
  const left = (width - drawWidth) * (width < height ? 0.79 : 0.61);
  const top = (height - drawHeight) / 2;

  if (blur > 0) {
    // Размываем уменьшенную копию: сильно размытой картинке полное разрешение ни к чему,
    // а при растягивании обратно она размоется ещё мягче.
    const shrink = Math.min(Math.max(blur / 2, 1), 4);
    const small = document.createElement("canvas");
    small.width = Math.max(1, Math.ceil(width / shrink));
    small.height = Math.max(1, Math.ceil(height / shrink));
    const smallContext = small.getContext("2d");
    if (!smallContext) throw new Error("canvas недоступен");
    smallContext.drawImage(
      image,
      left / shrink,
      top / shrink,
      drawWidth / shrink,
      drawHeight / shrink,
    );
    const pixels = smallContext.getImageData(0, 0, small.width, small.height);
    gaussianBlur(pixels.data, small.width, small.height, (blur * size.ratio) / shrink);
    smallContext.putImageData(pixels, 0, 0);
    context.drawImage(small, 0, 0, width, height);
  } else {
    context.drawImage(image, left, top, drawWidth, drawHeight);
  }

  if (dim > 0) {
    context.fillStyle = `rgba(0, 0, 0, ${dim / 100})`;
    context.fillRect(0, 0, width, height);
  }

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
