import { useEffect, useState } from "react";
import type { Instance } from "../api";
import { useT, type Translate } from "../i18n";
import type { RunState } from "../runState";

const MINUTE = 60;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

interface Props {
  instance: Instance;
  state: RunState;
}

/**
 * «сыграно 6 ч · вчера», а пока игра идёт — сколько длится этот заход. Ни разу не
 * запускали или игра готовится — ничего: пустая строка только занимала бы место.
 */
export function PlayStats({ instance, state }: Props) {
  const t = useT();
  const now = useNow();
  if (instance.lastPlayed === null) return null;

  const since = Math.max(0, now - instance.lastPlayed);
  if (state.kind === "running") {
    // «0 мин» ни о чём не говорит — ждём первую минуту.
    if (since < MINUTE) return null;
    return <span className="play-stats">{t("stats.session", { time: duration(since, t) })}</span>;
  }
  if (state.kind !== "idle" && state.kind !== "crashed") return null;
  const when = ago(since, t);
  return (
    <span className="play-stats">
      {instance.playSeconds >= MINUTE
        ? `${t("stats.played", { time: duration(instance.playSeconds, t) })} · ${when}`
        : when}
    </span>
  );
}

/** 21780 → «6 ч 3 мин»; с десяти часов минуты уже ни к чему. */
function duration(seconds: number, t: Translate): string {
  const hours = Math.floor(seconds / HOUR);
  const minutes = Math.floor((seconds % HOUR) / MINUTE);
  if (hours === 0) return t("stats.minutes", { count: minutes });
  if (hours >= 10 || minutes === 0) return t("stats.hours", { count: hours });
  return `${t("stats.hours", { count: hours })} ${t("stats.minutes", { count: minutes })}`;
}

/** Когда играли — словами самого языка: «5 минут назад», «вчера». */
function ago(seconds: number, t: Translate): string {
  if (seconds < MINUTE) return t("stats.justNow");
  const format = new Intl.RelativeTimeFormat(t("stats.locale"), { numeric: "auto" });
  if (seconds < HOUR) return format.format(-Math.floor(seconds / MINUTE), "minute");
  if (seconds < DAY) return format.format(-Math.floor(seconds / HOUR), "hour");
  return format.format(-Math.floor(seconds / DAY), "day");
}

/** Текущее время в секундах; обновляется раз в полминуты. */
function useNow(): number {
  const read = () => Math.floor(Date.now() / 1000);
  const [now, setNow] = useState(read);
  useEffect(() => {
    const id = window.setInterval(() => setNow(read()), 30_000);
    return () => window.clearInterval(id);
  }, []);
  // Запуск мог случиться между обновлениями — берём свежее время и при перерисовке.
  return Math.max(now, read());
}
