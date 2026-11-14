import { loaderSuffix, type Instance } from "../api";
import { useT } from "../i18n";
import { InstanceIcon } from "./InstanceIcon";

interface Props {
  instances: Instance[];
  selectedId: string | null;
  onSelect: (id: string) => void;
  /** Правый клик по инстансу — меню действий в точке клика. */
  onMenu: (id: string, x: number, y: number) => void;
}

export function InstanceList({ instances, selectedId, onSelect, onMenu }: Props) {
  const t = useT();

  if (instances.length === 0) {
    return <p className="empty">{t("instances.empty")}</p>;
  }

  return (
    <ul className="instance-list">
      {instances.map((instance) => (
        <li key={instance.id}>
          <button
            type="button"
            className={instance.id === selectedId ? "instance selected" : "instance"}
            onClick={() => onSelect(instance.id)}
            onContextMenu={(event) => {
              event.preventDefault();
              onSelect(instance.id);
              onMenu(instance.id, event.clientX, event.clientY);
            }}
          >
            {/* Своя картинка — маленьким квадратом слева; без неё — как раньше. */}
            <InstanceIcon instance={instance} className="list-icon" />
            <span className="instance-text">
              <span className="instance-name">{instance.name}</span>
              <span className="instance-version">
                {instance.mcVersion}
                {loaderSuffix(instance.loader)}
              </span>
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
