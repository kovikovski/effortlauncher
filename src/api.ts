// Единственное место, где фронтенд разговаривает с бэкендом на Rust.
// Типы здесь повторяют структуры из src-tauri/src (Settings, Instance, VersionManifest,
// StatusEvent, LogLine, AppError) — менять их надо парой.

import { Channel, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

// --- Настройки лаунчера ---

/** `auto` — как в системе. */
export type LanguageSetting = "auto" | "ru" | "en";
export type Layout = "cards" | "list" | "compact" | "focus";

export interface Settings {
  language: LanguageSetting;
  layout: Layout;
  startupAnimation: boolean;
  appearance: Appearance;
  java: JavaSettings;
  /** Порядок в папке игры: служебное спрятано, старые логи чистятся. */
  tidyGameFolder: boolean;
}

/** Java для игры — общие для всех сборок. */
export interface JavaSettings {
  /** Память для игры, МБ (`-Xmx`), 512–65536. */
  memoryMb: number;
  /** Своя Java — путь к `java`/`javaw.exe`. `null` — от Mojang, под версию игры. */
  path: string | null;
  /** Дополнительные аргументы Java через пробел. */
  jvmArgs: string;
  /** Подстраивать Java под сборки с модами. */
  autoTune: boolean;
}

/** Вся оперативная память компьютера, МБ; `null` — система не сказала. */
export function systemMemory(): Promise<number | null> {
  return invoke("system_memory");
}

/** Проверяет свою Java: строка версии (`openjdk version "21.0.5" …`) или ошибка. */
export function checkJava(path: string): Promise<string> {
  return invoke("check_java", { path });
}

export interface Appearance {
  /** `#rrggbb`. */
  accent: string;
  /** Имя файла картинки фона; меняется только через setBackground / clearBackground. */
  background: string | null;
  /** Затемнение картинки, 0–90 %. */
  backgroundDim: number;
  /** Размытие картинки, 0–20 px. */
  backgroundBlur: number;
  /** Непрозрачность панелей поверх картинки фона, 40–100 %. */
  panelOpacity: number;
  font: Font;
  /** Масштаб интерфейса, 80–150 %. */
  scale: number;
  corners: Corners;
  railSide: RailSide;
  uiStyle: UiStyle;
  railStyle: RailStyle;
  /** Значки рядом с надписями: на вкладках настроек, кнопках. */
  icons: boolean;
  animations: boolean;
  pageAnimation: PageAnimation;
  animationSpeed: AnimationSpeed;
  glow: boolean;
  cursorBlink: boolean;
  /** Плеер-островок: что играет в системе. */
  showPlayer: boolean;
  playerPlace: PlayerPlace;
  /** Полоски спектра по бокам островка. */
  visualizer: boolean;
  /** Островок прячется за край окна, когда ничего не играет и не стоит на паузе. */
  playerAutoHide: boolean;
}

export type Font = "manrope" | "jetbrains" | "iosevka" | "plex" | "fira" | "sourcecode" | "system";
export type Corners = "sharp" | "rounded";
export type RailSide = "left" | "right";
/** Стиль элементов: `classic` — как в первых версиях. */
export type UiStyle = "modern" | "classic";
/**
 * Пункты панели разделов: `auto` — узкая, выезжает под мышью; `full` — значок с надписью;
 * `icons` — одни значки; `text` — одни надписи (как в первых версиях).
 */
export type RailStyle = "auto" | "full" | "icons" | "text";
/** Переход между страницами; `swipe` — вертикальный, как в первых версиях. */
export type PageAnimation = "rise" | "fade" | "slide" | "swipe";
export type AnimationSpeed = "slow" | "normal" | "fast";
export type PlayerPlace = "top" | "bottom";

export function getSettings(): Promise<Settings> {
  return invoke("get_settings");
}

/** Сохраняет настройки целиком, возвращает записанное. Картинку фона так не поменять. */
export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke("save_settings", { settings });
}

/** Картинка уходит в бэкенд байтами как есть (не JSON) — так быстрее для больших файлов. */
export async function setBackground(file: File): Promise<Settings> {
  return invoke("set_background", new Uint8Array(await file.arrayBuffer()));
}

export function getBackground(): Promise<ArrayBuffer> {
  return invoke("get_background");
}

export function clearBackground(): Promise<Settings> {
  return invoke("clear_background");
}

// --- Плеер: что играет в системе ---

export interface NowPlaying {
  /** «Spotify», «Mozilla Firefox»… */
  player: string;
  title: string;
  artist: string;
  playing: boolean;
  positionMs: number | null;
  lengthMs: number | null;
  /** Меняется вместе с обложкой; null — обложки нет. */
  artKey: string | null;
}

export type MediaControl = "playPause" | "next" | "previous";

/** null — ничего не играет. */
export function nowPlaying(): Promise<NowPlaying | null> {
  return invoke("now_playing");
}

export function mediaControl(control: MediaControl): Promise<void> {
  return invoke("media_control", { control });
}

/** Обложка байтами; пустой буфер — обложки нет. */
export function mediaArt(): Promise<ArrayBuffer> {
  return invoke("media_art");
}

/** Громкость выхода системы. */
export interface Volume {
  /** 0–1. */
  level: number;
  muted: boolean;
}

/** null — менять громкость на этой системе нечем. */
export function getVolume(): Promise<Volume | null> {
  return invoke("get_volume");
}

export function setVolume(level: number): Promise<void> {
  return invoke("set_volume", { level });
}

export function setMuted(muted: boolean): Promise<void> {
  return invoke("set_muted", { muted });
}

/**
 * Включает визуализатор: ~60 раз в секунду `onFrame` получает уровни `bars` полосок
 * на канал (4–64), 0–100 — сначала левый канал (басы первыми), потом правый.
 * Возвращает «выключить». Данные идут через канал Tauri, а не через события: так дешевле
 * при таком потоке.
 */
export async function startVisualizer(
  bars: number,
  onFrame: (levels: number[]) => void,
): Promise<() => void> {
  const channel = new Channel<number[]>();
  channel.onmessage = onFrame;
  const session = await invoke<number>("start_visualizer", { bars, onFrame: channel });
  return () => {
    channel.onmessage = () => {};
    invoke("stop_visualizer", { session }).catch((err) =>
      console.error("визуализатор не выключился", err),
    );
  };
}

// --- Инстансы и версии ---

export interface Instance {
  id: string;
  name: string;
  mcVersion: string;
  /** Секунды с 1970 года. */
  createdAt: number;
  /** На каком ядре запускается игра. */
  loader: Loader;
  /** Своя картинка сборки (имя файла); `null` — её нет. */
  icon: string | null;
  /** Описание своими словами; пустая строка — нет. */
  description: string;
  /** Своя память для игры, МБ; `null` — как в общих настройках. */
  memoryMb: number | null;
  /** Сколько всего сыграно, секунды. */
  playSeconds: number;
  /** Последний запуск, секунды с 1970 года; `null` — ни разу. */
  lastPlayed: number | null;
}

/** Своя память сборки; `null` — снова как в общих настройках. */
export function setInstanceMemory(id: string, memoryMb: number | null): Promise<Instance> {
  return invoke("set_instance_memory", { id, memoryMb });
}

export interface MemoryAdvice {
  memoryMb: number;
  /** По скольким модам посчитано; у ваниллы — 0. */
  mods: number;
}

/** Сколько памяти разумно дать этой сборке на этом компьютере. */
export function memoryAdvice(id: string): Promise<MemoryAdvice> {
  return invoke("memory_advice", { id });
}

/** Ставит картинку сборки — уже квадратную и ужатую (instanceIcon.ts). */
export function setInstanceIcon(id: string, bytes: Uint8Array): Promise<Instance> {
  return invoke("set_instance_icon", { id, bytes: Array.from(bytes) });
}

export function clearInstanceIcon(id: string): Promise<Instance> {
  return invoke("clear_instance_icon", { id });
}

export function getInstanceIcon(id: string): Promise<ArrayBuffer> {
  return invoke("instance_icon", { id });
}

/** Ядро (загрузчик модов). */
export type Loader =
  | { kind: "vanilla" }
  | { kind: "fabric"; version: string }
  | { kind: "neoForge"; version: string }
  | { kind: "forge"; version: string };

/** Ядра со списком версий. */
export type ModLoaderKind = Exclude<Loader["kind"], "vanilla">;

/** Как ядро называть в интерфейсе: «fabric», «neoforge». */
export function loaderName(kind: ModLoaderKind): string {
  return kind === "neoForge" ? "neoforge" : kind;
}

/** Версия ядра в списке выбора. */
export interface LoaderVersion {
  version: string;
  /** Стабильная, не бета. */
  stable: boolean;
}

/** Версии ядра для версии игры, от новых к старым; пусто — ядро её не поддерживает. */
export function loaderVersions(kind: ModLoaderKind, mcVersion: string): Promise<LoaderVersion[]> {
  return invoke("loader_versions", { kind, mcVersion });
}

/** Ядро одним словом для строки «$ 1.21.1 neoforge» на карточке: у ваниллы — `vanilla`. */
export function loaderTag(loader: Loader): string {
  return loader.kind === "vanilla" ? "vanilla" : loaderName(loader.kind);
}

/** « --fabric 0.16.14» — версия ядра после версии игры; у ваниллы — пусто. */
export function loaderFlag(loader: Loader): string {
  return loader.kind === "vanilla" ? "" : ` --${loaderName(loader.kind)} ${loader.version}`;
}

/** « · fabric» после версии игры в списках; у ваниллы — пусто. */
export function loaderSuffix(loader: Loader): string {
  return loader.kind === "vanilla" ? "" : ` · ${loaderName(loader.kind)}`;
}

export type VersionType = "release" | "snapshot" | "old_beta" | "old_alpha";

export interface VersionEntry {
  id: string;
  type: VersionType;
  url: string;
  sha1: string;
  releaseTime: string;
}

/** Список версий от Mojang, от новых к старым. */
export interface VersionManifest {
  latest: { release: string; snapshot: string };
  versions: VersionEntry[];
}

export function listInstances(): Promise<Instance[]> {
  return invoke("list_instances");
}

/** Без интернета приходит последняя скачанная копия; если её нет — ошибка. */
export function listVersions(): Promise<VersionManifest> {
  return invoke("list_versions");
}

export function createInstance(name: string, mcVersion: string, loader: Loader): Promise<Instance> {
  return invoke("create_instance", { name, mcVersion, loader });
}

/** Новое название и версия; папка инстанса не меняется. Запущенный инстанс не изменить. */
export function updateInstance(
  id: string,
  name: string,
  mcVersion: string,
  loader: Loader,
): Promise<Instance> {
  return invoke("update_instance", { id, name, mcVersion, loader });
}

/** Новое название и описание — правятся прямо на странице «сборки». */
export function describeInstance(id: string, name: string, description: string): Promise<Instance> {
  return invoke("describe_instance", { id, name, description });
}

/** Копия со всеми мирами и модами. */
export function duplicateInstance(id: string, name: string): Promise<Instance> {
  return invoke("duplicate_instance", { id, name });
}

/** Уносит папку инстанса в системную корзину. */
export function deleteInstance(id: string): Promise<void> {
  return invoke("delete_instance", { id });
}

/** Папка игры инстанса (миры, моды, настройки) в файловом менеджере системы. */
export function openInstanceFolder(id: string): Promise<void> {
  return invoke("open_instance_folder", { id });
}

/** Версия игры, скачанная на диск. */
export interface InstalledVersion {
  id: string;
  sizeBytes: number;
  /** Названия инстансов на этой версии; пока не пусто — удалить нельзя. */
  usedBy: string[];
}

export function listInstalledVersions(): Promise<InstalledVersion[]> {
  return invoke("list_installed_versions");
}

export function deleteVersion(id: string): Promise<void> {
  return invoke("delete_version", { id });
}

// --- Запуск ---

/** Завершается, когда игра стартовала (первый раз — после скачивания), а не когда закрылась. */
export function launchInstance(id: string, joinRoom = false): Promise<void> {
  return invoke("launch_instance", { id, joinRoom });
}

// --- «Играть вместе» ---

export interface RoomPeer {
  id: number;
  nick: string;
  latencyMs: number | null;
  /** Связь через релей, а не напрямую. */
  relay: boolean;
}

export interface RoomState {
  /** `null` — не в комнате. */
  role: "host" | "guest" | null;
  code: string;
  /** `waiting` — хоста нет в сети, гость пробует снова; `full` — нет места. */
  link: "connecting" | "online" | "waiting" | "full";
  /** Во что играет хост. */
  game: { name: string; mcVersion: string; loader: Loader } | null;
  /** Мир хоста открыт для сети. */
  world: boolean;
  /** Гостю — адрес мира для Minecraft. */
  address: string | null;
  /** Хосту — гости. Гостю — хост первым, за ним остальные гости. */
  peers: RoomPeer[];
}

export function roomState(): Promise<RoomState> {
  return invoke("room_state");
}

/** `code` — открыть комнату с прежним кодом; `null` — с новым. */
export function createRoom(id: string, code: string | null): Promise<void> {
  return invoke("room_create", { id, code });
}

export function joinRoom(code: string): Promise<void> {
  return invoke("room_join", { code });
}

export function leaveRoom(): Promise<void> {
  return invoke("room_leave");
}

export function onRoomState(handler: (state: RoomState) => void): Promise<UnlistenFn> {
  return listen<RoomState>("room-state", (event) => handler(event.payload));
}

/** Кто вошёл — ник и UUID, без токенов. */
export interface Profile {
  name: string;
  uuid: string;
}

/** Что показать на странице «аккаунт». */
export interface AccountState {
  /** Вход через Ely.by есть только в отладочной сборке. */
  elyAvailable: boolean;
  ely: Profile | null;
}

export function accountState(): Promise<AccountState> {
  return invoke("account_state");
}

/** Вход через Ely.by (только отладочная сборка). `code` — код двухфакторки, если попросили. */
export function elyLogin(login: string, password: string, code: string | null): Promise<Profile> {
  return invoke("ely_login", { login, password, code });
}

export function elyLogout(): Promise<void> {
  return invoke("ely_logout");
}

/** Открывает страницу регистрации Ely.by в браузере системы. */
export function openElyRegistration(): Promise<void> {
  return invoke("open_ely_registration");
}

/** Просит игру закрыться (мир сохранится); не закрылась за 15 с — процесс завершается. */
export function stopInstance(id: string): Promise<void> {
  return invoke("stop_instance", { id });
}

export type Stage = "java" | "game";

/** Что происходит с запуском. Текста тут нет — его собирает интерфейс на нужном языке. */
export type Status =
  | { kind: "preparing"; version: string; demo: boolean }
  | {
      kind: "downloading";
      stage: Stage;
      doneFiles: number;
      /** 0 — качать нечего, всё уже на месте. */
      totalFiles: number;
      doneBytes: number;
      totalBytes: number;
    }
  | { kind: "javaReady"; major: number; path: string }
  /** Ядро (NeoForge) готовит игру своими процессорами. */
  | { kind: "installingLoader"; step: number; total: number }
  | { kind: "started"; memoryMb: number; gameDir: string }
  /** Игру попросили остановить: сохраняет мир и закрывается. */
  | { kind: "stopping" }
  /** `code: null` — игру остановили извне. */
  | { kind: "exited"; code: number | null }
  | { kind: "lost"; detail: string };

export interface StatusEvent {
  instanceId: string;
  status: Status;
}

export type LogStream = "stdout" | "stderr";

export type LogLevel = "trace" | "debug" | "info" | "warn" | "error" | "fatal";

/** Строка из вывода игры. */
export interface LogLine {
  instanceId: string;
  stream: LogStream;
  /** Уровень из лога игры; null — если его не видно. */
  level: LogLevel | null;
  /** Может быть многострочной: сообщение со стеком исключения приходит одним куском. */
  line: string;
}

/** Подписки возвращают функцию, которая отписывает. */
export function onLaunchStatus(handler: (event: StatusEvent) => void): Promise<UnlistenFn> {
  return listen<StatusEvent>("launch-status", (event) => handler(event.payload));
}

export function onLaunchLog(handler: (line: LogLine) => void): Promise<UnlistenFn> {
  return listen<LogLine>("launch-log", (event) => handler(event.payload));
}

// --- Моды, ресурспаки, шейдеры: Modrinth и CurseForge (повторяет src-tauri/src/mods) ---

export type ModSource = "modrinth" | "curseforge";
/** Что ищем и что лежит в сборке. */
export type ContentKind = "mod" | "resourcepack" | "shader";
export const CONTENT_KINDS: ContentKind[] = ["mod", "resourcepack", "shader"];
export type ModSort = "relevance" | "downloads" | "follows" | "newest" | "updated";

export interface ModSearch {
  kind: ContentKind;
  query: string;
  /** Версия игры; `null` — любая. */
  gameVersion: string | null;
  /** Ядро: `fabric`, `forge`, `neoforge`; `null` — любое. Только у модов. */
  loader: string | null;
  /** id жанров (у Modrinth — имена, у CurseForge — номера). */
  categories: string[];
  sort: ModSort;
  offset: number;
}

export interface ModHit {
  source: ModSource;
  projectId: string;
  slug: string;
  title: string;
  description: string;
  author: string;
  /** id жанров — те же, что у `ModCategory.id`. */
  categories: string[];
  downloads: number;
  iconUrl: string | null;
  /** Страница мода на сайте источника. */
  pageUrl: string;
  /** `false` — автор запретил скачивание из лаунчеров: только «на сайте». */
  canInstall: boolean;
}

export interface ModPage {
  hits: ModHit[];
  totalHits: number;
}

/** Жанр: у Modrinth значок — SVG-разметка, у CurseForge — адрес картинки. */
export interface ModCategory {
  id: string;
  name: string;
  /** Группа (Modrinth: `categories`, `features`, `resolutions`, `performance impact`). */
  group: string | null;
  iconSvg: string | null;
  iconUrl: string | null;
}

/** Мод (ресурспак, шейдер), который поставил лаунчер. */
export interface InstalledMod {
  kind: ContentKind;
  source: ModSource;
  projectId: string;
  versionId: string;
  versionNumber: string;
  title: string;
  /** Имя файла во включённом виде. */
  fileName: string;
  iconUrl: string | null;
  /** Поставился сам — как обязательная зависимость. */
  dependency: boolean;
}

/** Какие источники доступны: CurseForge — только если лаунчер собран с ключом. */
export function modSources(): Promise<{ curseforge: boolean }> {
  return invoke("mod_sources");
}

export function modCategories(source: ModSource, kind: ContentKind): Promise<ModCategory[]> {
  return invoke("mod_categories", { source, kind });
}

export function searchMods(source: ModSource, search: ModSearch): Promise<ModPage> {
  return invoke("search_mods", { source, search });
}

export function installedMods(id: string): Promise<InstalledMod[]> {
  return invoke("installed_mods", { id });
}

/** Ставит мод с обязательными зависимостями; возвращает всё, что теперь стоит. */
export function installMod(
  id: string,
  kind: ContentKind,
  source: ModSource,
  projectId: string,
  title: string,
  iconUrl: string | null,
): Promise<InstalledMod[]> {
  return invoke("install_mod", { id, kind, source, projectId, title, iconUrl });
}

export function removeMod(
  id: string,
  kind: ContentKind,
  source: ModSource,
  projectId: string,
): Promise<InstalledMod[]> {
  return invoke("remove_mod", { id, kind, source, projectId });
}

/** Мод (ресурспак, шейдер) в папке сборки — поставленный лаунчером или руками. */
export interface ContentItem {
  kind: ContentKind;
  /** Имя во включённом виде — по нему его находят команды. */
  name: string;
  enabled: boolean;
  /** Распакованная папка, а не архив. */
  directory: boolean;
  /** Размер архива в байтах; у папки — `null`. */
  size: number | null;
  /** Секунды с 1970 года. */
  modified: number;
  /** Поставил лаунчер — что о нём известно; `null` — положили руками. */
  installed: InstalledMod | null;
}

export function instanceContent(id: string): Promise<ContentItem[]> {
  return invoke("instance_content", { id });
}

/** Выключенный файл — `<имя>.disabled`, выключенная папка — в `.disabled/` рядом. */
export function setContentEnabled(
  id: string,
  kind: ContentKind,
  name: string,
  enabled: boolean,
): Promise<void> {
  return invoke("set_content_enabled", { id, kind, name, enabled });
}

/** В системную корзину. */
export function deleteContent(id: string, kind: ContentKind, name: string): Promise<void> {
  return invoke("delete_content", { id, kind, name });
}

/** Страница мода на сайте (только Modrinth и CurseForge). */
export function openModPage(url: string): Promise<void> {
  return invoke("open_mod_page", { url });
}

// --- Разбор крашей (повторяет src-tauri/src/crash) ---

/** Одна найденная причина падения. Тексты для человека — в i18n (`crash.*`). */
export type Finding =
  /** Моды для другого ядра: `madeFor` — для какого, `instanceLoader` — на чём сборка. */
  | { kind: "wrongLoader"; files: string[]; madeFor: string; instanceLoader: string }
  /** Моду `modName` нужен `needs`; `installed: null` — его нет вовсе. */
  | {
      kind: "missingDependency";
      modName: string;
      needs: string;
      version: string | null;
      installed: string | null;
    }
  | { kind: "duplicateMod"; id: string; files: string[] }
  | { kind: "wrongJava"; needs: number; has: number | null }
  | { kind: "outOfMemory"; memoryMb: number }
  | { kind: "brokenConfig"; file: string }
  | { kind: "modConflict"; source: string }
  | { kind: "graphicsDriver" }
  | { kind: "nativeCrash" }
  | { kind: "suspectedMod"; name: string };

export interface CrashReport {
  exitCode: number | null;
  /** Сначала самые вероятные; пусто — причина не узнана. */
  findings: Finding[];
  /** crash-report игры, если появился. */
  reportFile: string | null;
  /** Последние строки с ошибкой. */
  excerpt: string[];
}

export interface CrashEvent {
  instanceId: string;
  report: CrashReport;
}

/** Игра упала — что лаунчер понял о причине. Приходит раньше статуса «закрылась с ошибкой». */
export function onLaunchCrash(handler: (event: CrashEvent) => void): Promise<UnlistenFn> {
  return listen<CrashEvent>("launch-crash", (event) => handler(event.payload));
}

// --- Ошибки ---

/**
 * Ошибка команды: код + данные для перевода + готовый русский текст на крайний случай.
 * `kind: "unknown"` — ошибка не из Rust (например, упал сам JS).
 */
export interface AppError {
  kind: string;
  message: string;
  name?: string;
  version?: string;
  url?: string;
  detail?: string;
  devBuild?: boolean;
  maxMb?: number;
  /** Ядро — у «нет версии мода под сборку». */
  loader?: string;
}

export function asAppError(error: unknown): AppError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as AppError;
  }
  const message = error instanceof Error ? error.message : String(error);
  return { kind: "unknown", message, detail: message };
}

export type Section = "worlds" | "backups" | "screenshots";
export interface LibraryEntry {
  name: string;
  modified: number;
  image: boolean;
}

export function libraryEntries(id: string, section: Section): Promise<LibraryEntry[]> {
  return invoke("library_entries", { id, section });
}
export function libraryFolder(id: string, section: Section): Promise<void> {
  return invoke("library_folder", { id, section });
}
export function libraryImage(id: string, section: Section, name: string): Promise<ArrayBuffer> {
  return invoke("library_image", { id, section, name });
}
export function worldCopy(id: string, name: string, restore: boolean): Promise<string> {
  return invoke("world_copy", { id, name, restore });
}
