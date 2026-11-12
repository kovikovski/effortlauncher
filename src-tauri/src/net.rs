//! Общий HTTP-клиент лаунчера.
//!
//! Клиент создаётся один раз и переиспользуется: внутри у него пул соединений, поэтому
//! сотни файлов игры качаются через несколько уже открытых соединений, а не открывают своё каждый.

use std::time::Duration;

use crate::error::Result;

/// По User-Agent сервер видит, кто к нему ходит, — так принято для клиентов чужих API.
const USER_AGENT: &str = concat!("effortlauncher/", env!("CARGO_PKG_VERSION"));

pub fn client() -> Result<reqwest::Client> {
    // rustls надо один раз сказать, какой библиотекой шифровать. Повторный вызов возвращает
    // ошибку «уже выбрано» — она нам не интересна.
    let _ = rustls::crypto::ring::default_provider().install_default();

    // Общего таймаута на запрос нет специально: большой файл может качаться долго.
    // Ограничивается только установка соединения; короткие запросы ставят свой таймаут сами.
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        .build()?)
}
