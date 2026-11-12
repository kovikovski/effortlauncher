import { useState } from "react";
import type { Instance, Status } from "../api";
import { useT } from "../i18n";
import { runState } from "../runState";
import { PlusIcon } from "./icons";
import { InstanceCard } from "./InstanceCard";
import { LogDrawer } from "./LogDrawer";
import type { LogEntry } from "./LogPanel";

interface Props {
  instances: Instance[];
  statuses: Record<string, Status>;
  selected: Instance | null;
  log: LogEntry[];
  onSelect: (id: string) => void;
  onPlay: (id: string) => void;
  /** Остановить игру инстанса (кнопка «играть», пока игра идёт). */
  onStop: (id: string) => void;
  onNew: () => void;
  /** Меню действий с инстансом в точке окна; `toggle` — открыто кнопкой «⋯». */
  onMenu: (id: string, x: number, y: number, toggle?: boolean) => void;
}

/** Раскладка «карточки»: сетка инстансов, лог выбранного — выдвижной снизу. */
export function CardsLayout({
  instances,
  statuses,
  selected,
  log,
  onSelect,
  onPlay,
  onStop,
  onNew,
  onMenu,
}: Props) {
  const t = useT();
  const [logOpen, setLogOpen] = useState(false);

  function play(id: string) {
    onSelect(id);
    setLogOpen(true);
    onPlay(id);
  }

  return (
    <section className="page cards-page">
      {/* «Новый» — плиткой среди сборок, второй кнопки наверху не нужно. */}
      <header className="page-header">
        <h1 className="prompt">{t("instances.title")}</h1>
      </header>

      <div className="cards-scroll">
        {instances.length === 0 && (
          <p className="empty">{t("instances.empty")}</p>
        )}
        <div className="cards">
          {instances.map((instance) => (
            <InstanceCard
              key={instance.id}
              instance={instance}
              state={runState(statuses[instance.id])}
              selected={instance.id === selected?.id}
              onSelect={() => onSelect(instance.id)}
              onPlay={() => play(instance.id)}
              onStop={() => onStop(instance.id)}
              onMenu={(x, y, toggle) => onMenu(instance.id, x, y, toggle)}
            />
          ))}
          <button type="button" className="card card-new" onClick={onNew}>
            <PlusIcon size={22} />
            <span>{t("instances.newTitle")}</span>
          </button>
        </div>
      </div>

      <LogDrawer
        title={selected ? t("log.of", { name: selected.name }) : t("log.title")}
        entries={log}
        open={logOpen}
        onToggle={() => setLogOpen((open) => !open)}
      />
    </section>
  );
}
