import { useCallback, useEffect, useRef, useState } from "react";
import {
  asAppError,
  CONTENT_KINDS,
  deleteContent,
  describeInstance,
  instanceContent,
  playerSupported,
  setContentEnabled,
  setInstancePlayer,
  type AppError,
  type ContentItem,
  type ContentKind,
  type Instance,
} from "../api";
import { contentTitle as title, hasShaderMod as findShaderMod } from "../content";
import { fileSize, useT } from "../i18n";
import {
  BoxIcon,
  EditIcon,
  FolderIcon,
  PlusIcon,
  PuzzleIcon,
  ResetIcon,
  SearchIcon,
  SparkIcon,
  TrashIcon,
} from "./icons";
import { IconPicker, InstanceIcon } from "./InstanceIcon";
import { catalogLoader, ModIcon } from "./ModsPage";

/** Папки, где лежит содержимое, — для подсказки «положи файлы в папку …». */
const FOLDERS: Record<ContentKind, string> = {
  mod: "mods",
  resourcepack: "resourcepacks",
  shader: "shaderpacks",
};

type Show = "all" | "on" | "off";

interface Props {
  instances: Instance[];
  /** С какой сборки начинаем — выбранной на «играть». */
  selectedId: string | null;
  /** Сборки, которые сейчас готовятся или играют: их содержимое не трогаем. */
  busyIds: string[];
  /** Бэкенд вернул обновлённую сборку (название, описание, картинка). */
  onInstanceChange: (instance: Instance) => void;
  /** Окно «изменить» — там версия игры и ядро. */
  onEdit: (instance: Instance) => void;
  onOpenFolder: (instance: Instance) => void;
  /** «Добавить из каталога»: страница «моды» с этой сборкой и этим типом. */
  onBrowse: (instance: Instance, kind: ContentKind) => void;
  onError: (error: AppError) => void;
}

/**
 * Страница «сборки»: слева список сборок, справа выбранная — картинка, название и описание
 * правятся прямо на месте, ниже её моды, ресурспаки и шейдеры (и поставленные лаунчером,
 * и положенные руками) с включением, выключением и удалением в корзину.
 */
export function PacksPage({
  instances,
  selectedId,
  busyIds,
  onInstanceChange,
  onEdit,
  onOpenFolder,
  onBrowse,
  onError,
}: Props) {
  const t = useT();
  const [currentId, setCurrentId] = useState<string | null>(
    () => instances.find((item) => item.id === selectedId)?.id ?? instances[0]?.id ?? null,
  );
  const current = instances.find((item) => item.id === currentId) ?? instances[0] ?? null;

  if (!current) {
    return (
      <section className="page">
        <header className="page-header">
          <h1 className="prompt">{t("packs.title")}</h1>
        </header>
        <p className="packs-empty">{t("packs.empty")}</p>
      </section>
    );
  }

  return (
    <section className="page packs-page">
      <header className="page-header">
        <h1 className="prompt">{t("packs.title")}</h1>
      </header>
      <div className="packs">
        <nav className="packs-list" aria-label={t("packs.list")}>
          {instances.map((instance) => (
            <button
              key={instance.id}
              type="button"
              className={instance.id === current.id ? "packs-item active" : "packs-item"}
              aria-current={instance.id === current.id}
              // В узком окне список — одни картинки: название видно при наведении.
              title={instance.name}
              onClick={() => setCurrentId(instance.id)}
            >
              {instance.icon ? (
                <InstanceIcon instance={instance} className="packs-item-icon" />
              ) : (
                <span className="packs-item-icon blank" aria-hidden="true">
                  <BoxIcon size={15} />
                </span>
              )}
              <span className="packs-item-text">
                <span className="packs-item-name">{instance.name}</span>
                <span className="packs-item-version">
                  {instance.mcVersion} {catalogLoader(instance.loader) ?? "vanilla"}
                </span>
              </span>
            </button>
          ))}
        </nav>
        <PackDetail
          // Своё состояние (поля, вкладка, фильтр) — у каждой сборки заново.
          key={current.id}
          instance={current}
          busy={busyIds.includes(current.id)}
          onInstanceChange={onInstanceChange}
          onEdit={onEdit}
          onOpenFolder={onOpenFolder}
          onBrowse={onBrowse}
          onError={onError}
        />
      </div>
    </section>
  );
}

interface DetailProps extends Omit<Props, "instances" | "selectedId" | "busyIds"> {
  instance: Instance;
  busy: boolean;
}

function PackDetail({
  instance,
  busy,
  onInstanceChange,
  onEdit,
  onOpenFolder,
  onBrowse,
  onError,
}: DetailProps) {
  const t = useT();
  const [tab, setTab] = useState<ContentKind>("mod");
  const [items, setItems] = useState<ContentItem[] | null>(null);
  const [filter, setFilter] = useState("");
  const [show, setShow] = useState<Show>("all");
  const [working, setWorking] = useState<string[]>([]);

  const load = useCallback(() => {
    instanceContent(instance.id)
      .then(setItems)
      .catch((err) => onError(asAppError(err)));
  }, [instance.id]);

  // Человек мог закинуть файлы в папку, пока окно было свёрнуто, — перечитываем, когда
  // лаунчер снова в фокусе.
  useEffect(() => {
    load();
    window.addEventListener("focus", load);
    return () => window.removeEventListener("focus", load);
  }, [load]);

  async function run(key: string, work: () => Promise<void>) {
    setWorking((list) => [...list, key]);
    try {
      await work();
    } catch (err) {
      onError(asAppError(err));
    } finally {
      setWorking((list) => list.filter((item) => item !== key));
      load();
    }
  }

  function toggle(item: ContentItem) {
    // Сразу показываем новое состояние — переименование файла быстрое, а ответа ждать
    // заметно глазу.
    setItems(
      (list) =>
        list?.map((other) => (other === item ? { ...other, enabled: !item.enabled } : other)) ??
        null,
    );
    void run(`${item.kind}:${item.name}`, () =>
      setContentEnabled(instance.id, item.kind, item.name, !item.enabled),
    );
  }

  const all = items ?? [];
  const ofTab = all.filter((item) => item.kind === tab);
  const needle = filter.trim().toLowerCase();
  const shown = ofTab.filter(
    (item) =>
      (show === "all" || item.enabled === (show === "on")) &&
      (!needle ||
        title(item).toLowerCase().includes(needle) ||
        item.name.toLowerCase().includes(needle)),
  );
  const loader = catalogLoader(instance.loader);
  const hasShaderMod = findShaderMod(all);

  return (
    <div className="pack-detail">
      <PackHead
        instance={instance}
        busy={busy}
        onInstanceChange={onInstanceChange}
        onEdit={onEdit}
        onOpenFolder={onOpenFolder}
        onError={onError}
      />

      <div className="pack-tabs" role="tablist">
        {CONTENT_KINDS.map((kind) => {
          const list = all.filter((item) => item.kind === kind);
          return (
            <button
              key={kind}
              type="button"
              role="tab"
              aria-selected={tab === kind}
              className={tab === kind ? "pack-tab active" : "pack-tab"}
              onClick={() => setTab(kind)}
            >
              {t(`mods.kind.${kind}`)}
              <span className="pack-tab-count">{items ? list.length : "…"}</span>
            </button>
          );
        })}
        <button
          type="button"
          className="play mod-install pack-add"
          onClick={() => onBrowse(instance, tab)}
          title={t("packs.add")}
          aria-label={t("packs.add")}
        >
          <PlusIcon size={14} />
          <span className="pack-add-text">{t("packs.add")}</span>
        </button>
      </div>

      <div className="pack-tools">
        <label className="mods-search pack-filter">
          <SearchIcon size={14} />
          <input
            value={filter}
            placeholder={t("packs.filter")}
            spellCheck={false}
            onChange={(event) => setFilter(event.target.value)}
          />
        </label>
        <div className="segmented pack-show" role="radiogroup">
          {(
            [
              ["all", "packs.showAll"],
              ["on", "packs.showOn"],
              ["off", "packs.showOff"],
            ] as const
          ).map(([value, label]) => (
            <button
              key={value}
              type="button"
              role="radio"
              aria-checked={show === value}
              className={show === value ? "segment active" : "segment"}
              onClick={() => setShow(value)}
            >
              {t(label)}
            </button>
          ))}
        </div>
        <span className="pack-count">
          {t("packs.count", {
            on: ofTab.filter((item) => item.enabled).length,
            total: ofTab.length,
          })}
        </span>
        <button
          type="button"
          className="icon-button"
          onClick={load}
          aria-label={t("packs.refresh")}
          title={t("packs.refresh")}
        >
          <ResetIcon size={15} />
        </button>
      </div>

      <div className="pack-scroll">
        {busy && <p className="pack-note">{t("packs.busy")}</p>}
        {tab === "mod" && !loader && ofTab.length > 0 && (
          <p className="pack-note warn">{t("packs.vanillaMods")}</p>
        )}
        {tab === "shader" && ofTab.length > 0 && !hasShaderMod && (
          <p className="pack-note warn">{t("packs.noShaderMod")}</p>
        )}

        {items && ofTab.length === 0 && (
          <p className="pack-note">{t("packs.emptyKind", { folder: FOLDERS[tab] })}</p>
        )}
        {items && ofTab.length > 0 && shown.length === 0 && (
          <p className="pack-note">{t("packs.nothingFound")}</p>
        )}

        <ul className="content-list">
          {shown.map((item) => {
            const key = `${item.kind}:${item.name}`;
            const pending = working.includes(key);
            return (
              <li key={key} className={item.enabled ? "content-row" : "content-row off"}>
                <button
                  type="button"
                  role="switch"
                  aria-checked={item.enabled}
                  className="switch"
                  disabled={busy || pending}
                  onClick={() => toggle(item)}
                  aria-label={t(item.enabled ? "packs.disable" : "packs.enable")}
                  title={t(item.enabled ? "packs.disable" : "packs.enable")}
                >
                  <span className="switch-knob" />
                </button>
                <ContentIcon item={item} />
                <div className="content-text">
                  <div className="content-head">
                    <span className="content-title">{title(item)}</span>
                    {item.installed?.dependency && (
                      <span className="content-tag" title={t("packs.dependencyHint")}>
                        {t("packs.dependency")}
                      </span>
                    )}
                    {!item.installed && (
                      <span className="content-tag manual" title={t("packs.manualHint")}>
                        {t("packs.manual")}
                      </span>
                    )}
                    {item.directory && (
                      <span className="content-tag" title={t("packs.folderHint")}>
                        {t("packs.folder")}
                      </span>
                    )}
                  </div>
                  <span className="content-file">
                    {item.installed && `${item.installed.versionNumber} · `}
                    {item.name}
                    {item.size !== null && ` · ${fileSize(item.size, t)}`}
                  </span>
                </div>
                <button
                  type="button"
                  className="icon-button danger"
                  disabled={busy || pending}
                  onClick={() => run(key, () => deleteContent(instance.id, item.kind, item.name))}
                  aria-label={t("packs.delete")}
                  title={t("packs.delete")}
                >
                  <TrashIcon size={15} />
                </button>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}

interface HeadProps {
  instance: Instance;
  busy: boolean;
  onInstanceChange: (instance: Instance) => void;
  onEdit: (instance: Instance) => void;
  onOpenFolder: (instance: Instance) => void;
  onError: (error: AppError) => void;
}

/** Картинка, название и описание — правятся прямо здесь, сохраняются, когда уходишь из поля. */
function PackHead({ instance, busy, onInstanceChange, onEdit, onOpenFolder, onError }: HeadProps) {
  const t = useT();
  const [name, setName] = useState(instance.name);
  const [description, setDescription] = useState(instance.description);
  const [saved, setSaved] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  /** Есть ли мод «плеер в игре» под ядро и версию этой сборки. */
  const [playerAvailable, setPlayerAvailable] = useState(false);

  useEffect(() => {
    let current = true;
    playerSupported(instance.mcVersion, instance.loader)
      .then((supported) => current && setPlayerAvailable(supported))
      .catch(() => current && setPlayerAvailable(false));
    return () => {
      current = false;
    };
  }, [instance.mcVersion, JSON.stringify(instance.loader)]);

  async function togglePlayer() {
    try {
      onInstanceChange(await setInstancePlayer(instance.id, !instance.player));
    } catch (err) {
      onError(asAppError(err));
    }
  }

  useEffect(() => () => window.clearTimeout(timer.current), []);

  async function save() {
    const trimmed = name.trim();
    if (!trimmed) {
      setName(instance.name); // пустое название не сохраняем — возвращаем прежнее
      return;
    }
    if (trimmed === instance.name && description.trim() === instance.description) return;
    try {
      const updated = await describeInstance(instance.id, trimmed, description);
      onInstanceChange(updated);
      setName(updated.name);
      setDescription(updated.description);
      setSaved(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setSaved(false), 1600);
    } catch (err) {
      onError(asAppError(err));
    }
  }

  return (
    <div className="pack-head">
      <IconPicker instance={instance} onChange={onInstanceChange} compact />
      <div className="pack-fields">
        <input
          className="pack-name"
          value={name}
          maxLength={64}
          aria-label={t("packs.name")}
          spellCheck={false}
          onChange={(event) => setName(event.target.value)}
          onBlur={save}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
            if (event.key === "Escape") {
              setName(instance.name);
              event.currentTarget.blur();
            }
          }}
        />
        <textarea
          className="pack-description"
          value={description}
          rows={2}
          maxLength={1000}
          placeholder={t("packs.descriptionPlaceholder")}
          aria-label={t("packs.description")}
          onChange={(event) => setDescription(event.target.value)}
          onBlur={save}
        />
        <div className="pack-meta">
          <code className="pack-version">
            $ {instance.mcVersion} {catalogLoader(instance.loader) ?? "vanilla"}
            {instance.loader.kind !== "vanilla" && ` ${instance.loader.version}`}
          </code>
          <button type="button" className="button" disabled={busy} onClick={() => onEdit(instance)}>
            <EditIcon size={13} />
            {t("packs.versionLoader")}
          </button>
          <button type="button" className="button" onClick={() => onOpenFolder(instance)}>
            <FolderIcon size={13} />
            {t("instances.openFolder")}
          </button>
          {saved && <span className="pack-saved">{t("packs.saved")}</span>}
        </div>
        {playerAvailable && (
          <div className="pack-player" title={t("packs.playerHint")}>
            <button
              type="button"
              role="switch"
              aria-checked={instance.player}
              className="switch"
              disabled={busy}
              onClick={togglePlayer}
              aria-label={t("packs.player")}
            >
              <span className="switch-knob" />
            </button>
            <span className="pack-player-label">{t("packs.player")}</span>
          </div>
        )}
      </div>
    </div>
  );
}

/** Значок: у поставленного лаунчером — картинка из каталога, у прочих — по типу. */
function ContentIcon({ item }: { item: ContentItem }) {
  if (item.installed?.iconUrl) return <ModIcon url={item.installed.iconUrl} />;
  return (
    <div className="mod-icon" aria-hidden="true">
      {item.kind === "mod" ? (
        <PuzzleIcon size={20} />
      ) : item.kind === "shader" ? (
        <SparkIcon size={20} />
      ) : (
        <BoxIcon size={20} />
      )}
    </div>
  );
}
