import { useRefraction } from "./refraction";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  asAppError,
  clearBackground,
  createInstance,
  deleteInstance,
  duplicateInstance,
  getSettings,
  launchInstance,
  listInstances,
  stopInstance,
  onLaunchLog,
  onLaunchStatus,
  onLaunchCrash,
  openInstanceFolder,
  saveSettings,
  setBackground,
  setInstanceMemory,
  updateInstance,
  type AppError,
  type ContentKind,
  type Instance,
  type Loader,
  type Settings,
  type Status,
  type CrashReport,
} from "./api";
import {
  DEFAULT_APPEARANCE,
  SPEED,
  applyAppearance,
  applyScale,
  useBackdrop,
  useBackgroundUrl,
} from "./appearance";
import { AccountPage } from "./components/AccountPage";
import { CardsLayout } from "./components/CardsLayout";
import { CompactLayout } from "./components/CompactLayout";
import { ConfirmDialog, CreateDialog } from "./components/CreateDialog";
import { CrashContext, CrashDialog } from "./components/CrashDialog";
import { CloseIcon } from "./components/icons";
import { InstanceMenu, type InstanceAction, type MenuAnchor } from "./components/InstanceMenu";
import { FocusLayout } from "./components/FocusLayout";
import { ListLayout } from "./components/ListLayout";
import { ModsPage } from "./components/ModsPage";
import { PacksPage } from "./components/PacksPage";
import { Player } from "./components/Player";
import { shouldLog, type LogEntry } from "./components/LogPanel";
import { PageStack, SWIPE_MS } from "./components/PageStack";
import { Rail, RAIL_PAGES, type Page } from "./components/Rail";
import { SettingsPage, type SettingsTab } from "./components/SettingsPage";
import { Splash } from "./components/Splash";
import { I18nContext, describeError, resolveLanguage, translator } from "./i18n";
import { QuietContext, useQuietMode } from "./quiet";
import { isBusy, runState } from "./runState";
import "./App.css";
import "@fontsource-variable/manrope";
import lake from "../raw/gen/lake.png";
import "./glass.css";

// Игра умеет писать в лог тысячами строк; держим в памяти только хвост.
const MAX_LOG_LINES = 2000;
/** Как часто новые строки лога попадают на экран: 20 раз в секунду глазу хватает. */
const FLUSH_MS = 50;
/** …а в тихом режиме (играют, лаунчер в стороне) — раз в секунду: его никто не читает. */
const QUIET_FLUSH_MS = 1000;

/** Пока настройки не прочитаны (или не читаются) — работаем со значениями по умолчанию. */
const DEFAULT_SETTINGS: Settings = {
  language: "auto",
  layout: "focus",
  startupAnimation: false,
  appearance: DEFAULT_APPEARANCE,
  java: { memoryMb: 2048, path: null, jvmArgs: "", autoTune: true },
  tidyGameFolder: true,
};

/** Ползунок шлёт десятки изменений в секунду — на диск пишем, когда его отпустили. */
const SAVE_DELAY_MS = 300;

/** Человек попросил систему поменьше анимаций — заставку не показываем вовсе. */
const REDUCED_MOTION = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Сборка, в которую играли последней, — её и показываем при старте; иначе первая. */
function lastPlayed(instances: Instance[]): Instance | undefined {
  return instances.reduce<Instance | undefined>(
    (best, item) => ((item.lastPlayed ?? 0) > (best?.lastPlayed ?? 0) ? item : best),
    instances[0],
  );
}

function App() {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  /** Последние настройки, которые точно записались: к ним откатываемся при ошибке. */
  const savedSettings = useRef<Settings>(DEFAULT_SETTINGS);
  /**
   * Самые свежие настройки, в том числе ещё не отрисованные. Изменения применяются к ним,
   * а не к снимку с прошлой отрисовки: иначе два быстрых изменения подряд (или ползунок,
   * который шлёт их быстрее, чем React перерисовывает) затирали бы друг друга.
   */
  const latestSettings = useRef<Settings>(DEFAULT_SETTINGS);
  const saveTimer = useRef<number | undefined>(undefined);
  /** Что уже загрузилось при старте (успешно или нет) — для заставки. */
  const [loaded, setLoaded] = useState({ settings: false, instances: false });
  const [splashDone, setSplashDone] = useState(false);
  useEffect(() => {
    if (loaded.settings && !settings.startupAnimation) setSplashDone(true);
  }, [loaded.settings, settings.startupAnimation]);
  /** Номер «перезапуска» после крупной смены настроек: идёт ускоренная заставка. */
  const [relaunch, setRelaunch] = useState(0);
  const [page, setPage] = useState<Page>("play");
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("general");
  const [creating, setCreating] = useState(false);
  const [menu, setMenu] = useState<MenuAnchor | null>(null);
  /** Инстанс, который сейчас меняют или собираются удалить (открыто окно). */
  const [editing, setEditing] = useState<Instance | null>(null);
  /** «Добавить из каталога» со страницы «сборки»: в какую сборку и что искать. */
  const [browse, setBrowse] = useState<{ id: string; kind: ContentKind } | null>(null);
  const [deleting, setDeleting] = useState<Instance | null>(null);
  const [instances, setInstances] = useState<Instance[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [log, setLog] = useState<LogEntry[]>([]);
  /** Последний статус запуска каждого инстанса — из него видно, готовится он, играет или упал. */
  const [statuses, setStatuses] = useState<Record<string, Status>>({});
  const [error, setError] = useState<AppError | null>(null);
  /** Разбор последнего падения каждой сборки; открытое окно разбора — чьё. */
  const [crashes, setCrashes] = useState<Record<string, CrashReport>>({});
  const [crashShown, setCrashShown] = useState<string | null>(null);
  const nextSeq = useRef(0);
  const quiet = useQuietMode(
    Object.values(statuses).some((status) => runState(status).kind === "running"),
  );
  /** Для обработчиков событий: они живут дольше одной отрисовки. */
  const flushMs = useRef(FLUSH_MS);
  flushMs.current = quiet ? QUIET_FLUSH_MS : FLUSH_MS;

  const language = resolveLanguage(settings.language);
  const t = useMemo(() => translator(language), [language]);
  const { appearance } = settings;
  const backgroundUrl = useBackgroundUrl(appearance.background) ?? lake;
  const backdrop = useBackdrop(
    backgroundUrl,
    appearance.backgroundBlur,
    appearance.backgroundDim,
    appearance.background?.toLowerCase().endsWith(".gif") ?? false,
  );
  useRefraction(
    backdrop?.dimmed ? backdrop.url : null,
    page === "play" && settings.layout === "focus" && instances.length > 0 && loaded.settings,
    appearance.glow,
    selectedId,
  );
  const selected = instances.find((instance) => instance.id === selectedId) ?? null;
  const selectedLog = useMemo(
    () => log.filter((entry) => entry.instanceId === selectedId),
    [log, selectedId],
  );

  useEffect(() => {
    document.documentElement.lang = language;
  }, [language]);

  // Оформление — переменные CSS и атрибуты на корне документа: их видят все стили сразу.
  useEffect(() => applyAppearance(appearance), [appearance]);
  useEffect(() => applyScale(appearance.scale), [appearance.scale]);

  useEffect(() => {
    getSettings()
      .then((loadedSettings) => {
        savedSettings.current = loadedSettings;
        showSettings(loadedSettings);
      })
      .catch((err) => setError(asAppError(err)))
      .finally(() => setLoaded((current) => ({ ...current, settings: true })));
    listInstances()
      .then((list) => {
        setInstances(list);
        setSelectedId((current) => current ?? lastPlayed(list)?.id ?? null);
      })
      .catch((err) => setError(asAppError(err)))
      .finally(() => setLoaded((current) => ({ ...current, instances: true })));
  }, []);

  // Пока настройки не прочитаны, заставка закрывает окно: иначе при выключенной анимации
  // на долю секунды мелькнул бы интерфейс на языке по умолчанию.
  // Заставка целиком держится на анимациях: если их выключили — её тоже нет.
  const showSplash =
    !splashDone &&
    loaded.settings &&
    settings.startupAnimation &&
    appearance.animations &&
    !REDUCED_MOTION;
  const finishSplash = useCallback(() => setSplashDone(true), []);
  const finishRelaunch = useCallback(() => setRelaunch(0), []);

  /**
   * Крупная смена настроек (подтверждённая в окне «точно?»): лаунчер «перезапускается» —
   * ускоренная заставка закрывает окно, а под ней интерфейс уже меняется. Без анимаций
   * (выключены в лаунчере, заставке или в системе) — просто меняется.
   */
  function relaunchWith(apply: () => void) {
    const current = latestSettings.current;
    if (current.startupAnimation && current.appearance.animations && !REDUCED_MOTION) {
      setRelaunch((count) => count + 1);
    }
    apply();
  }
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

    // Игра пишет десятки строк в секунду. Если отдавать React каждую по отдельности,
    // каждая перерисует всё окно — поэтому копим и отдаём пачкой раз в FLUSH_MS.
    let pendingLog: LogEntry[] = [];
    let pendingStatuses: Record<string, Status> = {};
    let timer: number | undefined;
    const flush = () => {
      timer = undefined;
      const lines = pendingLog;
      const changed = pendingStatuses;
      pendingLog = [];
      pendingStatuses = {};
      if (lines.length > 0) setLog((current) => [...current, ...lines].slice(-MAX_LOG_LINES));
      if (Object.keys(changed).length > 0) setStatuses((current) => ({ ...current, ...changed }));
    };
    const push = (entry: LogEntry) => {
      pendingLog.push(entry);
      // Окно свёрнуто, а игра всё пишет: копилка не должна расти бесконечно.
      if (pendingLog.length > MAX_LOG_LINES * 2) pendingLog = pendingLog.slice(-MAX_LOG_LINES);
      timer ??= window.setTimeout(flush, flushMs.current);
    };

    Promise.all([
      onLaunchStatus(({ instanceId, status }) => {
        pendingStatuses[instanceId] = status;
        if (shouldLog(status)) {
          push({ seq: nextSeq.current++, instanceId, source: "status", status });
        } else {
          timer ??= window.setTimeout(flush, flushMs.current);
        }
        // К этому моменту бэкенд уже записал в сборку время запуска или сколько сыграно.
        if (status.kind === "started" || status.kind === "exited" || status.kind === "lost") {
          listInstances()
            .then((list) => !cancelled && setInstances(list))
            .catch((err) => console.error("сборки не перечитались", err));
        }
      }),
      onLaunchLog((line) => push({ seq: nextSeq.current++, source: "output", ...line })),
      // Игра упала — разбор приходит раньше статуса «упала»: окно открывается сразу.
      onLaunchCrash(({ instanceId, report }) => {
        setCrashes((current) => ({ ...current, [instanceId]: report }));
        setCrashShown(instanceId);
      }),
    ])
      .then((stops) => {
        if (cancelled) stops.forEach((stop) => stop());
        else unlisten.push(...stops);
      })
      .catch((err) => setError(asAppError(err)));

    return () => {
      cancelled = true;
      unlisten.forEach((stop) => stop());
      window.clearTimeout(timer);
    };
  }, []);

  // Ctrl+1…5 — разделы по порядку на панели, Ctrl+N — новая сборка, Esc убирает ошибку.
  // По физической клавише (code): с русской раскладкой N — это «т».
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (document.querySelector("[role=dialog], [role=menu]")) return;
      if (event.key === "Escape") setError(null);
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      const target = RAIL_PAGES[Number(/^Digit(\d)$/.exec(event.code)?.[1]) - 1];
      if (target) {
        event.preventDefault();
        setBrowse(null);
        setPage(target);
      } else if (event.code === "KeyN") {
        event.preventDefault();
        setCreating(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function showSettings(next: Settings) {
    latestSettings.current = next;
    setSettings(next);
  }

  /** Показываем выбранное сразу, а записываем чуть позже — одним разом за серию изменений. */
  function handleSettings(update: (current: Settings) => Settings) {
    showSettings(update(latestSettings.current));
    window.clearTimeout(saveTimer.current);
    saveTimer.current = window.setTimeout(() => {
      saveSettings(latestSettings.current)
        .then((saved) => {
          savedSettings.current = saved;
        })
        .catch((err) => {
          showSettings(savedSettings.current);
          setError(asAppError(err));
        });
    }, SAVE_DELAY_MS);
  }

  /** Картинку фона бэкенд меняет сам и возвращает настройки целиком. */
  async function changeBackground(change: () => Promise<Settings>) {
    try {
      const saved = await change();
      savedSettings.current = saved;
      // Остальное берём из того, что видно на экране: вдруг там ещё не записанный выбор.
      const current = latestSettings.current;
      showSettings({
        ...current,
        appearance: { ...current.appearance, background: saved.appearance.background },
      });
      setError(null);
    } catch (err) {
      setError(asAppError(err));
    }
  }

  async function handleCreate(name: string, mcVersion: string, loader: Loader): Promise<boolean> {
    try {
      const created = await createInstance(name, mcVersion, loader);
      setInstances((current) => [...current, created]);
      setSelectedId(created.id);
      setError(null);
      return true;
    } catch (err) {
      setError(asAppError(err));
      return false;
    }
  }

  async function handleEdit(
    id: string,
    name: string,
    mcVersion: string,
    loader: Loader,
  ): Promise<boolean> {
    try {
      const updated = await updateInstance(id, name, mcVersion, loader);
      setInstances((current) =>
        current.map((instance) => (instance.id === id ? updated : instance)),
      );
      setError(null);
      return true;
    } catch (err) {
      setError(asAppError(err));
      return false;
    }
  }

  async function handleDuplicate(instance: Instance) {
    // Название копии укладываем в 64 символа: длиннее бэкенд не примет.
    const suffix = t("instances.copyName", { name: "" });
    const name = t("instances.copyName", { name: instance.name.slice(0, 64 - suffix.length) });
    try {
      const copy = await duplicateInstance(instance.id, name);
      // Копия встаёт сразу за оригиналом — так её видно рядом.
      setInstances((current) => {
        const at = current.findIndex((item) => item.id === instance.id);
        return [...current.slice(0, at + 1), copy, ...current.slice(at + 1)];
      });
      setSelectedId(copy.id);
      setError(null);
    } catch (err) {
      setError(asAppError(err));
    }
  }

  async function handleDelete(instance: Instance) {
    try {
      await deleteInstance(instance.id);
      const at = instances.findIndex((item) => item.id === instance.id);
      const rest = instances.filter((item) => item.id !== instance.id);
      setInstances((current) => current.filter((item) => item.id !== instance.id));
      // Выбор переходит на соседа, а не пропадает.
      setSelectedId((selected) =>
        selected === instance.id ? (rest[Math.min(at, rest.length - 1)]?.id ?? null) : selected,
      );
      setStatuses(({ [instance.id]: _deleted, ...rest }) => rest);
      setLog((current) => current.filter((entry) => entry.instanceId !== instance.id));
      setError(null);
    } catch (err) {
      setError(asAppError(err));
    }
  }

  /** Бэкенд вернул сборку с новыми названием, описанием или картинкой. */
  function replaceInstance(updated: Instance) {
    setInstances((current) => current.map((item) => (item.id === updated.id ? updated : item)));
  }

  function handleAction(id: string, action: InstanceAction) {
    const instance = instances.find((item) => item.id === id);
    if (!instance) return;
    if (action === "edit") setEditing(instance);
    else if (action === "delete") setDeleting(instance);
    else if (action === "duplicate") void handleDuplicate(instance);
    else openInstanceFolder(id).catch((err) => setError(asAppError(err)));
  }

  function openMenu(id: string, x: number, y: number, toggle = false) {
    setMenu((current) => (toggle && current?.id === id ? null : { id, x, y }));
  }

  const closeMenu = useCallback(() => setMenu(null), []);
  const showError = useCallback((err: AppError) => setError(err), []);

  /** Для «почему?» у состояния упавшей сборки. */
  const crashContext = useMemo(
    () => ({
      has: (id: string) => id in crashes,
      open: (id: string) => setCrashShown(id),
    }),
    [crashes],
  );

  const launching = useRef(new Set<string>());
  async function handlePlay(id: string) {
    if (launching.current.has(id) || isBusy(runState(statuses[id]))) return;
    launching.current.add(id);
    setSelectedId(id);
    // Новый запуск — старый разбор падения больше не про него.
    setCrashes(({ [id]: _old, ...rest }) => rest);
    // Отвечаем на нажатие сразу: первый статус бэкенд пришлёт только после проверки
    // аккаунта, а хранилище паролей системы иногда думает секунды.
    const version = instances.find((item) => item.id === id)?.mcVersion ?? "";
    setStatuses((current) => ({ ...current, [id]: { kind: "preparing", version, demo: false } }));
    try {
      await launchInstance(id);
      setError(null);
    } catch (err) {
      // Подготовка сорвалась: последний статус («качаю…») больше не правда.
      setStatuses(({ [id]: _failed, ...rest }) => rest);
      const failure = asAppError(err);
      if (failure.kind === "notSignedIn") setPage("account");
      setError(failure);
    } finally {
      launching.current.delete(id);
    }
  }

  function renderPage(shown: Page) {
    switch (shown) {
      case "account":
        return (
          <AccountPage
            onLogin={() => {
              setError(null);
              setPage("play");
            }}
          />
        );
      case "mods":
        return (
          <ModsPage
            instances={instances}
            selectedId={browse?.id ?? selectedId}
            initialKind={browse?.kind}
            onSelect={setSelectedId}
            busyIds={instances
              .filter((item) => isBusy(runState(statuses[item.id])))
              .map((item) => item.id)}
            onError={showError}
          />
        );
      case "packs":
        return (
          <PacksPage
            instances={instances}
            selectedId={selectedId}
            onSelect={setSelectedId}
            busyIds={instances
              .filter((item) => isBusy(runState(statuses[item.id])))
              .map((item) => item.id)}
            onInstanceChange={replaceInstance}
            onEdit={setEditing}
            onOpenFolder={(instance) => handleAction(instance.id, "folder")}
            onBrowse={(instance, kind) => {
              setBrowse({ id: instance.id, kind });
              setPage("mods");
            }}
            onError={showError}
          />
        );
      case "settings":
        return (
          <SettingsPage
            settings={settings}
            onChange={handleSettings}
            tab={settingsTab}
            onTab={setSettingsTab}
            backgroundUrl={backgroundUrl}
            onPickBackground={(file) => changeBackground(() => setBackground(file))}
            onClearBackground={() => changeBackground(clearBackground)}
            onRelaunch={relaunchWith}
            onResetAppearance={() =>
              // Картинку фона не трогаем: для неё есть своя кнопка «убрать».
              handleSettings((current) => ({
                ...current,
                appearance: { ...DEFAULT_APPEARANCE, background: current.appearance.background },
              }))
            }
            instance={selected}
            instancesKey={instances.map((item) => `${item.id}:${item.mcVersion}`).join()}
            onError={showError}
          />
        );
      case "play":
        if (!ready) return null;
        switch (settings.layout) {
          case "list":
            return <ListLayout {...layoutProps} />;
          case "compact":
            return <CompactLayout {...layoutProps} />;
          case "focus":
            return <FocusLayout {...layoutProps} />;
          case "cards":
            return <CardsLayout {...layoutProps} />;
        }
    }
  }

  function handleStop(id: string) {
    stopInstance(id).catch((err) => setError(asAppError(err)));
  }

  const layoutProps = {
    instances,
    statuses,
    selected,
    log: selectedLog,
    onSelect: setSelectedId,
    onPlay: handlePlay,
    onStop: handleStop,
    onNew: () => setCreating(true),
    onMenu: openMenu,
    onFolder: (id: string) => handleAction(id, "folder"),
    onPacks: () => setPage("packs"),
    onWallpaper: (file: File) => changeBackground(() => setBackground(file)),
    memory: settings.java.memoryMb,
  };

  return (
    <I18nContext.Provider value={t}>
      <QuietContext.Provider value={quiet}>
        <CrashContext.Provider value={crashContext}>
          {backdrop && (
            // Картинка под интерфейсом — обычно уже затемнённая и размытая (useBackdrop).
            // Пока она готовится (и у живого GIF) затемнение — отдельным слоем.
            <>
              <div className="backdrop" style={{ backgroundImage: `url(${backdrop.url})` }} />
              {!backdrop.dimmed && (
                <div className="backdrop-dim" style={{ opacity: appearance.backgroundDim / 100 }} />
              )}
            </>
          )}

          <div
            className="app has-backdrop"
            data-scene={page === "play" && settings.layout === "focus"}
          >
            <Rail
              page={page}
              variant={appearance.railStyle}
              onNavigate={(next) => {
                // Пришли в «моды» с панели, а не из «сборки» — каталог как обычно.
                setBrowse(null);
                setPage(next);
              }}
            />

            <main className="main">
              {/* Островок — у самого края окна, поэтому раньше ошибок. */}
              {appearance.showPlayer && appearance.playerPlace === "top" && (
                <Player
                  place="top"
                  visualizer={appearance.visualizer}
                  autoHide={appearance.playerAutoHide}
                />
              )}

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

              <PageStack
                page={page}
                animate={appearance.animations && !REDUCED_MOTION}
                duration={SWIPE_MS * SPEED[appearance.animationSpeed]}
                render={renderPage}
              />

              {appearance.showPlayer && appearance.playerPlace === "bottom" && (
                <Player
                  place="bottom"
                  visualizer={appearance.visualizer}
                  autoHide={appearance.playerAutoHide}
                />
              )}
            </main>

            {creating && (
              <CreateDialog onClose={() => setCreating(false)} onSubmit={handleCreate} />
            )}
            {editing && (
              <CreateDialog
                // Свежая версия из списка: картинка меняется, пока окно открыто.
                instance={instances.find((item) => item.id === editing.id) ?? editing}
                onClose={() => setEditing(null)}
                onSubmit={(name, mcVersion, loader) =>
                  handleEdit(editing.id, name, mcVersion, loader)
                }
                onIconChange={replaceInstance}
                sharedMemoryMb={settings.java.memoryMb}
                onMemoryChange={async (memoryMb) =>
                  replaceInstance(await setInstanceMemory(editing.id, memoryMb))
                }
                onError={showError}
              />
            )}
            {deleting && (
              <ConfirmDialog
                title={t("instances.deleteTitle")}
                text={t("instances.deleteText", { name: deleting.name })}
                confirmLabel={t("instances.deleteConfirm")}
                onConfirm={() => handleDelete(deleting)}
                onClose={() => setDeleting(null)}
              />
            )}
            {menu && (
              <InstanceMenu
                anchor={menu}
                busy={isBusy(runState(statuses[menu.id]))}
                onAction={(action) => handleAction(menu.id, action)}
                onClose={closeMenu}
              />
            )}
            {crashShown &&
              crashes[crashShown] &&
              instances.some((item) => item.id === crashShown) && (
                <CrashDialog
                  instance={instances.find((item) => item.id === crashShown)!}
                  report={crashes[crashShown]}
                  onOpenFolder={() =>
                    openInstanceFolder(crashShown).catch((err) => setError(asAppError(err)))
                  }
                  onOpenJava={() => {
                    setCrashShown(null);
                    setSettingsTab("java");
                    setPage("settings");
                  }}
                  onClose={() => setCrashShown(null)}
                />
              )}
            {showSplash && <Splash ready={ready} lines={bootLines} onDone={finishSplash} />}
            {relaunch > 0 && !showSplash && (
              <Splash key={relaunch} fast ready lines={bootLines} onDone={finishRelaunch} />
            )}
          </div>
        </CrashContext.Provider>
      </QuietContext.Provider>
    </I18nContext.Provider>
  );
}

export default App;
