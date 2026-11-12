import { useT, type Key } from "../i18n";

interface Props {
  title: Key;
  /** Команда «как в терминале», которой эта страница будет: `effort mods`. */
  command: string;
  text: Key;
}

/** Страница раздела, который ещё делается: что здесь будет. */
export function SoonPage({ title, command, text }: Props) {
  const t = useT();

  return (
    <section className="page">
      <header className="page-header">
        <h1 className="prompt">{t(title)}</h1>
      </header>
      <div className="soon">
        <code className="soon-command">$ {command}</code>
        <p className="soon-status">{t("soon.status")}</p>
        <p className="soon-text">{t(text)}</p>
      </div>
    </section>
  );
}
