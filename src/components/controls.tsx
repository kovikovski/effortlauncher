import { Liquid } from "./Liquid";
// Общие элементы управления: выбор из вариантов, флажок, ползунок.

import { useEffect, useRef, useState, type ReactNode } from "react";

interface ChoiceProps<T extends string> {
  label: string;
  /** `null` — не выбрано ничего (например, вид собран вручную, а не одной из заготовок). */
  value: T | null;
  /** Подпись варианта — обычно текст, но можно и с пометкой («бета»). */
  options: [T, ReactNode][];
  /** Дополнительный класс для варианта — например, чтобы показать шрифт им самим. */
  optionClass?: (option: T) => string;
  onChange: (value: T) => void;
}

/** Выбор одного варианта из нескольких: `● русский  ○ english`. */
export function Choice<T extends string>({
  label,
  value,
  options,
  optionClass,
  onChange,
}: ChoiceProps<T>) {
  return (
    <div className="choice" role="radiogroup" aria-label={label}>
      <Liquid value={value} />
      {options.map(([option, text]) => (
        <button
          key={option}
          type="button"
          role="radio"
          aria-checked={option === value}
          className={`choice-option ${option === value ? "active" : ""} ${optionClass?.(option) ?? ""}`}
          onClick={() => onChange(option)}
        >
          <span className="mark" aria-hidden="true">
            {option === value ? "●" : "○"}
          </span>
          {text}
        </button>
      ))}
    </div>
  );
}

export function Check({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
}) {
  return (
    <label className="checkbox">
      <input
        type="checkbox"
        checked={checked}
        onChange={(event) => onChange(event.currentTarget.checked)}
      />
      {label}
    </label>
  );
}

interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step?: number;
  unit?: string;
  /** Как показать значение рядом (по умолчанию — число и `unit`). */
  format?: (value: number) => string;
  onChange: (value: number) => void;
}

// Пока ручка движется, обновляется лишь сам ползунок. Применяем настройку
// на отпускании или после короткой паузы при управлении клавиатурой.
export function Slider({ label, value, min, max, step, unit = "", format, onChange }: SliderProps) {
  const [draft, setDraft] = useState<number | null>(null);
  const pending = useRef<number | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const dragging = useRef(false);
  const latest = useRef(onChange);
  latest.current = onChange;
  const shown = draft ?? value;
  const percent = (100 * (shown - min)) / Math.max(1, max - min);
  function commit() {
    window.clearTimeout(timer.current);
    const next = pending.current;
    pending.current = null;
    if (next !== null) {
      latest.current(next);
      setDraft(null);
    }
  }
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      if (pending.current !== null) latest.current(pending.current);
    },
    [],
  );
  const release = () => {
    dragging.current = false;
    commit();
  };
  const text = format ? format(shown) : shown + unit;
  return (
    <div className="slider">
      <div className="range-bed">
        <input
          type="range"
          min={min}
          max={max}
          step={step}
          value={shown}
          aria-label={label}
          aria-valuetext={text}
          onPointerDown={(e) => {
            dragging.current = true;
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerUp={release}
          onPointerCancel={release}
          onLostPointerCapture={release}
          onBlur={release}
          onKeyUp={commit}
          onChange={(e) => {
            pending.current = e.currentTarget.valueAsNumber;
            setDraft(pending.current);
            window.clearTimeout(timer.current);
            if (!dragging.current) timer.current = window.setTimeout(commit, 135);
          }}
        />
        <div className="rail-bed" aria-hidden="true">
          <i style={{ transform: `scaleX(${percent / 100})` }} />
          <span style={{ left: percent + "%" }}>
            <b />
          </span>
        </div>
      </div>
      <output className="slider-value">{text}</output>
    </div>
  );
}
