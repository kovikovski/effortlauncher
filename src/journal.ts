import { useMemo, useSyncExternalStore } from "react";
import type { LogEntry } from "./components/LogPanel";

// Поток JVM не затрагивает дерево React, пока журнал не открыт.
const empty: LogEntry[] = [];
export function createJournal(limit: number) {
  let entries = empty;
  const listeners = new Set<() => void>();
  function update(next: LogEntry[]) {
    entries = next;
    for (const notify of listeners) notify();
  }
  return {
    subscribe(notify: () => void) {
      listeners.add(notify);
      return () => {
        listeners.delete(notify);
      };
    },
    read: () => entries,
    append(lines: LogEntry[]) {
      update(entries.concat(lines).slice(-limit));
    },
    clear(id: string) {
      update(entries.filter((e) => e.instanceId !== id));
    },
  };
}
export type Journal = ReturnType<typeof createJournal>;
const ignore = () => () => {};
const none = () => empty;
export function useJournal(journal: Journal, id: string | null, active: boolean) {
  const lines = useSyncExternalStore(
    active ? journal.subscribe : ignore,
    active ? journal.read : none,
  );
  return useMemo(() => lines.filter((line) => line.instanceId === id), [id, lines]);
}
