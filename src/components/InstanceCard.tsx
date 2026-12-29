import { loaderTag, type Instance } from "../api";
import { useT } from "../i18n";
import type { RunState } from "../runState";
import { MoreIcon } from "./icons";
import { InstanceIcon } from "./InstanceIcon";
import { InstanceState } from "./InstanceState";
import { MenuButton, type OpenMenu } from "./InstanceMenu";
import { PlayButton } from "./PlayButton";
import { PlayStats } from "./PlayStats";

interface Props {
  instance: Instance;
  state: RunState;
  selected: boolean;
  onSelect: () => void;
  onPlay: () => void;
  onStop: () => void;
  onMenu: OpenMenu;
}

/** Карточка инстанса в виде маленького окна терминала. */
export function InstanceCard({
  instance,
  state,
  selected,
  onSelect,
  onPlay,
  onStop,
  onMenu,
}: Props) {
  const t = useT();
  // «$ 1.21.1 neoforge» — версия игры и ядро, без лишнего.
  const command = (
    <code className="card-command">
      <span className="sign">$</span> {instance.mcVersion} {loaderTag(instance.loader)}
    </code>
  );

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
      {/* Своя картинка — квадратом слева от версии и состояния; без неё — как раньше. */}
      {instance.icon ? (
        <div className="card-body has-icon">
          <InstanceIcon instance={instance} className="card-icon" />
          <div className="card-text">
            {command}
            <InstanceState state={state} loader={instance.loader} instanceId={instance.id} />
            <PlayStats instance={instance} state={state} />
          </div>
        </div>
      ) : (
        <div className="card-body">
          {command}
          <InstanceState state={state} loader={instance.loader} instanceId={instance.id} />
          <PlayStats instance={instance} state={state} />
        </div>
      )}
      <PlayButton state={state} onPlay={onPlay} onStop={onStop} iconSize={14} />
    </article>
  );
}
