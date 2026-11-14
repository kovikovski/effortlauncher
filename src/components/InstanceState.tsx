import type { Loader } from "../api";
import { describeStatus, percentOf, useT, type Key } from "../i18n";
import { asciiBar, launchSteps, type RunState, type StepId } from "../runState";
import { useCrash } from "./CrashDialog";

const STEP_LABELS: Record<StepId, Key> = {
  java: "step.java",
  files: "step.files",
  loader: "step.loader",
  start: "step.start",
};

interface Props {
  state: RunState;
  /**
   * Ядро сборки. Передано — пока игра готовится, показываются шаги «живым прогрессом»
   * (карточка, витрина); нет — одна строка (таблица, список).
   */
  loader?: Loader;
  /** Чья это сборка — для «почему?» у упавшей, если лаунчер разобрал падение. */
  instanceId?: string;
}

/** О том, что с инстансом: «готов», шаги подготовки или полоска загрузки, «игра запущена»… */
export function InstanceState({ state, loader, instanceId }: Props) {
  const t = useT();
  const crash = useCrash();

  switch (state.kind) {
    case "idle":
      return <span className="state idle">{t("state.ready")}</span>;
    case "preparing": {
      if (loader) {
        // Ядро ставят своими процессорами только Forge и NeoForge — у них есть этот шаг.
        const withLoader = loader.kind === "forge" || loader.kind === "neoForge";
        return (
          <div className="steps" role="status">
            {launchSteps(state.status, withLoader).map((step) => (
              <div key={step.id} className={`step ${step.state}`}>
                <span className="step-mark" aria-hidden="true">
                  {step.state === "done" ? "[ok]" : step.state === "active" ? "[..]" : "[  ]"}
                </span>{" "}
                {t(STEP_LABELS[step.id])}
                {step.state === "active" && step.percent !== null && (
                  <>
                    {" "}
                    <span className="bar" aria-hidden="true">
                      {asciiBar(step.percent, 8)}
                    </span>{" "}
                    {step.percent}%
                  </>
                )}
              </div>
            ))}
          </div>
        );
      }
      if (!state.download) return <span className="state preparing">{t("state.preparing")}</span>;
      return (
        <span className="state preparing">
          <span className="bar" aria-hidden="true">
            {asciiBar(percentOf(state.download))}
          </span>{" "}
          {describeStatus(state.download, t)}
        </span>
      );
    }
    case "running":
      return <span className="state running">{t("state.running")}</span>;
    case "stopping":
      return <span className="state preparing">{t("state.stopping")}</span>;
    case "crashed":
      return (
        <span className="state crashed">
          {t("state.exitedCode", { code: state.code })}
          {instanceId && crash.has(instanceId) && (
            <>
              {" · "}
              <button
                type="button"
                className="state-why"
                onClick={(event) => {
                  // Внутри карточки или строки: клик не должен ещё и выбирать их.
                  event.stopPropagation();
                  crash.open(instanceId);
                }}
              >
                {t("state.why")}
              </button>
            </>
          )}
        </span>
      );
  }
}
