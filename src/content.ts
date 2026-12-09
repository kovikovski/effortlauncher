// Общее для страниц «сборки» и «моды»: как называть содержимое сборки и есть ли в ней
// мод, без которого шейдеры не работают.

import type { ContentItem } from "./api";

/** Моды, без которых шейдеры не работают. */
const SHADER_MODS = ["iris", "oculus", "optifine"];

/** Название: у поставленного лаунчером — из каталога, у прочих — имя файла без расширения. */
export function contentTitle(item: ContentItem): string {
  if (item.installed) return item.installed.title;
  return item.directory ? item.name : item.name.replace(/\.(jar|zip)$/i, "");
}

/** Есть ли в сборке включённый Iris, Oculus или OptiFine. */
export function hasShaderMod(items: ContentItem[]): boolean {
  return items.some(
    (item) =>
      item.kind === "mod" &&
      item.enabled &&
      SHADER_MODS.some((name) => contentTitle(item).toLowerCase().includes(name)),
  );
}
