//! Budgy for iPhone.

pub mod api;
#[cfg(target_os = "ios")]
pub mod auth_sheet;
pub mod connect;
pub mod demo;
pub mod model;
pub mod state;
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

pub fn build() -> App<State> {
    App::new(AppSpec {
        poll: Some(poll),
        fonts: ui::theme::FONTS,
        families: ("Figtree", "ui-monospace"),
        ..AppSpec::new("Budgy", (390.0, 844.0), State::demo, ui::view)
    })
}

pub fn run() {
    build().run();
}
