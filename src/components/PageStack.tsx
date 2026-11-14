import { useEffect, useState, type ReactNode } from "react";
import { PAGES, type Page } from "./Rail";

/**
 * Сколько едет страница при обычной скорости — как переключение воркспейсов в Hyprland
 * у разработчика (speed 4.5). То же время — `--swipe-time` в App.css.
 */
export const SWIPE_MS = 450;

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
  /** Сколько идёт переход, мс (с учётом выбранной скорости анимаций). */
  duration: number;
  render: (page: Page) => ReactNode;
}

/**
 * Страницы лаунчера с анимированным переключением. Как именно они сменяются (всплытие,
 * растворение, вбок, вертикальный «свайп») — решает CSS по `data-page-animation`; здесь —
 * только слои: пока переход идёт, на экране обе страницы, потом старая убирается.
 * Направление (`down` — к пункту ниже на панели) нужно «свайпу» и «вбок».
 */
export function PageStack({ page, animate, duration, render }: Props) {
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
    const timer = window.setTimeout(settle, duration + 60);
    return () => window.clearTimeout(timer);
  }, [moving, shown, duration]);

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
