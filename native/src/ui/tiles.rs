//! The Categories a purchase can go to, each with its month's budget: a tap puts it there, and the tile that was
//! tapped takes it in.

use rune::{Color, El, Tx, col, el, row, text};

use super::theme::*;
use super::{Frame, figure};
use crate::model::dollars;
use crate::state::State;

/// Every Category, the suggested first.
pub fn all(s: &State, suggested: &[String]) -> Vec<String> {
    let rest = s.sort.categories.iter().map(|c| c.name.clone()).filter(|n| !suggested.contains(n));
    suggested.iter().cloned().chain(rest).collect()
}

pub fn bar(spent: i64, target: i64, ink: Color, h: f32, trough: Color) -> El {
    let share = (spent as f32 / target.max(1) as f32).clamp(0.0, 1.0);
    let fill = el().key("fill").absolute(0.0, 0.0).h_full().w_frac(share).radius(h / 2.0).fill(ink);
    el().w_full().h(h).radius(h / 2.0).fill(trough).a11y_hidden().child(fill)
}

/// Two across. `now` is the one it's in already.
pub fn grid<F: Fn(&mut State, &mut Tx) + 'static>(
    s: &State,
    names: &[String],
    now: Option<&str>,
    f: Frame,
    press: impl Fn(String) -> F,
) -> El {
    // One across, when two would cut the names short.
    let across = if f.width < 300.0 { 1 } else { 2 };
    let mut g = col().w_full().gap(8.0);
    for pair in names.chunks(across) {
        let mut r = row().w_full().gap(8.0);
        for name in pair {
            r = r.child(tile(s, name, now == Some(name), f).on_press(press(name.clone())));
        }
        if pair.len() < across {
            r = r.child(el().w(0.0).grow(1.0));
        }
        g = g.child(r);
    }
    g
}

fn tile(s: &State, name: &str, now: bool, f: Frame) -> El {
    let t = f.t;
    let o = s.this_month();
    let r = o.and_then(|o| o.categories.iter().chain(&o.housing).find(|r| r.name == name));
    let (spent, target) = r.map_or((0, None), |r| (r.spent, r.target.filter(|x| *x > 0)));
    let taking = s.taking().filter(|d| d.category == name);
    let over = target.is_some_and(|x| spent > x);
    let lit = taking.is_some() || now;
    let said = match target {
        Some(x) if over => format!("{} over", dollars(spent - x, false)),
        Some(x) => format!("{} left", dollars(x - spent, false)),
        None => format!("{} spent", dollars(spent, false)),
    };
    let ink = if over { t.over } else { t.muted };
    let mut foot = row().w_full().h(20.0).center_y().child(figure(format!("tile-{name}"), said.clone(), SMALL, ink, f));
    if let Some(d) = taking.filter(|d| !d.confirmed) {
        // Its money on the way in. The tile's own figure waits for the server's.
        foot = row().w_full().h(20.0).center_y().child(
            text(format!("+{}", dollars(d.amount, true))).font(SMALL).color(t.accent).matched(format!("money-{}", d.store)),
        );
    }
    col()
        .key(format!("to-{name}"))
        .role("button")
        .label(name.to_string())
        .a11y_value(said)
        .checked(now)
        .focusable(true)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .px(14.0)
        .py(12.0)
        .gap(6.0)
        .radius(16.0)
        .fill(if lit { t.accent_soft } else { t.background })
        .press_scale(0.96)
        .child(text(name.to_string()).font(TILE).color(t.ink).truncate())
        .child(foot)
        .child(match target {
            Some(x) => bar(spent, x, if over { t.over } else { t.accent }, 5.0, t.border),
            None => el().w_full().h(5.0),
        })
}
