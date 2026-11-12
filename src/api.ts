// Единственное место, где фронтенд разговаривает с бэкендом на Rust.
// Типы здесь повторяют структуры из src-tauri/src (Instance, VersionManifest, LogLine) —
// менять их надо парой.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  /** Секунды с 1970 года. */
  createdAt: number;
}

export type VersionType = "release" | "snapshot" | "old_beta" | "old_alpha";

export interface VersionEntry {
  id: string;
  type: VersionType;
  url: string;
  sha1: string;
  releaseTime: string;
}

/** Список версий от Mojang, от новых к старым. */
export interface VersionManifest {
  latest: { release: string; snapshot: string };
  versions: VersionEntry[];
}

export type LogStream = "launcher" | "stdout" | "stderr";

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";

export interface LogLine {
  instanceId: string;
  stream: LogStream;
  /** Уровень из лога игры; null — у строк лаунчера и у тех, где уровень не виден. */
  level: LogLevel | null;
  /** Может быть многострочной: сообщение со стеком исключения приходит одним куском. */
  line: string;
}

export function listInstances(): Promise<Instance[]> {
  return invoke("list_instances");
}

/** Без интернета приходит последняя скачанная копия; если её нет — ошибка. */
export function listVersions(): Promise<VersionManifest> {
  return invoke("list_versions");
}

export function createInstance(name: string, mcVersion: string): Promise<Instance> {
  return invoke("create_instance", { name, mcVersion });
}

/** Завершается, когда игра стартовала (первый раз — после скачивания), а не когда закрылась. */
export function launchInstance(id: string): Promise<void> {
  return invoke("launch_instance", { id });
}

/** Подписка на строки лога запуска. Возвращает функцию, которая отписывает. */
export function onLaunchLog(handler: (line: LogLine) => void): Promise<UnlistenFn> {
  return listen<LogLine>("launch-log", (event) => handler(event.payload));
}

/** Ошибки команд прилетают из Rust строкой; остальное приводим к тексту как получится. */
export function errorText(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return String(error);
}
