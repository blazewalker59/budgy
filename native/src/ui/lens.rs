//! Spending's filters: the chips over the list, and the sheet they're chosen in.

use rune::{El, InputMode, TextEdit, Tx, col, icon, row, text, text_input};

use super::forms::{field, head};
use super::parts::{action, answer, boxed, danger, main_action, now as here};
use super::theme::{motion, *};
use super::{Frame, TOUCH, icons};
use crate::demo::UNSORTED;
use crate::lens::{Filter, Flag, Lens, LensForm, spans};
use crate::model::{Tag, month_title};
use crate::plan::Form;
use crate::state::State;

/// What's on, each a tap from off, and the words looked for.
pub fn chips(s: &State, on: Vec<Filter>, said: String, month: bool, f: Frame) -> El {
    let t = f.t;
    let chip = |words: String| {
        row()
            .key(format!("chip-{words}"))
            .role("button")
            .label(format!("Only {words}. Take it off"))
            .focusable(true)
            .h(TOUCH)
            .center_y()
            .press_scale(motion::PRESS_PILL)
            .child(
                row()
                    .h(34.0)
                    .max_w(f.width * 0.6)
                    .pl(12.0)
                    .pr(8.0)
                    .gap(5.0)
                    .center_y()
                    .radius(17.0)
                    .fill(t.accent_soft)
                    .child(text(words).font(WORDS).color(t.accent).truncate().shrink().min_w(0.0))
                    .child(icon(&icons::CROSS, 14.0).color(t.accent)),
            )
    };
    let mut r = row().gap(6.0);
    if !said.is_empty() {
        r = r.child(chip(format!("“{said}”")).on_press(|s: &mut State, tx: &mut Tx| {
            s.query = TextEdit::new("");
            s.relist();
            tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
            s.look_again(tx);
        }));
    }
    for x in on {
        r = r.child(chip(x.words(&s.today)).on_press(move |s: &mut State, tx: &mut Tx| if month { s.filter_month(x.clone(), tx) } else { s.filter(x.clone(), tx) }));
    }
    r
}

fn lens_of(form: &mut Form) -> Option<&mut LensForm> {
    if let Form::Lens(l) = form { Some(l) } else { None }
}

fn group(key: &str, name: &str, all: impl IntoIterator<Item = Filter>, month: bool, s: &State, f: Frame) -> El {
    let all = all.into_iter().map(|x| {
        let (on, words) = (s.lens_of(month).has(&x), x.words(&s.today));
        answer(format!("{key}-{words}"), &words, on.then_some(f.t.accent), 13.0, f).role("checkbox").checked(on).max_w(f.width - 2.0 * space::EDGE).my(-3.0).on_press(move |s: &mut State, tx: &mut Tx| if month { s.filter_month(x.clone(), tx) } else { s.filter(x.clone(), tx) })
    });
    let all = row().w_full().gap(7.0).flex_wrap().children(all);
    col().key(format!("filter-{key}")).role("group").label(name.to_string()).w_full().gap(3.0).child(text(name.to_string()).font(SMALL_BOLD).color(f.t.muted)).child(all)
}

fn amount(key: &'static str, hint: &'static str, now: &TextEdit, edit: fn(&mut LensForm) -> &mut TextEdit, f: Frame) -> El {
    let t = f.t;
    let input = text_input(now, TYPED)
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
        .h(TOUCH)
        .px(14.0)
        .py(11.0)
        .on_edit(move |s: &mut State| match s.form.as_mut().and_then(lens_of) {
            Some(l) => edit(l),
            None => &mut s.query,
        })
        .on_input_change(|s: &mut State, tx: &mut Tx| s.read_amounts(tx))
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
    boxed(input, f)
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
    let month = l.month;
    let on = s.lens_of(month).clone();
    let clear = !on.is_empty();
    let mut top = row().w_full().min_h(TOUCH).center_y().justify_between().child(head("Filter".into(), f).w(0.0).grow(1.0));
    if clear {
        top = top.child(action("clear-lens", "Clear", f).on_press(move |s: &mut State, tx: &mut Tx| {
            if month {
                s.use_glance(Lens::default(), tx);
            } else {
                let q = s.whole_lens().q;
                s.use_lens(Lens { q, ..Lens::default() }, tx);
            }
            s.lens_form(month);
        }));
    }
    let mut c = col().key("lens-form").w_full().gap(14.0).child(top);
    let now = if month { on.clone() } else { s.whole_lens() };
    // Overview has its month already, so it takes the rest of what's kept.
    let fits = |x: &Lens| if month { Lens { from: None, to: None, q: None, ..x.clone() } } else { x.clone() };
    if let Some(all) = s.lenses.as_ref().filter(|l| l.iter().any(|x| !month || !fits(&x.is.lens).is_empty())) {
        let mut r = row().w_full().gap(7.0).flex_wrap();
        for x in all.iter().filter(|x| !month || !fits(&x.is.lens).is_empty()) {
            let lens = fits(&x.is.lens);
            r = r.child(answer(format!("kept-{}", x.is.name), &x.is.name, (lens == now).then_some(t.accent), 13.0, f).max_w(f.width - 2.0 * space::EDGE).my(-3.0).checked(lens == now).on_press(move |s: &mut State, tx: &mut Tx| {
                if month { s.use_glance(lens.clone(), tx) } else { s.use_lens(lens.clone(), tx) }
                s.lens_form(month);
                tx.haptic(rune::Haptic::Selection);
            }));
        }
        c = c.child(col().w_full().gap(3.0).child(text("Kept").font(SMALL_BOLD).color(t.muted)).child(r));
    }
    if !month {
        c = c.child(group("when", "When", spans(&s.today).into_iter().map(|(_, a, b)| Filter::When(a, b)), month, s, f));
    }
    let mut people: Vec<String> = s.accounts.iter().flat_map(|a| a.owners.clone()).collect();
    for p in s.purchases.items.iter().map(|p| &p.owner).chain(&on.people) {
        if !people.contains(p) {
            people.push(p.clone());
        }
    }
    if people.len() > 1 {
        c = c.child(group("who", "Whose", people.into_iter().map(Filter::Person), month, s, f));
    }
    if month && !s.is_live() {
        // The demo has each person's months made up, and no others.
        return Some(("Filters", c));
    }
    c = c.child(group("only", "Only", Flag::ALL.map(Filter::Flag), month, s, f)).child(group("tag", "Tag", [Tag::Need, Tag::Nice, Tag::Fluff].map(Filter::Tag), month, s, f));
    c = c.child(
        col().w_full().gap(8.0).child(text("Amount").font(SMALL_BOLD).color(t.muted)).child(
            row().w_full().gap(8.0).child(amount("least", "At least", &l.min, |l| &mut l.min, f)).child(amount("most", "At most", &l.max, |l| &mut l.max, f)),
        ),
    );
    let mut used: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for p in &s.purchases.items {
        *used.entry(&p.account).or_default() += 1;
    }
    let mut accounts: Vec<String> = used.keys().map(|a| a.to_string()).collect();
    accounts.sort_by(|a, b| used[b.as_str()].cmp(&used[a.as_str()]).then(a.cmp(b)));
    for a in &on.accounts {
        if !accounts.contains(a) {
            accounts.push(a.clone());
        }
    }
    let mut categories: Vec<String> = s.choices.iter().map(|x| x.name.clone()).filter(|n| n != UNSORTED).collect();
    for a in &on.categories {
        if !categories.contains(a) {
            categories.push(a.clone());
        }
    }
    let more = accounts.len() > 6 || categories.len() > 8;
    c = c.child(group("category", "Category", few(categories, &on.categories, l.every, 8).into_iter().map(Filter::Category), month, s, f));
    c = c.child(group("account", "Account", few(accounts, &on.accounts, l.every, 6).into_iter().map(Filter::Account), month, s, f));
    if more {
        c = c.child(super::tiles::more("lens-more", l.every, f).on_press(|s: &mut State| {
            if let Some(l) = s.form.as_mut().and_then(lens_of) {
                l.every = !l.every;
            }
        }));
    }
    if !month && s.lenses.is_some() && (clear || now.q.is_some()) {
        c = c.child(match s.kept_lens() {
            Some(x) => {
                let id = x.id.clone();
                danger("forget-lens", format!("Forget {}", x.is.name), f).on_press(move |s: &mut State, tx: &mut Tx| s.forget_lens(&id, tx))
            }
            None => here("keep-lens", "Keep these filters", f).on_press(|s: &mut State| {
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
    let Form::Lens(l) = form else { return None };
    if l.naming {
        return None;
    }
    let done = |s: &mut State, tx: &mut Tx| {
        s.form = None;
        tx.blur();
    };
    if l.month {
        let m = s.months.get(s.at).map_or(String::new(), |m| month_title(m, &s.today));
        return Some(main_action("show-lens", format!("Show {m}"), true, false, f).on_press(done));
    }
    // Over the charts, the filter shows there, for their own months.
    if *s.nav.top() == crate::state::Page::Charts {
        return Some(main_action("show-lens", "Done", true, false, f).on_press(done));
    }
    let n = s.found().0;
    let show = match n {
        0 => "Nothing found".to_string(),
        1 => "Show 1 purchase".into(),
        n => format!("Show {n} purchases"),
    };
    Some(main_action("show-lens", show, n > 0, false, f).on_press(done))
}
