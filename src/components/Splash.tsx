import { useEffect, useState } from "react";
import { Logo } from "./Logo";

/** Анимация сама по себе длится примерно столько; раньше заставку не убираем. */
const MIN_DURATION_MS = 2000;
/** Строки загрузки выходят после того, как допечаталось название (см. `.typed` в App.css). */
const LINES_DELAY_MS = 1300;
const LINE_STEP_MS = 120;
/** Столько длится исчезновение заставки (то же время — в App.css, `.splash`). */
const LEAVE_MS = 350;

interface Props {
  /** Данные загружены: можно уходить, как только доиграет анимация. */
  ready: boolean;
  /** Строки загрузки: каждая показывается как `[ ok ] текст`. */
  lines: string[];
  onDone: () => void;
}

/**
 * Заставка при запуске: прорисовка логотипа, печать названия и строки загрузки
 * с настоящими данными. Лаунчер уже работает под ней; клик или клавиша — пропустить.
 */
export function Splash({ ready, lines, onDone }: Props) {
  const [minimumPassed, setMinimumPassed] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setMinimumPassed(true), MIN_DURATION_MS);
    const skip = () => setLeaving(true);
    window.addEventListener("keydown", skip);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", skip);
    };
  }, []);

  useEffect(() => {
    if (ready && minimumPassed) setLeaving(true);
  }, [ready, minimumPassed]);

  useEffect(() => {
    if (!leaving) return;
    const timer = setTimeout(onDone, LEAVE_MS);
    return () => clearTimeout(timer);
  }, [leaving, onDone]);

  return (
    <div
      className={leaving ? "splash leaving" : "splash"}
      onClick={() => setLeaving(true)}
      aria-hidden="true"
    >
      <div className="splash-inner">
        <Logo size={96} className="splash-mark" />
        <div className="splash-word">
          <span className="typed">
            effort<span className="dim">launcher</span>
          </span>
          <span className="caret" />
        </div>
        <div className="splash-lines">
          {lines.map((line, index) => (
            <div
              key={index}
              className="splash-line"
              style={{ animationDelay: `${LINES_DELAY_MS + index * LINE_STEP_MS}ms` }}
            >
              <span className="ok">[ ok ]</span> {line}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
