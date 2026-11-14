import { useEffect, useState, type ReactNode } from "react";
import {
  asAppError,
  checkJava,
  systemMemory,
  type AnimationSpeed,
  type AppError,
  type Appearance,
  type Corners,
  type Font,
  type JavaSettings,
  type LanguageSetting,
  type Layout,
  type PageAnimation,
  type PlayerPlace,
  type RailSide,
  type RailStyle,
  type Settings,
  type UiStyle,
} from "../api";
import { ACCENT_PRESETS, LOOK_PRESETS, SCALES, lookPreset, type LookPreset } from "../appearance";
import { describeError, useT, type Key } from "../i18n";
import {
  CupIcon,
  DriveIcon,
  LayoutIcon,
  NoteIcon,
  PaletteIcon,
  ResetIcon,
  SlidersIcon,
  SparkIcon,
  type IconComponent,
} from "./icons";
import { ConfirmDialog } from "./CreateDialog";
import { VersionsList } from "./VersionsList";

/** Вкладки настроек — по смыслу: так в каждой немного пунктов и сразу понятно, где что. */
export const SETTINGS_TABS = [
  "general",
  "look",
  "interface",
  "motion",
  "java",
  "player",
  "storage",
] as const;
export type SettingsTab = (typeof SETTINGS_TABS)[number];

const TABS: Record<SettingsTab, [Key, IconComponent]> = {
  general: ["settings.tabGeneral", SlidersIcon],
  look: ["settings.tabLook", PaletteIcon],
  interface: ["settings.tabInterface", LayoutIcon],
  motion: ["settings.tabMotion", SparkIcon],
  java: ["settings.tabJava", CupIcon],
  player: ["settings.tabPlayer", NoteIcon],
  storage: ["settings.tabStorage", DriveIcon],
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
  /**
   * Крупная смена (язык, вид, стиль, шрифт, панель…) после «точно?»: лаунчер
   * «перезапускается» с ускоренной заставкой, под которой `apply` меняет интерфейс.
   */
  onRelaunch: (apply: () => void) => void;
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
  onRelaunch,
  instancesKey,
  onError,
}: Props) {
  const t = useT();
  const { appearance } = settings;
  /** Крупная смена, ждущая ответа в окне «точно?». */
  const [pending, setPending] = useState<(() => void) | null>(null);
  /** Сначала спросить, потом «перезапустить» лаунчер с этой сменой. */
  const ask = (apply: () => void) => setPending(() => apply);
  const setAppearance = (patch: Partial<Appearance>) =>
    onChange((current) => ({ ...current, appearance: { ...current.appearance, ...patch } }));

  return (
    <section className="page settings-page">
      <header className="page-header">
        <h1 className="prompt">{t("settings.title")}</h1>
        <button type="button" className="button" onClick={() => ask(onResetAppearance)}>
          {appearance.icons && <ResetIcon size={15} />}
          {t("settings.reset")}
        </button>
      </header>

      <div className="settings-tabs" role="tablist" aria-label={t("settings.title")}>
        {SETTINGS_TABS.map((item) => {
          const [label, Icon] = TABS[item];
          return (
            <button
              key={item}
              type="button"
              role="tab"
              aria-selected={item === tab}
              className={item === tab ? "settings-tab active" : "settings-tab"}
              onClick={() => onTab(item)}
            >
              {appearance.icons && <Icon size={15} />}
              {t(label)}
            </button>
          );
        })}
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
                onChange={(language) => ask(() => onChange((current) => ({ ...current, language })))}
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

            <Row label={t("settings.gameFolder")} hint={t("settings.gameFolderHint")}>
              <Check
                label={t("settings.gameFolderTidy")}
                checked={settings.tidyGameFolder}
                onChange={(tidyGameFolder) =>
                  onChange((current) => ({ ...current, tidyGameFolder }))
                }
              />
            </Row>
          </Card>
        )}

        {tab === "look" && (
          <Card>
            <Row label={t("settings.look")} hint={t("settings.lookHint")}>
              <Choice<LookPreset>
                label={t("settings.look")}
                value={lookPreset(appearance)}
                options={[
                  ["new", t("settings.lookNew")],
                  ["classic", t("settings.lookClassic")],
                ]}
                onChange={(preset) => ask(() => setAppearance(LOOK_PRESETS[preset]))}
              />
            </Row>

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

            <Row label={t("settings.corners")} hint={t("settings.cornersHint")}>
              <Choice<Corners>
                label={t("settings.corners")}
                value={appearance.corners}
                options={[
                  ["sharp", t("settings.cornersSharp")],
                  ["rounded", t("settings.cornersRounded")],
                ]}
                onChange={(corners) => ask(() => setAppearance({ corners }))}
              />
            </Row>

            <Row label={t("settings.uiStyle")} hint={t("settings.uiStyleHint")}>
              <Choice<UiStyle>
                label={t("settings.uiStyle")}
                value={appearance.uiStyle}
                options={[
                  ["modern", t("settings.uiStyleModern")],
                  ["classic", t("settings.uiStyleClassic")],
                ]}
                onChange={(uiStyle) => ask(() => setAppearance({ uiStyle }))}
              />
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
                  ["plex", "IBM Plex Mono"],
                  ["fira", "Fira Code"],
                  ["sourcecode", "Source Code Pro"],
                  ["system", t("settings.fontSystem")],
                ]}
                optionClass={(font) => `font-sample font-${font}`}
                onChange={(font) => ask(() => setAppearance({ font }))}
              />
            </Row>

            <Row label={t("settings.scale")} hint={t("settings.scaleHint")}>
              <Choice<string>
                label={t("settings.scale")}
                value={String(appearance.scale)}
                options={SCALES.map((scale) => [String(scale), `${scale}%`])}
                onChange={(scale) => ask(() => setAppearance({ scale: Number(scale) }))}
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
                onChange={(railSide) => ask(() => setAppearance({ railSide }))}
              />
            </Row>

            <Row label={t("settings.railStyle")} hint={t("settings.railStyleHint")}>
              <Choice<RailStyle>
                label={t("settings.railStyle")}
                value={appearance.railStyle}
                options={[
                  [
                    "auto",
                    <span className="choice-stack">
                      {t("settings.railStyleAuto")}
                      <small className="beta">{t("settings.beta")}</small>
                    </span>,
                  ],
                  ["full", t("settings.railStyleFull")],
                  ["icons", t("settings.railStyleIcons")],
                  ["text", t("settings.railStyleText")],
                ]}
                onChange={(railStyle) => ask(() => setAppearance({ railStyle }))}
              />
            </Row>

            <Row label={t("settings.icons")} hint={t("settings.iconsHint")}>
              <Check
                label={t("settings.iconsShow")}
                checked={appearance.icons}
                onChange={(icons) => setAppearance({ icons })}
              />
            </Row>
          </Card>
        )}

        {tab === "motion" && (
          <Card>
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

            {appearance.animations && (
              <Row label={t("settings.pageAnimation")} hint={t("settings.pageAnimationHint")}>
                <Choice<PageAnimation>
                  label={t("settings.pageAnimation")}
                  value={appearance.pageAnimation}
                  options={[
                    ["rise", t("settings.pageAnimationRise")],
                    ["fade", t("settings.pageAnimationFade")],
                    ["slide", t("settings.pageAnimationSlide")],
                    ["swipe", t("settings.pageAnimationSwipe")],
                  ]}
                  onChange={(pageAnimation) => setAppearance({ pageAnimation })}
                />
              </Row>
            )}

            {appearance.animations && (
              <Row label={t("settings.speed")} hint={t("settings.speedHint")}>
                <Choice<AnimationSpeed>
                  label={t("settings.speed")}
                  value={appearance.animationSpeed}
                  options={[
                    ["slow", t("settings.speedSlow")],
                    ["normal", t("settings.speedNormal")],
                    ["fast", t("settings.speedFast")],
                  ]}
                  onChange={(animationSpeed) => setAppearance({ animationSpeed })}
                />
              </Row>
            )}
          </Card>
        )}

        {tab === "java" && (
          <JavaTab
            java={settings.java}
            onChange={(patch) =>
              onChange((current) => ({ ...current, java: { ...current.java, ...patch } }))
            }
          />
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
              <Row label={t("settings.playerWhen")} hint={t("settings.playerWhenHint")}>
                <Choice<"playing" | "always">
                  label={t("settings.playerWhen")}
                  value={appearance.playerAutoHide ? "playing" : "always"}
                  options={[
                    ["playing", t("settings.playerWhenPlaying")],
                    ["always", t("settings.playerWhenAlways")],
                  ]}
                  onChange={(when) => setAppearance({ playerAutoHide: when === "playing" })}
                />
              </Row>
            )}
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

      {pending && (
        <ConfirmDialog
          title={t("settings.confirmTitle")}
          text={t("settings.confirmText")}
          confirmLabel={t("settings.confirmApply")}
          onConfirm={() => onRelaunch(pending)}
          onClose={() => setPending(null)}
        />
      )}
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
  /** `null` — не выбрано ничего (например, вид собран вручную, а не одной из заготовок). */
  value: T | null;
  /** Подпись варианта — обычно текст, но можно и с пометкой («бета»). */
  options: [T, ReactNode][];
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
  step?: number;
  unit?: string;
  /** Как показать значение рядом (по умолчанию — число и `unit`). */
  format?: (value: number) => string;
  onChange: (value: number) => void;
}

function Slider({ label, value, min, max, step, unit = "", format, onChange }: SliderProps) {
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

/** Результат кнопки «проверить» у своей Java. */
type JavaCheck = { ok: boolean; text: string } | "checking" | null;

/**
 * Вкладка «java»: сколько памяти дать игре, какую Java взять и дополнительные аргументы.
 * Общие для всех сборок (свои на сборку — потом).
 */
function JavaTab({
  java,
  onChange,
}: {
  java: JavaSettings;
  onChange: (patch: Partial<JavaSettings>) => void;
}) {
  const t = useT();
  const [totalMb, setTotalMb] = useState<number | null>(null);
  const [check, setCheck] = useState<JavaCheck>(null);

  useEffect(() => {
    systemMemory()
      .then(setTotalMb)
      .catch(() => setTotalMb(null));
  }, []);

  // Ползунок — до трёх четвертей памяти компьютера (остальное — системе), но не больше 32 ГБ.
  // Не знаем, сколько памяти, — до 16 ГБ. Уже выбранное больше — ползунок дотягивается до него.
  const limit = totalMb ? Math.min(32_768, Math.floor((totalMb * 0.75) / 512) * 512) : 16_384;
  const max = Math.max(limit, java.memoryMb, 2048);
  const gigabytes = (mb: number) =>
    t("settings.gb", { value: mb % 1024 === 0 ? mb / 1024 : (mb / 1024).toFixed(1) });
  const custom = java.path !== null;
  const path = java.path?.trim() ?? "";

  async function runCheck() {
    if (!path) return;
    setCheck("checking");
    try {
      setCheck({ ok: true, text: await checkJava(path) });
    } catch (err) {
      setCheck({ ok: false, text: describeError(asAppError(err), t) });
    }
  }

  return (
    <Card>
      <Row
        label={t("settings.memory")}
        hint={
          totalMb
            ? `${t("settings.memoryHint")} · ${t("settings.memoryTotal", { total: gigabytes(totalMb) })}`
            : t("settings.memoryHint")
        }
      >
        <Slider
          label={t("settings.memory")}
          value={java.memoryMb}
          min={1024}
          max={max}
          step={512}
          format={gigabytes}
          onChange={(memoryMb) => onChange({ memoryMb })}
        />
      </Row>

      <Row label={t("settings.java")} hint={t("settings.javaHint")}>
        <div className="java-choice">
          <Choice<"auto" | "custom">
            label={t("settings.java")}
            value={custom ? "custom" : "auto"}
            options={[
              ["auto", t("settings.javaAuto")],
              ["custom", t("settings.javaCustom")],
            ]}
            onChange={(choice) => {
              setCheck(null);
              onChange({ path: choice === "custom" ? (java.path ?? "") : null });
            }}
          />
          {custom && (
            <div className="java-path">
              <input
                value={java.path ?? ""}
                placeholder={t("settings.javaPath")}
                spellCheck={false}
                aria-label={t("settings.javaPath")}
                onChange={(event) => {
                  setCheck(null);
                  onChange({ path: event.currentTarget.value });
                }}
              />
              <button
                type="button"
                className="button"
                onClick={runCheck}
                disabled={!path || check === "checking"}
              >
                {check === "checking" ? t("settings.javaChecking") : t("settings.javaCheck")}
              </button>
            </div>
          )}
          {custom && check && check !== "checking" && (
            <p className={check.ok ? "java-found" : "form-error"}>{check.text}</p>
          )}
        </div>
      </Row>

      <Row label={t("settings.jvmArgs")} hint={t("settings.jvmArgsHint")}>
        <input
          value={java.jvmArgs}
          placeholder="-XX:+UseZGC"
          spellCheck={false}
          aria-label={t("settings.jvmArgs")}
          onChange={(event) => onChange({ jvmArgs: event.currentTarget.value })}
        />
      </Row>
    </Card>
  );
}
