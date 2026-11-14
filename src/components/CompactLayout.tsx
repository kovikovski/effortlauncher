import { useState } from "react";
import { loaderSuffix, type Instance, type Status } from "../api";
import { useT } from "../i18n";
import { isBusy, runState } from "../runState";
import { MoreIcon, PlusIcon } from "./icons";
import { InstanceIcon } from "./InstanceIcon";
import { MenuButton } from "./InstanceMenu";
import { InstanceState } from "./InstanceState";
import { LogDrawer } from "./LogDrawer";
import type { LogEntry } from "./LogPanel";
import { PlayButton } from "./PlayButton";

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

/**
 * Раскладка «компактно»: таблица в духе `ls -l` — строка на инстанс, все сборки видно
 * разом, даже когда их много. Двойной клик по строке — играть; лог — выдвижной снизу.
 */
export function CompactLayout({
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
    <section className="page compact-page">
      <header className="page-header">
        <h1 className="prompt">{t("instances.title")}</h1>
        <button type="button" className="button" onClick={onNew}>
          <PlusIcon size={16} /> {t("instances.new")}
        </button>
      </header>

      <div className="compact-scroll">
        {instances.length === 0 ? (
          <p className="empty">{t("instances.empty")}</p>
        ) : (
          <div className="compact-table" role="list">
            <div className="compact-row head" aria-hidden="true">
              <span />
              <span>{t("instances.colName")}</span>
              <span>{t("instances.colVersion")}</span>
              <span>{t("instances.colState")}</span>
              <span />
            </div>
            {instances.map((instance) => {
              const state = runState(statuses[instance.id]);
              const isSelected = instance.id === selected?.id;
              return (
                // Клик выбирает строку (и её лог), с клавиатуры — фокус на кнопке внутри.
                <div
                  key={instance.id}
                  role="listitem"
                  className={isSelected ? "compact-row selected" : "compact-row"}
                  onClick={() => onSelect(instance.id)}
                  onFocusCapture={() => onSelect(instance.id)}
                  onDoubleClick={() => !isBusy(state) && play(instance.id)}
                  onContextMenu={(event) => {
                    event.preventDefault();
                    onSelect(instance.id);
                    onMenu(instance.id, event.clientX, event.clientY);
                  }}
                >
                  <span className="compact-mark" aria-hidden="true">
                    {isSelected ? "›" : ""}
                  </span>
                  <span className="compact-name" title={instance.name}>
                    <InstanceIcon instance={instance} className="compact-icon" />
                    {instance.name}
                  </span>
                  <code className="compact-version">
                    {instance.mcVersion}
                    {loaderSuffix(instance.loader)}
                  </code>
                  <span className="compact-state">
                    <InstanceState state={state} instanceId={instance.id} />
                  </span>
                  <span className="compact-actions">
                    <PlayButton
                      state={state}
                      onPlay={() => play(instance.id)}
                      onStop={() => onStop(instance.id)}
                      iconSize={13}
                      iconOnly
                      name={instance.name}
                    />
                    <MenuButton
                      label={t("instances.menu")}
                      onMenu={(x, y, toggle) => onMenu(instance.id, x, y, toggle)}
                    >
                      <MoreIcon size={16} />
                    </MenuButton>
                  </span>
                </div>
              );
            })}
          </div>
        )}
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
