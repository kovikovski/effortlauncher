import { createContext, useContext } from "react";
import type { CrashReport, Finding, Instance } from "../api";
import { useT, type Translate } from "../i18n";
import { Dialog } from "./CreateDialog";
import { FolderIcon, CupIcon } from "./icons";

/**
 * Какие сборки упали с разбором причины и как его открыть — для «почему?» у состояния
 * сборки (карточка, витрина…), чтобы не тянуть это через все раскладки.
 */
export const CrashContext = createContext<{
  has: (id: string) => boolean;
  open: (id: string) => void;
}>({ has: () => false, open: () => {} });

export function useCrash() {
  return useContext(CrashContext);
}

/** Чем помочь прямо из окна. */
type Action = "folder" | "java";

interface Explained {
  title: string;
  text: string;
  steps: string[];
  action?: Action;
}

const LOADER_NAMES: Record<string, string> = {
  fabric: "Fabric",
  forge: "Forge",
  neoforge: "NeoForge",
  vanilla: "vanilla",
};

const loaderName = (name: string) => LOADER_NAMES[name] ?? name;

/**
 * Диапазон версий так, как его пишут загрузчики, — по-человечески: «[4.4.9,)» →
 * «4.4.9 или новее», «[1.0,2.0)» → «от 1.0 до 2.0», «>=0.90» → «0.90 или новее».
 * Незнакомую запись оставляем как есть.
 */
export function humanRange(range: string, t: Translate): string {
  const text = range.trim();
  const atLeast = /^\[\s*([^,\]]+?)\s*,\s*\)$/.exec(text) ?? /^>=\s*(\S+)$/.exec(text);
  if (atLeast) return t("crash.range.atLeast", { v: atLeast[1] });
  const exact = /^\[\s*([^,\]]+?)\s*\]$/.exec(text);
  if (exact) return exact[1];
  const between = /^[[(]\s*([^,]+?)\s*,\s*([^)\]]+?)\s*[)\]]$/.exec(text);
  if (between) return t("crash.range.between", { a: between[1], b: between[2] });
  return text;
}

/** Причина — простыми словами: что случилось, почему и что сделать по шагам. */
function explain(finding: Finding, t: Translate): Explained {
  switch (finding.kind) {
    case "wrongLoader": {
      const loader = loaderName(finding.instanceLoader);
      return {
        title: t("crash.wrongLoader.title"),
        text: t("crash.wrongLoader.text", {
          loader,
          madeFor: loaderName(finding.madeFor),
          files: finding.files.join(", "),
        }),
        steps: [t("crash.step.openMods"), t("crash.wrongLoader.step", { loader })],
        action: "folder",
      };
    }
    case "missingDependency":
      if (finding.installed) {
        return {
          title: t("crash.outdated.title", { needs: finding.needs }),
          text: t("crash.outdated.text", {
            mod: finding.modName,
            needs: finding.needs,
            version: finding.version ? humanRange(finding.version, t) : "",
            installed: finding.installed,
          }),
          steps: [t("crash.outdated.step1", { needs: finding.needs }), t("crash.outdated.step2")],
          action: "folder",
        };
      }
      return {
        title: t("crash.missing.title", { needs: finding.needs }),
        text: t(finding.version ? "crash.missing.textVersion" : "crash.missing.text", {
          mod: finding.modName,
          needs: finding.needs,
          version: finding.version ? humanRange(finding.version, t) : "",
        }),
        steps: [t("crash.missing.step1", { needs: finding.needs }), t("crash.missing.step2")],
        action: "folder",
      };
    case "duplicateMod":
      return {
        title: t("crash.duplicate.title", { id: finding.id }),
        text: t("crash.duplicate.text", { files: finding.files.join(", ") }),
        steps: [t("crash.step.openMods"), t("crash.duplicate.step")],
        action: "folder",
      };
    case "wrongJava":
      return {
        title: t("crash.java.title"),
        text:
          finding.has === null
            ? t("crash.java.text", { needs: finding.needs })
            : t("crash.java.textHas", { needs: finding.needs, has: finding.has }),
        steps: [t("crash.java.step1"), t("crash.java.step2")],
        action: "java",
      };
    case "outOfMemory": {
      const gb = finding.memoryMb / 1024;
      return {
        title: t("crash.memory.title"),
        text: t("crash.memory.text", { gb: Number.isInteger(gb) ? gb : gb.toFixed(1) }),
        steps: [t("crash.memory.step1"), t("crash.step.again")],
        action: "java",
      };
    }
    case "brokenConfig":
      return {
        title: t("crash.config.title"),
        text: t("crash.config.text", { file: finding.file }),
        steps: [t("crash.config.step1", { file: finding.file }), t("crash.config.step2")],
        action: "folder",
      };
    case "modConflict":
      return {
        title: t("crash.conflict.title"),
        text: t("crash.conflict.text", { source: finding.source }),
        steps: [t("crash.conflict.step1"), t("crash.conflict.step2")],
        action: "folder",
      };
    case "graphicsDriver":
      return {
        title: t("crash.gpu.title"),
        text: t("crash.gpu.text"),
        steps: [t("crash.gpu.step1"), t("crash.gpu.step2")],
      };
    case "nativeCrash":
      return {
        title: t("crash.native.title"),
        text: t("crash.native.text"),
        steps: [t("crash.gpu.step1"), t("crash.native.step2")],
      };
    case "suspectedMod":
      return {
        title: t("crash.suspected.title", { name: finding.name }),
        text: t("crash.suspected.text", { name: finding.name }),
        steps: [t("crash.suspected.step1"), t("crash.suspected.step2")],
        action: "folder",
      };
  }
}

interface Props {
  instance: Instance;
  report: CrashReport;
  onOpenFolder: () => void;
  onOpenJava: () => void;
  onClose: () => void;
}

/**
 * Окно «игра вылетела»: что случилось и что сделать — так, чтобы понял и тот, кто
 * впервые видит слово «мод». Причину не узнали — честно говорим и показываем хвост ошибки.
 */
export function CrashDialog({ instance, report, onOpenFolder, onOpenJava, onClose }: Props) {
  const t = useT();
  const found = report.findings.map((finding) => explain(finding, t));

  const button = (action: Action) =>
    action === "java" ? (
      <button type="button" className="button" onClick={onOpenJava}>
        <CupIcon size={15} />
        {t("crash.action.java")}
      </button>
    ) : (
      <button type="button" className="button" onClick={onOpenFolder}>
        <FolderIcon size={15} />
        {t("crash.action.folder")}
      </button>
    );

  return (
    <Dialog title={t("crash.title", { name: instance.name })} onClose={onClose} wide>
      <div className="crash">
        <p className="crash-lead">
          {found.length > 0
            ? t(found.length === 1 ? "crash.foundOne" : "crash.foundMany")
            : t("crash.unknown")}
          {report.exitCode !== null && (
            <span className="crash-code"> · {t("crash.code", { code: report.exitCode })}</span>
          )}
        </p>

        {found.map((item, index) => (
          <section key={index} className="crash-finding">
            <h3 className="crash-title">{item.title}</h3>
            <p className="crash-text">{item.text}</p>
            <p className="crash-steps-title">{t("crash.whatToDo")}</p>
            <ol className="crash-steps">
              {item.steps.map((step) => (
                <li key={step}>{step}</li>
              ))}
            </ol>
            {item.action && <div className="crash-actions">{button(item.action)}</div>}
          </section>
        ))}

        {found.length === 0 && (
          <>
            <pre className="crash-excerpt">{report.excerpt.join("\n") || t("crash.noOutput")}</pre>
            <div className="crash-actions">{button("folder")}</div>
          </>
        )}
      </div>
    </Dialog>
  );
}
