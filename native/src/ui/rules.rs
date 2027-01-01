//! Rules: where each Store always goes, what that covers, and the ones worth making.

use rune::{Color, El, KeyboardDismissMode, ScrollSpec, Spring, TextEdit, TextStyle, Transition, Tx, col, el, icon, row, text, text_input};

use super::theme::*;
use super::{Frame, TOUCH, icons, tiles};
use crate::model::{Rule, Suggested};
use crate::state::State;

const EDGE: f32 = 20.0;

fn round(key: &'static str, name: &'static str, glyph: &'static rune::Icon, ink: Color) -> El {
    el().key(key).role("button").label(name).focusable(true).size(TOUCH, TOUCH).center().press_scale(0.9).child(icon(glyph, 22.0).color(ink))
}

fn count(n: u32) -> String {
    if n == 1 { "1 purchase".into() } else { format!("{n} purchases") }
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let bar = row()
        .w_full()
        .h(52.0)
        .px(8.0)
        .center_y()
        .justify_between()
        .child(round("back", "Back", &icons::LEFT, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.back(tx)))
        .child(round("new-rule", "New rule", &icons::PLUS, t.accent).on_press(|s: &mut State| s.new_rule()));
    let mut body = col().w_full().px(EDGE).pb(f.end() + 60.0).gap(28.0).child(text("Rules").role("heading").font(TITLE).color(t.ink));
    if let Some(list) = &s.rules {
        if !list.suggestions.is_empty() {
            let mut c = col().key("suggested").w_full().gap(12.0);
            for x in &list.suggestions {
                c = c.child(suggested(x, f));
            }
            body = body.child(c);
        }
        if list.rules.is_empty() {
            body = body.child(text("A rule puts everything from a Store in one Category.").font(BODY).color(t.muted).wrap());
        }
        let mut c = col().key("rules").w_full();
        for r in &list.rules {
            c = c.child(line(r, f));
        }
        body = body.child(c);
    }
    let feed = col().key("rules-scroll").role("main").w_full().h(0.0).grow(1.0).min_h(0.0).child(body).scroll(ScrollSpec::default()).always_bounce_y(true);
    col().key("rules-page").w_full().h_full().child(col().w_full().pt(f.top).child(bar)).child(feed)
}

fn suggested(x: &Suggested, f: Frame) -> El {
    let t = f.t;
    let (yes, no) = (x.clone(), x.clone());
    let key = |key: String, name: &'static str| row().key(key).role("button").label(name).focusable(true).h(TOUCH).center_y().child(text(name).font(BODY_BOLD).color(t.accent));
    col()
        .key(format!("suggested-{}", x.store))
        .w_full()
        .px(16.0)
        .pt(16.0)
        .pb(6.0)
        .gap(4.0)
        .radius(22.0)
        .fill(t.surface)
        .child(text(format!("Always put {} in {}?", x.store, x.category)).font(BODY_BOLD).color(t.ink).wrap())
        .child(text(format!("{} of {} purchases moved there", x.moved, x.purchases)).font(SMALL).color(t.muted).wrap())
        .child(
            row()
                .w_full()
                .justify_between()
                .child(key(format!("make-{}", x.store), "Always").on_press(move |s: &mut State, tx: &mut Tx| s.take_suggestion(&yes, tx)))
                .child(key(format!("dismiss-{}", x.store), "No thanks").on_press(move |s: &mut State, tx: &mut Tx| s.dismiss_suggestion(&no, tx))),
        )
}

fn line(r: &Rule, f: Frame) -> El {
    let t = f.t;
    let place = r.category.clone().unwrap_or_else(|| "No Category".into());
    let covers = match &r.source {
        Some(from) => format!("{} your bank calls {from}", count(r.purchases)),
        None => count(r.purchases),
    };
    let rule = r.clone();
    // Large text: the Category goes under the Store, so neither is cut short.
    let tall = f.width < 300.0;
    let names = col().gap(2.0).child(text(r.store.clone()).font(BODY_BOLD).color(t.ink).truncate()).child(text(covers.clone()).font(SMALL).color(t.muted).truncate());
    let to = text(place.clone()).font(BODY).color(t.accent).truncate();
    let inside = if tall {
        col().w_full().gap(2.0).child(names).child(to)
    } else {
        row().w_full().gap(12.0).center_y().child(names.w(0.0).grow(1.0).min_w(0.0)).child(to.shrink().min_w(0.0))
    };
    row()
        .key(format!("rule-{}-{}", r.store, r.source.as_deref().unwrap_or("")))
        .role("button")
        .label(format!("{} always goes in {place}, {covers}", r.store))
        .focusable(true)
        .w_full()
        .min_h(64.0)
        .py(8.0)
        .center_y()
        .press_scale(0.98)
        .child(inside)
        .on_press(move |s: &mut State| s.open_rule(rule.clone()))
}

/// The sheet over Rules: a rule's Category to change, or a new one's Store to choose first.
pub fn sheet(s: &State, f: Frame) -> Vec<El> {
    let Some(e) = &s.editing else { return vec![] };
    let t = f.t;
    let inside = match &e.store {
        None => choose_store(s, &e.find, f),
        Some(store) => {
            let mut head = col().key("rule-head").focusable(true).autofocus().w_full().gap(3.0);
            head = head.child(text(format!("Always put {store} in")).role("heading").font(HEAD).color(t.ink).wrap());
            if let Some(from) = e.rule.as_ref().and_then(|r| r.source.as_ref()) {
                head = head.child(text(format!("Only what your bank calls {from}")).font(SMALL).color(t.muted).wrap());
            }
            let first = s.suggested_for(store);
            let names = if e.every { tiles::all(s, &first) } else { first };
            let now = e.rule.as_ref().and_then(|r| r.category.as_deref());
            let grid = tiles::grid(s, &names, now, f, |name| move |s: &mut State, tx: &mut Tx| s.choose_rule(&name, tx));
            let key = |key: &'static str, name: &'static str, ink: Color| {
                row().key(key).role("button").label(name).focusable(true).w_full().h(TOUCH).center_y().child(text(name).font(BODY_BOLD).color(ink))
            };
            let mut more = col().w_full().child(key("rule-more", if e.every { "Fewer" } else { "More" }, t.accent).on_press(|s: &mut State| {
                if let Some(e) = &mut s.editing {
                    e.every = !e.every;
                }
            }));
            if let Some(r) = &e.rule {
                let store = store.clone();
                more = more.child(key("rule-purchases", "See its purchases", t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.show_store(&store, tx)));
                if r.source.is_some() && r.category.is_some() && s.rule_for(&r.store).is_none() {
                    more = more.child(key("rule-widen", "Use for every purchase", t.accent).on_press(|s: &mut State, tx: &mut Tx| s.widen_rule(tx)));
                }
                more = more.child(key("rule-remove", "Remove rule", t.over).on_press(|s: &mut State, tx: &mut Tx| s.remove_rule(tx)));
            }
            col().w_full().gap(18.0).child(head).child(grid).child(more)
        }
    };
    let slide = Spring::new(0.36, 0.0);
    let panel = col()
        .key("rule-sheet")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .raise()
        .role("dialog")
        .label("Rule")
        .modal(true, |s: &mut State| s.editing = None)
        .pt(26.0)
        .pb(if f.keyboard > f.bottom { f.keyboard + 8.0 } else { f.bottom + 12.0 })
        .corners([28.0, 28.0, 0.0, 0.0])
        .fill(t.surface)
        .child(
            col()
                .key("rule-scroll")
                .w_full()
                .max_h(if f.keyboard > f.bottom { f.height - f.keyboard - f.top - 60.0 } else { f.height * 0.72 })
                .child(inside.px(EDGE))
                .scroll(ScrollSpec::default())
                .keyboard_dismiss_mode(KeyboardDismissMode::OnDrag),
        )
        .transition(Transition::offset(0.0, 520.0))
        .transition_motion(slide, Spring::new(0.26, 0.0));
    let scrim = el()
        .key("rule-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .raise()
        .a11y_hidden()
        .fill(Color::BLACK.alpha(if t.dark { 0.55 } else { 0.32 }))
        .on_press(|s: &mut State| s.editing = None)
        .focusable(false);
    vec![scrim, panel]
}

fn choose_store(s: &State, find: &TextEdit, f: Frame) -> El {
    let t = f.t;
    let field = text_input(find, TextStyle::new(17.0, 500.0))
        .key("rule-find")
        .label("Find a Store")
        .single_line()
        .placeholder("Find a Store", t.muted)
        .color(t.ink)
        .w_full()
        .h(TOUCH)
        .px(14.0)
        .py(11.0)
        .radius(14.0)
        .fill(t.sunken)
        .on_edit(|s: &mut State| match &mut s.editing {
            Some(e) => &mut e.find,
            None => &mut s.query,
        });
    let mut list = col().w_full();
    for (name, n) in s.stores_to_rule().into_iter().take(40) {
        let store = name.clone();
        list = list.child(
            row()
                .key(format!("for-{name}"))
                .role("button")
                .label(name.clone())
                .focusable(true)
                .w_full()
                .min_h(52.0)
                .gap(12.0)
                .center_y()
                .child(text(name).font(BODY).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
                .child(text(n.to_string()).font(SMALL).color(t.muted))
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    tx.blur();
                    if let Some(e) = &mut s.editing {
                        e.store = Some(store.clone());
                    }
                }),
        );
    }
    let head = col().key("store-head").focusable(true).autofocus().child(text("New rule").role("heading").font(HEAD).color(t.ink));
    col().w_full().gap(14.0).child(head).child(field).child(list)
}
