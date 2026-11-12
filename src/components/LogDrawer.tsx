import { describeStatus, useT } from "../i18n";
import { ChevronIcon } from "./icons";
import { LogPanel, type LogEntry } from "./LogPanel";

interface Props {
  title: string;
  entries: LogEntry[];
  open: boolean;
  onToggle: () => void;
}

/** Лог, выдвигающийся снизу. Свёрнутый — одна строка с последним событием. */
export function LogDrawer({ title, entries, open, onToggle }: Props) {
  const t = useT();
  const last = entries[entries.length - 1];
  const lastText = !last
    ? ""
    : last.source === "status"
      ? describeStatus(last.status, t)
      : last.line.split("\n", 1)[0];

  return (
    <section className={open ? "drawer open" : "drawer"}>
      <button
        type="button"
        className="drawer-handle"
        onClick={onToggle}
        aria-expanded={open}
        aria-label={t("log.toggle")}
      >
        <ChevronIcon up={!open} size={16} />
        <span className="drawer-title">{title}</span>
        {!open && <span className="drawer-last">{lastText}</span>}
      </button>
      {/* Лог не размонтируется, пока свёрнут: так он не теряет прокрутку и сразу готов. */}
      <div className="drawer-body">
        <LogPanel entries={entries} />
      </div>
    </section>
  );
}
