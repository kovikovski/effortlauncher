import { useEffect } from "react";
import { useT } from "../i18n";
import { CreateInstanceForm } from "./CreateInstanceForm";
import { CloseIcon } from "./icons";

interface Props {
  onClose: () => void;
  onCreate: (name: string, mcVersion: string) => Promise<boolean>;
}

/** Окно поверх лаунчера с формой нового инстанса. Закрывается Esc, кликом мимо и после создания. */
export function CreateDialog({ onClose, onCreate }: Props) {
  const t = useT();

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div
      className="overlay"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="dialog" role="dialog" aria-modal="true" aria-labelledby="create-title">
        <header className="dialog-header">
          <h2 id="create-title" className="prompt">
            {t("instances.newTitle")}
          </h2>
          <button
            type="button"
            className="icon-button"
            onClick={onClose}
            aria-label={t("instances.close")}
            title={t("instances.close")}
          >
            <CloseIcon size={16} />
          </button>
        </header>
        <CreateInstanceForm
          onCreate={async (name, mcVersion) => {
            const created = await onCreate(name, mcVersion);
            if (created) onClose();
            return created;
          }}
        />
      </div>
    </div>
  );
}
