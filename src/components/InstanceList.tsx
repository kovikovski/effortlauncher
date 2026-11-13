import type { Instance } from "../api";
import { useT } from "../i18n";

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
            <span className="instance-name">{instance.name}</span>
            <span className="instance-version">
              {instance.mcVersion}
              {instance.loader.kind === "vanilla" ? "" : ` · ${instance.loader.kind}`}
            </span>
          </button>
        </li>
      ))}
    </ul>
  );
}
