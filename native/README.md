# Budgy for iPhone

Native, in Rust on [Rune](https://github.com/anomalyco/rune). It opens on a made-up Household (`src/demo`, written by the
API branch's `scripts/phone-demo.ts` from Budgy's own model code).

- `cargo test`: the state and the money's words.
- `cargo run -- --snap out.png --theme dark --size 320x568 --text-scale 1.4`: any screen, without a simulator. `scripts/*.json` tap through it
  (`--script`, `--strip`).
- `scripts/check.sh`: plays every script, and fails if a tap finds nothing there.
- `python3 scripts/spoken.py`: what VoiceOver has to go on, on every screen; `--say SCREEN` prints one as it's read. `scripts/texts.py` is the same for
  what's drawn. `check.sh` runs both; on GitHub only the smallest phone's layouts.
- `cargo build --profile measure`, then the same flags with `--fps 120`: how long frames take. Not `--release`: that opens a window.
- `ios/run.sh`: the simulator. `ios/testflight.sh --check`: an archive, checked. `--upload` sends it.

`python3 scripts/texts.py [SCREEN…]` is part of it: every screen in `src/screens.rs`, with the demo's data and with long
names, large amounts and dates in other years, on three phones at three text sizes, and as if today were the first or
last day of a year, a month's last day or Feb 29. It fails when a text is drawn over another, or over an icon, button or
bar, touches one or is cut off at the side. Add a new screen to `src/screens.rs`. `scripts/days` is the demo on those
days: `bun scripts/phone-demo.ts native/scripts/days/2027-01-01 2027-01-01` from the repository's root.

Every date is written by `model::day`, which says its year only when it's more than 11 months away.

Totals come from the server. The app never adds them up, and shows a change's total only once the server has answered.

## Signed in, without anyone's real budget

- `src/live.rs` reads and saves; `src/store.rs` is the phone's own copy. `cargo test two_phones -- --ignored` runs two Members' phones against a
  local Worker (`BUDGY_TEST_URL`, `BUDGY_TEST_A`, `BUDGY_TEST_B`). `someone_new` starts a Household and has another join, on a database where
  neither is in one.
- A simulator build made with `TOUR=` set takes `BUDGY_URL` and `BUDGY_TOKEN` when launched (`SIMCTL_CHILD_…`). A shipped build takes neither.

## Changing how it looks

- `src/ui/theme.rs` has the colours, type, room (`space`), roundness (`shape`) and movement (`motion`), each named for what it's for.
- `Thing` is what something on screen is (a purchase, a Category, a bill, pay, a rule, an Account, Money in), and `Theme::look` is how each looks.
- `src/ui/parts.rs` draws them: `total`, `heading`, `thing` (a row), `card`, `action`, `danger`, `main_action`, `answer`, `choose`, `fact`, `page`.
  A screen says what's there; it doesn't say how it looks.

### Black, with blue on it

Approved and standing. `src/ui/palette.rs` holds every colour; its tests hold most of this.

- Dark is a black ground with near-black greys on it, grey lines, white words and figures. Light is white and light greys with near-black words. No navy surface, and no purple anywhere but a label someone named violet.
- Blue is the contrast: the main button, what's chosen, what presses, focus, progress, and a chart's leading line or chosen bar. Ice, the pale one, is its only helper. Never a tint behind a row or a card, never a figure that doesn't press.
- It stays a small share of a screen, under about 5% of it. Ordinary bars are grey (`bar`), a figure that's fine is plain (`good`).
- Over is a warm red. Need, Nice to have, Fluff and bills keep their own colours, quieter than the blue.
- The icon is the same: a black ground, a white ring, a blue part (`ios/icon.svg`), with a tinted one in greys. The launch screen and sign-in have the ring.

### No explaining text

If a screen needs a sentence to make sense, its design is wrong: fix the label, the order or the control, not the wording.

- Labels, values and buttons only. No hint under a heading, no line on what a control does, no "tap to…", no note on how something is counted, no reassurance.
- Words stay only where someone would lose something or be stuck without them, in one short line: what deleting something takes with it, what an error needs done, that a code won't be shown again, an empty screen ("No bills yet" and its button), and steps done outside the app (a bank connection, a Shortcut).
- What the eye gets from the design, a VoiceOver label still says.

### Dense by default

- Count what a screen shows before and after changing it: purchases, Categories, bills, Accounts at 402x874. Fewer needs a reason.
- Say each fact once. What a filter, a heading or the row above already says isn't said again; the room goes to something that isn't on screen yet, like a note.
- One line is the default (44 pt, the least a finger needs). A second line only when the two facts don't fit on one, or at large text (`Frame::tight`, `Frame::narrow`).
- A day's total only when the day has two purchases or more. A heading holds its own columns, and a Category's bar is its separator.
- No arrow on a row that's plainly tappable, no big button where a small one beside its figure will do.
- The room comes from removing things. Type stays the sizes in `theme.rs`, and parts stay `space::PARTS` apart with a ruled heading, so groups never run together.

`BUDGY_ONE=1` is a real list's shape (one Store, one purchase a day), made up; `BUDGY_SAFE=1` leaves an iPhone's own room at the top and bottom.
