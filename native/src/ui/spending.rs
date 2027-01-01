//! Spending: every purchase, in the order chosen, and each one's Category a tap away.

use std::borrow::Cow;

use rune::{El, KeyboardDismissMode, ScrollSpec, TextEdit, Transition, Tx, col, el, icon, row, text, text_input};

use super::parts::{boxed, even_row, thing, tool, words};
use super::theme::space::EDGE;
use super::theme::{rule, shape, *};
use super::{Frame, TOUCH, glyphs, icons};
use crate::demo::UNSORTED;
use crate::model::{Purchase, day, day_title, dollars};
use crate::state::{Line, Order, State};

const DAY: f32 = 54.0;
/// About a screenful of lines.
const SHORT: usize = 14;

pub fn view(s: &State, f: Frame) -> El {
    let (t, each) = (f.t, even_row(f));
    let list = if s.lines.is_empty() {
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
                count,
                each,
                |s: &State, i| match s.lines.get(i) {
                    Some(Line::Day(d, _)) => Cow::Owned(format!("day-{d}")),
                    Some(Line::Purchase(p)) => Cow::Owned(format!("buy-{}", s.purchases.items[*p].id)),
                    None => Cow::Borrowed(""),
                },
                move |s: &State, i| match s.lines.get(i) {
                    Some(Line::Day(d, sum)) => day_line(d, *sum, s, f),
                    Some(Line::Purchase(p)) => {
                        let last = matches!(s.lines.get(i + 1), None | Some(Line::Day(..)));
                        purchase(s, &s.purchases.items[*p], !s.order.by_day(), last, f)
                    }
                    None => el(),
                },
            )
            .virtual_row_heights(move |s: &State, i| if matches!(s.lines.get(i), Some(Line::Day(..))) { DAY } else { each })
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
    let head = col().w_full().pt(f.top + 4.0).px(EDGE).pb(4.0).gap(10.0).child(search(s, f));
    let mut tools = row().w_full().gap(12.0).justify_between();
    if f.narrow() {
        tools = tools.flex_wrap();
    }
    let mut left = row().gap(14.0).child(tool("filter", "Filter", Some(&icons::FILTER), f).on_press(|s: &mut State, tx: &mut Tx| {
        tx.blur();
        s.lens_form();
    }));
    // Where what's categorized by itself is looked after.
    if s.rules.is_some() {
        left = left.child(words("open-rules", "Rules", None, None, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.open_rules(tx)));
    }
    tools = tools.child(left);
    tools = tools.child(words("order", s.order.name(), Some(&icons::ORDER), None, t.accent).label("Sort").a11y_value(s.order.name()).expanded(s.ordering).on_press(|s: &mut State, tx: &mut Tx| {
        s.ordering = !s.ordering;
        tx.blur();
    }));
    let head = head.child(tools);
    col().key("spending").w_full().h_full().child(head).children(super::lens::chips(s, f)).children(super::lens::found(s, f)).child(feed).children(orders(s, f))
}

/// The orders to choose from, under their button.
fn orders(s: &State, f: Frame) -> Vec<El> {
    if !s.ordering {
        return vec![];
    }
    let t = f.t;
    let behind = el()
        .key("order-behind")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .raise()
        .a11y_hidden()
        .focusable(false)
        .on_press(|s: &mut State| s.ordering = false);
    let mut list = col()
        .key("orders")
        .role("menu")
        .label("Sort")
        .raise()
        .w(190.0)
        .py(6.0)
        .radius(shape::MENU)
        .fill(t.surface)
        .border(1.0, t.border)
        .shadow(8.0, 28.0, rune::Color::BLACK.alpha(if t.dark { 0.5 } else { 0.14 }))
        .anchored("order", rune::Side::Bottom, rune::Align::End, 4.0)
        .transition(Transition::scale(0.94));
    for o in Order::ALL {
        let on = s.order == o;
        let mut r = row()
            .key(o.name())
            .role("menuitemradio")
            .label(o.name())
            .checked(on)
            .focusable(true)
            .w_full()
            .h(TOUCH + 2.0)
            .px(16.0)
            .center_y()
            .justify_between()
            .press_fill(t.sunken)
            .child(text(o.name()).font(if on { BODY_BOLD } else { BODY }).color(if on { t.accent } else { t.ink }))
            .on_press(move |s: &mut State, tx: &mut Tx| s.order_by(o, tx));
        if on {
            r = r.child(icon(&icons::CHECK, 18.0).color(t.accent));
        }
        list = list.child(r);
    }
    vec![behind, list]
}

fn search(s: &State, f: Frame) -> El {
    let t = f.t;
    let field = text_input(&s.query, TYPED)
        .key("search")
        .label("Search")
        .single_line()
        .placeholder("Search", t.muted)
        .color(t.ink)
        .w_full()
        .h(TOUCH)
        .pl(44.0)
        .pr(TOUCH)
        .py(11.0)
        .on_edit(|s: &mut State| &mut s.query)
        .on_input_change(|s: &mut State, tx: &mut Tx| {
            s.relist();
            tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        })
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
    let mut r = el()
        .w_full()
        .h(TOUCH)
        .child(boxed(field, f))
        .child(el().absolute(14.0, 12.0).size(20.0, 20.0).inert().child(icon(&icons::SEARCH, 20.0).color(t.muted)));
    if !s.query.text.is_empty() {
        r = r.child(
            el().key("search-clear")
                .role("button")
                .label("Clear")
                .focusable(true)
                .pin(None, Some(0.0), Some(0.0), None)
                .size(TOUCH, TOUCH)
                .center()
                .child(icon(&icons::CROSS, 16.0).color(t.muted))
                .on_press(|s: &mut State| {
                    s.query = TextEdit::new("");
                    s.relist();
                }),
        );
    }
    r
}

/// A day, and what it came to, over the line its purchases hang from.
fn day_line(d: &str, sum: i64, s: &State, f: Frame) -> El {
    let t = f.t;
    // Large text has room for the date, not for the day's name too.
    let name = if f.narrow() { day(d) } else { day_title(d, &s.purchases.today) };
    let on = row()
        .w_full()
        .h_full()
        .a11y_hidden()
        .pb(8.0)
        .gap(12.0)
        .items_end()
        .justify_between()
        .border_sides([0.0, 0.0, rule::DAY, 0.0], t.ink)
        .child(text(name.clone()).font(SMALL_BOLD).color(t.muted).truncate().shrink().min_w(0.0))
        .child(text(dollars(sum, true)).font(SMALL_BOLD).color(t.muted));
    row().role("heading").label(format!("{name}, {}", dollars(sum, true))).w_full().h(DAY).px(EDGE).child(on)
}

fn purchase(s: &State, p: &Purchase, dated: bool, last: bool, f: Frame) -> El {
    let t = f.t;
    let id = p.id.clone();
    let new = p.category == UNSORTED;
    // One with no Category yet asks for it.
    let (place, ink) = if new { ("Choose a Category".to_string(), t.accent) } else { (p.category.clone(), t.muted) };
    // Out of its day, it says which.
    let place = if dated { format!("{place} · {}", day(&p.date)) } else { place };
    let under = match &p.note {
        Some(n) => format!("{place} · {n}"),
        None => place,
    };
    let said = format!("{}, {}, {}", p.store, dollars(p.amount, true), if new { "to categorize" } else { &p.category });
    let r = thing(Thing::Purchase, p.store.clone())
        .mark((!new).then(|| glyphs::mark(s, &p.category, &t)))
        .under(under, ink)
        .amount(dollars(p.amount, true), if p.amount < 0 { t.accent } else { t.ink }, f)
        .build(None, said, f)
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_sheet(&id, tx));
    // The line stops at the screen's sides; the light under a finger doesn't.
    if last { r } else { r.child(el().pin(Some(EDGE), None, Some(EDGE), Some(0.0)).h(rule::ROW).fill(t.border).inert()) }
}
