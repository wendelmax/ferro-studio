#!/usr/bin/env bash
# Compila `ferro-wasm` para `wasm32-unknown-unknown` e monta o bundle
# estático pronto para publicar em `apps/web-playground/dist/`.

set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown -p ferro-wasm

dist_dir="apps/web-playground/dist"
mkdir -p "$dist_dir"

cp target/wasm32-unknown-unknown/release/ferro_wasm.wasm "$dist_dir/ferro_wasm.wasm"
cp apps/web-playground/index.html \
   apps/web-playground/style.css \
   apps/web-playground/app.mjs \
   apps/web-playground/icons.mjs \
   apps/web-playground/playground-core.mjs \
   apps/web-playground/ferro-language.mjs \
   apps/web-playground/file-system.mjs \
   apps/web-playground/desktop-download.mjs \
   apps/web-playground/lessons.mjs \
   apps/web-playground/favicon.svg \
   "$dist_dir/"
# A tela em execução usa os módulos compartilhados em apps/shared/designer/, sem as anotações de tipo.
node scripts/strip-designer-modules.mjs apps/web-playground/designer
mkdir -p "$dist_dir/designer"
cp apps/web-playground/designer/*.mjs "$dist_dir/designer/"

echo "Web Playground pronto em $dist_dir"
ls -lh "$dist_dir"
