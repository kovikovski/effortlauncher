import { useEffect, useId, useRef, useState } from "react";
import { CheckIcon, ChevronIcon } from "./icons";

interface Props<T extends string> {
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
  /** Для экранного диктора и подсказки. */
  label: string;
  className?: string;
}

/**
 * Свой выпадающий список вместо `<select>`: системный список GTK/Windows рисуется
 * средствами ОС и не похож на лаунчер. Закрывается кликом мимо и Esc; ↑/↓ и Enter —
 * выбор с клавиатуры.
 */
export function Dropdown<T extends string>({ value, options, onChange, label, className }: Props<T>) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const root = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const listId = useId();
  const current = options.find(([option]) => option === value);

  useEffect(() => {
    if (!open) return;
    setActive(Math.max(0, options.findIndex(([option]) => option === value)));
    const outside = (event: MouseEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", outside, true);
    return () => window.removeEventListener("mousedown", outside, true);
  }, [open]);

  // Длинный список (версии игры — сотни пунктов): подсвеченный пункт всегда на виду —
  // и выбранный при открытии, и тот, к которому ушли стрелками.
  useEffect(() => {
    if (!open) return;
    list.current
      ?.querySelector<HTMLElement>(".dropdown-option.active")
      ?.scrollIntoView({ block: "nearest" });
  }, [open, active]);

  function choose(option: T) {
    setOpen(false);
    if (option !== value) onChange(option);
  }

  function onKey(event: React.KeyboardEvent) {
    if (event.key === "Escape" && open) {
      // Закрываем только список, а не окно, в котором он стоит (окна тоже ловят Esc).
      event.stopPropagation();
      setOpen(false);
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      if (!open) {
        setOpen(true);
        return;
      }
      const step = event.key === "ArrowDown" ? 1 : -1;
      setActive((index) => (index + step + options.length) % options.length);
    } else if ((event.key === "Enter" || event.key === " ") && open) {
      event.preventDefault();
      choose(options[active][0]);
    }
  }

  return (
    <div className={`dropdown ${open ? "open" : ""} ${className ?? ""}`} ref={root} onKeyDown={onKey}>
      <button
        type="button"
        className="dropdown-button"
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={listId}
        aria-label={label}
        title={label}
        onClick={() => setOpen((now) => !now)}
      >
        <span className="dropdown-value">{current?.[1] ?? value}</span>
        <ChevronIcon up={open} size={14} />
      </button>
      {open && (
        <div className="dropdown-list" role="listbox" id={listId} aria-label={label} ref={list}>
          {options.map(([option, text], index) => (
            <button
              key={option}
              type="button"
              role="option"
              aria-selected={option === value}
              className={`dropdown-option${index === active ? " active" : ""}`}
              onMouseEnter={() => setActive(index)}
              onClick={() => choose(option)}
            >
              <span className="dropdown-check" aria-hidden="true">
                {option === value && <CheckIcon size={13} />}
              </span>
              {text}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}
