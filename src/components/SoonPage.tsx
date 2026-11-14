import { useT, type Key } from "../i18n";
import type { IconComponent } from "./icons";

interface Props {
  title: Key;
  /** Команда «как в терминале», которой эта страница будет: `effort mods`. */
  command: string;
  text: Key;
  /** Значок раздела крупно над текстом; нет — без значка (значки выключены в настройках). */
  icon?: IconComponent;
}

/** Страница раздела, который ещё делается: что здесь будет. */
export function SoonPage({ title, ...block }: Props) {
  const t = useT();

  return (
    <section className="page">
      <header className="page-header">
        <h1 className="prompt">{t(title)}</h1>
      </header>
      <SoonBlock {...block} />
    </section>
  );
}

/** «$ effort … / [ в разработке ] / что здесь будет» — и на отдельной странице, и внутри другой. */
export function SoonBlock({ command, text, icon: Icon }: Omit<Props, "title">) {
  const t = useT();

  return (
    <div className="soon">
      {Icon && (
        <span className="soon-icon" aria-hidden="true">
          <Icon size={26} />
        </span>
      )}
      <code className="soon-command">$ {command}</code>
      <p className="soon-status">{t("soon.status")}</p>
      <p className="soon-text">{t(text)}</p>
    </div>
  );
}
