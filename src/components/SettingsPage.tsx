import type { ReactNode } from "react";
import type { Appearance, LanguageSetting, Layout, Settings } from "../api";
import { ACCENT_PRESETS } from "../appearance";
import { useT } from "../i18n";

interface Props {
  settings: Settings;
  /** Сохраняет сразу: отдельной кнопки «Сохранить» нет. */
  onChange: (settings: Settings) => void;
  /** Картинка фона, если выбрана, — для превью. */
  backgroundUrl: string | null;
  onPickBackground: (file: File) => void;
  onClearBackground: () => void;
}

export function SettingsPage({
  settings,
  onChange,
  backgroundUrl,
  onPickBackground,
  onClearBackground,
}: Props) {
  const t = useT();
  const { appearance } = settings;
  const setAppearance = (patch: Partial<Appearance>) =>
    onChange({ ...settings, appearance: { ...appearance, ...patch } });

  return (
    <section className="page settings-page">
      <header className="page-header">
        <h1 className="prompt">{t("settings.title")}</h1>
      </header>

      <div className="settings">
        <h2 className="settings-group"># {t("settings.general")}</h2>

        <Row label={t("settings.language")}>
          <Choice<LanguageSetting>
            label={t("settings.language")}
            value={settings.language}
            options={[
              ["auto", t("settings.languageAuto")],
              // Названия языков — на самих этих языках: так их найдёт и тот,
              // кто случайно переключился на незнакомый.
              ["ru", "русский"],
              ["en", "english"],
            ]}
            onChange={(language) => onChange({ ...settings, language })}
          />
        </Row>

        <Row label={t("settings.layout")}>
          <Choice<Layout>
            label={t("settings.layout")}
            value={settings.layout}
            options={[
              ["cards", t("settings.layoutCards")],
              ["list", t("settings.layoutList")],
            ]}
            onChange={(layout) => onChange({ ...settings, layout })}
          />
        </Row>

        <Row label={t("settings.startup")}>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={settings.startupAnimation}
              onChange={(event) =>
                onChange({ ...settings, startupAnimation: event.currentTarget.checked })
              }
            />
            {t("settings.startupAnimation")}
          </label>
        </Row>

        <h2 className="settings-group"># {t("settings.appearance")}</h2>

        <Row label={t("settings.accent")}>
          <div className="swatches" role="radiogroup" aria-label={t("settings.accent")}>
            {ACCENT_PRESETS.map(([color, name]) => (
              <button
                key={color}
                type="button"
                role="radio"
                aria-checked={appearance.accent.toLowerCase() === color}
                aria-label={t(name)}
                title={t(name)}
                className="swatch"
                style={{ background: color }}
                onClick={() => setAppearance({ accent: color })}
              />
            ))}
            {/* Свой цвет: системная пипетка (GTK на Linux, своя у Windows). */}
            <label className="swatch custom" title={t("settings.accentCustom")}>
              <input
                type="color"
                value={appearance.accent}
                aria-label={t("settings.accentCustom")}
                onChange={(event) => setAppearance({ accent: event.currentTarget.value })}
              />
            </label>
            <code className="accent-code">{appearance.accent}</code>
          </div>
        </Row>

        <Row label={t("settings.background")}>
          <div className="background-control">
            <div
              className="background-preview"
              style={backgroundUrl ? { backgroundImage: `url(${backgroundUrl})` } : undefined}
            >
              {!backgroundUrl && t("settings.backgroundNone")}
            </div>
            <div className="background-buttons">
              <label className="button">
                {t("settings.backgroundPick")}
                <input
                  type="file"
                  accept="image/png,image/jpeg,image/webp,image/gif"
                  hidden
                  onChange={(event) => {
                    const file = event.currentTarget.files?.[0];
                    // Сбрасываем, чтобы повторный выбор того же файла тоже сработал.
                    event.currentTarget.value = "";
                    if (file) onPickBackground(file);
                  }}
                />
              </label>
              {appearance.background && (
                <button type="button" className="button" onClick={onClearBackground}>
                  {t("settings.backgroundRemove")}
                </button>
              )}
            </div>
          </div>
        </Row>

        {appearance.background && (
          <>
            <Row label={t("settings.backgroundDim")}>
              <Slider
                label={t("settings.backgroundDim")}
                value={appearance.backgroundDim}
                max={90}
                unit="%"
                onChange={(backgroundDim) => setAppearance({ backgroundDim })}
              />
            </Row>
            <Row label={t("settings.backgroundBlur")}>
              <Slider
                label={t("settings.backgroundBlur")}
                value={appearance.backgroundBlur}
                max={20}
                unit="px"
                onChange={(backgroundBlur) => setAppearance({ backgroundBlur })}
              />
            </Row>
          </>
        )}
      </div>
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="setting">
      <span className="setting-label">{label}</span>
      <div className="setting-control">{children}</div>
    </div>
  );
}

interface ChoiceProps<T extends string> {
  label: string;
  value: T;
  options: [T, string][];
  onChange: (value: T) => void;
}

/** Выбор одного варианта из нескольких: `● русский  ○ english`. */
function Choice<T extends string>({ label, value, options, onChange }: ChoiceProps<T>) {
  return (
    <div className="choice" role="radiogroup" aria-label={label}>
      {options.map(([option, text]) => (
        <button
          key={option}
          type="button"
          role="radio"
          aria-checked={option === value}
          className={option === value ? "choice-option active" : "choice-option"}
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

interface SliderProps {
  label: string;
  value: number;
  max: number;
  unit: string;
  onChange: (value: number) => void;
}

function Slider({ label, value, max, unit, onChange }: SliderProps) {
  return (
    <div className="slider">
      <input
        type="range"
        min={0}
        max={max}
        value={value}
        aria-label={label}
        onChange={(event) => onChange(Number(event.currentTarget.value))}
      />
      <code className="slider-value">
        {value}
        {unit}
      </code>
    </div>
  );
}
