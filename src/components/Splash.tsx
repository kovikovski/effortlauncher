import { useEffect, useState } from "react";
import { Logo } from "./Logo";

/**
 * Тайминги заставки. Анимация сама по себе длится примерно `minMs`, раньше заставку не
 * убираем; строки загрузки выходят, когда допечаталось название (см. `.typed` в App.css).
 * `fast` — при «перезапуске» после крупной смены настроек: то же, но почти вдвое быстрее
 * (ускоренные времена анимаций — `.splash.fast` в App.css).
 */
const TIMINGS = {
  normal: { minMs: 2000, linesDelayMs: 1300, lineStepMs: 120 },
  fast: { minMs: 1100, linesDelayMs: 750, lineStepMs: 60 },
};
/** Столько длится исчезновение заставки (то же время — в App.css, `.splash`). */
const LEAVE_MS = 350;

interface Props {
  /** Данные загружены: можно уходить, как только доиграет анимация. */
  ready: boolean;
  /** Строки загрузки: каждая показывается как `[ ok ] текст`. */
  lines: string[];
  onDone: () => void;
  /** Ускоренная — для «перезапуска» после крупной смены настроек. */
  fast?: boolean;
}

/**
 * Заставка при запуске: прорисовка логотипа, печать названия и строки загрузки
 * с настоящими данными. Лаунчер уже работает под ней; клик или клавиша — пропустить.
 */
export function Splash({ ready, lines, onDone, fast = false }: Props) {
  const timing = TIMINGS[fast ? "fast" : "normal"];
  const [minimumPassed, setMinimumPassed] = useState(false);
  const [leaving, setLeaving] = useState(false);

  useEffect(() => {
    const timer = setTimeout(() => setMinimumPassed(true), timing.minMs);
    const skip = () => setLeaving(true);
    window.addEventListener("keydown", skip);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", skip);
    };
  }, [timing.minMs]);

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
      className={`splash${fast ? " fast" : ""}${leaving ? " leaving" : ""}`}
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
              style={{ animationDelay: `${timing.linesDelayMs + index * timing.lineStepMs}ms` }}
            >
              <span className="ok">[ ok ]</span> {line}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
