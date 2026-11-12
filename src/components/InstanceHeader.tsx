import { useState, type FormEvent } from "react";
import type { Instance, InstanceEdit, VersionManifest } from "../api";
import { VersionSelect } from "./VersionSelect";

interface Props {
  instance: Instance;
  versions: VersionManifest | null;
  versionsError: string | null;
  onRetryVersions: () => void;
  /** Идёт подготовка к запуску — в это время инстанс нельзя ни менять, ни удалять. */
  launching: boolean;
  onPlay: () => void;
  onCancel: () => void;
  onOpenFolder: () => void;
  /** Обе должны сами показать ошибку и вернуть `false`, если не получилось. */
  onUpdate: (edit: InstanceEdit) => Promise<boolean>;
  onDelete: () => Promise<boolean>;
}

type Mode = "view" | "edit" | "confirm-delete";

/** Короткая строка о настройках под названием: что стоит не по умолчанию. */
function settingsSummary(instance: Instance): string {
  const parts = [`Minecraft ${instance.mcVersion}`];
  if (instance.memoryMb !== null) parts.push(`память ${instance.memoryMb} МБ`);
  if (instance.javaPath !== null) parts.push("своя Java");
  if (instance.jvmArgs !== "") parts.push("свои JVM-аргументы");
  return parts.join(" · ");
}

/** Шапка выбранного инстанса: название, «Играть», настройки и удаление. */
export function InstanceHeader({
  instance,
  versions,
  versionsError,
  onRetryVersions,
  launching,
  onPlay,
  onCancel,
  onOpenFolder,
  onUpdate,
  onDelete,
}: Props) {
  const [mode, setMode] = useState<Mode>("view");
  const [name, setName] = useState(instance.name);
  const [mcVersion, setMcVersion] = useState(instance.mcVersion);
  // Поля ввода хранят текст; в числа и null он превращается при сохранении.
  const [memory, setMemory] = useState("");
  const [jvmArgs, setJvmArgs] = useState("");
  const [javaPath, setJavaPath] = useState("");
  const [busy, setBusy] = useState(false);

  function startEdit() {
    setName(instance.name);
    setMcVersion(instance.mcVersion);
    setMemory(instance.memoryMb === null ? "" : String(instance.memoryMb));
    setJvmArgs(instance.jvmArgs);
    setJavaPath(instance.javaPath ?? "");
    setMode("edit");
  }

  // Пусто — «авто». Иначе целое число; границы проверяет бэкенд и отвечает понятной ошибкой.
  const memoryMb = memory.trim() === "" ? null : Number(memory);
  const memoryValid = memoryMb === null || (Number.isInteger(memoryMb) && memoryMb > 0);
  const canSave = !busy && name.trim() !== "" && memoryValid;

  async function save(event: FormEvent) {
    event.preventDefault();
    if (!canSave) return;
    setBusy(true);
    try {
      const saved = await onUpdate({
        name,
        mcVersion,
        memoryMb,
        jvmArgs,
        javaPath: javaPath.trim() === "" ? null : javaPath,
      });
      if (saved) setMode("view");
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
          <label className="field">
            <span>Название</span>
            <input
              type="text"
              value={name}
              onChange={(event) => setName(event.currentTarget.value)}
              maxLength={64}
              aria-label="Название инстанса"
              autoFocus
            />
          </label>
          <div className="field">
            <span>Версия</span>
            <VersionSelect
              versions={versions}
              error={versionsError}
              onRetry={onRetryVersions}
              value={mcVersion}
              onChange={setMcVersion}
            />
          </div>
          <label className="field">
            <span>Память, МБ</span>
            <input
              type="text"
              inputMode="numeric"
              value={memory}
              onChange={(event) => setMemory(event.currentTarget.value)}
              placeholder="авто"
              aria-label="Память в мегабайтах"
              aria-invalid={!memoryValid}
            />
          </label>
          <label className="field">
            <span>JVM-аргументы</span>
            <input
              type="text"
              value={jvmArgs}
              onChange={(event) => setJvmArgs(event.currentTarget.value)}
              placeholder="обычно пусто"
              maxLength={2000}
              aria-label="JVM-аргументы"
            />
          </label>
          <label className="field">
            <span>Путь к Java</span>
            <input
              type="text"
              value={javaPath}
              onChange={(event) => setJavaPath(event.currentTarget.value)}
              placeholder="авто — лаунчер скачает нужную сам"
              aria-label="Путь к Java"
            />
          </label>
          {!memoryValid && (
            <p className="hint" role="alert">
              Память — целое число мегабайт, например 4096. Пусто — «авто».
            </p>
          )}
        </div>
        <div className="header-actions">
          <button type="submit" className="btn" disabled={!canSave}>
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
        <p className="subtitle">{settingsSummary(instance)}</p>
      </div>
      <div className="header-actions">
        <button type="button" className="btn" onClick={onOpenFolder}>
          Папка
        </button>
        <button type="button" className="btn" disabled={launching} onClick={startEdit}>
          Настройки
        </button>
        <button
          type="button"
          className="btn"
          disabled={launching}
          onClick={() => setMode("confirm-delete")}
        >
          Удалить
        </button>
        {launching ? (
          <button type="button" className="btn danger" onClick={onCancel}>
            Отмена
          </button>
        ) : (
          <button type="button" className="play" onClick={onPlay}>
            Играть
          </button>
        )}
      </div>
    </header>
  );
}
