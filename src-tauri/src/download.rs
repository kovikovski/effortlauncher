//! Скачивание файлов с проверкой SHA1.
//!
//! Почти у каждого файла игры в JSON от Mojang записан SHA1 — «отпечаток» содержимого.
//! Считаем его у скачанного и сравниваем: так ловится и обрыв связи посреди файла, и подмена.
//! Тот же отпечаток отвечает на вопрос «этот файл уже есть на диске и цел?» — тогда его
//! не надо качать заново.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::stream::{self, StreamExt, TryStreamExt};
use sha1::{Digest, Sha1};

use crate::error::{AppError, Result};

/// Сколько файлов качается одновременно. Больше — быстрее, но сервер может начать отбиваться.
const PARALLEL_DOWNLOADS: usize = 8;
/// Сколько раз пробуем один файл: сеть иногда моргает, и повтор это лечит.
const ATTEMPTS: u32 = 3;
const RETRY_PAUSE: Duration = Duration::from_millis(300);

/// Что скачать, каким оно должно получиться и куда положить.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDownload {
    pub url: String,
    pub sha1: String,
    /// Размер в байтах — только чтобы показать пользователю, сколько предстоит качать.
    pub size: u64,
    pub dest: PathBuf,
}

impl FileDownload {
    /// Файл уже лежит на месте, и его содержимое совпадает с ожидаемым.
    pub fn is_ready(&self) -> bool {
        matches!(file_sha1(&self.dest), Ok(actual) if actual.eq_ignore_ascii_case(&self.sha1))
    }

    /// Быстрая проверка: файл есть и нужного размера, содержимое не читается.
    /// Для ассетов: их тысячи, и пересчитывать сотни мегабайт хешей при каждом запуске — долго.
    /// Скачивание всё равно сверяет SHA1, так что на диск попадает только целый файл.
    pub fn has_expected_size(&self) -> bool {
        fs::metadata(&self.dest).is_ok_and(|meta| meta.is_file() && meta.len() == self.size)
    }
}

/// Скачивает все файлы, по несколько одновременно. После каждого готового файла
/// вызывает `on_progress(сколько_готово, сколько_всего)`. Первая же ошибка останавливает всё.
pub async fn download_all(
    client: &reqwest::Client,
    files: &[FileDownload],
    on_progress: impl Fn(usize, usize) + Sync,
) -> Result<()> {
    let total = files.len();
    let done = AtomicUsize::new(0);
    let done = &done;
    let on_progress = &on_progress;

    // Идём по номерам, а не по ссылкам на файлы: с замыканием, которое принимает ссылку,
    // компилятор не может доказать, что получившийся future можно передавать между потоками.
    stream::iter(0..total)
        .map(|index| async move {
            download(client, &files[index]).await?;
            on_progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
            Ok::<(), AppError>(())
        })
        .buffer_unordered(PARALLEL_DOWNLOADS)
        .try_collect::<Vec<()>>()
        .await?;
    Ok(())
}

/// Скачивает один файл, при неудаче пробует ещё пару раз.
pub async fn download(client: &reqwest::Client, file: &FileDownload) -> Result<()> {
    let mut attempt = 1;
    loop {
        match download_once(client, file).await {
            Ok(()) => return Ok(()),
            Err(err) if attempt < ATTEMPTS => {
                eprintln!("попытка {attempt} скачать {} не удалась: {err}", file.url);
                tokio::time::sleep(RETRY_PAUSE * attempt).await;
                attempt += 1;
            }
            Err(err) => return Err(err),
        }
    }
}

async fn download_once(client: &reqwest::Client, file: &FileDownload) -> Result<()> {
    if let Some(dir) = file.dest.parent() {
        fs::create_dir_all(dir)?;
    }
    // Качаем во временный файл рядом и переименовываем только после проверки:
    // на месте назначения никогда не окажется половина файла.
    let part = part_path(&file.dest);
    if let Err(err) = fetch_to(client, file, &part).await {
        let _ = fs::remove_file(&part);
        return Err(err);
    }
    fs::rename(&part, &file.dest)?;
    Ok(())
}

/// Пишет ответ сервера в `part` кусками по мере прихода (в памяти весь файл не держим)
/// и на ходу считает SHA1.
async fn fetch_to(client: &reqwest::Client, file: &FileDownload, part: &Path) -> Result<()> {
    let mut response = client.get(&file.url).send().await?.error_for_status()?;
    let mut out = File::create(part)?;
    let mut hasher = Sha1::new();
    while let Some(chunk) = response.chunk().await? {
        hasher.update(&chunk);
        out.write_all(&chunk)?;
    }

    let actual = hex(hasher.finalize().as_slice());
    if !actual.eq_ignore_ascii_case(&file.sha1) {
        return Err(AppError::Sha1Mismatch {
            file: file.url.clone(),
            expected: file.sha1.clone(),
            actual,
        });
    }
    Ok(())
    // `out` закрывается здесь, до переименования: Windows не даёт переименовать открытый файл.
}

/// `client.jar` → `client.jar.part`.
fn part_path(dest: &Path) -> PathBuf {
    let mut name = dest.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    dest.with_file_name(name)
}

fn file_sha1(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf)?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex(hasher.finalize().as_slice()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Крошечный HTTP-сервер для тестов: отдаёт заранее заданные файлы с `127.0.0.1`.
/// С ним скачивание проверяется по-настоящему (сокет, HTTP, запись на диск), но без интернета.
#[cfg(test)]
pub(crate) mod test_server {
    use std::collections::HashMap;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use sha1::{Digest, Sha1};

    pub struct TestServer {
        /// Например `http://127.0.0.1:41234`.
        pub base: String,
        hits: Arc<AtomicUsize>,
    }

    impl TestServer {
        /// Сколько запросов пришло с начала работы.
        pub fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }
    }

    pub fn sha1_hex(bytes: &[u8]) -> String {
        super::hex(Sha1::digest(bytes).as_slice())
    }

    /// `files`: путь из URL (`/a/b.jar`) → содержимое. Остальным путям — 404.
    /// Порт `0` значит «дай любой свободный», поэтому тесты не мешают друг другу.
    pub fn serve(files: HashMap<String, Vec<u8>>) -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let counter = hits.clone();

        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut request_line = String::new();
                let _ = reader.read_line(&mut request_line);
                // Заголовки запроса нам не нужны, но дочитать их до пустой строки надо.
                let mut header = String::new();
                while reader.read_line(&mut header).unwrap_or(0) > 2 {
                    header.clear();
                }
                counter.fetch_add(1, Ordering::SeqCst);

                let path = request_line.split_whitespace().nth(1).unwrap_or("");
                let (status, body) = match files.get(path) {
                    Some(body) => ("200 OK", body.as_slice()),
                    None => ("404 Not Found", &[][..]),
                };
                let head = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });

        TestServer { base, hits }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::test_server::{serve, sha1_hex};
    use super::*;
    use crate::net::test_client;

    fn run<T>(future: impl Future<Output = T>) -> T {
        tauri::async_runtime::block_on(future)
    }

    #[test]
    fn sha1_matches_a_known_value() {
        // Эталон из описания алгоритма SHA1.
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn downloads_a_file_and_skips_it_next_time() {
        let body = b"not really a jar".to_vec();
        let server = serve(HashMap::from([("/libs/a.jar".to_string(), body.clone())]));
        let dir = tempfile::tempdir().unwrap();
        let file = FileDownload {
            url: format!("{}/libs/a.jar", server.base),
            // В JSON от Mojang хеши в нижнем регистре, но регистр не должен ничего решать.
            sha1: sha1_hex(&body).to_uppercase(),
            size: body.len() as u64,
            dest: dir.path().join("libs").join("a.jar"),
        };
        assert!(!file.is_ready());

        run(download_all(
            &test_client(),
            std::slice::from_ref(&file),
            |_, _| {},
        ))
        .unwrap();

        assert_eq!(fs::read(&file.dest).unwrap(), body);
        assert!(file.is_ready());
        assert!(!part_path(&file.dest).exists());
        assert_eq!(server.hits(), 1);
    }

    #[test]
    fn a_damaged_file_on_disk_is_not_ready() {
        let dir = tempfile::tempdir().unwrap();
        let file = FileDownload {
            url: String::new(),
            sha1: sha1_hex(b"good"),
            size: 4,
            dest: dir.path().join("a.jar"),
        };
        fs::write(&file.dest, b"bad!").unwrap();

        assert!(!file.is_ready());
    }

    #[test]
    fn wrong_sha1_is_an_error_and_leaves_no_file() {
        let server = serve(HashMap::from([(
            "/a.jar".to_string(),
            b"tampered".to_vec(),
        )]));
        let dir = tempfile::tempdir().unwrap();
        let file = FileDownload {
            url: format!("{}/a.jar", server.base),
            sha1: sha1_hex(b"original"),
            size: 8,
            dest: dir.path().join("a.jar"),
        };

        let err = run(download(&test_client(), &file)).unwrap_err();

        assert!(matches!(err, AppError::Sha1Mismatch { .. }), "{err}");
        assert!(!file.dest.exists());
        assert!(!part_path(&file.dest).exists());
        assert_eq!(server.hits(), ATTEMPTS as usize);
    }

    #[test]
    fn http_error_is_not_saved_as_a_file() {
        let server = serve(HashMap::new());
        let dir = tempfile::tempdir().unwrap();
        let file = FileDownload {
            url: format!("{}/missing.jar", server.base),
            sha1: sha1_hex(b""),
            size: 0,
            dest: dir.path().join("missing.jar"),
        };

        let err = run(download(&test_client(), &file)).unwrap_err();

        assert!(matches!(err, AppError::Http(_)), "{err}");
        assert!(!file.dest.exists());
    }

    #[test]
    fn progress_counts_every_file() {
        let bodies: Vec<Vec<u8>> = (0..20).map(|i| format!("file {i}").into_bytes()).collect();
        let server = serve(
            bodies
                .iter()
                .enumerate()
                .map(|(i, body)| (format!("/{i}"), body.clone()))
                .collect(),
        );
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<FileDownload> = bodies
            .iter()
            .enumerate()
            .map(|(i, body)| FileDownload {
                url: format!("{}/{i}", server.base),
                sha1: sha1_hex(body),
                size: body.len() as u64,
                dest: dir.path().join(i.to_string()),
            })
            .collect();
        let calls = AtomicUsize::new(0);

        run(download_all(&test_client(), &files, |done, total| {
            assert!(done >= 1 && done <= total && total == 20);
            calls.fetch_add(1, Ordering::SeqCst);
        }))
        .unwrap();

        assert_eq!(calls.load(Ordering::SeqCst), 20);
        assert!(files.iter().all(FileDownload::is_ready));
    }
}
