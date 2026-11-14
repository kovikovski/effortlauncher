import { useEffect, useMemo, useRef, useState } from "react";
import {
  asAppError,
  installMod,
  installedMods,
  modCategories,
  modSources,
  openModPage,
  removeMod,
  searchMods,
  type AppError,
  type InstalledMod,
  type Instance,
  type Loader,
  type ModCategory,
  type ModHit,
  type ModSort,
  type ModSource,
} from "../api";
import { describeError, useT, type Key } from "../i18n";
import { Dropdown } from "./Dropdown";
import { CheckIcon, DownloadIcon, PuzzleIcon, SearchIcon, TrashIcon } from "./icons";

/** Ждём, пока человек допечатает, — не ищем на каждую букву. */
const SEARCH_DELAY_MS = 300;

const SORTS: ModSort[] = ["relevance", "downloads", "follows", "newest", "updated"];

/** Жанры Modrinth, для которых есть перевод. Остальные (и все CurseForge) — как есть. */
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

/** Ядро сборки так, как его зовут каталоги; у ваниллы модов нет. */
function catalogLoader(loader: Loader): string | null {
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
 * Страница «моды»: каталог Modrinth или CurseForge с поиском, жанрами, сортировкой и
 * фильтрами версии и ядра; установка в выбранную сборку (под её версию и ядро, с
 * зависимостями).
 */
export function ModsPage({ instances, selectedId, busyIds, onError }: Props) {
  const t = useT();
  const modded = instances.filter((instance) => catalogLoader(instance.loader) !== null);
  const [targetId, setTargetId] = useState<string | null>(
    () =>
      modded.find((instance) => instance.id === selectedId)?.id ?? modded[0]?.id ?? null,
  );
  const target = modded.find((instance) => instance.id === targetId) ?? null;

  const [source, setSource] = useState<ModSource>("modrinth");
  const [curseforge, setCurseforge] = useState(false);
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [sort, setSort] = useState<ModSort>("relevance");
  const [genres, setGenres] = useState<string[]>([]);
  const [gameVersion, setGameVersion] = useState(target?.mcVersion ?? "");
  const [loader, setLoader] = useState(target ? (catalogLoader(target.loader) ?? "") : "");
  const [categories, setCategories] = useState<ModCategory[]>([]);
  const [hits, setHits] = useState<ModHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  /** Почему каталог не ответил — показывается вместо результатов. */
  const [failure, setFailure] = useState<AppError | null>(null);
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [working, setWorking] = useState<string[]>([]);
  /** Номер последнего поиска: ответы на старые запросы не перебивают новый. */
  const request = useRef(0);

  useEffect(() => {
    modSources()
      .then((sources) => setCurseforge(sources.curseforge))
      .catch(() => setCurseforge(false));
  }, []);

  // Сменили сборку — фильтры встают под неё, список установленного — её.
  useEffect(() => {
    setGameVersion(target?.mcVersion ?? "");
    setLoader(target ? (catalogLoader(target.loader) ?? "") : "");
    setInstalled([]);
    if (!target) return;
    installedMods(target.id)
      .then(setInstalled)
      .catch((err) => onError(asAppError(err)));
  }, [target?.id, target?.mcVersion, target?.loader.kind]);

  // У каждого источника свои жанры: сменили источник — выбранные жанры сбрасываются.
  useEffect(() => {
    setGenres([]);
    setCategories([]);
    modCategories(source)
      .then(setCategories)
      .catch(() => setCategories([]));
  }, [source]);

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
    searchMods(source, { ...search, offset: 0 })
      .then((page) => {
        if (id !== request.current) return;
        setHits(page.hits);
        setTotal(page.totalHits);
        setFailure(null);
      })
      .catch((err) => {
        if (id !== request.current) return;
        setHits([]);
        setTotal(0);
        setFailure(asAppError(err));
      })
      .finally(() => id === request.current && setLoading(false));
  }, [source, search]);

  function more() {
    const id = ++request.current;
    setLoading(true);
    searchMods(source, { ...search, offset: hits.length })
      .then((page) => {
        if (id !== request.current) return;
        setHits((current) => [...current, ...page.hits]);
        setTotal(page.totalHits);
      })
      .catch((err) => onError(asAppError(err)))
      .finally(() => id === request.current && setLoading(false));
  }

  async function run(key: string, work: () => Promise<InstalledMod[]>) {
    setWorking((current) => [...current, key]);
    try {
      setInstalled(await work());
    } catch (err) {
      onError(asAppError(err));
    } finally {
      setWorking((current) => current.filter((item) => item !== key));
    }
  }

  const categoryNames = new Map(categories.map((category) => [category.id, category.name]));
  const genreName = (id: string) =>
    source === "modrinth" && KNOWN_GENRES.has(id)
      ? t(`genre.${id}` as Key)
      : (categoryNames.get(id) ?? id);
  const targetBusy = target !== null && busyIds.includes(target.id);
  const count = (value: number) =>
    new Intl.NumberFormat(document.documentElement.lang || "en", {
      notation: "compact",
      maximumFractionDigits: 1,
    }).format(value);

  function action(hit: ModHit) {
    const openSite = (
      <button
        type="button"
        className="button"
        onClick={() => openModPage(hit.pageUrl).catch((err) => onError(asAppError(err)))}
        title={hit.canInstall ? undefined : t("mods.blockedHint")}
      >
        {t("mods.openSite")}
      </button>
    );
    // Автор запретил качать из лаунчеров — только на сайте.
    if (!hit.canInstall) return openSite;
    if (!target) return null;
    const key = `${hit.source}:${hit.projectId}`;
    if (working.includes(key)) {
      return (
        <button type="button" className="button" disabled>
          {t("mods.installing")}
        </button>
      );
    }
    const isInstalled = installed.some(
      (item) => item.source === hit.source && item.projectId === hit.projectId,
    );
    if (isInstalled) {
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
            onClick={() => run(key, () => removeMod(target.id, hit.source, hit.projectId))}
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
        onClick={() =>
          run(key, () => installMod(target.id, hit.source, hit.projectId, hit.title, hit.iconUrl))
        }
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
          <div className="mods-target" title={t("mods.targetHint")}>
            <span>{t("mods.target")}</span>
            <Dropdown<string>
              value={targetId ?? ""}
              label={t("mods.target")}
              options={modded.map((instance) => [
                instance.id,
                `${instance.name} · ${instance.mcVersion} ${catalogLoader(instance.loader)}`,
              ])}
              onChange={setTargetId}
              className="align-right"
            />
          </div>
        )}
      </header>

      <div className="mods-scroll">
        {modded.length === 0 && <p className="mods-note">{t("mods.noTarget")}</p>}

        <div className="mods-sources" role="radiogroup" aria-label={t("mods.sourceLabel")}>
          {(["modrinth", "curseforge"] as const).map((item) => {
            const off = item === "curseforge" && !curseforge;
            return (
              <button
                key={item}
                type="button"
                role="radio"
                aria-checked={source === item}
                disabled={off}
                title={off ? t("mods.curseforgeNoKey") : undefined}
                className={source === item ? "mods-source active" : "mods-source"}
                onClick={() => setSource(item)}
              >
                {item === "modrinth" ? "Modrinth" : "CurseForge"}
              </button>
            );
          })}
        </div>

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
          <Dropdown<ModSort>
            value={sort}
            label={t("mods.sort")}
            options={SORTS.map((item) => [item, t(`mods.sort.${item}`)])}
            onChange={setSort}
          />
          <input
            className="mods-version"
            value={gameVersion}
            placeholder={t("mods.anyVersion")}
            aria-label={t("mods.version")}
            title={t("mods.version")}
            spellCheck={false}
            onChange={(event) => setGameVersion(event.target.value)}
          />
          <Dropdown<string>
            value={loader}
            label={t("mods.loader")}
            options={[
              ["", t("mods.anyLoader")],
              ["fabric", "fabric"],
              ["forge", "forge"],
              ["neoforge", "neoforge"],
            ]}
            onChange={setLoader}
          />
        </div>

        {categories.length > 0 && (
          <div className="mods-genres" role="group" aria-label={t("mods.genres")}>
            {categories.map((category) => {
              const on = genres.includes(category.id);
              return (
                <button
                  key={category.id}
                  type="button"
                  aria-pressed={on}
                  className={on ? "genre active" : "genre"}
                  onClick={() =>
                    setGenres((current) =>
                      on ? current.filter((id) => id !== category.id) : [...current, category.id],
                    )
                  }
                >
                  <GenreIcon category={category} />
                  {genreName(category.id)}
                </button>
              );
            })}
          </div>
        )}

        <p className="mods-status">
          {failure
            ? describeError(failure, t)
            : loading && hits.length === 0
              ? t("mods.loading")
              : t("mods.found", { count: count(total) })}
        </p>

        <div className="mod-list">
          {!loading && !failure && hits.length === 0 && (
            <p className="mods-note">{t("mods.empty")}</p>
          )}
          {hits.map((hit) => (
            <article key={`${hit.source}:${hit.projectId}`} className="mod">
              <ModIcon url={hit.iconUrl} />
              <div className="mod-text">
                <div className="mod-head">
                  <span className="mod-title">{hit.title}</span>
                  {hit.author && (
                    <span className="mod-author">{t("mods.by", { author: hit.author })}</span>
                  )}
                </div>
                <p className="mod-description">{hit.description}</p>
                <div className="mod-meta">
                  <span className="mod-count" title={String(hit.downloads)}>
                    <DownloadIcon size={13} />
                    {count(hit.downloads)}
                  </span>
                  {hit.categories
                    .filter((id) => categoryNames.has(id))
                    .slice(0, 4)
                    .map((id) => (
                      <span key={id} className="mod-tag">
                        {genreName(id)}
                      </span>
                    ))}
                </div>
              </div>
              <div className="mod-action">{action(hit)}</div>
            </article>
          ))}
        </div>

        {hits.length < total && (
          <button type="button" className="button mods-more" disabled={loading} onClick={more}>
            {loading ? t("mods.loading") : t("mods.more")}
          </button>
        )}
      </div>
    </section>
  );
}

/**
 * Значок жанра. У Modrinth — SVG-разметка: показываем картинкой из data:-адреса (так SVG
 * ничего не выполняет), дописав `xmlns` (без него движок её не показывает) и белый цвет
 * вместо «текущего» (в картинке он был бы чёрным). У CurseForge — обычная картинка.
 */
function GenreIcon({ category }: { category: ModCategory }) {
  if (category.iconSvg) {
    const svg = category.iconSvg.includes("xmlns")
      ? category.iconSvg
      : category.iconSvg.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"');
    const white = svg.replace(/currentColor/g, "#ffffff");
    return (
      <img
        className="genre-icon"
        alt=""
        src={`data:image/svg+xml;utf8,${encodeURIComponent(white)}`}
      />
    );
  }
  if (category.iconUrl) return <img className="genre-icon picture" alt="" src={category.iconUrl} />;
  return null;
}

/** Иконка мода; нет — значок пазла. */
function ModIcon({ url }: { url: string | null }) {
  return (
    <div className="mod-icon" style={url ? { backgroundImage: `url(${url})` } : undefined}>
      {!url && <PuzzleIcon size={22} />}
    </div>
  );
}
