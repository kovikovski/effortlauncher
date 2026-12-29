import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  asAppError,
  libraryEntries,
  libraryFolder,
  libraryImage,
  worldCopy,
  type LibraryEntry,
  type Section,
} from "../api";
import { describeError, useT } from "../i18n";
import { CloseIcon, ResetIcon } from "./icons";
import { Glyph } from "./GlassIcons";

export function Sheet({
  title,
  children,
  close,
  locked = false,
}: {
  title: string;
  children: ReactNode;
  close: () => void;
  locked?: boolean;
}) {
  const box = useRef<HTMLDialogElement>(null);
  const t = useT();
  useEffect(() => {
    const dialog = box.current!;
    dialog.showModal();
    dialog.querySelector("input")?.focus();
    return () => dialog.close();
  }, []);
  return (
    <dialog
      ref={box}
      className="sheet"
      role="dialog"
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        if (!locked) close();
      }}
      onClick={(e) => {
        if (e.target === box.current && !locked) close();
      }}
    >
      <div className="sheet-body">
        <header>
          <h2>{title}</h2>
          <button className="orb" aria-label={t("v2.close")} disabled={locked} onClick={close}>
            <CloseIcon />
          </button>
        </header>
        {children}
      </div>
    </dialog>
  );
}

function Picture({ id, section, name }: { id: string; section: Section; name: string }) {
  const t = useT();
  const [url, setUrl] = useState("");
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true,
      object = "";
    libraryImage(id, section, name)
      .then((bytes) => {
        if (!live) return;
        object = URL.createObjectURL(new Blob([bytes], { type: "image/png" }));
        setUrl(object);
      })
      .catch(() => {
        if (live) setFailed(true);
      });
    return () => {
      live = false;
      if (object) URL.revokeObjectURL(object);
    };
  }, [id, section, name]);
  if (failed)
    return section === "screenshots" ? <span>{t("v2.imageError")}</span> : <Glyph name="worlds" />;
  return url ? <img src={url} alt={name} onError={() => setFailed(true)} /> : <span>…</span>;
}

const sections = ["worlds", "backups", "screenshots"] as const;
const empty = {
  worlds: "v2.emptyWorlds",
  backups: "v2.emptyBackups",
  screenshots: "v2.emptyShots",
} as const;

export function Library({
  id,
  name,
  initial,
  busy,
  close,
  onWallpaper,
}: {
  onWallpaper: (file: File) => Promise<void>;
  id: string;
  name: string;
  initial: Section;
  busy: boolean;
  close: () => void;
}) {
  const t = useT();
  const [section, setSection] = useState(initial);
  const [entries, setEntries] = useState<LibraryEntry[] | null>(null);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [working, setWorking] = useState(false);
  const [index, setIndex] = useState(0);
  const [revision, refresh] = useState(0);
  function open(next: Section) {
    setSection(next);
    setEntries(null);
    setIndex(0);
    setMessage("");
    setError("");
    refresh((n) => n + 1);
  }
  useEffect(() => {
    let live = true;
    libraryEntries(id, section)
      .then((items) => {
        if (live) setEntries(items);
      })
      .catch((e) => {
        if (live) setError(describeError(asAppError(e), t));
      });
    return () => {
      live = false;
    };
  }, [id, section, revision, t]);
  async function copy(entry: LibraryEntry) {
    setWorking(true);
    setMessage("");
    setError("");
    const restore = section === "backups";
    try {
      const result = await worldCopy(id, entry.name, restore);
      open(restore ? "worlds" : "backups");
      setMessage(t(restore ? "v2.restored" : "v2.copied") + " · " + result);
    } catch (e) {
      setError(describeError(asAppError(e), t));
    } finally {
      setWorking(false);
    }
  }
  async function wallpaper(item: LibraryEntry) {
    setWorking(true);
    setError("");
    try {
      const bytes = await libraryImage(id, "screenshots", item.name);
      await onWallpaper(new File([bytes], item.name, { type: "image/png" }));
      close();
    } catch (e) {
      setError(describeError(asAppError(e), t));
    } finally {
      setWorking(false);
    }
  }
  const count = entries?.length ?? 0;
  const step = (delta: number) => setIndex((i) => (i + delta + count) % count);
  useEffect(() => {
    if (working || section !== "screenshots" || count < 2) return;
    const move = (e: KeyboardEvent) => {
      if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
      e.preventDefault();
      setIndex((i) => (i + (e.key === "ArrowLeft" ? -1 : 1) + count) % count);
    };
    window.addEventListener("keydown", move);
    return () => window.removeEventListener("keydown", move);
  }, [count, working, section]);
  const entry = entries?.[index];
  return (
    <Sheet title={name} close={close} locked={working}>
      <div className="lib-tools">
        {sections.map((s) => (
          <button key={s} disabled={working} aria-pressed={section === s} onClick={() => open(s)}>
            {t(`v2.${s}`)}
          </button>
        ))}
        <button
          title={t("v2.refresh")}
          aria-label={t("v2.refresh")}
          disabled={working}
          onClick={() => open(section)}
        >
          <ResetIcon />
        </button>
        <button
          title={t("v2.folder")}
          aria-label={t("v2.folder")}
          onClick={() =>
            libraryFolder(id, section).catch((e) => setError(describeError(asAppError(e), t)))
          }
        >
          <Glyph name="folder" />
        </button>
      </div>
      {error && (
        <p className="form-error" role="alert">
          {error}
        </p>
      )}
      {busy && section !== "screenshots" && <p>{t("v2.busy")}</p>}
      {(working || message) && (
        <p className="lib-info" role="status">
          {working ? t("v2.saving") : message}
        </p>
      )}
      {!entries && !error && <p>…</p>}
      {entries && !count && <p className="lib-empty">{t(empty[section])}</p>}
      {section === "screenshots" && entry && (
        <div className="viewer">
          <Picture key={entry.name} id={id} section={section} name={entry.name} />
          <footer>
            <button
              className="orb"
              disabled={working || count < 2}
              onClick={() => step(-1)}
              aria-label={t("v2.prev")}
            >
              <Glyph name="prev" />
            </button>
            <span>
              {entry.name} · {index + 1} / {count}
            </span>
            <button
              className="orb"
              disabled={working || count < 2}
              onClick={() => step(1)}
              aria-label={t("v2.next")}
            >
              <Glyph name="next" />
            </button>
          </footer>
          <button className="paper" disabled={working} onClick={() => wallpaper(entry)}>
            {t("v2.wallpaper")}
          </button>
        </div>
      )}
      {section !== "screenshots" && (
        <div className="lib-list">
          {entries?.map((item) => (
            <div className="lib-row" key={section + item.name}>
              {item.image ? (
                <Picture id={id} section={section} name={item.name} />
              ) : (
                <Glyph name={section} />
              )}
              <div>
                <strong title={item.name}>
                  {section === "backups" ? item.name.replace(/^\d+ - /, "") : item.name}
                </strong>
                <small>{new Date(item.modified * 1000).toLocaleString(t("stats.locale"))}</small>
              </div>
              <button disabled={busy || working} onClick={() => copy(item)}>
                {t(section === "worlds" ? "v2.copy" : "v2.restore")}
              </button>
            </div>
          ))}
        </div>
      )}
    </Sheet>
  );
}
