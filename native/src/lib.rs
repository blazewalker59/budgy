//! Budgy for iPhone.

pub mod accounts;
mod api;
#[cfg(target_os = "ios")]
pub mod auth_sheet;
pub mod connect;
pub mod demo;
pub mod explore;
pub mod glance;
mod house;
pub mod banks;
pub mod bills;
pub mod card;
pub mod lens;
pub mod live;
pub mod looks;
pub mod model;
pub mod plan;
pub mod rules;
mod screens;
pub mod setup;
pub mod search;
#[cfg(target_os = "ios")]
mod share;
pub mod state;
mod store;
#[cfg(feature = "tour")]
mod tour;
pub mod ui;
pub mod updates;
pub mod wallet;

use rune::{App, AppSpec, Tx};
use state::State;

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    #[cfg(feature = "tour")]
    let toured = {
        static AT: std::sync::Mutex<(usize, Option<f64>)> = std::sync::Mutex::new((0, None));
        let mut at = AT.lock().unwrap();
        let (done, start) = &mut *at;
        tour::play(s, done, start, tx)
    };
    #[cfg(not(feature = "tour"))]
    let toured = false;
    let shown = screens::play(s, tx);
    let changed = s.poll(tx) || toured || shown;
    ui::stage::poll(tx);
    changed
}

/// The demo without a window (screenshots) and in recordings; the person's own budget in the app.
fn first() -> State {
    let touring = cfg!(feature = "tour") && std::env::var("BUDGY_TOUR").is_ok_and(|t| !t.is_empty() && t != "sign-in") && std::env::var("BUDGY_TOKEN").is_err();
    let door = rune::is_headless() && std::env::var("BUDGY_DOOR").is_ok();
    if door {
        let mut s = State::empty();
        s.live.auth = live::Auth::Out(None);
        // Signed in, in no Household.
        if std::env::var("BUDGY_DOOR").is_ok_and(|d| d == "join") {
            (s.live.auth, s.live.homeless, s.live.joins) = (live::Auth::In, true, true);
        }
        // And may start one.
        if std::env::var("BUDGY_DOOR").is_ok_and(|d| d == "start") {
            (s.live.auth, s.live.homeless, s.live.joins, s.live.starts) = (live::Auth::In, true, true, true);
            s.begin_start("Sam Example");
        }
        // Signed in, with nothing to show: Budgy's doing, or the connection's.
        if let Ok(why @ ("stuck" | "offline")) = std::env::var("BUDGY_DOOR").as_deref() {
            (s.live.auth, s.live.offline, s.live.trouble) = (live::Auth::In, true, (why == "stuck").then(|| "OV-S503".into()));
        }
        s
    } else if rune::is_headless() || touring {
        let mut s = State::demo();
        // A long-lived Household's list, to time.
        if let Some(n) = std::env::var("BUDGY_MANY").ok().and_then(|n| n.parse::<usize>().ok()) {
            let some = s.purchases.items.clone();
            s.purchases.items = (0..n).map(|i| model::Purchase { id: format!("many{i}"), ..some[i * some.len() / n].clone() }).collect();
            s.relist();
        }
        // A phone that hasn't had its Plan or Accounts yet.
        if std::env::var("BUDGY_BARE").is_ok() {
            (s.plan, s.accounts) = (None, None);
            s.live.missing = vec![(live::Part::Accounts, "AC-D".into()), (live::Part::Overview, "OV-S503".into())];
        }
        // One Store, one purchase most days: a real list's shape, made up.
        if std::env::var("BUDGY_ONE").is_ok() {
            let (kind, other) = (s.purchases.items.iter().find(|p| p.category == "Groceries").cloned().unwrap(), s.purchases.items.clone());
            let mut days: Vec<String> = (1..=17).rev().map(|d| format!("2026-12-{d:02}")).chain((1..=30).rev().map(|d| format!("2026-11-{d:02}"))).collect();
            days.retain(|d| !d.ends_with('4'));
            let shop = days.into_iter().enumerate().map(|(i, date)| model::Purchase { id: format!("one{i}"), date, store: "Corner Pantry".into(), category: "Groceries".into(), amount: [1843, 6210, 942, 12784, 3115, 2260, 7431][i % 7], note: (i % 6 == 2).then(|| "Birthday dinner".into()), ..kind.clone() });
            s.purchases.items = shop.chain(other.into_iter().filter(|p| p.category != "Groceries")).collect();
            s.purchases.items.sort_by(|a, b| b.date.cmp(&a.date));
            s.lens = lens::Lens::category("Groceries");
            s.relist();
        }
        s
    } else {
        State::boot()
    }
}

pub fn build() -> App<State> {
    App::new(AppSpec {
        poll: Some(poll),
        fonts: ui::theme::FONTS,
        families: ("Figtree", "ui-monospace"),
        ..AppSpec::new("Budgy", (390.0, 844.0), first, ui::view)
    })
    .on_open_url(|s: &mut State, url: &str, tx: &mut Tx| s.open_link(url, tx))
}

pub fn run() {
    setup::load_shade();
    let app = build();
    live::install(app.handle());
    app.run();
}
