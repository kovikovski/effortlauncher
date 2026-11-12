import type { ReactNode } from "react";
import { useT } from "../i18n";
import { GridIcon, SlidersIcon } from "./icons";

export type Page = "instances" | "settings";

interface Props {
  page: Page;
  onNavigate: (page: Page) => void;
}

/** Узкая панель слева: логотип и переход между страницами. */
export function Rail({ page, onNavigate }: Props) {
  const t = useT();

  return (
    <nav className="rail">
      <div className="rail-logo" aria-hidden="true">
        &gt;_
      </div>
      <RailButton
        active={page === "instances"}
        label={t("nav.instances")}
        onClick={() => onNavigate("instances")}
      >
        <GridIcon />
      </RailButton>
      <RailButton
        active={page === "settings"}
        label={t("nav.settings")}
        onClick={() => onNavigate("settings")}
      >
        <SlidersIcon />
      </RailButton>
    </nav>
  );
}

interface ButtonProps {
  active: boolean;
  label: string;
  onClick: () => void;
  children: ReactNode;
}

function RailButton({ active, label, onClick, children }: ButtonProps) {
  return (
    <button
      type="button"
      className={active ? "rail-button active" : "rail-button"}
      onClick={onClick}
      aria-label={label}
      aria-current={active ? "page" : undefined}
      title={label}
    >
      {children}
    </button>
  );
}
