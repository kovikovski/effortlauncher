// Состояние инстанса для интерфейса: «готов», «готовится», «играет», «упал».
// Выводится из последнего статуса запуска, который прислал бэкенд.

import type { Status } from "./api";

export type Download = Extract<Status, { kind: "downloading" }>;

export type RunState =
  | { kind: "idle" }
  /** `download` — текущая загрузка, если она идёт прямо сейчас. */
  | { kind: "preparing"; download: Download | null }
  | { kind: "running" }
  /** Нажали «остановить»: игра сохраняет мир и закрывается. */
  | { kind: "stopping" }
  | { kind: "crashed"; code: number };

export function runState(status: Status | undefined): RunState {
  switch (status?.kind) {
    case undefined:
    case "lost":
      return { kind: "idle" };
    case "preparing":
    case "javaReady":
    case "installingLoader":
      return { kind: "preparing", download: null };
    case "downloading":
      return { kind: "preparing", download: status };
    case "started":
      return { kind: "running" };
    case "stopping":
      return { kind: "stopping" };
    case "exited":
      // Код 0 — закрыли сами; null — остановили извне: это не падение игры.
      return status.code === null || status.code === 0
        ? { kind: "idle" }
        : { kind: "crashed", code: status.code };
  }
}

/** Пока игра готовится, идёт или закрывается, второй раз её не запустить. */
export function isBusy(state: RunState): boolean {
  return state.kind === "preparing" || state.kind === "running" || state.kind === "stopping";
}

/** Полоска в духе терминала: `██████░░░░░░`. */
export function asciiBar(percent: number, width = 16): string {
  const filled = Math.round((Math.min(Math.max(percent, 0), 100) / 100) * width);
  return "█".repeat(filled) + "░".repeat(width - filled);
}
