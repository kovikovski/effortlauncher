import type { Instance } from "../api";
import { useT } from "../i18n";
import { isBusy, type RunState } from "../runState";
import { MoreIcon, PlayIcon } from "./icons";
import { InstanceState } from "./InstanceState";
import { MenuButton, type OpenMenu } from "./InstanceMenu";

interface Props {
  instance: Instance;
  state: RunState;
  selected: boolean;
  onSelect: () => void;
  onPlay: () => void;
  onMenu: OpenMenu;
}

/** Карточка инстанса в виде маленького окна терминала. */
export function InstanceCard({ instance, state, selected, onSelect, onPlay, onMenu }: Props) {
  const t = useT();

  return (
    // Клик по карточке выбирает её (и её лог). С клавиатуры выбор срабатывает,
    // когда фокус попадает на кнопку «играть» внутри. Правый клик — меню действий.
    <article
      className={selected ? "card selected" : "card"}
      onClick={onSelect}
      onFocusCapture={onSelect}
      onContextMenu={(event) => {
        event.preventDefault();
        onSelect();
        onMenu(event.clientX, event.clientY);
      }}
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
        <MenuButton className="card-more" onMenu={onMenu} label={t("instances.menu")}>
          <MoreIcon size={16} />
        </MenuButton>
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
