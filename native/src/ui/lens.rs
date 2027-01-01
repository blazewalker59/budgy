//! Spending's filters: the chips over the list, and the sheet they're chosen in.

use rune::{El, InputMode, TextEdit, Tx, col, icon, row, text, text_input};

use super::forms::{field, head};
use super::parts::{action, answer, danger, main_action};
use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, icons};
use crate::demo::UNSORTED;
use crate::lens::{Filter, Flag, Lens, LensForm, spans};
use crate::model::{Tag, dollars};
use crate::plan::Form;
use crate::state::State;

/// What's on, each a tap from off.
pub fn chips(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let on = s.lens.filters();
    if on.is_empty() {
        return None;
    }
    let mut r = row().gap(8.0).px(space::EDGE);
    for x in on {
        let words = x.words(&s.today);
        r = r.child(
            row()
                .key(format!("chip-{words}"))
                .role("button")
                .label(format!("Only {words}. Take it off"))
                .focusable(true)
                .h(TOUCH)
                .max_w(f.width - 2.0 * space::EDGE)
                .pl(16.0)
                .pr(12.0)
                .gap(8.0)
                .center_y()
                .radius(shape::PILL)
                .fill(t.accent_soft)
                .press_scale(motion::PRESS_PILL)
                .child(text(words).font(BODY_BOLD).color(t.accent).truncate().shrink().min_w(0.0))
                .child(icon(&icons::CROSS, 16.0).color(t.accent))
                .on_press(move |s: &mut State, tx: &mut Tx| s.filter(x.clone(), tx)),
        );
    }
    Some(row().key("chips").w_full().h(TOUCH).child(r).scroll_x())
}

/// How many there are, and what they come to.
pub fn found(s: &State, f: Frame) -> Option<El> {
    if s.lens.is_empty() && s.query.text.trim().is_empty() {
        return None;
    }
    let (n, sum) = s.found();
    let words = format!("{} in {n} {}", dollars(sum, true), if n == 1 { "purchase" } else { "purchases" });
    (n > 0).then(|| row().key("found").role("status").w_full().px(space::EDGE).pt(8.0).child(text(words).font(SMALL).color(f.t.muted)))
}

fn lens_of(form: &mut Form) -> Option<&mut LensForm> {
    if let Form::Lens(l) = form { Some(l) } else { None }
}

fn group(key: &str, name: &str, all: impl IntoIterator<Item = Filter>, s: &State, f: Frame) -> El {
    let t = f.t;
    let mut r = row().w_full().gap(8.0).flex_wrap();
    for x in all {
        let (on, words) = (s.lens.has(&x), x.words(&s.today));
        let (ground, ink) = if on { (t.accent, t.on_accent) } else { (t.sunken, t.ink) };
        r = r.child(answer(format!("{key}-{words}"), &words, ground, ink, 16.0).max_w(f.width - 2.0 * space::EDGE).role("checkbox").checked(on).on_press(move |s: &mut State, tx: &mut Tx| s.filter(x.clone(), tx)));
    }
    col().key(format!("filter-{key}")).role("group").label(name.to_string()).w_full().gap(8.0).child(text(name.to_string()).font(SMALL).color(t.muted)).child(r)
}

fn amount(key: &'static str, hint: &'static str, now: &TextEdit, edit: fn(&mut LensForm) -> &mut TextEdit, f: Frame) -> El {
    let t = f.t;
    text_input(now, TYPED)
        .key(key)
        .label(hint)
        .single_line()
        .max_len(12)
        .input_mode(InputMode::Decimal)
        .placeholder(hint, t.muted)
        .color(t.ink)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .h(50.0)
        .px(16.0)
        .py(14.0)
        .radius(shape::FIELD)
        .fill(t.sunken)
        .on_edit(move |s: &mut State| match s.form.as_mut().and_then(lens_of) {
            Some(l) => edit(l),
            None => &mut s.query,
        })
        .on_input_change(|s: &mut State, tx: &mut Tx| s.read_amounts(tx))
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur())
}

/// Which of a long list to offer: the most used, and any that's on.
fn few(names: Vec<String>, on: &[String], every: bool, n: usize) -> Vec<String> {
    names.into_iter().enumerate().filter(|(i, x)| every || *i < n || on.contains(x)).map(|(_, x)| x).collect()
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    let Form::Lens(l) = form else { return None };
    let t = f.t;
    if l.naming {
        let c = col()
            .key("name-lens")
            .w_full()
            .gap(16.0)
            .child(head("Keep these filters".into(), f))
            .child(field("lens-name", "Name", &l.name, "Name", |x| lens_of(x).map(|l| &mut l.name), f).max_len(40).on_submit(|s: &mut State, tx: &mut Tx| s.save_form(tx)))
            .child(super::forms::save(s, f));
        return Some(("Filters", c));
    }
    let clear = !s.lens.is_empty();
    let mut top = row().w_full().min_h(TOUCH).center_y().justify_between().child(head("Filter".into(), f).w(0.0).grow(1.0));
    if clear {
        top = top.child(action("clear-lens", "Clear", f).on_press(|s: &mut State, tx: &mut Tx| {
            let q = s.whole_lens().q;
            s.use_lens(Lens { q, ..Lens::default() }, tx);
            s.lens_form();
        }));
    }
    let mut c = col().key("lens-form").w_full().gap(20.0).child(top);
    let now = s.whole_lens();
    if let Some(all) = s.lenses.as_ref().filter(|l| !l.is_empty()) {
        let mut r = row().w_full().gap(8.0).flex_wrap();
        for x in all {
            let (on, lens) = (x.is.lens == now, x.is.lens.clone());
            let (ground, ink) = if on { (t.accent, t.on_accent) } else { (t.accent_soft, t.accent) };
            r = r.child(answer(format!("kept-{}", x.is.name), &x.is.name, ground, ink, 16.0).max_w(f.width - 2.0 * space::EDGE).checked(on).on_press(move |s: &mut State, tx: &mut Tx| {
                s.use_lens(lens.clone(), tx);
                s.lens_form();
                tx.haptic(rune::Haptic::Selection);
            }));
        }
        c = c.child(col().w_full().gap(8.0).child(text("Kept").font(SMALL).color(t.muted)).child(r));
    }
    c = c.child(group("when", "When", spans(&s.today).into_iter().map(|(_, a, b)| Filter::When(a, b)), s, f));
    let mut people: Vec<String> = s.accounts.iter().flat_map(|a| a.owners.clone()).collect();
    for p in s.purchases.items.iter().map(|p| &p.owner).chain(&s.lens.people) {
        if !people.contains(p) {
            people.push(p.clone());
        }
    }
    if people.len() > 1 {
        c = c.child(group("who", "Whose", people.into_iter().map(Filter::Person), s, f));
    }
    c = c.child(group("only", "Only", Flag::ALL.map(Filter::Flag), s, f)).child(group("tag", "Tag", [Tag::Need, Tag::Nice, Tag::Fluff].map(Filter::Tag), s, f));
    c = c.child(
        col().w_full().gap(8.0).child(text("Amount").font(SMALL).color(t.muted)).child(
            row().w_full().gap(8.0).child(amount("least", "At least", &l.min, |l| &mut l.min, f)).child(amount("most", "At most", &l.max, |l| &mut l.max, f)),
        ),
    );
    let mut used: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for p in &s.purchases.items {
        *used.entry(&p.account).or_default() += 1;
    }
    let mut accounts: Vec<String> = used.keys().map(|a| a.to_string()).collect();
    accounts.sort_by(|a, b| used[b.as_str()].cmp(&used[a.as_str()]).then(a.cmp(b)));
    for a in &s.lens.accounts {
        if !accounts.contains(a) {
            accounts.push(a.clone());
        }
    }
    let mut categories: Vec<String> = s.choices.iter().map(|x| x.name.clone()).filter(|n| n != UNSORTED).collect();
    for a in &s.lens.categories {
        if !categories.contains(a) {
            categories.push(a.clone());
        }
    }
    let more = accounts.len() > 6 || categories.len() > 8;
    c = c.child(group("category", "Category", few(categories, &s.lens.categories, l.every, 8).into_iter().map(Filter::Category), s, f));
    c = c.child(group("account", "Account", few(accounts, &s.lens.accounts, l.every, 6).into_iter().map(Filter::Account), s, f));
    if more {
        c = c.child(action("lens-more", if l.every { "Fewer" } else { "More" }, f).on_press(|s: &mut State| {
            if let Some(l) = s.form.as_mut().and_then(lens_of) {
                l.every = !l.every;
            }
        }));
    }
    if s.lenses.is_some() && (clear || now.q.is_some()) {
        c = c.child(match s.kept_lens() {
            Some(x) => {
                let id = x.id.clone();
                danger("forget-lens", format!("Forget {}", x.is.name), f).on_press(move |s: &mut State, tx: &mut Tx| s.forget_lens(&id, tx))
            }
            None => action("keep-lens", "Keep these filters", f).on_press(|s: &mut State| {
                if let Some(l) = s.form.as_mut().and_then(lens_of) {
                    l.naming = true;
                }
            }),
        });
    }
    Some(("Filters", c))
}

/// How many it finds, and the way to them.
pub fn foot(s: &State, form: &Form, f: Frame) -> Option<El> {
    if !matches!(form, Form::Lens(l) if !l.naming) {
        return None;
    }
    let n = s.found().0;
    let show = match n {
        0 => "Nothing found".to_string(),
        1 => "Show 1 purchase".into(),
        n => format!("Show {n} purchases"),
    };
    Some(main_action("show-lens", show, n > 0, false, f).on_press(|s: &mut State, tx: &mut Tx| {
        s.form = None;
        tx.blur();
    }))
}
