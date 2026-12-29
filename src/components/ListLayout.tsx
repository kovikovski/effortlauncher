import { loaderFlag, type Instance, type Status } from "../api";
import { useT } from "../i18n";
import { runState } from "../runState";
import { MoreIcon, PlusIcon } from "./icons";
import { MenuButton } from "./InstanceMenu";
import { InstanceList } from "./InstanceList";
import { InstanceState } from "./InstanceState";
import { LogPanel, type LogEntry } from "./LogPanel";
import { PlayButton } from "./PlayButton";
import { PlayStats } from "./PlayStats";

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

/** Раскладка «список»: инстансы колонкой слева, выбранный — справа вместе с логом. */
export function ListLayout({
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
  const state = runState(selected ? statuses[selected.id] : undefined);

  return (
    <section className="page list-page">
      <div className="list-column">
        <header className="page-header">
          <h1 className="prompt">{t("instances.title")}</h1>
          <button
            type="button"
            className="icon-button"
            onClick={onNew}
            aria-label={t("instances.newTitle")}
            title={t("instances.newTitle")}
          >
            <PlusIcon size={16} />
          </button>
        </header>
        <InstanceList
          instances={instances}
          selectedId={selected?.id ?? null}
          onSelect={onSelect}
          onMenu={onMenu}
        />
      </div>

      <div className="detail">
        <header className="detail-header">
          <div>
            <h2>{selected ? selected.name : t("instances.noneSelected")}</h2>
            {selected && (
              <p className="subtitle">
                {t("instances.minecraft", { version: selected.mcVersion })}
                {loaderFlag(selected.loader).replace(" --", " · ")}{" "}
                ·{" "}
                <InstanceState state={state} instanceId={selected.id} />
              </p>
            )}
            {selected && <PlayStats instance={selected} state={state} />}
          </div>
          <div className="detail-actions">
            {selected && (
              <MenuButton
                label={t("instances.menu")}
                onMenu={(x, y, toggle) => onMenu(selected.id, x, y, toggle)}
              >
                <MoreIcon size={18} />
              </MenuButton>
            )}
            {selected && (
              <PlayButton
                state={state}
                onPlay={() => onPlay(selected.id)}
                onStop={() => onStop(selected.id)}
                className="big"
                iconSize={16}
              />
            )}
          </div>
        </header>
        <LogPanel entries={log} />
      </div>
    </section>
  );
}
