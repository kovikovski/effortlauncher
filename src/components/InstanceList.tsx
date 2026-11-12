import type { Instance } from "../api";
import { useT } from "../i18n";

interface Props {
  instances: Instance[];
  selectedId: string | null;
  onSelect: (id: string) => void;
}

export function InstanceList({ instances, selectedId, onSelect }: Props) {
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
          >
            <span className="instance-name">{instance.name}</span>
            <span className="instance-version">{instance.mcVersion}</span>
          </button>
        </li>
      ))}
    </ul>
  );
}
