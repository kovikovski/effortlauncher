import { memo, useLayoutEffect, useRef } from "react";
import type { LogLevel, LogStream, Status } from "../api";
import { describeStatus, useT, type Translate } from "../i18n";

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

/** В окне — только хвост: тысячи строк в DOM тормозят на каждой новой. */
const RENDER_LIMIT = 500;
/** Насколько близко к низу считается «внизу», пиксели. */
const BOTTOM_SLACK = 24;

interface Props {
  entries: LogEntry[];
}

export function LogPanel({ entries }: Props) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  /** Лог прокручен до конца. Если человек отмотал вверх и читает — не дёргаем его вниз. */
  const atBottom = useRef(true);

  // До отрисовки, а не после: иначе новая строка на кадр мелькает ниже видимой области.
  useLayoutEffect(() => {
    const element = box.current;
    if (element && atBottom.current) element.scrollTop = element.scrollHeight;
  }, [entries]);

  const visible = entries.length > RENDER_LIMIT ? entries.slice(-RENDER_LIMIT) : entries;

  return (
    <div
      className="log"
      ref={box}
      role="log"
      onScroll={(event) => {
        const element = event.currentTarget;
        atBottom.current =
          element.scrollHeight - element.scrollTop - element.clientHeight < BOTTOM_SLACK;
      }}
    >
      {visible.length === 0 ? (
        <span className="log-empty">{t("log.empty")}</span>
      ) : (
        visible.map((entry) => <LogRow key={entry.seq} entry={entry} t={t} />)
      )}
    </div>
  );
}

/** `memo`: уже показанные строки не перерисовываются, когда приходят новые. */
const LogRow = memo(function LogRow({ entry, t }: { entry: LogEntry; t: Translate }) {
  if (entry.source === "status") {
    return <div className="log-line launcher">{describeStatus(entry.status, t)}</div>;
  }
  // Префикс `level-`: голое `error` уже занято плашкой ошибки в App.css.
  return (
    <div className={`log-line ${entry.stream} ${entry.level ? `level-${entry.level}` : ""}`}>
      {entry.line}
    </div>
  );
});
