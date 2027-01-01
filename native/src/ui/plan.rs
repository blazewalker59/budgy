//! Plan: what the Budget leaves of the pay, each Category's Target beside what it usually costs, and the bills ahead.

use rune::{Color, El, ScrollSpec, Tx, col, el, icon, row, text};

use super::chart::{Bar, bars, split};
use super::theme::*;
use super::{Frame, TOUCH, figure, icons, tiles};
use crate::model::{Bill, BillLine, Plan, PlanCategory, Split, Status, Tag, away, day, dollars, month_name, month_title};
use crate::plan::Edit;
use crate::state::{Page, State};

const EDGE: f32 = 20.0;

/// A quiet button: words in the accent, a full finger tall.
pub fn words(key: impl Into<String>, name: impl Into<String>, ink: Color) -> El {
    let name = name.into();
    row().key(key.into()).role("button").label(name.clone()).focusable(true).min_h(TOUCH).center_y().press_scale(0.97).child(text(name).font(BODY_BOLD).color(ink).wrap().shrink().min_w(0.0))
}

pub fn heading(name: &str, f: Frame) -> El {
    text(name.to_string()).role("heading").font(HEAD).color(f.t.ink)
}

pub fn page(key: &'static str, tools: El, inside: El, f: Frame) -> El {
    let back = el()
        .key("back")
        .role("button")
        .label("Back")
        .focusable(true)
        .size(TOUCH, TOUCH)
        .center()
        .press_scale(0.9)
        .child(icon(&icons::LEFT, 22.0).color(f.t.accent))
        .on_press(|s: &mut State, tx: &mut Tx| s.back(tx));
    let bar = row().w_full().h(52.0).pl(8.0).pr(EDGE).center_y().justify_between().child(back).child(tools);
    let feed = col()
        .key(format!("{key}-scroll"))
        .role("main")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .child(inside.w_full().px(EDGE).pb(f.end() + 60.0))
        .scroll(ScrollSpec::default())
        .always_bounce_y(true);
    col().key(key).w_full().h_full().child(col().w_full().pt(f.top).child(bar)).child(feed)
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(p) = &s.plan else { return el() };
    let tab = |key: &'static str, name: &'static str, bills: bool| {
        let on = s.on_bills == bills;
        row().key(key).role("tab").label(name).checked(on).focusable(true).h(TOUCH).center_y().child(text(name).font(TITLE).color(if on { t.ink } else { t.muted.alpha(0.55) })).on_press(
            move |s: &mut State, tx: &mut Tx| {
                if s.on_bills != bills {
                    (s.on_bills, s.picked) = (bills, None);
                    tx.haptic(rune::Haptic::Selection);
                    tx.scroll_to_instant("plan-scroll", 0.0, 0.0);
                }
            },
        )
    };
    let head = row().role("tablist").w_full().px(EDGE).pt(f.top + 4.0).pb(8.0).gap(20.0).child(tab("budget", "Budget", false)).child(tab("bills", "Bills", true));
    let inside = if s.on_bills { bills(p, s, f) } else { budget(p, s, f) };
    let feed = col()
        .key("plan-scroll")
        .role("main")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .child(inside.w_full().px(EDGE).pt(12.0).pb(f.end()).gap(36.0))
        .scroll(ScrollSpec::default())
        .always_bounce_y(true);
    col().key("plan").w_full().h_full().child(head).child(feed)
}

// ------------------------------------------------------------ Budget

fn budget(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(span) = p.spans.get(s.span) else { return col() };
    let mut c = col().key("the-budget").child(take_home(p, &span.budget, &span.spends, f));
    let busy = |c: &&PlanCategory| !c.hidden && (c.target.is_some() || c.typical.iter().any(|x| *x != 0));
    for housing in [false, true] {
        let rows: Vec<&PlanCategory> = p.categories.iter().filter(busy).filter(|c| c.housing == housing).collect();
        if rows.is_empty() {
            continue;
        }
        let mut head = row().w_full().gap(12.0).center_y().justify_between().child(heading(if housing { "Housing" } else { "Everyday" }, f));
        if !housing {
            let n = span.months;
            let next = words("span", format!("{n}-month average"), t.accent).description("Changes how many months a typical one averages");
            head = head.flex_wrap().child(next.on_press(|s: &mut State, tx: &mut Tx| {
                s.span = (s.span + 1) % s.plan.as_ref().map_or(1, |p| p.spans.len().max(1));
                tx.haptic(rune::Haptic::Selection);
            }));
        }
        let mut list = col().key(if housing { "housing" } else { "everyday" }).w_full().child(head);
        if !housing && !span.low.is_empty() {
            let names: Vec<&str> = span.low.iter().map(|m| month_name(m)).collect();
            list = list.child(text(format!("{} may read low: a bank is behind", names.join(", "))).font(SMALL).color(t.muted).wrap());
        }
        for r in rows {
            list = list.child(target(r, s.span, f));
        }
        c = c.child(list);
    }
    let rest: Vec<&PlanCategory> = p.categories.iter().filter(|c| !busy(c)).collect();
    let mut more = col().key("more-categories").w_full();
    if s.empty_too {
        for r in &rest {
            more = more.child(target(r, s.span, f));
        }
    }
    let n = rest.len();
    if n > 0 {
        let name = if s.empty_too { "Fewer".to_string() } else { format!("{n} more with nothing in them") };
        more = more.child(words("empty-too", name, t.accent).on_press(|s: &mut State| s.empty_too = !s.empty_too));
    }
    c.child(more.child(words("new-category", "New Category", t.accent).on_press(|s: &mut State| s.category_form(None))))
}

/// What the Budget leaves of the pay, and where the rest of it goes.
fn take_home(p: &Plan, plan: &Split, typical: &Split, f: Frame) -> El {
    let t = f.t;
    if p.pay.monthly == 0 {
        return col()
            .key("take-home")
            .w_full()
            .gap(4.0)
            .child(figure("targets", dollars(p.targets, false), HERO, t.ink, f))
            .child(text("a month in Targets").font(BODY).color(t.muted))
            .child(words("add-pay", "Add your pay to see what's left", t.accent).on_press(|s: &mut State| s.pay_form(None)));
    }
    let over = plan.left < 0;
    let inks = [t.accent, t.need, t.planned];
    let names = ["Everyday", "Housing", "Bills"];
    let parts: Vec<(f32, Color)> = plan.parts.iter().zip(inks).map(|(p, ink)| (p.share, ink)).collect();
    let mut legend = col().w_full().gap(8.0);
    for ((part, ink), name) in plan.parts.iter().zip(inks).zip(names) {
        legend = legend.child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(el().size(10.0, 10.0).radius(5.0).fill(ink))
                .child(text(name).font(BODY).color(t.ink).w(0.0).grow(1.0).min_w(0.0))
                .child(figure(format!("part-{name}"), dollars(part.amount, false), BODY_BOLD, t.ink, f)),
        );
    }
    let usual = if typical.left < 0 { format!("A typical month runs {} over", dollars(-typical.left, false)) } else { format!("A typical month leaves {}", dollars(typical.left, false)) };
    col()
        .key("take-home")
        .w_full()
        .gap(18.0)
        .child(
            col()
                .w_full()
                .child(figure("left", dollars(plan.left.abs(), false), HERO, if over { t.over } else { t.ink }, f))
                .child(
                    row()
                        .key("open-pay")
                        .role("button")
                        .label(format!("{} of {} take-home. Your pay", if over { "over" } else { "left" }, dollars(p.pay.monthly, false)))
                        .focusable(true)
                        .min_h(TOUCH)
                        .gap(4.0)
                        .center_y()
                        .press_scale(0.98)
                        .child(text(format!("{} of {} take-home", if over { "over" } else { "left" }, dollars(p.pay.monthly, false))).font(BODY_BOLD).color(if over { t.over } else { t.accent }).wrap().shrink().min_w(0.0))
                        .child(icon(&icons::RIGHT, 16.0).color(if over { t.over } else { t.accent }))
                        .on_press(|s: &mut State, tx: &mut Tx| s.open_page(Page::Pay, "", tx)),
                ),
        )
        .child(split(&parts, 14.0, f))
        .child(legend)
        .child(text(usual).font(SMALL).color(t.muted).wrap())
}

/// A Category: its Target, and what it usually costs filling that up.
fn target(c: &PlanCategory, span: usize, f: Frame) -> El {
    let t = f.t;
    let typical = c.typical.get(span).copied().unwrap_or(0);
    let name = c.name.clone();
    let over = c.target.is_some_and(|x| typical > x);
    let (money, ink) = match c.target {
        Some(x) => (dollars(x, false), t.ink),
        None if c.hidden => ("Hidden".into(), t.muted),
        None => ("No Target".into(), t.muted),
    };
    let usual = format!("Typically {}", dollars(typical, false));
    let mut r = col()
        .key(format!("target-{}", c.name))
        .role("button")
        .label(format!("{}, {money}. {usual}", c.name))
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .py(10.0)
        .gap(7.0)
        .press_scale(0.98)
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Category, &name, tx))
        .child(
            row()
                .w_full()
                .gap(12.0)
                .justify_between()
                .child(text(c.name.clone()).font(BODY).color(t.ink).truncate().shrink().min_w(0.0))
                .child(figure(format!("target-of-{}", c.name), money, if c.target.is_some() { BODY_BOLD } else { BODY }, ink, f)),
        );
    if let Some(x) = c.target.filter(|x| *x > 0) {
        r = r.child(tiles::bar(typical, x, if over { t.over } else { t.accent }, 6.0, t.border));
    }
    if typical != 0 {
        r = r.child(text(usual).font(SMALL).color(if over { t.over } else { t.muted }));
    }
    r
}

// ------------------------------------------------------------ A Category

fn pill(key: String, name: &str, on: bool, ink: Color, f: Frame) -> El {
    let t = f.t;
    row()
        .key(key)
        .role("radio")
        .label(name.to_string())
        .checked(on)
        .focusable(true)
        .h(TOUCH)
        .px(16.0)
        .center()
        .radius(22.0)
        .fill(if on { ink } else { t.sunken })
        .press_scale(0.96)
        .child(text(name.to_string()).font(TILE).color(if on { if t.dark { t.background } else { Color::WHITE } } else { t.ink }))
}

/// One of a few, side by side. `press` gets which.
pub fn choose<T: Copy + PartialEq + 'static>(key: &str, all: &[(T, &str, Color)], now: T, press: fn(&mut State, T, &mut Tx), f: Frame) -> El {
    let mut r = row().key(key.to_string()).role("radiogroup").w_full().gap(8.0).flex_wrap();
    for (v, name, ink) in all {
        let v = *v;
        r = r.child(pill(format!("{key}-{name}"), name, v == now, *ink, f).on_press(move |s: &mut State, tx: &mut Tx| {
            tx.haptic(rune::Haptic::Selection);
            press(s, v, tx)
        }));
    }
    r
}

pub fn tags(t: &Theme) -> [(Tag, &'static str, Color); 3] {
    Tag::ALL.map(|x| (x, x.word(), t.tag(x)))
}

pub fn groups(t: &Theme) -> [(bool, &'static str, Color); 2] {
    [(false, "Everyday", t.accent), (true, "Housing", t.need)]
}

fn kind(s: &mut State, tag: Option<Tag>, housing: Option<bool>, tx: &mut Tx) {
    let Some(c) = s.plan_category(&s.looking) else { return };
    let was = (c.tag, c.housing);
    let to = (tag.unwrap_or(c.tag), housing.unwrap_or(c.housing));
    if was != to {
        let edit = Edit::Kind { name: c.name.clone(), tag: to.0, housing: to.1, was: Some(was) };
        s.edit(edit, tx);
    }
}

/// The month picked, on the left, and what it came to.
fn picked_line(month: String, amount: String, ink: Color, f: Frame) -> El {
    row()
        .key("picked")
        .role("status")
        .w_full()
        .gap(12.0)
        .justify_between()
        .child(text(month).font(BODY).color(f.t.muted).shrink().min_w(0.0).truncate())
        .child(text(amount).font(BODY_BOLD).color(ink))
}

pub fn category(s: &State, f: Frame) -> El {
    let t = f.t;
    let (Some(p), Some(c)) = (&s.plan, s.plan_category(&s.looking)) else { return page("category-page", el(), col(), f) };
    let typical = c.typical.get(s.span).copied().unwrap_or(0);
    let mut top = col().w_full().gap(2.0).child(text(c.name.clone()).role("heading").font(TITLE).color(t.ink).wrap());
    let change = words("change-target", if c.target.is_some() { "Change Target" } else { "Set a Target" }, t.accent).on_press(|s: &mut State| {
        let name = s.looking.clone();
        s.target_form(&name);
    });
    if let Some(x) = c.target {
        top = top.child(figure("target", dollars(x, x % 100 != 0), HERO, t.ink, f)).child(
            row().w_full().flex_wrap().justify_between().center_y().child(text("a month").font(BODY).color(t.muted)).child(change),
        );
    } else {
        top = top.child(change);
    }
    let mut inside = col().gap(32.0).child(top);

    if c.all.iter().any(|x| *x != 0) {
        let last = c.everyday.len().saturating_sub(1);
        let at = s.picked.unwrap_or(last).min(last);
        let (everyday, all) = (c.everyday[at], c.all[at]);
        let over = c.target.is_some_and(|x| everyday > x);
        let shown = c.everyday.iter().zip(&c.all).map(|(e, a)| Bar { parts: vec![(*e, if c.target.is_some_and(|x| *e > x) { t.over } else { t.accent }), (*a - *e, t.planned)] }).collect();
        let (from, to) = (p.months.first().map_or("", |m| month_name(m)), p.months.last().map_or("", |m| month_name(m)));
        let mut h = col()
            .w_full()
            .gap(12.0)
            .child(picked_line(month_title(&p.months[at], &p.today), dollars(everyday, false), if over { t.over } else { t.ink }, f))
            .child(bars("months-chart", format!("{} by month, {from} to {to}", c.name), shown, c.target.map(|x| (x, t.ink)), at, 132.0, f));
        // A bill kept out of the Target is the violet part.
        if all != everyday {
            h = h.child(text(format!("and {} in planned bills", dollars(all - everyday, false))).font(SMALL).color(t.planned).wrap());
        }
        let mut said = format!("Typically {} a month", dollars(typical, false));
        if p.pay.monthly > 0 {
            let share = (c.target.unwrap_or(typical) as f64 / p.pay.monthly as f64 * 100.0).round();
            said += &format!(", and {} {share}% of your pay", if c.target.is_some() { "the Target is" } else { "that's" });
        }
        inside = inside.child(h.child(text(said).font(SMALL).color(t.muted).wrap()));
    }
    if c.targets.len() > 1 {
        let mut list = col().w_full().gap(12.0).child(heading("Targets", f));
        for x in c.targets.iter().rev() {
            list = list.child(
                row()
                    .w_full()
                    .gap(12.0)
                    .justify_between()
                    .child(text(format!("From {}", month_title(&x.starts_month, &p.today))).font(BODY).color(t.muted).shrink().min_w(0.0))
                    .child(text(dollars(x.amount, x.amount % 100 != 0)).font(BODY_BOLD).color(t.ink)),
            );
        }
        inside = inside.child(list);
    }
    inside = inside.child(
        col()
            .w_full()
            .gap(14.0)
            .child(choose("tag", &tags(&t), c.tag, |s, x, tx| kind(s, Some(x), None, tx), f))
            .child(choose("group", &groups(&t), c.housing, |s, x, tx| kind(s, None, Some(x), tx), f)),
    );
    let name = c.name.clone();
    let mut more = col().w_full().child(words("see-purchases", "See its purchases", t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.show_category(&name, tx)));
    if c.name != crate::demo::UNSORTED {
        let (name, hidden) = (c.name.clone(), c.hidden);
        more = more
            .child(words("rename", "Rename", t.accent).on_press(|s: &mut State| {
                let name = s.looking.clone();
                s.category_form(Some(&name));
            }))
            .child(words("hide", if hidden { "Show" } else { "Hide" }, t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.edit(Edit::Hide { name: name.clone(), hidden: !hidden }, tx)));
        if c.unused {
            let drop = Edit::Drop { name: c.name.clone(), tag: c.tag, housing: c.housing };
            more = more.child(words("delete", "Delete", t.over).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)));
        }
    }
    page("category-page", el(), inside.child(more), f)
}

// ------------------------------------------------------------ Bills

fn bills(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("the-bills");
    if !p.bills.is_empty() && !p.forecast.is_empty() {
        let at = s.picked.unwrap_or(0).min(p.forecast.len() - 1);
        let m = &p.forecast[at];
        let shown = p.forecast.iter().map(|m| Bar { parts: vec![(m.everyday + m.housing, t.accent), (m.planned, t.planned)] }).collect();
        let mut h = col()
            .w_full()
            .gap(12.0)
            .child(picked_line(month_title(&m.month, &p.today), dollars(m.everyday + m.housing + m.planned, false), t.ink, f))
            .child(bars("ahead-chart", "The next 12 months: Targets, and the bills on top".into(), shown, None, at, 132.0, f));
        // Its bills under it; the room stays when it has none, so the page doesn't jump under a finger.
        let mut due = col().w_full().min_h(24.0).gap(6.0);
        if m.bills.is_empty() {
            due = due.child(text("Only your Targets").font(SMALL).color(t.muted));
        }
        for b in &m.bills {
            due = due.child(
                row()
                    .w_full()
                    .gap(12.0)
                    .justify_between()
                    .child(text(format!("{}{}", b.name, if b.paid { ", paid" } else { "" })).font(SMALL).color(t.planned).truncate().shrink().min_w(0.0))
                    .child(text(dollars(b.amount, false)).font(SMALL).color(t.planned)),
            );
        }
        h = h.child(due);
        c = c.child(h);
    }
    for x in &p.suggestions {
        let start = Bill { name: x.store.clone(), category: x.category.clone(), store: Some(x.store.clone()), amount: x.amount, cadence: x.cadence, anchor: x.next_due.clone(), ..Bill::new(&p.today) };
        c = c.child(
            col()
                .key(format!("idea-{}", x.store))
                .w_full()
                .px(16.0)
                .pt(16.0)
                .pb(6.0)
                .gap(4.0)
                .radius(22.0)
                .fill(t.surface)
                .child(text(format!("Is {} a bill?", x.store)).font(BODY_BOLD).color(t.ink).wrap())
                .child(text(format!("{} {}, next about {}", dollars(x.amount, false), x.cadence.words().to_lowercase(), day(&x.next_due))).font(SMALL).color(t.muted).wrap())
                .child(words(format!("plan-{}", x.store), "Plan for it", t.accent).on_press(move |s: &mut State| s.bill_form(Some(start.clone())))),
        );
    }
    for (status, name) in [(Status::Late, "Late"), (Status::Soon, "Coming up"), (Status::Later, "Later"), (Status::Paused, "Paused")] {
        let rows: Vec<&BillLine> = p.bills.iter().filter(|b| b.status == status).collect();
        if rows.is_empty() {
            continue;
        }
        let mut list = col().key(name).w_full().gap(4.0).child(heading(name, f));
        for b in rows {
            list = list.child(line(b, p, f));
        }
        c = c.child(list);
    }
    let mut end = col().w_full().gap(4.0);
    if p.set_aside > 0 {
        end = end.child(text(format!("{} a month covers the ones that aren't monthly", dollars(p.set_aside, false))).font(SMALL).color(t.muted).wrap());
    }
    if p.bills.is_empty() {
        end = end.child(text("Add a bill and it's here before it's due.").font(BODY).color(t.muted).wrap());
    }
    c.child(end.child(words("new-bill", "New bill", t.accent).on_press(|s: &mut State| s.bill_form(None))))
}

fn line(b: &BillLine, p: &Plan, f: Frame) -> El {
    let t = f.t;
    let late = b.status == Status::Late;
    let when = match &b.next {
        Some(d) => format!("{}, {}", day(d), away(d, &p.today)),
        None => b.plan.cadence.words().into(),
    };
    let id = b.plan.id.clone();
    row()
        .key(format!("bill-{}", b.plan.id))
        .role("button")
        .label(format!("{}, {}, {when}", b.plan.name, dollars(b.plan.amount, false)))
        .focusable(true)
        .w_full()
        .min_h(60.0)
        .gap(12.0)
        .center_y()
        .press_scale(0.98)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(text(b.plan.name.clone()).font(BODY_BOLD).color(if b.status == Status::Paused { t.muted } else { t.ink }).truncate())
                .child(text(when).font(SMALL).color(if late { t.over } else { t.muted }).truncate()),
        )
        .child(text(dollars(b.plan.amount, false)).font(BODY).color(t.ink))
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx))
}

pub fn bill(s: &State, f: Frame) -> El {
    let t = f.t;
    let found = s.plan.as_ref().and_then(|p| Some((p, p.bills.iter().find(|b| b.plan.id == s.looking)?)));
    let Some((p, b)) = found else { return page("bill-page", el(), col(), f) };
    let plan = b.plan.clone();
    let edit = {
        let plan = plan.clone();
        words("edit-bill", "Edit", t.accent).on_press(move |s: &mut State| s.bill_form(Some(plan.clone())))
    };
    let next = match (&b.next, b.status) {
        (_, Status::Paused) => ("Paused".to_string(), t.muted),
        (Some(d), Status::Late) => (format!("Due {}, no payment yet", day(d)), t.over),
        (Some(d), _) => (format!("Due {}, {}", day(d), away(d, &p.today)), t.ink),
        (None, _) => ("Nothing more due".into(), t.muted),
    };
    let counts = if b.in_target {
        format!("Part of the {} Target", plan.category)
    } else if b.monthly > 0 {
        format!("{} a month, on top of your Targets", dollars(b.monthly, false))
    } else {
        "On top of your Targets, when it's due".into()
    };
    let top = col()
        .w_full()
        .gap(2.0)
        .child(text(plan.name.clone()).role("heading").font(TITLE).color(t.ink).wrap())
        .child(figure("bill-amount", dollars(plan.amount, plan.amount % 100 != 0), HERO, t.ink, f))
        .child(text(plan.cadence.words()).font(BODY).color(t.muted))
        .child(text(next.0).font(BODY_BOLD).color(next.1).wrap().mt(14.0))
        .child(text(counts).font(BODY).color(t.muted).wrap());
    let mut inside = col().gap(32.0).child(top);
    let fact = |name: &'static str, value: String| {
        row().w_full().gap(16.0).justify_between().child(text(name).font(BODY).color(t.muted)).child(text(value).font(BODY).color(t.ink).truncate().shrink().min_w(0.0))
    };
    inside = inside.child(
        col().w_full().gap(12.0).child(fact("Category", plan.category.clone())).child(fact("Paid to", plan.store.clone().unwrap_or_else(|| "Any Store, by amount".into()))),
    );
    if plan.active && !b.paid.is_empty() {
        let mut list = col().w_full().gap(12.0).child(heading("Payments", f));
        for x in b.paid.iter().take(12) {
            let (said, ink) = match (&x.date, x.amount) {
                (Some(d), Some(a)) => (format!("{} on {}", dollars(a, a % 100 != 0), day(d)), t.ink),
                _ if x.waiting => ("Waiting".into(), t.muted),
                _ => ("None found".into(), t.over),
            };
            let year = if x.due.get(..4) == p.today.get(..4) { String::new() } else { format!(", {}", x.due.get(..4).unwrap_or("")) };
            list = list.child(row().w_full().gap(12.0).justify_between().child(text(format!("Due {}{year}", day(&x.due))).font(BODY).color(t.muted)).child(text(said).font(BODY).color(ink).truncate().shrink().min_w(0.0)));
        }
        inside = inside.child(list);
    }
    let (pause, drop) = (Edit::Bill { to: Some(Bill { active: !plan.active, ..plan.clone() }), was: Some(plan.clone()) }, Edit::Bill { to: None, was: Some(plan.clone()) });
    let more = col()
        .w_full()
        .child(words("pause-bill", if plan.active { "Pause" } else { "Resume" }, t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.edit(pause.clone(), tx)))
        .child(words("delete-bill", "Delete", t.over).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)));
    page("bill-page", edit, inside.child(more), f)
}

// ------------------------------------------------------------ Pay

pub fn pay(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(p) = &s.plan else { return page("pay-page", el(), col(), f) };
    let top = col()
        .w_full()
        .gap(2.0)
        .child(text("Take-home pay").role("heading").font(TITLE).color(t.ink).wrap())
        .child(figure("pay-monthly", dollars(p.pay.monthly, false), HERO, t.ink, f))
        .child(text("a month, averaged over the year").font(BODY).color(t.muted).wrap());
    let mut list = col().w_full();
    for x in &p.pay.schedules {
        let (one, n) = (x.schedule.clone(), &x.schedule);
        let words = format!("{}, next {}", n.cadence.words(), day(&x.next));
        list = list.child(
            row()
                .key(format!("pay-{}", n.id))
                .role("button")
                .label(format!("{}, {}, {words}", n.name, dollars(n.amount, n.amount % 100 != 0)))
                .focusable(true)
                .w_full()
                .min_h(64.0)
                .gap(12.0)
                .center_y()
                .press_scale(0.98)
                .child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text(n.name.clone()).font(BODY_BOLD).color(t.ink).truncate())
                        .child(text(words).font(SMALL).color(t.muted).wrap()),
                )
                .child(text(dollars(n.amount, n.amount % 100 != 0)).font(BODY).color(t.ink))
                .on_press(move |s: &mut State| s.pay_form(Some(one.clone()))),
        );
    }
    let mut inside = col().gap(32.0).child(top);
    if p.pay.monthly > 0 && !p.pay.months.is_empty() {
        let last = p.pay.months.len() - 1;
        let at = s.picked.unwrap_or(last).min(last);
        let m = &p.pay.months[at];
        let shown = p.pay.months.iter().map(|m| Bar { parts: vec![(m.spent, if m.left < 0 { t.over } else { t.accent })] }).collect();
        let left = if m.left < 0 { format!("{} over", dollars(-m.left, false)) } else { format!("{} left", dollars(m.left, false)) };
        inside = inside.child(
            col()
                .w_full()
                .gap(12.0)
                .child(picked_line(month_title(&m.month, &p.today), left, if m.left < 0 { t.over } else { t.accent }, f))
                .child(bars("pay-chart", "What each month spent, against the pay".into(), shown, Some((p.pay.monthly, t.ink)), at, 132.0, f))
                .child(text(format!("{} came in, {} went out", dollars(m.received, false), dollars(m.spent, false))).font(SMALL).color(t.muted).wrap()),
        );
    }
    page("pay-page", el(), inside.child(list.child(words("new-pay", "Add pay", t.accent).on_press(|s: &mut State| s.pay_form(None)))), f)
}
