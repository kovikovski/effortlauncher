//! Вход через Ely.by — ТОЛЬКО в отладочной сборке, для тестов без лицензии Minecraft.
//! Игрокам — только Microsoft (правило 1 в CLAUDE.md); модуль подключается под
//! `debug_assertions`, в релизе его кода нет.
//!
//! Сервер входа Ely.by устроен как старый сервер Mojang (Yggdrasil): логин и пароль →
//! токен доступа и профиль (ник, UUID). Перед каждым запуском игры токен проверяется
//! и при надобности обновляется. Чтобы и сама игра проверяла игроков у Ely.by (скины,
//! «Открыть для сети» с друзьями), к ней подключается authlib-injector — `launch::injector`.
//!
//! Токены лежат в системном хранилище паролей (keyring), не в файлах (правило 5).

use std::time::{SystemTime, UNIX_EPOCH};

use reqwest::header::CONTENT_TYPE;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Account, Profile};
use crate::error::{AppError, Result};
use crate::net::{self, sha1_hex};

const AUTH_SERVER: &str = "https://authserver.ely.by/auth";
/// Адрес Ely.by для authlib-injector: по нему игра узнаёт, где проверять игроков и брать скины.
pub const INJECTOR_API: &str = "https://authserver.ely.by/api/authlib-injector";
/// Регистрация — только на сайте Ely.by (почта, защита от ботов); API для неё нет.
pub const REGISTER_URL: &str = "https://account.ely.by/register";
/// Под каким именем сессия лежит в хранилище паролей системы.
const KEYRING_SERVICE: &str = "effortlauncher-v2";
const KEYRING_USER: &str = "ely.by";

/// Что храним после входа: токены и профиль.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    access_token: String,
    client_token: String,
    profile: Profile,
}

/// Ответ сервера на вход и на обновление токена.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AuthReply {
    access_token: String,
    client_token: String,
    selected_profile: Option<RemoteProfile>,
}

#[derive(Deserialize)]
struct RemoteProfile {
    id: String,
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ErrorReply {
    #[serde(default)]
    error_message: String,
}

/// Входит по логину (ник или почта) и паролю. `code` — код двухфакторной защиты, если
/// она включена на аккаунте: без него сервер ответит `ElyTwoFactor`.
pub async fn login(login: &str, password: &str, code: Option<&str>) -> Result<Profile> {
    let login = login.trim();
    if login.is_empty() || password.is_empty() {
        return Err(AppError::ElyCredentials);
    }
    let (status, body) = post(
        "authenticate",
        &json!({
            "username": login,
            "password": password_with_code(password, code),
            "clientToken": new_client_token(),
            "requestUser": true,
        }),
    )
    .await?;
    let session = session_from(status, &body, None)?;
    store(&session).await?;
    Ok(session.profile)
}

/// Кто вошёл — без обращения к серверу.
pub async fn profile() -> Result<Option<Profile>> {
    Ok(load().await?.map(|session| session.profile))
}

/// Аккаунт для запуска игры, если вошли через Ely.by. Токен проверяется у сервера и при
/// надобности обновляется. Сервер недоступен — запускаем со старым токеном: одиночной игре
/// он не нужен, а с сетью игра сама разберётся.
pub async fn account() -> Result<Option<Account>> {
    let Some(mut session) = load().await? else {
        return Ok(None);
    };
    match post("validate", &json!({ "accessToken": session.access_token })).await {
        Ok((200 | 204, _)) => {}
        Ok((401 | 403, _)) => session = refresh(&session).await?,
        Ok((status, _)) => {
            eprintln!("Ely.by: проверка токена ответила {status}, запускаю как есть")
        }
        Err(err) => eprintln!("Ely.by недоступен, запускаю со старым токеном: {err}"),
    }
    Ok(Some(to_account(&session)))
}

/// Выходит: просит сервер забыть токен (не вышло — не страшно) и стирает сессию у себя.
pub async fn logout() -> Result<()> {
    if let Some(session) = load().await? {
        let forgotten = post(
            "invalidate",
            &json!({
                "accessToken": session.access_token,
                "clientToken": session.client_token,
            }),
        )
        .await;
        if let Err(err) = forgotten {
            eprintln!("Ely.by: не удалось отозвать токен: {err}");
        }
    }
    forget().await
}

/// Токен устарел — получаем новый по старому. Не вышло — вход потерян: стираем сессию,
/// и интерфейс попросит войти заново.
async fn refresh(session: &Session) -> Result<Session> {
    let (status, body) = post(
        "refresh",
        &json!({
            "accessToken": session.access_token,
            "clientToken": session.client_token,
            "requestUser": true,
        }),
    )
    .await?;
    match session_from(status, &body, Some(&session.profile)) {
        Ok(fresh) => {
            store(&fresh).await?;
            Ok(fresh)
        }
        Err(AppError::ElyCredentials | AppError::ElyTwoFactor) => {
            forget().await?;
            Err(AppError::ElySession)
        }
        Err(err) => Err(err),
    }
}

/// POST на сервер входа; возвращает код ответа и тело.
async fn post(method: &str, body: &serde_json::Value) -> Result<(u16, Vec<u8>)> {
    let response = net::http_client()?
        .post(format!("{AUTH_SERVER}/{method}"))
        .header(CONTENT_TYPE, "application/json")
        .body(serde_json::to_vec(body)?)
        .send()
        .await?;
    let status = response.status().as_u16();
    Ok((status, response.bytes().await?.to_vec()))
}

/// Разбирает ответ на вход или обновление. 401/403 — понятная ошибка входа. У ответа на
/// обновление профиля может не быть — тогда остаётся `known`.
fn session_from(status: u16, body: &[u8], known: Option<&Profile>) -> Result<Session> {
    match status {
        200 => {
            let reply: AuthReply = serde_json::from_slice(body)?;
            let profile = match reply.selected_profile {
                Some(remote) => Profile {
                    name: remote.name,
                    uuid: remote.id.replace('-', "").to_ascii_lowercase(),
                },
                None => known.cloned().ok_or_else(|| {
                    AppError::Invalid("у аккаунта Ely.by нет персонажа".to_string())
                })?,
            };
            Ok(Session {
                access_token: reply.access_token,
                client_token: reply.client_token,
                profile,
            })
        }
        401 | 403 => {
            let message = serde_json::from_slice::<ErrorReply>(body)
                .map(|reply| reply.error_message.to_lowercase())
                .unwrap_or_default();
            Err(if message.contains("two factor") {
                AppError::ElyTwoFactor
            } else {
                AppError::ElyCredentials
            })
        }
        other => Err(AppError::Network(format!(
            "Ely.by ответил {other}: {}",
            String::from_utf8_lossy(&body[..body.len().min(200)])
        ))),
    }
}

/// С двухфакторной защитой Ely.by ждёт код в том же поле, через двоеточие: `пароль:123456`.
fn password_with_code(password: &str, code: Option<&str>) -> String {
    match code.map(str::trim).filter(|code| !code.is_empty()) {
        Some(code) => format!("{password}:{code}"),
        None => password.to_string(),
    }
}

/// Метка этого входа для сервера: по ней он связывает токены с клиентом. Секретом не
/// является, поэтому хватает времени и номера процесса.
fn new_client_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    sha1_hex(format!("effortlauncher:{nanos}:{}", std::process::id()).as_bytes())[..32].to_string()
}

fn to_account(session: &Session) -> Account {
    Account {
        player_name: session.profile.name.clone(),
        uuid: session.profile.uuid.clone(),
        access_token: session.access_token.clone(),
        // «mojang» — вход через сервер в духе Yggdrasil; так игра и authlib-injector его и понимают.
        user_type: "mojang".to_string(),
        demo: false,
        auth_server: Some(INJECTOR_API.to_string()),
    }
}

/// Хранилище паролей отвечает не мгновенно (D-Bus, может спросить пароль от связки ключей) —
/// зовём его в отдельном потоке.
async fn keyring<T: Send + 'static>(
    work: impl FnOnce(&keyring::Entry) -> keyring::Result<T> + Send + 'static,
) -> Result<T> {
    tokio::task::spawn_blocking(move || {
        let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)?;
        work(&entry)
    })
    .await
    .map_err(|err| AppError::Keyring(err.to_string()))?
    .map_err(keyring_error)
}

/// Самый частый случай — на Linux без GNOME (Hyprland и т.п.): gnome-keyring запущен, но
/// связки ключей «по умолчанию» нет, а сама библиотека её не создаёт и отвечает
/// «result not returned». Второй — связка заперта (после перезагрузки, если вход в систему её
/// не отпирает), а окно с паролем закрыли: «prompt dismissed». Неверный пароль окно не закрывает,
/// а спрашивает снова — так что и забытый пароль приходит сюда же.
/// Такое объясняем отдельно, остальное — как есть.
fn keyring_error(err: keyring::Error) -> AppError {
    let text = err.to_string();
    if text.contains("result not returned") {
        AppError::KeyringMissing
    } else if text.contains("prompt dismissed") {
        AppError::KeyringLocked
    } else {
        AppError::Keyring(text)
    }
}

async fn load() -> Result<Option<Session>> {
    let text = keyring(|entry| match entry.get_password() {
        Ok(text) => Ok(Some(text)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(err),
    })
    .await?;
    // Испорченная запись — всё равно что входа нет: войти заново лучше, чем застрять.
    Ok(text.and_then(|text| serde_json::from_str(&text).ok()))
}

async fn store(session: &Session) -> Result<()> {
    let text = serde_json::to_string(session)?;
    keyring(move |entry| entry.set_password(&text)).await
}

async fn forget() -> Result<()> {
    keyring(|entry| match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err),
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUCCESS: &str = r#"{
        "accessToken": "token-1",
        "clientToken": "client-1",
        "availableProfiles": [{"id": "ffc8fdc95824509e8a57c99b940fb996", "name": "ErickSkrauch"}],
        "selectedProfile": {"id": "ffc8fdc95824509e8a57c99b940fb996", "name": "ErickSkrauch"},
        "user": {"id": "ffc8fdc95824509e8a57c99b940fb996", "username": "ErickSkrauch", "properties": []}
    }"#;

    #[test]
    fn successful_login_gives_tokens_and_profile() {
        let session = session_from(200, SUCCESS.as_bytes(), None).unwrap();
        assert_eq!(session.access_token, "token-1");
        assert_eq!(session.client_token, "client-1");
        assert_eq!(session.profile.name, "ErickSkrauch");
        assert_eq!(session.profile.uuid, "ffc8fdc95824509e8a57c99b940fb996");
    }

    #[test]
    fn refresh_without_profile_keeps_the_known_one() {
        let known = Profile {
            name: "Steve".to_string(),
            uuid: "0".repeat(32),
        };
        let reply = br#"{"accessToken": "token-2", "clientToken": "client-1"}"#;
        let session = session_from(200, reply, Some(&known)).unwrap();
        assert_eq!(session.profile, known);
        assert!(session_from(200, reply, None).is_err());
    }

    #[test]
    fn login_errors_become_clear_codes() {
        // Так Ely.by отвечает на неверный пароль (проверено на живом сервере).
        let wrong = br#"{"error":"ForbiddenOperationException","errorMessage":"Invalid credentials. Invalid username or password."}"#;
        assert!(matches!(
            session_from(401, wrong, None),
            Err(AppError::ElyCredentials)
        ));
        let two_factor = br#"{"error":"ForbiddenOperationException","errorMessage":"Account protected with two factor auth."}"#;
        assert!(matches!(
            session_from(401, two_factor, None),
            Err(AppError::ElyTwoFactor)
        ));
        assert!(matches!(
            session_from(503, b"busy", None),
            Err(AppError::Network(_))
        ));
    }

    #[test]
    fn two_factor_code_goes_after_a_colon() {
        assert_eq!(
            password_with_code("secret", Some(" 123456 ")),
            "secret:123456"
        );
        assert_eq!(password_with_code("secret", Some("")), "secret");
        assert_eq!(password_with_code("secret", None), "secret");
    }

    #[test]
    fn ely_account_launches_with_authlib_injector() {
        let session = session_from(200, SUCCESS.as_bytes(), None).unwrap();
        let account = to_account(&session);
        assert_eq!(account.player_name, "ErickSkrauch");
        assert_eq!(account.access_token, "token-1");
        assert_eq!(account.user_type, "mojang");
        assert_eq!(account.auth_server.as_deref(), Some(INJECTOR_API));
        assert!(!account.demo);
    }

    #[test]
    fn client_tokens_differ() {
        let first = new_client_token();
        std::thread::sleep(std::time::Duration::from_millis(2));
        assert_ne!(first, new_client_token());
        assert_eq!(first.len(), 32);
    }

    #[tokio::test]
    #[ignore = "нужен интернет: настоящий сервер Ely.by"]
    async fn wrong_password_is_reported_as_such() {
        let result = login(
            "effortlauncher-probe-nonexistent",
            "wrong-password-123",
            None,
        )
        .await;
        assert!(
            matches!(result, Err(AppError::ElyCredentials)),
            "{result:?}"
        );
    }

    #[test]
    fn keyring_errors_get_their_own_explanations() {
        // Тексты — как на Hyprland: связки нет / связка заперта, а окно с паролем закрыли.
        let missing = keyring::Error::PlatformFailure("SS error: result not returned".into());
        assert!(matches!(keyring_error(missing), AppError::KeyringMissing));
        let locked = keyring::Error::NoStorageAccess("SS error: prompt dismissed".into());
        assert!(matches!(keyring_error(locked), AppError::KeyringLocked));
        let other = keyring::Error::PlatformFailure("D-Bus is down".into());
        assert!(matches!(keyring_error(other), AppError::Keyring(_)));
    }

    #[test]
    #[ignore = "нужно хранилище паролей системы (Secret Service / Credential Manager)"]
    fn keyring_keeps_a_secret() {
        let entry = keyring::Entry::new(KEYRING_SERVICE, "effortlauncher-test").unwrap();
        entry.set_password("проверка").unwrap();
        assert_eq!(entry.get_password().unwrap(), "проверка");
        entry.delete_credential().unwrap();
        assert!(matches!(entry.get_password(), Err(keyring::Error::NoEntry)));
    }
}
