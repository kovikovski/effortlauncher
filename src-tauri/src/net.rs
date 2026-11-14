//! Сеть: HTTP-клиент и загрузчик файлов.
//!
//! Игра — это тысячи мелких файлов (одних ассетов около четырёх тысяч), поэтому они
//! качаются параллельно. Каждый файл сначала пишется рядом как `имя.part`, сверяется
//! по размеру и SHA1 и только потом переименовывается на место. Так на диске никогда
//! не остаётся недокачанного файла под настоящим именем.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};
use std::time::Duration;

use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::error::{AppError, Result};

const ATTEMPTS: u32 = 3;
const USER_AGENT: &str = concat!("effortlauncher/", env!("CARGO_PKG_VERSION"));

pub fn http_client() -> Result<reqwest::Client> {
    // rustls нужно один раз сказать, какой криптобиблиотекой пользоваться.
    static CRYPTO: Once = Once::new();
    CRYPTO.call_once(|| {
        let _ = rustls::crypto::ring::default_provider().install_default();
    });

    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()?)
}

/// Один файл, который должен оказаться на диске.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Download {
    pub url: String,
    pub path: PathBuf,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    /// Выставить бит «исполняемый» (только Unix; нужно для `bin/java`).
    pub executable: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    pub done_files: usize,
    pub total_files: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
}

/// Докачивает всё, чего ещё нет на диске. `on_progress` вызывается после каждого файла.
pub async fn download_all(
    client: &reqwest::Client,
    items: Vec<Download>,
    concurrency: usize,
    mut on_progress: impl FnMut(Progress),
) -> Result<()> {
    // Один и тот же файл может встретиться дважды (ассеты с одинаковым содержимым,
    // повторы в списке библиотек). Качать его в два потока в один путь нельзя.
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for item in items {
        if seen.insert(item.path.clone()) && !is_present(&item).await {
            missing.push(item);
        }
    }

    let mut progress = Progress {
        total_files: missing.len(),
        total_bytes: missing.iter().filter_map(|item| item.size).sum(),
        ..Progress::default()
    };
    on_progress(progress);
    if missing.is_empty() {
        return Ok(());
    }

    let limit = Arc::new(Semaphore::new(concurrency.max(1)));
    let mut tasks = JoinSet::new();
    for item in missing {
        let client = client.clone();
        let limit = Arc::clone(&limit);
        tasks.spawn(async move {
            let _permit = limit.acquire().await.expect("семафор не закрывается");
            download_one(&client, &item).await
        });
    }

    // При первой ошибке выходим; оставшиеся задачи отменяются, когда `tasks` уничтожается.
    while let Some(finished) = tasks.join_next().await {
        let bytes = finished.map_err(|err| AppError::Network(err.to_string()))??;
        progress.done_files += 1;
        progress.done_bytes += bytes;
        on_progress(progress);
    }
    Ok(())
}

/// Файл уже на месте? Если известен размер — сверяем размер (это быстро: тысячи файлов
/// проверяются за миг). Если нет — считаем SHA1. Полная проверка содержимого делается
/// один раз, при скачивании.
async fn is_present(item: &Download) -> bool {
    let Ok(metadata) = tokio::fs::metadata(&item.path).await else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    match (item.size, &item.sha1) {
        (Some(size), _) => metadata.len() == size,
        (None, Some(expected)) => {
            matches!(file_sha1(&item.path).await, Ok(actual) if actual == *expected)
        }
        (None, None) => true,
    }
}

async fn download_one(client: &reqwest::Client, item: &Download) -> Result<u64> {
    let mut last_error = String::new();
    for attempt in 1..=ATTEMPTS {
        match try_download(client, item).await {
            Ok(bytes) => return Ok(bytes),
            Err(err) => last_error = err.to_string(),
        }
        if attempt < ATTEMPTS {
            tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
        }
    }
    Err(AppError::Download {
        url: item.url.clone(),
        reason: last_error,
    })
}

async fn try_download(client: &reqwest::Client, item: &Download) -> Result<u64> {
    if let Some(parent) = item.path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    let part = part_path(&item.path);

    let result = fetch_to_file(client, item, &part).await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&part).await;
    }
    let bytes = result?;

    tokio::fs::rename(&part, &item.path).await?;
    if item.executable {
        make_executable(&item.path).await?;
    }
    Ok(bytes)
}

async fn fetch_to_file(client: &reqwest::Client, item: &Download, part: &Path) -> Result<u64> {
    let mut response = client.get(&item.url).send().await?.error_for_status()?;
    let mut file = tokio::fs::File::create(part).await?;
    let mut hasher = Sha1::new();
    let mut bytes = 0u64;
    while let Some(chunk) = response.chunk().await? {
        hasher.update(&chunk);
        bytes += chunk.len() as u64;
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);

    if let Some(expected) = item.size
        && bytes != expected
    {
        return Err(AppError::Invalid(format!(
            "размер {bytes} байт вместо {expected}"
        )));
    }
    if let Some(expected) = &item.sha1 {
        let actual = hex(&hasher.finalize());
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(AppError::Invalid(format!(
                "SHA1 {actual} вместо {expected}"
            )));
        }
    }
    Ok(bytes)
}

fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

#[cfg(unix)]
async fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    tokio::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).await?;
    Ok(())
}

// На Windows «исполняемость» определяется расширением файла, выставлять нечего.
#[cfg(not(unix))]
async fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

/// Скачивает небольшой файл целиком в память (манифесты, описания версий).
pub async fn fetch_bytes(client: &reqwest::Client, url: &str) -> Result<Vec<u8>> {
    let mut last_error = None;
    for attempt in 1..=ATTEMPTS {
        let response = async {
            let response = client.get(url).send().await?.error_for_status()?;
            Ok::<_, AppError>(response.bytes().await?.to_vec())
        };
        match response.await {
            Ok(bytes) => return Ok(bytes),
            Err(err) => last_error = Some(err),
        }
        if attempt < ATTEMPTS {
            tokio::time::sleep(Duration::from_millis(500 * u64::from(attempt))).await;
        }
    }
    Err(last_error.expect("была хотя бы одна попытка"))
}

/// JSON, который никогда не меняется (у него известный SHA1): берём с диска, если он там
/// есть и цел, иначе качаем, проверяем и кладём на диск.
pub async fn pinned_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    sha1: &str,
    cache: &Path,
) -> Result<T> {
    if let Ok(bytes) = tokio::fs::read(cache).await
        && sha1_hex(&bytes).eq_ignore_ascii_case(sha1)
    {
        return Ok(serde_json::from_slice(&bytes)?);
    }

    let bytes = fetch_bytes(client, url).await?;
    let actual = sha1_hex(&bytes);
    if !actual.eq_ignore_ascii_case(sha1) {
        return Err(AppError::Download {
            url: url.to_string(),
            reason: format!("SHA1 {actual} вместо {sha1}"),
        });
    }
    let parsed = serde_json::from_slice(&bytes)?;
    write_file(cache, &bytes).await?;
    Ok(parsed)
}

/// JSON, который со временем обновляется (список версий): сначала сеть, а если её нет —
/// прошлая копия с диска. Так лаунчер работает и без интернета.
pub async fn fresh_json<T: DeserializeOwned>(
    client: &reqwest::Client,
    url: &str,
    cache: &Path,
) -> Result<T> {
    match fetch_bytes(client, url).await {
        Ok(bytes) => {
            let parsed = serde_json::from_slice(&bytes)?;
            write_file(cache, &bytes).await?;
            Ok(parsed)
        }
        Err(network_error) => match tokio::fs::read(cache).await {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(_) => Err(network_error),
        },
    }
}

pub async fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(path, bytes).await?;
    Ok(())
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    hex(&Sha1::digest(bytes))
}

pub(crate) async fn file_sha1(path: &Path) -> Result<String> {
    let path = path.to_path_buf();
    // Хеширование большого файла — долгая синхронная работа; уводим её с потоков,
    // которые обслуживают сеть.
    tokio::task::spawn_blocking(move || {
        use std::io::Read;

        let mut file = std::fs::File::open(path)?;
        let mut hasher = Sha1::new();
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }
        Ok(hex(&hasher.finalize()))
    })
    .await
    .map_err(|err| AppError::Network(err.to_string()))?
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
pub(crate) mod test_server {
    //! Крошечный HTTP-сервер для тестов: отдаёт заранее заданные ответы по путям.

    use std::collections::HashMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    pub struct TestServer {
        pub base: String,
        pub hits: Arc<AtomicUsize>,
    }

    impl TestServer {
        pub fn url(&self, path: &str) -> String {
            format!("{}{path}", self.base)
        }

        pub fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }
    }

    /// `routes`: путь → (код ответа, тело).
    pub async fn serve(routes: HashMap<&'static str, (u16, Vec<u8>)>) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let routes = Arc::new(routes);
        let counter = Arc::clone(&hits);

        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    return;
                };
                let routes = Arc::clone(&routes);
                let counter = Arc::clone(&counter);
                tokio::spawn(async move {
                    let mut request = Vec::new();
                    let mut buffer = [0u8; 1024];
                    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                        match socket.read(&mut buffer).await {
                            Ok(0) | Err(_) => return,
                            Ok(read) => request.extend_from_slice(&buffer[..read]),
                        }
                    }
                    counter.fetch_add(1, Ordering::SeqCst);
                    let request = String::from_utf8_lossy(&request);
                    let path = request.split_whitespace().nth(1).unwrap_or("/");
                    // Сначала точный адрес, потом — без строки запроса (`?a=b`): тестам API
                    // не нужно повторять каждый параметр.
                    let (status, body) = routes
                        .get(path)
                        .or_else(|| routes.get(path.split('?').next().unwrap_or(path)))
                        .cloned()
                        .unwrap_or((404, b"not found".to_vec()));
                    let head = format!(
                        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = socket.write_all(head.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });

        TestServer { base, hits }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::test_server::serve;
    use super::*;

    fn item(url: String, path: PathBuf, body: &[u8]) -> Download {
        Download {
            url,
            path,
            sha1: Some(sha1_hex(body)),
            size: Some(body.len() as u64),
            executable: false,
        }
    }

    #[test]
    fn sha1_matches_known_value() {
        assert_eq!(
            sha1_hex(b"hello"),
            "aaf4c61ddcc5e8a2dabede0f3b482cd9aea9434d"
        );
    }

    #[tokio::test]
    async fn downloads_missing_files_and_reports_progress() {
        let server = serve(HashMap::from([
            ("/a", (200, b"first".to_vec())),
            ("/b", (200, b"second file".to_vec())),
        ]))
        .await;
        let tmp = tempfile::tempdir().unwrap();
        let a = tmp.path().join("deep").join("dir").join("a.bin");
        let b = tmp.path().join("b.bin");
        let items = vec![
            item(server.url("/a"), a.clone(), b"first"),
            item(server.url("/b"), b.clone(), b"second file"),
            // Повтор того же пути не должен качаться второй раз.
            item(server.url("/a"), a.clone(), b"first"),
        ];

        let mut seen = Vec::new();
        download_all(&http_client().unwrap(), items.clone(), 4, |p| seen.push(p))
            .await
            .unwrap();

        assert_eq!(std::fs::read(&a).unwrap(), b"first");
        assert_eq!(std::fs::read(&b).unwrap(), b"second file");
        assert!(!part_path(&a).exists());
        assert_eq!(server.hits(), 2);
        let last = seen.last().unwrap();
        assert_eq!((last.done_files, last.total_files), (2, 2));
        assert_eq!((last.done_bytes, last.total_bytes), (16, 16));

        // Второй запуск: всё на месте, в сеть не ходим.
        let mut seen = Vec::new();
        download_all(&http_client().unwrap(), items, 4, |p| seen.push(p))
            .await
            .unwrap();
        assert_eq!(server.hits(), 2);
        assert_eq!(seen, vec![Progress::default()]);
    }

    #[tokio::test]
    async fn wrong_hash_is_rejected_and_leaves_nothing_behind() {
        let server = serve(HashMap::from([("/a", (200, b"tampered".to_vec()))])).await;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.bin");
        let mut wanted = item(server.url("/a"), path.clone(), b"original");
        wanted.size = None;

        let err = download_all(&http_client().unwrap(), vec![wanted], 1, |_| {})
            .await
            .unwrap_err();

        assert!(matches!(err, AppError::Download { .. }), "{err}");
        assert!(err.to_string().contains("SHA1"), "{err}");
        assert!(!path.exists());
        assert!(!part_path(&path).exists());
        assert_eq!(server.hits(), ATTEMPTS as usize);
    }

    #[tokio::test]
    async fn file_with_wrong_size_is_downloaded_again() {
        let server = serve(HashMap::from([("/a", (200, b"good content".to_vec()))])).await;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("a.bin");
        std::fs::write(&path, b"old").unwrap();

        let wanted = item(server.url("/a"), path.clone(), b"good content");
        download_all(&http_client().unwrap(), vec![wanted], 1, |_| {})
            .await
            .unwrap();

        assert_eq!(std::fs::read(&path).unwrap(), b"good content");
    }

    #[tokio::test]
    async fn http_error_becomes_download_error() {
        let server = serve(HashMap::new()).await;
        let tmp = tempfile::tempdir().unwrap();
        let wanted = item(server.url("/missing"), tmp.path().join("x"), b"x");

        let err = download_all(&http_client().unwrap(), vec![wanted], 1, |_| {})
            .await
            .unwrap_err();
        assert!(err.to_string().contains("404"), "{err}");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn executable_bit_is_set() {
        use std::os::unix::fs::PermissionsExt;

        let server = serve(HashMap::from([("/java", (200, b"#!/bin/sh".to_vec()))])).await;
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("java");
        let mut wanted = item(server.url("/java"), path.clone(), b"#!/bin/sh");
        wanted.executable = true;

        download_all(&http_client().unwrap(), vec![wanted], 1, |_| {})
            .await
            .unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o111, 0o111);
    }

    #[tokio::test]
    async fn pinned_json_uses_cache_and_checks_hash() {
        let body = br#"{"value": 7}"#;
        let server = serve(HashMap::from([("/v.json", (200, body.to_vec()))])).await;
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("meta").join("v.json");
        let client = http_client().unwrap();
        let sha1 = sha1_hex(body);

        let first: serde_json::Value = pinned_json(&client, &server.url("/v.json"), &sha1, &cache)
            .await
            .unwrap();
        let second: serde_json::Value = pinned_json(&client, &server.url("/v.json"), &sha1, &cache)
            .await
            .unwrap();
        assert_eq!(first["value"], 7);
        assert_eq!(second, first);
        assert_eq!(server.hits(), 1, "второй раз должен прийти с диска");

        let wrong = pinned_json::<serde_json::Value>(
            &client,
            &server.url("/v.json"),
            "0000000000000000000000000000000000000000",
            &tmp.path().join("other.json"),
        )
        .await;
        assert!(wrong.is_err());
    }

    #[tokio::test]
    async fn fresh_json_falls_back_to_cache_when_offline() {
        let tmp = tempfile::tempdir().unwrap();
        let cache = tmp.path().join("list.json");
        let client = http_client().unwrap();
        // Порт 9 (discard) на localhost закрыт — соединение отвалится сразу.
        let dead = "http://127.0.0.1:9/list.json";

        assert!(
            fresh_json::<serde_json::Value>(&client, dead, &cache)
                .await
                .is_err()
        );

        std::fs::write(&cache, br#"{"cached": true}"#).unwrap();
        let value: serde_json::Value = fresh_json(&client, dead, &cache).await.unwrap();
        assert_eq!(value["cached"], true);
    }
}
