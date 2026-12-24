Свежая тестовая сборка из `main`. Обновляется сама после каждого изменения, ссылки постоянные.

## Windows 10 / 11

1. Скачай [`effortlauncher-windows.exe`](https://github.com/kovikovski/effortlauncher/releases/download/dev/effortlauncher-windows.exe) и запусти. Установка не нужна.
2. «Windows защитила ваш компьютер» → **Подробнее → Выполнить в любом случае**. Файл не подписан (подпись платная), поэтому Windows его не знает.
3. Защитник удалил файл → **Безопасность Windows → Защита от вирусов и угроз → Журнал защиты** → запись про `effortlauncher-windows.exe` → **Действия → Разрешить на устройстве**, потом скачай ещё раз.
4. Окно пустое или не открылось → поставь [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).

## Linux

```sh
tar -xzf effortlauncher-linux-x86_64.tar.gz
./effortlauncher
```

Ругается на `libwebkit2gtk` → Ubuntu/Mint: `sudo apt install libwebkit2gtk-4.1-0`, Arch: `sudo pacman -S webkit2gtk-4.1`, Fedora: `sudo dnf install webkit2gtk4.1`.

## Как играть

Вход через Microsoft ещё не готов. Пока так: логотип вверху слева → **вход через Ely.by**. Или без входа, по нику:

- Windows (cmd в папке с файлом): `set EFFORTLAUNCHER_DEV_OFFLINE=ник` и затем `effortlauncher-windows.exe`
- Linux: `EFFORTLAUNCHER_DEV_OFFLINE=ник ./effortlauncher`
