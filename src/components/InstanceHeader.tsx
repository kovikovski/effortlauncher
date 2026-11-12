import { useState, type FormEvent } from "react";
import type { Instance, VersionManifest } from "../api";
import { VersionSelect } from "./VersionSelect";

interface Props {
  instance: Instance;
  versions: VersionManifest | null;
  versionsError: string | null;
  onRetryVersions: () => void;
  /** Идёт подготовка к запуску — в это время инстанс нельзя ни менять, ни удалять. */
  launching: boolean;
  onPlay: () => void;
  onOpenFolder: () => void;
  /** Обе должны сами показать ошибку и вернуть `false`, если не получилось. */
  onUpdate: (name: string, mcVersion: string) => Promise<boolean>;
  onDelete: () => Promise<boolean>;
}

type Mode = "view" | "edit" | "confirm-delete";

/** Шапка выбранного инстанса: название, «Играть», изменение и удаление. */
export function InstanceHeader({
  instance,
  versions,
  versionsError,
  onRetryVersions,
  launching,
  onPlay,
  onOpenFolder,
  onUpdate,
  onDelete,
}: Props) {
  const [mode, setMode] = useState<Mode>("view");
  const [name, setName] = useState(instance.name);
  const [mcVersion, setMcVersion] = useState(instance.mcVersion);
  const [busy, setBusy] = useState(false);

  function startEdit() {
    setName(instance.name);
    setMcVersion(instance.mcVersion);
    setMode("edit");
  }

  async function save(event: FormEvent) {
    event.preventDefault();
    if (busy || name.trim() === "") return;
    setBusy(true);
    try {
      if (await onUpdate(name, mcVersion)) setMode("view");
    } finally {
      setBusy(false);
    }
  }

  async function remove() {
    if (busy) return;
    setBusy(true);
    try {
      // При успехе шапка исчезнет вместе с инстансом; при ошибке возвращаемся к обычному виду.
      if (!(await onDelete())) setMode("view");
    } finally {
      setBusy(false);
    }
  }

  if (mode === "edit") {
    return (
      <form className="main-header edit-form" onSubmit={save}>
        <div className="edit-fields">
          <input
            type="text"
            value={name}
            onChange={(event) => setName(event.currentTarget.value)}
            maxLength={64}
            aria-label="Название инстанса"
            autoFocus
          />
          <VersionSelect
            versions={versions}
            error={versionsError}
            onRetry={onRetryVersions}
            value={mcVersion}
            onChange={setMcVersion}
          />
        </div>
        <div className="header-actions">
          <button type="submit" className="btn" disabled={busy || name.trim() === ""}>
            Сохранить
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setMode("view")}>
            Отмена
          </button>
        </div>
      </form>
    );
  }

  if (mode === "confirm-delete") {
    return (
      <header className="main-header">
        <div>
          <h2>Удалить «{instance.name}»?</h2>
          <p className="subtitle">Миры, моды и настройки этого инстанса удалятся навсегда.</p>
        </div>
        <div className="header-actions">
          <button type="button" className="btn danger" disabled={busy} onClick={remove}>
            Да, удалить
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setMode("view")}>
            Отмена
          </button>
        </div>
      </header>
    );
  }

  return (
    <header className="main-header">
      <div>
        <h2>{instance.name}</h2>
        <p className="subtitle">Minecraft {instance.mcVersion}</p>
      </div>
      <div className="header-actions">
        <button type="button" className="btn" onClick={onOpenFolder}>
          Папка
        </button>
        <button type="button" className="btn" disabled={launching} onClick={startEdit}>
          Изменить
        </button>
        <button
          type="button"
          className="btn"
          disabled={launching}
          onClick={() => setMode("confirm-delete")}
        >
          Удалить
        </button>
        <button type="button" className="play" disabled={launching} onClick={onPlay}>
          {launching ? "Подготовка…" : "Играть"}
        </button>
      </div>
    </header>
  );
}
