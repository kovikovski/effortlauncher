import { Liquid } from "./Liquid";
import { loaderNames } from "./loaders";
import { Together } from "./Together";
import { useRoom } from "../rooms";
import { useEffect, useMemo, useRef, useState } from "react";
import { memoryAdvice, type Instance, type Section, type Status } from "../api";
import { describeStatus, percentOf, useT } from "../i18n";
import { isBusy, runState } from "../runState";
import { MoreIcon, PlusIcon, SearchIcon } from "./icons";
import { Glyph, PackArt } from "./GlassIcons";
import { Library, Sheet } from "./Library";
import { MenuButton } from "./InstanceMenu";
import { InstanceState } from "./InstanceState";
import { useJournal, type Journal } from "../journal";
import { LogPanel } from "./LogPanel";
import { PlayButton } from "./PlayButton";
import { PlayStats } from "./PlayStats";

interface Props {
  instances: Instance[];
  statuses: Record<string, Status>;
  selected: Instance | null;
  journal: Journal;
  onSelect: (id: string) => void;
  onPlay: (id: string, joinRoom?: boolean) => void;
  onStop: (id: string) => void;
  onNew: () => void;
  onWallpaper: (file: File) => Promise<void>;
  onFolder: (id: string) => void;
  onPacks: () => void;
  memory: number;
  onMenu: (id: string, x: number, y: number, toggle?: boolean) => void;
}

const pinKey = "effort.v2.pins";
const pinId = (item: Instance) => item.id + ":" + item.createdAt;
function readPins(): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(pinKey) ?? "[]");
    return Array.isArray(list) ? list.filter((x) => typeof x === "string") : [];
  } catch {
    return [];
  }
}
function ModCount({ instance, onClick }: { instance: Instance; onClick: () => void }) {
  const t = useT();
  const [mods, setMods] = useState<number>();
  useEffect(() => {
    let live = true;
    const load = () =>
      memoryAdvice(instance.id)
        .then((result) => {
          if (live) setMods(result.mods);
        })
        .catch(() => {});
    void load();
    window.addEventListener("focus", load);
    return () => {
      live = false;
      window.removeEventListener("focus", load);
    };
  }, [instance.id]);
  if (!mods) return null;
  return (
    <button className="mod-total" onClick={onClick}>
      <Glyph name="packs" size={16} />
      {t("v2.mods")} · {mods}
    </button>
  );
}

export function FocusLayout({
  instances,
  statuses,
  selected,
  journal,
  onSelect,
  onPlay,
  onStop,
  onNew,
  onMenu,
  onFolder,
  onPacks,
  memory,
  onWallpaper,
}: Props) {
  const t = useT();
  const [panel, setPanel] = useState<Section | "search" | "console" | "together" | null>(null);
  const room = useRoom();
  const log = useJournal(journal, selected?.id ?? null, panel === "console");
  const [query, setQuery] = useState("");
  const [pins, setPins] = useState(readPins);
  const strip = useRef<HTMLDivElement>(null);
  const state = runState(selected ? statuses[selected.id] : undefined);
  const pinned = (item: Instance) => pins.includes(pinId(item));
  const sorted = useMemo(
    () =>
      [...instances].sort(
        (a, b) =>
          Number(pinned(b)) - Number(pinned(a)) || (b.lastPlayed ?? 0) - (a.lastPlayed ?? 0),
      ),
    [instances, pins],
  );
  const filtered =
    panel !== "search"
      ? []
      : sorted.filter((item) =>
          [item.name, item.mcVersion, item.loader.kind, item.description]
            .join(" ")
            .toLowerCase()
            .includes(query.trim().toLowerCase()),
        );
  function pin(item: Instance) {
    const next = pinned(item) ? pins.filter((x) => x !== pinId(item)) : [...pins, pinId(item)];
    setPins(next);
    try {
      localStorage.setItem(pinKey, JSON.stringify(next));
    } catch {
      /* Сеанс без постоянного хранилища. */
    }
  }
  function close() {
    setPanel(null);
    setQuery("");
  }
  function select(id: string) {
    onSelect(id);
    close();
  }
  useEffect(() => {
    strip.current
      ?.querySelector('[aria-pressed="true"]')
      ?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [selected?.id, sorted]);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (
        panel ||
        document.querySelector("[role=dialog],[role=menu],.page-layer.out .scene,.splash")
      )
        return;
      if ((e.ctrlKey || e.metaKey) && e.code === "KeyK") {
        e.preventDefault();
        setPanel("search");
        return;
      }
      if (
        e.altKey ||
        e.metaKey ||
        e.ctrlKey ||
        !selected ||
        (e.target as HTMLElement)?.closest("input,textarea,select")
      )
        return;
      if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
        e.preventDefault();
        const at = sorted.findIndex((i) => i.id === selected.id);
        const id =
          sorted[(at + (e.key === "ArrowRight" ? 1 : -1) + sorted.length) % sorted.length].id;
        onSelect(id);
        if (strip.current?.contains(document.activeElement))
          strip.current
            .querySelectorAll("button")
            [sorted.findIndex((item) => item.id === id)]?.focus();
      } else if (
        e.key === "Enter" &&
        !e.repeat &&
        !isBusy(state) &&
        !(e.target as HTMLElement)?.closest("button")
      ) {
        e.preventDefault();
        onPlay(selected.id);
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  });
  const pack = (item: Instance) => (
    <>
      <PackArt instance={item} />
      <span className="shelf-name">
        <strong>{item.name}</strong>
        <small>
          {item.mcVersion} · {loaderNames[item.loader.kind]}
        </small>
      </span>
      {panel !== "search" && pinned(item) && <Glyph name="star" size={13} fill />}
      {isBusy(runState(statuses[item.id])) && <i className="beacon" />}
    </>
  );
  const loader = selected?.loader;
  const ram = (selected?.memoryMb ?? memory) / 1024;
  return (
    <section className="scene">
      <div className="stage">
        <div
          className={selected && selected.name.length > 14 ? "hero long" : "hero"}
          key={selected?.id}
          onContextMenu={(e) => {
            if (selected) onMenu(selected.id, e.clientX, e.clientY);
          }}
        >
          <div className="edition">
            <i className="beacon" />
            Minecraft Java Edition
          </div>
          <h1 title={selected?.name}>{selected?.name ?? t("v2.first")}</h1>
          {selected && loader ? (
            <>
              <div className="build-data">
                <span>{selected.mcVersion}</span>
                <b>·</b>
                <span>
                  {loaderNames[loader.kind]}
                  {loader.kind !== "vanilla" && " " + loader.version}
                </span>
              </div>
              <div className="details">
                <ModCount instance={selected} onClick={onPacks} />
                <span title={t("v2.ram")}>
                  <Glyph name="ram" size={17} />
                  {Number(ram.toFixed(2)).toLocaleString(t("stats.locale"))}{" "}
                  {t("stats.locale") === "ru" ? "ГБ" : "GB"}
                </span>
                {selected.lastPlayed !== null &&
                  state.kind !== "preparing" &&
                  state.kind !== "stopping" && (
                    <span className="time">
                      <Glyph name="time" size={16} />
                      <PlayStats instance={selected} state={state} />
                    </span>
                  )}
              </div>
              <div className="launch-row">
                <PlayButton
                  state={state}
                  onPlay={() => onPlay(selected.id)}
                  onStop={() => onStop(selected.id)}
                  className="launch"
                  iconSize={26}
                />
                <button className="glass together-button" onClick={() => setPanel("together")}>
                  <Glyph name="together" size={22} />
                  {t("room.title")}
                  {room.role !== null && (
                    <i className={room.link === "online" ? "beacon" : "beacon off"} />
                  )}
                </button>
                <button
                  className="glass orb"
                  title={t("v2.folder")}
                  aria-label={t("v2.folder")}
                  onClick={() => onFolder(selected.id)}
                >
                  <Glyph name="folder" size={22} />
                </button>
                <MenuButton
                  className="glass orb"
                  label={t("instances.menu")}
                  onMenu={(x, y, toggle) => onMenu(selected.id, x, y, toggle)}
                >
                  <MoreIcon size={22} />
                </MenuButton>
              </div>
              {state.kind !== "idle" && (
                <div className="progress-info" role="status">
                  {state.kind === "preparing" ? (
                    <>
                      <span>{describeStatus(state.status, t)}</span>
                      <progress
                        max={100}
                        value={state.download ? percentOf(state.download) : undefined}
                      />
                    </>
                  ) : (
                    <InstanceState instanceId={selected.id} state={state} />
                  )}
                </div>
              )}
            </>
          ) : (
            <button className="play launch" onClick={onNew}>
              <PlusIcon />
              {t("instances.newTitle")}
            </button>
          )}
        </div>
      </div>
      {selected && (
        <footer className="controls">
          <div className="glass shelf">
            <button
              className="orb"
              title={t("v2.search") + " · Ctrl+K"}
              aria-label={t("v2.search")}
              onClick={() => setPanel("search")}
            >
              <SearchIcon size={20} />
            </button>
            <div
              className="pack-strip"
              ref={strip}
              onWheel={(e) => {
                if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) e.currentTarget.scrollLeft += e.deltaY;
              }}
            >
              <Liquid value={selected.id + pins.join(",")} />
              {sorted.map((item) => (
                <button
                  key={item.id}
                  className="pack"
                  title={item.name}
                  aria-pressed={selected.id === item.id}
                  onClick={() => onSelect(item.id)}
                  onDoubleClick={() => {
                    if (!isBusy(runState(statuses[item.id]))) onPlay(item.id);
                  }}
                  onContextMenu={(e) => {
                    onSelect(item.id);
                    onMenu(item.id, e.clientX, e.clientY);
                  }}
                >
                  {pack(item)}
                </button>
              ))}
            </div>
            <button
              className="orb"
              onClick={onNew}
              aria-label={t("instances.newTitle")}
              title={t("instances.newTitle") + " · Ctrl+N"}
            >
              <PlusIcon size={22} />
            </button>
          </div>
          <div className="glass tools">
            {(["worlds", "screenshots", "console"] as const).map((s) => (
              <button
                key={s}
                title={t(`v2.${s}`)}
                aria-label={t(`v2.${s}`)}
                onClick={() => setPanel(s)}
              >
                <Glyph name={s} size={21} />
                <span>{t(`v2.${s}`)}</span>
              </button>
            ))}
          </div>
        </footer>
      )}
      {panel === "search" && (
        <Sheet title={t("v2.search")} close={close}>
          <input
            className="finder"
            value={query}
            placeholder={t("v2.find")}
            aria-label={t("v2.find")}
            onChange={(e) => setQuery(e.currentTarget.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && filtered.length) select(filtered[0].id);
            }}
          />
          <div className="lib-list">
            {!filtered.length && <p className="lib-empty">{t("v2.none")}</p>}
            {filtered.map((item) => (
              <div className="result" key={item.id}>
                <button
                  className="pack"
                  aria-pressed={selected?.id === item.id}
                  onClick={() => select(item.id)}
                >
                  {pack(item)}
                </button>
                <button
                  className="orb"
                  aria-label={t(pinned(item) ? "v2.unstar" : "v2.star")}
                  title={t(pinned(item) ? "v2.unstar" : "v2.star")}
                  onClick={() => pin(item)}
                >
                  <Glyph name="star" fill={pinned(item)} />
                </button>
              </div>
            ))}
          </div>
        </Sheet>
      )}
      {panel === "console" && (
        <Sheet title={t("v2.console") + " · " + selected?.name} close={close}>
          <LogPanel entries={log} />
        </Sheet>
      )}
      {panel === "together" && selected && (
        <Together
          instance={selected}
          room={room}
          busy={isBusy(state)}
          close={close}
          onPlay={(joinRoom) => {
            close();
            onPlay(selected.id, joinRoom);
          }}
        />
      )}
      {panel && panel !== "search" && panel !== "console" && panel !== "together" && selected && (
        <Library
          onWallpaper={onWallpaper}
          id={selected.id}
          name={selected.name}
          initial={panel}
          busy={isBusy(state)}
          close={close}
        />
      )}
    </section>
  );
}
