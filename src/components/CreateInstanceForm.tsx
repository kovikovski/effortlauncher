import { useState, type FormEvent } from "react";
import type { VersionManifest } from "../api";
import { VersionSelect, defaultVersion } from "./VersionSelect";

interface Props {
  versions: VersionManifest | null;
  versionsError: string | null;
  onRetryVersions: () => void;
  /** Должна сама показать ошибку; форма очищается только при успехе. */
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

export function CreateInstanceForm({ versions, versionsError, onRetryVersions, onCreate }: Props) {
  const [name, setName] = useState("");
  const [pickedVersion, setPickedVersion] = useState("");
  const [busy, setBusy] = useState(false);

  // Пока пользователь ничего не выбрал, стоит последний релиз.
  const mcVersion = pickedVersion || defaultVersion(versions);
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
      <VersionSelect
        versions={versions}
        error={versionsError}
        onRetry={onRetryVersions}
        value={mcVersion}
        onChange={setPickedVersion}
      />
      <button type="submit" className="btn" disabled={!canSubmit}>
        Создать инстанс
      </button>
    </form>
  );
}
