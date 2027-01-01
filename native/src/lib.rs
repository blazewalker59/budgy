//! Budgy for iPhone.

pub mod accounts;
mod api;
#[cfg(target_os = "ios")]
pub mod auth_sheet;
pub mod connect;
pub mod demo;
pub mod house;
pub mod banks;
pub mod lens;
pub mod live;
pub mod model;
pub mod plan;
pub mod rules;
#[cfg(target_os = "ios")]
mod share;
pub mod state;
mod store;
#[cfg(feature = "tour")]
mod tour;
pub mod ui;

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
    s.poll(tx) || toured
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
        s
    } else if rune::is_headless() || touring {
        let mut s = State::demo();
        // A long-lived Household's list, to time.
        if let Some(n) = std::env::var("BUDGY_MANY").ok().and_then(|n| n.parse::<usize>().ok()) {
            let some = s.purchases.items.clone();
            s.purchases.items = (0..n).map(|i| model::Purchase { id: format!("many{i}"), ..some[i * some.len() / n].clone() }).collect();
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
    let app = build();
    live::install(app.handle());
    app.run();
}
