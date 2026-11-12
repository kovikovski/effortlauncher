import { useState } from "react";
import type { VersionKind, VersionManifest } from "../api";

interface Props {
  /** `null`, пока список версий не загрузился (или не загрузился вовсе — тогда есть `error`). */
  versions: VersionManifest | null;
  error: string | null;
  onRetry: () => void;
  /** Выбранная версия. Она всегда есть в списке, даже если это снапшот при снятой галочке. */
  value: string;
  onChange: (id: string) => void;
}

const KIND_LABEL: Record<VersionKind, string> = {
  release: "",
  snapshot: " — снапшот",
  old_beta: " — бета",
  old_alpha: " — альфа",
  unknown: "",
};

/** Версия, которая стоит в списке, пока пользователь ничего не выбрал: последний релиз. */
export function defaultVersion(versions: VersionManifest | null): string {
  return versions?.latest.release ?? "";
}

/** Выпадающий список версий с галочкой «показать снапшоты и старые версии». */
export function VersionSelect({ versions, error, onRetry, value, onChange }: Props) {
  const [showAll, setShowAll] = useState(false);

  if (!versions) {
    return error ? (
      <>
        <p className="hint" role="alert">
          Список версий не загрузился: {error}
        </p>
        <button type="button" className="btn" onClick={onRetry}>
          Повторить
        </button>
      </>
    ) : (
      <p className="hint">Загружаю список версий…</p>
    );
  }

  // По умолчанию только релизы: снапшотов и древних версий в разы больше, а нужны они редко.
  // Уже выбранная версия остаётся в списке всегда — иначе снятая галочка молча сменила бы выбор.
  const visible = versions.versions.filter(
    (version) => showAll || version.type === "release" || version.id === value,
  );
  // Версии нет в манифесте вовсе (например, список взят из старого кэша) — показываем как есть.
  const unknownValue = value !== "" && !visible.some((version) => version.id === value);

  return (
    <>
      <select
        value={value}
        onChange={(event) => onChange(event.currentTarget.value)}
        aria-label="Версия Minecraft"
      >
        {unknownValue && <option value={value}>{value}</option>}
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
  );
}
