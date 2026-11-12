import { useEffect, useState, type FormEvent } from "react";
import { errorText, listVersions, type VersionEntry, type VersionManifest } from "../api";

interface Props {
  /** Должна сама показать ошибку; форма очищается только при успехе. */
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

const KIND_LABELS: Partial<Record<string, string>> = {
  snapshot: "снапшот",
  old_beta: "бета",
  old_alpha: "альфа",
};

export function CreateInstanceForm({ onCreate }: Props) {
  const [manifest, setManifest] = useState<VersionManifest | null>(null);
  const [loadError, setLoadError] = useState<string | null>(null);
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
      .catch((err) => setLoadError(errorText(err)));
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
        placeholder="Название (необязательно)"
        maxLength={64}
        aria-label="Название инстанса"
      />

      {manifest ? (
        <>
          <select
            value={mcVersion}
            onChange={(event) => setMcVersion(event.currentTarget.value)}
            aria-label="Версия Minecraft"
          >
            {visible.map((version) => (
              <option key={version.id} value={version.id}>
                {versionLabel(version, manifest)}
              </option>
            ))}
          </select>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={showAll}
              onChange={(event) => toggleShowAll(event.currentTarget.checked)}
            />
            Снапшоты и старые версии
          </label>
        </>
      ) : loadError ? (
        <div className="versions-error" role="alert">
          <span>Список версий не загрузился: {loadError}</span>
          <button type="button" onClick={loadVersions}>
            Повторить
          </button>
        </div>
      ) : (
        <span className="versions-loading">Загружаю список версий…</span>
      )}

      <button type="submit" disabled={!canSubmit}>
        Создать инстанс
      </button>
    </form>
  );
}

function versionLabel(version: VersionEntry, manifest: VersionManifest): string {
  if (version.id === manifest.latest.release) return `${version.id} — последний релиз`;
  if (version.id === manifest.latest.snapshot) return `${version.id} — последний снапшот`;
  const kind = KIND_LABELS[version.type];
  return kind ? `${version.id} (${kind})` : version.id;
}
