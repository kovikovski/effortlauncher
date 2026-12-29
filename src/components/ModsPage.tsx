import { Liquid } from "./Liquid";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import {
  asAppError,
  CONTENT_KINDS,
  installMod,
  installedMods,
  instanceContent,
  modCategories,
  modSources,
  openModPage,
  removeMod,
  searchMods,
  type AppError,
  type ContentKind,
  type InstalledMod,
  type Instance,
  type Loader,
  type ModCategory,
  type ModHit,
  type ModSort,
  type ModSource,
} from "../api";
import { hasShaderMod } from "../content";
import { describeError, isKey, useT } from "../i18n";
import { Dropdown } from "./Dropdown";
import {
  CheckIcon,
  CloseIcon,
  DownloadIcon,
  PuzzleIcon,
  SearchIcon,
  SlidersIcon,
  TrashIcon,
} from "./icons";

/** Ждём, пока человек допечатает, — не ищем на каждую букву. */
const SEARCH_DELAY_MS = 300;
/** Порядок групп жанров Modrinth; неизвестные — после них, как пришли. */
const GROUP_ORDER = ["categories", "features", "resolutions", "performance impact"];
/** С какого числа жанров в группе над ними появляется поиск. */
const GENRE_FIND_FROM = 12;

/** Ядро сборки так, как его зовут каталоги; у ваниллы модов нет. */
export function catalogLoader(loader: Loader): string | null {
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
  /** С какой сборки начинаем: выбранной на «играть» или той, откуда пришли со «сборок». */
  selectedId: string | null;
  onSelect: (id: string) => void;
  /** Что искать сначала — «добавить из каталога» на странице сборки открывает её вкладку. */
  initialKind?: ContentKind;
  /** Сборки, которые сейчас готовятся или играют: в них ставить нельзя. */
  busyIds: string[];
  onError: (error: AppError) => void;
}

/**
 * Страница «моды»: каталог Modrinth или CurseForge — моды, ресурспаки и шейдеры. Слева
 * фильтры (что ищем, каталог, версия, ядро, жанры по группам), справа поиск и результаты;
 * установка в выбранную сборку под её версию (и ядро — у модов), с зависимостями.
 */
export function ModsPage({
  instances,
  selectedId,
  onSelect,
  initialKind = "mod",
  busyIds,
  onError,
}: Props) {
  const t = useT();
  const [kind, setKind] = useState<ContentKind>(initialKind);
  const [targetId, setTargetId] = useState<string | null>(() => {
    const preferred = instances.find((instance) => instance.id === selectedId);
    if (preferred) return preferred.id;
    const modded = instances.find((instance) => catalogLoader(instance.loader) !== null);
    return (initialKind === "mod" ? modded : undefined)?.id ?? instances[0]?.id ?? null;
  });
  const target = instances.find((instance) => instance.id === targetId) ?? null;
  const targetLoader = target ? catalogLoader(target.loader) : null;

  const [source, setSource] = useState<ModSource>("modrinth");
  const [curseforge, setCurseforge] = useState(false);
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [genres, setGenres] = useState<string[]>([]);
  const [gameVersion, setGameVersion] = useState(target?.mcVersion ?? "");
  const [loader, setLoader] = useState(targetLoader ?? "");
  const [categories, setCategories] = useState<ModCategory[]>([]);
  const [hits, setHits] = useState<ModHit[]>([]);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  /** Почему каталог не ответил — показывается вместо результатов. */
  const [failure, setFailure] = useState<AppError | null>(null);
  const [installed, setInstalled] = useState<InstalledMod[]>([]);
  const [working, setWorking] = useState<string[]>([]);
  /** Узкое окно: колонка фильтров выдвигается поверх результатов по кнопке «фильтры». */
  const [filtersOpen, setFiltersOpen] = useState(false);
  /** Есть ли в сборке Iris/Oculus/OptiFine — иначе на шейдерах подсказка, что он нужен. */
  const [shaderMod, setShaderMod] = useState(true);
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
    setLoader(targetLoader ?? "");
    setInstalled([]);
    if (!target) return;
    installedMods(target.id)
      .then(setInstalled)
      .catch((err) => onError(asAppError(err)));
  }, [target?.id, target?.mcVersion, target?.loader.kind]);

  // Мод для шейдеров мог быть поставлен и руками — смотрим всё содержимое сборки.
  useEffect(() => {
    if (!target || kind !== "shader") return;
    instanceContent(target.id)
      .then((items) => setShaderMod(hasShaderMod(items)))
      .catch(() => setShaderMod(true));
  }, [target?.id, kind, installed]);

  // У каждого источника и типа свои жанры: сменили — выбранные жанры сбрасываются.
  useEffect(() => {
    setGenres([]);
    setCategories([]);
    modCategories(source, kind)
      .then(setCategories)
      .catch(() => setCategories([]));
  }, [source, kind]);

  useEffect(() => {
    const timer = window.setTimeout(() => setDebounced(query), SEARCH_DELAY_MS);
    return () => window.clearTimeout(timer);
  }, [query]);

  const search = useMemo(
    () => ({
      kind,
      query: debounced,
      gameVersion: gameVersion.trim() || null,
      loader: kind === "mod" ? loader || null : null,
      categories: genres,
      // Всегда — лучшее совпадение: отдельная сортировка оказалась не нужна.
      sort: "relevance" as ModSort,
    }),
    [kind, debounced, gameVersion, loader, genres],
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
  const genreName = (id: string) => {
    const key = `genre.${id}`;
    return source === "modrinth" && isKey(key) ? t(key) : (categoryNames.get(id) ?? id);
  };
  const toggleGenre = (id: string) =>
    setGenres((current) =>
      current.includes(id) ? current.filter((item) => item !== id) : [...current, id],
    );
  const targetBusy = target !== null && busyIds.includes(target.id);
  /** В ванильную сборку моды не ставятся — только ресурспаки и шейдеры. */
  const targetFits = target !== null && (kind !== "mod" || targetLoader !== null);
  const filtered =
    genres.length > 0 ||
    gameVersion.trim() !== (target?.mcVersion ?? "") ||
    (kind === "mod" && loader !== (targetLoader ?? ""));
  const count = (value: number) =>
    new Intl.NumberFormat(document.documentElement.lang || "en", {
      notation: "compact",
      maximumFractionDigits: 1,
    }).format(value);

  /** Сколько фильтров не «как у сборки» — число на кнопке «фильтры» в узком окне. */
  const activeFilters =
    genres.length +
    (gameVersion.trim() !== (target?.mcVersion ?? "") ? 1 : 0) +
    (kind === "mod" && loader !== (targetLoader ?? "") ? 1 : 0);

  useEffect(() => {
    if (!filtersOpen) return;
    const onKey = (event: KeyboardEvent) => event.key === "Escape" && setFiltersOpen(false);
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [filtersOpen]);

  function resetFilters() {
    setGenres([]);
    setGameVersion(target?.mcVersion ?? "");
    setLoader(targetLoader ?? "");
  }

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
    const key = `${kind}:${hit.source}:${hit.projectId}`;
    if (working.includes(key)) {
      return (
        <button type="button" className="button" disabled>
          {t("mods.installing")}
        </button>
      );
    }
    const isInstalled = installed.some(
      (item) =>
        item.kind === kind && item.source === hit.source && item.projectId === hit.projectId,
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
            onClick={() => run(key, () => removeMod(target.id, kind, hit.source, hit.projectId))}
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
        disabled={targetBusy || !targetFits}
        title={targetFits ? undefined : t("mods.vanillaTarget")}
        onClick={() =>
          run(key, () =>
            installMod(target.id, kind, hit.source, hit.projectId, hit.title, hit.iconUrl),
          )
        }
      >
        <DownloadIcon size={14} />
        {t("mods.install")}
      </button>
    );
  }

  // Жанры по группам: сначала сами жанры, потом особенности, разрешение, нагрузка.
  const groups = new Map<string, ModCategory[]>(GROUP_ORDER.map((group) => [group, []]));
  for (const category of categories) {
    const group = category.group ?? "categories";
    groups.set(group, [...(groups.get(group) ?? []), category]);
  }
  // Разрешения — по числу: 8x, 16x, 32x…, а не 128x, 16x, 256x.
  groups.get("resolutions")?.sort((a, b) => parseInt(a.id) - parseInt(b.id));
  for (const [group, list] of groups) if (list.length === 0) groups.delete(group);

  return (
    <section className="page mods-page">
      <header className="page-header">
        <h1 className="prompt">{t("mods.title")}</h1>
        {instances.length > 0 && (
          <div
            className="mods-target"
            title={t(kind === "mod" ? "mods.targetHint" : "mods.targetHintPacks")}
          >
            <span>{t("mods.target")}</span>
            <Dropdown<string>
              value={targetId ?? ""}
              label={t("mods.target")}
              options={instances.map((instance) => [
                instance.id,
                `${instance.name} · ${instance.mcVersion} ${catalogLoader(instance.loader) ?? "vanilla"}`,
              ])}
              onChange={(id) => {
                setTargetId(id);
                if (id) onSelect(id);
              }}
              className="align-right"
            />
          </div>
        )}
      </header>

      <div className={filtersOpen ? "catalog filters-open" : "catalog"}>
        {/* Затемнение под выдвинутыми фильтрами: клик мимо — закрыть. */}
        <div className="catalog-scrim" onClick={() => setFiltersOpen(false)} aria-hidden="true" />
        <aside className="catalog-filters" aria-label={t("mods.filters")}>
          <FilterGroup title={t("mods.sourceLabel")}>
            <div className="segmented" role="radiogroup" aria-label={t("mods.sourceLabel")}>
              <Liquid value={source} />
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
                    className={source === item ? "segment active" : "segment"}
                    onClick={() => setSource(item)}
                  >
                    {item === "modrinth" ? "Modrinth" : "CurseForge"}
                  </button>
                );
              })}
            </div>
          </FilterGroup>

          <FilterGroup title={t("mods.version")}>
            <input
              className="filter-input"
              value={gameVersion}
              placeholder={t("mods.anyVersion")}
              aria-label={t("mods.version")}
              spellCheck={false}
              onChange={(event) => setGameVersion(event.target.value)}
            />
          </FilterGroup>
          {kind === "mod" && (
            <FilterGroup title={t("mods.loader")}>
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
            </FilterGroup>
          )}

          {[...groups].map(([group, list]) => {
            const titleKey = `mods.group.${group}`;
            return (
              <GenreGroup
                key={`${source}:${kind}:${group}`}
                title={isKey(titleKey) ? t(titleKey) : group}
                categories={list}
                selected={genres}
                name={genreName}
                onToggle={toggleGenre}
              />
            );
          })}

          {filtered && (
            <button type="button" className="button filters-reset" onClick={resetFilters}>
              {t("mods.resetAll")}
            </button>
          )}
        </aside>

        <div className="catalog-results">
          <div className="catalog-kinds" role="tablist" aria-label={t("mods.kindLabel")}>
            <Liquid value={kind} />
            {CONTENT_KINDS.map((item) => (
              <button
                key={item}
                type="button"
                role="tab"
                aria-selected={kind === item}
                className={kind === item ? "pack-tab active" : "pack-tab"}
                onClick={() => setKind(item)}
              >
                {t(`mods.kind.${item}`)}
              </button>
            ))}
          </div>
          <div className="catalog-top">
            <div className="catalog-search-row">
              <label className="mods-search">
                <SearchIcon size={16} />
                <input
                  value={query}
                  placeholder={t("mods.search")}
                  spellCheck={false}
                  onChange={(event) => setQuery(event.target.value)}
                />
              </label>
              <button
                type="button"
                className="button filters-toggle"
                aria-expanded={filtersOpen}
                onClick={() => setFiltersOpen((open) => !open)}
              >
                <SlidersIcon size={14} />
                {t("mods.filters")}
                {activeFilters > 0 && <span className="filter-count">{activeFilters}</span>}
              </button>
            </div>
            {genres.length > 0 && (
              <div className="active-genres">
                {genres.map((id) => (
                  <button
                    key={id}
                    type="button"
                    className="chip"
                    onClick={() => toggleGenre(id)}
                    title={t("mods.remove")}
                  >
                    {genreName(id)}
                    <CloseIcon size={11} />
                  </button>
                ))}
                <button type="button" className="chip-reset" onClick={() => setGenres([])}>
                  {t("mods.reset")}
                </button>
              </div>
            )}
          </div>

          <div className="mods-scroll">
            {instances.length === 0 && <p className="mods-note">{t("mods.noTargetAny")}</p>}
            {kind === "mod" && target && !targetLoader && (
              <p className="mods-note">{t("mods.vanillaTarget")}</p>
            )}
            {kind === "shader" && target && !shaderMod && (
              <p className="pack-note warn">{t("mods.shaderHint")}</p>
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
        </div>
      </div>
    </section>
  );
}

function FilterGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="filter-group">
      <h3 className="filter-title">{title}</h3>
      {children}
    </div>
  );
}

interface GenreGroupProps {
  title: string;
  categories: ModCategory[];
  selected: string[];
  name: (id: string) => string;
  onToggle: (id: string) => void;
}

/** Группа жанров списком с галочками; длинная — с поиском по названию. */
function GenreGroup({ title, categories, selected, name, onToggle }: GenreGroupProps) {
  const t = useT();
  const [find, setFind] = useState("");
  const needle = find.trim().toLowerCase();
  const shown = needle
    ? categories.filter((category) => name(category.id).toLowerCase().includes(needle))
    : categories;
  const picked = categories.filter((category) => selected.includes(category.id)).length;

  return (
    <div className="filter-group">
      <h3 className="filter-title">
        {title}
        {picked > 0 && <span className="filter-count">{picked}</span>}
      </h3>
      {categories.length >= GENRE_FIND_FROM && (
        <input
          className="filter-input small"
          value={find}
          placeholder={t("mods.genreFind")}
          aria-label={t("mods.genreFind")}
          spellCheck={false}
          onChange={(event) => setFind(event.target.value)}
        />
      )}
      <div className="genre-list" role="group" aria-label={title}>
        {shown.map((category) => {
          const on = selected.includes(category.id);
          return (
            <button
              key={category.id}
              type="button"
              aria-pressed={on}
              className={on ? "genre-row active" : "genre-row"}
              onClick={() => onToggle(category.id)}
            >
              <span className="genre-check" aria-hidden="true">
                {on && <CheckIcon size={11} />}
              </span>
              <GenreIcon category={category} />
              <span className="genre-name">{name(category.id)}</span>
            </button>
          );
        })}
        {shown.length === 0 && <span className="genre-none">{t("mods.noGenres")}</span>}
      </div>
    </div>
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
  return <span className="genre-icon" />;
}

/** Иконка мода; нет — значок пазла. */
export function ModIcon({ url }: { url: string | null }) {
  return (
    <div className="mod-icon" style={url ? { backgroundImage: `url(${url})` } : undefined}>
      {!url && <PuzzleIcon size={22} />}
    </div>
  );
}
