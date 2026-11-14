#!/bin/sh
# Собирает шрифты интерфейса в src/fonts/ из npm-пакетов @fontsource (лицензия OFL 1.1).
#
# Формат — WOFF, а не WOFF2. WebKitGTK может быть собран без библиотеки woff2 (так у
# разработчика на Gentoo): тогда ни один .woff2 не загружается, и интерфейс молча
# рисуется системным шрифтом. WOFF движок разбирает сам, без внешних библиотек;
# WebView2 на Windows понимает оба. По размеру на наших подмножествах разница мала.
#
# Зачем урезать: пакеты кладут шрифт целиком — у Iosevka это ~1 МБ на начертание.
# Символов нужно немного: латиница, кириллица, знаки и «терминальные» символы.
#
#   JetBrains Mono, IBM Plex Mono, Fira Code, Source Code Pro
#                  — подмножества latin и cyrillic из пакетов, как есть;
#   Iosevka        — урезается до того же набора;
#   Effort Symbols — только символы (рамки, блоки █░▌, стрелки, ●○▶, ❯✗) из Iosevka.
#                    В остальных шрифтах из пакетов их нет, без этого они брались бы из
#                    системного шрифта — и у каждого человека выглядели бы по-своему.
#
# Нужен fonttools:         python3 -m venv /tmp/fontenv && /tmp/fontenv/bin/pip install fonttools
# Запуск из корня проекта:  PYFTSUBSET=/tmp/fontenv/bin/pyftsubset sh scripts/fonts.sh
set -eu

PYFTSUBSET=${PYFTSUBSET:-pyftsubset}
SRC=node_modules/@fontsource
OUT=src/fonts

# Латиница с Latin-1 и Latin Extended-A, кириллица (+ украинская Ґ), типографские знаки, №, €.
TEXT="U+0000-017F,U+0400-045F,U+0490-0491,U+2010-2027,U+2030-203A,U+20AC,U+2116"
# Стрелки, рамки, блоки, геометрические фигуры, дингбаты (❯ ✗).
SYMBOLS="U+2190-21FF,U+2500-25FF,U+2700-27BF"

mkdir -p "$OUT"
rm -f "$OUT"/*.woff2

for font in jetbrains-mono ibm-plex-mono fira-code source-code-pro; do
  for weight in 400 700; do
    for subset in latin cyrillic; do
      cp "$SRC/$font/files/$font-$subset-$weight-normal.woff" "$OUT/$font-$subset-$weight.woff"
    done
  done
done

for weight in 400 700; do
  "$PYFTSUBSET" "$SRC/iosevka/files/iosevka-latin-$weight-normal.woff" \
    --unicodes="$TEXT,$SYMBOLS" --flavor=woff --output-file="$OUT/iosevka-$weight.woff"
done

"$PYFTSUBSET" "$SRC/iosevka/files/iosevka-latin-400-normal.woff" \
  --unicodes="$SYMBOLS" --flavor=woff --output-file="$OUT/effort-symbols.woff"

# OFL требует, чтобы лицензия ехала вместе со шрифтом.
cp "$SRC/jetbrains-mono/LICENSE" "$OUT/OFL-JetBrainsMono.txt"
cp "$SRC/iosevka/LICENSE" "$OUT/OFL-Iosevka.txt"
cp "$SRC/ibm-plex-mono/LICENSE" "$OUT/OFL-IBMPlexMono.txt"
cp "$SRC/fira-code/LICENSE" "$OUT/OFL-FiraCode.txt"
cp "$SRC/source-code-pro/LICENSE" "$OUT/OFL-SourceCodePro.txt"

ls -l "$OUT"
