import type { ReactNode } from "react";
import type {
  Appearance,
  Corners,
  Font,
  LanguageSetting,
  Layout,
  PlayerPosition,
  RailSide,
  Settings,
} from "../api";
import { ACCENT_PRESETS, SCALES } from "../appearance";
import { useT } from "../i18n";

interface Props {
  settings: Settings;
  /**
   * Меняет настройки и сохраняет: отдельной кнопки «Сохранить» нет. Получает функцию от
   * самых свежих настроек, а не готовый объект — так быстрые изменения не затирают друг друга.
   */
  onChange: (update: (current: Settings) => Settings) => void;
  /** Картинка фона, если выбрана, — для превью. */
  backgroundUrl: string | null;
  onPickBackground: (file: File) => void;
  onClearBackground: () => void;
  onResetAppearance: () => void;
}

export function SettingsPage({
  settings,
  onChange,
  backgroundUrl,
  onPickBackground,
  onClearBackground,
  onResetAppearance,
}: Props) {
  const t = useT();
  const { appearance } = settings;
  const setAppearance = (patch: Partial<Appearance>) =>
    onChange((current) => ({ ...current, appearance: { ...current.appearance, ...patch } }));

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
            onChange={(language) => onChange((current) => ({ ...current, language }))}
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
            onChange={(layout) => onChange((current) => ({ ...current, layout }))}
          />
        </Row>

        <Row label={t("settings.startup")}>
          <label className="checkbox">
            <input
              type="checkbox"
              checked={settings.startupAnimation}
              onChange={(event) => {
                const startupAnimation = event.currentTarget.checked;
                onChange((current) => ({ ...current, startupAnimation }));
              }}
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
                min={0}
                max={90}
                unit="%"
                onChange={(backgroundDim) => setAppearance({ backgroundDim })}
              />
            </Row>
            <Row label={t("settings.backgroundBlur")}>
              <Slider
                label={t("settings.backgroundBlur")}
                value={appearance.backgroundBlur}
                min={0}
                max={20}
                unit="px"
                onChange={(backgroundBlur) => setAppearance({ backgroundBlur })}
              />
            </Row>
            <Row label={t("settings.panelOpacity")}>
              <Slider
                label={t("settings.panelOpacity")}
                value={appearance.panelOpacity}
                min={40}
                max={100}
                unit="%"
                onChange={(panelOpacity) => setAppearance({ panelOpacity })}
              />
            </Row>
          </>
        )}

        <h2 className="settings-group"># {t("settings.interface")}</h2>

        <Row label={t("settings.font")}>
          <Choice<Font>
            label={t("settings.font")}
            value={appearance.font}
            options={[
              // Названия шрифтов — их же шрифтом: сразу видно, как выглядит.
              ["jetbrains", "JetBrains Mono"],
              ["iosevka", "Iosevka"],
              ["system", t("settings.fontSystem")],
            ]}
            optionClass={(font) => `font-sample font-${font}`}
            onChange={(font) => setAppearance({ font })}
          />
        </Row>

        <Row label={t("settings.scale")}>
          <Choice<string>
            label={t("settings.scale")}
            value={String(appearance.scale)}
            options={SCALES.map((scale) => [String(scale), `${scale}%`])}
            onChange={(scale) => setAppearance({ scale: Number(scale) })}
          />
        </Row>

        <Row label={t("settings.corners")}>
          <Choice<Corners>
            label={t("settings.corners")}
            value={appearance.corners}
            options={[
              ["sharp", t("settings.cornersSharp")],
              ["rounded", t("settings.cornersRounded")],
            ]}
            onChange={(corners) => setAppearance({ corners })}
          />
        </Row>

        <Row label={t("settings.rail")}>
          <Choice<RailSide>
            label={t("settings.rail")}
            value={appearance.railSide}
            options={[
              ["left", t("settings.railLeft")],
              ["right", t("settings.railRight")],
            ]}
            onChange={(railSide) => setAppearance({ railSide })}
          />
        </Row>

        <Row label={t("settings.player")}>
          <Choice<PlayerPosition>
            label={t("settings.player")}
            value={appearance.player}
            options={[
              ["off", t("settings.playerOff")],
              ["top", t("settings.playerTop")],
              ["bottom", t("settings.playerBottom")],
              ["right", t("settings.playerRight")],
            ]}
            onChange={(player) => setAppearance({ player })}
          />
        </Row>

        <Row label={t("settings.effects")}>
          <div className="checkboxes">
            <Check
              label={t("settings.effectsAnimations")}
              checked={appearance.animations}
              onChange={(animations) => setAppearance({ animations })}
            />
            <Check
              label={t("settings.effectsGlow")}
              checked={appearance.glow}
              onChange={(glow) => setAppearance({ glow })}
            />
            <Check
              label={t("settings.effectsCursor")}
              checked={appearance.cursorBlink}
              onChange={(cursorBlink) => setAppearance({ cursorBlink })}
            />
          </div>
        </Row>

        <div className="settings-footer">
          <button type="button" className="button" onClick={onResetAppearance}>
            {t("settings.reset")}
          </button>
        </div>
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
  /** Дополнительный класс для варианта — например, чтобы показать шрифт им самим. */
  optionClass?: (option: T) => string;
  onChange: (value: T) => void;
}

/** Выбор одного варианта из нескольких: `● русский  ○ english`. */
function Choice<T extends string>({ label, value, options, optionClass, onChange }: ChoiceProps<T>) {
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

function Check({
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
  unit: string;
  onChange: (value: number) => void;
}

function Slider({ label, value, min, max, unit, onChange }: SliderProps) {
  return (
    <div className="slider">
      <input
        type="range"
        min={min}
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
