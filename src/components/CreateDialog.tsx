import { useEffect, useId, type ReactNode } from "react";
import type { AppError, Instance, Loader } from "../api";
import { useT } from "../i18n";
import { CreateInstanceForm } from "./CreateInstanceForm";
import { CloseIcon } from "./icons";
import { IconPicker } from "./InstanceIcon";
import { MemoryField } from "./MemoryField";

interface DialogProps {
  title: string;
  onClose: () => void;
  children: ReactNode;
  /** Пошире — для окон с текстом (разбор краша). */
  wide?: boolean;
}

/** Окно поверх лаунчера. Закрывается Esc, крестиком и кликом мимо. */
export function Dialog({ title, onClose, children, wide = false }: DialogProps) {
  const t = useT();
  const titleId = useId();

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
      <div className={wide ? "dialog wide" : "dialog"} role="dialog" aria-modal="true" aria-labelledby={titleId}>
        <header className="dialog-header">
          <h2 id={titleId} className="prompt">
            {title}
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
        {children}
      </div>
    </div>
  );
}

interface Props {
  /** Есть — окно меняет этот инстанс, нет — создаёт новый. */
  instance?: Instance;
  onClose: () => void;
  /** Должна сама показать ошибку; окно закрывается только при успехе. */
  onSubmit: (name: string, mcVersion: string, loader: Loader) => Promise<boolean>;
  /** Картинка сборки поменялась (только при изменении — у новой сборки её ещё нет). */
  onIconChange?: (instance: Instance) => void;
  /** Память из общих настроек — с ней сравнивают свою (только при изменении). */
  sharedMemoryMb?: number;
  onMemoryChange?: (memoryMb: number | null) => Promise<void>;
  onError?: (error: AppError) => void;
}

/** Окно с формой инстанса: новый или изменить существующий. */
export function CreateDialog({
  instance,
  onClose,
  onSubmit,
  onIconChange,
  sharedMemoryMb,
  onMemoryChange,
  onError,
}: Props) {
  const t = useT();

  return (
    <Dialog title={instance ? t("instances.editTitle") : t("instances.newTitle")} onClose={onClose}>
      {instance && onIconChange && <IconPicker instance={instance} onChange={onIconChange} />}
      {/* Картинка и память записываются сразу, «сохранить» — для названия и версии. */}
      {instance && sharedMemoryMb !== undefined && onMemoryChange && onError && (
        <MemoryField
          instance={instance}
          sharedMb={sharedMemoryMb}
          onSave={onMemoryChange}
          onError={onError}
        />
      )}
      <CreateInstanceForm
        initial={instance}
        onSubmit={async (name, mcVersion, loader) => {
          const done = await onSubmit(name, mcVersion, loader);
          if (done) onClose();
          return done;
        }}
      />
    </Dialog>
  );
}

interface ConfirmProps {
  title: string;
  text: string;
  confirmLabel: string;
  onConfirm: () => void;
  onClose: () => void;
}

/** «Точно?» перед тем, что не отменить кнопкой. Esc и «отмена» ничего не делают. */
export function ConfirmDialog({ title, text, confirmLabel, onConfirm, onClose }: ConfirmProps) {
  const t = useT();

  return (
    <Dialog title={title} onClose={onClose}>
      <p className="dialog-text">{text}</p>
      <div className="dialog-actions">
        <button type="button" className="button" onClick={onClose} autoFocus>
          {t("dialog.cancel")}
        </button>
        <button
          type="button"
          className="button danger"
          onClick={() => {
            onClose();
            onConfirm();
          }}
        >
          {confirmLabel}
        </button>
      </div>
    </Dialog>
  );
}
