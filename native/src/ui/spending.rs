//! Spending: its charts over its purchases, in the order chosen, a line each.

use std::borrow::Cow;

use rune::{El, KeyboardDismissMode, ScrollSpec, Transition, Tx, col, el, icon, row, text};

use super::explore::{self, Split};
use super::parts::{dates_w, mark};
use super::theme::space::{DATE, EDGE};
use super::theme::{rule, shape, *};
use super::{Frame, TOUCH, glyphs, icons};
use crate::demo::UNSORTED;
use crate::model::{Purchase, day, dollars, near};
use crate::state::{Order, State};

/// About a screenful of lines.
const SHORT: usize = 20;
/// A purchase on one line.
const LINE: f32 = 46.0;
/// Over a part of the list.
pub const HEAD_H: f32 = 30.0;

/// What needn't be on every line: the filter says it already.
#[derive(Clone, Copy, PartialEq)]
pub struct Said {
    store: bool,
    category: bool,
    account: bool,
}

impl Said {
    fn by(s: &State) -> Said {
        let l = &s.lens;
        Said { store: l.stores.len() == 1, category: l.categories.len() == 1 || l.flags == [crate::lens::Flag::Uncategorized], account: l.accounts.len() == 1 }
    }

    /// The same for all: in Search, no line leaves anything out.
    pub const NOTHING: Said = Said { store: false, category: false, account: false };
}

/// A line's two parts: its name, and what goes after it. Then a note, if there's one that isn't there yet.
fn parts(p: &Purchase, said: Said) -> (String, String, Option<String>) {
    let category = if p.category == UNSORTED { "Categorize".to_string() } else { p.category.clone() };
    let mut rest = vec![];
    if !said.store {
        rest.push(p.store.clone());
    }
    if !said.category {
        rest.push(category);
    }
    // With the Category said there's room for the note, or else whose Account.
    let note = p.note.clone();
    if said.category || said.store {
        rest.extend(note.clone());
        if rest.len() < 2 && !said.account {
            rest.push(p.account.clone());
        }
        let name = if rest.is_empty() { p.store.clone() } else { rest.remove(0) };
        return (name, rest.join(" · "), None);
    }
    let name = rest.remove(0);
    (name, rest.join(" · "), note)
}

/// How wide the day's column is: as wide as its widest date, and the space after it. In order of days, the ones long ago
/// stand together, so only they make room for a year.
fn day_w(s: &State, p: &Purchase) -> f32 {
    let far = if s.order.by_day() { !near(&p.date, &s.today) } else { s.dated_far };
    if far { dates_w(["May 30 ’26"].into_iter()) } else { DATE }
}

fn line_h(s: &State, p: &Purchase, said: Said, f: Frame) -> f32 {
    let _ = s;
    if f.narrow() {
        66.0
    } else if f.tight() || (p.note.is_some() && parts(p, said).2.is_some()) {
        60.0
    } else {
        LINE
    }
}

pub fn view(s: &State, f: Frame) -> El {
    if s.purchases.items.is_empty() && !s.loaded && s.is_live() {
        return super::parts::on_its_way(s, crate::live::Part::Purchases, "Spending", f);
    }
    let t = f.t;
    let said = Said::by(s);
    let list = if s.purchases.items.is_empty() {
        col().w_full().pt(80.0).center().gap(4.0).child(text("No purchases yet").font(BODY).color(t.muted)).child(super::parts::action("first-purchases", "Connect a bank or add a file", f).on_press(|s: &mut State| (s.tab, s.on_money) = (crate::state::Tab::Accounts, false)))
    } else if s.lines.is_empty() {
        col().w_full().pt(80.0).center().child(text("Nothing found").font(BODY).color(t.muted))
    } else {
        let count = s.lines.len();
        // A short list's rows trade places. A long one's mostly come from off the screen, so it comes in whole.
        let key = if count > SHORT { format!("lines-{}", s.order.name()) } else { "lines".into() };
        col()
            .key(key)
            .w_full()
            .transition(Transition::offset(0.0, 18.0))
            .transition_motion(crate::state::TURN, rune::Anim::INSTANT)
            .growth(rune::GrowthSpec::default())
            .virtual_rows(
                count + usize::from(s.others > 0),
                LINE,
                |s: &State, i| s.lines.get(i).map_or(Cow::Borrowed("others"), |l| Cow::Owned(format!("buy-{}", s.purchases.items[l.at].id))),
                move |s: &State, i| match s.lines.get(i) {
                    Some(l) => {
                        let r = line(s, &s.purchases.items[l.at], said, l.dated, l.sum, i > 0 && l.head.is_none(), f);
                        match l.head {
                            Some(h) => col().w_full().child(explore::head(s, h, f).key("head")).child(r.key("line")),
                            None => r,
                        }
                    }
                    None => explore::others(s, f),
                },
            )
            .virtual_row_heights(move |s: &State, i| s.lines.get(i).map_or(64.0, |l| line_h(s, &s.purchases.items[l.at], said, f) + if l.head.is_some() { HEAD_H } else { 0.0 }))
            .virtual_rows_version(s.lines_rev)
    };
    let feed = col()
        .key("spending-scroll")
        .role("main")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .child(list.pb(f.end()))
        .scroll(ScrollSpec::default())
        .always_bounce_y(true)
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag);
    let page = col().key("spending").w_full().h_full().pt(f.top);
    // Nothing to draw a chart of.
    if s.purchases.items.is_empty() {
        return page.child(feed);
    }
    let split = Split::of(s, f, if f.narrow() { 66.0 } else if f.tight() { 60.0 } else { LINE });
    page.child(explore::view(s, split, f)).child(explore::handle(s, split, f)).child(feed).children(orders(s, f)).children(explore::periods(s, f))
}

/// The orders to choose from, under their button.
fn orders(s: &State, f: Frame) -> Vec<El> {
    if !s.ordering {
        return vec![];
    }
    let all = Order::ALL.map(|o| (o.name().to_string(), s.order == o, move |s: &mut State, tx: &mut Tx| s.order_by(o, tx)));
    menu("orders", "Sort", "order", rune::Align::End, all, |s: &mut State| s.ordering = false, f)
}

/// A list to choose one from, under the button that opened it.
pub fn menu<F: Fn(&mut State, &mut Tx) + 'static>(key: &'static str, name: &'static str, under: &'static str, side: rune::Align, all: impl IntoIterator<Item = (String, bool, F)>, close: fn(&mut State), f: Frame) -> Vec<El> {
    let t = f.t;
    let behind = el().key(format!("{key}-behind")).absolute(0.0, 0.0).w_full().h_full().raise().a11y_hidden().focusable(false).on_press(close);
    let mut list = col().w_full().py(6.0);
    for (name, on, press) in all {
        let mut r = row()
            .key(name.clone())
            .role("menuitemradio")
            .label(name.clone())
            .checked(on)
            .focusable(true)
            .w_full()
            .h(TOUCH)
            .px(16.0)
            .center_y()
            .justify_between()
            .press_fill(t.sunken)
            .child(text(name).font(if on { BODY_BOLD } else { BODY }).color(if on { t.accent } else { t.ink }))
            .on_press(press);
        if on {
            r = r.child(icon(&icons::CHECK, 18.0).color(t.accent));
        }
        list = list.child(r);
    }
    let list = col()
        .key(key)
        .role("menu")
        .label(name)
        .a11y_modal()
        .raise()
        .w(206.0)
        .max_h(f.height * 0.5)
        .radius(shape::MENU)
        .fill(t.surface)
        .border(1.0, t.border)
        .shadow(8.0, 28.0, rune::Color::BLACK.alpha(if t.dark { 0.5 } else { 0.14 }))
        .child(list)
        .scroll(ScrollSpec::default())
        .anchored(under, rune::Side::Bottom, side, 4.0)
        .transition(Transition::scale(0.94));
    vec![behind, list]
}

/// A purchase on a line: its day if it's the day's first, its name, the next thing about it, and what it cost. Under
/// the day, on the second, what the day comes to.
pub fn line(s: &State, p: &Purchase, said: Said, dated: bool, sum: Option<i64>, ruled: bool, f: Frame) -> El {
    let t = f.t;
    let id = p.id.clone();
    let new = p.category == UNSORTED;
    let (name, mut after, note) = parts(p, said);
    let aloud = format!(
        "{}, {}, {}, {}{}{}",
        p.store,
        dollars(p.amount, true),
        if new { "to categorize" } else { &p.category },
        day(&p.date, &s.today),
        p.note.as_ref().map_or(String::new(), |n| format!(", {n}")) + if p.planned { ", a planned bill" } else if p.moved.is_some() { ", moved by hand" } else { "" },
        sum.map_or(String::new(), |x| format!(". {} that day", dollars(x, true))),
    );
    let ink = if new && !said.category { t.accent } else { t.muted };
    let money = text(dollars(p.amount, true)).font(BODY).color(if p.amount < 0 { t.accent } else { t.ink });
    let glyph = (!said.category && !new).then(|| mark(glyphs::mark(s, &p.category, &t), 20.0));
    let mut r = row().role("button").label(aloud).focusable(true).w_full().h(line_h(s, p, said, f)).px(EDGE).gap(8.0).center_y().press_fill(t.sunken).on_press(move |s: &mut State, tx: &mut Tx| s.open_sheet(&id, tx));
    // Why it's where it is: a planned bill, or put there by hand.
    let why = if p.planned { Some((&icons::BILL, t.planned)) } else if p.moved.is_some() && !new { Some((&icons::ARROW, t.muted)) } else { None }.map(|(g, ink)| icon(g, 14.0).color(ink));
    let (mut from, w) = (EDGE, day_w(s, p));
    if f.tight() {
        // Large text, or the smallest phone: the day goes with the rest, under the name.
        let when = day(&p.date, &s.today);
        after = [if f.narrow() { dollars(p.amount, true) } else { String::new() }, when, after, note.unwrap_or_default()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
        let names = col().w(0.0).grow(1.0).min_w(0.0).gap(2.0).child(text(name).font(BODY_BOLD).color(t.ink).truncate()).child(text(after).font(SMALL).color(ink).truncate());
        r = r.children(glyph).child(names.a11y_hidden()).children(why).children((!f.narrow()).then_some(money));
    } else {
        let day = if dated {
            text(day(&p.date, &s.today)).font(SMALL_BOLD).color(t.ink)
        } else {
            // Its day's total hangs under the day.
            text(sum.map_or(String::new(), |x| dollars(x, false))).font(FINE).color(t.muted)
        };
        let name = text(name).font(BODY_BOLD).color(t.ink).truncate();
        let after_it = text(after.clone()).font(SMALL).color(ink);
        // One that asks for its Category is never cut short; otherwise the name has the most of it.
        let first = row().w_full().gap(8.0).items_baseline();
        let first = if new { first.child(name.shrink().min_w(0.0)).child(after_it) } else { first.child(name.max_w_frac(if after.is_empty() { 1.0 } else { 0.74 })).child(after_it.truncate().w(0.0).grow(1.0).min_w(0.0)) };
        let names = col().w(0.0).grow(1.0).min_w(0.0).gap(1.0).child(first).children(note.map(|n| text(n).font(SMALL).color(t.muted).truncate()));
        r = r.child(row().min_w(w - 8.0).child(day.a11y_hidden())).children(glyph).child(names.a11y_hidden()).children(why).child(money);
        if !dated {
            from += w;
        }
    }
    // The line starts at the day for a new one, and inside it between its purchases. The light under a finger goes
    // from side to side.
    if ruled { r.child(el().pin(Some(from), Some(0.0), Some(EDGE), None).h(rule::ROW).fill(if dated && !f.tight() { t.rim } else { t.border }).inert()) } else { r }
}
