import { useEffect, useState, type ReactNode } from "react";
import { PAGES, type Page } from "./Rail";

/** Сколько едет страница. Как переключение воркспейсов в Hyprland у разработчика: speed 4.5. */
const SWIPE_MS = 450;

interface Layer {
  page: Page;
  /** `in` — въезжает, `out` — уезжает, `idle` — просто стоит. */
  phase: "idle" | "in" | "out";
  /** Куда едем: `down` — к пункту ниже на панели (новая страница выезжает снизу). */
  direction: "down" | "up";
}

interface Props {
  page: Page;
  /** Выключено — страницы просто сменяются, без движения. */
  animate: boolean;
  render: (page: Page) => ReactNode;
}

/**
 * Страницы лаунчера с переключением «свайпом», как воркспейсы: новая выезжает снизу
 * или сверху, старая уезжает в другую сторону и растворяется. Пока они едут, на экране
 * обе; потом старая убирается.
 */
export function PageStack({ page, animate, render }: Props) {
  const [shown, setShown] = useState(page);
  const [layers, setLayers] = useState<Layer[]>([{ page, phase: "idle", direction: "down" }]);

  // Страница сменилась — перестраиваем слои прямо во время отрисовки (так React советует
  // подстраивать состояние под новые свойства): без лишнего кадра, где видна старая.
  if (page !== shown) {
    const direction = PAGES.indexOf(page) > PAGES.indexOf(shown) ? "down" : "up";
    setShown(page);
    setLayers(
      animate
        ? [
            { page: shown, phase: "out", direction },
            { page, phase: "in", direction },
          ]
        : [{ page, phase: "idle", direction }],
    );
  }

  // Убираем уехавшую страницу. По таймеру, а не только по окончании анимации: окно на
  // невидимом воркспейсе кадров не рисует, и событие о конце анимации может не прийти.
  const moving = layers.length > 1 || layers[0].phase !== "idle";
  useEffect(() => {
    if (!moving) return;
    const timer = window.setTimeout(settle, SWIPE_MS + 60);
    return () => window.clearTimeout(timer);
  }, [moving, shown]);

  function settle() {
    setLayers((current) =>
      current
        .filter((layer) => layer.phase !== "out")
        .map((layer) => ({ ...layer, phase: "idle" as const })),
    );
  }

  return (
    <div className="page-stack">
      {layers.map((layer) => (
        <div
          // Ключ — страница: въехавшая страница остаётся тем же компонентом, когда
          // успокаивается, и не теряет своё состояние (прокрутку, открытый лог…).
          key={layer.page}
          className={`page-layer ${layer.phase} ${layer.direction}`}
          aria-hidden={layer.phase === "out" || undefined}
          onAnimationEnd={(event) => {
            if (event.target === event.currentTarget && layer.phase === "in") settle();
          }}
        >
          {render(layer.page)}
        </div>
      ))}
    </div>
  );
}
