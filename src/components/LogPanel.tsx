import { useEffect, useRef } from "react";
import type { LogLevel, LogStream, Status } from "../api";
import { describeStatus, useT } from "../i18n";

/** Строка лога: статус лаунчера (текст собирается на текущем языке) или вывод игры. */
export type LogEntry = { seq: number; instanceId: string } & (
  | { source: "status"; status: Status }
  | { source: "output"; stream: LogStream; level: LogLevel | null; line: string }
);

/**
 * Попадает ли статус в лог. Загрузка шлёт статус на каждый процент — в лог идут только
 * начало и конец, а текущий процент показывается отдельно.
 */
export function shouldLog(status: Status): boolean {
  if (status.kind !== "downloading") return true;
  return (
    status.totalFiles === 0 || status.doneFiles === 0 || status.doneFiles === status.totalFiles
  );
}

interface Props {
  entries: LogEntry[];
}

export function LogPanel({ entries }: Props) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);

  // Новая строка — прокручиваем лог вниз.
  useEffect(() => {
    const element = box.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [entries]);

  return (
    <div className="log" ref={box} role="log">
      {entries.length === 0 ? (
        <span className="log-empty">{t("log.empty")}</span>
      ) : (
        entries.map((entry) =>
          entry.source === "status" ? (
            <div key={entry.seq} className="log-line launcher">
              {describeStatus(entry.status, t)}
            </div>
          ) : (
            // Префикс `level-`: голое `error` уже занято плашкой ошибки в App.css.
            <div
              key={entry.seq}
              className={`log-line ${entry.stream} ${entry.level ? `level-${entry.level}` : ""}`}
            >
              {entry.line}
            </div>
          ),
        )
      )}
    </div>
  );
}
