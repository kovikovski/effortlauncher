import { useEffect, useState } from "react";
import { loaderSuffix, loaderTag, type Instance, type Status } from "../api";
import { useT } from "../i18n";
import { useMediaQuery } from "../media";
import { isBusy, runState } from "../runState";
import { MoreIcon, PlusIcon } from "./icons";
import { InstanceIcon } from "./InstanceIcon";
import { MenuButton } from "./InstanceMenu";
import { InstanceState } from "./InstanceState";
import { LogDrawer } from "./LogDrawer";
import type { LogEntry } from "./LogPanel";
import { PlayButton } from "./PlayButton";
import { PlayStats } from "./PlayStats";

/** Ниже этого витрина столбиком не помещается целиком. */
const LOW_WINDOW = "(max-height: 600px)";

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
 * Раскладка «витрина»: выбранная сборка крупно по центру — «готова к запуску», с большой
 * кнопкой «играть»; остальные — лентой внизу. ← / → листают сборки, Enter — играть.
 */
export function FocusLayout({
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
  /** Мало места по высоте — витрина ложится в строку, чтобы кнопка была видна всегда. */
  const inRow = useMediaQuery(LOW_WINDOW) || logOpen;
  const state = runState(selected ? statuses[selected.id] : undefined);

  function play(id: string) {
    onSelect(id);
    setLogOpen(true);
    onPlay(id);
  }

  // Стрелки и Enter — только когда человек ничего не печатает и не стоит на кнопке
  // (у кнопки Enter и так нажимает её саму).
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement | null;
      if (target?.closest("input, textarea, select, button, [role=dialog], [role=menu]")) return;
      if (event.altKey || event.ctrlKey || event.metaKey || instances.length === 0) return;
      const at = instances.findIndex((instance) => instance.id === selected?.id);
      if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        event.preventDefault();
        const step = event.key === "ArrowRight" ? 1 : -1;
        const next = instances[(Math.max(at, 0) + step + instances.length) % instances.length];
        onSelect(next.id);
      } else if (event.key === "Enter" && selected && !isBusy(state)) {
        event.preventDefault();
        play(selected.id);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <section className={inRow ? "page focus-page in-row" : "page focus-page"}>
      {/* «Новый» — плиткой среди сборок, второй кнопки наверху не нужно. */}
      <header className="page-header">
        <h1 className="prompt">{t("instances.title")}</h1>
      </header>

      <div className="focus-stage">
        {selected ? (
          // key — чтобы при выборе другой сборки витрина появлялась заново, с анимацией.
          <div
            key={selected.id}
            className="focus-hero"
            onContextMenu={(event) => {
              event.preventDefault();
              onMenu(selected.id, event.clientX, event.clientY);
            }}
          >
            {/* Своя картинка — на месте большой буквы. */}
            {selected.icon ? (
              <InstanceIcon instance={selected} className="focus-mark" />
            ) : (
              <div className="focus-mark" aria-hidden="true">
                {initial(selected.name)}
              </div>
            )}
            <div className="focus-info">
              <h2 className="focus-name" title={selected.name}>
                {selected.name}
              </h2>
              <code className="focus-command">
                <span className="sign">$</span> {selected.mcVersion} {loaderTag(selected.loader)}
              </code>
              <InstanceState state={state} loader={selected.loader} instanceId={selected.id} />
              <PlayStats instance={selected} state={state} />
            </div>
            <div className="focus-actions">
              <PlayButton
                state={state}
                onPlay={() => play(selected.id)}
                onStop={() => onStop(selected.id)}
                className="big focus-play"
                iconSize={18}
              />
              <MenuButton
                label={t("instances.menu")}
                onMenu={(x, y, toggle) => onMenu(selected.id, x, y, toggle)}
              >
                <MoreIcon size={18} />
              </MenuButton>
            </div>
          </div>
        ) : (
          <p className="empty">{t("instances.empty")}</p>
        )}
      </div>

      {/* Лента есть всегда: даже без сборок в ней «+» — создать первую. */}
      <div className="focus-strip" role="list">
        {instances.map((instance) => {
          const tileState = runState(statuses[instance.id]);
          return (
            <button
              key={instance.id}
              type="button"
              role="listitem"
              className={instance.id === selected?.id ? "focus-tile selected" : "focus-tile"}
              onClick={() => onSelect(instance.id)}
              onDoubleClick={() => !isBusy(tileState) && play(instance.id)}
              onContextMenu={(event) => {
                event.preventDefault();
                onSelect(instance.id);
                onMenu(instance.id, event.clientX, event.clientY);
              }}
              title={instance.name}
            >
              {/* Точка: играет, готовится, упала (в покое её не видно). */}
              <span className={`focus-dot ${tileState.kind}`} aria-hidden="true" />
              <span className="focus-tile-name">{instance.name}</span>
              <code className="focus-tile-version">
                {instance.mcVersion}
                {loaderSuffix(instance.loader)}
              </code>
            </button>
          );
        })}
        <button
          type="button"
          className="focus-tile new"
          onClick={onNew}
          aria-label={t("instances.newTitle")}
          title={t("instances.newTitle")}
        >
          <PlusIcon size={18} />
        </button>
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

/** Первая буква названия — крупный «значок» сборки. С эмодзи и составными буквами тоже. */
function initial(name: string): string {
  return (Array.from(name.trim())[0] ?? "?").toUpperCase();
}
