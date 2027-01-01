//! Spending over time: what a filter comes to a month, against its Categories' Targets, and the Accounts and Stores
//! it's from. Every row is a filter to tap.

use rune::{El, Tx, col, el, icon, row, text};

use super::chart::{Bar, bars};
use super::parts::{Against, above, against, choose, column, columns, heading, on_its_way, page, rows, tool, total, words};
use super::theme::{motion, *};
use super::{Frame, TOUCH, glyphs, icons, tiles};
use crate::lens::Filter;
use crate::live::Part;
use crate::model::{CategoryShare, Period, Spend, dollars, month_name, month_title};
use crate::state::State;

/// Stores before "More".
const TOP: usize = 5;

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let filter = tool("charts-filter", "Filter", Some(&icons::FILTER), f).on_press(|s: &mut State| s.lens_form(false));
    let mut c = col().w_full().gap(space::PARTS);
    let mut top = col().w_full();
    if s.lens.from.is_none() {
        let all = Period::ALL.map(|(p, name, _)| (p, name, t.accent));
        top = top.child(choose("period", &all, s.explore.period, |s, p, tx| s.use_period(p, tx), f));
    }
    let (on, said) = (s.lens.filters(), s.query.text.trim().to_string());
    if !on.is_empty() || !said.is_empty() {
        top = top.child(row().key("chips").w_full().h(TOUCH).child(super::lens::chips(s, on, said, false, f)).scroll_x());
    }
    let inside = match s.spend() {
        Some((x, fresh)) => {
            let late = if fresh { None } else { s.unexplored() };
            let seen = if fresh { 1.0 } else { 0.45 };
            top = top.children(late.map(|code| missed(code, f)));
            c.child(top.child(figures(s, x, f).opacity(seen)).child(months(s, x, f).opacity(seen))).children(below(s, x, f).into_iter().map(|e| e.opacity(seen)))
        }
        None => {
            c = c.child(top);
            c.child(match s.unexplored() {
                Some(code) => missed(code, f),
                None => on_its_way(s, Part::Spending, "these", f).h(240.0),
            })
        }
    };
    page("charts", "Spending".into(), None, filter, inside, f)
}

/// It couldn't be had, and the way to ask again.
pub fn missed(code: &str, f: Frame) -> El {
    row()
        .key("missed")
        .w_full()
        .min_h(TOUCH)
        .gap(12.0)
        .center_y()
        .child(text(format!("These didn't load. Code {code}")).role("status").font(SMALL).color(f.t.nice).wrap().w(0.0).grow(1.0).min_w(0.0))
        .child(words("try-again", "Try again", None, None, f.t.accent).on_press(|s: &mut State, tx: &mut Tx| s.try_again(tx)))
}

fn percent(part: i64, all: i64) -> i64 {
    if all > 0 { (part as f64 / all as f64 * 100.0).round() as i64 } else { 0 }
}

/// Which months: "Sep to Nov", or the one.
fn span(x: &Spend, today: &str) -> String {
    match x.months.as_slice() {
        [] => String::new(),
        [one] => month_title(one, today),
        [a, .., b] => format!("{} to {}", &month_name(&format!("{a}-01"))[..3], &month_name(&format!("{b}-01"))[..3]),
    }
}

/// What it comes to a month, and how much of the whole and of the Targets that is.
fn figures(s: &State, x: &Spend, f: Frame) -> El {
    let (t, n) = (f.t, &x.totals);
    let one = x.months.len() == 1;
    let over = !x.selecting && n.target > 0 && n.selected > n.target;
    let when: El = if one && s.lens.from.is_none() {
        let at = x.every.iter().position(|m| *m == x.months[0]);
        let to = |i: Option<usize>| i.and_then(|i| x.every.get(i)).cloned();
        let arrow = |key: &'static str, name: &'static str, glyph, to: Option<String>| {
            super::parts::round(key, name, glyph, 18.0, if to.is_some() { t.accent } else { t.border }).disabled(to.is_none()).on_press(move |s: &mut State, tx: &mut Tx| {
                if let Some(m) = &to {
                    s.use_month(m.clone(), tx);
                }
            })
        };
        row()
            .center_y()
            .child(arrow("chart-earlier", "Earlier month", &icons::LEFT, to(at.and_then(|i| i.checked_sub(1)))))
            .child(text(span(x, &s.today)).key("chart-month").font(WORDS).color(t.ink))
            .child(arrow("chart-later", "Later month", &icons::RIGHT, to(at.map(|i| i + 1))).mr(-13.0))
    } else {
        text(if one { span(x, &s.today) } else { format!("a month, {}", span(x, &s.today)) }).font(SMALL).color(t.muted)
    };
    let mut parts = vec![];
    if x.selecting {
        parts.push(format!("{}% of everyday spending", percent(n.selected, n.total)));
    }
    if n.target > 0 {
        parts.push(match (x.selecting, over) {
            (true, _) => format!("{}% of Targets", percent(n.selected, n.target)),
            (_, true) => format!("{} over {} in Targets", dollars(n.selected - n.target, false), dollars(n.target, false)),
            _ => format!("{}% of {} in Targets", percent(n.selected, n.target), dollars(n.target, false)),
        });
    }
    let sum = total("spend", dollars(n.selected, false), if over { t.over } else { t.ink }, f);
    let head = if f.tight() { col().w_full().child(sum).child(when) } else { row().w_full().min_h(TOUCH).center_y().justify_between().gap(12.0).child(sum).child(when) };
    let mut c = col().key("figures").w_full().pt(4.0).child(head).child(text(parts.join(" · ")).role("status").font(SMALL).color(if over { t.over } else { t.muted }).wrap());
    if x.elsewhere > 0 {
        let words = format!("Nothing in this time, but {} purchase{} at others", x.elsewhere, if x.elsewhere == 1 { "" } else { "s" });
        let all = x.selecting.then(|| {
            super::parts::words("elsewhere", "Show", None, Some(&icons::RIGHT), t.accent).on_press(|s: &mut State, tx: &mut Tx| {
                let lens = s.whole_lens();
                s.find_only(lens, tx)
            })
        });
        c = c.child(row().w_full().min_h(TOUCH).gap(12.0).center_y().child(text(words).font(BODY).color(t.nice).wrap().w(0.0).grow(1.0).min_w(0.0)).children(all));
    }
    c
}

/// Month by month, a finger along them reads each.
fn months(s: &State, x: &Spend, f: Frame) -> El {
    let (t, n) = (f.t, &x.totals);
    if x.trend.is_empty() {
        return el();
    }
    let at = s.picked.unwrap_or(x.trend.len() - 1).min(x.trend.len() - 1);
    let m = &x.trend[at];
    let all: Vec<Bar> = x
        .trend
        .iter()
        .map(|m| Bar {
            month: m.month.clone(),
            parts: if x.selecting { vec![(m.selected, t.accent), ((m.total - m.selected.max(0)).max(0), t.muted)] } else { vec![(m.total, if n.target > 0 && m.total > n.target { t.over } else { t.accent })] },
        })
        .collect();
    let said = x.trend.iter().map(|m| format!("{} {}", month_name(&format!("{}-01", m.month)), dollars(if x.selecting { m.selected } else { m.total }, false))).collect::<Vec<_>>().join(", ");
    let line = (n.target > 0).then_some((n.target, t.ink.alpha(0.55)));
    let value = if x.selecting { format!("{} of {}", dollars(m.selected, false), dollars(m.total, false)) } else { dollars(m.total, false) };
    let key = if line.is_some() {
        let dash = row().gap(3.0).center_y().children((0..2).map(|_| el().size(6.0, 2.0).fill(t.ink.alpha(0.55))));
        Some(row().gap(5.0).center_y().a11y_hidden().child(dash).child(text("Targets").font(FINE).color(t.muted)))
    } else {
        None
    };
    let read = row()
        .key("month-read")
        .role("status")
        .w_full()
        .min_h(28.0)
        .gap(7.0)
        .center_y()
        .child(text(month_title(&m.month, &s.today)).font(SMALL_BOLD).color(t.ink))
        .child(text(value).font(SMALL).color(t.muted).truncate().w(0.0).grow(1.0).min_w(0.0))
        .children(key);
    col().key("by-month").w_full().pt(8.0).child(read).child(bars("spend-months", said, all, line, at, 104.0, f))
}

fn below(s: &State, x: &Spend, f: Frame) -> Vec<El> {
    let t = f.t;
    let mut out = vec![];
    // With a filter on, those it finds nothing in wait behind "More".
    let (some, none): (Vec<_>, Vec<_>) = x.categories.iter().partition(|c| if x.selecting { c.selected != 0 || s.lens.categories.contains(&c.name) } else { c.total != 0 });
    let mut lines: Vec<El> = some.into_iter().map(|c| category(s, x, c, f)).collect();
    if s.explore.every {
        lines.extend(none.iter().map(|c| category(s, x, c, f)));
    }
    if !none.is_empty() {
        lines.push(tiles::more("more-categories", s.explore.every, f).on_press(|s: &mut State| s.explore.every = !s.explore.every));
    }
    if !lines.is_empty() {
        out.push(col().key("by-category").w_full().child(heading("Categories", columns(column(if x.months.len() > 1 { "A month" } else { "Spent" }, f), f), f)).children(lines));
    }
    if !x.sources.is_empty() {
        let most = x.sources.iter().map(|a| a.amount).max().unwrap_or(1);
        let lines = x.sources.iter().map(|a| {
            let shown = s.account(&a.account).map_or(a.account.clone(), |h| h.shown().to_string());
            let on = s.lens.accounts.contains(&a.account);
            measured(format!("from-{}", a.account), shown, None, a.amount, most, a.selected, on, Filter::Account(a.account.clone()), f)
        });
        // An Account's figure is all it spent, whatever else the filter says.
        let what = match (x.selecting, x.months.len() > 1) {
            (true, true) => "All spending, a month",
            (true, false) => "All spending",
            (false, true) => "A month",
            _ => "Spent",
        };
        out.push(col().key("by-account").w_full().child(heading("Accounts", Some(text(what).font(FINE).color(t.muted)), f)).child(rows(lines, f)));
    }
    if !x.stores.is_empty() {
        let most = x.stores.iter().map(|a| a.amount).max().unwrap_or(1);
        let n = if s.explore.stores || x.stores.len() <= TOP + 1 { x.stores.len() } else { TOP };
        let lines = x.stores[..n].iter().map(|a| measured(format!("at-{}", a.store), a.store.clone(), Some(format!("{}×", a.purchases)), a.amount, most, true, s.lens.stores.contains(&a.store), Filter::Store(a.store.clone()), f));
        let mut c = col().key("by-store").w_full().child(heading("Stores", (x.months.len() > 1).then(|| text(format!("{} months", x.months.len())).font(FINE).color(t.muted)), f)).child(rows(lines, f));
        if x.stores.len() > TOP + 1 {
            c = c.child(above(tiles::more("more-stores", s.explore.stores, f).on_press(|s: &mut State| s.explore.stores = !s.explore.stores), f));
        }
        out.push(c);
    }
    if x.count > 0 {
        let name = if x.count == 1 { "Show the purchase".into() } else { format!("Show all {} purchases", x.count) };
        out.push(super::parts::main_action("show-explored", name, true, false, f).on_press(|s: &mut State, tx: &mut Tx| s.show_explored(tx)));
    }
    out
}

fn category(s: &State, x: &Spend, c: &CategoryShare, f: Frame) -> El {
    let name = c.name.clone();
    let on = s.lens.categories.contains(&name);
    let a = Against {
        key: format!("share-{name}"),
        name: &c.name,
        mark: (glyphs::of(&c.name), f.t.tag(c.tag)),
        word: if x.months.len() > 1 { "A month" } else { "Spent" },
        figures: format!("share-{name}"),
        now: if x.selecting { c.selected } else { c.total },
        target: c.target,
        none: "–",
        beside: None,
        all: x.selecting.then_some(c.total),
        on,
        trend: None,
    };
    against(&a, f).checked(on).description("Filters to it").on_press(move |s: &mut State, tx: &mut Tx| s.filter(Filter::Category(name.clone()), tx))
}

/// A name, its figure, and how it compares with the largest.
#[allow(clippy::too_many_arguments)]
fn measured(key: String, name: String, beside: Option<String>, amount: i64, most: i64, lit: bool, on: bool, to: Filter, f: Frame) -> El {
    let t = f.t;
    let ink = if on { t.accent } else if lit { t.ink } else { t.muted };
    let names = row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(7.0)
        .center_y()
        .children(on.then(|| icon(&icons::CHECK, 17.0).color(t.accent)))
        .child(text(name.clone()).font(BODY_BOLD).color(ink).truncate().shrink().min_w(0.0))
        .children(beside.clone().map(|b| text(b).font(SMALL).color(t.muted).a11y_hidden()));
    col()
        .key(key)
        .role("button")
        .label(format!("{name}, {}{}", dollars(amount, false), beside.map_or(String::new(), |b| format!(", {}", if b == "1×" { "1 purchase".into() } else { b.replace('×', " purchases") }))))
        .checked(on)
        .description("Filters to it")
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .gap(4.0)
        .justify_center()
        .press_scale(motion::PRESS_ROW)
        .child(row().w_full().gap(10.0).center_y().child(names).child(text(dollars(amount, false)).font(BODY).color(ink)))
        .child(tiles::bar(amount.max(0), most.max(1), if lit { t.accent } else { t.muted.alpha(0.5) }, 3.0, t.border))
        .on_press(move |s: &mut State, tx: &mut Tx| s.filter(to.clone(), tx))
}
