import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  asAppError,
  createInstance,
  getSettings,
  launchInstance,
  listInstances,
  onLaunchLog,
  onLaunchStatus,
  saveSettings,
  type AppError,
  type Instance,
  type Settings,
  type Status,
} from "./api";
import { CardsLayout } from "./components/CardsLayout";
import { CreateDialog } from "./components/CreateDialog";
import { CloseIcon } from "./components/icons";
import { ListLayout } from "./components/ListLayout";
import { shouldLog, type LogEntry } from "./components/LogPanel";
import { Rail, type Page } from "./components/Rail";
import { SettingsPage } from "./components/SettingsPage";
import { Splash } from "./components/Splash";
import { I18nContext, describeError, resolveLanguage, translator } from "./i18n";
import "./App.css";

// Игра умеет писать в лог тысячами строк; держим в памяти только хвост.
const MAX_LOG_LINES = 2000;

/** Пока настройки не прочитаны (или не читаются) — работаем со значениями по умолчанию. */
const DEFAULT_SETTINGS: Settings = { language: "auto", layout: "cards", startupAnimation: true };

/** Человек попросил систему поменьше анимаций — заставку не показываем вовсе. */
const REDUCED_MOTION = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

function App() {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  /** Что уже загрузилось при старте (успешно или нет) — для заставки. */
  const [loaded, setLoaded] = useState({ settings: false, instances: false });
  const [splashDone, setSplashDone] = useState(false);
  const [page, setPage] = useState<Page>("instances");
  const [creating, setCreating] = useState(false);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  /** Последний статус запуска каждого инстанса — из него видно, готовится он, играет или упал. */
  const [statuses, setStatuses] = useState<Record<string, Status>>({});
  const [error, setError] = useState<AppError | null>(null);
  const nextSeq = useRef(0);

  const language = resolveLanguage(settings.language);
  const t = useMemo(() => translator(language), [language]);
  const selected = instances.find((instance) => instance.id === selectedId) ?? null;
  const selectedLog = useMemo(
    () => log.filter((entry) => entry.instanceId === selectedId),
    [log, selectedId],
  );

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  useEffect(() => {
    getSettings()
      .then(setSettings)
      .catch((err) => setError(asAppError(err)))
      .finally(() => setLoaded((current) => ({ ...current, settings: true })));
    listInstances()
      .then((list) => {
        setInstances(list);
        setSelectedId((current) => current ?? list[0]?.id ?? null);
      })
      .catch((err) => setError(asAppError(err)))
      .finally(() => setLoaded((current) => ({ ...current, instances: true })));
  }, []);

  // Пока настройки не прочитаны, заставка закрывает окно: иначе при выключенной анимации
  // на долю секунды мелькнул бы интерфейс на языке по умолчанию.
  const showSplash =
    !splashDone && (!loaded.settings || (settings.startupAnimation && !REDUCED_MOTION));
  const finishSplash = useCallback(() => setSplashDone(true), []);
  const ready = loaded.settings && loaded.instances;
  const bootLines = [
    loaded.settings && t("boot.settings"),
    loaded.instances && t("boot.instances", { count: instances.length }),
    ready && t("boot.ready"),
  ].filter((line): line is string => typeof line === "string");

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

  async function handleSettings(next: Settings) {
    const previous = settings;
    setSettings(next); // сразу показываем выбранное, не дожидаясь записи на диск
    try {
      setSettings(await saveSettings(next));
    } catch (err) {
      setSettings(previous);
      setError(asAppError(err));
    }
  }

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

  async function handlePlay(id: string) {
    setSelectedId(id);
    try {
      await launchInstance(id);
      setError(null);
    } catch (err) {
      // Подготовка сорвалась: последний статус («качаю…») больше не правда.
      setStatuses(({ [id]: _failed, ...rest }) => rest);
      setError(asAppError(err));
    }
  }

  const layoutProps = {
    instances,
    statuses,
    selected,
    log: selectedLog,
    onSelect: setSelectedId,
    onPlay: handlePlay,
    onNew: () => setCreating(true),
  };

  return (
    <I18nContext.Provider value={t}>
      <div className="app">
        <Rail page={page} onNavigate={setPage} />

        <main className="main">
          {error && (
            <div className="toast" role="alert">
              <span className="toast-sign" aria-hidden="true">
                ✗
              </span>
              <span className="toast-text">{describeError(error, t)}</span>
              <button
                type="button"
                className="icon-button"
                onClick={() => setError(null)}
                aria-label={t("error.dismiss")}
                title={t("error.dismiss")}
              >
                <CloseIcon size={14} />
              </button>
            </div>
          )}

          {page === "settings" ? (
            <SettingsPage settings={settings} onChange={handleSettings} />
          ) : settings.layout === "list" ? (
            <ListLayout {...layoutProps} />
          ) : (
            <CardsLayout {...layoutProps} />
          )}
        </main>

        {creating && <CreateDialog onClose={() => setCreating(false)} onCreate={handleCreate} />}
        {showSplash && <Splash ready={ready} lines={bootLines} onDone={finishSplash} />}
      </div>
    </I18nContext.Provider>
  );
}

export default App;
