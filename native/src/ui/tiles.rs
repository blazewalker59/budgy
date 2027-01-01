//! The Categories a purchase can go to, each a button: a tap puts it there. Only the one tapped shows its budget,
//! as it takes the money in; before that it would read as a summary, not a choice.

use rune::{Color, El, Tx, col, el, icon, row, text};

use super::theme::{motion, shape, *};
use super::{Frame, figure, icons};
use crate::model::dollars;
use crate::state::State;

/// Every Category, the suggested first.
pub fn all(s: &State, suggested: &[String]) -> Vec<String> {
    let rest = s.choices.iter().map(|c| c.name.clone()).filter(|n| !suggested.contains(n));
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
    let across = if f.narrow() { 1 } else { 2 };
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
    let taking = s.taking().filter(|d| d.category == name);
    let lit = taking.is_some() || now;
    let ink = if lit { t.on_accent } else { t.accent };
    let mut title = row().key("name").max_w_full().min_w(0.0).gap(6.0).center_y();
    if lit {
        title = title.child(icon(&icons::CHECK, 16.0).color(ink));
    }
    let title = title.child(text(name.to_string()).font(TILE).color(ink).truncate().shrink().min_w(0.0));
    let mut c = col()
        .key(format!("to-{name}"))
        .role("button")
        .label(name.to_string())
        .checked(now)
        .focusable(true)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(68.0)
        .px(12.0)
        .gap(5.0)
        .center()
        .radius(shape::TILE)
        .fill(if lit { t.accent } else { t.accent_soft })
        .press_scale(motion::PRESS_PILL)
        .child(title);
    if let Some(d) = taking {
        let r = s.this_month().and_then(|o| o.categories.iter().chain(&o.housing).find(|r| r.name == name));
        let (spent, target) = r.map_or((0, None), |r| (r.spent, r.target.filter(|x| *x > 0)));
        let said = match target {
            Some(x) if spent > x => format!("{} over", dollars(spent - x, false)),
            Some(x) => format!("{} left", dollars(x - spent, false)),
            None => format!("{} spent", dollars(spent, false)),
        };
        // Its money on the way in, until the server's own figure is here.
        c = c.child(if d.confirmed {
            figure(format!("tile-{name}"), said, SMALL, ink, f)
        } else {
            text(format!("+{}", dollars(d.amount, true))).font(SMALL).color(ink).matched(format!("money-{}", d.id))
        });
        if let Some(x) = target {
            c = c.child(bar(spent, x, ink, 5.0, ink.alpha(0.3)));
        }
    }
    c
}
