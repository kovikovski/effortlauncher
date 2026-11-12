import type { Instance } from "../api";
import { useT } from "../i18n";
import { isBusy, type RunState } from "../runState";
import { PlayIcon } from "./icons";
import { InstanceState } from "./InstanceState";

interface Props {
  instance: Instance;
  state: RunState;
  selected: boolean;
  onSelect: () => void;
  onPlay: () => void;
}

/** Карточка инстанса в виде маленького окна терминала. */
export function InstanceCard({ instance, state, selected, onSelect, onPlay }: Props) {
  const t = useT();

  return (
    // Клик по карточке выбирает её (и её лог). С клавиатуры выбор срабатывает,
    // когда фокус попадает на кнопку «играть» внутри.
    <article
      className={selected ? "card selected" : "card"}
      onClick={onSelect}
      onFocusCapture={onSelect}
    >
      <header className="card-titlebar">
        <span className="card-dots" aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <span className="card-name" title={instance.name}>
          {instance.name}
        </span>
      </header>
      <div className="card-body">
        <code className="card-command">
          <span className="sign">$</span> minecraft --version {instance.mcVersion}
        </code>
        <InstanceState state={state} />
      </div>
      <button
        type="button"
        className="play"
        disabled={isBusy(state)}
        onClick={(event) => {
          event.stopPropagation();
          onPlay();
        }}
      >
        <PlayIcon size={14} /> {t("instances.play")}
      </button>
    </article>
  );
}
