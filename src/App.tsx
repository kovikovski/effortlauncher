import { useEffect, useMemo, useRef, useState } from "react";
import {
  asAppError,
  createInstance,
  getSettings,
  launchInstance,
  listInstances,
  onLaunchLog,
  onLaunchStatus,
  type AppError,
  type Instance,
  type Settings,
  type Status,
} from "./api";
import { CreateInstanceForm } from "./components/CreateInstanceForm";
import { InstanceList } from "./components/InstanceList";
import { LogPanel, shouldLog, type LogEntry } from "./components/LogPanel";
import { I18nContext, describeError, describeStatus, resolveLanguage, translator } from "./i18n";
import "./App.css";

// Игра умеет писать в лог тысячами строк; держим в памяти только хвост.
const MAX_LOG_LINES = 2000;

/** Пока настройки не прочитаны (или не читаются) — работаем со значениями по умолчанию. */
const DEFAULT_SETTINGS: Settings = { language: "auto", layout: "cards", startupAnimation: true };

function App() {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  /** Последний статус запуска каждого инстанса — отсюда текущий процент загрузки. */
  const [statuses, setStatuses] = useState<Record<string, Status>>({});
  const [error, setError] = useState<AppError | null>(null);
  const nextSeq = useRef(0);

  const language = resolveLanguage(settings.language);
  const t = useMemo(() => translator(language), [language]);
  const selected = instances.find((instance) => instance.id === selectedId) ?? null;
  const selectedStatus = selected ? statuses[selected.id] : undefined;

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  useEffect(() => {
    getSettings()
      .then(setSettings)
      .catch((err) => setError(asAppError(err)));
    listInstances()
      .then((loaded) => {
        setInstances(loaded);
        setSelectedId((current) => current ?? loaded[0]?.id ?? null);
      })
      .catch((err) => setError(asAppError(err)));
  }, []);

  useEffect(() => {
    // Подписка асинхронная, а эффект могут снять раньше, чем она оформится
    // (в dev-режиме React нарочно запускает эффекты дважды) — отсюда флаг cancelled.
    let cancelled = false;
    const unlisten: (() => void)[] = [];
    const append = (entry: LogEntry) =>
      setLog((current) => [...current, entry].slice(-MAX_LOG_LINES));

    Promise.all([
      onLaunchStatus(({ instanceId, status }) => {
        setStatuses((current) => ({ ...current, [instanceId]: status }));
        if (shouldLog(status)) {
          append({ seq: nextSeq.current++, instanceId, source: "status", status });
        }
      }),
      onLaunchLog((line) => append({ seq: nextSeq.current++, source: "output", ...line })),
    ])
      .then((stops) => {
        if (cancelled) stops.forEach((stop) => stop());
        else unlisten.push(...stops);
      })
      .catch((err) => setError(asAppError(err)));

    return () => {
      cancelled = true;
      unlisten.forEach((stop) => stop());
    };
  }, []);

  async function handleCreate(name: string, mcVersion: string): Promise<boolean> {
    try {
      const created = await createInstance(name, mcVersion);
      setInstances((current) => [...current, created]);
      setSelectedId(created.id);
      setError(null);
      return true;
    } catch (err) {
      setError(asAppError(err));
      return false;
    }
  }

  async function handlePlay() {
    if (!selected) return;
    try {
      await launchInstance(selected.id);
      setError(null);
    } catch (err) {
      setError(asAppError(err));
    }
  }

  return (
    <I18nContext.Provider value={t}>
      <div className="app">
        <aside className="sidebar">
          <h1>effortlauncher</h1>
          <InstanceList instances={instances} selectedId={selectedId} onSelect={setSelectedId} />
          <CreateInstanceForm onCreate={handleCreate} />
        </aside>

        <main className="main">
          <header className="main-header">
            <div>
              <h2>{selected ? selected.name : t("instances.noneSelected")}</h2>
              {selected && (
                <p className="subtitle">
                  {t("instances.minecraft", { version: selected.mcVersion })}
                  {selectedStatus?.kind === "downloading" &&
                    ` · ${describeStatus(selectedStatus, t)}`}
                </p>
              )}
            </div>
            <button type="button" className="play" disabled={!selected} onClick={handlePlay}>
              {t("instances.play")}
            </button>
          </header>

          {error && (
            <p className="error" role="alert">
              {describeError(error, t)}
            </p>
          )}

          <LogPanel entries={log} />
        </main>
      </div>
    </I18nContext.Provider>
  );
}

export default App;
