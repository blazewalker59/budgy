//! Rules: where each Store always goes, what that covers, and the ones worth making.

use rune::{El, TextEdit, Tx, col, icon, row, text, text_input};

use super::parts::{act, above, boxed, choose, danger, now as here, page, round, rows, thing, tool};
use super::theme::{space, *};
use super::{Frame, TOUCH, icons, tiles};
use crate::model::{Rule, Suggested};
use crate::state::State;

fn count(n: u32) -> String {
    if n == 1 { "1 purchase".into() } else { format!("{n} purchases") }
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let new = tool("new-rule", "New rule", None, f).on_press(|s: &mut State| s.new_rule());
    let mut body = col().gap(space::PAGE_PARTS);
    if let Some(list) = &s.rules {
        if !list.suggestions.is_empty() {
            body = body.child(rows(list.suggestions.iter().map(|x| suggested(x, f)), f).key("suggested"));
        }
        if list.rules.is_empty() {
            body = body.child(text("A rule puts everything from a Store in one Category.").font(BODY).color(t.muted).wrap());
        } else {
            body = body.child(above(rows(list.rules.iter().map(|r| line(r, f)), f).key("rules"), f));
        }
    }
    body = body.children(super::worth::names_way(s, f));
    page("rules-page", "Rules".into(), None, new, body, f)
}

fn suggested(x: &Suggested, f: Frame) -> El {
    let t = f.t;
    let (yes, no) = (x.clone(), x.clone());
    let asked = col()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(1.0)
        .child(text(format!("{} always in {}?", x.store, x.category)).font(BODY_BOLD).color(t.ink).wrap())
        .child(text(format!("{} of {} moved there", x.moved, x.purchases)).font(SMALL).color(t.muted).wrap());
    let answers = row()
        .gap(6.0)
        .center_y()
        .child(tool(format!("make-{}", x.store), "Always", None, f).on_press(move |s: &mut State, tx: &mut Tx| s.take_suggestion(&yes, tx)))
        .child(round(format!("dismiss-{}", x.store), "No thanks", &icons::CROSS, 16.0, t.muted).mr(-12.0).on_press(move |s: &mut State, tx: &mut Tx| s.dismiss_suggestion(&no, tx)));
    row().key(format!("suggested-{}", x.store)).w_full().min_h(TOUCH).py(3.0).gap(10.0).center_y().child(asked).child(answers)
}

fn line(r: &Rule, f: Frame) -> El {
    let t = f.t;
    let place = r.category.clone().unwrap_or_else(|| "No Category".into());
    let covers = match &r.source {
        Some(from) => format!("{} your bank calls {from}", count(r.purchases)),
        None => count(r.purchases),
    };
    let rule = r.clone();
    let said = format!("{} always goes in {place}, {covers}", r.store);
    thing(Thing::Rule, r.store.clone())
        .under(covers, t.muted)
        .end(row().gap(6.0).center_y().shrink().min_w(0.0).child(icon(&icons::ARROW, 15.0).color(t.muted)).child(text(place.clone()).font(WORDS).color(t.accent).wrap().shrink().min_w(0.0)), &format!("{place}   "), f)
        .build(Some(format!("rule-{}-{}", r.store, r.source.as_deref().unwrap_or(""))), said, f)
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
            let now = e.now.as_deref().or(e.rule.as_ref().and_then(|r| r.category.as_deref()));
            let grid = tiles::grid(s, &names, now, None, f, |name| move |s: &mut State, tx: &mut Tx| s.choose_rule(&name, tx));
            let more = tiles::more("rule-more", e.every, f).on_press(|s: &mut State| {
                if let Some(e) = &mut s.editing {
                    e.every = !e.every;
                }
            });
            let mut acts = vec![];
            if let Some(r) = &e.rule {
                let store = store.clone();
                acts.push(act("rule-purchases", "See its purchases", f).on_press(move |s: &mut State, tx: &mut Tx| s.show_store(&store, tx)));
                if r.source.is_some() && r.category.is_some() && s.rule_for(&r.store).is_none() {
                    acts.push(here("rule-widen", "Use for every purchase", f).on_press(|s: &mut State, tx: &mut Tx| s.widen_rule(tx)));
                }
                if r.category.is_some() || r.tag.is_some() {
                    acts.push(danger("rule-remove", "Remove rule", f).on_press(|s: &mut State, tx: &mut Tx| s.remove_rule(tx)));
                }
            }
            let mut inside = col().w_full().gap(18.0).child(head).child(grid).child(row().w_full().mt(-10.0).child(more));
            if let Some(r) = &e.rule {
                let mut all = vec![(None, "As its Category", t.accent)];
                all.extend(super::plan::tags(&t).map(|(x, name, ink)| (Some(x), name, ink)));
                inside = inside.child(choose("store-tag", &all, r.tag, |s, x, tx| s.tag_store(x, tx), f).mt(-8.0));
            }
            if acts.is_empty() { inside } else { inside.child(above(rows(acts, f), f).mt(-10.0)) }
        }
    };
    super::panel("rule", "Rule", inside, None, f, |s: &mut State| s.editing = None)
}

fn choose_store(s: &State, find: &TextEdit, f: Frame) -> El {
    let t = f.t;
    let field = text_input(find, TYPED)
        .key("rule-find")
        .label("Find a Store")
        .single_line()
        .placeholder("Find a Store", t.muted)
        .color(t.ink)
        .w_full()
        .h(TOUCH)
        .px(14.0)
        .py(11.0)
        .on_edit(|s: &mut State| match &mut s.editing {
            Some(e) => &mut e.find,
            None => &mut s.query,
        });
    let list = s.stores_to_rule().into_iter().take(40).map(|(name, n)| {
        let store = name.clone();
        row()
            .key(format!("for-{name}"))
            .role("button")
            .label(name.clone())
            .focusable(true)
            .w_full()
            .min_h(TOUCH)
            .gap(12.0)
            .center_y()
            .child(text(name).font(BODY_BOLD).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0))
            .child(text(n.to_string()).font(SMALL).color(t.muted))
            .on_press(move |s: &mut State, tx: &mut Tx| {
                tx.blur();
                if let Some(e) = &mut s.editing {
                    e.store = Some(store.clone());
                }
            })
    });
    let head = col().key("store-head").focusable(true).autofocus().child(text("New rule").role("heading").font(HEAD).color(t.ink));
    col().w_full().gap(14.0).child(head).child(boxed(field, f)).child(rows(list, f))
}
