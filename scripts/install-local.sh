#!/bin/sh
# Ставит локальную сборку effortlauncher в домашнюю папку (Linux), без sudo:
#
#   ~/.local/share/effortlauncher/effortlauncher          сама программа
#   ~/.local/bin/effortlauncher                           команда для терминала
#   ~/.local/share/applications/effortlauncher.desktop    ярлык в меню приложений (rofi и т.п.)
#   ~/.local/share/icons/hicolor/*/apps/effortlauncher.*  иконки
#
# Сборка отладочная (`tauri build --debug`): в ней работает запуск без входа через
# EFFORTLAUNCHER_DEV_OFFLINE, а интерфейс — готовый, без dev-сервера vite, поэтому быстрый.
# Это сборка для себя. Сборки для других людей — только через CI (см. CLAUDE.md).
#
# Из корня проекта:  sh scripts/install-local.sh <ник>
# Повторный запуск обновляет установленную версию. Удалить: sh scripts/uninstall-local.sh
set -eu

NICK=${1:-${EFFORTLAUNCHER_DEV_OFFLINE:-}}
if [ -z "$NICK" ]; then
  echo "укажи ник для игры без входа: sh scripts/install-local.sh <ник>" >&2
  exit 1
fi

# Своя папка сборки: у `tauri dev` другой набор возможностей Tauri, и в общей папке
# две сборки по очереди пересобирали бы всё заново.
export CARGO_TARGET_DIR="$PWD/src-tauri/target/local"
# Ключ CurseForge API — из файла вне репозитория (секрет, в git его нет). Нет файла —
# лаунчер соберётся без CurseForge, только с Modrinth.
CURSEFORGE_KEY_FILE="$HOME/.config/effortlauncher/curseforge.key"
if [ -r "$CURSEFORGE_KEY_FILE" ]; then
  EFFORTLAUNCHER_CURSEFORGE_KEY=$(cat "$CURSEFORGE_KEY_FILE")
  export EFFORTLAUNCHER_CURSEFORGE_KEY
fi
# Без отладочных символов: с ними программа весит ~300 МБ, без — в разы меньше,
# а отлаживать установленную «для себя» версию незачем — для этого есть `tauri dev`.
export CARGO_PROFILE_DEV_DEBUG=false
export CARGO_PROFILE_DEV_STRIP=true
npm run tauri build -- --debug --no-bundle

APP="$HOME/.local/share/effortlauncher"
BIN="$HOME/.local/bin"
APPS="$HOME/.local/share/applications"
ICONS="$HOME/.local/share/icons/hicolor"
mkdir -p "$APP" "$BIN" "$APPS"

# Сначала во временный файл, потом переименование: так можно обновлять, даже пока
# лаунчер запущен (иначе «Text file busy»).
cp "$CARGO_TARGET_DIR/debug/effortlauncher" "$APP/effortlauncher.new"
chmod 755 "$APP/effortlauncher.new"
mv -f "$APP/effortlauncher.new" "$APP/effortlauncher"

cat > "$BIN/effortlauncher" <<EOF
#!/bin/sh
# effortlauncher — локальная отладочная сборка (поставлена scripts/install-local.sh).
# Пока нет входа через Microsoft, игра запускается без входа под этим ником.
export EFFORTLAUNCHER_DEV_OFFLINE="\${EFFORTLAUNCHER_DEV_OFFLINE:-$NICK}"
exec "$APP/effortlauncher" "\$@"
EOF
chmod 755 "$BIN/effortlauncher"

for size in 32x32 128x128; do
  mkdir -p "$ICONS/$size/apps"
  cp "src-tauri/icons/$size.png" "$ICONS/$size/apps/effortlauncher.png"
done
mkdir -p "$ICONS/256x256/apps" "$ICONS/512x512/apps" "$ICONS/scalable/apps"
cp "src-tauri/icons/128x128@2x.png" "$ICONS/256x256/apps/effortlauncher.png"
cp "src-tauri/icons/icon.png" "$ICONS/512x512/apps/effortlauncher.png"
cp "src-tauri/icons/icon.svg" "$ICONS/scalable/apps/effortlauncher.svg"

# StartupWMClass — имя окна (app_id на Wayland): по нему панель задач связывает окно с ярлыком.
cat > "$APPS/effortlauncher.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=effortlauncher
GenericName=Minecraft Launcher
Comment=Лаунчер Minecraft: Java Edition
Exec=$BIN/effortlauncher
Icon=effortlauncher
Terminal=false
Categories=Game;
Keywords=minecraft;launcher;
StartupWMClass=effortlauncher
EOF

echo
echo "Готово: effortlauncher в меню приложений и командой «effortlauncher» в терминале."
echo "Ник для игры без входа: $NICK. Удалить: sh scripts/uninstall-local.sh"

# Открытый лаунчер работает со старой копией в памяти — новая версия будет только после
# перезапуска.
if pgrep -f "^$APP/effortlauncher" > /dev/null 2>&1; then
  echo
  echo "Лаунчер сейчас открыт со старой версией — закрой его и открой заново."
fi
