// Единственное место, где фронтенд разговаривает с бэкендом на Rust.
// Типы здесь повторяют структуры из src-tauri/src (Instance, LogLine) — менять их надо парой.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  /** Секунды с 1970 года. */
  createdAt: number;
}

export type LogStream = "launcher" | "stdout" | "stderr";

export interface LogLine {
  instanceId: string;
  stream: LogStream;
  line: string;
}

export function listInstances(): Promise<Instance[]> {
  return invoke("list_instances");
}

export function createInstance(name: string, mcVersion: string): Promise<Instance> {
  return invoke("create_instance", { name, mcVersion });
}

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
