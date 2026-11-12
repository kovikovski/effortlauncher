import { describeStatus, percentOf, useT } from "../i18n";
import { asciiBar, type RunState } from "../runState";

/** Одна строка о том, что с инстансом: «готов», полоска загрузки, «игра запущена»… */
export function InstanceState({ state }: { state: RunState }) {
  const t = useT();

  switch (state.kind) {
    case "idle":
      return <span className="state idle">{t("state.ready")}</span>;
    case "preparing":
      if (!state.download) return <span className="state preparing">{t("state.preparing")}</span>;
      return (
        <span className="state preparing">
          <span className="bar" aria-hidden="true">
            {asciiBar(percentOf(state.download))}
          </span>{" "}
          {describeStatus(state.download, t)}
        </span>
      );
    case "running":
      return <span className="state running">{t("state.running")}</span>;
    case "stopping":
      return <span className="state preparing">{t("state.stopping")}</span>;
    case "crashed":
      return <span className="state crashed">{t("state.exitedCode", { code: state.code })}</span>;
  }
}
