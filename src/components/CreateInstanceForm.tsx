import { useEffect, useState, type FormEvent } from "react";
import {
  asAppError,
  listVersions,
  loaderVersions,
  playerSupported,
  type AppError,
  type Instance,
  type Loader,
  type LoaderVersion,
  type ModLoaderKind,
  type VersionManifest,
} from "../api";
import { describeError, useT, versionLabel, type Key } from "../i18n";
import { Dropdown } from "./Dropdown";

/** Ядра в выборе. */
type LoaderChoice = "vanilla" | "fabric" | "forge" | "neoForge";

const LOADERS: [LoaderChoice, Key, boolean][] = [
  ["vanilla", "create.loaderVanilla", true],
  ["fabric", "create.loaderFabric", true],
  ["forge", "create.loaderForge", true],
  ["neoForge", "create.loaderNeoForge", true],
];

interface Props {
  /** Есть — форма меняет этот инстанс: поля заполнены его названием, версией и ядром. */
  initial?: Instance;
  /** Должна сама показать ошибку; новая форма очищается только при успехе. */
  /** `player` — галочка «плеер в игре» (только у новой сборки и только если мод есть). */
  onSubmit: (name: string, mcVersion: string, loader: Loader, player: boolean) => Promise<boolean>;
}

export function CreateInstanceForm({ initial, onSubmit }: Props) {
  const t = useT();
  const [manifest, setManifest] = useState<VersionManifest | null>(null);
  const [loadError, setLoadError] = useState<AppError | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [name, setName] = useState(initial?.name ?? "");
  const [mcVersion, setMcVersion] = useState(initial?.mcVersion ?? "");
  const [loaderKind, setLoaderKind] = useState<LoaderChoice>(initial?.loader.kind ?? "vanilla");
  const [loaderVersion, setLoaderVersion] = useState(
    initial && initial.loader.kind !== "vanilla" ? initial.loader.version : "",
  );
  const loader = useLoaderVersions(loaderKind, mcVersion, setLoaderVersion);
  // Свежая стабильная версия ядра — и старее ли её выбранная (сборка создана давно).
  const newestStable = loader.versions?.find((version) => version.stable)?.version;
  const versionIndex = (version: string | undefined) =>
    loader.versions?.findIndex((item) => item.version === version) ?? -1;
  const outdated =
    initial !== undefined &&
    newestStable !== undefined &&
    versionIndex(loaderVersion) > versionIndex(newestStable);
  const [busy, setBusy] = useState(false);
  const [player, setPlayer] = useState(true);
  /** Есть ли мод «плеер в игре» под выбранные версию и ядро. */
  const [playerAvailable, setPlayerAvailable] = useState(false);

  function loadVersions() {
    setLoadError(null);
    listVersions()
      .then((loaded) => {
        setManifest(loaded);
        // По умолчанию — последний релиз; уже выбранное не сбрасываем.
        setMcVersion((current) => current || loaded.latest.release);
        // Инстанс на снапшоте: без «всех версий» его версии не было бы в списке.
        const current = loaded.versions.find((version) => version.id === initial?.mcVersion);
        if (current && current.type !== "release") setShowAll(true);
      })
      .catch((err) => setLoadError(asAppError(err)));
  }

  useEffect(loadVersions, []);

  function toggleShowAll(checked: boolean) {
    setShowAll(checked);
    // Выбранный снапшот пропадёт из списка — возвращаемся к последнему релизу.
    const selected = manifest?.versions.find((version) => version.id === mcVersion);
    if (!checked && manifest && selected?.type !== "release") {
      setMcVersion(manifest.latest.release);
    }
  }

  const chosenLoader: Loader | null =
    loaderKind === "vanilla"
      ? { kind: "vanilla" }
      : loaderVersion
        ? { kind: loaderKind, version: loaderVersion }
        : null;

  // Мод плеера есть не под всё: спрашиваем бэкенд при каждой смене версии или ядра.
  const loaderKey = JSON.stringify(chosenLoader);
  useEffect(() => {
    if (initial || !mcVersion || !chosenLoader) {
      setPlayerAvailable(false);
      return;
    }
    let current = true;
    playerSupported(mcVersion, chosenLoader)
      .then((supported) => current && setPlayerAvailable(supported))
      .catch(() => current && setPlayerAvailable(false));
    return () => {
      current = false;
    };
  }, [mcVersion, loaderKey]);

  const visible =
    manifest?.versions.filter((version) => showAll || version.type === "release") ?? [];
  const unchanged =
    initial !== undefined &&
    (name.trim() || mcVersion) === initial.name &&
    mcVersion === initial.mcVersion &&
    JSON.stringify(chosenLoader) === JSON.stringify(initial.loader);
  const canSubmit = mcVersion !== "" && chosenLoader !== null && !busy && !unchanged;

  // Список от новых к старым: дальше по списку — значит старше.
  const position = (id: string) =>
    manifest?.versions.findIndex((version) => version.id === id) ?? -1;
  const downgrade =
    initial !== undefined &&
    position(initial.mcVersion) >= 0 &&
    position(mcVersion) > position(initial.mcVersion);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit || !chosenLoader) return;
    setBusy(true);
    try {
      // Без названия инстанс называется по версии: «26.3».
      const withPlayer = !initial && playerAvailable && player;
      if (
        (await onSubmit(name.trim() || mcVersion, mcVersion, chosenLoader, withPlayer)) &&
        !initial
      ) {
        setName("");
      }
    } finally {
      setBusy(false);
    }
  }

  const loaderName = t(
    LOADERS.find(([kind]) => kind === loaderKind)?.[1] ?? "create.loaderVanilla",
  );

  return (
    <form className="create-form" onSubmit={submit}>
      <input
        value={name}
        onChange={(event) => setName(event.currentTarget.value)}
        placeholder={t("create.namePlaceholder")}
        maxLength={64}
        autoFocus
        aria-label={t("create.nameLabel")}
      />

      {manifest ? (
        <>
          <Dropdown<string>
            value={mcVersion}
            label={t("create.versionLabel")}
            options={visible.map((version) => [version.id, versionLabel(version, manifest, t)])}
            onChange={setMcVersion}
          />
          <label className="checkbox">
            <input
              type="checkbox"
              checked={showAll}
              onChange={(event) => toggleShowAll(event.currentTarget.checked)}
            />
            {t("create.showAll")}
          </label>
          {downgrade && (
            <p className="form-warning" role="note">
              {t("create.downgradeWarning")}
            </p>
          )}
        </>
      ) : loadError ? (
        <div className="versions-error" role="alert">
          <span>{t("create.versionsFailed", { detail: describeError(loadError, t) })}</span>
          <button type="button" onClick={loadVersions}>
            {t("create.retry")}
          </button>
        </div>
      ) : (
        <span className="versions-loading">{t("create.loadingVersions")}</span>
      )}

      <div className="loader-field">
        <span className="loader-label">{t("create.loaderLabel")}</span>
        <div className="choice" role="radiogroup" aria-label={t("create.loaderLabel")}>
          {LOADERS.map(([kind, label, ready]) => (
            <button
              key={kind}
              type="button"
              role="radio"
              aria-checked={kind === loaderKind}
              disabled={!ready}
              title={ready ? undefined : t("create.loaderSoon")}
              className={`choice-option ${kind === loaderKind ? "active" : ""}`}
              onClick={() => setLoaderKind(kind)}
            >
              <span className="mark" aria-hidden="true">
                {kind === loaderKind ? "●" : "○"}
              </span>
              {t(label)}
              {!ready && <span className="loader-soon">{t("create.loaderSoon")}</span>}
            </button>
          ))}
        </div>
      </div>

      {loaderKind !== "vanilla" &&
        (loader.versions === null ? (
          loader.error ? (
            <p className="form-error">
              {t("create.loaderFailed", {
                loader: loaderName,
                detail: describeError(loader.error, t),
              })}
            </p>
          ) : (
            <span className="versions-loading">
              {t("create.loaderLoading", { loader: loaderName })}
            </span>
          )
        ) : loader.versions.length === 0 ? (
          <p className="form-warning" role="note">
            {t("create.loaderUnsupported", { loader: loaderName, version: mcVersion })}
          </p>
        ) : (
          <>
            <Dropdown<string>
              value={loaderVersion}
              label={t("create.loaderVersionLabel", { loader: loaderName })}
              options={loader.versions.map((version) => [
                version.version,
                `${loaderName} ${version.version}${version.stable ? "" : ` · ${t("create.loaderBeta")}`}`,
              ])}
              onChange={setLoaderVersion}
            />
            {newestStable === undefined && (
              <p className="form-warning" role="note">
                {t("create.loaderOnlyBeta", { loader: loaderName, version: mcVersion })}
              </p>
            )}
            {outdated && newestStable && (
              <p className="loader-newer" role="note">
                {t("create.loaderNewer", { loader: loaderName, version: newestStable })}
                <button type="button" onClick={() => setLoaderVersion(newestStable)}>
                  {t("create.loaderUpdate")}
                </button>
              </p>
            )}
          </>
        ))}

      {!initial && playerAvailable && (
        <label className="checkbox create-player" title={t("create.playerHint")}>
          <input
            type="checkbox"
            checked={player}
            onChange={(event) => setPlayer(event.currentTarget.checked)}
          />
          <span>
            {t("create.player")}
            <span className="create-player-hint">{t("create.playerHint")}</span>
          </span>
        </label>
      )}

      <button type="submit" disabled={!canSubmit}>
        {initial ? t("create.save") : t("create.submit")}
      </button>
    </form>
  );
}

/**
 * Версии ядра под выбранную версию игры. Сменилась версия игры или ядро — список заново;
 * выбранная версия ядра остаётся, если она есть в новом списке, иначе — последняя стабильная.
 */
function useLoaderVersions(
  kind: LoaderChoice,
  mcVersion: string,
  setVersion: (update: (current: string) => string) => void,
) {
  const [versions, setVersions] = useState<LoaderVersion[] | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  useEffect(() => {
    setVersions(null);
    setError(null);
    if (kind === "vanilla" || !mcVersion) return;
    let cancelled = false;
    loaderVersions(kind satisfies ModLoaderKind, mcVersion)
      .then((list) => {
        if (cancelled) return;
        setVersions(list);
        setVersion((current) =>
          list.some((version) => version.version === current)
            ? current
            : ((list.find((version) => version.stable) ?? list[0])?.version ?? ""),
        );
      })
      .catch((err) => !cancelled && setError(asAppError(err)));
    return () => {
      cancelled = true;
    };
  }, [kind, mcVersion, setVersion]);

  return { versions, error };
}
