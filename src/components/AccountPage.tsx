import { useEffect, useState, type FormEvent } from "react";
import {
  accountState,
  asAppError,
  elyLogin,
  elyLogout,
  openElyRegistration,
  type AccountState,
  type AppError,
  type Profile,
} from "../api";
import { describeError, useT } from "../i18n";
import { UserIcon } from "./icons";
import { SoonBlock } from "./SoonPage";

/**
 * Страница «аккаунт» (клик по логотипу). Для игроков здесь будет вход через Microsoft —
 * пока это заглушка. В отладочной сборке сверху — вход через Ely.by для тестов без
 * лицензии; в релизе бэкенд говорит, что его нет, и этой части не видно.
 */
export function AccountPage({ icons }: { icons: boolean }) {
  const t = useT();
  const [state, setState] = useState<AccountState | null>(null);
  const [error, setError] = useState<AppError | null>(null);

  useEffect(() => {
    accountState()
      .then(setState)
      .catch((err) => setError(asAppError(err)));
  }, []);

  return (
    <section className="page account-page">
      <header className="page-header">
        <h1 className="prompt">{t("account.title")}</h1>
      </header>
      <div className="account-scroll">
        {error && <p className="form-error">{describeError(error, t)}</p>}
        {state?.elyAvailable && (
          <ElyCard profile={state.ely} onChange={(ely) => setState({ ...state, ely })} />
        )}
        <SoonBlock
          command="effort account"
          text="account.text"
          icon={icons ? UserIcon : undefined}
        />
      </div>
    </section>
  );
}

interface ElyProps {
  profile: Profile | null;
  onChange: (profile: Profile | null) => void;
}

/** Вход через Ely.by: форма или «вошёл как …». Код двухфакторки спрашивается, только если нужен. */
function ElyCard({ profile, onChange }: ElyProps) {
  const t = useT();
  const [login, setLogin] = useState("");
  const [password, setPassword] = useState("");
  const [code, setCode] = useState("");
  const [needCode, setNeedCode] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<AppError | null>(null);

  async function signIn(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const signedIn = await elyLogin(login, password, needCode ? code : null);
      // Пароль в памяти окна больше не нужен.
      setPassword("");
      setCode("");
      setNeedCode(false);
      onChange(signedIn);
    } catch (err) {
      const appError = asAppError(err);
      if (appError.kind === "elyTwoFactor") setNeedCode(true);
      setError(appError);
    } finally {
      setBusy(false);
    }
  }

  function register() {
    setError(null);
    openElyRegistration().catch((err) => setError(asAppError(err)));
  }

  async function signOut() {
    setBusy(true);
    setError(null);
    try {
      await elyLogout();
      onChange(null);
    } catch (err) {
      setError(asAppError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="settings-card account-card">
      <h2 className="settings-card-title">
        Ely.by <span className="account-badge">{t("account.devOnly")}</span>
      </h2>

      {profile ? (
        <div className="account-body">
          <div className="account-signed">
            <div className="account-mark" aria-hidden="true">
              {(Array.from(profile.name)[0] ?? "?").toUpperCase()}
            </div>
            <div className="account-who">
              <span className="account-name">{profile.name}</span>
              <code className="account-uuid">{profile.uuid}</code>
            </div>
            <button type="button" className="button" onClick={signOut} disabled={busy}>
              {t("account.signOut")}
            </button>
          </div>
          {error && <p className="form-error">{describeError(error, t)}</p>}
          <p className="account-note">{t("account.elyNote")}</p>
        </div>
      ) : (
        <form className="account-body account-form" onSubmit={signIn}>
          <label>
            <span>{t("account.login")}</span>
            <input
              value={login}
              autoComplete="username"
              spellCheck={false}
              onChange={(event) => setLogin(event.currentTarget.value)}
            />
          </label>
          <label>
            <span>{t("account.password")}</span>
            <input
              type="password"
              value={password}
              autoComplete="current-password"
              onChange={(event) => setPassword(event.currentTarget.value)}
            />
          </label>
          {needCode && (
            <label>
              <span>{t("account.code")}</span>
              <input
                value={code}
                inputMode="numeric"
                autoComplete="one-time-code"
                autoFocus
                onChange={(event) => setCode(event.currentTarget.value)}
              />
            </label>
          )}
          {error && <p className="form-error">{describeError(error, t)}</p>}
          <div className="account-actions">
            <button
              type="submit"
              className="play"
              disabled={busy || !login.trim() || !password || (needCode && !code.trim())}
            >
              {busy ? t("account.signingIn") : t("account.signIn")}
            </button>
            <button type="button" className="button" onClick={register}>
              {t("account.register")}
            </button>
          </div>
          <p className="account-note">{t("account.elyRegister")}</p>
        </form>
      )}
    </div>
  );
}
