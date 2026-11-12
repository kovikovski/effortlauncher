// Единственное место, где фронтенд разговаривает с бэкендом на Rust.
// Типы здесь повторяют структуры из src-tauri/src (Instance, LogLine, VersionManifest) —
// менять их надо парой.

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  /** Секунды с 1970 года. */
  createdAt: number;
  /** Память для игры в МБ; `null` — решит лаунчер. */
  memoryMb: number | null;
  /** Дополнительные аргументы Java, одной строкой. */
  jvmArgs: string;
  /** Путь к своей Java; `null` — лаунчер скачает подходящую сам. */
  javaPath: string | null;
}

/** То, что можно поменять у инстанса (структура `InstanceEdit` в Rust). */
export interface InstanceEdit {
  name: string;
  mcVersion: string;
  memoryMb: number | null;
  jvmArgs: string;
  javaPath: string | null;
}

export type LogStream = "launcher" | "stdout" | "stderr";

export interface LogLine {
  instanceId: string;
  stream: LogStream;
  line: string;
}

/** `unknown` — тип, которого лаунчер ещё не знает (Mojang завёл новый). */
export type VersionKind = "release" | "snapshot" | "old_beta" | "old_alpha" | "unknown";

export interface VersionEntry {
  id: string;
  type: VersionKind;
  /** Ссылка на JSON версии и его SHA1 — нужны бэкенду, интерфейс их не трогает. */
  url: string;
  sha1: string;
  /** Дата выхода, ISO 8601. */
  releaseTime: string;
}

export interface VersionManifest {
  latest: { release: string; snapshot: string };
  /** От новых к старым. */
  versions: VersionEntry[];
}

/** Ход скачивания файлов игры: готово `done` из `total`. */
export interface LaunchProgress {
  instanceId: string;
  done: number;
  total: number;
}

export function listInstances(): Promise<Instance[]> {
  return invoke("list_instances");
}

export function createInstance(name: string, mcVersion: string): Promise<Instance> {
  return invoke("create_instance", { name, mcVersion });
}

/** Меняет название, версию и настройки; id и папка инстанса остаются прежними. */
export function updateInstance(id: string, edit: InstanceEdit): Promise<Instance> {
  return invoke("update_instance", { id, edit });
}

/** Удаляет инстанс вместе с мирами и настройками. Необратимо. */
export function deleteInstance(id: string): Promise<void> {
  return invoke("delete_instance", { id });
}

export function launchInstance(id: string): Promise<void> {
  return invoke("launch_instance", { id });
}

/** Просит остановить идущую подготовку к запуску; `launchInstance` после этого завершится сама. */
export function cancelLaunch(): Promise<void> {
  return invoke("cancel_launch");
}

/** Открывает папку инстанса в файловом менеджере. */
export function openInstanceFolder(id: string): Promise<void> {
  return invoke("open_instance_folder", { id });
}

export function onLaunchProgress(handler: (progress: LaunchProgress) => void): Promise<UnlistenFn> {
  return listen<LaunchProgress>("launch-progress", (event) => handler(event.payload));
}

/** Список версий Minecraft: из сети, а без сети — последний сохранённый. */
export function listVersions(): Promise<VersionManifest> {
  return invoke("list_versions");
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
