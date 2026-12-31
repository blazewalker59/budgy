//! Budgy for iPhone.

pub mod demo;
pub mod model;
pub mod state;
pub mod ui;

use rune::{App, AppSpec, Tx};
use state::State;

fn poll(s: &mut State, _: f64, tx: &mut Tx) -> bool {
    s.poll(tx)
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
