//! The way in.

use rune::{Color, El, ScrollSpec, TextStyle, Tx, col, el, icon, row, text};

use super::theme::{motion, shape, *};
use super::{Frame, icons};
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

pub fn wide(key: &'static str, name: &'static str, main: bool, mark: Option<El>, f: Frame) -> El {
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
        .radius(shape::MAIN)
        .fill(if main { t.accent } else { Color::TRANSPARENT })
        .border(if main { 0.0 } else { 1.0 }, t.outline)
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
                .pb(if f.keyboard > f.bottom { f.keyboard + 12.0 } else { f.bottom.max(20.0) + 12.0 })
                .justify_center()
                .gap(16.0)
                .child(text(if s.may_start().is_some() { "Start your budget" } else { "You're not in a Household yet" }).role("heading").font(TITLE).color(t.ink).wrap())
                .child(words(if s.may_start().is_some() { "Your Household is who shares it. You can invite someone once it's started." } else if s.live.joins { "Ask someone in yours to invite you." } else { "Open your invitation, or set one up at budgy.bid. It shows here by itself." }.into()))
                .children(s.may_start().map(|_| super::setup::start(s, f)))
                .children((s.live.joins && s.may_start().is_none()).then(|| super::house::join(s, f)))
                .children((s.live.starts && s.may_start().is_none() && s.asking.busy.is_none() && f.keyboard <= f.bottom).then(|| {
                    wide("start-instead", "Start one instead", false, None, f).on_press(|s: &mut State| {
                        (s.asking.link, s.asking.invited, s.asking.why) = (rune::TextEdit::new(""), None, None);
                        if let Some(x) = &mut s.starting {
                            x.invited = false;
                        }
                    })
                }))
                // Typing, what's typed has the room.
                .children((f.keyboard <= f.bottom).then(|| wide("sign-out", "Sign out", false, None, f).mt(8.0).on_press(|s: &mut State| s.sign_out()))),
        ),
        Auth::In if s.months.is_empty() => Some({
            let (title, why) = match (&s.live.trouble, s.live.offline) {
                (Some(code), _) => ("Budgy had a problem", Some(format!("It isn't your connection. It keeps trying. If it goes on, send this code: {code}"))),
                (None, true) => ("No connection", Some("Budgy opens once this iPhone is online.".to_string())),
                _ => ("Getting your budget…", None),
            };
            let stuck = why.is_some();
            page()
                .center()
                .gap(16.0)
                .child(text(title).role("status").font(HEAD).color(t.ink))
                .children(why.map(|w| text(w).font(BODY).color(t.muted).align(rune::Align::Center).wrap()))
                .children(stuck.then(|| wide("try-again", "Try again", true, None, f).on_press(|s: &mut State, tx: &mut Tx| s.try_again(tx))))
                .children(stuck.then(|| wide("sign-out", "Sign out", false, None, f).on_press(|s: &mut State| s.sign_out())))
        }),
        Auth::In => None,
        Auth::Out(_) | Auth::Waiting => {
            // What the app is about, in its own terms: a month, and where today is in it.
            let bar = el()
                .w_full()
                .h(16.0)
                .radius(4.0)
                .fill(t.border)
                .a11y_hidden()
                .child(el().absolute(0.0, 0.0).h_full().w_frac(0.56).radius(4.0).fill(t.accent))
                .child(el().absolute_frac(0.64, 0.0).mt(-6.0).size(3.0, 28.0).radius(1.5).fill(t.ink));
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
                if s.invitation.is_some() {
                    foot = foot.child(words("Sign in with the Google account your invitation was sent to.".into()).key("invited").role("status"));
                }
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
