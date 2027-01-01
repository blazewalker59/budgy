//! The Categories a purchase can go to, each a button: a tap puts it there. Only the one tapped shows its budget,
//! as it takes the money in; before that it would read as a summary, not a choice.

use rune::{Color, El, Tx, col, el, icon, row, text};

use super::theme::{motion, shape, *};
use super::{Frame, figure, glyphs, icons};
use crate::model::dollars;
use crate::state::State;

/// Every Category, the suggested first.
pub fn all(s: &State, suggested: &[String]) -> Vec<String> {
    let rest = s.choices.iter().map(|c| c.name.clone()).filter(|n| !suggested.contains(n));
    suggested.iter().cloned().chain(rest).collect()
}

/// How far a figure fills its Target. Past it, a mark at the end says so in more than colour.
pub fn bar(spent: i64, target: i64, ink: Color, h: f32, trough: Color) -> El {
    let share = (spent as f32 / target.max(1) as f32).clamp(0.0, 1.0);
    let fill = el().key("fill").absolute(0.0, 0.0).h_full().w_frac(share).radius(h / 2.0).fill(ink);
    let past = (spent > target).then(|| el().key("past").pin(None, Some(-3.0), Some(0.0), None).size(3.0, h + 6.0).radius(1.5).fill(ink));
    el().w_full().h(h).radius(h / 2.0).fill(trough).a11y_hidden().child(fill).children(past)
}

/// Two across. `now` is the one it's in already.
pub fn grid<F: Fn(&mut State, &mut Tx) + 'static>(
    s: &State,
    names: &[String],
    now: Option<&str>,
    last: Option<El>,
    f: Frame,
    press: impl Fn(String) -> F,
) -> El {
    // One across, when two would cut the names short.
    let across = if f.narrow() { 1 } else { 2 };
    let mut g = col().w_full().gap(8.0);
    let mut all = names.iter().map(|name| tile(s, name, now == Some(name), f).on_press(press(name.clone()))).chain(last).peekable();
    while all.peek().is_some() {
        let mut r = row().w_full().gap(8.0);
        for _ in 0..across {
            r = r.child(all.next().unwrap_or_else(|| el().w(0.0).grow(1.0)));
        }
        g = g.child(r);
    }
    g
}

/// The same, in a button's place among them: flat, as it puts nothing anywhere.
pub fn more_tile(key: &'static str, every: bool, f: Frame) -> El {
    more(key, every, f).px(6.0).w(0.0).grow(1.0).min_w(0.0).h(tile_h(f)).justify_center().radius(shape::TILE).border(1.0, f.t.border)
}

fn tile_h(f: Frame) -> f32 {
    if f.narrow() { 48.0 } else if f.width < 340.0 { 60.0 } else { 46.0 }
}

/// The rest of the Categories, or only the likely ones again.
pub fn more(key: &'static str, every: bool, f: Frame) -> El {
    // Aloud, of what: a screen can have more than one.
    let of = ["stores", "months", "bills", "balances"].into_iter().find(|x| key.ends_with(x)).map_or(if key == "lens-more" { "to choose" } else { "Categories" }, |x| if x == "stores" { "Stores" } else { x });
    super::parts::words(key, if every { "Fewer" } else { "More" }, None, Some(if every { &icons::UP } else { &icons::DOWN }), f.t.accent).label(format!("{} {of}", if every { "Fewer" } else { "More" }))
}

/// A raised button: the Category's icon and name. Down and filled once it's the one.
fn tile(s: &State, name: &str, now: bool, f: Frame) -> El {
    let t = f.t;
    let taking = s.taking().filter(|d| d.category == name);
    let lit = taking.is_some() || now;
    let ink = if lit { t.on_accent } else { t.ink };
    // A small phone: the icon goes over the name, which then has the whole width.
    let over = f.width < 340.0 && !f.narrow() && taking.is_none();
    let font = if over {
        SMALL_BOLD
    } else if f.width < 385.0 || name.chars().count() > 13 { TILE_SMALL } else { TILE };
    let glyph = if lit { icon(&icons::CHECK, 17.0) } else { icon(glyphs::of(name), 20.0) };
    let words = text(name.to_string()).font(font).color(ink);
    // While it takes the money in there's a line for the name; otherwise a long one may have two.
    let words = if taking.is_some() { words.truncate() } else { words.max_lines(2).align(if over { rune::Align::Center } else { rune::Align::Start }) };
    let title = if over { col().items_center().gap(3.0) } else { row().gap(7.0).center_y() };
    let title = title.key("name").max_w_full().min_w(0.0).child(glyph.color(if lit { ink } else { t.accent })).child(words.shrink().min_w(0.0));
    let mut c = col()
        .key(format!("to-{name}"))
        .role("button")
        .label(name.to_string())
        .checked(now)
        .focusable(true)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(tile_h(f))
        .px(6.0)
        .gap(1.0)
        .center()
        .radius(shape::TILE)
        .press_scale(motion::PRESS_PILL);
    c = if lit { c.fill(t.accent) } else { t.key(c.fill(t.accent_soft).gradient(t.key_top, t.accent_soft).border(1.0, t.key_edge)) };
    c = c.child(title);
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
            figure(format!("tile-{name}"), said, FINE_BOLD, ink, f)
        } else {
            text(format!("+{}", dollars(d.amount, true))).font(FINE_BOLD).color(ink).matched(format!("money-{}", d.id))
        });
        // A short button has room for its words only.
        if let Some(x) = target.filter(|_| tile_h(f) > 50.0) {
            c = c.child(row().w_frac(0.82).child(bar(spent, x, ink, 4.0, ink.alpha(0.25))));
        }
    }
    c
}
