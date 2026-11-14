import { useEffect, useMemo, useRef, useState } from "react";
import {
  asAppError,
  installMod,
  installedMods,
  modCategories,
  removeMod,
  searchMods,
  type AppError,
  type InstalledMod,
  type Instance,
  type Loader,
  type ModCategory,
  type ModHit,
  type ModSort,
} from "../api";
import { useT, type Key } from "../i18n";
import { CheckIcon, DownloadIcon, PuzzleIcon, SearchIcon, TrashIcon } from "./icons";

/** Ждём, пока человек допечатает, — не ищем на каждую букву. */
const SEARCH_DELAY_MS = 300;

const SORTS: ModSort[] = ["relevance", "downloads", "follows", "newest", "updated"];

/** Жанры Modrinth, для которых есть перевод. Остальные показываем как есть. */
const KNOWN_GENRES = new Set([
  "adventure",
  "cursed",
  "decoration",
  "economy",
  "equipment",
  "food",
  "game-mechanics",
  "library",
  "magic",
  "management",
  "minigame",
  "mobs",
  "optimization",
  "social",
  "storage",
  "technology",
  "transportation",
  "utility",
  "worldgen",
]);

/** Ядро сборки так, как его зовёт Modrinth; у ваниллы модов нет. */
function modrinthLoader(loader: Loader): string | null {
  switch (loader.kind) {
    case "fabric":
      return "fabric";
    case "forge":
      return "forge";
    case "neoForge":
      return "neoforge";
    case "vanilla":
      return null;
  }
}

interface Props {
  instances: Instance[];
  /** Сборка, выбранная на странице «играть», — с неё и начинаем. */
  selectedId: string | null;
  /** Сборки, которые сейчас готовятся или играют: в них ставить нельзя. */
  busyIds: string[];
  onError: (error: AppError) => void;
}

/**
 * Страница «моды»: каталог Modrinth с поиском, жанрами, сортировкой и фильтрами версии и
 * ядра; установка в выбранную сборку (под её версию и ядро, с зависимостями).
 */
export function ModsPage({ instances, selectedId, busyIds, onError }: Props) {
  const t = useT();
  const modded = instances.filter((instance) => modrinthLoader(instance.loader) !== null);
  const [targetId, setTargetId] = useState<string | null>(
    () =>
      modded.find((instance) => instance.id === selectedId)?.id ?? modded[0]?.id ?? null,
  );
  const target = modded.find((instance) => instance.id === targetId) ?? null;

  const [tab, setTab] = useState<"find" | "installed">("find");
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [sort, setSort] = useState<ModSort>("relevance");
  const [genres, setGenres] = useState<string[]>([]);
  const [gameVersion, setGameVersion] = useState(target?.mcVersion ?? "");
  const [loader, setLoader] = useState(target ? (modrinthLoader(target.loader) ?? "") : "");
  const [categories, setCategories] = useState<ModCategory[]>([]);
  const [hits, setHits] = useState<ModHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [offline, setOffline] = useState(false);
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [working, setWorking] = useState<string[]>([]);
  /** Номер последнего поиска: ответы на старые запросы не перебивают новый. */
  const request = useRef(0);

  // Сменили сборку — фильтры встают под неё, список установленного — её.
  useEffect(() => {
    setGameVersion(target?.mcVersion ?? "");
    setLoader(target ? (modrinthLoader(target.loader) ?? "") : "");
    setInstalled([]);
    if (!target) return;
    installedMods(target.id)
      .then(setInstalled)
      .catch((err) => onError(asAppError(err)));
  }, [target?.id, target?.mcVersion, target?.loader.kind]);

  useEffect(() => {
    modCategories()
      .then(setCategories)
      .catch(() => setOffline(true));
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(query), SEARCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [query]);

  const search = useMemo(
    () => ({
      query: debounced,
      gameVersion: gameVersion.trim() || null,
      loader: loader || null,
      categories: genres,
      sort,
    }),
    [debounced, gameVersion, loader, genres, sort],
  );

  useEffect(() => {
    const id = ++request.current;
    setLoading(true);
    searchMods({ ...search, offset: 0 })
      .then((page) => {
        if (id !== request.current) return;
        setHits(page.hits);
        setTotal(page.totalHits);
        setOffline(false);
      })
      .catch(() => id === request.current && setOffline(true))
      .finally(() => id === request.current && setLoading(false));
  }, [search]);

  function more() {
    const id = ++request.current;
    setLoading(true);
    searchMods({ ...search, offset: hits.length })
      .then((page) => {
        if (id !== request.current) return;
        setHits((current) => [...current, ...page.hits]);
        setTotal(page.totalHits);
      })
      .catch((err) => onError(asAppError(err)))
      .finally(() => id === request.current && setLoading(false));
  }

  async function run(projectId: string, work: () => Promise<InstalledMod[]>) {
    setWorking((current) => [...current, projectId]);
    try {
      setInstalled(await work());
    } catch (err) {
      onError(asAppError(err));
    } finally {
      setWorking((current) => current.filter((item) => item !== projectId));
    }
  }

  const genreName = (name: string) =>
    KNOWN_GENRES.has(name) ? t(`genre.${name}` as Key) : name;
  const genreSet = new Set(categories.map((category) => category.name));
  const isInstalled = (projectId: string) => installed.some((item) => item.projectId === projectId);
  const targetBusy = target !== null && busyIds.includes(target.id);
  const count = (value: number) =>
    new Intl.NumberFormat(document.documentElement.lang || "en", {
      notation: "compact",
      maximumFractionDigits: 1,
    }).format(value);

  function action(projectId: string, title: string, iconUrl: string | null) {
    if (!target) return null;
    if (working.includes(projectId)) {
      return (
        <button type="button" className="button" disabled>
          {t("mods.installing")}
        </button>
      );
    }
    if (isInstalled(projectId)) {
      return (
        <div className="mod-installed">
          <span className="mod-installed-mark">
            <CheckIcon size={14} />
            {t("mods.installed")}
          </span>
          <button
            type="button"
            className="icon-button danger"
            disabled={targetBusy}
            onClick={() => run(projectId, () => removeMod(target.id, projectId))}
            aria-label={t("mods.remove")}
            title={t("mods.remove")}
          >
            <TrashIcon size={15} />
          </button>
        </div>
      );
    }
    return (
      <button
        type="button"
        className="play mod-install"
        disabled={targetBusy}
        onClick={() => run(projectId, () => installMod(target.id, projectId, title, iconUrl))}
      >
        <DownloadIcon size={14} />
        {t("mods.install")}
      </button>
    );
  }

  return (
    <section className="page mods-page">
      <header className="page-header">
        <h1 className="prompt">{t("mods.title")}</h1>
        {modded.length > 0 && (
          <label className="mods-target" title={t("mods.targetHint")}>
            <span>{t("mods.target")}</span>
            <select value={targetId ?? ""} onChange={(event) => setTargetId(event.target.value)}>
              {modded.map((instance) => (
                <option key={instance.id} value={instance.id}>
                  {instance.name} · {instance.mcVersion} {modrinthLoader(instance.loader)}
                </option>
              ))}
            </select>
          </label>
        )}
      </header>

      <div className="mods-scroll">
        {modded.length === 0 && <p className="mods-note">{t("mods.noTarget")}</p>}

        {target && (
          <div className="settings-tabs mods-tabs" role="tablist">
            <button
              type="button"
              role="tab"
              aria-selected={tab === "find"}
              className={tab === "find" ? "settings-tab active" : "settings-tab"}
              onClick={() => setTab("find")}
            >
              <SearchIcon size={15} />
              {t("mods.tabFind")}
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={tab === "installed"}
              className={tab === "installed" ? "settings-tab active" : "settings-tab"}
              onClick={() => setTab("installed")}
            >
              <PuzzleIcon size={15} />
              {t("mods.tabInstalled", { count: installed.length })}
            </button>
          </div>
        )}

        {tab === "installed" && target ? (
          <div className="mod-list">
            {installed.length === 0 && <p className="mods-note">{t("mods.installedEmpty")}</p>}
            {installed.map((item) => (
              <article key={item.projectId} className="mod">
                <ModIcon url={item.iconUrl} />
                <div className="mod-text">
                  <div className="mod-head">
                    <span className="mod-title">{item.title}</span>
                    <span className="mod-author">{item.versionNumber}</span>
                    {item.dependency && <span className="mod-tag">{t("mods.dependency")}</span>}
                  </div>
                  <p className="mod-description">{item.fileName}</p>
                </div>
                <div className="mod-action">
                  {action(item.projectId, item.title, item.iconUrl)}
                </div>
              </article>
            ))}
          </div>
        ) : (
          <>
            <div className="mods-filters">
              <label className="mods-search">
                <SearchIcon size={16} />
                <input
                  value={query}
                  placeholder={t("mods.search")}
                  spellCheck={false}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </label>
              <select
                value={sort}
                aria-label={t("mods.sort")}
                title={t("mods.sort")}
                onChange={(event) => setSort(event.target.value as ModSort)}
              >
                {SORTS.map((item) => (
                  <option key={item} value={item}>
                    {t(`mods.sort.${item}`)}
                  </option>
                ))}
              </select>
              <input
                className="mods-version"
                value={gameVersion}
                placeholder={t("mods.anyVersion")}
                aria-label={t("mods.version")}
                title={t("mods.version")}
                spellCheck={false}
                onChange={(event) => setGameVersion(event.target.value)}
              />
              <select
                value={loader}
                aria-label={t("mods.loader")}
                title={t("mods.loader")}
                onChange={(event) => setLoader(event.target.value)}
              >
                <option value="">{t("mods.anyLoader")}</option>
                <option value="fabric">fabric</option>
                <option value="forge">forge</option>
                <option value="neoforge">neoforge</option>
              </select>
            </div>

            {categories.length > 0 && (
              <div className="mods-genres" role="group" aria-label={t("mods.genres")}>
                {categories.map((category) => {
                  const on = genres.includes(category.name);
                  return (
                    <button
                      key={category.name}
                      type="button"
                      aria-pressed={on}
                      className={on ? "genre active" : "genre"}
                      onClick={() =>
                        setGenres((current) =>
                          on
                            ? current.filter((name) => name !== category.name)
                            : [...current, category.name],
                        )
                      }
                    >
                      {/* Значок Modrinth — картинкой из data:-адреса: SVG в <img> не выполняет
                          ничего, в отличие от вставки разметкой. */}
                      <img className="genre-icon" alt="" src={svgImage(category.icon)} />
                      {genreName(category.name)}
                    </button>
                  );
                })}
              </div>
            )}

            <p className="mods-status">
              {offline
                ? t("mods.offline")
                : loading && hits.length === 0
                  ? t("mods.loading")
                  : t("mods.found", { count: count(total) })}
              <span className="mods-source"> · {t("mods.source")}</span>
            </p>

            <div className="mod-list">
              {!loading && !offline && hits.length === 0 && (
                <p className="mods-note">{t("mods.empty")}</p>
              )}
              {hits.map((hit) => (
                <article key={hit.projectId} className="mod">
                  <ModIcon url={hit.iconUrl} />
                  <div className="mod-text">
                    <div className="mod-head">
                      <span className="mod-title">{hit.title}</span>
                      <span className="mod-author">{t("mods.by", { author: hit.author })}</span>
                    </div>
                    <p className="mod-description">{hit.description}</p>
                    <div className="mod-meta">
                      <span className="mod-count" title={String(hit.downloads)}>
                        <DownloadIcon size={13} />
                        {count(hit.downloads)}
                      </span>
                      {hit.displayCategories
                        .filter((name) => genreSet.has(name))
                        .map((name) => (
                          <span key={name} className="mod-tag">
                            {genreName(name)}
                          </span>
                        ))}
                    </div>
                  </div>
                  <div className="mod-action">{action(hit.projectId, hit.title, hit.iconUrl)}</div>
                </article>
              ))}
            </div>

            {hits.length < total && (
              <button type="button" className="button mods-more" disabled={loading} onClick={more}>
                {loading ? t("mods.loading") : t("mods.more")}
              </button>
            )}
          </>
        )}
      </div>
    </section>
  );
}

/**
 * SVG-значок Modrinth как картинка. В их разметке нет `xmlns` — без него движок картинку
 * не показывает; а рисуют они «текущим цветом», который в картинке был бы чёрным.
 */
function svgImage(svg: string): string {
  const fixed = (svg.includes("xmlns") ? svg : svg.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"'))
    .replace(/currentColor/g, "#ffffff");
  return `data:image/svg+xml;utf8,${encodeURIComponent(fixed)}`;
}

/** Иконка мода с Modrinth; нет — значок пазла. */
function ModIcon({ url }: { url: string | null }) {
  return (
    <div className="mod-icon" style={url ? { backgroundImage: `url(${url})` } : undefined}>
      {!url && <PuzzleIcon size={22} />}
    </div>
  );
}
