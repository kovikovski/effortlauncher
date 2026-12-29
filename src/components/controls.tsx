// Общие элементы управления: выбор из вариантов, флажок, ползунок.

import type { ReactNode } from "react";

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
export function Choice<T extends string>({ label, value, options, optionClass, onChange }: ChoiceProps<T>) {
  return (
    <div className="choice" role="radiogroup" aria-label={label}>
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

export function Slider({ label, value, min, max, step, unit = "", format, onChange }: SliderProps) {
  return (
    <div className="slider">
      <input
        type="range"
        min={min}
        max={max}
        step={step}
        value={value}
        aria-label={label}
        onChange={(event) => onChange(Number(event.currentTarget.value))}
      />
      <code className="slider-value">{format ? format(value) : `${value}${unit}`}</code>
    </div>
  );
}
