import { useRef, useState } from "react";
import { asAppError, clearInstanceIcon, setInstanceIcon, type Instance } from "../api";
import { describeError, useT } from "../i18n";
import { squareIcon, useInstanceIcon } from "../instanceIcon";
import { CloseIcon } from "./icons";

/**
 * Своя картинка сборки — квадрат с картинкой фоном. Картинки нет — ничего не рисуется,
 * и место выглядит как раньше. Пока картинка грузится, квадрат пустой: раскладка не прыгает.
 */
export function InstanceIcon({ instance, className }: { instance: Instance; className: string }) {
  const url = useInstanceIcon(instance);
  if (!instance.icon) return null;
  return (
    <span
      className={`instance-icon ${className}`}
      style={url ? { backgroundImage: `url(${url})` } : undefined}
      aria-hidden="true"
    />
  );
}

interface PickerProps {
  instance: Instance;
  /** Бэкенд вернул сборку с новой картинкой (или без неё). */
  onChange: (instance: Instance) => void;
  /** Один квадрат без подписи и кнопок (шапка на странице «сборки»): клик — выбрать,
   *  крестик в углу — убрать. */
  compact?: boolean;
}

/**
 * Выбор картинки в окне «изменить»: квадрат-превью и кнопки. Меняется сразу, без
 * «сохранить» — как фон в настройках.
 */
export function IconPicker({ instance, onChange, compact = false }: PickerProps) {
  const t = useT();
  const url = useInstanceIcon(instance);
  const input = useRef<HTMLInputElement>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function change(work: () => Promise<Instance>) {
    setBusy(true);
    setError(null);
    try {
      onChange(await work());
    } catch (err) {
      // Битый файл не открылся ещё в окне — это та же «не картинка», что и у бэкенда.
      setError(err instanceof Error ? t("error.notAnImage") : describeError(asAppError(err), t));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className={compact ? "icon-picker compact" : "icon-picker"}>
      <button
        type="button"
        className="icon-picker-preview"
        style={url ? { backgroundImage: `url(${url})` } : undefined}
        onClick={() => input.current?.click()}
        disabled={busy}
        aria-label={t("icon.pick")}
        title={t("icon.pick")}
      >
        {!instance.icon && "+"}
      </button>
      {compact && instance.icon && (
        <button
          type="button"
          className="icon-picker-clear"
          onClick={() => change(() => clearInstanceIcon(instance.id))}
          disabled={busy}
          aria-label={t("icon.remove")}
          title={t("icon.remove")}
        >
          <CloseIcon size={11} />
        </button>
      )}
      {compact && error && <p className="form-error">{error}</p>}
      {!compact && (
        <div className="icon-picker-text">
          <span className="loader-label">{t("icon.label")}</span>
          <div className="icon-picker-buttons">
            <button
              type="button"
              className="button"
              onClick={() => input.current?.click()}
              disabled={busy}
            >
              {t("icon.pick")}
            </button>
            {instance.icon && (
              <button
                type="button"
                className="button"
                onClick={() => change(() => clearInstanceIcon(instance.id))}
                disabled={busy}
              >
                {t("icon.remove")}
              </button>
            )}
          </div>
          {error && <p className="form-error">{error}</p>}
        </div>
      )}
      <input
        ref={input}
        type="file"
        accept="image/png,image/jpeg,image/webp,image/gif"
        hidden
        onChange={(event) => {
          const file = event.currentTarget.files?.[0];
          // Сбрасываем, чтобы повторный выбор того же файла тоже сработал.
          event.currentTarget.value = "";
          if (file) void change(async () => setInstanceIcon(instance.id, await squareIcon(file)));
        }}
      />
    </div>
  );
}
