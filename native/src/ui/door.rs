//! The way in, and the sheet that says whose budget this is.

use rune::{Color, El, ScrollSpec, TextStyle, Transition, Tx, col, el, icon, row, text};

use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, icons};
use crate::live::{Auth, unix_now};
use crate::state::State;

const EDGE: f32 = 24.0;

/// "Offline", and how old the figures are once that's a while.
pub fn offline(at: u64) -> String {
    let since = match unix_now().saturating_sub(at) / 60 {
        _ if at == 0 => return "Offline".into(),
        0..2 => return "Offline".into(),
        m @ 2..60 => format!("{m} min"),
        m @ 60..1440 => format!("{} hr", m / 60),
        m if m < 2880 => "1 day".into(),
        m => format!("{} days", m / 1440),
    };
    format!("Offline, {since} old")
}

fn wide(key: &'static str, name: &'static str, main: bool, mark: Option<El>, f: Frame) -> El {
    let t = f.t;
    row()
        .key(key)
        .role("button")
        .label(name)
        .focusable(true)
        .w_full()
        .min_h(54.0)
        .px(14.0)
        .py(8.0)
        .center()
        .gap(10.0)
        .radius(18.0)
        .fill(if main { t.accent } else { t.accent_soft })
        .press_scale(motion::PRESS_ROW)
        .children(mark)
        .child(text(name).font(BODY_BOLD).color(if main { t.on_accent } else { t.accent }).wrap().shrink().min_w(0.0))
}

/// Everything there is before a budget is on screen; None once one is.
pub fn view(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let page = || col().key("door").role("main").w_full().h_full().px(EDGE).pt(f.top + 24.0).pb(f.bottom.max(20.0) + 12.0);
    let words = |w: String| text(w).font(BODY).color(t.muted).wrap();
    match &s.live.auth {
        Auth::Demo => None,
        // A moment, while the phone looks for its own copy.
        Auth::Checking => Some(el()),
        Auth::In if s.live.homeless => Some(
            page()
                .justify_center()
                .gap(16.0)
                .child(text("You're not in a Household yet").role("heading").font(TITLE).color(t.ink).wrap())
                .child(words("Open your invitation, or set one up at budgy.bid. It shows here by itself.".into()))
                .child(el().h(8.0))
                .child(wide("sign-out", "Sign out", false, None, f).on_press(|s: &mut State| s.sign_out())),
        ),
        Auth::In if s.months.is_empty() => Some(
            page()
                .center()
                .gap(16.0)
                .child(text(if s.live.offline { "Can't reach Budgy" } else { "Getting your budget…" }).role("status").font(HEAD).color(t.ink))
                .children(s.live.offline.then(|| words("It keeps trying.".into())))
                .children(s.live.offline.then(|| wide("sign-out", "Sign out", false, None, f).on_press(|s: &mut State| s.sign_out()))),
        ),
        Auth::In => None,
        Auth::Out(_) | Auth::Waiting => {
            // What the app is about, in its own terms: a month, and where today is in it.
            let bar = el()
                .w_full()
                .h(18.0)
                .radius(9.0)
                .fill(t.border)
                .a11y_hidden()
                .child(el().absolute(0.0, 0.0).h_full().w_frac(0.56).radius(9.0).fill(t.accent))
                .child(el().absolute_frac(0.64, 0.0).mt(-6.0).size(3.0, 30.0).radius(1.5).fill(t.ink));
            let top = col()
                .w_full()
                .gap(22.0)
                .child(text("Budgy").role("heading").font(TextStyle::new(60.0, 700.0).tracking(-2.2)).color(t.ink))
                .child(bar);
            let mut foot = col().w_full().gap(12.0);
            if s.live.auth == Auth::Waiting {
                foot = foot
                    .child(words("Signing you in…".into()).key("waiting").role("status"))
                    .child(wide("sign-in-cancel", "Cancel", false, None, f).on_press(|s: &mut State| s.cancel_sign_in()));
            } else {
                if let Auth::Out(Some(why)) = &s.live.auth {
                    foot = foot.child(text(why.clone()).key("why").role("alert").font(BODY).color(t.over).wrap());
                }
                let g = el().size(26.0, 26.0).radius(13.0).center().fill(Color::WHITE).child(icon(&icons::GOOGLE, 17.0));
                foot = foot
                    .child(wide("sign-in", "Continue with Google", true, Some(g), f).on_press(|s: &mut State| s.sign_in()))
                    .child(wide("try-demo", "Try the demo", false, None, f).on_press(|s: &mut State, tx: &mut Tx| s.start_over(tx)));
            }
            // Large text on a small phone scrolls.
            Some(
                page().child(
                    col()
                        .key("door-scroll")
                        .w_full()
                        .h(0.0)
                        .grow(1.0)
                        .scroll(ScrollSpec::default())
                        .child(col().w_full().min_h(f.height - f.top - f.bottom.max(20.0) - 40.0).child(el().grow(0.8)).child(top).child(el().min_h(32.0).grow(1.2)).child(foot)),
                ),
            )
        }
    }
}

/// Whose budget this is, and the way out.
pub fn account(s: &State, f: Frame) -> Vec<El> {
    if !s.account {
        return vec![];
    }
    let t = f.t;
    let mut inside = col().w_full().px(20.0).pt(26.0).gap(18.0);
    if s.is_live() {
        let me = s.live.me.as_ref();
        let name = me.and_then(|m| m.household.as_ref()).map_or("Your Household".into(), |h| h.name.clone());
        let mut who = col().w_full().gap(4.0).child(text(name).role("heading").font(HEAD).color(t.ink).wrap());
        if let Some(m) = me {
            who = who.child(text(m.email.clone()).font(BODY).color(t.muted).wrap());
        }
        inside = inside.child(who);
        // Signing out leaves these behind.
        let n = s.live.saves.len();
        if n > 0 {
            let words = if n == 1 { "1 change isn't saved yet.".into() } else { format!("{n} changes aren't saved yet.") };
            inside = inside.child(text(words).font(BODY).color(t.over).wrap());
        }
        inside = inside.child(wide("sign-out", "Sign out", false, None, f).on_press(|s: &mut State| s.sign_out()));
    } else {
        inside = inside
            .child(text("Demo").role("heading").font(HEAD).color(t.ink))
            .child(
                col()
                    .w_full()
                    .gap(12.0)
                    .child(wide("leave-demo", "Sign in", true, None, f).on_press(|s: &mut State| {
                        *s = State::empty();
                        s.live.auth = Auth::Out(None);
                    }))
                    .child(wide("restart", "Restart demo", false, None, f).on_press(|s: &mut State, tx: &mut Tx| s.start_over(tx))),
            );
    }
    let slide = motion::SHEET_IN;
    let panel = col()
        .key("account-sheet")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .raise()
        .role("dialog")
        .label("Account")
        .modal(true, |s: &mut State| s.account = false)
        .pb(f.bottom + 20.0)
        .corners([shape::SHEET, shape::SHEET, 0.0, 0.0])
        .fill(t.surface)
        .child(inside)
        .child(row().h(TOUCH / 4.0))
        .transition(Transition::offset(0.0, 320.0))
        .transition_motion(slide, motion::SHEET_OUT);
    let scrim = el()
        .key("account-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .raise()
        .a11y_hidden()
        .fill(Color::BLACK.alpha(if t.dark { 0.55 } else { 0.32 }))
        .on_press(|s: &mut State| s.account = false)
        .focusable(false);
    vec![scrim, panel]
}
