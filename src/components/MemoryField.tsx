import { useEffect, useRef, useState } from "react";
import {
  asAppError,
  memoryAdvice,
  systemMemory,
  type AppError,
  type Instance,
  type MemoryAdvice,
} from "../api";
import { useT } from "../i18n";
import { Choice, Slider } from "./controls";

interface SliderProps {
  value: number;
  onChange: (memoryMb: number) => void;
  /** Для какой сборки посоветовать; нет — без совета. */
  instance: Instance | null;
}

/** Ползунок памяти с советом под сборку и предупреждением, если отдано слишком много. */
export function MemorySlider({ value, onChange, instance }: SliderProps) {
  const t = useT();
  const totalMb = useSystemMemory();
  const advice = useAdvice(instance?.id ?? null);
  const gigabytes = useGigabytes();

  // Ползунок — до трёх четвертей памяти компьютера (остальное — системе), но не больше 32 ГБ.
  // Не знаем, сколько памяти, — до 16 ГБ. Уже выбранное больше — ползунок дотягивается до него.
  const limit = totalMb ? Math.min(32_768, Math.floor((totalMb * 0.75) / 512) * 512) : 16_384;
  const max = Math.max(limit, value, 2048);
  const tooMuch = totalMb !== null && value > totalMb / 2;

  return (
    <div className="memory">
      <Slider
        label={t("settings.memory")}
        value={value}
        min={1024}
        max={max}
        step={512}
        format={gigabytes}
        onChange={onChange}
      />
      {tooMuch && (
        <p className="form-warning" role="note">
          {t("memory.tooMuch", { total: gigabytes(totalMb) })}
        </p>
      )}
      {instance && advice && advice.memoryMb !== value && (
        <p className="memory-advice">
          {advice.mods > 0
            ? t("memory.adviceMods", { name: instance.name, mods: advice.mods })
            : t("memory.advice", { name: instance.name })}
          <button type="button" className="link-button" onClick={() => onChange(advice.memoryMb)}>
            {t("memory.apply", { value: gigabytes(advice.memoryMb) })}
          </button>
        </p>
      )}
    </div>
  );
}

interface FieldProps {
  instance: Instance;
  /** Память из общих настроек, МБ. */
  sharedMb: number;
  /** Записывает выбор; `null` — как в настройках. */
  onSave: (memoryMb: number | null) => Promise<void>;
  onError: (error: AppError) => void;
}

/** Ползунок шлёт десятки изменений в секунду — на диск пишем, когда его отпустили. */
const SAVE_DELAY_MS = 300;

/** Память одной сборки — в окне «изменить инстанс»: общая или своя. */
export function MemoryField({ instance, sharedMb, onSave, onError }: FieldProps) {
  const t = useT();
  const gigabytes = useGigabytes();
  const [chosen, setChosen] = useState<number | null>(instance.memoryMb);
  /** Записать отложенный выбор; `null` — всё записано. */
  const flush = useRef<(() => void) | null>(null);
  const timer = useRef<number | undefined>(undefined);

  // Окно закрыли раньше, чем подошло время записи, — последний выбор не теряем.
  useEffect(
    () => () => {
      window.clearTimeout(timer.current);
      flush.current?.();
    },
    [],
  );

  function choose(memoryMb: number | null) {
    setChosen(memoryMb);
    flush.current = () => {
      flush.current = null;
      onSave(memoryMb).catch((err) => onError(asAppError(err)));
    };
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => flush.current?.(), SAVE_DELAY_MS);
  }

  return (
    <div className="loader-field">
      <span className="loader-label">{t("settings.memory")}</span>
      <Choice<"shared" | "own">
        label={t("settings.memory")}
        value={chosen === null ? "shared" : "own"}
        options={[
          ["shared", t("memory.shared", { value: gigabytes(sharedMb) })],
          ["own", t("memory.own")],
        ]}
        onChange={(kind) => choose(kind === "own" ? (chosen ?? sharedMb) : null)}
      />
      {chosen !== null && <MemorySlider value={chosen} onChange={choose} instance={instance} />}
    </div>
  );
}

/** 1536 → «1.5 ГБ». */
export function useGigabytes(): (mb: number) => string {
  const t = useT();
  return (mb) => t("settings.gb", { value: mb % 1024 === 0 ? mb / 1024 : (mb / 1024).toFixed(1) });
}

/** Вся память компьютера, МБ; `null` — пока не знаем или система не сказала. */
export function useSystemMemory(): number | null {
  const [totalMb, setTotalMb] = useState<number | null>(null);
  useEffect(() => {
    systemMemory()
      .then(setTotalMb)
      .catch(() => setTotalMb(null));
  }, []);
  return totalMb;
}

function useAdvice(id: string | null): MemoryAdvice | null {
  const [advice, setAdvice] = useState<MemoryAdvice | null>(null);
  useEffect(() => {
    setAdvice(null);
    if (!id) return;
    let cancelled = false;
    // Совет — не обязательная вещь: не посчитался — просто не показываем.
    memoryAdvice(id)
      .then((next) => !cancelled && setAdvice(next))
      .catch((err) => console.warn("совет по памяти не посчитался", err));
    return () => {
      cancelled = true;
    };
  }, [id]);
  return advice;
}
