//! Spending: every purchase, newest first, and each one's Category a tap away.

use std::borrow::Cow;

use rune::{El, KeyboardDismissMode, ScrollSpec, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};

use super::theme::*;
use super::{Frame, TOUCH, icons};
use crate::demo::UNSORTED;
use crate::model::{Purchase, day_title, dollars};
use crate::state::{Line, State};

const EDGE: f32 = 20.0;
const ROW: f32 = 64.0;
const DAY: f32 = 48.0;

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let list = if s.lines.is_empty() {
        col().w_full().pt(80.0).center().child(text("Nothing found").font(BODY).color(t.muted))
    } else {
        let count = s.lines.len();
        col()
            .key("lines")
            .w_full()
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
                    Some(Line::Purchase(p)) => purchase(&s.purchases.items[*p], f),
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
    let mut head = col().w_full().pt(f.top + 4.0).px(EDGE).pb(4.0).gap(10.0).child(search(s, f));
    if let Some(c) = &s.only {
        head = head.child(
            row().child(
                row()
                    .key("only")
                    .role("button")
                    .label(format!("Only {c}. Show everything"))
                    .focusable(true)
                    .h(TOUCH)
                    .pl(16.0)
                    .pr(12.0)
                    .gap(8.0)
                    .center_y()
                    .radius(22.0)
                    .fill(t.accent_soft)
                    .press_scale(0.96)
                    .child(text(c.clone()).font(BODY_BOLD).color(t.accent))
                    .child(icon(&icons::CROSS, 16.0).color(t.accent))
                    .on_press(|s: &mut State| {
                        s.only = None;
                        s.relist();
                    }),
            ),
        );
    }
    col().key("spending").w_full().h_full().child(head).child(feed)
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

fn purchase(p: &Purchase, f: Frame) -> El {
    let t = f.t;
    let id = p.id.clone();
    let new = p.category == UNSORTED;
    // One to sort asks for it.
    let (place, ink) = if new { ("Choose a Category".to_string(), t.accent) } else { (p.category.clone(), t.muted) };
    let under = match &p.note {
        Some(n) => format!("{place} · {n}"),
        None => place,
    };
    row()
        .role("button")
        .label(format!("{}, {}, {}", p.store, dollars(p.amount, true), if new { "to sort" } else { &p.category }))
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
