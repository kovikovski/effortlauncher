import { useEffect, useRef, useState } from "react";
import {
  cancelLaunch,
  createInstance,
  deleteInstance,
  errorText,
  launchInstance,
  listInstances,
  listVersions,
  onLaunchLog,
  onLaunchProgress,
  openInstanceFolder,
  updateInstance,
  type Instance,
  type InstanceEdit,
  type LaunchProgress,
  type VersionManifest,
} from "./api";
import { CreateInstanceForm } from "./components/CreateInstanceForm";
import { InstanceHeader } from "./components/InstanceHeader";
import { InstanceList } from "./components/InstanceList";
import { LogPanel, type LogEntry } from "./components/LogPanel";
import "./App.css";

// Игра умеет писать в лог тысячами строк; держим в памяти только хвост.
const MAX_LOG_LINES = 2000;
// Под этим именем WebView между запусками помнит, какой инстанс был выбран.
const SELECTED_KEY = "selectedInstance";

function App() {
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [versions, setVersions] = useState<VersionManifest | null>(null);
  const [versionsError, setVersionsError] = useState<string | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  // Пока идёт подготовка к запуску (скачивание файлов), кнопка «Играть» выключена.
  const [launching, setLaunching] = useState(false);
  const [progress, setProgress] = useState<LaunchProgress | null>(null);
  const nextSeq = useRef(0);

  const selected = instances.find((instance) => instance.id === selectedId) ?? null;

  useEffect(() => {
    listInstances()
      .then((loaded) => {
        setInstances(loaded);
        // Открываем тот инстанс, что был выбран в прошлый раз (если он ещё существует).
        const remembered = localStorage.getItem(SELECTED_KEY);
        const initial = loaded.find((item) => item.id === remembered) ?? loaded[0];
        setSelectedId((current) => current ?? initial?.id ?? null);
      })
      .catch((err) => setError(errorText(err)));
  }, []);

  function loadVersions() {
    setVersionsError(null);
    listVersions()
      .then(setVersions)
      .catch((err) => setVersionsError(errorText(err)));
  }

  useEffect(loadVersions, []);

  useEffect(() => {
    if (selectedId) localStorage.setItem(SELECTED_KEY, selectedId);
  }, [selectedId]);

  useEffect(() => {
    // Подписка асинхронная, а эффект могут снять раньше, чем она оформится
    // (в dev-режиме React нарочно запускает эффекты дважды) — отсюда флаг cancelled.
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;

    onLaunchLog((line) => {
      const entry = { ...line, seq: nextSeq.current++ };
      setLog((current) => [...current, entry].slice(-MAX_LOG_LINES));
    })
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch((err) => setError(errorText(err)));

    onLaunchProgress(setProgress)
      .then((stop) => {
        if (cancelled) stop();
        else unlistenProgress = stop;
      })
      .catch((err) => setError(errorText(err)));

    return () => {
      cancelled = true;
      unlisten?.();
      unlistenProgress?.();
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
      setError(errorText(err));
      return false;
    }
  }

  async function handleUpdate(edit: InstanceEdit): Promise<boolean> {
    if (!selected) return false;
    try {
      const updated = await updateInstance(selected.id, edit);
      setInstances((current) => current.map((item) => (item.id === updated.id ? updated : item)));
      setError(null);
      return true;
    } catch (err) {
      setError(errorText(err));
      return false;
    }
  }

  async function handleDelete(): Promise<boolean> {
    if (!selected) return false;
    try {
      await deleteInstance(selected.id);
      const rest = instances.filter((item) => item.id !== selected.id);
      setInstances(rest);
      // Выбор переходит на первый из оставшихся, чтобы правая часть не пустела зря.
      setSelectedId(rest[0]?.id ?? null);
      setError(null);
      return true;
    } catch (err) {
      setError(errorText(err));
      return false;
    }
  }

  async function handleOpenFolder() {
    if (!selected) return;
    try {
      await openInstanceFolder(selected.id);
      setError(null);
    } catch (err) {
      setError(errorText(err));
    }
  }

  function handleCancel() {
    // Ответа не ждём: скачивание остановится само, и handlePlay дойдёт до своего finally.
    cancelLaunch().catch((err) => setError(errorText(err)));
  }

  async function handlePlay() {
    if (!selected || launching) return;
    setLaunching(true);
    try {
      await launchInstance(selected.id);
      setError(null);
    } catch (err) {
      setError(errorText(err));
    } finally {
      setLaunching(false);
      setProgress(null);
    }
  }

  return (
    <div className="app">
      <aside className="sidebar">
        <h1>effortlauncher</h1>
        <InstanceList instances={instances} selectedId={selectedId} onSelect={setSelectedId} />
        <CreateInstanceForm
          versions={versions}
          versionsError={versionsError}
          onRetryVersions={loadVersions}
          onCreate={handleCreate}
        />
      </aside>

      <main className="main">
        {selected ? (
          // key: при переключении инстанса шапка создаётся заново и забывает
          // незаконченное редактирование предыдущего.
          <InstanceHeader
            key={selected.id}
            instance={selected}
            versions={versions}
            versionsError={versionsError}
            onRetryVersions={loadVersions}
            launching={launching}
            onPlay={handlePlay}
            onCancel={handleCancel}
            onOpenFolder={handleOpenFolder}
            onUpdate={handleUpdate}
            onDelete={handleDelete}
          />
        ) : (
          <header className="main-header">
            <h2>Инстанс не выбран</h2>
          </header>
        )}

        {error && (
          <p className="error" role="alert">
            <span>{error}</span>
            <button type="button" aria-label="Скрыть ошибку" onClick={() => setError(null)}>
              ×
            </button>
          </p>
        )}

        {launching && (
          <div className="progress">
            {/* Без value полоса «бегает»: идёт проверка файлов, и сколько качать, ещё не известно. */}
            <progress value={progress?.done} max={progress?.total} />
            <span className="subtitle">
              {progress ? `Скачано ${progress.done} из ${progress.total}` : "Проверяю файлы…"}
            </span>
          </div>
        )}

        <div className="log-toolbar">
          <span className="subtitle">Лог</span>
          <button type="button" className="btn" disabled={log.length === 0} onClick={() => setLog([])}>
            Очистить
          </button>
        </div>
        <LogPanel entries={log} />
      </main>
    </div>
  );
}

export default App;
