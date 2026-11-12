import { useEffect, useState, type FormEvent } from "react";
import { asAppError, listVersions, type AppError, type VersionManifest } from "../api";
import { describeError, useT, versionLabel } from "../i18n";

interface Props {
  /** Должна сама показать ошибку; форма очищается только при успехе. */
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

export function CreateInstanceForm({ onCreate }: Props) {
  const t = useT();
  const [manifest, setManifest] = useState<VersionManifest | null>(null);
  const [loadError, setLoadError] = useState<AppError | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [name, setName] = useState("");
  const [mcVersion, setMcVersion] = useState("");
  const [busy, setBusy] = useState(false);

  function loadVersions() {
    setLoadError(null);
    listVersions()
      .then((loaded) => {
        setManifest(loaded);
        // По умолчанию — последний релиз; уже выбранное не сбрасываем.
        setMcVersion((current) => current || loaded.latest.release);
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
  const canSubmit = mcVersion !== "" && !busy;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    try {
      // Без названия инстанс называется по версии: «26.3».
      if (await onCreate(name.trim() || mcVersion, mcVersion)) {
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
        {t("create.submit")}
      </button>
    </form>
  );
}
