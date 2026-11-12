#!/bin/sh
# Собирает effortlauncher и ставит его для текущего пользователя как обычное приложение:
# бинарник — в ~/.local/bin, иконки и ярлык (.desktop) — в ~/.local/share.
# После этого лаунчер виден в меню приложений (wofi, rofi, меню рабочего стола).
#
#   ./scripts/install-linux.sh              собрать и установить (или обновить)
#   ./scripts/install-linux.sh --uninstall  удалить; данные лаунчера (инстансы, скачанная игра) остаются
#
# Это установка «для себя», на той машине, где собрано. Сборки для раздачи другим людям
# делаются только в GitHub Actions (см. CLAUDE.md).
set -eu

cd "$(dirname "$0")/.."

BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
ICON_DIR="$DATA_DIR/icons/hicolor"
DESKTOP_FILE="$DATA_DIR/applications/effortlauncher.desktop"

refresh_caches() {
    # Не везде эти программы есть, и без них всё работает — просто меню обновится чуть позже.
    update-desktop-database "$DATA_DIR/applications" 2>/dev/null || true
    gtk-update-icon-cache -q -t "$ICON_DIR" 2>/dev/null || true
}

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$BIN_DIR/effortlauncher" "$DESKTOP_FILE" \
        "$ICON_DIR/32x32/apps/effortlauncher.png" \
        "$ICON_DIR/128x128/apps/effortlauncher.png" \
        "$ICON_DIR/256x256/apps/effortlauncher.png" \
        "$ICON_DIR/scalable/apps/effortlauncher.svg"
    refresh_caches
    echo "effortlauncher удалён. Данные остались в $DATA_DIR/dev.effortlauncher.launcher"
    exit 0
fi

echo "==> Зависимости фронтенда"
npm ci --no-audit --no-fund

# --no-bundle: нужен только сам бинарник, без сборки deb/AppImage.
echo "==> Сборка (первый раз — несколько минут)"
npm run tauri build -- --no-bundle

echo "==> Установка в $BIN_DIR"
install -Dm755 src-tauri/target/release/effortlauncher "$BIN_DIR/effortlauncher"
install -Dm644 src-tauri/icons/32x32.png "$ICON_DIR/32x32/apps/effortlauncher.png"
install -Dm644 src-tauri/icons/128x128.png "$ICON_DIR/128x128/apps/effortlauncher.png"
install -Dm644 "src-tauri/icons/128x128@2x.png" "$ICON_DIR/256x256/apps/effortlauncher.png"
install -Dm644 assets/logo.svg "$ICON_DIR/scalable/apps/effortlauncher.svg"

# Имя файла и StartupWMClass совпадают с именем программы: по ним Wayland и X11
# понимают, что открытое окно — это вот это приложение, и показывают его иконку.
mkdir -p "$(dirname "$DESKTOP_FILE")"
cat > "$DESKTOP_FILE" <<DESKTOP
[Desktop Entry]
Type=Application
Name=effortlauncher
Comment=Лаунчер для Minecraft: Java Edition
Exec=$BIN_DIR/effortlauncher
Icon=effortlauncher
Terminal=false
Categories=Game;
StartupWMClass=effortlauncher
DESKTOP
refresh_caches

echo
echo "Готово. Ищи «effortlauncher» в меню приложений или запусти: $BIN_DIR/effortlauncher"
