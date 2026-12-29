import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { LogLevel, LogStream, Status } from "../api";
import { copyText } from "../clipboard";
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

/** Ошибка: так сказала сама игра, а без уровня — всё, что пришло в stderr. */
function isError(entry: LogEntry): boolean {
  if (entry.source !== "output") return false;
  return entry.level === null
    ? entry.stream === "stderr"
    : entry.level === "error" || entry.level === "fatal";
}

const textOf = (entry: LogEntry, t: Translate) =>
  entry.source === "status" ? describeStatus(entry.status, t) : entry.line;

/** Сколько кнопка «скопировать» показывает, что получилось. */
const COPIED_MS = 1500;

export function LogPanel({ entries }: Props) {
  const t = useT();
  const box = useRef<HTMLDivElement>(null);
  const search = useRef<HTMLInputElement>(null);
  const [onlyErrors, setOnlyErrors] = useState(false);
  const [query, setQuery] = useState("");
  const [copied, setCopied] = useState(false);
  /** Лог прокручен до конца. Если человек отмотал вверх и читает — не дёргаем его вниз. */
  const atBottom = useRef(true);

  const errors = useMemo(() => entries.filter(isError).length, [entries]);
  const found = useMemo(() => {
    const wanted = query.trim().toLowerCase();
    if (!onlyErrors && !wanted) return entries;
    return entries.filter(
      (entry) =>
        (!onlyErrors || isError(entry)) &&
        (!wanted || textOf(entry, t).toLowerCase().includes(wanted)),
    );
  }, [entries, onlyErrors, query, t]);
  const visible = found.length > RENDER_LIMIT ? found.slice(-RENDER_LIMIT) : found;

  // До отрисовки, а не после: иначе новая строка на кадр мелькает ниже видимой области.
  useLayoutEffect(() => {
    const element = box.current;
    if (element && atBottom.current) element.scrollTop = element.scrollHeight;
  }, [found]);

  // Ctrl+F — поиск по логу, если лог сейчас на экране (свёрнутый — нулевой высоты).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.code !== "KeyF" || !(event.ctrlKey || event.metaKey)) return;
      if (box.current?.clientHeight) search.current?.select();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), COPIED_MS);
    return () => window.clearTimeout(timer);
  }, [copied]);

  /** Копируется то, что отобрано, и целиком — а не только видимый хвост. */
  async function copy() {
    setCopied(await copyText(found.map((entry) => textOf(entry, t)).join("\n")));
  }

  return (
    <div className="log-panel">
      {entries.length > 0 && (
        <div className="log-tools">
          <button
            type="button"
            className={onlyErrors ? "log-tool active" : "log-tool"}
            aria-pressed={onlyErrors}
            disabled={errors === 0 && !onlyErrors}
            onClick={() => setOnlyErrors((only) => !only)}
          >
            {t("log.errors", { count: errors })}
          </button>
          <input
            ref={search}
            className="log-search"
            value={query}
            placeholder={t("log.search")}
            aria-label={t("log.search")}
            spellCheck={false}
            onChange={(event) => setQuery(event.currentTarget.value)}
            onKeyDown={(event) => event.key === "Escape" && setQuery("")}
          />
          <button
            type="button"
            className="log-tool"
            disabled={found.length === 0}
            onClick={copy}
          >
            {t(copied ? "log.copied" : "log.copy")}
          </button>
        </div>
      )}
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
          <span className="log-empty">{t(entries.length > 0 ? "log.nothing" : "log.empty")}</span>
        ) : (
          visible.map((entry) => <LogRow key={entry.seq} entry={entry} t={t} />)
        )}
      </div>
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
