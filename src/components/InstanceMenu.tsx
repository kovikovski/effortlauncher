import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useT } from "../i18n";
import { CopyIcon, EditIcon, FolderIcon, TrashIcon } from "./icons";

/** Что можно сделать с инстансом из меню. */
export type InstanceAction = "edit" | "duplicate" | "folder" | "mods" | "delete";

/** Куда и для какого инстанса открыто меню. Координаты — точка клика, в CSS-пикселях окна. */
export interface MenuAnchor {
  id: string;
  x: number;
  y: number;
}

interface Props {
  anchor: MenuAnchor;
  /** Инстанс готовится или играет: менять, копировать и удалять его нельзя. */
  busy: boolean;
  onAction: (action: InstanceAction) => void;
  onClose: () => void;
}

/**
 * Своё контекстное меню инстанса: открывается правым кликом по инстансу или кнопкой «⋯».
 * Браузерное меню в лаунчере выключено, это — замена ему. Закрывается кликом мимо, Esc,
 * прокруткой и при смене размера окна.
 */
export function InstanceMenu({ anchor, busy, onAction, onClose }: Props) {
  const t = useT();
  const ref = useRef<HTMLDivElement>(null);
  const [position, setPosition] = useState({ left: anchor.x, top: anchor.y });

  // Меню у края окна не должно уезжать за край: сдвигаем внутрь, когда известен его размер.
  useLayoutEffect(() => {
    const menu = ref.current;
    if (!menu) return;
    const margin = 6;
    const { width, height } = menu.getBoundingClientRect();
    setPosition({
      left: Math.max(margin, Math.min(anchor.x, window.innerWidth - width - margin)),
      top: Math.max(margin, Math.min(anchor.y, window.innerHeight - height - margin)),
    });
    menu.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus();
  }, [anchor]);

  useEffect(() => {
    const closeOutside = (event: MouseEvent) => {
      const target = event.target as Element;
      // Кнопка «⋯» сама закрывает и открывает меню по клику — не мешаем ей.
      if (ref.current?.contains(target) || target.closest?.("[data-menu-trigger]")) return;
      onClose();
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        moveFocus(ref.current, event.key === "ArrowDown" ? 1 : -1);
      }
    };
    window.addEventListener("mousedown", closeOutside, true);
    window.addEventListener("keydown", onKey);
    window.addEventListener("resize", onClose);
    window.addEventListener("scroll", onClose, true);
    return () => {
      window.removeEventListener("mousedown", closeOutside, true);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("resize", onClose);
      window.removeEventListener("scroll", onClose, true);
    };
  }, [onClose]);

  const item = (action: InstanceAction, icon: ReactNode, label: string, disabled = false) => (
    <button
      type="button"
      role="menuitem"
      className={action === "delete" ? "menu-item danger" : "menu-item"}
      disabled={disabled}
      title={disabled ? t("instances.busyHint") : undefined}
      onClick={() => {
        onClose();
        onAction(action);
      }}
    >
      {icon}
      {label}
    </button>
  );

  return (
    <div ref={ref} className="menu" role="menu" style={position}>
      {item("edit", <EditIcon size={15} />, t("instances.edit"), busy)}
      {item("duplicate", <CopyIcon size={15} />, t("instances.duplicate"), busy)}
      {item("folder", <FolderIcon size={15} />, t("instances.openFolder"))}
      {item("mods", <FolderIcon size={15} />, t("instances.openMods"))}
      <hr className="menu-separator" />
      {item("delete", <TrashIcon size={15} />, t("instances.delete"), busy)}
    </div>
  );
}

/**
 * Открыть меню инстанса в точке окна. `toggle` — открыто кнопкой «⋯»: повторное
 * нажатие на неё закрывает меню, а не открывает заново.
 */
export type OpenMenu = (x: number, y: number, toggle?: boolean) => void;

interface MenuButtonProps {
  className?: string;
  label: string;
  onMenu: OpenMenu;
  children: ReactNode;
}

/** Кнопка «⋯»: открывает меню под собой. */
export function MenuButton({ className, label, onMenu, children }: MenuButtonProps) {
  return (
    <button
      type="button"
      className={className ? `icon-button ${className}` : "icon-button"}
      data-menu-trigger
      aria-haspopup="menu"
      aria-label={label}
      title={label}
      onClick={(event) => {
        event.stopPropagation();
        const rect = event.currentTarget.getBoundingClientRect();
        onMenu(rect.left, rect.bottom + 4, true);
      }}
    >
      {children}
    </button>
  );
}

function moveFocus(menu: HTMLElement | null, step: number) {
  if (!menu) return;
  const items = [...menu.querySelectorAll<HTMLButtonElement>("button:not(:disabled)")];
  const current = items.indexOf(document.activeElement as HTMLButtonElement);
  items[(current + step + items.length) % items.length]?.focus();
}
