Effort Launcher V2, свежая тестовая сборка из `main`. Обновляется сама после каждого изменения, ссылки постоянные.

## Windows 10 / 11

1. Скачай [`effortlauncher-windows.exe`](https://github.com/kovikovski/effortlauncher/releases/download/dev/effortlauncher-windows.exe) и запусти. Установка не нужна.
2. «Windows защитила ваш компьютер» → **Подробнее → Выполнить в любом случае**. Файл не подписан (подпись платная), поэтому Windows его не знает.
3. Защитник удалил файл → **Безопасность Windows → Защита от вирусов и угроз → Журнал защиты** → запись про `effortlauncher-windows.exe` → **Действия → Разрешить на устройстве**, потом скачай ещё раз.
4. Окно пустое или не открылось → поставь [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
5. Брандмауэр спросил про доступ к сети → разреши: так комната чаще соединяется напрямую.

## Linux

```sh
tar -xzf effortlauncher-linux-x86_64.tar.gz
./effortlauncher-v2
```

Ругается на `libwebkit2gtk` → Ubuntu/Mint: `sudo apt install libwebkit2gtk-4.1-0`, Arch: `sudo pacman -S webkit2gtk-4.1`, Fedora: `sudo dnf install webkit2gtk4.1`.

## Вход

Вход через Microsoft ещё не готов. Пока так: кнопка профиля вверху справа → вход через Ely.by.

## Играть вместе

1. Хост: «Играть вместе» → «Создать комнату» → отправить код друзьям.
2. Хост: запустить сборку из Effort, зайти в мир, Esc → «Открыть для сети».
3. Друг: ввести код в своём Effort → «Войти в мир».

У всех должны быть Effort, вход через Ely.by и одинаковые версия, ядро и моды. Лаунчер не закрывать, пока играете.

## После первой версии

V2 хранит данные отдельно, поэтому список сборок сначала пустой. Старая папка `dev.effortlauncher.launcher` остаётся на месте.
