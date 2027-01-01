//! Plays a few taps by itself, for recordings in the simulator, where nothing else can tap without taking the Mac's
//! mouse. Only with the `tour` feature, which no shipped build has.

use rune::Tx;

use crate::state::{Page, State, Tab};

const WIDTH: f32 = 390.0;

type Step = (f64, fn(&mut State, &mut Tx));

fn steps() -> &'static [Step] {
    match std::env::var("BUDGY_TOUR").as_deref() {
        Ok("categorize") => &[
            (3.0, |s, tx| s.categorize_top("Shopping", tx)),
            (5.0, |s, tx| s.categorize_top("Household", tx)),
            (7.0, |s, tx| s.undo(tx)),
        ],
        Ok("move") => &[
            (3.0, |s, _| s.tab = Tab::Spending),
            (4.2, |s, tx| s.open_sheet("demo00477", tx)),
            (6.0, |s, tx| s.move_one("demo00477", "Household", tx)),
            (8.0, |s, tx| s.always(tx)),
        ],
        Ok("sheet") => &[(1.0, |s, _| s.tab = Tab::Spending), (1.5, |s, tx| s.open_sheet("demo00477", tx))],
        Ok("note") => &[
            (1.0, |s, _| s.tab = Tab::Spending),
            (1.5, |s, tx| s.open_sheet("demo00477", tx)),
            (3.0, |_, tx| tx.focus("note", false)),
            (8.0, |_, tx| tx.blur()),
        ],
        Ok("spending") => &[(1.0, |s, _| s.tab = Tab::Spending)],
        Ok("halves") => &[
            (3.0, |s, _| s.tab = Tab::Spending),
            (5.0, |s, tx| s.tap_bar("Groceries", tx)),
            (7.0, |s, tx| s.use_chart(crate::explore::Chart::Accounts, tx)),
            (9.0, |s, tx| s.use_chart(crate::explore::Chart::Months, tx)),
            (11.0, |s, tx| s.use_size(crate::explore::Size::Small, tx)),
            (13.0, |s, tx| s.use_size(crate::explore::Size::Half, tx)),
        ],
        Ok("sign-in") => &[(2.0, |s, _| s.sign_in())],
        Ok("order") => &[
            (2.0, |s, _| s.tab = Tab::Spending),
            (3.5, |s, _| s.ordering = true),
            (4.5, |s, tx| s.order_by(crate::state::Order::Largest, tx)),
            (6.5, |s, tx| s.order_by(crate::state::Order::Store, tx)),
        ],
        Ok("all") => &[
            (2.0, |s, tx| s.categorize_top("Shopping", tx)),
            (2.2, |s, tx| s.categorize_top("Household", tx)),
            (2.4, |s, tx| s.categorize_top("Kids", tx)),
            (2.6, |s, tx| s.categorize_top("Kids", tx)),
            (2.8, |s, tx| s.categorize_top("Kids", tx)),
            (3.0, |s, tx| s.categorize_top("Kids", tx)),
            (3.2, |s, tx| s.categorize_top("Kids", tx)),
            (3.4, |s, tx| s.categorize_top("Kids", tx)),
            (7.0, |s, tx| s.start_over(tx)),
        ],
        Ok("month") => &[
            (3.0, |s, tx| s.turn_to(s.at - 1, WIDTH, false, tx)),
            (4.2, |s, tx| s.turn_to(s.at - 1, WIDTH, false, tx)),
            (5.4, |s, tx| s.turn_to(s.at + 1, WIDTH, false, tx)),
        ],
        // Every screen, three seconds each, to compare with how it was drawn.
        Ok("look") => &[
            (6.0, |s, tx| s.categorize_top("Shopping", tx)),
            (9.0, |s, _| s.tab = Tab::Spending),
            (12.0, |s, tx| s.open_sheet("demo00477", tx)),
            (15.0, |s, tx| s.close_sheet(tx)),
            (15.5, |s, _| s.lens_form(false)),
            (18.0, |s, _| s.form = None),
            (18.5, |s, tx| s.open_rules(tx)),
            (21.0, |s, tx| s.back(tx)),
            (21.5, |s, _| s.tab = Tab::Plan),
            (24.0, |s, _| s.on_bills = true),
            (27.0, |s, tx| s.open_category("Groceries", tx)),
            (30.0, |s, tx| s.back(tx)),
            (30.5, |s, _| s.tab = Tab::Accounts),
            (33.0, |s, _| s.on_money = true),
            (36.0, |s, tx| s.open_banks(tx)),
            (39.0, |s, tx| s.back(tx)),
            (39.5, |s, tx| s.open_house(tx)),
        ],
        _ => &[],
    }
}

/// Does the step that's due. `done` counts them.
pub fn play(s: &mut State, done: &mut usize, start: &mut Option<f64>, tx: &mut Tx) -> bool {
    let now = tx.clock();
    let t0 = *start.get_or_insert(now);
    let Some((at, step)) = steps().get(*done) else { return false };
    if now < t0 + at {
        tx.wake_at(t0 + at);
        return false;
    }
    *done += 1;
    tx.animated();
    step(s, tx);
    if let Some((next, _)) = steps().get(*done) {
        tx.wake_at(t0 + next);
    }
    true
}
