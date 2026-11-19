# effortlauncher

Лаунчер для Minecraft: Java Edition под Windows и Linux. Rust + Tauri 2, интерфейс на React.

## Скачать

| Система | Файл |
|---|---|
| Windows 10 / 11 | [**effortlauncher-windows.exe**](https://github.com/kovikovski/effortlauncher/releases/download/dev/effortlauncher-windows.exe) |
| Linux x86_64 | [**effortlauncher-linux-x86_64.tar.gz**](https://github.com/kovikovski/effortlauncher/releases/download/dev/effortlauncher-linux-x86_64.tar.gz) |

Это тестовая сборка, она обновляется сама после каждого изменения в `main`.
Как запустить и что делать, если Windows ругается: [страница релиза](https://github.com/kovikovski/effortlauncher/releases/tag/dev).

Вход через Microsoft пока не сделан, поэтому в тестовой сборке играют через Ely.by или по нику без входа.
В настоящем релизе вход будет только через Microsoft, с проверкой, что игра куплена.

## Что умеет

- Ставит любую версию игры вместе с нужной Java: vanilla, Fabric, Forge (и старый, 1.7.10–1.12.2), NeoForge
- Сборки: название, версия, ядро, своя картинка, папка игры без мусора
- Моды из Modrinth и CurseForge, с зависимостями
- Разбор крашей: объясняет, что сломалось и что сделать
- Плеер-островок с визуализатором и громкостью (MPRIS на Linux, SMTC на Windows)
- Оформление: акцентный цвет, свой фон, шрифты, анимации; русский и английский

Что дальше — в [PLAN.md](PLAN.md).

## Разработка

Нужны Rust, Node.js и [системные библиотеки Tauri](https://tauri.app/start/prerequisites/)
(на Gentoo — `net-libs/webkit-gtk:4.1`).

```sh
npm install
EFFORTLAUNCHER_DEV_OFFLINE=Steve npm run tauri dev   # запуск с автоперезагрузкой, игра — под ником Steve
```

Без входа игра запускается только в отладочной сборке, в релиз это не попадает.
Добавь `EFFORTLAUNCHER_DEV_DEMO=1` — будет демо-режим.

Поставить себе как обычную программу (Linux, в `~/.local`, без sudo):

```sh
sh scripts/install-local.sh <ник>     # собрать и поставить; повтор — обновить
sh scripts/uninstall-local.sh         # убрать (данные лаунчера остаются)
```

Проверки, те же, что в CI:

```sh
npm run build
cd src-tauri && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

## Устройство

- `src/` — интерфейс; с бэкендом общается только через `src/api.ts`
- `src-tauri/src/commands.rs` — команды, которые вызывает интерфейс
- `src-tauri/src/<модуль>/` — логика: `instances`, `launch`, `versions`, `java`, `auth`, `mods`, `crash`;
  от Tauri не зависят, тестируются без окна
- `src/fonts/` — шрифты, урезанные до нужных символов (OFL 1.1); пересобрать — `scripts/fonts.sh`

Данные: `~/.local/share/dev.effortlauncher.launcher` (Linux), `%APPDATA%\dev.effortlauncher.launcher` (Windows).
