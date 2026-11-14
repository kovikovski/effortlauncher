//! Мост к моду «плеер в игре» (папка `mod/` в корне репозитория): мод рисует плеер прямо в
//! Minecraft, а что играет, обложку и визуализатор берёт у лаунчера — тот уже умеет MPRIS
//! (Linux) и SMTC (Windows), и мод не повторяет это на Java под каждую ОС.
//!
//! Как устроено. На первом запуске игры с плеером лаунчер поднимает TCP-сервер только на
//! `127.0.0.1` со случайным портом и случайным токеном ([`get`]) и передаёт их игре
//! свойствами Java ([`Bridge::jvm_args`]). Мод подключается и первой строкой шлёт токен —
//! без него соединение закрывается: чужая программа на компьютере плеером не порулит.
//!
//! Дальше — строки JSON в обе стороны (протокол [`PROTOCOL`]):
//! - лаунчер → мод: `hello`; `state` (что играет и громкость) четыре раза в секунду; `art`
//!   (байты обложки в base64 как есть — PNG, JPEG, WebP; разбирает мод), когда она сменилась;
//!   `bars` (уровни полосок 0–100, сначала левый канал), пока мод просит визуализатор;
//! - мод → лаунчер: `control` (⏯ ⏭ ⏮), `volume`, `mute`, `visualizer` (сколько полосок на
//!   канал; 0 — не нужен).

use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::time::Duration;

use base64::Engine;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OnceCell, mpsc};

use crate::error::Result;
use crate::media::visualizer::Visualizer;
use crate::media::{self, Control};
use crate::net;

/// Версия протокола: мод сверяет её из `hello` и не путается, если лаунчер новее.
pub const PROTOCOL: u32 = 1;
/// Как часто спрашивать плеер системы: прогресс трека на глаз движется плавно.
const POLL: Duration = Duration::from_millis(250);
/// Сколько мод может думать над токеном.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(5);
/// Длиннее строки от мода не бывает — это не мод.
const MAX_LINE: usize = 4096;
/// Визуализатор считает 60 кадров в секунду, моду хватает каждого второго.
const BARS_EVERY_NTH_FRAME: u32 = 2;
/// Очередь сообщений моду: не успевает читать — лишние кадры полосок отбрасываются.
const QUEUE: usize = 32;

pub struct Bridge {
    port: u16,
    token: String,
}

static BRIDGE: OnceCell<Bridge> = OnceCell::const_new();

/// Мост на всё время работы лаунчера: поднимается при первом запуске игры с плеером, дальше
/// тот же — к нему подключаются все запущенные сборки. Звать изнутри tokio.
pub async fn get() -> Result<&'static Bridge> {
    BRIDGE
        .get_or_try_init(|| async {
            let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
            let port = listener.local_addr()?.port();
            let token = new_token();
            tokio::spawn(accept(listener, token.clone()));
            Ok(Bridge { port, token })
        })
        .await
}

impl Bridge {
    /// Свойства Java для игры: где мост и с каким токеном в него стучаться.
    pub fn jvm_args(&self) -> Vec<String> {
        vec![
            format!("-Deffortlauncher.bridge.port={}", self.port),
            format!("-Deffortlauncher.bridge.token={}", self.token),
        ]
    }
}

/// 128 случайных бит: `RandomState` каждый раз берёт новый ключ от ОС — отдельный крейт со
/// случайными числами ради одного токена не нужен.
fn new_token() -> String {
    let part = || RandomState::new().hash_one(0u8);
    format!("{:016x}{:016x}", part(), part())
}

async fn accept(listener: TcpListener, token: String) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(connection(stream, token.clone()));
            }
            Err(err) => {
                eprintln!("мост плеера: не принять соединение: {err}");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

/// Команда от мода.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Command {
    Control { control: Control },
    Volume { level: f32 },
    Mute { muted: bool },
    Visualizer { bars: usize },
}

async fn connection(stream: TcpStream, token: String) {
    let _ = stream.set_nodelay(true);
    let (read, mut write) = stream.into_split();
    let mut lines = BufReader::new(read).lines();

    let first = tokio::time::timeout(HANDSHAKE_TIMEOUT, lines.next_line()).await;
    let authorized = matches!(&first, Ok(Ok(Some(line))) if same(line.trim(), &token));
    if !authorized {
        return;
    }

    let (tx, mut rx) = mpsc::channel::<String>(QUEUE);
    let writer = tokio::spawn(async move {
        while let Some(mut message) = rx.recv().await {
            message.push('\n');
            if write.write_all(message.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let send = |value: Value| {
        let tx = tx.clone();
        async move { tx.send(value.to_string()).await.is_ok() }
    };

    send(json!({
        "type": "hello",
        "protocol": PROTOCOL,
        "launcher": env!("CARGO_PKG_VERSION"),
    }))
    .await;

    // Свой визуализатор на соединение — не тот, что у окна лаунчера: иначе окно и игра
    // выключали бы его друг у друга.
    let visualizer = Visualizer::default();
    let mut visualizer_session: Option<u64> = None;
    let client = net::http_client().ok();
    let mut art_key: Option<String> = None;
    let mut poll = tokio::time::interval(POLL);

    loop {
        tokio::select! {
            _ = poll.tick() => {
                let playing = media::now_playing().await.ok().flatten();
                let volume = media::volume().await.ok().flatten();
                let key = playing.as_ref().and_then(|now| now.art_key.clone());
                if !send(json!({"type": "state", "nowPlaying": playing, "volume": volume})).await {
                    break;
                }
                if key != art_key {
                    art_key = key;
                    let bytes = match (&art_key, &client) {
                        (Some(_), Some(client)) => media::art(client).await.ok().flatten(),
                        _ => None,
                    };
                    let data = bytes.map(|bytes| base64::engine::general_purpose::STANDARD.encode(bytes));
                    if !send(json!({"type": "art", "key": art_key, "data": data})).await {
                        break;
                    }
                }
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else { break };
                if line.len() > MAX_LINE {
                    break;
                }
                match serde_json::from_str::<Command>(&line) {
                    Ok(command) => {
                        run(command, &visualizer, &mut visualizer_session, &tx).await;
                    }
                    Err(err) => eprintln!("мост плеера: непонятная команда от мода: {err}"),
                }
            }
        }
    }

    if let Some(id) = visualizer_session {
        visualizer.stop(id);
    }
    writer.abort();
}

async fn run(
    command: Command,
    visualizer: &Visualizer,
    session: &mut Option<u64>,
    tx: &mpsc::Sender<String>,
) {
    let result = match command {
        Command::Control { control } => media::control(control).await,
        Command::Volume { level } => media::set_volume(level.clamp(0.0, 1.0)).await,
        Command::Mute { muted } => media::set_muted(muted).await,
        Command::Visualizer { bars } => {
            if let Some(id) = session.take() {
                visualizer.stop(id);
            }
            if bars == 0 {
                return;
            }
            let visualizer = visualizer.clone();
            let tx = tx.clone();
            let mut frame = 0u32;
            // Звук открывается до пары секунд — не в общем потоке.
            let started = tokio::task::spawn_blocking(move || {
                visualizer.start(bars, move |levels| {
                    frame = frame.wrapping_add(1);
                    if !frame.is_multiple_of(BARS_EVERY_NTH_FRAME) {
                        return !tx.is_closed();
                    }
                    let message = json!({"type": "bars", "levels": levels}).to_string();
                    // Очередь полна — этот кадр просто пропускаем; закрыта — мод ушёл.
                    !matches!(
                        tx.try_send(message),
                        Err(mpsc::error::TrySendError::Closed(_))
                    )
                })
            })
            .await;
            match started {
                Ok(Ok(id)) => {
                    *session = Some(id);
                    Ok(())
                }
                Ok(Err(err)) => Err(err),
                Err(err) => Err(crate::error::AppError::Invalid(err.to_string())),
            }
        }
    };
    if let Err(err) = result {
        eprintln!("мост плеера: {err}");
    }
}

/// Сравнение токена без раннего выхода — по времени ответа его не подобрать.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_and_different() {
        let (a, b) = (new_token(), new_token());
        assert_eq!(a.len(), 32);
        assert_ne!(a, b);
        assert!(same(&a, &a.clone()) && !same(&a, &b) && !same(&a, "x"));
    }

    #[test]
    fn mod_commands_are_read() {
        let read = |text: &str| serde_json::from_str::<Command>(text).unwrap();
        assert_eq!(
            read(r#"{"type": "control", "control": "playPause"}"#),
            Command::Control {
                control: Control::PlayPause
            }
        );
        assert_eq!(
            read(r#"{"type": "volume", "level": 0.5}"#),
            Command::Volume { level: 0.5 }
        );
        assert_eq!(
            read(r#"{"type": "visualizer", "bars": 0}"#),
            Command::Visualizer { bars: 0 }
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_the_right_token_gets_in() {
        let bridge = get().await.unwrap();
        let args = bridge.jvm_args();
        assert!(args[0].starts_with("-Deffortlauncher.bridge.port="));

        // Чужой токен — соединение закрывают, ничего не прислав.
        let stream = TcpStream::connect(("127.0.0.1", bridge.port))
            .await
            .unwrap();
        let (read, mut write) = stream.into_split();
        write.write_all(b"wrong\n").await.unwrap();
        let mut lines = BufReader::new(read).lines();
        assert_eq!(lines.next_line().await.unwrap(), None);

        // Свой — первым приходит hello с версией протокола, потом состояние.
        let stream = TcpStream::connect(("127.0.0.1", bridge.port))
            .await
            .unwrap();
        let (read, mut write) = stream.into_split();
        write
            .write_all(format!("{}\n", bridge.token).as_bytes())
            .await
            .unwrap();
        let mut lines = BufReader::new(read).lines();
        let hello: Value =
            serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(hello["type"], "hello");
        assert_eq!(hello["protocol"], PROTOCOL);
        let state: Value =
            serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(state["type"], "state");
    }
}
