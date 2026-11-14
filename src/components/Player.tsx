import { useEffect, useRef, useState, type RefObject, type WheelEvent } from "react";
import {
  getVolume,
  mediaArt,
  mediaControl,
  nowPlaying,
  setMuted,
  setVolume,
  startVisualizer,
  type MediaControl,
  type NowPlaying,
  type PlayerPlace,
  type Volume,
} from "../api";
import { useT } from "../i18n";
import { NextIcon, NoteIcon, PauseIcon, PlayIcon, PreviousIcon, VolumeIcon } from "./icons";

/** Как часто спрашивать систему, что играет. */
const POLL_MS = 1000;
/** Как часто сдвигать полоску прогресса между опросами. */
const TICK_MS = 500;
/** Островок сворачивается не сразу: мышь чуть вышла за край — он не мигает. */
const COLLAPSE_MS = 280;
/** Громкость меняют и мимо лаунчера (клавишами, в панели) — пока островок раскрыт, сверяемся. */
const VOLUME_POLL_MS = 1500;
/** Шаг громкости колесом мыши. */
const VOLUME_STEP = 0.05;
/** Ползунок шлёт значения пачкой — системе отдаём не чаще этого. */
const VOLUME_SEND_MS = 60;
/** Кадров визуализатора нет дольше этого (Windows в тишине молчит) — полоски опускаются. */
const STALE_MS = 150;
/** Полоска визуализатора и промежуток, в пикселях. Высота — в CSS (--bars-height). */
const BAR_WIDTH = 4;
const BAR_GAP = 3;
/** Полосок на сторону: в обычном окне и в широком — тогда полоса тянется дальше в стороны. */
const BARS = 16;
const BARS_WIDE = 40;
/** «Широкое» окно — развёрнутое на весь экран или около того. */
const WIDE_WINDOW = "(min-width: 1400px)";

/** Последний ответ системы и момент, когда он пришёл: между опросами позиция досчитывается. */
interface Snapshot {
  now: NowPlaying;
  at: number;
}

interface Props {
  place: PlayerPlace;
  /** Полоски спектра по бокам. */
  visualizer: boolean;
  /** Ничего не играет и не стоит на паузе — островок уезжает за край окна. */
  autoHide: boolean;
}

/**
 * Плеер-«островок», как остров в панели Hyprland: растёт из края окна. Свёрнутый —
 * обложка, название, ⏮ ⏯ ⏭ и громкость; наведи мышь — раскроется: крупная обложка,
 * исполнитель, время, ползунок громкости. По бокам — спектр того, что играет («как cava»).
 *
 * Играет любой плеер системы (Spotify, браузер…). Всё состояние живёт здесь, чтобы
 * раз в полсекунды перерисовывался только плеер, а не весь лаунчер; полоски рисуются
 * прямо в canvas, мимо React.
 */
export function Player({ place, visualizer, autoHide }: Props) {
  const t = useT();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [, setTick] = useState(0);
  const [expanded, setExpanded] = useState(false);
  // Обычно трек есть, только пока играет или на паузе (так отвечает бэкенд). Плеер без
  // названия и не играющий — это тоже «ничего»: показывать в островке нечего.
  const track = snapshot?.now;
  const present = !!track && (track.playing || track.title !== "" || track.artist !== "");
  const hidden = autoHide && !present;
  const collapseTimer = useRef<number | undefined>(undefined);
  const artUrl = useArt(snapshot?.now.artKey ?? null);
  const visible = useWindowVisible();
  const volume = useVolume(expanded);
  const left = useRef<HTMLCanvasElement>(null);
  const right = useRef<HTMLCanvasElement>(null);

  const now = snapshot?.now ?? null;
  const playing = now?.playing ?? false;
  const listening = visualizer && playing && visible;
  const count = useMediaQuery(WIDE_WINDOW) ? BARS_WIDE : BARS;
  const bars = useVisualizer(listening, count);
  useSpectrum(bars, left, right, place, listening, count);
  // Ширина полосы — из числа полосок, чтобы canvas всегда совпадал с рисунком.
  const barsStyle = { flexBasis: `${count * (BAR_WIDTH + BAR_GAP) - BAR_GAP}px` };

  const remember = (next: NowPlaying | null) =>
    setSnapshot(next ? { now: next, at: performance.now() } : null);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const poll = async () => {
      // Окно свёрнуто — спрашивать незачем.
      if (!document.hidden) {
        try {
          const next = await nowPlaying();
          if (!cancelled) remember(next);
        } catch (err) {
          console.error("плеер: не удалось узнать, что играет", err);
        }
      }
      if (!cancelled) timer = window.setTimeout(poll, POLL_MS);
    };
    poll();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, []);

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => setTick((tick) => tick + 1), TICK_MS);
    return () => window.clearInterval(id);
  }, [playing]);

  useEffect(() => () => window.clearTimeout(collapseTimer.current), []);

  // Музыка кончилась, пока островок был раскрыт: прячется он уже свёрнутым.
  useEffect(() => {
    if (hidden) setExpanded(false);
  }, [hidden]);

  async function control(command: MediaControl) {
    // ⏯ отвечает сразу, не дожидаясь плеера: иначе кажется, что кнопка не нажалась.
    if (command === "playPause" && snapshot) {
      setSnapshot({ now: { ...snapshot.now, playing: !snapshot.now.playing }, at: performance.now() });
    }
    try {
      await mediaControl(command);
      remember(await nowPlaying());
    } catch (err) {
      console.error("плеер: команда не прошла", err);
    }
  }

  function expand() {
    window.clearTimeout(collapseTimer.current);
    setExpanded(true);
  }

  function collapse() {
    window.clearTimeout(collapseTimer.current);
    collapseTimer.current = window.setTimeout(() => setExpanded(false), COLLAPSE_MS);
  }

  function wheel(event: WheelEvent) {
    if (!volume.value || event.deltaY === 0) return;
    volume.change(volume.value.level + (event.deltaY < 0 ? VOLUME_STEP : -VOLUME_STEP));
  }

  const elapsed =
    now?.positionMs == null || !snapshot
      ? null
      : Math.min(
          now.positionMs + (now.playing ? performance.now() - snapshot.at : 0),
          now.lengthMs ?? Number.POSITIVE_INFINITY,
        );
  const progress = elapsed !== null && now?.lengthMs ? elapsed / now.lengthMs : null;
  const level = Math.round((volume.value?.level ?? 0) * 100);

  const buttons = (size: number) => (
    <div className="island-buttons">
      <button
        type="button"
        onClick={() => control("previous")}
        aria-label={t("player.previous")}
        title={t("player.previous")}
      >
        <PreviousIcon size={size} />
      </button>
      <button
        type="button"
        className="main"
        onClick={() => control("playPause")}
        aria-label={t(playing ? "player.pause" : "player.play")}
        title={t(playing ? "player.pause" : "player.play")}
      >
        {playing ? <PauseIcon size={size} /> : <PlayIcon size={size} />}
      </button>
      <button
        type="button"
        onClick={() => control("next")}
        aria-label={t("player.next")}
        title={t("player.next")}
      >
        <NextIcon size={size} />
      </button>
    </div>
  );

  const mute = volume.value && (
    <button
      type="button"
      className={volume.value.muted ? "island-mute muted" : "island-mute"}
      onClick={volume.toggleMute}
      aria-label={t(volume.value.muted ? "player.unmute" : "player.mute")}
      title={`${t(volume.value.muted ? "player.unmute" : "player.mute")} · ${level}%`}
    >
      <VolumeIcon size={15} muted={volume.value.muted} />
    </button>
  );

  return (
    // Спрятанный островок остаётся в документе: так он плавно уезжает и выезжает, а опрос
    // плеера не прерывается — иначе было бы не узнать, что музыка снова заиграла.
    <div className={`island-dock ${place}${hidden ? " hidden" : ""}`} aria-hidden={hidden || undefined}>
      <div className={expanded ? "island-row expanded" : "island-row"}>
        <canvas ref={left} className="island-bars" style={barsStyle} aria-hidden="true" />

        <div
          className="island"
          onMouseEnter={expand}
          onMouseLeave={collapse}
          onWheel={wheel}
          title={now?.player}
        >
          <div className="island-body">
            {/* Свёрнутый: только обложка и название по центру. Кнопки и громкость — в
                раскрытом; колесо мыши над островком крутит громкость и так. */}
            <div className="island-compact" aria-hidden={expanded || undefined}>
              <Art url={artUrl} className="island-art" iconSize={12} />
              <span className="island-title">{now ? now.title || "—" : t("player.nothing")}</span>
            </div>

            {/* Раскрытый: проявляется чуть позже начала раскрытия, исчезает сразу. */}
            <div className="island-full" aria-hidden={!expanded || undefined}>
              <Art url={artUrl} className="island-art big" iconSize={26} />
              <div className="island-info">
                <div className="island-name">{now ? now.title || "—" : t("player.nothing")}</div>
                {now && (
                  <div className="island-artist">
                    {[now.artist, now.player].filter(Boolean).join(" · ")}
                  </div>
                )}
                {progress !== null && (
                  <div className="island-time">
                    <span>{clock(elapsed)}</span>
                    <div className="island-progress">
                      <div style={{ width: `${progress * 100}%` }} />
                    </div>
                    <span>{clock(now?.lengthMs ?? null)}</span>
                  </div>
                )}
              </div>
              <div className="island-bottom">
                {now && buttons(18)}
                {volume.value && (
                  <div className="island-volume">
                    {mute}
                    <input
                      type="range"
                      min={0}
                      max={100}
                      value={level}
                      aria-label={t("player.volume")}
                      onChange={(event) => volume.change(Number(event.currentTarget.value) / 100)}
                    />
                    <code>{level}%</code>
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>

        <canvas ref={right} className="island-bars" style={barsStyle} aria-hidden="true" />
      </div>
    </div>
  );
}

function Art({ url, className, iconSize }: { url: string | null; className: string; iconSize: number }) {
  return (
    <div className={className} style={url ? { backgroundImage: `url(${url})` } : undefined}>
      {!url && <NoteIcon size={iconSize} />}
    </div>
  );
}

/** 83 000 мс → «1:23». */
function clock(ms: number | null): string {
  if (ms === null) return "";
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** Подходит ли окно под медиазапрос (`(min-width: …)`); меняется вместе с окном. */
function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const update = () => setMatches(media.matches);
    update();
    media.addEventListener("change", update);
    return () => media.removeEventListener("change", update);
  }, [query]);
  return matches;
}

/** Окно видно (не свёрнуто): прятанному окну ни визуализатор, ни опрос не нужны. */
function useWindowVisible(): boolean {
  const [visible, setVisible] = useState(!document.hidden);
  useEffect(() => {
    const update = () => setVisible(!document.hidden);
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible;
}

/**
 * Громкость системы. Двигаешь ползунок — видно сразу, а системе значение уходит не чаще
 * раза в `VOLUME_SEND_MS` (каждое — запуск wpctl/pactl на Linux).
 */
function useVolume(watch: boolean) {
  const [value, setValue] = useState<Volume | null>(null);
  const pending = useRef<number | null>(null);
  const sending = useRef(false);

  useEffect(() => {
    let cancelled = false;
    const refresh = () => {
      // Пока значение уходит в систему, не перебиваем его старым.
      if (sending.current) return;
      getVolume()
        .then((current) => !cancelled && !sending.current && setValue(current))
        .catch((err) => console.error("громкость не читается", err));
    };
    refresh();
    if (!watch) {
      return () => {
        cancelled = true;
      };
    }
    const id = window.setInterval(refresh, VOLUME_POLL_MS);
    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [watch]);

  function flush() {
    const level = pending.current;
    if (level === null) {
      sending.current = false;
      return;
    }
    pending.current = null;
    setVolume(level)
      .catch((err) => console.error("громкость не поменялась", err))
      .finally(() => window.setTimeout(flush, VOLUME_SEND_MS));
  }

  function change(level: number) {
    const clamped = Math.min(1, Math.max(0, level));
    // Крутят громкость — значит, хотят слышать: звук включается.
    if (value?.muted) setMuted(false).catch((err) => console.error("звук не включился", err));
    setValue((current) => current && { level: clamped, muted: false });
    pending.current = clamped;
    if (!sending.current) {
      sending.current = true;
      flush();
    }
  }

  function toggleMute() {
    if (!value) return;
    const muted = !value.muted;
    setValue({ ...value, muted });
    setMuted(muted).catch((err) => console.error("звук не переключился", err));
  }

  return { value, change, toggleMute };
}

interface Bars {
  /** Уровни 0–1: сначала левый канал, потом правый; басы первыми. */
  levels: Float32Array;
  /** Когда пришёл последний кадр (performance.now). */
  at: number;
}

/**
 * Пока `active`, бэкенд слушает звук системы и складывает кадры по `count` полосок на
 * сторону сюда (мимо React). Сменилось число полосок — визуализатор перезапускается.
 */
function useVisualizer(active: boolean, count: number): RefObject<Bars> {
  const bars = useRef<Bars>({ levels: new Float32Array(count * 2), at: 0 });

  useEffect(() => {
    bars.current = { levels: new Float32Array(count * 2), at: 0 };
    if (!active) return;
    let cancelled = false;
    let stop: (() => void) | null = null;
    startVisualizer(count, (levels) => {
      const target = bars.current.levels;
      for (let i = 0; i < target.length; i++) target[i] = (levels[i] ?? 0) / 100;
      bars.current.at = performance.now();
    })
      .then((off) => {
        if (cancelled) off();
        else stop = off;
      })
      // Нет parec или звук не открылся — просто без полосок.
      .catch((err) => console.warn("визуализатор не включился", err));
    return () => {
      cancelled = true;
      stop?.();
    };
  }, [active, count]);

  return bars;
}

/**
 * Рисует полоски в два canvas на каждом кадре экрана. Кадры от бэкенда приходят 60 раз
 * в секунду, а экран бывает 144–180 Гц — между ними полоски плавно догоняют цель.
 * Музыка встала — полоски опускаются, и рисование останавливается.
 */
function useSpectrum(
  bars: RefObject<Bars>,
  left: RefObject<HTMLCanvasElement | null>,
  right: RefObject<HTMLCanvasElement | null>,
  place: PlayerPlace,
  active: boolean,
  count: number,
) {
  useEffect(() => {
    const shown = new Float32Array(count * 2);
    let frame = 0;
    const draw = (time: number) => {
      const fresh = active && time - bars.current.at < STALE_MS;
      let moving = false;
      for (let i = 0; i < shown.length; i++) {
        const target = fresh ? (bars.current.levels[i] ?? 0) : 0;
        shown[i] += (target - shown[i]) * 0.45;
        if (shown[i] < 0.004) shown[i] = 0;
        else moving = true;
      }
      paint(left.current, shown.subarray(0, count), "left", place);
      paint(right.current, shown.subarray(count), "right", place);
      if (active || moving) frame = requestAnimationFrame(draw);
    };
    frame = requestAnimationFrame(draw);
    return () => cancelAnimationFrame(frame);
  }, [bars, left, right, place, active, count]);
}

/** Одна сторона: басы — у самого островка, полоски растут от края окна. */
function paint(
  canvas: HTMLCanvasElement | null,
  levels: Float32Array,
  side: "left" | "right",
  place: PlayerPlace,
) {
  if (!canvas) return;
  const ratio = window.devicePixelRatio;
  const width = canvas.clientWidth;
  const height = canvas.clientHeight;
  if (canvas.width !== Math.round(width * ratio) || canvas.height !== Math.round(height * ratio)) {
    canvas.width = Math.round(width * ratio);
    canvas.height = Math.round(height * ratio);
  }
  const context = canvas.getContext("2d");
  if (!context) return;
  context.setTransform(ratio, 0, 0, ratio, 0, 0);
  context.clearRect(0, 0, width, height);
  // Цвет — акцент из CSS (color у canvas), чтобы полоски менялись вместе с темой.
  context.fillStyle = getComputedStyle(canvas).color;
  const step = BAR_WIDTH + BAR_GAP;
  for (let i = 0; i < levels.length; i++) {
    if (levels[i] <= 0) continue;
    const barHeight = Math.max(2, levels[i] * height);
    const x = side === "right" ? i * step : width - BAR_WIDTH - i * step;
    const y = place === "top" ? 0 : height - barHeight;
    // К краю — бледнее: полоски «растворяются» в стороны от островка.
    context.globalAlpha = 1 - (i / levels.length) * 0.6;
    context.fillRect(x, y, BAR_WIDTH, barHeight);
  }
  context.globalAlpha = 1;
}

/** Обложка как blob-адрес. Новая метка — новая картинка, старый адрес освобождается. */
function useArt(key: string | null): string | null {
  const [url, setUrl] = useState<string | null>(null);

  useEffect(() => {
    if (!key) {
      setUrl(null);
      return;
    }
    let cancelled = false;
    let created: string | null = null;
    mediaArt()
      .then((bytes) => {
        if (cancelled) return;
        if (bytes.byteLength === 0) {
          setUrl(null);
          return;
        }
        created = URL.createObjectURL(new Blob([bytes]));
        setUrl(created);
      })
      .catch(() => {
        if (!cancelled) setUrl(null);
      });
    return () => {
      cancelled = true;
      if (created) URL.revokeObjectURL(created);
    };
  }, [key]);

  return url;
}
