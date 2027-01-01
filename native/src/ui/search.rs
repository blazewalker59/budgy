//! Search, over any tab: a glass field over the keyboard, and what it finds above it.

use rune::{El, EnterKeyHint, KeyboardDismissMode, ScrollSpec, Transition, Tx, col, el, icon, row, text, text_input};

use super::parts::{heading, mark, round, rows};
use super::spending::{Said, line};
use super::theme::space::EDGE;
use super::theme::{motion, *};
use super::{BAR_H, BAR_IN, Frame, TOUCH, glass, glyphs, icons};
use crate::lens::{Filter, Flag, Lens, spans};
use crate::state::{Page, State};

/// How many names, and how many purchases, before "Show all".
const NAMES: usize = 5;
const FEW: usize = 12;

pub fn view(s: &State, f: Frame) -> Option<El> {
    if !s.searching {
        return None;
    }
    let t = f.t;
    let typed = s.find.text.trim();
    let inside = if typed.is_empty() { first(s, f) } else { found(s, typed, f) };
    let low = if f.keyboard > f.bottom { f.keyboard + 8.0 } else { f.bar_gap() };
    let feed = col()
        .key("search-scroll")
        .w_full()
        .h_full()
        .child(inside.w_full().pt(f.top + 6.0).pb(low + BAR_H + 20.0))
        .scroll(ScrollSpec::default())
        .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag);
    let input = text_input(&s.find, TYPED)
        .key("search")
        .label("Search")
        .autofocus()
        .single_line()
        .max_len(80)
        .enter_key_hint(EnterKeyHint::Search)
        .caret_color(t.accent).placeholder("Store, Category, over 50…", t.muted)
        .color(t.ink)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(BAR_H)
        .py((BAR_H - 21.0) / 2.0)
        .on_edit(|s: &mut State| &mut s.find)
        .on_input_change(|_: &mut State, tx: &mut Tx| tx.scroll_to_instant("search-scroll", 0.0, 0.0))
        .on_submit(|s: &mut State, tx: &mut Tx| {
            let typed = s.find.text.clone();
            if !typed.trim().is_empty() && s.with_words(&typed, 1).1 > 0 {
                let lens = s.read_search(&typed);
                s.find_only(lens, tx);
            }
        });
    let field = glass(row().key("search-field").w(0.0).grow(1.0).h(BAR_H).pl(18.0).pr(8.0).gap(10.0).center_y(), BAR_H / 2.0, f)
        .child(icon(&icons::SEARCH, 21.0).color(t.ink))
        .child(input)
        .children((!typed.is_empty()).then(|| round("search-clear", "Clear", &icons::CROSS, 17.0, t.ink).on_press(|s: &mut State| s.find = rune::TextEdit::new(""))));
    let close = glass(el().key("search-close").role("button").label("Close search").focusable(true).size(BAR_H, BAR_H).center(), BAR_H / 2.0, f)
        .press_scale(motion::PRESS_ICON)
        .child(icon(&icons::DOWN, 23.0).color(t.ink))
        .on_press(|s: &mut State, tx: &mut Tx| s.close_search(tx));
    Some(
        el().key("searching")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .raise()
            .role("search")
            .label("Search")
            .modal_tx(true, |s: &mut State, tx: &mut Tx| s.close_search(tx))
            .fill(t.background)
            .child(feed)
            .child(row().key("search-bar").pin(Some(BAR_IN), None, Some(BAR_IN), Some(low)).gap(8.0).child(field).child(close))
            .transition(Transition::opacity())
            .transition_motion(motion::BAR, motion::SHEET_OUT),
    )
}

/// One thing to go to: its icon, its name, and what it is.
fn to(key: String, glyph: (&'static rune::Icon, rune::Color), name: &str, what: String, f: Frame) -> El {
    row()
        .key(key)
        .role("button")
        .label(format!("{name}, {what}"))
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .px(EDGE)
        .gap(10.0)
        .center_y()
        .press_fill(f.t.sunken)
        .child(mark(glyph, 20.0))
        .child(text(name.to_string()).font(BODY_BOLD).color(f.t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
        .child(text(what).font(SMALL).color(f.t.muted))
}

/// Before anything's typed: the filters kept, and the ones most asked for.
fn first(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().gap(14.0);
    let kept = s.lenses.iter().flatten().map(|l| {
        let lens = l.is.lens.clone();
        to(format!("find-kept-{}", l.is.name), (&icons::FILTER, t.accent), &l.is.name, "Kept".into(), f).on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx))
    });
    let mut all: Vec<El> = kept.collect();
    let spans = spans(&s.today).into_iter().take(2).map(|(_, a, b)| Filter::When(a, b));
    for x in Flag::ALL.map(Filter::Flag).into_iter().chain(spans) {
        let words = x.words(&s.today);
        let mut lens = Lens::default();
        lens.toggle(x);
        let n = s.count(&lens);
        if n > 0 {
            all.push(to(format!("find-{words}"), (&icons::SPENDING, t.accent), &words, purchases(n), f).on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx)));
        }
    }
    c = c.child(rows(all, f));
    c
}

fn purchases(n: usize) -> String {
    format!("{n} purchase{}", if n == 1 { "" } else { "s" })
}

fn found(s: &State, typed: &str, f: Frame) -> El {
    let t = f.t;
    let mut c = col().gap(14.0);
    let (some, n) = s.with_words(typed, FEW);
    let mut all = vec![];
    for x in s.suggested(typed, NAMES) {
        let (glyph, what) = match &x.filter {
            Filter::Category(c) => (glyphs::mark(s, c, &t), if x.uses > 0 { purchases(x.uses) } else { "Category".into() }),
            Filter::Store(_) => ((&icons::SPENDING, t.accent), purchases(x.uses)),
            Filter::Person(_) => ((&icons::PERSON, t.accent), "Person".into()),
            Filter::Account(_) => ((&icons::ACCOUNTS, t.accent), "Account".into()),
            _ => ((&icons::FILTER, t.accent), "Filter".into()),
        };
        let mut lens = Lens::default();
        lens.toggle(x.filter.clone());
        let r = to(format!("find-{}", x.name), glyph, &x.name, what, f);
        all.push(match &x.filter {
            Filter::Account(a) => {
                let a = a.clone();
                r.on_press(move |s: &mut State, tx: &mut Tx| s.find_page(Page::Account, &a, tx))
            }
            _ => r.on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx)),
        });
    }
    let low = typed.to_lowercase();
    for b in s.plan.iter().flat_map(|p| &p.bills).filter(|b| b.plan.name.to_lowercase().contains(&low)).take(3) {
        let id = b.plan.id.clone();
        all.push(to(format!("find-bill-{id}"), (&icons::BILL, t.planned), &b.plan.name, "Bill".into(), f).on_press(move |s: &mut State, tx: &mut Tx| s.find_page(Page::Bill, &id, tx)));
    }
    if !all.is_empty() {
        c = c.child(rows(all, f));
    }
    if n == 0 {
        return if s.suggested(typed, 1).is_empty() { c.child(text("Nothing found").font(BODY).color(t.muted).px(EDGE).pt(20.0)) } else { c };
    }
    // What it was taken to mean goes in the heading, so an odd reading is seen.
    let lens = s.read_search(typed);
    let mut meant: Vec<String> = lens.filters().iter().map(|x| x.words(&s.today)).collect();
    meant.extend(lens.q.iter().map(|q| format!("“{q}”")));
    let all = super::parts::words("find-all", format!("Show {}", if n == 1 { "it".into() } else { format!("all {n}") }), None, Some(&icons::RIGHT), t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.find_only(lens.clone(), tx));
    let mut day = "";
    let mut list = col().w_full();
    for (i, p) in some.into_iter().enumerate() {
        list = list.child(line(s, p, Said::NOTHING, p.date != day, None, i > 0, f).key(format!("found-{}", p.id)));
        day = &p.date;
    }
    c.child(col().w_full().child(col().w_full().px(EDGE).child(heading(&meant.join(", "), Some(all), f))).child(list))
}
