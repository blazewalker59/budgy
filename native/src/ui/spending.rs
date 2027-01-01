//! Spending: every purchase, in the order chosen, and each one's Category a tap away.

use std::borrow::Cow;

use rune::{El, KeyboardDismissMode, ScrollSpec, TextEdit, TextStyle, Transition, Tx, col, el, icon, row, text, text_input};

use super::theme::*;
use super::{Frame, TOUCH, icons};
use crate::demo::UNSORTED;
use crate::model::{Purchase, day, day_title, dollars};
use crate::state::{Line, Order, State};

const EDGE: f32 = 20.0;
const ROW: f32 = 64.0;
const DAY: f32 = 48.0;
/// About a screenful of lines.
const SHORT: usize = 14;

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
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
                ROW,
                |s: &State, i| match s.lines.get(i) {
                    Some(Line::Day(d)) => Cow::Owned(format!("day-{d}")),
                    Some(Line::Purchase(p)) => Cow::Owned(format!("buy-{}", s.purchases.items[*p].id)),
                    None => Cow::Borrowed(""),
                },
                move |s: &State, i| match s.lines.get(i) {
                    Some(Line::Day(d)) => row()
                        .w_full()
                        .h(DAY)
                        .px(EDGE)
                        .pb(6.0)
                        .items_end()
                        .child(text(day_title(d, &s.purchases.today)).role("heading").font(SMALL).color(t.muted)),
                    Some(Line::Purchase(p)) => purchase(&s.purchases.items[*p], !s.order.by_day(), f),
                    None => el(),
                },
            )
            .virtual_row_heights(move |s: &State, i| if matches!(s.lines.get(i), Some(Line::Day(_))) { DAY } else { ROW })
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
    tools = tools.child(match &s.only {
        Some(c) => row()
            .key("only")
            .role("button")
            .label(format!("Only {}. Show everything", c.name()))
            .focusable(true)
            .h(TOUCH)
            .shrink()
            .min_w(0.0)
            .pl(16.0)
            .pr(12.0)
            .gap(8.0)
            .center_y()
            .radius(22.0)
            .fill(t.accent_soft)
            .press_scale(0.96)
            .child(text(c.name().to_string()).font(BODY_BOLD).color(t.accent).truncate().shrink().min_w(0.0))
            .child(icon(&icons::CROSS, 16.0).color(t.accent))
            .on_press(|s: &mut State| {
                s.only = None;
                s.relist();
            }),
        // Where what's categorized by itself is looked after.
        None if s.rules.is_some() => row()
            .key("open-rules")
            .role("button")
            .label("Rules")
            .focusable(true)
            .h(TOUCH)
            .center_y()
            .press_scale(0.96)
            .child(text("Rules").font(BODY_BOLD).color(t.accent))
            .on_press(|s: &mut State, tx: &mut Tx| s.open_rules(tx)),
        None => el(),
    });
    tools = tools.child(
        row()
            .key("order")
            .role("button")
            .label("Sort")
            .a11y_value(s.order.name())
            .expanded(s.ordering)
            .focusable(true)
            .h(TOUCH)
            .gap(6.0)
            .center_y()
            .press_scale(0.96)
            .child(icon(&icons::ORDER, 18.0).color(t.accent))
            .child(text(s.order.name()).font(BODY_BOLD).color(t.accent))
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.ordering = !s.ordering;
                tx.blur();
            }),
    );
    let head = head.child(tools);
    col().key("spending").w_full().h_full().child(head).child(feed).children(orders(s, f))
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
        .radius(18.0)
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
    let field = text_input(&s.query, TextStyle::new(17.0, 500.0))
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
        .radius(14.0)
        .fill(t.sunken)
        .on_edit(|s: &mut State| &mut s.query)
        .on_input_change(|s: &mut State, tx: &mut Tx| {
            s.relist();
            tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        })
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
    let mut r = el()
        .w_full()
        .h(TOUCH)
        .child(field)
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

fn purchase(p: &Purchase, dated: bool, f: Frame) -> El {
    let t = f.t;
    let id = p.id.clone();
    let new = p.category == UNSORTED;
    // One with no Category yet asks for it.
    let (place, ink) = if new { ("Choose a Category".to_string(), t.accent) } else { (p.category.clone(), t.muted) };
    // Out of its day, it says which.
    let place = if dated { format!("{} · {place}", day(&p.date)) } else { place };
    let under = match &p.note {
        Some(n) => format!("{place} · {n}"),
        None => place,
    };
    row()
        .role("button")
        .label(format!("{}, {}, {}", p.store, dollars(p.amount, true), if new { "to categorize" } else { &p.category }))
        .focusable(true)
        .w_full()
        .h(ROW)
        .px(EDGE)
        .gap(12.0)
        .center_y()
        .press_fill(t.sunken)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(p.store.clone()).font(BODY_BOLD).color(t.ink).truncate())
                .child(text(under).font(SMALL).color(ink).truncate()),
        )
        .child(text(dollars(p.amount, true)).font(BODY).color(if p.amount < 0 { t.accent } else { t.ink }))
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_sheet(&id, tx))
}
