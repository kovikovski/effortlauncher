import type { ReactNode } from "react";
import type {
  AppError,
  Appearance,
  Corners,
  Font,
  LanguageSetting,
  Layout,
  PlayerPlace,
  RailSide,
  Settings,
} from "../api";
import { ACCENT_PRESETS, SCALES } from "../appearance";
import { useT, type Key } from "../i18n";
import { VersionsList } from "./VersionsList";

/** Вкладки настроек — по смыслу: так в каждой немного пунктов и сразу понятно, где что. */
export const SETTINGS_TABS = ["general", "look", "interface", "player", "storage"] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

const TAB_LABELS: Record<SettingsTab, Key> = {
  general: "settings.tabGeneral",
  look: "settings.tabLook",
  interface: "settings.tabInterface",
  player: "settings.tabPlayer",
  storage: "settings.tabStorage",
};

interface Props {
  settings: Settings;
  /**
   * Меняет настройки и сохраняет: отдельной кнопки «Сохранить» нет. Получает функцию от
   * самых свежих настроек, а не готовый объект — так быстрые изменения не затирают друг друга.
   */
  onChange: (update: (current: Settings) => Settings) => void;
  /** Открытая вкладка живёт снаружи: ушёл на другую страницу и вернулся — она та же. */
  tab: SettingsTab;
  onTab: (tab: SettingsTab) => void;
  /** Картинка фона, если выбрана, — для превью. */
  backgroundUrl: string | null;
  onPickBackground: (file: File) => void;
  onClearBackground: () => void;
  onResetAppearance: () => void;
  /** Для «хранилища»: меняется вместе с инстансами — от них зависит, какие версии заняты. */
  instancesKey: string;
  onError: (error: AppError) => void;
}

export function SettingsPage({
  settings,
  onChange,
  tab,
  onTab,
  backgroundUrl,
  onPickBackground,
  onClearBackground,
  onResetAppearance,
  instancesKey,
  onError,
}: Props) {
  const t = useT();
  const { appearance } = settings;
  const setAppearance = (patch: Partial<Appearance>) =>
    onChange((current) => ({ ...current, appearance: { ...current.appearance, ...patch } }));

  return (
    <section className="page settings-page">
      <header className="page-header">
        <h1 className="prompt">{t("settings.title")}</h1>
        <button type="button" className="button" onClick={onResetAppearance}>
          {t("settings.reset")}
        </button>
      </header>

      <div className="settings-tabs" role="tablist" aria-label={t("settings.title")}>
        {SETTINGS_TABS.map((item) => (
          <button
            key={item}
            type="button"
            role="tab"
            aria-selected={item === tab}
            className={item === tab ? "settings-tab active" : "settings-tab"}
            onClick={() => onTab(item)}
          >
            {t(TAB_LABELS[item])}
          </button>
        ))}
      </div>

      {/* key — чтобы при смене вкладки содержимое появлялось заново, с анимацией. */}
      <div className="settings" role="tabpanel" key={tab}>
        {tab === "general" && (
          <Card>
            <Row label={t("settings.language")} hint={t("settings.languageHint")}>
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

            <Row label={t("settings.layout")} hint={t("settings.layoutHint")}>
              <Choice<Layout>
                label={t("settings.layout")}
                value={settings.layout}
                options={[
                  ["cards", t("settings.layoutCards")],
                  ["list", t("settings.layoutList")],
                  ["compact", t("settings.layoutCompact")],
                  ["focus", t("settings.layoutFocus")],
                ]}
                onChange={(layout) => onChange((current) => ({ ...current, layout }))}
              />
            </Row>

            <Row label={t("settings.startup")} hint={t("settings.startupHint")}>
              <Check
                label={t("settings.startupAnimation")}
                checked={settings.startupAnimation}
                onChange={(startupAnimation) =>
                  onChange((current) => ({ ...current, startupAnimation }))
                }
              />
            </Row>
          </Card>
        )}

        {tab === "look" && (
          <Card>
            <Row label={t("settings.accent")} hint={t("settings.accentHint")}>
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

            <Row label={t("settings.background")} hint={t("settings.backgroundHint")}>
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
                <Row label={t("settings.backgroundDim")} hint={t("settings.backgroundDimHint")}>
                  <Slider
                    label={t("settings.backgroundDim")}
                    value={appearance.backgroundDim}
                    min={0}
                    max={90}
                    unit="%"
                    onChange={(backgroundDim) => setAppearance({ backgroundDim })}
                  />
                </Row>
                <Row label={t("settings.backgroundBlur")} hint={t("settings.backgroundBlurHint")}>
                  <Slider
                    label={t("settings.backgroundBlur")}
                    value={appearance.backgroundBlur}
                    min={0}
                    max={20}
                    unit="px"
                    onChange={(backgroundBlur) => setAppearance({ backgroundBlur })}
                  />
                </Row>
                <Row label={t("settings.panelOpacity")} hint={t("settings.panelOpacityHint")}>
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
          </Card>
        )}

        {tab === "interface" && (
          <Card>
            <Row label={t("settings.font")} hint={t("settings.fontHint")}>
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

            <Row label={t("settings.scale")} hint={t("settings.scaleHint")}>
              <Choice<string>
                label={t("settings.scale")}
                value={String(appearance.scale)}
                options={SCALES.map((scale) => [String(scale), `${scale}%`])}
                onChange={(scale) => setAppearance({ scale: Number(scale) })}
              />
            </Row>

            <Row label={t("settings.corners")} hint={t("settings.cornersHint")}>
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

            <Row label={t("settings.rail")} hint={t("settings.railHint")}>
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

            <Row label={t("settings.effects")} hint={t("settings.effectsHint")}>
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
          </Card>
        )}

        {tab === "player" && (
          <Card>
            <Row label={t("settings.player")} hint={t("settings.playerHint")}>
              <Check
                label={t("settings.playerShow")}
                checked={appearance.showPlayer}
                onChange={(showPlayer) => setAppearance({ showPlayer })}
              />
            </Row>
            {appearance.showPlayer && (
              <Row label={t("settings.playerPlace")} hint={t("settings.playerPlaceHint")}>
                <Choice<PlayerPlace>
                  label={t("settings.playerPlace")}
                  value={appearance.playerPlace}
                  options={[
                    ["top", t("settings.playerTop")],
                    ["bottom", t("settings.playerBottom")],
                  ]}
                  onChange={(playerPlace) => setAppearance({ playerPlace })}
                />
              </Row>
            )}
            {appearance.showPlayer && (
              <Row label={t("settings.visualizer")} hint={t("settings.visualizerHint")}>
                <Check
                  label={t("settings.visualizerShow")}
                  checked={appearance.visualizer}
                  onChange={(visualizer) => setAppearance({ visualizer })}
                />
              </Row>
            )}
          </Card>
        )}

        {tab === "storage" && (
          <Card title={t("versions.title")}>
            <VersionsList instancesKey={instancesKey} onError={onError} />
          </Card>
        )}
      </div>
    </section>
  );
}

/** Рамка вокруг пунктов одной вкладки; строки внутри разделены линиями. */
function Card({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <div className="settings-card">
      {title && <h2 className="settings-card-title">{title}</h2>}
      {children}
    </div>
  );
}

/** Пункт настроек: слева что это и короткая подсказка, справа — чем менять. */
function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div className="setting">
      <div className="setting-text">
        <span className="setting-label">{label}</span>
        {hint && <span className="setting-hint">{hint}</span>}
      </div>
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
