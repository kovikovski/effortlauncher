//! Windows: системные медиасессии (SMTC) — то же, что показывает всплывашка громкости.
//! Spotify, браузеры, большинство плееров сами сообщают туда, что играют.
//!
//! Вызовы WinRT здесь синхронные (`join`) и идут в отдельном потоке пула: так не нужно
//! заботиться о том, в каком потоке их можно ждать.

use std::time::{SystemTime, UNIX_EPOCH};

use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Storage::Streams::DataReader;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};

use super::{Control, MAX_ART_BYTES, NowPlaying, art_key, ticks_to_ms, windows_player_name};
use crate::error::{AppError, Result};

/// Разница между началом отсчёта Windows (1601 год) и Unix (1970), в тиках по 100 нс.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

async fn blocking<T, F>(work: F) -> Result<T>
where
    T: Send + 'static,
    F: FnOnce() -> windows::core::Result<T> + Send + 'static,
{
    tokio::task::spawn_blocking(move || {
        // В потоке пула WinRT ещё не включён. Повторный вызов в том же потоке безвреден.
        let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
        work()
    })
    .await
    .map_err(|err| AppError::Media(err.to_string()))?
    .map_err(|err| AppError::Media(err.to_string()))
}

/// Сессия, которую Windows считает текущей. Нет её — значит, ничего не играет.
fn current_session() -> Option<Session> {
    Manager::RequestAsync()
        .and_then(|request| request.join())
        .and_then(|manager| manager.GetCurrentSession())
        .ok()
}

fn now_ticks() -> i64 {
    let unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos() / 100)
        .unwrap_or(0);
    UNIX_EPOCH_TICKS + i64::try_from(unix).unwrap_or(0)
}

pub async fn now_playing() -> Result<Option<NowPlaying>> {
    blocking(|| {
        let Some(session) = current_session() else {
            return Ok(None);
        };
        // Как MPRIS на Linux: трек есть, только пока он играет или стоит на паузе.
        // Остановленный или закрытый плеер — «ничего не играет», островок может спрятаться.
        let playing = match session.GetPlaybackInfo()?.PlaybackStatus()? {
            PlaybackStatus::Playing => true,
            PlaybackStatus::Paused => false,
            _ => return Ok(None),
        };
        let properties = session.TryGetMediaPropertiesAsync()?.join()?;
        let title = properties.Title()?.to_string();
        let artist = properties.Artist()?.to_string();
        let album = properties
            .AlbumTitle()
            .map(|album| album.to_string())
            .unwrap_or_default();

        // Windows хранит позицию на момент последнего обновления; пока играет — досчитываем.
        let timeline = session.GetTimelineProperties()?;
        let length = timeline.EndTime()?.Duration;
        let mut position = timeline.Position()?.Duration;
        if playing && let Ok(updated) = timeline.LastUpdatedTime() {
            position += now_ticks() - updated.UniversalTime;
        }
        if length > 0 {
            position = position.clamp(0, length);
        }

        Ok(Some(NowPlaying {
            player: windows_player_name(&session.SourceAppUserModelId()?.to_string()),
            art_key: properties
                .Thumbnail()
                .is_ok()
                .then(|| art_key(&format!("{title}\u{1f}{artist}\u{1f}{album}"))),
            title,
            artist,
            playing,
            position_ms: ticks_to_ms(position),
            length_ms: ticks_to_ms(length).filter(|length| *length > 0),
        }))
    })
    .await
}

pub async fn control(control: Control) -> Result<()> {
    blocking(move || {
        let Some(session) = current_session() else {
            return Ok(());
        };
        let operation = match control {
            Control::PlayPause => session.TryTogglePlayPauseAsync()?,
            Control::Next => session.TrySkipNextAsync()?,
            Control::Previous => session.TrySkipPreviousAsync()?,
        };
        operation.join()?;
        Ok(())
    })
    .await
}

/// Обложка — поток с картинкой у текущей сессии.
pub async fn art(_client: &reqwest::Client) -> Result<Option<Vec<u8>>> {
    blocking(|| {
        let Some(session) = current_session() else {
            return Ok(None);
        };
        let Ok(thumbnail) = session.TryGetMediaPropertiesAsync()?.join()?.Thumbnail() else {
            return Ok(None);
        };
        let stream = thumbnail.OpenReadAsync()?.join()?;
        let size = stream.Size()?;
        if size == 0 || size > MAX_ART_BYTES as u64 {
            return Ok(None);
        }
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size as u32)?.join()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes)?;
        Ok(Some(bytes))
    })
    .await
}
