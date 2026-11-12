import { useT } from "../i18n";
import type { RunState } from "../runState";
import { PlayIcon, StopIcon } from "./icons";

interface Props {
  state: RunState;
  onPlay: () => void;
  onStop: () => void;
  /** Дополнительный класс: `big`, `focus-play`… */
  className?: string;
  iconSize: number;
  /** Только значок, без подписи (подпись — во всплывающей подсказке). */
  iconOnly?: boolean;
  /** Для подсказки у кнопки-значка: какой инстанс. */
  name?: string;
}

/**
 * Одна кнопка на запуск и остановку: пока игра идёт, «играть» становится «остановить».
 * Пока игра готовится или закрывается, кнопка недоступна.
 */
export function PlayButton({ state, onPlay, onStop, className, iconSize, iconOnly, name }: Props) {
  const t = useT();
  const stop = state.kind === "running" || state.kind === "stopping";
  const label = t(stop ? "instances.stop" : "instances.play");
  const classes = ["play", stop ? "stop" : "", className ?? ""].filter(Boolean).join(" ");

  return (
    <button
      type="button"
      className={classes}
      disabled={state.kind === "preparing" || state.kind === "stopping"}
      onClick={(event) => {
        // Кнопка внутри карточки или строки: клик не должен ещё и «выбирать» их.
        event.stopPropagation();
        if (stop) onStop();
        else onPlay();
      }}
      aria-label={iconOnly ? `${label} ${name ?? ""}`.trim() : undefined}
      title={iconOnly ? label : undefined}
    >
      {stop ? <StopIcon size={iconSize} /> : <PlayIcon size={iconSize} />}
      {!iconOnly && label}
    </button>
  );
}
