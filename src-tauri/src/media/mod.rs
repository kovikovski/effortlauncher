//! Что сейчас играет в системе — для плеера в лаунчере: название, исполнитель, обложка,
//! прогресс — и кнопки ⏮ ⏯ ⏭.
//!
//! Входить в Spotify, SoundCloud и т.п. не нужно: лаунчер видит любой плеер, который сам
//! рассказывает системе, что играет. На Linux это MPRIS через D-Bus (на нём же работают
//! виджеты плееров в панелях), на Windows — системные медиасессии (SMTC: то, что показывает
//! всплывашка громкости). На других ОС плеера пока нет.

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::net::sha1_hex;
use crate::settings::background::image_format;

pub mod visualizer;

#[cfg(target_os = "linux")]
mod mpris;
#[cfg(target_os = "linux")]
use mpris as platform;

#[cfg(windows)]
mod smtc;
#[cfg(windows)]
use smtc as platform;

#[cfg(not(any(target_os = "linux", windows)))]
mod unsupported;
#[cfg(not(any(target_os = "linux", windows)))]
use unsupported as platform;

// Звук системы: громкость и поток для визуализатора.
#[cfg(target_os = "linux")]
mod linux_audio;
#[cfg(target_os = "linux")]
use linux_audio as audio;

#[cfg(windows)]
mod windows_audio;
#[cfg(windows)]
use windows_audio as audio;

#[cfg(not(any(target_os = "linux", windows)))]
use unsupported as audio;

/// Обложку присылает чужая программа: больше этого — не обложка, а что-то странное.
const MAX_ART_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    /// Кто играет: «Spotify», «Mozilla Firefox»…
    pub player: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    /// Позиция и длина трека в миллисекундах — если плеер их сообщает.
    pub position_ms: Option<u64>,
    pub length_ms: Option<u64>,
    /// Метка обложки: меняется вместе с картинкой, по ней интерфейс понимает, что пора
    /// заново спросить `art`. `None` — обложки нет.
    pub art_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Control {
    PlayPause,
    Next,
    Previous,
}

/// Громкость выхода системы по умолчанию — то же, что ползунок громкости в панели.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Volume {
    /// 0–1.
    pub level: f32,
    pub muted: bool,
}

/// `None` — менять громкость на этой системе нечем.
pub async fn volume() -> Result<Option<Volume>> {
    audio::volume().await
}

pub async fn set_volume(level: f32) -> Result<()> {
    audio::set_volume(level).await
}

pub async fn set_muted(muted: bool) -> Result<()> {
    audio::set_muted(muted).await
}

/// Что играет сейчас. `None` — ничего (или плееров нет вовсе).
pub async fn now_playing() -> Result<Option<NowPlaying>> {
    platform::now_playing().await
}

pub async fn control(control: Control) -> Result<()> {
    platform::control(control).await
}

/// Обложка текущего трека — байты картинки, если она есть и это действительно картинка.
pub async fn art(client: &reqwest::Client) -> Result<Option<Vec<u8>>> {
    Ok(platform::art(client)
        .await?
        .filter(|bytes| bytes.len() <= MAX_ART_BYTES && image_format(bytes).is_some()))
}

/// Короткая метка из того, что однозначно определяет картинку (ссылка, трек).
fn art_key(source: &str) -> String {
    sha1_hex(source.as_bytes())[..12].to_string()
}

/// Микросекунды MPRIS → миллисекунды. Отрицательное — «плеер не знает».
#[cfg(any(target_os = "linux", test))]
fn micros_to_ms(micros: i64) -> Option<u64> {
    u64::try_from(micros).ok().map(|micros| micros / 1000)
}

/// Тики Windows (по 100 нс) → миллисекунды.
#[cfg(any(windows, test))]
fn ticks_to_ms(ticks: i64) -> Option<u64> {
    u64::try_from(ticks).ok().map(|ticks| ticks / 10_000)
}

/// Имя программы из её идентификатора в Windows: `Spotify.exe`,
/// `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` → «Spotify».
#[cfg(any(windows, test))]
fn windows_player_name(app_id: &str) -> String {
    let name = app_id.rsplit('!').next().unwrap_or(app_id);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name.to_string()
}

/// `file:///home/me/Музыка/cover%20art.png` → путь на диске. Только `file://`.
#[cfg(any(target_os = "linux", test))]
fn file_url_path(url: &str) -> Option<Vec<u8>> {
    let encoded = url.strip_prefix("file://")?.as_bytes();
    let mut path = Vec::with_capacity(encoded.len());
    let mut index = 0;
    while index < encoded.len() {
        if encoded[index] == b'%'
            && let Some(byte) = encoded
                .get(index + 1..index + 3)
                .and_then(|hex| std::str::from_utf8(hex).ok())
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        {
            path.push(byte);
            index += 3;
        } else {
            path.push(encoded[index]);
            index += 1;
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_units_convert_to_milliseconds() {
        assert_eq!(micros_to_ms(215_000_000), Some(215_000));
        assert_eq!(micros_to_ms(0), Some(0));
        assert_eq!(micros_to_ms(-1), None);
        assert_eq!(ticks_to_ms(2_150_000_000), Some(215_000));
        assert_eq!(ticks_to_ms(-5), None);
    }

    #[test]
    fn windows_app_ids_become_names() {
        assert_eq!(windows_player_name("Spotify.exe"), "Spotify");
        assert_eq!(
            windows_player_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
        assert_eq!(windows_player_name("Chrome"), "Chrome");
    }

    #[test]
    fn file_urls_are_decoded() {
        assert_eq!(
            file_url_path("file:///home/me/%D0%9C%D1%83%D0%B7%D1%8B%D0%BA%D0%B0/a%20b.png"),
            Some("/home/me/Музыка/a b.png".as_bytes().to_vec())
        );
        assert_eq!(
            file_url_path("file:///odd/100%"),
            Some(b"/odd/100%".to_vec())
        );
        assert_eq!(file_url_path("https://example.invalid/a.png"), None);
    }

    #[test]
    fn art_key_is_short_and_stable() {
        let key = art_key("https://i.example.invalid/cover.jpg");
        assert_eq!(key.len(), 12);
        assert_eq!(key, art_key("https://i.example.invalid/cover.jpg"));
        assert_ne!(key, art_key("https://i.example.invalid/other.jpg"));
    }

    #[test]
    fn now_playing_json_matches_the_frontend_types() {
        let now = NowPlaying {
            player: "Spotify".to_string(),
            title: "Song".to_string(),
            artist: "Artist".to_string(),
            playing: true,
            position_ms: Some(1500),
            length_ms: None,
            art_key: Some("abc".to_string()),
        };
        assert_eq!(
            serde_json::to_string(&now).unwrap(),
            r#"{"player":"Spotify","title":"Song","artist":"Artist","playing":true,"positionMs":1500,"lengthMs":null,"artKey":"abc"}"#
        );
        let control: Control = serde_json::from_str(r#""playPause""#).unwrap();
        assert_eq!(control, Control::PlayPause);
    }
}
