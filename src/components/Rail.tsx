import { Liquid } from "./Liquid";
import type { RailStyle } from "../api";
import { useT } from "../i18n";
import { GearIcon, UserIcon } from "./icons";
import { Glyph } from "./GlassIcons";
import { Logo } from "./Logo";

export const PAGES = ["play", "packs", "mods", "settings", "account"] as const;
export type Page = (typeof PAGES)[number];
export const RAIL_PAGES = PAGES;
const tabs = ["play", "packs", "mods"] as const;

interface Props {
  page: Page;
  variant: RailStyle;
  onNavigate: (page: Page) => void;
}

export function Rail({ page, variant, onNavigate }: Props) {
  const t = useT();
  function props(item: Page) {
    const label = t(`nav.${item}`);
    return {
      "aria-current": item === page ? ("page" as const) : undefined,
      "aria-label": label,
      title: label + " · Ctrl+" + (PAGES.indexOf(item) + 1),
      onClick: () => onNavigate(item),
    };
  }
  return (
    <header className="mast">
      <button className="brand" onClick={() => onNavigate("play")} aria-label="Effort Launcher V2">
        <Logo size={46} />
        <strong>Effort</strong>
        <small>V2</small>
      </button>
      <nav className={"glass switcher " + variant}>
        <Liquid value={page} />
        {tabs.map((item) => (
          <button key={item} {...props(item)}>
            <Glyph name={item === "play" ? "home" : item} size={18} />
            <span>{t(`nav.${item}`)}</span>
          </button>
        ))}
      </nav>
      <div className="utilities">
        <button className="glass orb" {...props("settings")}>
          <GearIcon size={21} />
        </button>
        <button className="glass orb" {...props("account")}>
          <UserIcon size={21} />
        </button>
      </div>
    </header>
  );
}
