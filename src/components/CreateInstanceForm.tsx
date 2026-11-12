import { useEffect, useState, type FormEvent } from "react";
import {
  asAppError,
  listVersions,
  type AppError,
  type Instance,
  type VersionManifest,
} from "../api";
import { describeError, useT, versionLabel } from "../i18n";

interface Props {
  /** Есть — форма меняет этот инстанс: поля заполнены его названием и версией. */
  initial?: Instance;
  /** Должна сама показать ошибку; новая форма очищается только при успехе. */
  onSubmit: (name: string, mcVersion: string) => Promise<boolean>;
}

export function CreateInstanceForm({ initial, onSubmit }: Props) {
  const t = useT();
  const [manifest, setManifest] = useState<VersionManifest | null>(null);
  const [loadError, setLoadError] = useState<AppError | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [name, setName] = useState(initial?.name ?? "");
  const [mcVersion, setMcVersion] = useState(initial?.mcVersion ?? "");
  const [busy, setBusy] = useState(false);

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

  const visible =
    manifest?.versions.filter((version) => showAll || version.type === "release") ?? [];
  const unchanged =
    initial !== undefined &&
    (name.trim() || mcVersion) === initial.name &&
    mcVersion === initial.mcVersion;
  const canSubmit = mcVersion !== "" && !busy && !unchanged;

  // Список от новых к старым: дальше по списку — значит старше.
  const position = (id: string) =>
    manifest?.versions.findIndex((version) => version.id === id) ?? -1;
  const downgrade =
    initial !== undefined &&
    position(initial.mcVersion) >= 0 &&
    position(mcVersion) > position(initial.mcVersion);

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    try {
      // Без названия инстанс называется по версии: «26.3».
      if ((await onSubmit(name.trim() || mcVersion, mcVersion)) && !initial) {
        setName("");
      }
    } finally {
      setBusy(false);
    }
  }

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
          <select
            value={mcVersion}
            onChange={(event) => setMcVersion(event.currentTarget.value)}
            aria-label={t("create.versionLabel")}
          >
            {visible.map((version) => (
              <option key={version.id} value={version.id}>
                {versionLabel(version, manifest, t)}
              </option>
            ))}
          </select>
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

      <button type="submit" disabled={!canSubmit}>
        {initial ? t("create.save") : t("create.submit")}
      </button>
    </form>
  );
}
