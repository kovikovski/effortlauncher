# effortlauncher

Лаунчер для Minecraft: Java Edition под Linux и Windows. Tauri 2: бэкенд на Rust, интерфейс на React + TypeScript.

Проект в самом начале: лаунчер умеет скачать любую версию игры вместе с нужной Java и запустить её,
но входа через Microsoft ещё нет — поэтому обычная сборка игру пока не запускает.
План и прогресс — в [PLAN.md](PLAN.md).

Вход будет только через аккаунт Microsoft, с проверкой владения игрой. Оффлайн-аккаунтов нет и не будет.

## Разработка

Нужны Rust, Node.js и системные библиотеки Tauri
([список по дистрибутивам](https://tauri.app/start/prerequisites/); на Gentoo — `net-libs/webkit-gtk:4.1`).

```sh
npm install
npm run tauri dev      # запустить приложение с автоперезагрузкой
```

Пока нет входа через Microsoft, в отладочной сборке игру можно запустить без входа — это видно
только разработчику и в релиз не попадает:

```sh
EFFORTLAUNCHER_DEV_OFFLINE=Steve npm run tauri dev                         # под ником Steve
EFFORTLAUNCHER_DEV_OFFLINE=Steve EFFORTLAUNCHER_DEV_DEMO=1 npm run tauri dev  # в демо-режиме
```

### Поставить себе (Linux)

Чтобы запускать лаунчер как обычную программу — из меню приложений или командой `effortlauncher`:

```sh
sh scripts/install-local.sh <ник>     # собрать и поставить в ~/.local (без sudo); повтор — обновить
sh scripts/uninstall-local.sh         # убрать (данные лаунчера остаются)
```

Ставится отладочная сборка с готовым интерфейсом: быстрая, как настоящая, но с запуском игры
без входа под указанным ником. Сборки для других людей — только через CI.

### Шрифты

Шрифты интерфейса лежат в `src/fonts/` уже урезанными до нужных символов (JetBrains Mono и Iosevka,
лицензия OFL 1.1). Пересобрать их из пакетов `@fontsource` — `scripts/fonts.sh` (нужен `fonttools`).

### Проверки

Те же, что гоняет CI на Linux и Windows:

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
