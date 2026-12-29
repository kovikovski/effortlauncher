//! Команды, которые фронтенд вызывает через `invoke("имя_команды", { ... })`.
//!
//! Здесь только тонкая прослойка: достать состояние, вызвать нужный модуль, вернуть результат.
//! Вся логика живёт в модулях (`instances`, `launch`, …) и про Tauri не знает.
//!
//! Имена аргументов в JS пишутся в camelCase: `mc_version` здесь — это `mcVersion` там.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use tauri::ipc::{Channel, InvokeBody, Request, Response};
use tauri::{AppHandle, Emitter, State};

use crate::auth;
use crate::desktop;
use crate::error::{AppError, Result};
use crate::instances::{Instance, InstanceStore, Loader, tidy};
use crate::java;
use crate::launch::{self, Event, Running, Status, tuning};
use crate::media::visualizer::Visualizer;
use crate::media::{self, Control, NowPlaying, Volume};
use crate::mods::{self, InstalledMod};
use crate::net;
use crate::paths::Dirs;
use crate::room::{Game, RoomState, Rooms};
use crate::settings::{Settings, SettingsStore, background};
use crate::system;
use crate::versions::installed::{self, InstalledVersion};
use crate::versions::loader::{LoaderKind, LoaderVersion};
use crate::versions::{self, VersionManifest};

#[tauri::command]
pub fn get_settings(settings: State<'_, SettingsStore>) -> Settings {
    settings.get()
}

/// Сохраняет настройки целиком и возвращает то, что записалось.
#[tauri::command]
pub fn save_settings(store: State<'_, SettingsStore>, settings: Settings) -> Result<Settings> {
    store.save_choice(settings)
}

/// Своя картинка на фоне. Байты приходят телом запроса как есть, без JSON:
/// в JS это `invoke("set_background", bytes)`. `async` — чтобы запись картинки
/// на диск не подвешивала окно.
#[tauri::command]
pub async fn set_background(
    request: Request<'_>,
    store: State<'_, SettingsStore>,
    dirs: State<'_, Dirs>,
) -> Result<Settings> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Invalid(
            "картинка должна прийти байтами".to_string(),
        ));
    };
    let name = background::store(&dirs.backgrounds(), bytes)?;
    let (settings, previous) = store.set_background(Some(name.clone()))?;
    if let Some(previous) = previous.filter(|previous| *previous != name) {
        background::remove(&dirs.backgrounds(), &previous);
    }
    Ok(settings)
}

/// Байты текущей картинки фона — в JS приходят как `ArrayBuffer`.
#[tauri::command]
pub async fn get_background(
    store: State<'_, SettingsStore>,
    dirs: State<'_, Dirs>,
) -> Result<Response> {
    let name = store
        .get()
        .appearance
        .background
        .ok_or_else(|| AppError::Invalid("картинка фона не выбрана".to_string()))?;
    Ok(Response::new(background::load(&dirs.backgrounds(), &name)?))
}

#[tauri::command]
pub async fn clear_background(
    store: State<'_, SettingsStore>,
    dirs: State<'_, Dirs>,
) -> Result<Settings> {
    let (settings, previous) = store.set_background(None)?;
    if let Some(previous) = previous {
        background::remove(&dirs.backgrounds(), &previous);
    }
    Ok(settings)
}

/// Что играет в системе — для плеера. Интерфейс спрашивает раз в секунду.
#[tauri::command]
pub async fn now_playing() -> Result<Option<NowPlaying>> {
    media::now_playing().await
}

#[tauri::command]
pub async fn media_control(control: Control) -> Result<()> {
    media::control(control).await
}

/// Обложка текущего трека байтами (в JS — `ArrayBuffer`); пустой ответ — обложки нет.
#[tauri::command]
pub async fn media_art() -> Result<Response> {
    let art = media::art(&net::http_client()?).await?;
    Ok(Response::new(art.unwrap_or_default()))
}

/// Громкость системы; `null` — менять её на этой системе нечем.
#[tauri::command]
pub async fn get_volume() -> Result<Option<Volume>> {
    media::volume().await
}

#[tauri::command]
pub async fn set_volume(level: f32) -> Result<()> {
    media::set_volume(level).await
}

#[tauri::command]
pub async fn set_muted(muted: bool) -> Result<()> {
    media::set_muted(muted).await
}

/// Включает визуализатор: 60 раз в секунду в `on_frame` приходят уровни `bars` полосок на
/// канал (0–100, сначала левый канал). Возвращает номер запуска для `stop_visualizer`.
#[tauri::command]
pub async fn start_visualizer(
    visualizer: State<'_, Visualizer>,
    bars: usize,
    on_frame: Channel<Vec<u8>>,
) -> Result<u64> {
    let visualizer = visualizer.inner().clone();
    // Ждём, пока звук системы откроется, — не в потоке окна.
    tauri::async_runtime::spawn_blocking(move || {
        // Окно закрыли или перезагрузили — отправка не пройдёт, и визуализатор остановится сам.
        visualizer.start(bars, move |levels| on_frame.send(levels.to_vec()).is_ok())
    })
    .await
    .map_err(|err| AppError::Media(err.to_string()))?
}

#[tauri::command]
pub fn stop_visualizer(visualizer: State<'_, Visualizer>, session: u64) {
    visualizer.stop(session);
}

/// Вся оперативная память компьютера, МБ — для ползунка памяти в настройках Java.
#[tauri::command]
pub fn system_memory() -> Option<u64> {
    system::total_memory_mb()
}

/// Проверяет свою Java из настроек: строка версии или ошибка «это не Java».
#[tauri::command]
pub async fn check_java(path: String) -> Result<String> {
    java::probe(std::path::Path::new(path.trim())).await
}

/// Кто вошёл и как можно войти — для страницы «аккаунт».
#[tauri::command]
pub async fn account_state() -> Result<auth::AccountState> {
    auth::state().await
}

/// Вход через Ely.by — только в отладочной сборке (в релизе — ошибка «не поддерживается»).
/// `code` — код двухфакторной защиты, если сервер его попросил.
#[tauri::command]
pub async fn ely_login(
    login: String,
    password: String,
    code: Option<String>,
) -> Result<auth::Profile> {
    auth::ely_login(&login, &password, code.as_deref()).await
}

#[tauri::command]
pub async fn ely_logout() -> Result<()> {
    auth::ely_logout().await
}

/// Открывает регистрацию Ely.by в браузере: аккаунты заводятся только на их сайте.
/// Адрес — из бэкенда, а не от интерфейса: окно не может открыть что попало.
#[tauri::command]
pub fn open_ely_registration() -> Result<()> {
    tauri_plugin_opener::open_url(auth::ely_register_url()?, None::<&str>)
        .map_err(|err| AppError::Unsupported(err.to_string()))
}

/// Останавливает игру инстанса: просит её закрыться (мир сохранится), а если не
/// закрылась — завершает процесс. Не запущен — ничего не делает.
#[tauri::command]
pub fn stop_instance(running: State<'_, Running>, id: String) {
    running.stop(&id);
}

#[tauri::command]
pub fn list_instances(store: State<'_, InstanceStore>) -> Result<Vec<Instance>> {
    store.list()
}

/// Версии ядра (Fabric…) для версии игры, от новых к старым. Пусто — ядро её не поддерживает.
#[tauri::command]
pub async fn loader_versions(
    dirs: State<'_, Dirs>,
    kind: LoaderKind,
    mc_version: String,
) -> Result<Vec<LoaderVersion>> {
    versions::loader::versions(&net::http_client()?, &dirs, kind, &mc_version).await
}

/// Все версии игры от Mojang. Без интернета — последняя скачанная копия списка.
#[tauri::command]
pub async fn list_versions(dirs: State<'_, Dirs>) -> Result<VersionManifest> {
    versions::manifest(&net::http_client()?, &dirs).await
}

#[tauri::command]
pub fn create_instance(
    store: State<'_, InstanceStore>,
    name: String,
    mc_version: String,
    loader: Loader,
) -> Result<Instance> {
    store.create(&name, &mc_version, loader)
}

/// `async`: подготовка к первому запуску — это скачивание сотен мегабайт, окно в это время
/// не должно зависать. Promise в JS завершается, когда игра стартовала, а не когда закрылась.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // у команды Tauri аргументы — поля вызова из JS
pub async fn launch_instance(
    app: AppHandle,
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    running: State<'_, Running>,
    settings: State<'_, SettingsStore>,
    rooms: State<'_, Rooms>,
    id: String,
    join_room: bool,
) -> Result<()> {
    let instance = store.get(&id)?;
    // Адрес берём свой, а не из окна: зайти можно только в мир текущей комнаты.
    let server = match join_room {
        true => Some(rooms.game_address().ok_or(AppError::RoomClosed)?),
        false => None,
    };
    let mut java = settings.get().java;
    // Своя память сборки важнее общей.
    if let Some(memory_mb) = instance.memory_mb {
        java.memory_mb = memory_mb;
    }
    let game = Game::from(&instance);
    let rooms = rooms.inner().clone();
    let request = launch::Request {
        server,
        game_dir: store.game_dir(&instance),
        natives_dir: store.natives_dir(&instance),
        account: auth::current_account().await?,
        java,
        tidy_game_folder: settings.get().tidy_game_folder,
        instance,
    };
    let played = PlayTime::new(store.inner().clone(), id);
    let events: launch::EventSink = Arc::new(move |event| {
        // Раньше отправки: получив статус, интерфейс перечитает сборки.
        if let Event::Status(event) = &event {
            played.follow(&event.status);
        }
        rooms.follow(&game, &event);
        let sent = match event {
            Event::Status(status) => app.emit(launch::STATUS_EVENT, status),
            Event::Output(line) => app.emit(launch::LOG_EVENT, line),
            Event::Crash(crash) => app.emit(launch::CRASH_EVENT, crash),
        };
        if let Err(err) = sent {
            eprintln!("не удалось отправить событие запуска в окно: {err}");
        }
    });
    launch::launch(&dirs, request, &running, events).await
}

#[tauri::command]
pub fn room_state(rooms: State<'_, Rooms>) -> RoomState {
    rooms.state()
}

/// Открывает комнату для сборки. `code` — свой прежний код, чтобы друзьям не слать новый.
#[tauri::command]
pub async fn room_create(
    store: State<'_, InstanceStore>,
    rooms: State<'_, Rooms>,
    id: String,
    code: Option<String>,
) -> Result<()> {
    let game = Game::from(&store.get(&id)?);
    rooms.create(code.as_deref(), &nick().await, game).await
}

#[tauri::command]
pub async fn room_join(rooms: State<'_, Rooms>, code: String) -> Result<()> {
    rooms.join(&code, &nick().await).await
}

#[tauri::command]
pub async fn room_leave(rooms: State<'_, Rooms>) -> Result<()> {
    rooms.leave().await;
    Ok(())
}

/// Ник для списка в комнате. Без входа в аккаунт комната тоже работает.
async fn nick() -> String {
    match auth::current_account().await {
        Ok(account) => account.player_name,
        Err(_) => String::new(),
    }
}

/// Следит по статусам запуска, сколько в сборку играли, и записывает это в неё.
struct PlayTime {
    store: InstanceStore,
    id: String,
    started: Mutex<Option<Instant>>,
}

impl PlayTime {
    fn new(store: InstanceStore, id: String) -> Self {
        Self {
            store,
            id,
            started: Mutex::new(None),
        }
    }

    fn follow(&self, status: &Status) {
        let mut started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
        let written = match status {
            Status::Started { .. } => {
                *started = Some(Instant::now());
                self.store.record_start(&self.id)
            }
            Status::Exited { .. } | Status::Lost { .. } => match started.take() {
                Some(since) => self.store.record_play(&self.id, since.elapsed()),
                None => Ok(()),
            },
            _ => Ok(()),
        };
        // Не записалось время — не повод мешать игре.
        if let Err(err) = written {
            eprintln!("не удалось записать время игры {}: {err}", self.id);
        }
    }
}

/// Своя память для игры этой сборки; `null` — как в общих настройках.
#[tauri::command]
pub fn set_instance_memory(
    store: State<'_, InstanceStore>,
    id: String,
    memory_mb: Option<u32>,
) -> Result<Instance> {
    store.set_memory(&id, memory_mb)
}

/// Сколько памяти разумно дать сборке и по скольким модам это посчитано.
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryAdvice {
    memory_mb: u32,
    mods: usize,
}

#[tauri::command]
pub async fn memory_advice(store: State<'_, InstanceStore>, id: String) -> Result<MemoryAdvice> {
    let instance = store.get(&id)?;
    let modded = !matches!(instance.loader, Loader::Vanilla);
    let mods = if modded {
        tuning::count_mods(&store.game_dir(&instance))
    } else {
        0
    };
    Ok(MemoryAdvice {
        memory_mb: tuning::recommended_memory_mb(modded, mods, system::total_memory_mb()),
        mods,
    })
}

/// Новое название и версия. Пока инстанс запущен — нельзя: игра держит его файлы.
#[tauri::command]
pub fn update_instance(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    name: String,
    mc_version: String,
    loader: Loader,
) -> Result<Instance> {
    let _busy = running.claim(&store.get(&id)?)?;
    store.update(&id, &name, &mc_version, loader)
}

/// Своя картинка сборки. Интерфейс заранее обрезает её до квадрата и ужимает до 256×256,
/// поэтому байты идут обычным списком в JSON — их немного.
#[tauri::command]
pub async fn set_instance_icon(
    store: State<'_, InstanceStore>,
    id: String,
    bytes: Vec<u8>,
) -> Result<Instance> {
    store.set_icon(&id, &bytes)
}

#[tauri::command]
pub async fn clear_instance_icon(store: State<'_, InstanceStore>, id: String) -> Result<Instance> {
    store.clear_icon(&id)
}

/// Байты картинки сборки — в JS приходят как `ArrayBuffer`.
#[tauri::command]
pub async fn instance_icon(store: State<'_, InstanceStore>, id: String) -> Result<Response> {
    Ok(Response::new(store.icon(&id)?))
}

/// Новое название и описание — их правят прямо на странице «сборки».
#[tauri::command]
pub fn describe_instance(
    store: State<'_, InstanceStore>,
    id: String,
    name: String,
    description: String,
) -> Result<Instance> {
    store.describe(&id, &name, &description)
}

// --- Моды, ресурспаки, шейдеры (Modrinth, CurseForge) ---

/// Ядро сборки так, как его зовут каталоги; у ваниллы ядра нет.
fn catalog_loader(loader: &Loader) -> Option<&'static str> {
    match loader {
        Loader::Fabric { .. } => Some("fabric"),
        Loader::NeoForge { .. } => Some("neoforge"),
        Loader::Forge { .. } => Some("forge"),
        Loader::Vanilla => None,
    }
}

/// Какие источники модов доступны: CurseForge — только если лаунчер собран с ключом.
#[derive(serde::Serialize)]
pub struct ModSources {
    curseforge: bool,
}

#[tauri::command]
pub fn mod_sources() -> ModSources {
    ModSources {
        curseforge: mods::curseforge::key().is_some(),
    }
}

/// Жанры источника под тип (моды, ресурспаки, шейдеры) — для фильтров на странице «моды».
#[tauri::command]
pub async fn mod_categories(
    source: mods::Source,
    kind: mods::Kind,
) -> Result<Vec<mods::ModCategory>> {
    mods::categories(&net::http_client()?, &mods::Api::real(source)?, kind).await
}

#[tauri::command]
pub async fn search_mods(source: mods::Source, search: mods::Search) -> Result<mods::ModPage> {
    mods::search(&net::http_client()?, &mods::Api::real(source)?, &search).await
}

/// Что поставил лаунчер в эту сборку.
#[tauri::command]
pub fn installed_mods(store: State<'_, InstanceStore>, id: String) -> Result<Vec<InstalledMod>> {
    let instance = store.get(&id)?;
    mods::installed(&store.dir(&instance), &store.game_dir(&instance))
}

/// Ставит мод с обязательными зависимостями (ресурспак, шейдер) — под версию игры и ядро
/// сборки.
#[tauri::command]
#[allow(clippy::too_many_arguments)] // у команды Tauri аргументы — поля вызова из JS
pub async fn install_mod(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    kind: mods::Kind,
    source: mods::Source,
    project_id: String,
    title: String,
    icon_url: Option<String>,
) -> Result<Vec<InstalledMod>> {
    let instance = store.get(&id)?;
    // В идущую игру моды не подкладываем: она их уже загрузила, а файлы держит открытыми.
    let _busy = running.claim(&instance)?;
    let (instance_dir, game_dir) = (store.dir(&instance), store.game_dir(&instance));
    let target = mods::Target {
        instance_dir: &instance_dir,
        game_dir: &game_dir,
        game_version: &instance.mc_version,
        loader: catalog_loader(&instance.loader),
    };
    let client = net::http_client()?;
    let api = mods::Api::real(source)?;
    mods::install(&client, &api, &target, kind, &project_id, &title, icon_url).await
}

#[tauri::command]
pub fn remove_mod(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    kind: mods::Kind,
    source: mods::Source,
    project_id: String,
) -> Result<Vec<InstalledMod>> {
    let instance = store.get(&id)?;
    let _busy = running.claim(&instance)?;
    mods::remove(
        &store.dir(&instance),
        &store.game_dir(&instance),
        kind,
        source,
        &project_id,
    )
}

/// Всё содержимое сборки — и поставленное лаунчером, и положенное руками.
#[tauri::command]
pub async fn instance_content(
    store: State<'_, InstanceStore>,
    id: String,
) -> Result<Vec<mods::content::Item>> {
    let instance = store.get(&id)?;
    let (instance_dir, game_dir) = (store.dir(&instance), store.game_dir(&instance));
    tauri::async_runtime::spawn_blocking(move || mods::content::list(&instance_dir, &game_dir))
        .await?
}

/// Включает или выключает мод (ресурспак, шейдер). Пока игра идёт — нельзя: она уже всё
/// загрузила, а на Windows ещё и держит файлы открытыми.
#[tauri::command]
pub fn set_content_enabled(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    kind: mods::Kind,
    name: String,
    enabled: bool,
) -> Result<()> {
    let instance = store.get(&id)?;
    let _busy = running.claim(&instance)?;
    mods::content::set_enabled(&store.game_dir(&instance), kind, &name, enabled)
}

/// Убирает мод (ресурспак, шейдер) из сборки в системную корзину — передумал, можно
/// достать. Поставленный лаунчером забывается и в mods.json.
#[tauri::command]
pub async fn delete_content(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    kind: mods::Kind,
    name: String,
) -> Result<()> {
    let instance = store.get(&id)?;
    let _busy = running.claim(&instance)?;
    crate::paths::safe_name(&name)?;
    let (instance_dir, game_dir) = (store.dir(&instance), store.game_dir(&instance));
    let path = mods::content::locate(&game_dir, kind, &name)
        .ok_or_else(|| AppError::ContentMissing(name.clone()))?;
    tauri::async_runtime::spawn_blocking(move || trash::delete(path))
        .await?
        .map_err(|err| AppError::Trash(err.to_string()))?;
    mods::forget(&instance_dir, kind, &name)
}

/// Страница мода на сайте — для модов, которые автор запретил качать из лаунчеров.
/// Открываются только страницы Modrinth и CurseForge, а не любой адрес из интерфейса.
#[tauri::command]
pub fn open_mod_page(url: String) -> Result<()> {
    let allowed = ["https://modrinth.com/", "https://www.curseforge.com/"];
    if !allowed.iter().any(|prefix| url.starts_with(prefix)) {
        return Err(AppError::Invalid(format!("это не страница мода: {url}")));
    }
    tauri_plugin_opener::open_url(&url, None::<&str>)
        .map_err(|err| AppError::Unsupported(err.to_string()))
}

/// `async`: в инстансе могут быть гигабайты миров, копирование не должно вешать окно.
#[tauri::command]
pub async fn duplicate_instance(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
    name: String,
) -> Result<Instance> {
    // Копировать на ходу нельзя: игра в это время дописывает миры.
    let _busy = running.claim(&store.get(&id)?)?;
    let store = store.inner().clone();
    tauri::async_runtime::spawn_blocking(move || store.duplicate(&id, &name)).await?
}

/// Инстанс уходит в системную корзину целиком — передумал, можно достать обратно.
#[tauri::command]
pub async fn delete_instance(
    store: State<'_, InstanceStore>,
    running: State<'_, Running>,
    id: String,
) -> Result<()> {
    let instance = store.get(&id)?;
    let _busy = running.claim(&instance)?;
    let dir = store.dir(&instance);
    tauri::async_runtime::spawn_blocking(move || trash::delete(dir))
        .await?
        .map_err(|err| AppError::Trash(err.to_string()))
}

/// Открывает папку игры инстанса (миры, моды, скриншоты) в файловом менеджере системы.
#[tauri::command]
pub async fn open_instance_folder(
    store: State<'_, InstanceStore>,
    settings: State<'_, SettingsStore>,
    id: String,
) -> Result<()> {
    let instance = store.get(&id)?;
    // У ни разу не запущенного инстанса папка пустая — заводим в ней миры, моды и прочее.
    let dir = store.prepare_game_dir(&instance)?;
    // Настройку «порядок в папке игры» могли поменять с прошлого запуска — папку человек
    // видит сразу такой, как выбрано.
    tidy::apply(&dir, settings.get().tidy_game_folder);
    // Сначала — файловый менеджер напрямую (на Linux xdg-open бывает настроен на терминал).
    if desktop::show_folder(&dir).await {
        return Ok(());
    }
    tauri_plugin_opener::open_path(&dir, None::<&str>)
        .map_err(|err| AppError::Unsupported(err.to_string()))
}

#[tauri::command]
pub fn list_installed_versions(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
) -> Result<Vec<InstalledVersion>> {
    installed::list(&dirs, &store.list()?)
}

#[tauri::command]
pub fn delete_version(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    id: String,
) -> Result<()> {
    installed::remove(&dirs, &store.list()?, &id)
}

use crate::library::{Entry, Library, Section};

#[tauri::command]
pub async fn library_entries(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    id: String,
    section: Section,
) -> Result<Vec<Entry>> {
    let lib = Library::new(&dirs, &store.get(&id)?);
    tauri::async_runtime::spawn_blocking(move || lib.list(section)).await?
}

#[tauri::command]
pub async fn world_copy(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    running: State<'_, Running>,
    id: String,
    name: String,
    restore: bool,
) -> Result<String> {
    let instance = store.get(&id)?;
    let guard = running.claim(&instance)?;
    let lib = Library::new(&dirs, &instance);
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = guard;
        lib.copy(&name, restore)
    })
    .await?
}

#[tauri::command]
pub async fn library_image(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    id: String,
    section: Section,
    name: String,
) -> Result<Response> {
    let lib = Library::new(&dirs, &store.get(&id)?);
    let bytes = tauri::async_runtime::spawn_blocking(move || lib.image(section, &name)).await??;
    Ok(Response::new(bytes))
}

#[tauri::command]
pub async fn library_folder(
    store: State<'_, InstanceStore>,
    dirs: State<'_, Dirs>,
    id: String,
    section: Section,
) -> Result<()> {
    let dir = Library::new(&dirs, &store.get(&id)?).folder(section, true)?;
    if desktop::show_folder(&dir).await {
        return Ok(());
    }
    tauri_plugin_opener::open_path(&dir, None::<&str>)
        .map_err(|err| AppError::Unsupported(err.to_string()))
}
