//! Plan: what the Budget leaves of the pay, each Category's Target beside what it usually costs, and the bills ahead.

use rune::{Color, El, Tx, col, el, row, text};

use super::chart::{Bar, bars, split};
use super::parts::{Against, above, act, action, against, choose, column, columns, danger, fact, feed, now, page, part, rows, subtab, subtabs, thing, tool, total, words};
use super::theme::{space, *};
use super::{Frame, TOUCH, figure, glyphs, icons};
use crate::model::{Bill, BillLine, Plan, PlanCategory, Split, Status, Tag, away, day, dollars, month_name, month_title};
use crate::plan::Edit;
use crate::live::Part;
use crate::state::{Page, State};

pub fn view(s: &State, f: Frame) -> El {
    let Some(p) = &s.plan else { return super::parts::on_its_way(s, Part::Plan, "Plan", f) };
    let tab = |key: &'static str, name: &'static str, bills: bool| {
        subtab(key, name, s.on_bills == bills, 0, f).on_press(move |s: &mut State, tx: &mut Tx| {
            if s.on_bills != bills {
                (s.on_bills, s.picked) = (bills, None);
                tx.haptic(rune::Haptic::Selection);
                tx.scroll_to_instant("plan-scroll", 0.0, 0.0);
            }
        })
    };
    let new = if s.on_bills {
        tool("new-bill", "New", None, f).label("New bill").on_press(|s: &mut State| s.bill_form(None))
    } else {
        tool("new-category", "New", None, f).label("New Category").on_press(|s: &mut State| s.category_form(None))
    };
    let head = subtabs(vec![tab("budget", "Budget", false), tab("bills", "Bills", true)], Some(new), f);
    let inside = if s.on_bills { bills(p, s, f) } else { budget(p, s, f) };
    let inside = col().gap(6.0).children(super::parts::older(s, Part::Plan, f)).child(inside.w_full().gap(space::PARTS));
    let feed = feed("plan-scroll", inside.w_full().px(space::EDGE).pt(8.0).pb(f.end()));
    col().key("plan").w_full().h_full().child(head).child(feed)
}

// ------------------------------------------------------------ Budget

fn budget(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(span) = p.spans.get(s.span) else { return col() };
    let mut c = col().key("the-budget").child(take_home(p, &span.budget, &span.spends, f));
    let busy = |c: &&PlanCategory| !c.hidden && (c.target.is_some() || c.typical.iter().any(|x| *x != 0));
    for housing in [false, true] {
        let list: Vec<&PlanCategory> = p.categories.iter().filter(busy).filter(|c| c.housing == housing).collect();
        if list.is_empty() {
            continue;
        }
        // The first column is an average, and its name is what changes how long a one.
        let average = || {
            words("span", format!("{}-month average", span.months), None, Some(&icons::DOWN), t.accent).description("Changes how many months a typical one averages").on_press(|s: &mut State, tx: &mut Tx| {
                s.span = (s.span + 1) % s.plan.as_ref().map_or(1, |p| p.spans.len().max(1));
                tx.haptic(rune::Haptic::Selection);
            })
        };
        let (name, key) = if housing { ("Housing", "housing") } else { ("Everyday", "everyday") };
        let end = columns(if housing { column("Typically", f) } else { average() }, f);
        // Large text: it goes under the name.
        let under = (end.is_none() && !housing).then(average);
        let low = (!housing && !span.low.is_empty()).then(|| {
            let names: Vec<&str> = span.low.iter().map(|m| month_name(m)).collect();
            text(format!("{} may read low: a bank is behind", names.join(", "))).font(FINE).color(t.muted).wrap().pt(7.0)
        });
        let lines = list.into_iter().map(|r| target(r, s.span, f));
        c = c.child(col().key(key).w_full().child(super::parts::heading(name, end, f)).children(under).children(low).children(lines));
    }
    let rest: Vec<&PlanCategory> = p.categories.iter().filter(|c| !busy(c)).collect();
    if rest.is_empty() {
        return c;
    }
    let name = if s.empty_too { "Fewer".to_string() } else { format!("{} more with nothing in them", rest.len()) };
    let glyph = if s.empty_too { &icons::UP } else { &icons::DOWN };
    let more = words("empty-too", name, None, Some(glyph), t.accent).on_press(|s: &mut State| s.empty_too = !s.empty_too);
    let shown = if s.empty_too { rest } else { vec![] };
    c.child(col().key("more-categories").w_full().mt(-14.0).child(more).children(shown.into_iter().map(|r| target(r, s.span, f))))
}

/// What the Budget leaves of the pay, and where the rest of it goes.
fn take_home(p: &Plan, plan: &Split, typical: &Split, f: Frame) -> El {
    let t = f.t;
    if p.pay.monthly == 0 {
        return col()
            .key("take-home")
            .w_full()
            .gap(4.0)
            .child(total("targets", dollars(p.targets, false), t.ink, f))
            .child(text("a month in Targets").font(BODY).color(t.muted))
            .child(action("add-pay", "Add your pay to see what's left", f).on_press(|s: &mut State| s.pay_form(None)));
    }
    let over = plan.left < 0;
    let inks = [t.accent, t.need, t.planned];
    let names = ["Everyday", "Housing", "Bills"];
    let parts: Vec<(f32, Color)> = plan.parts.iter().zip(inks).map(|(p, ink)| (p.share, ink)).collect();
    let mut legend = row().w_full().gap(14.0).flex_wrap().justify_between();
    for ((part, ink), name) in plan.parts.iter().zip(inks).zip(names) {
        legend = legend.child(
            row()
                .gap(5.0)
                .center_y()
                .child(el().size(9.0, 9.0).radius(4.5).fill(ink))
                .child(text(name).font(SMALL).color(t.muted))
                .child(figure(format!("part-{name}"), dollars(part.amount, false), SMALL_BOLD, t.ink, f)),
        );
    }
    let usual = if typical.left < 0 { format!("A typical month runs {} over", dollars(-typical.left, false)) } else { format!("A typical month leaves {}", dollars(typical.left, false)) };
    let pay = words("open-pay", format!("{} of {} take-home", if over { "over" } else { "left" }, dollars(p.pay.monthly, false)), None, Some(&icons::RIGHT), if over { t.over } else { t.accent })
        .description("Opens your pay")
        .on_press(|s: &mut State, tx: &mut Tx| s.open_page(Page::Pay, "", tx));
    col()
        .key("take-home")
        .w_full()
        .gap(7.0)
        .child(row().w_full().gap(8.0).flex_wrap().items_baseline().child(total("left", dollars(plan.left.abs(), false), if over { t.over } else { t.ink }, f)).child(pay.my(-8.0)))
        .child(split(&parts, 10.0, f))
        .child(legend)
        .child(text(usual).font(FINE).color(t.muted).wrap())
}

/// A Category: what it usually costs beside its Target.
fn target(c: &PlanCategory, span: usize, f: Frame) -> El {
    let name = c.name.clone();
    let x = Against {
        key: format!("target-{}", c.name),
        name: &c.name,
        mark: (glyphs::of(&c.name), f.t.tag(c.tag)),
        word: "Typically",
        figures: format!("plan-{}", c.name),
        now: c.typical.get(span).copied().unwrap_or(0),
        target: c.target,
        beside: None,
        none: if c.hidden { "Hidden" } else { "–" },
        all: None,
        on: false,
    };
    against(&x, f).on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Category, &name, tx))
}

// ------------------------------------------------------------ A Category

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

/// The same, where it's the chart's own total.
fn picked_big(month: String, amount: String, ink: Color, f: Frame) -> El {
    row()
        .key("picked")
        .role("status")
        .w_full()
        .gap(12.0)
        .flex_wrap()
        .items_baseline()
        .justify_between()
        .child(text(month).font(HEAD).color(f.t.ink))
        .child(text(amount).font(TITLE).color(ink))
}

/// What a chart's colours are.
fn key(all: &[(&'static str, Color)], f: Frame) -> El {
    let mut r = row().w_full().gap(18.0).justify_center().a11y_hidden();
    for (name, ink) in all {
        r = r.child(row().gap(6.0).center_y().child(el().size(10.0, 10.0).radius(3.0).fill(*ink)).child(text(*name).font(SMALL).color(f.t.muted)));
    }
    r
}

/// A page's figure, what it is, and what changes it, on one line.
pub fn headed(key: &'static str, value: String, what: &str, ink: Color, change: Option<El>, f: Frame) -> El {
    let said = row().gap(8.0).flex_wrap().items_baseline().w(0.0).grow(1.0).min_w(0.0).child(total(key, value, ink, f)).child(text(what.to_string()).font(SMALL).color(f.t.muted).wrap().shrink().min_w(0.0));
    row().w_full().gap(10.0).center_y().child(said).children(change)
}

pub fn category(s: &State, f: Frame) -> El {
    let t = f.t;
    let (Some(p), Some(c)) = (&s.plan, s.plan_category(&s.looking)) else { return page("category-page", String::new(), None, el(), col(), f) };
    let typical = c.typical.get(s.span).copied().unwrap_or(0);
    let change = tool("change-target", if c.target.is_some() { "Change" } else { "Set a Target" }, None, f).label(if c.target.is_some() { "Change Target" } else { "Set a Target" }).on_press(|s: &mut State| {
        let name = s.looking.clone();
        s.target_form(&name);
    });
    let top = match c.target {
        Some(x) => headed("target", dollars(x, x % 100 != 0), "Target a month", t.ink, Some(change), f),
        None => row().w_full().justify_between().center_y().child(text("No Target").font(BODY).color(t.muted)).child(change),
    };
    let mut inside = col().gap(space::PAGE_PARTS).child(top);

    if c.all.iter().any(|x| *x != 0) {
        let last = c.everyday.len().saturating_sub(1);
        let at = s.picked.unwrap_or(last).min(last);
        let (everyday, all) = (c.everyday[at], c.all[at]);
        let over = c.target.is_some_and(|x| everyday > x);
        let shown = c.everyday.iter().zip(&c.all).zip(&p.months).map(|((e, a), m)| Bar { month: m.clone(), parts: vec![(*e, if c.target.is_some_and(|x| *e > x) { t.over } else { t.accent }), (*a - *e, t.planned)] }).collect();
        let (from, to) = (p.months.first().map_or("", |m| month_name(m)), p.months.last().map_or("", |m| month_name(m)));
        let mut h = col()
            .w_full()
            .gap(12.0)
            .child(picked_line(month_title(&p.months[at], &p.today), dollars(everyday, false), if over { t.over } else { t.ink }, f))
            .child(bars("months-chart", format!("{} by month, {from} to {to}", c.name), shown, c.target.map(|x| (x, t.ink)), at, 96.0, f));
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
        let lines = c.targets.iter().rev().map(|x| {
            row()
                .w_full()
                .min_h(36.0)
                .gap(12.0)
                .center_y()
                .justify_between()
                .child(text(format!("From {}", month_title(&x.starts_month, &p.today))).font(BODY).color(t.muted).shrink().min_w(0.0))
                .child(text(dollars(x.amount, x.amount % 100 != 0)).font(BODY_BOLD).color(t.ink))
        });
        inside = inside.child(part("Targets", None, lines, f));
    }
    inside = inside.child(
        col()
            .w_full()
            .gap(6.0)
            .child(choose("tag", &tags(&t), c.tag, |s, x, tx| kind(s, Some(x), None, tx), f))
            .child(choose("group", &groups(&t), c.housing, |s, x, tx| kind(s, None, Some(x), tx), f)),
    );
    let name = c.name.clone();
    let mut more = vec![act("see-purchases", "See its purchases", f).on_press(move |s: &mut State, tx: &mut Tx| s.show_category(&name, tx))];
    let mut edit = el();
    if c.name != crate::demo::UNSORTED {
        let (name, hidden) = (c.name.clone(), c.hidden);
        edit = tool("rename", "Rename", None, f).on_press(|s: &mut State| {
            let name = s.looking.clone();
            s.category_form(Some(&name));
        });
        more.push(now("hide", if hidden { "Show" } else { "Hide" }, f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(Edit::Hide { name: name.clone(), hidden: !hidden }, tx)));
        if c.unused {
            let drop = Edit::Drop { name: c.name.clone(), tag: c.tag, housing: c.housing };
            more.push(danger("delete", "Delete", f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)));
        }
    }
    page("category-page", c.name.clone(), Some(super::parts::mark((glyphs::of(&c.name), t.tag(c.tag)), 22.0)), edit, inside.child(above(rows(more, f), f)), f)
}

// ------------------------------------------------------------ Bills

fn bills(p: &Plan, s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("the-bills");
    if !p.bills.is_empty() && !p.forecast.is_empty() {
        let at = s.picked.unwrap_or(0).min(p.forecast.len() - 1);
        let m = &p.forecast[at];
        let shown = p.forecast.iter().map(|m| Bar { month: m.month.clone(), parts: vec![(m.everyday + m.housing, t.accent), (m.planned, t.planned)] }).collect();
        let mut h = col()
            .w_full()
            .gap(8.0)
            .child(picked_big(month_title(&m.month, &p.today), dollars(m.everyday + m.housing + m.planned, false), t.ink, f))
            .child(bars("ahead-chart", "The next 12 months: Targets, and the bills on top".into(), shown, None, at, 96.0, f))
            .child(key(&[("Targets", t.accent), ("Bills", t.planned)], f));
        // Its bills under it; the room stays when it has none, so the page doesn't jump under a finger.
        let mut due = col().w_full().min_h(20.0).gap(3.0);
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
    if !p.suggestions.is_empty() {
        let ideas = p.suggestions.iter().map(|x| {
            let start = Bill { name: x.store.clone(), category: x.category.clone(), store: Some(x.store.clone()), amount: x.amount, cadence: x.cadence, anchor: x.next_due.clone(), ..Bill::new(&p.today) };
            let words = col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(text(format!("Is {} a bill?", x.store)).font(BODY_BOLD).color(t.ink).wrap())
                .child(text(format!("{} {}, next about {}", dollars(x.amount, false), x.cadence.words().to_lowercase(), day(&x.next_due))).font(SMALL).color(t.muted).wrap());
            row().key(format!("idea-{}", x.store)).w_full().min_h(TOUCH).py(4.0).gap(10.0).center_y().child(words).child(tool(format!("plan-{}", x.store), "Plan for it", None, f).on_press(move |s: &mut State| s.bill_form(Some(start.clone()))))
        });
        c = c.child(above(rows(ideas, f), f));
    }
    for (status, name) in [(Status::Late, "Late"), (Status::Soon, "Coming up"), (Status::Later, "Later"), (Status::Paused, "Paused")] {
        let list: Vec<&BillLine> = p.bills.iter().filter(|b| b.status == status).collect();
        if !list.is_empty() {
            c = c.child(part(name, None, list.into_iter().map(|b| line(b, p, f)), f).key(name));
        }
    }
    if p.set_aside > 0 {
        c = c.child(text(format!("{} a month covers the ones that aren't monthly", dollars(p.set_aside, false))).font(SMALL).color(t.muted).wrap());
    }
    if p.bills.is_empty() {
        c = c.child(text("Add a bill and it's here before it's due.").font(BODY).color(t.muted).wrap());
    }
    c
}

fn line(b: &BillLine, p: &Plan, f: Frame) -> El {
    let t = f.t;
    let late = b.status == Status::Late;
    let when = match &b.next {
        // Its day is at the row's start.
        Some(d) => away(d, &p.today),
        None => b.plan.cadence.words().into(),
    };
    let id = b.plan.id.clone();
    let said = format!("{}, {}, {}{when}", b.plan.name, dollars(b.plan.amount, false), b.next.as_ref().map_or(String::new(), |d| format!("{}, ", day(d))));
    let r = thing(Thing::Bill, b.plan.name.clone());
    let r = match &b.next {
        Some(d) => r.due(&day(d), t.planned),
        None => r,
    };
    r
        .quiet(b.status == Status::Paused)
        .under(when, if late { t.over } else { t.muted })
        .amount(dollars(b.plan.amount, false), t.ink, f)
        .build(Some(format!("bill-{}", b.plan.id)), said, f)
        .on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Bill, &id, tx))
}

pub fn bill(s: &State, f: Frame) -> El {
    let t = f.t;
    let found = s.plan.as_ref().and_then(|p| Some((p, p.bills.iter().find(|b| b.plan.id == s.looking)?)));
    let Some((p, b)) = found else { return page("bill-page", String::new(), None, el(), col(), f) };
    let plan = b.plan.clone();
    let edit = {
        let plan = plan.clone();
        tool("edit-bill", "Edit", None, f).on_press(move |s: &mut State| s.bill_form(Some(plan.clone())))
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
        .gap(3.0)
        .child(headed("bill-amount", dollars(plan.amount, plan.amount % 100 != 0), &plan.cadence.words().to_lowercase(), t.ink, None, f))
        .child(text(next.0).font(BODY_BOLD).color(next.1).wrap())
        .child(text(counts).font(SMALL).color(t.muted).wrap());
    let mut inside = col().gap(space::PAGE_PARTS).child(top);
    inside = inside.child(above(rows([fact("Category", plan.category.clone(), f), fact("Paid to", plan.store.clone().unwrap_or_else(|| "Any Store, by amount".into()), f)], f), f));
    if plan.active && !b.paid.is_empty() {
        let mut list = vec![];
        for x in b.paid.iter().take(12) {
            let (said, ink) = match (&x.date, x.amount) {
                (Some(d), Some(a)) => (format!("{} on {}", dollars(a, a % 100 != 0), day(d)), t.ink),
                _ if x.waiting => ("Waiting".into(), t.muted),
                _ => ("None found".into(), t.over),
            };
            let year = if x.due.get(..4) == p.today.get(..4) { String::new() } else { format!(", {}", x.due.get(..4).unwrap_or("")) };
            list.push(row().w_full().min_h(36.0).py(5.0).gap(12.0).center_y().justify_between().child(text(format!("Due {}{year}", day(&x.due))).font(BODY).color(t.muted)).child(text(said).font(BODY).color(ink).wrap().shrink().min_w(0.0)));
        }
        inside = inside.child(part("Payments", None, list, f));
    }
    let (pause, drop) = (Edit::Bill { to: Some(Bill { active: !plan.active, ..plan.clone() }), was: Some(plan.clone()) }, Edit::Bill { to: None, was: Some(plan.clone()) });
    let more = [
        now("pause-bill", if plan.active { "Pause" } else { "Resume" }, f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(pause.clone(), tx)),
        danger("delete-bill", "Delete", f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(drop.clone(), tx)),
    ];
    page("bill-page", plan.name.clone(), None, edit, inside.child(above(rows(more, f), f)), f)
}

// ------------------------------------------------------------ Pay

pub fn pay(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(p) = &s.plan else { return page("pay-page", String::new(), None, el(), col(), f) };
    let top = headed("pay-monthly", dollars(p.pay.monthly, false), "a month, over the year", t.ink, None, f);
    let mut list = vec![];
    for x in &p.pay.schedules {
        let (one, n) = (x.schedule.clone(), &x.schedule);
        let words = format!("{}, next {}", n.cadence.words(), day(&x.next));
        list.push(
            thing(Thing::Pay, n.name.clone())
                .under(words.clone(), t.muted)
                .amount(dollars(n.amount, n.amount % 100 != 0), t.ink, f)
                .build(Some(format!("pay-{}", n.id)), format!("{}, {}, {words}", n.name, dollars(n.amount, n.amount % 100 != 0)), f)
                .on_press(move |s: &mut State| s.pay_form(Some(one.clone()))),
        );
    }
    let mut inside = col().gap(space::PAGE_PARTS).child(top);
    if p.pay.monthly > 0 && !p.pay.months.is_empty() {
        let last = p.pay.months.len() - 1;
        let at = s.picked.unwrap_or(last).min(last);
        let m = &p.pay.months[at];
        let shown = p.pay.months.iter().map(|m| Bar { month: m.month.clone(), parts: vec![(m.spent, if m.left < 0 { t.over } else { t.accent })] }).collect();
        let left = if m.left < 0 { format!("{} over", dollars(-m.left, false)) } else { format!("{} left", dollars(m.left, false)) };
        inside = inside.child(
            col()
                .w_full()
                .gap(12.0)
                .child(picked_line(month_title(&m.month, &p.today), left, if m.left < 0 { t.over } else { t.accent }, f))
                .child(bars("pay-chart", "What each month spent, against the pay".into(), shown, Some((p.pay.monthly, t.ink)), at, 96.0, f))
                .child(text(format!("{} came in, {} went out", dollars(m.received, false), dollars(m.spent, false))).font(SMALL).color(t.muted).wrap()),
        );
    }
    if !list.is_empty() {
        inside = inside.child(part("Paydays", None, list, f));
    }
    page("pay-page", "Take-home pay".into(), None, tool("new-pay", "Add pay", None, f).on_press(|s: &mut State| s.pay_form(None)), inside, f)
}
