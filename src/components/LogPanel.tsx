import { useEffect, useRef } from "react";
import type { LogLine } from "../api";

export interface LogEntry extends LogLine {
  /** Порядковый номер строки — нужен React как стабильный key. */
  seq: number;
}

interface Props {
  entries: LogEntry[];
}

export function LogPanel({ entries }: Props) {
  const box = useRef<HTMLDivElement>(null);

  // Новая строка — прокручиваем лог вниз.
  useEffect(() => {
    const element = box.current;
    if (element) element.scrollTop = element.scrollHeight;
  }, [entries]);

  return (
    <div className="log" ref={box} role="log">
      {entries.length === 0 ? (
        <span className="log-empty">Лог пуст. Нажми «Играть».</span>
      ) : (
        entries.map((entry) => (
          // Префикс `level-`: голое `error` уже занято плашкой ошибки в App.css.
          <div
            key={entry.seq}
            className={`log-line ${entry.stream} ${entry.level ? `level-${entry.level}` : ""}`}
          >
            {entry.line}
          </div>
        ))
      )}
    </div>
  );
}
