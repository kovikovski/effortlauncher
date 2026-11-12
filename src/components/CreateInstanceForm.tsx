import { useState, type FormEvent } from "react";
import type { VersionEntry, VersionKind, VersionManifest } from "../api";

interface Props {
  /** `null`, пока список версий не загрузился (или не загрузился вовсе — тогда есть `versionsError`). */
  versions: VersionManifest | null;
  versionsError: string | null;
  onRetryVersions: () => void;
  /** Должна сама показать ошибку; форма очищается только при успехе. */
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

const KIND_LABEL: Record<VersionKind, string> = {
  release: "",
  snapshot: " — снапшот",
  old_beta: " — бета",
  old_alpha: " — альфа",
  unknown: "",
};

export function CreateInstanceForm({ versions, versionsError, onRetryVersions, onCreate }: Props) {
  const [name, setName] = useState("");
  const [pickedVersion, setPickedVersion] = useState("");
  const [showAll, setShowAll] = useState(false);
  const [busy, setBusy] = useState(false);

  // По умолчанию в списке только релизы: снапшотов и древних версий в разы больше,
  // а нужны они редко.
  const visible: VersionEntry[] =
    versions?.versions.filter((version) => showAll || version.type === "release") ?? [];

  // Пока пользователь ничего не выбрал (или выбранное скрылось после снятия галочки),
  // стоит последний релиз. Считается на лету — отдельное состояние и эффект не нужны.
  const mcVersion = visible.some((version) => version.id === pickedVersion)
    ? pickedVersion
    : (visible.find((version) => version.id === versions?.latest.release)?.id ??
      visible[0]?.id ??
      "");

  const canSubmit = name.trim() !== "" && mcVersion !== "" && !busy;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    try {
      if (await onCreate(name, mcVersion)) {
        setName("");
        setPickedVersion("");
      }
    } finally {
      setBusy(false);
    }
  }

  return (
    <form className="create-form" onSubmit={submit}>
      <input
        type="text"
        value={name}
        onChange={(event) => setName(event.currentTarget.value)}
        placeholder="Название"
        maxLength={64}
        aria-label="Название инстанса"
      />

      {versions ? (
        <>
          <select
            value={mcVersion}
            onChange={(event) => setPickedVersion(event.currentTarget.value)}
            aria-label="Версия Minecraft"
          >
            {visible.map((version) => (
              <option key={version.id} value={version.id}>
                {version.id}
                {KIND_LABEL[version.type]}
              </option>
            ))}
          </select>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={showAll}
              onChange={(event) => setShowAll(event.currentTarget.checked)}
            />
            Снапшоты и старые версии
          </label>
        </>
      ) : versionsError ? (
        <>
          <p className="hint" role="alert">
            Список версий не загрузился: {versionsError}
          </p>
          <button type="button" onClick={onRetryVersions}>
            Повторить
          </button>
        </>
      ) : (
        <p className="hint">Загружаю список версий…</p>
      )}

      <button type="submit" disabled={!canSubmit}>
        Создать инстанс
      </button>
    </form>
  );
}
