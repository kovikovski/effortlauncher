//! authlib-injector — небольшой Java-агент, который подключается к игре и направляет её
//! проверки игроков и скины на другой сервер входа (здесь — Ely.by) вместо Mojang. Без него
//! в мир, открытый «для сети», друга с аккаунтом Ely.by не пустит, а скинов не будет.
//!
//! ТОЛЬКО для отладочной сборки (правило 1 в CLAUDE.md): модуль подключается под
//! `debug_assertions`. Версия зафиксирована вместе с её SHA-256: файл с другой суммой
//! лаунчер к игре не подключит — это чужой код, который будет работать внутри игры.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::error::{AppError, Result};
use crate::net;
use crate::paths::Dirs;

const VERSION: &str = "1.2.8";
/// Официальный релиз на GitHub. Сумма сверена с их собственным сервером
/// (authlib-injector.yushi.moe, сборка 56) — файлы одинаковые.
const URL: &str = "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
const SHA256: &str = "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";

/// Аргумент Java для игры: `-javaagent:` + это. Агент лежит в общей папке библиотек;
/// нет его или он не тот — скачивается заново и проверяется.
pub async fn agent(client: &reqwest::Client, dirs: &Dirs, auth_server: &str) -> Result<String> {
    let path = path_in(&dirs.libraries());
    if !is_genuine_file(&path).await {
        let bytes = net::fetch_bytes(client, URL).await?;
        if !is_genuine(&bytes) {
            return Err(AppError::Download {
                url: URL.to_string(),
                reason: "сумма SHA-256 не совпала — файл подменён или повреждён".to_string(),
            });
        }
        crate::settings::write_atomically(&path, &bytes)?;
    }
    Ok(format!("{}={auth_server}", path.display()))
}

async fn is_genuine_file(path: &Path) -> bool {
    tokio::fs::read(path)
        .await
        .is_ok_and(|bytes| is_genuine(&bytes))
}

fn is_genuine(bytes: &[u8]) -> bool {
    format!("{:x}", Sha256::digest(bytes)) == SHA256
}

/// Куда кладётся агент: в общую папку библиотек, по версии.
fn path_in(libraries: &Path) -> PathBuf {
    libraries
        .join("authlib-injector")
        .join(format!("authlib-injector-{VERSION}.jar"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pinned_file_is_accepted() {
        assert!(!is_genuine(b"not the injector"));
        assert!(!is_genuine(b""));
        // Сумма пустого ввода — чтобы убедиться, что сравниваем в нужном виде (hex, строчные).
        assert_eq!(
            format!("{:x}", Sha256::digest(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[tokio::test]
    #[ignore = "нужен интернет: качает authlib-injector с GitHub"]
    async fn agent_is_downloaded_once_and_verified() {
        let tmp = tempfile::tempdir().unwrap();
        let dirs = Dirs::new(tmp.path().to_path_buf());
        let client = net::http_client().unwrap();
        let api = "https://authserver.ely.by/api/authlib-injector";

        let argument = agent(&client, &dirs, api).await.unwrap();
        let path = path_in(&dirs.libraries());
        assert_eq!(argument, format!("{}={api}", path.display()));
        assert!(is_genuine(&std::fs::read(&path).unwrap()));

        // Испорченный файл заменяется настоящим.
        std::fs::write(&path, b"broken").unwrap();
        agent(&client, &dirs, api).await.unwrap();
        assert!(is_genuine(&std::fs::read(&path).unwrap()));
    }
}
