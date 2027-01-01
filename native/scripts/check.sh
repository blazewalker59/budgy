#!/bin/sh
# Plays every script here without a window, and fails if one taps something that isn't there.
set -e
cd "$(dirname "$0")/.."
cargo build -q
out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
for f in scripts/*.json; do
  name="$(basename "$f" .json)"
  if ! ./target/debug/budgy-phone --script "$f" --snap "$out/$name.png" --at 11 >"$out/log" 2>&1 || [ ! -s "$out/$name.png" ]; then
    echo "FAIL $name: $(grep -m1 '^script' "$out/log" || tail -1 "$out/log")"
    exit 1
  fi
  echo "ok $name"
done
python3 scripts/spoken.py
python3 scripts/texts.py
