// Своя картинка сборки: подготовка перед сохранением и показ.

import { useEffect, useState } from "react";
import { getInstanceIcon, type Instance } from "./api";

/** Сторона картинки, которую храним: крупнее, чем её где-либо показывают (до 96 px). */
const ICON_SIZE = 256;

/**
 * Делает из любой картинки квадрат: середина по короткой стороне, ужатая до
 * `ICON_SIZE`. Маленькие картинки (пиксель-арт, как в Minecraft) растягиваются без
 * сглаживания — иначе вместо чётких пикселей вышло бы мыло.
 */
export async function squareIcon(file: File): Promise<Uint8Array> {
  const source = URL.createObjectURL(file);
  try {
    const image = new Image();
    image.src = source;
    await image.decode();
    const side = Math.min(image.naturalWidth, image.naturalHeight);
    const canvas = document.createElement("canvas");
    canvas.width = ICON_SIZE;
    canvas.height = ICON_SIZE;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("canvas недоступен");
    context.imageSmoothingEnabled = side >= ICON_SIZE;
    context.imageSmoothingQuality = "high";
    context.drawImage(
      image,
      (image.naturalWidth - side) / 2,
      (image.naturalHeight - side) / 2,
      side,
      side,
      0,
      0,
      ICON_SIZE,
      ICON_SIZE,
    );
    const blob = await new Promise<Blob>((resolve, reject) =>
      canvas.toBlob(
        (result) => (result ? resolve(result) : reject(new Error("не удалось сохранить"))),
        "image/png",
      ),
    );
    return new Uint8Array(await blob.arrayBuffer());
  } finally {
    URL.revokeObjectURL(source);
  }
}

const MIME_TYPES: Record<string, string> = {
  png: "image/png",
  jpg: "image/jpeg",
  webp: "image/webp",
  gif: "image/gif",
};

/**
 * Картинки, уже загруженные из бэкенда, по ключу «сборка/файл». Одна сборка видна сразу
 * в нескольких местах (карточка, список, витрина) — байты запрашиваются один раз.
 * Новое имя файла — новая картинка: старая освобождается.
 */
const loading = new Map<string, Promise<string>>();
const loaded = new Map<string, string>();

function iconUrl(instance: Instance, key: string): Promise<string> {
  let promise = loading.get(key);
  if (!promise) {
    for (const [old, url] of loaded) {
      if (old !== key && old.startsWith(`${instance.id}/`)) {
        URL.revokeObjectURL(url);
        loaded.delete(old);
        loading.delete(old);
      }
    }
    const type = MIME_TYPES[instance.icon?.split(".").pop() ?? ""] ?? "";
    promise = getInstanceIcon(instance.id).then((bytes) => {
      const url = URL.createObjectURL(new Blob([bytes], { type }));
      loaded.set(key, url);
      return url;
    });
    // Не загрузилась — в следующий раз попробуем снова, а не вернём ту же ошибку.
    promise.catch(() => loading.delete(key));
    loading.set(key, promise);
  }
  return promise;
}

/** Адрес картинки сборки для CSS; `null` — картинки нет или она ещё грузится. */
export function useInstanceIcon(instance: Instance): string | null {
  const key = instance.icon ? `${instance.id}/${instance.icon}` : null;
  const [url, setUrl] = useState<string | null>(() => (key && loaded.get(key)) || null);

  useEffect(() => {
    if (!key) {
      setUrl(null);
      return;
    }
    let cancelled = false;
    setUrl(loaded.get(key) ?? null);
    iconUrl(instance, key)
      .then((next) => !cancelled && setUrl(next))
      .catch((err) => console.error("картинка сборки не загрузилась", err));
    return () => {
      cancelled = true;
    };
    // instance меняется на каждой отрисовке, а картинка — только вместе с ключом.
  }, [key]);

  return key ? url : null;
}
