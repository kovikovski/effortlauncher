import { useState, type FormEvent } from "react";

interface Props {
  /** Должна сама показать ошибку; форма очищается только при успехе. */
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

export function CreateInstanceForm({ onCreate }: Props) {
  const [name, setName] = useState("");
  const [mcVersion, setMcVersion] = useState("");
  const [busy, setBusy] = useState(false);

  const canSubmit = name.trim() !== "" && mcVersion.trim() !== "" && !busy;

  async function submit(event: FormEvent) {
    event.preventDefault();
    if (!canSubmit) return;
    setBusy(true);
    try {
      if (await onCreate(name, mcVersion)) {
        setName("");
        setMcVersion("");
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
        placeholder="Название"
        maxLength={64}
        aria-label="Название инстанса"
      />
      {/* Версия пока вводится текстом; список версий из манифеста появится на этапе 2. */}
      <input
        value={mcVersion}
        onChange={(event) => setMcVersion(event.currentTarget.value)}
        placeholder="Версия, например 1.21.4"
        maxLength={64}
        aria-label="Версия Minecraft"
      />
      <button type="submit" disabled={!canSubmit}>
        Создать инстанс
      </button>
    </form>
  );
}
