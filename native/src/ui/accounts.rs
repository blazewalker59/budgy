//! Accounts: what each holds or owes and net worth over time; and Money in, where each one is said to be income, a
//! transfer, or paying back a Category.

use rune::{Color, El, Haptic, ScrollSpec, Tx, col, el, row, text};

use super::chart::line;
use super::plan::{choose, heading, page, words};
use super::theme::*;
use super::{Frame, TOUCH, figure};
use crate::model::{Account, Accounts, Money, Use, day, day_year, dollars, month_title};
use crate::plan::Form;
use crate::state::{Page, State};

const EDGE: f32 = 20.0;

/// A label's words and their ground, as the web has them (src/lib/model/labels.ts).
pub fn paint(color: &str, t: &Theme) -> (Color, Color) {
    let [light, on_light, dark, on_dark] = match color {
        "red" => [0xfee2e2, 0x991b1b, 0x45201f, 0xfca5a5],
        "orange" => [0xffedd5, 0x9a3412, 0x432914, 0xfdba74],
        "amber" => [0xfef3c7, 0x92400e, 0x3f3212, 0xfcd34d],
        "green" => [0xdcfce7, 0x166534, 0x173723, 0x86efac],
        "teal" => [0xccfbf1, 0x115e59, 0x123a37, 0x5eead4],
        "sky" => [0xe0f2fe, 0x075985, 0x112f43, 0x7dd3fc],
        "blue" => [0xdbeafe, 0x1e40af, 0x1b2a4d, 0x93c5fd],
        "violet" => [0xede9fe, 0x5b21b6, 0x2c2150, 0xc4b5fd],
        "pink" => [0xfce7f3, 0x9d174d, 0x441b30, 0xf9a8d4],
        _ => [0xe2e8f0, 0x334155, 0x2a3441, 0xcbd5e1],
    };
    if t.dark { (Color::srgb(dark), Color::srgb(on_dark)) } else { (Color::srgb(light), Color::srgb(on_light)) }
}

pub fn chip(s: &State, name: &str, f: Frame) -> El {
    let color = s.accounts.iter().flat_map(|a| &a.labels).find(|l| l.name == name).map_or("slate", |l| l.color.as_str());
    let (ground, ink) = paint(color, &f.t);
    row().h(24.0).px(9.0).center().radius(12.0).fill(ground).child(text(name.to_string()).font(SMALL).color(ink).truncate())
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(a) = &s.accounts else { return el() };
    let n = a.money_in.to_review;
    let tab = |key: &'static str, name: &'static str, money: bool| {
        let on = s.on_money == money;
        let mut r = row().key(key).role("tab").label(if money && n > 0 { format!("{name}, {n} to review") } else { name.into() }).checked(on).focusable(true).h(TOUCH).gap(7.0).center_y();
        r = r.child(text(name).font(TITLE).color(if on { t.ink } else { t.muted.alpha(0.55) }));
        if money && n > 0 {
            r = r.child(row().min_w(22.0).h(22.0).px(6.0).center().radius(11.0).fill(t.accent).child(text(n.to_string()).font(TAB).color(t.on_accent)));
        }
        r.on_press(move |s: &mut State, tx: &mut Tx| {
            if s.on_money != money {
                (s.on_money, s.held) = (money, None);
                tx.haptic(Haptic::Selection);
                tx.scroll_to_instant("accounts-scroll", 0.0, 0.0);
            }
        })
    };
    let head = row().role("tablist").w_full().px(EDGE).pt(f.top + 4.0).pb(8.0).gap(20.0).child(tab("held", "Accounts", false)).child(tab("money-in", "Money in", true));
    let inside = if s.on_money { money_in(a, f) } else { held(a, s, f) };
    let feed = col()
        .key("accounts-scroll")
        .role("main")
        .w_full()
        .h(0.0)
        .grow(1.0)
        .min_h(0.0)
        .child(inside.w_full().px(EDGE).pt(12.0).pb(f.end()).gap(36.0))
        .scroll(ScrollSpec::default())
        .always_bounce_y(true);
    col().key("accounts").w_full().h_full().child(head).child(feed)
}

// ------------------------------------------------------------ What's held

fn held(a: &Accounts, s: &State, f: Frame) -> El {
    let t = f.t;
    if a.accounts.is_empty() {
        return col()
            .key("no-accounts")
            .gap(8.0)
            .child(text("Add an Account and your net worth starts here.").font(BODY).color(t.muted).wrap())
            .child(words("new-account", "New Account", t.accent).on_press(|s: &mut State| s.account_form(None)));
    }
    let mut c = col().key("held-accounts").child(worth(a, s, f));
    for g in &a.groups {
        let total = match g.equity {
            Some(x) => format!("{} yours", dollars(x, false)),
            None => dollars(g.total, false),
        };
        let mut list = col().key(format!("group-{}", g.title)).w_full().gap(2.0).child(
            row()
                .w_full()
                .gap(12.0)
                .justify_between()
                .items_baseline()
                .child(heading(&g.title, f).shrink().min_w(0.0).truncate())
                .children((g.accounts.len() > 1).then(|| figure(format!("total-{}", g.title), total, BODY, t.muted, f))),
        );
        for name in &g.accounts {
            list = list.children(s.account(name).map(|x| account(x, a, s, f)));
        }
        c = c.child(list);
    }
    let mut end = col().w_full();
    if !a.closed.is_empty() {
        let n = a.closed.len();
        if s.all_held {
            for name in &a.closed {
                end = end.children(s.account(name).map(|x| account(x, a, s, f)));
            }
        }
        let name = if s.all_held { "Hide the closed ones".to_string() } else { format!("{n} closed") };
        end = end.child(words("closed", name, t.accent).on_press(|s: &mut State| s.all_held = !s.all_held));
    }
    c.child(end.child(words("new-account", "New Account", t.accent).on_press(|s: &mut State| s.account_form(None))))
}

/// The one big figure, and how it got there: net worth, or either half of it.
fn worth(a: &Accounts, s: &State, f: Frame) -> El {
    let t = f.t;
    let (now, line_of, ink) = match s.side {
        1 => (a.worth.assets, &a.time.assets, t.accent),
        2 => (a.worth.debts, &a.time.debts, t.over),
        _ => (a.worth.net, &a.time.net, t.accent),
    };
    let on = s.held.filter(|i| *i < line_of.len());
    let shown = on.map_or(now, |i| line_of[i]);
    let under = if let Some(i) = on {
        row().h(TOUCH).center_y().child(text(day_year(&a.time.dates[i], &a.today)).font(BODY).color(t.muted))
    } else if let (Some(b), Some(first)) = (&a.baseline, line_of.first()) {
        let change = now - first;
        let word = if change < 0 { "Down" } else { "Up" };
        // More owed isn't good news.
        let good = (change >= 0) != (s.side == 2);
        let said = if change == 0 { "The same".to_string() } else { format!("{word} {}", dollars(change.abs(), false)) };
        words("worth-start", format!("{said} since {}", day_year(&b.date, &a.today)), if good || change == 0 { t.accent } else { t.over })
            .description("Changes the day it's counted from")
            .on_press(|s: &mut State| s.start_form())
    } else {
        el()
    };
    let mut c = col()
        .key("worth")
        .w_full()
        .gap(14.0)
        .child(col().w_full().child(figure("worth-figure", dollars(shown, false), HERO, if shown < 0 { t.over } else { t.ink }, f)).child(under));
    if line_of.len() > 1 {
        c = c.child(line("worth-chart", "Since then, day by day".into(), line_of, ink, on, 132.0, f));
    }
    let sides = [(0, "Net worth", t.accent), (1, "Have", t.accent), (2, "Owe", t.over)];
    c.child(choose("side", &sides, s.side, |s, x, _| (s.side, s.held) = (x, None), f))
}

fn account(x: &Account, a: &Accounts, s: &State, f: Frame) -> El {
    let t = f.t;
    let name = x.name.clone();
    let money = x.balance.map_or("Add its balance".into(), |b| dollars(b, false));
    let (under, ink) = if x.stale {
        (x.as_of.as_ref().map(|d| format!("Last known {}", day_year(d, &a.today))), t.nice)
    } else if let Some(e) = &x.equity {
        (Some(format!("{} owed, {} yours", dollars(e.owed, false), dollars(e.left, false))), t.muted)
    } else {
        (x.is.institution.clone(), t.muted)
    };
    let said = format!("{}, {money}{}", x.name, under.as_ref().map_or(String::new(), |u| format!(". {u}")));
    let mut title = row().w_full().gap(8.0).center_y().min_w(0.0);
    if let Some(l) = &x.is.label {
        title = title.child(chip(s, l, f));
    }
    title = title.child(text(x.shown().to_string()).font(BODY_BOLD).color(if x.is.closed { t.muted } else { t.ink }).truncate().shrink().min_w(0.0));
    row()
        .key(format!("account-{}", x.name))
        .role("button")
        .label(said)
        .focusable(true)
        .w_full()
        .min_h(60.0)
        .gap(12.0)
        .center_y()
        .press_scale(0.98)
        .child(col().w(0.0).grow(1.0).min_w(0.0).gap(2.0).child(title).children(under.map(|u| text(u).font(SMALL).color(ink).truncate())))
        .child(match x.balance {
            Some(_) => figure(format!("balance-{}", x.name), money, BODY, if x.is.closed { t.muted } else { t.ink }, f),
            None => text(money).font(SMALL).color(t.accent),
        })
        .on_press(move |s: &mut State, tx: &mut Tx| {
            (s.held, s.all_held) = (None, false);
            s.open_page(Page::Account, &name, tx);
        })
}

// ------------------------------------------------------------ One Account

/// How many Balances show before the rest are asked for.
const FEW: usize = 6;

pub fn one(s: &State, f: Frame) -> El {
    let t = f.t;
    let (Some(a), Some(x)) = (&s.accounts, s.account(&s.looking)) else { return page("account-page", el(), col(), f) };
    let name = x.name.clone();
    let on = s.held.filter(|i| *i < x.months.len());
    let mut title = row().w_full().gap(10.0).center_y().flex_wrap();
    if let Some(l) = &x.is.label {
        title = title.child(chip(s, l, f));
    }
    title = title.child(text(x.shown().to_string()).role("heading").font(TITLE).color(t.ink).wrap().shrink().min_w(0.0));
    let mut top = col().w_full().gap(2.0).child(title);
    if let Some(b) = x.balance {
        let shown = on.map_or(b, |i| x.months[i].value);
        let under = match on {
            Some(i) => month_title(&x.months[i].month, &a.today),
            None => format!("{}{}", if x.is.kind.debt() { "owed on " } else { "on " }, x.as_of.as_ref().map_or(String::new(), |d| day_year(d, &a.today))),
        };
        top = top.child(figure("account-balance", dollars(shown, shown % 100 != 0), HERO, t.ink, f)).child(text(under).font(BODY).color(if x.stale && on.is_none() { t.nice } else { t.muted }));
    }
    if !x.is.closed {
        let name = name.clone();
        top = top.child(words("set-balance", if x.balance.is_some() { "Update its balance" } else { "Add its balance" }, t.accent).on_press(move |s: &mut State| s.balance_form(&name, None)));
    }
    let mut inside = col().gap(32.0).child(top);
    if x.months.len() > 1 {
        let values: Vec<i64> = x.months.iter().map(|m| m.value).collect();
        inside = inside.child(line("account-chart", format!("{} by month", x.name), &values, if x.is.kind.debt() { t.over } else { t.accent }, on, 132.0, f));
    }
    let fact = |name: &'static str, value: String| {
        row().w_full().gap(16.0).justify_between().child(text(name).font(BODY).color(t.muted)).child(text(value).font(BODY).color(t.ink).truncate().shrink().min_w(0.0))
    };
    let mut facts = col().w_full().gap(12.0);
    if x.shown() != x.name {
        facts = facts.child(fact("Name", x.name.clone()));
    }
    facts = facts.child(fact("Kind", x.is.kind.words().into())).child(fact("Whose", x.is.owner.clone()));
    if let Some(i) = &x.is.institution {
        facts = facts.child(fact("Bank", i.clone()));
    }
    if let Some(h) = &x.is.secured_by {
        facts = facts.child(fact("Against", h.clone()));
    }
    if let Some(e) = &x.equity {
        facts = facts.child(fact("Owed on it", dollars(e.owed, false))).child(fact("Yours", dollars(e.left, false)));
    }
    inside = inside.child(facts);
    if !x.balances.is_empty() {
        let mut list = col().w_full().child(heading("Balances", f));
        for b in x.balances.iter().take(if s.all_held { usize::MAX } else { FEW }) {
            let (name, old) = (name.clone(), b.clone());
            list = list.child(
                row()
                    .key(format!("on-{}", b.date))
                    .role("button")
                    .label(format!("{}, {}", day_year(&b.date, &a.today), dollars(b.amount, true)))
                    .focusable(true)
                    .w_full()
                    .min_h(TOUCH)
                    .gap(12.0)
                    .center_y()
                    .justify_between()
                    .press_scale(0.98)
                    .child(text(day_year(&b.date, &a.today)).font(BODY).color(t.muted))
                    .child(text(dollars(b.amount, true)).font(BODY).color(t.ink))
                    .on_press(move |s: &mut State| s.balance_form(&name, Some(old.clone()))),
            );
        }
        if x.balances.len() > FEW {
            list = list.child(words("all-balances", if s.all_held { "Fewer" } else { "More" }, t.accent).on_press(|s: &mut State| s.all_held = !s.all_held));
        }
        inside = inside.child(list);
    }
    let mut more = col().w_full();
    if x.purchases > 0 {
        let name = name.clone();
        let n = x.purchases;
        more = more.child(words("see-purchases", format!("See its {n} purchase{}", if n == 1 { "" } else { "s" }), t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.show_account(&name, tx)));
    }
    let close = name.clone();
    more = more.child(words("close-account", if x.is.closed { "Reopen" } else { "Close" }, t.accent).on_press(move |s: &mut State, tx: &mut Tx| s.close_account(&close, tx)));
    if x.purchases == 0 {
        let account = name.clone();
        more = more.child(words("delete-account", "Delete", t.over).on_press(move |s: &mut State| s.form = Some(Form::Sure { account: account.clone() })));
    }
    let edit = words("edit-account", "Edit", t.accent).on_press(move |s: &mut State| s.account_form(Some(&name)));
    page("account-page", edit, inside.child(more), f)
}

// ------------------------------------------------------------ Money in

fn money_in(a: &Accounts, f: Frame) -> El {
    let t = f.t;
    let m = &a.money_in;
    let Some(now) = m.months.first() else {
        return col().key("no-money").child(text("Money coming into checking and savings shows here after their next update.").font(BODY).color(t.muted).wrap());
    };
    let mut c = col().key("the-money").child(
        col()
            .w_full()
            .child(figure("income", dollars(now.income, false), HERO, t.ink, f))
            .child(text(format!("income in {}", month_title(&now.month, &a.today))).font(BODY).color(t.muted)),
    );
    let mut ask = col().key("to-review").w_full().gap(12.0);
    for x in m.items.iter().filter(|x| x.filing.is == Use::Review) {
        ask = ask.child(review(x, a, f));
    }
    if m.to_review > 0 {
        c = c.child(ask);
    }
    for month in &m.months {
        let all: Vec<&Money> = m.items.iter().filter(|x| x.month == month.month && x.filing.is != Use::Review).collect();
        if all.is_empty() {
            continue;
        }
        let mut list = col().key(format!("in-{}", month.month)).w_full().child(
            row()
                .w_full()
                .gap(12.0)
                .justify_between()
                .items_baseline()
                .child(heading(&month_title(&month.month, &a.today), f))
                // The newest month's is the big figure already.
                .children((month.month != now.month).then(|| figure(format!("in-total-{}", month.month), format!("{} income", dollars(month.income, false)), BODY, t.muted, f))),
        );
        for x in all {
            list = list.child(came(x, f));
        }
        c = c.child(list);
    }
    c
}

/// One nobody has said what it is: two answers are a tap, the third asks which Category.
fn review(x: &Money, a: &Accounts, f: Frame) -> El {
    let t = f.t;
    let answer = |key: &str, name: &'static str| {
        row()
            .key(format!("{key}-{}", x.id))
            .role("button")
            .label(name)
            .focusable(true)
            .h(TOUCH)
            .px(12.0)
            .center()
            .radius(22.0)
            .fill(t.accent_soft)
            .press_scale(0.96)
            .child(text(name).font(TILE).color(t.accent))
    };
    let file = |is: Use| {
        let id = x.id.clone();
        move |s: &mut State, tx: &mut Tx| s.file_money(&id, is, tx)
    };
    let id = x.id.clone();
    let from = a.accounts.iter().find(|y| y.name == x.account).map_or(x.account.as_str(), Account::shown);
    col()
        .key(format!("review-{}", x.id))
        .w_full()
        .px(16.0)
        .py(16.0)
        .gap(14.0)
        .radius(22.0)
        .fill(t.surface)
        .child(
            row()
                .w_full()
                .gap(12.0)
                .child(
                    col()
                        .w(0.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(text(x.store.clone()).font(BODY_BOLD).color(t.ink).wrap())
                        .child(text(format!("{} · {from}", day(&x.date))).font(SMALL).color(t.muted).truncate()),
                )
                .child(text(dollars(x.amount, true)).font(BODY_BOLD).color(t.accent)),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(answer("offset", "Pays us back").on_press(move |s: &mut State| s.money_form(&id, true)))
                .child(answer("income", "Income").on_press(file(Use::Income)))
                .child(answer("transfer", "Transfer").on_press(file(Use::Transfer))),
        )
}

fn came(x: &Money, f: Frame) -> El {
    let t = f.t;
    let what = match (&x.filing.is, &x.filing.category, x.filing.offset) {
        (Use::Offset, Some(c), Some(o)) if o < x.amount => format!("{} off {c}", dollars(o, true)),
        (Use::Offset, Some(c), _) => format!("Off {c}"),
        (Use::Transfer, ..) => "Transfer".into(),
        _ => "Income".into(),
    };
    let under = format!("{} · {what}{}", day(&x.date), x.filing.note.as_ref().map_or(String::new(), |n| format!(" · {n}")));
    let id = x.id.clone();
    let quiet = x.filing.is == Use::Transfer;
    row()
        .key(format!("money-{}", x.id))
        .role("button")
        .label(format!("{}, {}. {under}", x.store, dollars(x.amount, true)))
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
                .child(text(x.store.clone()).font(BODY_BOLD).color(t.ink).truncate())
                .child(text(under).font(SMALL).color(t.muted).truncate()),
        )
        .child(text(dollars(x.amount, true)).font(BODY).color(if quiet { t.muted } else { t.accent }))
        .on_press(move |s: &mut State| s.money_form(&id, false))
}
