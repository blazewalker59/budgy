//! What's on screen.

pub mod icons;
pub mod overview;
pub mod sheet;
pub mod spending;
pub mod theme;
pub mod tiles;

use rune::{Cx, El, Spring, Transition, Tx, col, el, icon, row, text};

use rune_kit_core::{Kit, RollingText};

use crate::state::{State, Tab};
use theme::*;

/// The smallest thing a finger is asked to hit.
pub const TOUCH: f32 = 44.0;
const BAR_H: f32 = 56.0;

/// What a screen needs of this frame. Lengths are the phone's points over the text size.
#[derive(Clone, Copy)]
pub struct Frame {
    pub t: Theme,
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
    /// How much of the bottom the keyboard covers.
    pub keyboard: f32,
    /// Reduce Motion is on.
    pub still: bool,
}

impl Frame {
    /// Room at a list's end, so its last row clears the tabs.
    pub fn end(&self) -> f32 {
        self.bottom + BAR_H + 32.0
    }
}

/// A figure whose digits roll when it changes.
pub fn figure(key: impl Into<String>, value: String, font: rune::TextStyle, ink: rune::Color, f: Frame) -> El {
    let said = value.clone();
    RollingText::new(key, value).font(font).color(ink).reduced_motion(f.still).build(&Kit::neutral(f.t.dark)).label(said)
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let zoom = cx.system_text_scale().clamp(0.9, 1.4);
    cx.zoom(zoom);
    let [top, _, bottom, _] = cx.safe_area().map(|v| v / zoom);
    let (width, height) = cx.window_size();
    let f = Frame { t: theme(cx.system_dark()), width, height, top, bottom, keyboard: cx.keyboard_inset() / zoom, still: cx.is_reduced_motion() };
    let body = match s.tab {
        Tab::Overview => overview::view(s, f),
        Tab::Spending => spending::view(s, f),
    };
    col().key("root").w_full().h_full().fill(f.t.background).child(body).child(tabs(s, f)).children(undo(s, f)).children(sheet::view(s, f))
}

/// What was just done: Undo, and for one purchase, "Always" for its Store.
fn undo(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let d = s.filed.as_ref().filter(|_| s.sorted_here().is_none())?;
    let key = |key: &'static str, name: &'static str| {
        row().key(key).role("button").label(name).focusable(true).h(TOUCH).px(12.0).center().child(text(name).font(BODY_BOLD).color(t.background))
    };
    let mut bar = row().key("undo-bar").role("status").label(format!("{} is in {}", d.store, d.category)).w_full().pl(18.0).pr(8.0).min_h(54.0).gap(4.0).center_y().radius(27.0).fill(t.ink);
    let said = if d.always { format!("Always in {}", d.category) } else { format!("In {}", d.category) };
    bar = bar.child(text(said).font(BODY).color(t.background).truncate().w(0.0).grow(1.0).min_w(0.0));
    if !d.always {
        bar = bar.child(key("always", "Always").description(format!("Everything from {}, from now on", d.store)).on_press(
            |s: &mut State, tx: &mut Tx| s.always(tx),
        ));
    }
    bar = bar
        .child(key("undo", "Undo").on_press(|s: &mut State, tx: &mut Tx| s.undo(tx)))
        .transition(Transition::offset(0.0, 90.0))
        .motion(Spring::new(0.34, 0.0));
    Some(el().key("undo-place").pin(Some(12.0), None, Some(12.0), Some(f.bottom + BAR_H + 10.0)).raise().child(bar))
}

fn tabs(s: &State, f: Frame) -> El {
    let t = f.t;
    let all = [
        (Tab::Overview, "Overview", &icons::OVERVIEW),
        (Tab::Spending, "Spending", &icons::SPENDING),
    ];
    let mut r = row()
        .key("tabs")
        .role("tablist")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(BAR_H + f.bottom)
        .pb(f.bottom)
        .fill(t.surface)
        .border_sides([1.0, 0.0, 0.0, 0.0], t.border)
        .raise();
    for (tab, name, glyph) in all {
        let on = s.tab == tab;
        let ink = if on { t.accent } else { t.muted };
        r = r.child(
            col()
                .key(format!("tab-{name}"))
                .role("tab")
                .label(name)
                .checked(on)
                .focusable(true)
                .w(0.0)
                .grow(1.0)
                .h(BAR_H)
                .center()
                .gap(3.0)
                .child(icon(glyph, 24.0).color(ink))
                .child(text(name).font(TAB).color(ink))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    if s.tab == tab {
                        match tab {
                            Tab::Spending => tx.scroll_to_y("spending-scroll", 0.0),
                            _ => tx.scroll_to_y("overview-scroll", 0.0),
                        }
                    } else {
                        s.tab = tab;
                        tx.haptic(rune::Haptic::Selection);
                    }
                }),
        );
    }
    r
}
