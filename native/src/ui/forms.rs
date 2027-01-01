//! The sheets that change something on Plan.

use rune::{Color, El, InputMode, TextEdit, TextStyle, Tx, col, el, icon, row, text, text_input};

use super::plan::{choose, groups, tags, words};
use super::theme::*;
use super::{Frame, TOUCH, icons, tiles};
use crate::demo::UNSORTED;
use crate::model::{Cadence, PayCadence, day, month_shape, month_title, next_month};
use crate::plan::{BillForm, Form, PayForm, Pick};
use crate::state::State;

/// The one thing the sheet does, across its foot; dim until it can.
pub fn save(s: &State, f: Frame) -> El {
    let t = f.t;
    let on = s.form_edit().is_some();
    row()
        .key("save")
        .role("button")
        .label("Save")
        .disabled(!on)
        .focusable(true)
        .w_full()
        .h(54.0)
        .center()
        .radius(27.0)
        .fill(if on { t.accent } else { t.sunken })
        .press_scale(0.98)
        .child(text("Save").font(BODY_BOLD).color(if on { t.on_accent } else { t.muted }))
        .on_press(|s: &mut State, tx: &mut Tx| s.save_form(tx))
}

pub fn head(name: String, f: Frame) -> El {
    col().key("form-head").focusable(true).autofocus().w_full().child(text(name).role("heading").font(HEAD).color(f.t.ink).wrap())
}

/// `edit` finds the field's text in the form that's open.
pub fn field(key: &'static str, label: &'static str, now: &TextEdit, hint: &'static str, edit: fn(&mut Form) -> Option<&mut TextEdit>, f: Frame) -> El {
    let t = f.t;
    text_input(now, TextStyle::new(17.0, 500.0))
        .key(key)
        .label(label)
        .single_line()
        .max_len(60)
        .placeholder(hint, t.muted)
        .color(t.ink)
        .w_full()
        .h(50.0)
        .px(16.0)
        .py(14.0)
        .radius(16.0)
        .fill(t.sunken)
        .on_edit(move |s: &mut State| match s.form.as_mut().and_then(edit) {
            Some(e) => e,
            None => &mut s.query,
        })
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
}

pub fn money(now: &TextEdit, label: &'static str, edit: fn(&mut Form) -> Option<&mut TextEdit>, f: Frame) -> El {
    let t = f.t;
    let input = text_input(now, TextStyle::new(34.0, 700.0).tracking(-0.8))
        .key("amount")
        .label(label)
        .single_line()
        .max_len(12)
        .input_mode(InputMode::Decimal)
        .placeholder("0", t.muted.alpha(0.5))
        .color(t.ink)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(60.0)
        .py(9.0)
        .on_edit(move |s: &mut State| match s.form.as_mut().and_then(edit) {
            Some(e) => e,
            None => &mut s.query,
        })
        .on_submit(|s: &mut State, tx: &mut Tx| s.save_form(tx));
    row().w_full().h(60.0).px(16.0).gap(4.0).center_y().radius(16.0).fill(t.sunken).child(text("$").font(TextStyle::new(34.0, 700.0)).color(t.muted).a11y_hidden()).child(input)
}

/// A fact that opens into its own choices.
pub fn fact(key: &'static str, name: &'static str, value: String, f: Frame) -> El {
    let t = f.t;
    row()
        .key(key)
        .role("button")
        .label(format!("{name}, {value}"))
        .focusable(true)
        .w_full()
        .min_h(50.0)
        .gap(16.0)
        .center_y()
        .justify_between()
        .press_scale(0.98)
        .child(text(name).font(BODY).color(t.muted))
        .child(row().gap(6.0).center_y().shrink().min_w(0.0).child(text(value).font(BODY_BOLD).color(t.accent).truncate().shrink().min_w(0.0)).child(icon(&icons::RIGHT, 16.0).color(t.accent)))
}

fn amount_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Target { amount, .. } = form { Some(amount) } else { None }
}

fn name_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Category { name, .. } = form { Some(name) } else { None }
}

fn bill_of(form: &mut Form) -> Option<&mut BillForm> {
    if let Form::Bill(b) = form { Some(b) } else { None }
}

fn pay_of(form: &mut Form) -> Option<&mut PayForm> {
    if let Form::Pay(p) = form { Some(p) } else { None }
}

fn pick(s: &mut State, to: Pick, tx: &mut Tx) {
    tx.blur();
    match &mut s.form {
        Some(Form::Bill(b)) => b.pick = to,
        Some(Form::Pay(p)) => p.pick = to,
        _ => {}
    }
}

/// A month's days to choose one from; with `past`, none still to come.
pub fn calendar(month: &str, on: &str, today: &str, past: bool, f: Frame) -> El {
    let t = f.t;
    let turn = |key: &'static str, name: &'static str, glyph: &'static rune::Icon, n: i64| {
        el().key(key).role("button").label(name).focusable(true).size(TOUCH, TOUCH).center().press_scale(0.9).child(icon(glyph, 20.0).color(t.accent)).on_press(move |s: &mut State| {
            if let Some((_, month)) = s.form.as_mut().and_then(Form::day) {
                *month = next_month(month, n);
            }
        })
    };
    let bar = row()
        .w_full()
        .center_y()
        .justify_between()
        .child(turn("day-earlier", "Earlier month", &icons::LEFT, -1))
        .child(text(month_title(month, today)).font(BODY_BOLD).color(t.ink))
        .child(turn("day-later", "Later month", &icons::RIGHT, 1));
    let mut names = row().w_full().a11y_hidden();
    for d in ["S", "M", "T", "W", "T", "F", "S"] {
        names = names.child(row().w(0.0).grow(1.0).center().child(text(d).font(SMALL).color(t.muted)));
    }
    let (first, days) = month_shape(month);
    let mut grid = col().w_full().child(names);
    for week in 0..6 {
        let mut r = row().w_full();
        for d in 0..7 {
            let n = (week * 7 + d) as i64 - first as i64 + 1;
            let mut cell = row().w(0.0).grow(1.0).h(TOUCH).center();
            if n >= 1 && n <= i64::from(days) {
                let date = format!("{month}-{n:02}");
                let here = date == on;
                let off = past && date.as_str() > today;
                let ink = if here { t.on_accent } else if off { t.border } else if date == today { t.accent } else { t.ink };
                let to = date.clone();
                cell = cell
                    .key(format!("day-{n}"))
                    .role("button")
                    .label(day(&date))
                    .checked(here)
                    .disabled(off)
                    .focusable(true)
                    .press_scale(0.9)
                    .child(el().size(38.0, 38.0).radius(19.0).center().fill(if here { t.accent } else { Color::TRANSPARENT }).child(text(n.to_string()).font(if here { BODY_BOLD } else { BODY }).color(ink)))
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        if let Some((day, _)) = s.form.as_mut().and_then(Form::day) {
                            day.clone_from(&to);
                        }
                        match &mut s.form {
                            Some(Form::Bill(b)) => b.pick = Pick::None,
                            Some(Form::Pay(p)) => p.pick = Pick::None,
                            Some(Form::Balance(b)) => b.picking = false,
                            _ => {}
                        }
                        tx.haptic(rune::Haptic::Selection);
                    });
            }
            r = r.child(cell);
        }
        grid = grid.child(r);
    }
    col().w_full().gap(6.0).child(bar).child(grid)
}

fn back(f: Frame) -> El {
    words("form-back", "Back", f.t.accent).on_press(|s: &mut State, tx: &mut Tx| pick(s, Pick::None, tx))
}

pub fn sheet(s: &State, f: Frame) -> Vec<El> {
    let t = f.t;
    let Some(form) = &s.form else { return vec![] };
    let (name, inside) = match form {
        Form::Target { category, amount, from } => {
            let now = s.plan.as_ref().is_some_and(|p| p.month == *from);
            let turn = |key: &'static str, name: &'static str, glyph: &'static rune::Icon, later: bool, on: bool| {
                el().key(key).role("button").label(name).disabled(!on).focusable(true).size(TOUCH, TOUCH).center().press_scale(0.9).child(icon(glyph, 20.0).color(if on { t.accent } else { t.border })).on_press(move |s: &mut State| s.target_from(later))
            };
            let when = row()
                .w_full()
                .center_y()
                .justify_between()
                .child(turn("sooner", "An earlier month", &icons::LEFT, false, !now))
                .child(text(s.from_words(from)).key("from").role("status").font(BODY_BOLD).color(t.ink))
                .child(turn("later", "A later month", &icons::RIGHT, true, true));
            // This one is only a number: the keypad is up with it.
            ("Target", col().w_full().gap(14.0).child(text(category.clone()).role("heading").font(HEAD).color(t.ink).wrap()).child(money(amount, "Target a month", amount_of, f).key("target-money")).child(when).child(save(s, f)))
        }
        Form::Category { was, name, tag, housing } => {
            let mut c = col().w_full().gap(18.0).child(head(was.as_ref().map_or("New Category".into(), |w| format!("Rename {w}")), f)).child(field("category-name", "Name", name, "Name", name_of, f));
            if was.is_none() {
                let set_tag = |s: &mut State, x, _: &mut Tx| {
                    if let Some(Form::Category { tag, .. }) = &mut s.form {
                        *tag = x;
                    }
                };
                let set_group = |s: &mut State, x, _: &mut Tx| {
                    if let Some(Form::Category { housing, .. }) = &mut s.form {
                        *housing = x;
                    }
                };
                c = c.child(choose("new-tag", &tags(&t), *tag, set_tag, f)).child(choose("new-group", &groups(&t), *housing, set_group, f));
            }
            ("Category", c.child(save(s, f)))
        }
        Form::Bill(b) => ("Bill", bill(s, b, f)),
        Form::Pay(p) => ("Pay", pay(s, p, f)),
        other => match super::account_forms::inside(s, other, f) {
            Some(x) => x,
            None => return vec![],
        },
    };
    super::panel("form", name, inside, f, |s: &mut State| s.form = None)
}

fn bill(s: &State, b: &BillForm, f: Frame) -> El {
    let t = f.t;
    match b.pick {
        Pick::Category => {
            let names: Vec<String> = s.choices.iter().map(|c| c.name.clone()).filter(|n| n != UNSORTED).collect();
            let grid = tiles::grid(s, &names, Some(&b.now.category), f, |name| {
                move |s: &mut State, tx: &mut Tx| {
                    if let Some(Form::Bill(b)) = &mut s.form {
                        (b.now.category, b.pick) = (name.clone(), Pick::None);
                    }
                    tx.haptic(rune::Haptic::Selection);
                }
            });
            col().key("bill-category").w_full().gap(14.0).child(head("Category".into(), f)).child(grid).child(back(f))
        }
        Pick::Day => col().key("bill-day").w_full().gap(10.0).child(head("Due".into(), f)).child(calendar(&b.month, &b.now.anchor, &s.today, false, f)).child(back(f)),
        Pick::Store => {
            let typed = b.find.text.trim().to_lowercase();
            let mut found: Vec<&str> = s.purchases.items.iter().map(|p| p.store.as_str()).filter(|n| n.to_lowercase().contains(&typed)).collect();
            found.sort_unstable();
            found.dedup();
            let choose = |key: String, name: String, store: Option<String>| {
                row().key(key).role("button").label(name.clone()).focusable(true).w_full().min_h(50.0).center_y().child(text(name).font(BODY).color(if store.is_none() { t.accent } else { t.ink }).truncate()).on_press(move |s: &mut State, tx: &mut Tx| {
                    tx.blur();
                    if let Some(Form::Bill(b)) = &mut s.form {
                        (b.now.store, b.pick) = (store.clone(), Pick::None);
                    }
                })
            };
            let mut list = col().w_full().child(choose("any-store".into(), "Any Store, by amount".into(), None));
            for n in found.into_iter().take(40) {
                list = list.child(choose(format!("store-{n}"), n.into(), Some(n.into())));
            }
            col().key("bill-store").w_full().gap(14.0).child(head("Paid to".into(), f)).child(field("find-store", "Find a Store", &b.find, "Find a Store", |x| bill_of(x).map(|b| &mut b.find), f)).child(list)
        }
        Pick::None => {
            let often: Vec<(Cadence, &str, Color)> = Cadence::ALL.iter().map(|c| (*c, c.words(), t.planned)).collect();
            let set = |s: &mut State, x, _: &mut Tx| {
                if let Some(Form::Bill(b)) = &mut s.form {
                    b.now.cadence = x;
                }
            };
            col()
                .key("bill-form")
                .w_full()
                .gap(14.0)
                .child(head(if b.is_new() { "New bill".into() } else { b.now.name.clone() }, f))
                .child(field("bill-name", "Name", &b.name, "Name", |x| bill_of(x).map(|b| &mut b.name), f))
                .child(money(&b.amount, "Amount", |x| bill_of(x).map(|b| &mut b.amount), f))
                .child(choose("often", &often, b.now.cadence, set, f))
                .child(
                    col()
                        .w_full()
                        .child(fact("bill-due", "Due", day(&b.now.anchor), f).on_press(|s: &mut State, tx: &mut Tx| pick(s, Pick::Day, tx)))
                        .child(fact("bill-category", "Category", b.now.category.clone(), f).on_press(|s: &mut State, tx: &mut Tx| pick(s, Pick::Category, tx)))
                        .child(fact("bill-store", "Paid to", b.now.store.clone().unwrap_or_else(|| "Any Store".into()), f).on_press(|s: &mut State, tx: &mut Tx| pick(s, Pick::Store, tx))),
                )
                .child(save(s, f))
        }
    }
}

fn pay(s: &State, p: &PayForm, f: Frame) -> El {
    let t = f.t;
    if p.pick == Pick::Day {
        return col().key("pay-day").w_full().gap(10.0).child(head("A payday".into(), f)).child(calendar(&p.month, &p.now.anchor, &s.today, false, f)).child(back(f));
    }
    let often: Vec<(PayCadence, &str, Color)> = PayCadence::ALL.iter().map(|c| (*c, c.words(), t.accent)).collect();
    let set = |s: &mut State, x, _: &mut Tx| {
        if let Some(Form::Pay(p)) = &mut s.form {
            p.now.cadence = x;
        }
    };
    let mut c = col()
        .key("pay-form")
        .w_full()
        .gap(14.0)
        .child(head(if p.is_new() { "Add pay".into() } else { format!("{}'s pay", p.now.name) }, f))
        .child(field("pay-name", "Whose pay", &p.name, "Whose pay", |x| pay_of(x).map(|p| &mut p.name), f))
        .child(money(&p.amount, "What lands in the bank each time", |x| pay_of(x).map(|p| &mut p.amount), f))
        .child(text("What lands in the bank each time").font(SMALL).color(t.muted).wrap())
        .child(choose("paid", &often, p.now.cadence, set, f))
        .child(fact("pay-day", "A payday", day(&p.now.anchor), f).on_press(|s: &mut State, tx: &mut Tx| pick(s, Pick::Day, tx)));
    if p.now.cadence == PayCadence::Semimonthly {
        let n = p.now.second_day.unwrap_or(31);
        let step = |key: &'static str, name: &'static str, glyph: &'static rune::Icon, by: i32| {
            el().key(key).role("button").label(name).focusable(true).size(TOUCH, TOUCH).center().press_scale(0.9).child(icon(glyph, 20.0).color(t.accent)).on_press(move |s: &mut State| {
                if let Some(Form::Pay(p)) = &mut s.form {
                    p.now.second_day = Some((p.now.second_day.unwrap_or(31) as i32 + by - 1).rem_euclid(31) as u32 + 1);
                }
            })
        };
        let words = if n == 31 { "the last day".to_string() } else { format!("day {n}") };
        c = c.child(
            row()
                .w_full()
                .center_y()
                .justify_between()
                .child(text("And").font(BODY).color(t.muted))
                .child(row().center_y().child(step("second-less", "A day earlier", &icons::LEFT, -1)).child(text(words).role("status").font(BODY_BOLD).color(t.ink)).child(step("second-more", "A day later", &icons::RIGHT, 1))),
        );
    }
    c = c.child(save(s, f));
    if !p.is_new() {
        c = c.child(words("delete-pay", "Delete", t.over).on_press(|s: &mut State, tx: &mut Tx| s.remove_form(tx)));
    }
    c
}
