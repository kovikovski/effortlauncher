//! «Играть вместе»: своя сеть между лаунчерами, без Radmin и прав администратора.
//!
//! Хост создаёт комнату и получает код. Друг вводит его у себя, и лаунчеры соединяются через
//! iroh (QUIC): напрямую, если пускают роутеры, иначе через релей. По соединению ходит только
//! один порт хоста — открытый для сети мир Minecraft. Остальной компьютер друзьям не виден.
//!
//! ```text
//! Minecraft друга → 127.0.0.1:25585 → лаунчер друга ⇢ QUIC ⇢ лаунчер хоста → 127.0.0.1:<мир>
//! ```
//!
//! Из кода выводится ключ хоста, поэтому отдельный сервер с комнатами не нужен. Код знают
//! только участники: у кого он есть, тот и может войти.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use iroh::endpoint::{Connection, QuicTransportConfig, RecvStream, SendStream, VarInt, presets};
use iroh::{Endpoint, EndpointAddr, EndpointId, SecretKey, Watcher};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Mutex, watch};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::{MissedTickBehavior, interval, sleep, timeout};

use crate::error::{AppError, Result};
use crate::instances::{Instance, Loader};
use crate::launch::{Event, Status};

pub const STATE_EVENT: &str = "room-state";

const ALPN: &[u8] = b"effortlauncher/room/1";
/// Без похожих друг на друга 0/O и 1/I: код диктуют голосом.
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
/// 16 знаков по 5 бит — 80 бит, перебором не подобрать.
const CODE_LEN: usize = 16;
/// Постоянный порт удобнее: адрес, записанный в Minecraft, подойдёт и завтра.
const GUEST_PORT: u16 = 25585;
const MAX_GUESTS: usize = 16;
const MAX_MESSAGE: usize = 16 * 1024;
const GAME_STREAM: u8 = b'G';
const HANDSHAKE: Duration = Duration::from_secs(15);
const TICK: Duration = Duration::from_secs(2);
/// Сколько данных может быть в пути. Публичный релей пропускает около 45 КБ/с: без предела
/// очередь перед ним росла до 10 секунд задержки. На прямой связи хватает и на быстрый канал.
const RELAY_WINDOW: VarInt = VarInt::from_u32(24 * 1024);
const DIRECT_WINDOW: VarInt = VarInt::from_u32(4 * 1024 * 1024);

const CLOSE_DENIED: u32 = 1;
const CLOSE_ENDED: u32 = 2;
const CLOSE_FULL: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Host,
    Guest,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    #[default]
    Connecting,
    Online,
    /// Хоста нет в сети (или в комнате нет места) — гость пробует снова сам.
    Waiting,
    Full,
}

/// Во что играет хост: друг сверяет версию и ядро до входа, а не по ошибке в игре.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Game {
    pub name: String,
    pub mc_version: String,
    pub loader: Loader,
}

impl From<&Instance> for Game {
    fn from(instance: &Instance) -> Self {
        Self {
            name: instance.name.clone(),
            mc_version: instance.mc_version.clone(),
            loader: instance.loader.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Peer {
    id: u64,
    nick: String,
    latency_ms: Option<u64>,
    /// Через релей, а не напрямую: задержка больше.
    relay: bool,
}

/// То, что видит интерфейс.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomState {
    /// `None` — не в комнате.
    role: Option<Role>,
    code: String,
    link: Link,
    game: Option<Game>,
    /// Мир хоста открыт для сети, можно заходить.
    world: bool,
    /// Гостю — адрес для Minecraft.
    address: Option<String>,
    /// Хосту — гости со связью. Гостю — хост первым, остальные без связи.
    peers: Vec<Peer>,
}

#[derive(Serialize, Deserialize)]
struct Hello {
    token: String,
    nick: String,
}

/// Хост → гостю: сразу после приветствия и при каждом изменении.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Info {
    host: String,
    game: Option<Game>,
    world: bool,
    guests: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct World {
    instance: String,
    port: u16,
    game: Game,
}

struct Active {
    endpoint: Endpoint,
    task: JoinHandle<()>,
}

/// Одна комната на лаунчер. Клоны смотрят на одно и то же состояние.
#[derive(Clone)]
pub struct Rooms {
    active: Arc<Mutex<Option<Active>>>,
    state: Arc<watch::Sender<RoomState>>,
    world: Arc<watch::Sender<Option<World>>>,
}

impl Default for Rooms {
    fn default() -> Self {
        Self {
            active: Arc::default(),
            state: Arc::new(watch::Sender::default()),
            world: Arc::new(watch::Sender::default()),
        }
    }
}

impl Rooms {
    pub fn state(&self) -> RoomState {
        self.state.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<RoomState> {
        self.state.subscribe()
    }

    /// Создаёт комнату. `code` — открыть прежнюю, чтобы друзьям не слать код заново.
    pub async fn create(&self, code: Option<&str>, nick: &str, game: Game) -> Result<()> {
        let code = match code {
            Some(code) => Code::parse(code)?,
            None => Code::generate(),
        };
        self.host(code, nick, game, Net::Internet).await
    }

    pub async fn join(&self, code: &str, nick: &str) -> Result<()> {
        let code = Code::parse(code)?;
        let host = EndpointAddr::from(code.host_id());
        self.guest(code, host, nick, Net::Internet).await
    }

    pub async fn leave(&self) {
        let mut active = self.active.lock().await;
        self.stop(&mut active).await;
    }

    /// Адрес мира друга для запуска игры — если туда сейчас можно зайти.
    pub fn game_address(&self) -> Option<SocketAddrV4> {
        let state = self.state.borrow();
        if state.role != Some(Role::Guest) || state.link != Link::Online || !state.world {
            return None;
        }
        state.address.as_ref()?.parse().ok()
    }

    /// Следит за игрой, запущенной из лаунчера: порт мира она сама пишет в лог.
    pub fn follow(&self, game: &Game, event: &Event) {
        match event {
            Event::Output(line) => match world_change(&line.line) {
                Some(WorldChange::Opened(port)) => {
                    self.world.send_replace(Some(World {
                        instance: line.instance_id.clone(),
                        port,
                        game: game.clone(),
                    }));
                }
                Some(WorldChange::Closed) => self.close_world(&line.instance_id),
                None => {}
            },
            Event::Status(event) => {
                if matches!(event.status, Status::Exited { .. } | Status::Lost { .. }) {
                    self.close_world(&event.instance_id);
                }
            }
            Event::Crash(_) => {}
        }
    }

    fn close_world(&self, instance: &str) {
        self.world.send_if_modified(|world| {
            let ours = world.as_ref().is_some_and(|w| w.instance == instance);
            if ours {
                *world = None;
            }
            ours
        });
    }

    async fn stop(&self, active: &mut Option<Active>) {
        if let Some(room) = active.take() {
            // Сначала попрощаться: друзья сразу увидят, что комната закрыта.
            let _ = timeout(Duration::from_secs(2), room.endpoint.close()).await;
            room.task.abort();
            let _ = room.task.await;
        }
        self.state.send_replace(RoomState::default());
    }

    async fn host(&self, code: Code, nick: &str, game: Game, net: Net) -> Result<()> {
        let mut active = self.active.lock().await;
        self.stop(&mut active).await;
        let endpoint = bind(Some(code.host_key()), net).await?;
        let host = Host {
            endpoint: endpoint.clone(),
            token: code.token(),
            nick: clean_nick(nick),
            game,
            state: Arc::clone(&self.state),
            world: Arc::clone(&self.world),
            next_id: Arc::default(),
        };
        self.state.send_replace(RoomState {
            role: Some(Role::Host),
            code: code.to_string(),
            ..RoomState::default()
        });
        host.refresh_world();
        *active = Some(Active {
            endpoint,
            task: tokio::spawn(host.run()),
        });
        Ok(())
    }

    async fn guest(&self, code: Code, host: EndpointAddr, nick: &str, net: Net) -> Result<()> {
        let mut active = self.active.lock().await;
        // Своя же комната: лаунчер соединялся бы сам с собой.
        if self.state.borrow().role == Some(Role::Host)
            && self.state.borrow().code == code.to_string()
        {
            return Err(AppError::RoomOwn);
        }
        self.stop(&mut active).await;
        // Только 127.0.0.1: соседи по Wi-Fi в мир друга не попадут.
        let listener = match TcpListener::bind((Ipv4Addr::LOCALHOST, GUEST_PORT)).await {
            Ok(listener) => listener,
            Err(_) => TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?,
        };
        let address = listener.local_addr()?.to_string();
        let endpoint = bind(None, net).await?;
        self.state.send_replace(RoomState {
            role: Some(Role::Guest),
            code: code.to_string(),
            address: Some(address),
            ..RoomState::default()
        });
        let guest = Guest {
            endpoint: endpoint.clone(),
            host,
            hello: Hello {
                token: code.token(),
                nick: clean_nick(nick),
            },
            listener,
            state: Arc::clone(&self.state),
        };
        *active = Some(Active {
            endpoint,
            task: tokio::spawn(guest.run()),
        });
        Ok(())
    }
}

/// Как соединяться. В тестах — без интернета или, наоборот, только через релей.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Net {
    Internet,
    #[cfg(test)]
    Local,
    #[cfg(test)]
    RelayOnly,
}

async fn bind(key: Option<SecretKey>, net: Net) -> Result<Endpoint> {
    let builder = match net {
        Net::Internet => Endpoint::builder(presets::N0),
        #[cfg(test)]
        Net::Local => {
            Endpoint::builder(presets::Minimal).relay_mode(iroh::endpoint::RelayMode::Disabled)
        }
        #[cfg(test)]
        Net::RelayOnly => Endpoint::builder(presets::N0).clear_ip_transports(),
    };
    let builder = match key {
        Some(key) => builder.secret_key(key).alpns(vec![ALPN.to_vec()]),
        None => builder,
    };
    // Связь всегда начинается через релей, окно расширяет `Pace`.
    let transport = QuicTransportConfig::builder()
        .receive_window(RELAY_WINDOW)
        .build();
    builder
        .transport_config(transport)
        .bind()
        .await
        .map_err(network)
}

fn network(err: impl std::fmt::Display) -> AppError {
    AppError::Network(err.to_string())
}

/// Код комнаты: `K7QX-9MPA-2RTC-WD4H`.
#[derive(Clone, PartialEq, Eq)]
struct Code([u8; CODE_LEN]);

impl Code {
    fn generate() -> Self {
        let random = SecretKey::generate().to_bytes();
        // 32 знака в алфавите — ровно 5 бит, перекоса в сторону части знаков нет.
        Self(std::array::from_fn(|i| {
            ALPHABET[usize::from(random[i] % 32)]
        }))
    }

    /// Принимает код как угодно: строчными, без дефисов, с пробелами по краям.
    fn parse(text: &str) -> Result<Self> {
        let chars: Vec<u8> = text
            .trim()
            .bytes()
            .filter(|b| !matches!(b, b'-' | b' '))
            .map(|b| b.to_ascii_uppercase())
            .collect();
        match <[u8; CODE_LEN]>::try_from(chars) {
            Ok(code) if code.iter().all(|b| ALPHABET.contains(b)) => Ok(Self(code)),
            _ => Err(AppError::RoomCode),
        }
    }

    fn derive(&self, purpose: &str) -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"effortlauncher room 1\0");
        hash.update(purpose.as_bytes());
        hash.update(b"\0");
        hash.update(self.0);
        hash.finalize().into()
    }

    /// Ключ хоста знает каждый, у кого есть код. Это осознанно: так код короткий и сервер
    /// комнат не нужен, а чужой без кода не может ни войти, ни выдать себя за хоста.
    fn host_key(&self) -> SecretKey {
        SecretKey::from_bytes(&self.derive("host key"))
    }

    fn host_id(&self) -> EndpointId {
        self.host_key().public()
    }

    /// Адрес хоста виден в службе поиска, поэтому гость отдельно доказывает, что знает код.
    fn token(&self) -> String {
        self.derive("guest token")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for (i, part) in self.0.chunks(4).enumerate() {
            if i > 0 {
                f.write_str("-")?;
            }
            f.write_str(&String::from_utf8_lossy(part))?;
        }
        Ok(())
    }
}

fn clean_nick(nick: &str) -> String {
    let nick: String = nick.chars().filter(|c| !c.is_control()).take(32).collect();
    if nick.trim().is_empty() {
        "Player".to_string()
    } else {
        nick
    }
}

fn same(a: &str, b: &str) -> bool {
    // Без раннего выхода: по времени ответа токен не подобрать.
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

#[derive(Debug, PartialEq, Eq)]
enum WorldChange {
    Opened(u16),
    Closed,
}

/// Строка лога «мир открыт для сети» или «мир закрыт».
///
/// Сообщение сверяется целиком, сразу после заголовка строки: чат тоже попадает в лог, и друг
/// не должен суметь фразой «Started serving on 22» направить комнату на чужой порт.
fn world_change(line: &str) -> Option<WorldChange> {
    let mut rest = line;
    let mut info = false;
    // Заголовок — группы в квадратных скобках: время, поток/уровень, иногда логгер.
    while let Some(group) = rest.strip_prefix('[') {
        let (head, tail) = group.split_once(']')?;
        info |= head.ends_with("/INFO");
        rest = tail.strip_prefix(' ').unwrap_or(tail);
        if tail.starts_with(": ") {
            break;
        }
    }
    let message = rest.strip_prefix(": ").filter(|_| info)?;
    if message == "Stopping server" {
        return Some(WorldChange::Closed);
    }
    let port = message
        .strip_prefix("Started serving on ")
        .or_else(|| message.strip_prefix("Started on "))?;
    let port: u16 = port.parse().ok()?;
    (port >= 1024).then_some(WorldChange::Opened(port))
}

async fn write_message(stream: &mut SendStream, message: &impl Serialize) -> Result<()> {
    let bytes = serde_json::to_vec(message)?;
    let len = u32::try_from(bytes.len()).map_err(network)?;
    stream.write_u32(len).await?;
    AsyncWriteExt::write_all(stream, &bytes).await?;
    stream.flush().await?;
    Ok(())
}

async fn read_message<T: DeserializeOwned>(stream: &mut RecvStream) -> Result<T> {
    let len = stream.read_u32().await? as usize;
    if len > MAX_MESSAGE {
        return Err(network("message too long"));
    }
    let mut bytes = vec![0; len];
    AsyncReadExt::read_exact(stream, &mut bytes).await?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Перекачивает одно подключение Minecraft в обе стороны, пока его не закроют.
async fn tunnel(mut game: TcpStream, send: SendStream, recv: RecvStream) {
    // Игра шлёт мелкие пакеты; склеивать их — добавлять задержку.
    let _ = game.set_nodelay(true);
    let mut stream = tokio::io::join(recv, send);
    let _ = tokio::io::copy_bidirectional(&mut game, &mut stream).await;
}

/// Задержка и вид связи по маршруту, который сейчас выбран.
fn quality(conn: &Connection) -> (Option<u64>, bool) {
    let paths = conn.paths();
    match paths.iter().find(|path| path.is_selected()) {
        Some(path) => (u64::try_from(path.rtt().as_millis()).ok(), path.is_relay()),
        None => (None, false),
    }
}

/// Подбирает окно приёма под маршрут: он меняется прямо во время игры.
#[derive(Default)]
struct Pace {
    direct: bool,
}

impl Pace {
    fn follow(&mut self, conn: &Connection, direct: bool) {
        if direct != self.direct {
            self.direct = direct;
            conn.set_receive_window(if direct { DIRECT_WINDOW } else { RELAY_WINDOW });
        }
    }
}

#[derive(Clone)]
struct Host {
    endpoint: Endpoint,
    token: String,
    nick: String,
    /// Сборка, выбранная при создании. Открытый мир важнее: он мог быть в другой.
    game: Game,
    state: Arc<watch::Sender<RoomState>>,
    world: Arc<watch::Sender<Option<World>>>,
    next_id: Arc<AtomicU64>,
}

impl Host {
    async fn run(self) {
        let mut world = self.world.subscribe();
        let mut relay = self.endpoint.home_relay_status();
        let mut tick = interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut guests = JoinSet::new();
        loop {
            tokio::select! {
                incoming = self.endpoint.accept() => {
                    let Some(incoming) = incoming else { break };
                    let host = self.clone();
                    guests.spawn(async move {
                        if let Ok(Ok(conn)) = timeout(HANDSHAKE, incoming).await {
                            host.serve(conn).await;
                        }
                    });
                }
                Ok(()) = world.changed() => self.refresh_world(),
                Some(_) = guests.join_next() => {}
                _ = tick.tick() => {
                    let online = relay.get().iter().any(|r| r.is_connected());
                    let link = if online { Link::Online } else { Link::Connecting };
                    self.update(|state| state.link = link);
                }
            }
        }
    }

    fn update(&self, change: impl FnOnce(&mut RoomState)) {
        update(&self.state, change);
    }

    fn refresh_world(&self) {
        let world = self.world.borrow().clone();
        self.update(|state| {
            state.world = world.is_some();
            state.game = Some(world.map_or_else(|| self.game.clone(), |w| w.game));
        });
    }

    fn info(&self) -> Info {
        let state = self.state.borrow();
        Info {
            host: self.nick.clone(),
            game: state.game.clone(),
            world: state.world,
            guests: state.peers.iter().map(|p| p.nick.clone()).collect(),
        }
    }

    async fn serve(&self, conn: Connection) {
        let greeting = timeout(HANDSHAKE, async {
            let (send, mut recv) = conn.accept_bi().await.map_err(network)?;
            Ok::<_, AppError>((send, read_message::<Hello>(&mut recv).await?, recv))
        });
        // `_recv` держим: закрытый поток гость принял бы за конец комнаты.
        let Ok(Ok((mut send, hello, _recv))) = greeting.await else {
            conn.close(CLOSE_DENIED.into(), b"hello");
            return;
        };
        if !same(&hello.token, &self.token) {
            conn.close(CLOSE_DENIED.into(), b"token");
            return;
        }
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut joined = false;
        self.update(|state| {
            joined = state.peers.len() < MAX_GUESTS;
            if joined {
                state.peers.push(Peer {
                    id,
                    nick: clean_nick(&hello.nick),
                    latency_ms: None,
                    relay: false,
                });
            }
        });
        if !joined {
            conn.close(CLOSE_FULL.into(), b"full");
            return;
        }
        // Уйдёт из списка, чем бы ни кончилось соединение.
        let _guard = PeerGuard {
            state: Arc::clone(&self.state),
            id,
        };

        let mut changes = self.state.subscribe();
        let mut sent = None;
        let mut tick = interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut games = JoinSet::new();
        let mut pace = Pace::default();
        loop {
            let info = self.info();
            if sent.as_ref() != Some(&info) {
                if write_message(&mut send, &info).await.is_err() {
                    break;
                }
                sent = Some(info);
            }
            tokio::select! {
                changed = changes.changed() => if changed.is_err() { break },
                stream = conn.accept_bi() => {
                    let Ok((send, recv)) = stream else { break };
                    let port = self.world.borrow().as_ref().map(|w| w.port);
                    games.spawn(serve_game(port, send, recv));
                }
                Some(_) = games.join_next() => {}
                _ = tick.tick() => {
                    let (latency_ms, relay) = quality(&conn);
                    pace.follow(&conn, latency_ms.is_some() && !relay);
                    self.update(|state| {
                        if let Some(peer) = state.peers.iter_mut().find(|p| p.id == id) {
                            peer.latency_ms = latency_ms;
                            peer.relay = relay;
                        }
                    });
                }
            }
        }
        conn.close(CLOSE_ENDED.into(), b"end");
    }
}

/// Порт выбирает хост, а не гость: попросить другой порт компьютера гость не может.
async fn serve_game(port: Option<u16>, send: SendStream, mut recv: RecvStream) {
    let header = timeout(HANDSHAKE, recv.read_u8()).await;
    if !matches!(header, Ok(Ok(GAME_STREAM))) {
        return;
    }
    let Some(port) = port else { return };
    if let Ok(game) = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await {
        tunnel(game, send, recv).await;
    }
}

struct PeerGuard {
    state: Arc<watch::Sender<RoomState>>,
    id: u64,
}

impl Drop for PeerGuard {
    fn drop(&mut self) {
        update(&self.state, |state| state.peers.retain(|p| p.id != self.id));
    }
}

/// Меняет состояние и будит слушателей, только если что-то правда изменилось.
fn update(state: &watch::Sender<RoomState>, change: impl FnOnce(&mut RoomState)) {
    state.send_if_modified(|state| {
        let before = state.clone();
        change(state);
        *state != before
    });
}

struct Guest {
    endpoint: Endpoint,
    host: EndpointAddr,
    hello: Hello,
    listener: TcpListener,
    state: Arc<watch::Sender<RoomState>>,
}

impl Guest {
    async fn run(self) {
        let mut attempt = 0_u32;
        loop {
            let link = match self.session().await {
                Ended::Full => Link::Full,
                Ended::Lost => {
                    attempt = 0;
                    Link::Connecting
                }
                Ended::Unreachable => Link::Waiting,
            };
            update(&self.state, |state| {
                state.link = link;
                state.world = false;
                state.peers.clear();
            });
            if self.endpoint.is_closed() {
                return;
            }
            attempt = (attempt + 1).min(4);
            let pause = sleep(Duration::from_secs(2 * u64::from(attempt)));
            tokio::pin!(pause);
            // Пока хоста нет, Minecraft сразу получает отказ, а не висит на «Подключение».
            loop {
                tokio::select! {
                    () = &mut pause => break,
                    _ = self.listener.accept() => {}
                }
            }
        }
    }

    async fn session(&self) -> Ended {
        let connect = async {
            let conn = self
                .endpoint
                .connect(self.host.clone(), ALPN)
                .await
                .map_err(network)?;
            let (mut send, mut recv) = conn.open_bi().await.map_err(network)?;
            write_message(&mut send, &self.hello).await?;
            Ok::<_, AppError>((conn, send, recv_first(&mut recv).await, recv))
        };
        // `_send` держим открытым всё соединение.
        let Ok(Ok((conn, _send, first, recv))) = timeout(HANDSHAKE, connect).await else {
            return Ended::Unreachable;
        };
        let Some(mut info) = first else {
            return ended(&conn, Ended::Unreachable).await;
        };
        // Читает отдельная задача: прервать чтение на середине сообщения нельзя.
        let (updates, mut inbox) = tokio::sync::mpsc::channel(8);
        let mut tasks = JoinSet::new();
        tasks.spawn(async move {
            let mut recv = recv;
            while let Ok(info) = read_message::<Info>(&mut recv).await {
                if updates.send(info).await.is_err() {
                    break;
                }
            }
        });
        let mut tick = interval(TICK);
        tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut pace = Pace::default();
        loop {
            self.show(&info, &conn, &mut pace);
            tokio::select! {
                next = inbox.recv() => match next {
                    Some(next) => info = next,
                    None => return ended(&conn, Ended::Lost).await,
                },
                game = self.listener.accept() => if let Ok((game, _)) = game {
                    let conn = conn.clone();
                    tasks.spawn(async move {
                        if let Ok((mut send, recv)) = conn.open_bi().await
                            && send.write_u8(GAME_STREAM).await.is_ok()
                        {
                            tunnel(game, send, recv).await;
                        }
                    });
                },
                Some(_) = tasks.join_next() => {}
                _ = tick.tick() => {}
            }
        }
    }

    fn show(&self, info: &Info, conn: &Connection, pace: &mut Pace) {
        let (latency_ms, relay) = quality(conn);
        pace.follow(conn, latency_ms.is_some() && !relay);
        let host = Peer {
            id: 0,
            nick: clean_nick(&info.host),
            latency_ms,
            relay,
        };
        let others = info.guests.iter().take(MAX_GUESTS).zip(1..);
        let others = others.map(|(nick, id)| Peer {
            id,
            nick: clean_nick(nick),
            latency_ms: None,
            relay: false,
        });
        update(&self.state, |state| {
            state.link = Link::Online;
            state.world = info.world;
            state.game = info.game.clone();
            state.peers = std::iter::once(host).chain(others).collect();
        });
    }
}

async fn recv_first(recv: &mut RecvStream) -> Option<Info> {
    read_message(recv).await.ok()
}

enum Ended {
    Full,
    Lost,
    Unreachable,
}

/// Почему закрылось соединение: «нет места» показываем отдельно.
async fn ended(conn: &Connection, otherwise: Ended) -> Ended {
    use iroh::endpoint::ConnectionError;
    let reason = timeout(Duration::from_secs(1), conn.closed()).await;
    match reason {
        Ok(ConnectionError::ApplicationClosed(close)) if close.error_code == CLOSE_FULL.into() => {
            Ended::Full
        }
        _ => otherwise,
    }
}

/// Аргументы Minecraft «сразу зайти на сервер».
pub fn game_args(mc_version: &str, address: SocketAddrV4) -> Vec<String> {
    if quick_play(mc_version) {
        return vec!["--quickPlayMultiplayer".into(), address.to_string()];
    }
    vec![
        "--server".into(),
        address.ip().to_string(),
        "--port".into(),
        address.port().to_string(),
    ]
}

/// Quick Play появился в снимке 23w14a (версия 1.20) и заменил `--server`.
fn quick_play(mc_version: &str) -> bool {
    if let Some((year, week)) = mc_version.split_once('w')
        && let (Ok(year), Some(Ok(week))) = (year.parse::<u32>(), week.get(..2).map(str::parse))
    {
        return (year, week) >= (23, 14_u32);
    }
    let mut parts = mc_version.split(['.', '-']).map(|p| p.parse().unwrap_or(0));
    let version: (u32, u32) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    version >= (1, 20)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::{LogLine, LogStream, StatusEvent};

    fn game() -> Game {
        Game {
            name: "Порог".to_string(),
            mc_version: "1.21.1".to_string(),
            loader: Loader::Vanilla,
        }
    }

    #[test]
    fn code_survives_retyping() {
        let code = Code::generate();
        let text = code.to_string();
        assert_eq!(text.len(), CODE_LEN + 3);
        for typed in [
            text.clone(),
            text.to_lowercase(),
            text.replace('-', ""),
            format!("  {}\n", text.replace('-', " ")),
        ] {
            assert!(Code::parse(&typed).is_ok_and(|parsed| parsed == code));
        }
        assert_ne!(text, Code::generate().to_string());
        let short = &text[..text.len() - 1];
        for bad in ["", "K7QX", short, "0000-0000-0000-0000", "ПРИВЕТ-ПРИВЕТ"] {
            assert!(matches!(Code::parse(bad), Err(AppError::RoomCode)), "{bad}");
        }
    }

    #[test]
    fn code_never_leaks_into_public_parts() {
        let code = Code::parse("K7QX-9MPA-2RTC-WD4H").unwrap();
        assert_ne!(code.host_key().to_bytes()[..], code.derive("guest token"));
        assert_eq!(code.token().len(), 64);
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
    }

    #[test]
    fn world_port_comes_from_the_game_log() {
        for line in [
            "[Render thread/INFO]: Started serving on 6666",
            "[12:00:00] [Server thread/INFO]: Started serving on 6666",
            "[26Dec2026 20:50:31.939] [Render thread/INFO] [net.minecraft.client.server.IntegratedServer/]: Started serving on 6666",
            "[Client thread/INFO]: Started on 6666",
        ] {
            assert_eq!(
                world_change(line),
                Some(WorldChange::Opened(6666)),
                "{line}"
            );
        }
        assert_eq!(
            world_change("[22:20:00] [Server thread/INFO]: Stopping server"),
            Some(WorldChange::Closed)
        );
    }

    #[test]
    fn chat_cannot_redirect_the_room() {
        for line in [
            "[Render thread/INFO]: [System] [CHAT] <друг> Started serving on 8080",
            "[Server thread/INFO]: <друг> Started serving on 8080",
            "[Server thread/INFO]: [Not Secure] <друг>: Started serving on 8080",
            "[Server thread/INFO]: [друг] Started serving on 8080",
            "[Server thread/INFO]: [a/INFO]: Started serving on 8080",
            "[Render thread/INFO]: Started serving on 22",
            "[Render thread/INFO]: Started serving on 6666 ok",
            "[Render thread/WARN]: Started serving on 6666",
            "Started serving on 6666",
            "[друг]: Started serving on 6666",
            "[",
        ] {
            assert_eq!(world_change(line), None, "{line}");
        }
    }

    #[test]
    fn game_gets_arguments_its_version_understands() {
        let address = "127.0.0.1:25585".parse().unwrap();
        for new in ["1.20", "1.21.1", "26.4.1", "23w14a", "26w01a", "1.20-rc1"] {
            assert_eq!(
                game_args(new, address)[0],
                "--quickPlayMultiplayer",
                "{new}"
            );
        }
        for old in ["1.19.4", "1.7.10", "23w13a", "1.8"] {
            assert_eq!(
                game_args(old, address),
                ["--server", "127.0.0.1", "--port", "25585"],
                "{old}"
            );
        }
    }

    fn line(text: &str) -> Event {
        Event::Output(LogLine {
            instance_id: "мир".to_string(),
            stream: LogStream::Stdout,
            level: None,
            line: text.to_string(),
        })
    }

    async fn wait(rooms: &Rooms, what: &str, limit: u64, ready: impl Fn(&RoomState) -> bool) {
        let mut state = rooms.subscribe();
        let found = timeout(Duration::from_secs(limit), state.wait_for(|s| ready(s))).await;
        assert!(found.is_ok(), "не дождались: {what}; {:?}", rooms.state());
    }

    /// Вместо Minecraft — сервер, который здоровается и повторяет всё, что ему прислали.
    async fn fake_minecraft() -> u16 {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut game, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let _ = game.set_nodelay(true);
                    let (mut read, mut write) = game.split();
                    let _ = tokio::io::copy(&mut read, &mut write).await;
                });
            }
        });
        port
    }

    async fn play(address: SocketAddrV4, chunk: u32) -> Duration {
        let mut game = TcpStream::connect(address).await.unwrap();
        game.set_nodelay(true).unwrap();
        let mut answer = [0; 4];
        let mut best = Duration::MAX;
        for _ in 0..10 {
            let sent = std::time::Instant::now();
            game.write_all(b"ping").await.unwrap();
            timeout(Duration::from_secs(10), game.read_exact(&mut answer))
                .await
                .expect("мир не ответил")
                .unwrap();
            assert_eq!(&answer, b"ping");
            best = best.min(sent.elapsed());
        }
        // Кусок мира приходит целым.
        let chunk: Vec<u8> = (0..chunk).map(|i| (i % 251) as u8).collect();
        let (mut read, mut write) = game.split();
        let mut back = vec![0; chunk.len()];
        let (sent, received) = tokio::join!(
            write.write_all(&chunk),
            timeout(Duration::from_secs(25), read.read_exact(&mut back))
        );
        sent.unwrap();
        received.expect("большой кусок не дошёл").unwrap();
        assert!(back == chunk);
        best
    }

    /// Весь путь: комната, вход, открытый мир, игра, закрытый мир, уход хоста.
    async fn evening_together(net: Net, limit: u64) {
        let (host, friend) = (Rooms::default(), Rooms::default());
        let code = Code::generate();
        host.host(code.clone(), "kovikovski", game(), net)
            .await
            .unwrap();
        let address = match net {
            Net::Local => host.active.lock().await.as_ref().unwrap().endpoint.addr(),
            _ => {
                wait(&host, "релей", limit, |s| s.link == Link::Online).await;
                EndpointAddr::from(code.host_id())
            }
        };
        friend.guest(code, address, "друг", net).await.unwrap();
        wait(&friend, "вход в комнату", limit, |s| {
            s.link == Link::Online
        })
        .await;
        assert_eq!(friend.state().peers[0].nick, "kovikovski");
        assert_eq!(friend.state().game, Some(game()));
        assert_eq!(friend.game_address(), None, "мир ещё закрыт");
        wait(&host, "гость в списке", 5, |s| {
            s.peers.len() == 1
        })
        .await;
        assert_eq!(host.state().peers[0].nick, "друг");

        let port = fake_minecraft().await;
        let opened = format!("[Render thread/INFO]: Started serving on {port}");
        host.follow(&game(), &line(&opened));
        wait(&friend, "мир открыт", 5, |s| s.world).await;
        // Публичный релей медленный: мегабайт туда и обратно шёл бы полминуты.
        let chunk = if net == Net::RelayOnly {
            200_000
        } else {
            1_000_000
        };
        let best = play(friend.game_address().unwrap(), chunk).await;
        wait(&host, "задержка", 6, |s| {
            s.peers[0].latency_ms.is_some()
        })
        .await;
        println!("{net:?}: отклик {best:?}, {:?}", host.state().peers[0]);
        // Соединение начинается через релей и само переходит на прямое, это занимает секунды.
        let relay = net == Net::RelayOnly;
        wait(&host, "нужный маршрут", 10, |s| {
            s.peers[0].relay == relay
        })
        .await;

        host.follow(
            &game(),
            &Event::Status(StatusEvent {
                instance_id: "мир".to_string(),
                status: Status::Exited { code: Some(0) },
            }),
        );
        wait(&friend, "мир закрыт", 5, |s| !s.world).await;
        assert_eq!(friend.game_address(), None);

        host.leave().await;
        assert_eq!(host.state(), RoomState::default());
        wait(&friend, "хост ушёл", 10, |s| s.link != Link::Online).await;
        friend.leave().await;
        assert_eq!(friend.state(), RoomState::default());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn friends_play_through_the_room() {
        evening_together(Net::Local, 10).await;
    }

    /// Настоящий интернет. `cargo test room::tests::live -- --ignored --nocapture`
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "нужен интернет"]
    async fn live_room_by_code() {
        evening_together(Net::Internet, 30).await;
    }

    /// Худший случай: оба за строгими роутерами, напрямую никак.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "нужен интернет"]
    async fn live_room_through_relay_only() {
        evening_together(Net::RelayOnly, 30).await;
    }

    /// Сколько тянет публичный релей: мир качается от хоста к другу 20 секунд.
    #[tokio::test(flavor = "multi_thread")]
    #[ignore = "нужен интернет, это замер, а не проверка"]
    async fn measure_relay_speed() {
        let (host, friend) = (Rooms::default(), Rooms::default());
        let code = Code::generate();
        let net = Net::RelayOnly;
        host.host(code.clone(), "хост", game(), net).await.unwrap();
        wait(&host, "релей", 30, |s| s.link == Link::Online).await;
        let relays = host.active.lock().await.as_ref().unwrap().endpoint.addr();
        println!("релей: {:?}", relays.relay_urls().collect::<Vec<_>>());
        let address = EndpointAddr::from(code.host_id());
        friend.guest(code, address, "друг", net).await.unwrap();
        wait(&friend, "вход", 30, |s| s.link == Link::Online).await;

        let world = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let port = world.local_addr().unwrap().port();
        tokio::spawn(async move {
            let (mut game, _) = world.accept().await.unwrap();
            while game.write_all(&[7; 16 * 1024]).await.is_ok() {}
        });
        let opened = format!("[Render thread/INFO]: Started serving on {port}");
        host.follow(&game(), &line(&opened));
        wait(&friend, "мир открыт", 5, |s| s.world).await;
        let mut game = TcpStream::connect(friend.game_address().unwrap())
            .await
            .unwrap();
        let mut buffer = vec![0; 64 * 1024];
        for step in 1..=10 {
            let mut total = 0;
            let _ = timeout(Duration::from_secs(2), async {
                while let Ok(read) = game.read(&mut buffer).await {
                    total += read;
                }
            })
            .await;
            println!(
                "{:>2} с: {} КБ/с, {:?}",
                step * 2,
                total / 2048,
                host.state().peers.first().map(|p| (p.latency_ms, p.relay))
            );
        }
        host.leave().await;
        friend.leave().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn wrong_token_is_turned_away() {
        let (host, stranger) = (Rooms::default(), Rooms::default());
        let code = Code::generate();
        host.host(code, "хост", game(), Net::Local).await.unwrap();
        let address = host.active.lock().await.as_ref().unwrap().endpoint.addr();
        // Адрес хоста известен, код — чужой.
        stranger
            .guest(Code::generate(), address, "чужой", Net::Local)
            .await
            .unwrap();
        wait(&stranger, "отказ", 20, |s| s.link == Link::Waiting).await;
        assert!(host.state().peers.is_empty());
        host.leave().await;
        stranger.leave().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn host_cannot_join_own_room() {
        let rooms = Rooms::default();
        let code = Code::generate();
        rooms
            .host(code.clone(), "хост", game(), Net::Local)
            .await
            .unwrap();
        let same = rooms.join(&code.to_string(), "хост").await;
        assert!(matches!(same, Err(AppError::RoomOwn)));
        assert_eq!(rooms.state().role, Some(Role::Host), "комната цела");
        rooms.leave().await;
    }
}
