#!/bin/sh
# Assemble la version téléphone dans dist/page (moteur WebAssembly + écrans).
# Demande : rustup target add wasm32-unknown-unknown ; cargo install wasm-opt (facultatif)
set -e
cd "$(dirname "$0")/.."
RUSTFLAGS="-C target-feature=+simd128" cargo build --release --lib --target wasm32-unknown-unknown
mkdir -p dist/page
W=target/wasm32-unknown-unknown/release/labo_poker.wasm
if command -v wasm-opt >/dev/null; then
  wasm-opt -O3 --enable-simd --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals "$W" -o dist/page/moteur.wasm
else
  cp "$W" dist/page/moteur.wasm
fi
node --check web/page/question.js
cp web/app.js web/style.css web/page/* dist/page/
ls -l dist/page
