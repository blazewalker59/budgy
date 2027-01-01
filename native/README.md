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

## Signed in, without anyone's real budget

- `src/live.rs` reads and saves; `src/store.rs` is the phone's own copy. `cargo test two_phones -- --ignored` runs two Members' phones against a
  local Worker (`BUDGY_TEST_URL`, `BUDGY_TEST_A`, `BUDGY_TEST_B`).
- A simulator build made with `TOUR=` set takes `BUDGY_URL` and `BUDGY_TOKEN` when launched (`SIMCTL_CHILD_…`). A shipped build takes neither.

## Changing how it looks

- `src/ui/theme.rs` has the colours, type, room (`space`), roundness (`shape`) and movement (`motion`), each named for what it's for.
- `Thing` is what something on screen is (a purchase, a Category, a bill, pay, a rule, an Account, Money in), and `Theme::look` is how each looks.
- `src/ui/parts.rs` draws them: `total`, `heading`, `thing` (a row), `card`, `action`, `danger`, `main_action`, `answer`, `choose`, `fact`, `page`.
  A screen says what's there; it doesn't say how it looks.
