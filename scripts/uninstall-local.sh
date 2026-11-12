#!/bin/sh
# Убирает то, что поставил scripts/install-local.sh. Данные лаунчера (инстансы, миры,
# скачанная игра, настройки) не трогает — они в ~/.local/share/dev.effortlauncher.launcher.
set -eu

rm -f "$HOME/.local/bin/effortlauncher" \
  "$HOME/.local/share/applications/effortlauncher.desktop"
rm -rf "$HOME/.local/share/effortlauncher"
for size in 32x32 128x128 256x256 512x512; do
  rm -f "$HOME/.local/share/icons/hicolor/$size/apps/effortlauncher.png"
done
rm -f "$HOME/.local/share/icons/hicolor/scalable/apps/effortlauncher.svg"

echo "effortlauncher убран из меню приложений и из ~/.local/bin."
