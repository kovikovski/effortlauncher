//! Аккаунт, от имени которого запускается игра.
//!
//! Единственный способ войти для пользователя — Microsoft (см. жёсткие правила в CLAUDE.md).
//! Сам вход — этап 3: Microsoft OAuth (PKCE или device code, только свой Azure Client ID)
//! → Xbox Live → XSTS → токен Minecraft → `/entitlements/mcstore` → профиль.
//! Игры нет — официальный демо-режим. Токены лежат в системном keyring.
//!
//! Пока входа нет, в релизной сборке запустить игру нельзя вообще. В отладочной есть
//! запасной путь для разработки — модуль `dev` ниже; в релиз он не компилируется.

use crate::error::{AppError, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub player_name: String,
    /// UUID без дефисов, 32 шестнадцатеричных символа.
    pub uuid: String,
    pub access_token: String,
    /// `msa` для аккаунта Microsoft, `legacy` для запуска без входа.
    pub user_type: String,
    /// Запускать официальный демо-режим (`--demo`) вместо полной игры.
    pub demo: bool,
}

pub fn current_account() -> Result<Account> {
    #[cfg(debug_assertions)]
    if let Some(account) = dev::offline_account()? {
        return Ok(account);
    }
    Err(AppError::NotSignedIn)
}

/// Текст ошибки `NotSignedIn` по-русски. Интерфейс показывает свой перевод, а этот текст
/// идёт в поле `message` и в логи.
#[cfg(not(debug_assertions))]
pub const NOT_SIGNED_IN: &str = "вход через Microsoft ещё не готов, запустить игру пока нельзя";

#[cfg(debug_assertions)]
pub const NOT_SIGNED_IN: &str = "вход через Microsoft ещё не готов. Для разработки запусти лаунчер \
     с переменной EFFORTLAUNCHER_DEV_OFFLINE=<ник>";

/// Запуск без входа — только для разработки, пока нет одобренного приложения в Azure.
/// Весь модуль под `debug_assertions`: в релизной сборке этого кода физически нет.
/// В интерфейсе он никак не показан, включается переменными окружения:
///
/// - `EFFORTLAUNCHER_DEV_OFFLINE=<ник>` — запускать без входа под этим ником;
/// - `EFFORTLAUNCHER_DEV_DEMO=1` — в демо-режиме вместо полной игры.
#[cfg(debug_assertions)]
mod dev {
    use super::Account;
    use crate::error::{AppError, Result};
    use crate::net::sha1_hex;

    const NAME_VAR: &str = "EFFORTLAUNCHER_DEV_OFFLINE";
    const DEMO_VAR: &str = "EFFORTLAUNCHER_DEV_DEMO";

    pub fn offline_account() -> Result<Option<Account>> {
        let Ok(name) = std::env::var(NAME_VAR) else {
            return Ok(None);
        };
        let demo = std::env::var(DEMO_VAR).is_ok_and(|value| value == "1");
        account(name.trim(), demo).map(Some)
    }

    pub(super) fn account(name: &str, demo: bool) -> Result<Account> {
        // Те же ограничения, что у настоящих ников: иначе игра ведёт себя странно.
        let valid = (3..=16).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
        if !valid {
            return Err(AppError::Invalid(format!(
                "{NAME_VAR}: ник должен быть из 3–16 латинских букв, цифр и «_», а не {name:?}"
            )));
        }
        Ok(Account {
            player_name: name.to_string(),
            // Постоянный UUID, выведенный из ника: у того же ника всегда тот же мир и инвентарь.
            uuid: sha1_hex(format!("OfflinePlayer:{name}").as_bytes())[..32].to_string(),
            access_token: "0".to_string(),
            user_type: "legacy".to_string(),
            demo,
        })
    }
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::dev::account;

    #[test]
    fn dev_account_is_stable_and_well_formed() {
        let first = account("Steve_01", false).unwrap();
        let second = account("Steve_01", true).unwrap();

        assert_eq!(first.player_name, "Steve_01");
        assert_eq!(first.uuid.len(), 32);
        assert!(first.uuid.bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert_eq!(first.uuid, second.uuid);
        assert_ne!(first.uuid, account("Alex", false).unwrap().uuid);
        assert_eq!(first.user_type, "legacy");
        assert!(!first.demo);
        assert!(second.demo);
    }

    #[test]
    fn dev_account_rejects_bad_names() {
        for bad in [
            "",
            "ab",
            "name with space",
            "Стив",
            "seventeen_chars__",
            "a;b",
        ] {
            assert!(account(bad, false).is_err(), "{bad:?}");
        }
    }
}
