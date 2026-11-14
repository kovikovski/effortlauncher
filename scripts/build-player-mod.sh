#!/bin/sh
# Собирает мод «плеер в игре» (папка mod/) и кладёт jar в лаунчер: src-tauri/resources/player/.
# Лаунчер вшивает его в себя (src-tauri/src/player.rs) и подкладывает в сборки с плеером.
#
# Gradle сам скачает JDK 25 для компиляции; запускается он на любой Java 17+ — по умолчанию
# берём JAVA_HOME, если там есть Java, иначе ту, что лаунчер скачал для игры (Java 21 от Mojang).
set -eu
cd "$(dirname "$0")/.."

# JAVA_HOME может указывать в пустоту (на Gentoo без системной Java — current-system-vm).
if [ ! -x "${JAVA_HOME:-/nonexistent}/bin/java" ]; then
  JAVA_HOME=
  for dir in "$HOME/.local/share/dev.effortlauncher.launcher/java/java-runtime-delta" \
             "$HOME/.local/share/dev.effortlauncher.launcher/java/java-runtime-epsilon"; do
    if [ -x "$dir/bin/java" ]; then JAVA_HOME=$dir; break; fi
  done
fi
[ -n "${JAVA_HOME:-}" ] || { echo "Нужна Java 17+: задай JAVA_HOME или запусти игру из лаунчера разок"; exit 1; }
export JAVA_HOME

(cd mod && ./gradlew build --console=plain --quiet)
mkdir -p src-tauri/resources/player
cp mod/build/libs/effortlauncher-player-forge-26.2-*.jar src-tauri/resources/player/effortlauncher-player-forge-26.2.jar
echo "Готово: src-tauri/resources/player/effortlauncher-player-forge-26.2.jar"
