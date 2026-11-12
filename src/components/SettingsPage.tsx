import type { ReactNode } from "react";
import type { LanguageSetting, Layout, Settings } from "../api";
import { useT } from "../i18n";

interface Props {
  settings: Settings;
  /** Сохраняет сразу: отдельной кнопки «Сохранить» нет. */
  onChange: (settings: Settings) => void;
}

export function SettingsPage({ settings, onChange }: Props) {
  const t = useT();

  return (
    <section className="page settings-page">
      <header className="page-header">
        <h1 className="prompt">{t("settings.title")}</h1>
      </header>

      <div className="settings">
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
