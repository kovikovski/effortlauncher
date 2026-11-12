import { useEffect, useState } from "react";
import { mediaArt, mediaControl, nowPlaying, type MediaControl, type NowPlaying } from "../api";
import { useT } from "../i18n";
import { NextIcon, NoteIcon, PauseIcon, PlayIcon, PreviousIcon } from "./icons";

/** Как часто спрашивать систему, что играет. */
const POLL_MS = 1000;
/** Как часто сдвигать полоску прогресса между опросами. */
const TICK_MS = 500;

export type PlayerPlace = "top" | "bottom" | "right";

/** Последний ответ системы и момент, когда он пришёл: между опросами позиция досчитывается. */
interface Snapshot {
  now: NowPlaying;
  at: number;
}

/**
 * Плеер-«остров»: что играет в системе (любой плеер — Spotify, браузер…), обложка,
 * прогресс и кнопки. Всё его состояние живёт здесь, чтобы раз в полсекунды
 * перерисовывался только он, а не весь лаунчер.
 */
export function Player({ place }: { place: PlayerPlace }) {
  const t = useT();
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [, setTick] = useState(0);
  const artUrl = useArt(snapshot?.now.artKey ?? null);

  const remember = (now: NowPlaying | null) =>
    setSnapshot(now ? { now, at: performance.now() } : null);

  useEffect(() => {
    let cancelled = false;
    let timer: number | undefined;
    const poll = async () => {
      // Окно свёрнуто — спрашивать незачем.
      if (!document.hidden) {
        try {
          const now = await nowPlaying();
          if (!cancelled) remember(now);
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

  const now = snapshot?.now ?? null;
  const playing = now?.playing ?? false;

  useEffect(() => {
    if (!playing) return;
    const id = window.setInterval(() => setTick((tick) => tick + 1), TICK_MS);
    return () => window.clearInterval(id);
  }, [playing]);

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

  if (!now) {
    return (
      <div className={`player-dock ${place}`}>
        <div className="player idle">
          <NoteIcon size={15} />
          <span>{t("player.nothing")}</span>
        </div>
      </div>
    );
  }

  const elapsed =
    now.positionMs === null || !snapshot
      ? null
      : Math.min(
          now.positionMs + (now.playing ? performance.now() - snapshot.at : 0),
          now.lengthMs ?? Number.POSITIVE_INFINITY,
        );
  const progress = elapsed !== null && now.lengthMs ? elapsed / now.lengthMs : null;

  return (
    <div className={`player-dock ${place}`}>
      <div className="player" title={now.player}>
        <div
          className="player-art"
          style={artUrl ? { backgroundImage: `url(${artUrl})` } : undefined}
        >
          {!artUrl && <NoteIcon size={18} />}
        </div>

        <div className="player-info">
          <div className="player-title">{now.title || "—"}</div>
          <div className="player-artist">{now.artist || now.player}</div>
          {progress !== null && (
            <div className="player-time">
              <span>{clock(elapsed)}</span>
              <div className="player-progress">
                <div className="player-progress-bar" style={{ width: `${progress * 100}%` }} />
              </div>
              <span>{clock(now.lengthMs)}</span>
            </div>
          )}
        </div>

        <div className="player-controls">
          <button
            type="button"
            onClick={() => control("previous")}
            aria-label={t("player.previous")}
            title={t("player.previous")}
          >
            <PreviousIcon size={16} />
          </button>
          <button
            type="button"
            className="main"
            onClick={() => control("playPause")}
            aria-label={t(now.playing ? "player.pause" : "player.play")}
            title={t(now.playing ? "player.pause" : "player.play")}
          >
            {now.playing ? <PauseIcon size={16} /> : <PlayIcon size={16} />}
          </button>
          <button
            type="button"
            onClick={() => control("next")}
            aria-label={t("player.next")}
            title={t("player.next")}
          >
            <NextIcon size={16} />
          </button>
        </div>
      </div>
    </div>
  );
}

/** 83 000 мс → «1:23». */
function clock(ms: number | null): string {
  if (ms === null) return "";
  const seconds = Math.floor(ms / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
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
