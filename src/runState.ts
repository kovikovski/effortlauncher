// Состояние инстанса для интерфейса: «готов», «готовится», «играет», «упал».
// Выводится из последнего статуса запуска, который прислал бэкенд.

import type { Status } from "./api";

export type Download = Extract<Status, { kind: "downloading" }>;

export type RunState =
  | { kind: "idle" }
  /** `download` — текущая загрузка, если она идёт прямо сейчас; `status` — последний статус. */
  | { kind: "preparing"; download: Download | null; status: Status }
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
      return { kind: "preparing", download: null, status };
    case "downloading":
      return { kind: "preparing", download: status, status };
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

/** Шаг подготовки к запуску — для «живого прогресса» на карточке. */
export type StepId = "java" | "files" | "loader" | "start";

export interface LaunchStep {
  id: StepId;
  state: "done" | "active" | "waiting";
  /** Сколько процентов шага сделано, если это известно. */
  percent: number | null;
}

/**
 * Шаги подготовки по последнему статусу. Бэкенд проходит их строго по порядку —
 * Java, файлы игры, ядро (только Forge и NeoForge ставят его своими процессорами), запуск, —
 * поэтому всё, что до текущего шага, уже сделано.
 */
export function launchSteps(status: Status, withLoader: boolean): LaunchStep[] {
  const order: StepId[] = withLoader ? ["java", "files", "loader", "start"] : ["java", "files", "start"];
  let current: StepId = "java";
  let percent: number | null = null;
  switch (status.kind) {
    case "downloading":
      current = status.stage === "java" ? "java" : "files";
      percent = status.totalFiles === 0 ? 100 : Math.floor((status.doneFiles * 100) / status.totalFiles);
      break;
    case "javaReady":
      current = "files";
      break;
    case "installingLoader":
      current = "loader";
      percent = status.total > 0 ? Math.floor((status.step * 100) / status.total) : null;
      break;
    case "started":
      current = "start";
      break;
  }
  const at = order.indexOf(current);
  return order.map((id, index) => ({
    id,
    state: index < at ? "done" : index === at ? "active" : "waiting",
    percent: index === at ? percent : null,
  }));
}
