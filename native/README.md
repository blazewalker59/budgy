# Budgy for iPhone

Native, in Rust on [Rune](https://github.com/anomalyco/rune). It opens on a made-up Household (`src/demo`, written by the
API branch's `scripts/phone-demo.ts` from Budgy's own model code).

- `cargo test`: the state and the money's words.
- `cargo run -- --snap out.png --theme dark --size 320x568 --text-scale 1.4`: any screen, without a simulator. `scripts/*.json` tap through it
  (`--script`, `--strip`).
- `scripts/check.sh`: plays every script, and fails if a tap finds nothing there.
- `cargo build --profile measure`, then the same flags with `--fps 120`: how long frames take. Not `--release`: that opens a window.
- `ios/run.sh`: the simulator. `ios/testflight.sh --check`: an archive, checked. `--upload` sends it.

Totals come from the server. The app never adds them up, and shows a change's total only once the server has answered.
