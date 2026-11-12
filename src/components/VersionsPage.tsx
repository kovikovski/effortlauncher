import { useEffect, useState } from "react";
import {
  asAppError,
  deleteVersion,
  listInstalledVersions,
  type AppError,
  type InstalledVersion,
} from "../api";
import { megabytes, useT } from "../i18n";
import { TrashIcon } from "./icons";

interface Props {
  /** Меняется, когда меняются инстансы: от них зависит, какие версии заняты. */
  instancesKey: string;
  onError: (error: AppError) => void;
}

/** Скачанные версии игры: сколько места занимают, кто ими пользуется, удалить ненужные. */
export function VersionsPage({ instancesKey, onError }: Props) {
  const t = useT();
  const [versions, setVersions] = useState<InstalledVersion[] | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listInstalledVersions()
      .then((list) => !cancelled && setVersions(list))
      .catch((err) => !cancelled && onError(asAppError(err)));
    return () => {
      cancelled = true;
    };
  }, [instancesKey, onError]);

  async function remove(id: string) {
    setRemoving(id);
    try {
      await deleteVersion(id);
      setVersions((current) => current?.filter((version) => version.id !== id) ?? null);
    } catch (err) {
      onError(asAppError(err));
    } finally {
      setRemoving(null);
    }
  }

  const total = versions?.reduce((sum, version) => sum + version.sizeBytes, 0) ?? 0;
  const unused = versions?.filter((version) => version.usedBy.length === 0) ?? [];

  return (
    <section className="page versions-page">
      <header className="page-header">
        <h1 className="prompt">{t("versions.title")}</h1>
        {versions && versions.length > 0 && (
          <span className="subtitle">
            {t("versions.total", { count: versions.length, size: megabytes(total, t) })}
          </span>
        )}
      </header>

      <div className="versions-scroll">
        {versions?.length === 0 && <p className="empty">{t("versions.empty")}</p>}
        {versions && versions.length > 0 && (
          <>
            <p className="versions-hint">
              {unused.length > 0 ? t("versions.hintUnused") : t("versions.hintAllUsed")}
            </p>
            <ul className="version-rows">
              {versions.map((version) => {
                const used = version.usedBy.length > 0;
                return (
                  <li key={version.id} className="version-row">
                    <code className="version-id">{version.id}</code>
                    <span className="version-size">{megabytes(version.sizeBytes, t)}</span>
                    <span className="version-users" title={version.usedBy.join(", ")}>
                      {used ? `→ ${version.usedBy.join(", ")}` : t("versions.unused")}
                    </span>
                    <button
                      type="button"
                      className="icon-button danger"
                      disabled={used || removing !== null}
                      onClick={() => remove(version.id)}
                      aria-label={t("versions.delete", { version: version.id })}
                      title={
                        used
                          ? t("versions.inUse")
                          : t("versions.delete", { version: version.id })
                      }
                    >
                      <TrashIcon size={15} />
                    </button>
                  </li>
                );
              })}
            </ul>
          </>
        )}
      </div>
    </section>
  );
}
