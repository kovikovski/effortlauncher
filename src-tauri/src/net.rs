//! Общий HTTP-клиент лаунчера.
//!
//! Клиент создаётся один раз и переиспользуется: внутри у него пул соединений, поэтому
//! сотни файлов игры качаются через несколько уже открытых соединений, а не открывают своё каждый.

use std::fs;
use std::path::Path;
use std::time::Duration;

use crate::error::{AppError, Result};

/// По User-Agent сервер видит, кто к нему ходит, — так принято для клиентов чужих API.
const USER_AGENT: &str = concat!("effortlauncher/", env!("CARGO_PKG_VERSION"));

pub fn client() -> Result<reqwest::Client> {
    // rustls надо один раз сказать, какой библиотекой шифровать. Повторный вызов возвращает
    // ошибку «уже выбрано» — она нам не интересна.
    let _ = rustls::crypto::ring::default_provider().install_default();

    // Общего таймаута на запрос нет специально: большой файл может качаться долго.
    // Ограничиваются установка соединения и молчание сервера; короткие запросы ставят
    // свой общий таймаут сами.
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        // Если сервер замолчал посреди файла — не висим вечно, а падаем (и пробуем ещё раз).
        .read_timeout(Duration::from_secs(30))
        .build()?)
}

/// Клиент для тестов с локальным сервером: системный прокси ему не нужен и только мешал бы.
#[cfg(test)]
pub fn test_client() -> reqwest::Client {
    let _ = rustls::crypto::ring::default_provider().install_default();
    reqwest::Client::builder().no_proxy().build().unwrap()
}

/// Скачивает небольшой текст (JSON) целиком в память. Для файлов игры есть `download`.
pub async fn fetch_text(client: &reqwest::Client, url: &str, timeout: Duration) -> Result<String> {
    let response = client
        .get(url)
        .timeout(timeout)
        .send()
        .await?
        // Без этого ответ «404» или «503» считался бы удачным, а его тело — нужным JSON.
        .error_for_status()?;
    Ok(response.text().await?)
}

/// Решает, что отдать: только что скачанное или сохранённое с прошлого раза.
///
/// Свежий ответ, который проходит разбор (`parse`), сохраняется в `cache_file` и отдаётся.
/// Если сети нет или пришла ерунда (страница входа в гостиничный Wi-Fi вместо JSON) —
/// берётся кэш. Сеть сюда не заходит: результат скачивания приходит параметром, поэтому
/// все варианты проверяются обычными тестами.
pub fn resolve_cached<T>(
    cache_file: &Path,
    fetched: Result<String>,
    parse: impl Fn(&str) -> Result<T>,
) -> Result<T> {
    let fresh = fetched.and_then(|text| Ok((parse(&text)?, text)));
    match fresh {
        Ok((value, text)) => {
            // Не смогли сохранить кэш — не повод прятать уже скачанное.
            if let Err(err) = write_cache(cache_file, &text) {
                eprintln!("не удалось сохранить {}: {err}", cache_file.display());
            }
            Ok(value)
        }
        Err(err) => {
            let cached = fs::read_to_string(cache_file)
                .map_err(AppError::from)
                .and_then(|text| parse(&text));
            match cached {
                Ok(value) => {
                    eprintln!("{} взят из кэша: {err}", cache_file.display());
                    Ok(value)
                }
                // Кэша нет или он битый — пользователю важнее исходная причина (например, нет сети).
                Err(_) => Err(err),
            }
        }
    }
}

/// Пишем во временный файл и переименовываем: если лаунчер убьют посреди записи,
/// старый кэш останется целым, а не обрезанным наполовину.
fn write_cache(cache_file: &Path, text: &str) -> Result<()> {
    if let Some(dir) = cache_file.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut name = cache_file.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = cache_file.with_file_name(name);
    fs::write(&tmp, text)?;
    fs::rename(&tmp, cache_file)?;
    Ok(())
}
