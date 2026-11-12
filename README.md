# effortlauncher

Лаунчер для Minecraft: Java Edition под Linux и Windows. Tauri 2: бэкенд на Rust, интерфейс на React + TypeScript.

Проект в самом начале: есть каркас приложения и список инстансов, игру он пока не запускает.
План и прогресс — в [PLAN.md](PLAN.md).

Вход будет только через аккаунт Microsoft, с проверкой владения игрой. Оффлайн-аккаунтов нет и не будет.

## Установка на Linux (для себя)

```sh
./scripts/install-linux.sh              # собрать и поставить в ~/.local (бинарник, иконка, ярлык)
./scripts/install-linux.sh --uninstall  # удалить; инстансы и скачанная игра остаются
```

После установки «effortlauncher» появляется в меню приложений. Нужны те же пакеты, что для разработки
(Rust, Node.js, WebKitGTK 4.1). Данные лаунчера лежат в `~/.local/share/dev.effortlauncher.launcher`.

## Разработка

Нужны Rust, Node.js и системные библиотеки Tauri
([список по дистрибутивам](https://tauri.app/start/prerequisites/); на Gentoo — `net-libs/webkit-gtk:4.1`).

```sh
npm install
npm run tauri dev      # запустить приложение с автоперезагрузкой
```

Проверки — те же, что гоняет CI на Linux и Windows:

```sh
npm run build                                             # типы TypeScript + сборка фронтенда
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Устройство

- `src/` — интерфейс. С бэкендом общается только через `src/api.ts`.
- `src-tauri/src/commands.rs` — команды, которые интерфейс вызывает у бэкенда.
- `src-tauri/src/<модуль>/` — логика: `instances`, `launch`, `versions`, `java`, `auth`, `crash`.
  Модули не зависят от Tauri, поэтому тестируются без окна.

Данные лежат в `~/.local/share/dev.effortlauncher.launcher` (Linux)
и `%APPDATA%\dev.effortlauncher.launcher` (Windows).
