//! Linux: MPRIS. Каждый плеер регистрируется на сессионной шине D-Bus под именем
//! `org.mpris.MediaPlayer2.<плеер>` и отвечает на одни и те же вопросы и команды:
//! что играет (`Metadata`), играет ли (`PlaybackStatus`), где сейчас (`Position`),
//! `PlayPause` / `Next` / `Previous`.

use std::collections::HashMap;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use tokio::sync::OnceCell;
use zbus::proxy::{Builder, CacheProperties};
use zbus::{Connection, OwnedVariant, Proxy, Variant};

use super::{Control, MAX_ART_BYTES, NowPlaying, art_key, file_url_path, micros_to_ms};
use crate::error::{AppError, Result};
use crate::net;

const PREFIX: &str = "org.mpris.MediaPlayer2.";
const PATH: &str = "/org/mpris/MediaPlayer2";
const ROOT_INTERFACE: &str = "org.mpris.MediaPlayer2";
const PLAYER_INTERFACE: &str = "org.mpris.MediaPlayer2.Player";

/// Соединение с шиной — одно на всё время работы: интерфейс спрашивает раз в секунду.
static BUS: OnceCell<Connection> = OnceCell::const_new();

async fn bus() -> Result<&'static Connection> {
    BUS.get_or_try_init(|| async { Connection::session().await.map_err(media_error) })
        .await
}

fn media_error(err: zbus::Error) -> AppError {
    AppError::Media(err.to_string())
}

/// Без кэша свойств: иначе каждый прокси подписывался бы на изменения, а мы и так
/// спрашиваем заново при каждом опросе.
async fn proxy(name: &str, interface: &'static str) -> Result<Proxy<'static>> {
    Builder::<Proxy>::new(bus().await?)
        .destination(name.to_owned())
        .path(PATH)
        .interface(interface)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(media_error)
}

/// Плеер, который сейчас показывать: играющий важнее стоящего на паузе, остановленные
/// не в счёт. Плеер, который не ответил, просто пропускаем.
async fn active() -> Result<Option<(String, Proxy<'static>, bool)>> {
    let dbus = zbus::fdo::DBusProxy::new(bus().await?)
        .await
        .map_err(media_error)?;
    let names = dbus
        .list_names()
        .await
        .map_err(|err| AppError::Media(err.to_string()))?;

    let mut paused = None;
    for name in names.iter().map(ToString::to_string) {
        if !name.starts_with(PREFIX) {
            continue;
        }
        let Ok(player) = proxy(&name, PLAYER_INTERFACE).await else {
            continue;
        };
        let Ok(status) = player.get_property::<String>("PlaybackStatus").await else {
            continue;
        };
        match status.as_str() {
            "Playing" => return Ok(Some((name, player, true))),
            "Paused" if paused.is_none() => paused = Some((name, player, false)),
            _ => {}
        }
    }
    Ok(paused)
}

pub async fn now_playing() -> Result<Option<NowPlaying>> {
    let Some((name, player, playing)) = active().await? else {
        return Ok(None);
    };
    let metadata = metadata(&player).await;
    let field = |key: &str| metadata.get(key).and_then(|value| text(value));

    Ok(Some(NowPlaying {
        player: identity(&name).await,
        title: field("xesam:title").unwrap_or_default(),
        artist: field("xesam:artist").unwrap_or_default(),
        playing,
        // Не все плееры знают позицию: тогда D-Bus вернёт ошибку — значит, позиции нет.
        position_ms: player
            .get_property::<i64>("Position")
            .await
            .ok()
            .and_then(micros_to_ms),
        length_ms: metadata
            .get("mpris:length")
            .and_then(|value| number(value))
            .and_then(micros_to_ms),
        art_key: field("mpris:artUrl").map(|url| art_key(&url)),
    }))
}

pub async fn control(control: Control) -> Result<()> {
    let Some((_, player, _)) = active().await? else {
        return Ok(());
    };
    let method = match control {
        Control::PlayPause => "PlayPause",
        Control::Next => "Next",
        Control::Previous => "Previous",
    };
    player.call_method(method, &()).await.map_err(media_error)?;
    Ok(())
}

/// Обложка: плееры дают ссылку — на файл (`file://`) или в интернет (Spotify — `https://`).
pub async fn art(client: &reqwest::Client) -> Result<Option<Vec<u8>>> {
    let Some((_, player, _)) = active().await? else {
        return Ok(None);
    };
    let Some(url) = metadata(&player)
        .await
        .get("mpris:artUrl")
        .and_then(|value| text(value))
    else {
        return Ok(None);
    };

    if let Some(path) = file_url_path(&url) {
        let path = PathBuf::from(std::ffi::OsString::from_vec(path));
        // Сначала размер: читать в память гигантский «файл обложки» незачем.
        if tokio::fs::metadata(&path).await?.len() > MAX_ART_BYTES as u64 {
            return Ok(None);
        }
        return Ok(Some(tokio::fs::read(&path).await?));
    }
    if url.starts_with("https://") || url.starts_with("http://") {
        return Ok(Some(net::fetch_bytes(client, &url).await?));
    }
    Ok(None)
}

async fn metadata(player: &Proxy<'_>) -> HashMap<String, OwnedVariant> {
    player.get_property("Metadata").await.unwrap_or_default()
}

/// Человеческое имя плеера («Spotify», «Mozilla Firefox»), а если плеер его не сообщает —
/// часть имени на шине: `org.mpris.MediaPlayer2.firefox.instance_1_23` → «firefox».
async fn identity(name: &str) -> String {
    if let Ok(root) = proxy(name, ROOT_INTERFACE).await
        && let Ok(identity) = root.get_property::<String>("Identity").await
        && !identity.is_empty()
    {
        return identity;
    }
    let short = name.trim_start_matches(PREFIX);
    short.split('.').next().unwrap_or(short).to_string()
}

/// Текст из значения метаданных. Исполнителей MPRIS отдаёт списком — склеиваем через запятую.
fn text(value: &Variant<'_>) -> Option<String> {
    match value {
        Variant::Str(text) => Some(text.to_string()).filter(|text| !text.is_empty()),
        Variant::Array(items) => {
            let parts: Vec<String> = items.inner().iter().filter_map(text).collect();
            (!parts.is_empty()).then(|| parts.join(", "))
        }
        Variant::Variant(inner) => text(inner),
        _ => None,
    }
}

/// Целое из значения метаданных: длину трека разные плееры шлют то знаковым, то нет.
fn number(value: &Variant<'_>) -> Option<i64> {
    match value {
        Variant::I64(number) => Some(*number),
        Variant::U64(number) => i64::try_from(*number).ok(),
        Variant::I32(number) => Some(i64::from(*number)),
        Variant::U32(number) => Some(i64::from(*number)),
        Variant::Variant(inner) => number(inner),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Проверка на настоящей сессионной шине: тест сам регистрирует фальшивый плеер.
    //! В CI шины нет, поэтому тест помечен `ignore`:
    //! `cargo test -- --ignored fake_mpris_player`.

    use std::sync::{Arc, Mutex};

    use zbus::interface;

    use super::*;

    #[derive(Default)]
    struct Calls(Arc<Mutex<Vec<&'static str>>>);

    struct FakePlayer {
        calls: Arc<Mutex<Vec<&'static str>>>,
    }

    #[interface(name = "org.mpris.MediaPlayer2.Player")]
    impl FakePlayer {
        #[zbus(property)]
        fn playback_status(&self) -> String {
            "Playing".to_string()
        }

        #[zbus(property)]
        fn metadata(&self) -> HashMap<String, OwnedVariant> {
            HashMap::from([
                ("xesam:title".to_string(), string("Тестовый трек")),
                (
                    "xesam:artist".to_string(),
                    owned(Variant::from(vec!["Один", "Второй"])),
                ),
                (
                    "mpris:length".to_string(),
                    OwnedVariant::from(180_000_000i64),
                ),
                (
                    "mpris:artUrl".to_string(),
                    string("file:///nonexistent/cover.png"),
                ),
            ])
        }

        #[zbus(property)]
        fn position(&self) -> i64 {
            42_000_000
        }

        fn play_pause(&self) {
            self.calls.lock().unwrap().push("PlayPause");
        }

        fn next(&self) {
            self.calls.lock().unwrap().push("Next");
        }
    }

    fn owned(value: Variant<'_>) -> OwnedVariant {
        OwnedVariant::try_from(value).unwrap()
    }

    fn string(text: &str) -> OwnedVariant {
        owned(Variant::Str(zbus::Str::from(text)))
    }

    struct FakeRoot;

    #[interface(name = "org.mpris.MediaPlayer2")]
    impl FakeRoot {
        #[zbus(property)]
        fn identity(&self) -> String {
            "Фальшивый плеер".to_string()
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "нужна сессионная шина D-Bus"]
    async fn fake_mpris_player() {
        let calls = Calls::default();
        let _server = zbus::connection::Builder::session()
            .name("org.mpris.MediaPlayer2.effortlauncher_test")
            .serve_at(
                PATH,
                FakePlayer {
                    calls: Arc::clone(&calls.0),
                },
            )
            .serve_at(PATH, FakeRoot)
            .build()
            .await
            .unwrap();

        // Если в системе что-то играет по-настоящему, «активным» может оказаться оно.
        // Тогда проверяем хотя бы то, что чтение не падает.
        let now = now_playing().await.unwrap().expect("плеер должен найтись");
        if now.player == "Фальшивый плеер" {
            assert_eq!(now.title, "Тестовый трек");
            assert_eq!(now.artist, "Один, Второй");
            assert!(now.playing);
            assert_eq!(now.position_ms, Some(42_000));
            assert_eq!(now.length_ms, Some(180_000));
            assert!(now.art_key.is_some());

            control(Control::Next).await.unwrap();
            control(Control::PlayPause).await.unwrap();
            assert_eq!(*calls.0.lock().unwrap(), ["Next", "PlayPause"]);
        } else {
            eprintln!("сейчас играет настоящий плеер: {}", now.player);
        }

        // Если держать плеер подольше, его видно в запущенном лаунчере.
        if let Some(seconds) = std::env::var("EFFORTLAUNCHER_FAKE_PLAYER_SECS")
            .ok()
            .and_then(|value| value.parse().ok())
        {
            tokio::time::sleep(std::time::Duration::from_secs(seconds)).await;
        }
    }
}
