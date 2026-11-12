#!/bin/sh
# Собирает шрифты интерфейса в src/fonts/ из npm-пакетов @fontsource (лицензия OFL 1.1).
#
# Зачем: пакеты кладут шрифт целиком — у Iosevka это ~1 МБ на начертание, да ещё
# запасной формат .woff рядом. Нашим движкам (WebKitGTK, WebView2) хватает .woff2,
# а символов нужно немного: латиница, кириллица, знаки и «терминальные» символы.
#
#   JetBrains Mono — подмножества latin и cyrillic из пакета, как есть;
#   Iosevka        — урезается до того же набора;
#   Effort Symbols — только символы (рамки, блоки █░▌, стрелки, ●○▶, ❯✗) из Iosevka.
#                    В JetBrains Mono из пакета их нет, без этого они брались бы из
#                    системного шрифта — и у каждого человека выглядели бы по-своему.
#
# Нужен fonttools с brotli:  python3 -m venv /tmp/fontenv && /tmp/fontenv/bin/pip install fonttools brotli
# Запуск из корня проекта:   PYFTSUBSET=/tmp/fontenv/bin/pyftsubset sh scripts/fonts.sh
set -eu

PYFTSUBSET=${PYFTSUBSET:-pyftsubset}
SRC=node_modules/@fontsource
OUT=src/fonts

# Латиница с Latin-1 и Latin Extended-A, кириллица (+ украинская Ґ), типографские знаки, №, €.
TEXT="U+0000-017F,U+0400-045F,U+0490-0491,U+2010-2027,U+2030-203A,U+20AC,U+2116"
# Стрелки, рамки, блоки, геометрические фигуры, дингбаты (❯ ✗).
SYMBOLS="U+2190-21FF,U+2500-25FF,U+2700-27BF"

mkdir -p "$OUT"

for weight in 400 700; do
  for subset in latin cyrillic; do
    cp "$SRC/jetbrains-mono/files/jetbrains-mono-$subset-$weight-normal.woff2" \
      "$OUT/jetbrains-mono-$subset-$weight.woff2"
  done
  "$PYFTSUBSET" "$SRC/iosevka/files/iosevka-latin-$weight-normal.woff2" \
    --unicodes="$TEXT,$SYMBOLS" --flavor=woff2 --output-file="$OUT/iosevka-$weight.woff2"
done

"$PYFTSUBSET" "$SRC/iosevka/files/iosevka-latin-400-normal.woff2" \
  --unicodes="$SYMBOLS" --flavor=woff2 --output-file="$OUT/effort-symbols.woff2"

# OFL требует, чтобы лицензия ехала вместе со шрифтом.
cp "$SRC/jetbrains-mono/LICENSE" "$OUT/OFL-JetBrainsMono.txt"
cp "$SRC/iosevka/LICENSE" "$OUT/OFL-Iosevka.txt"

ls -l "$OUT"
