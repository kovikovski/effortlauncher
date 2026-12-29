import type { CSSProperties } from "react";
import type { RailStyle } from "../api";
import { useT, type Key } from "../i18n";
import { BoxIcon, GearIcon, PlayCircleIcon, PuzzleIcon, type IconComponent } from "./icons";
import { Logo } from "./Logo";

/**
 * Страницы сверху вниз — в том порядке, в каком они стоят на панели. По нему же решается,
 * куда ехать при переключении: к пункту ниже — новая страница выезжает снизу, выше — сверху.
 */
export const PAGES = ["account", "play", "settings", "mods", "packs"] as const;
export type Page = (typeof PAGES)[number];

/** Пункты под логотипом. Логотип — сам по себе пункт: он ведёт к аккаунту. */
const ITEMS: [Page, Key, IconComponent][] = [
  ["play", "nav.play", PlayCircleIcon],
  ["settings", "nav.settings", GearIcon],
  ["mods", "nav.mods", PuzzleIcon],
  ["packs", "nav.packs", BoxIcon],
];

/** Разделы панели по порядку — для Ctrl+1…4. */
export const RAIL_PAGES = ITEMS.map(([item]) => item);

interface Props {
  page: Page;
  /**
   * `auto` — узкая, под мышью выезжает со значками и надписями; `full` — значок и надпись;
   * `icons` — одни значки; `text` — одни надписи (как в первых версиях).
   */
  variant: RailStyle;
  onNavigate: (page: Page) => void;
}

/** Панель слева (или справа — как выбрано в настройках): логотип и разделы лаунчера. */
export function Rail({ page, variant, onNavigate }: Props) {
  const t = useT();
  const active = ITEMS.findIndex(([item]) => item === page);

  return (
    <nav className={`rail ${variant}`}>
      <button
        type="button"
        className={page === "account" ? "rail-logo active" : "rail-logo"}
        onClick={() => onNavigate("account")}
        aria-label={t("nav.account")}
        aria-current={page === "account" ? "page" : undefined}
        title={t("nav.account")}
      >
        <Logo size={30} />
      </button>

      {/* Подсветка выбранного пункта — одна на всех: она переезжает к новому пункту, а не
          перескакивает. Пока открыт аккаунт, её не видно. */}
      <div className="rail-items" style={{ "--active": Math.max(active, 0) } as CSSProperties}>
        <span className={active < 0 ? "rail-marker hidden" : "rail-marker"} aria-hidden="true" />
        {ITEMS.map(([item, label, Icon], index) => (
          <button
            key={item}
            type="button"
            className={item === page ? "rail-item active" : "rail-item"}
            onClick={() => onNavigate(item)}
            aria-current={item === page ? "page" : undefined}
            // Без надписи название раздела — в подсказке (там же клавиши) и для экранного диктора.
            aria-label={variant === "icons" ? t(label) : undefined}
            title={`${t(label)} · Ctrl+${index + 1}`}
          >
            {variant !== "text" && (
              <span className="rail-icon">
                <Icon size={18} />
              </span>
            )}
            {variant !== "icons" && <span className="rail-label">{t(label)}</span>}
          </button>
        ))}
      </div>
    </nav>
  );
}
