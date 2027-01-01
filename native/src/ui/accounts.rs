//! Accounts: what each holds or owes and net worth over time; and Money in, where each one is said to be income, a
//! transfer, or paying back a Category.

use rune::{Color, El, Haptic, Tx, col, el, row, text};

use super::chart::line;
use super::parts::{above, act, choose, danger, fact, feed, now as here, page, part, rows, subtab, subtabs, thing, tool, total, words};
use super::theme::{motion, space, *};
use super::{Frame, TOUCH, figure, icons};
use crate::model::{Account, Accounts, Money, Use, day, day_named, dollars, month_title};
use crate::plan::Form;
use crate::live::Part;
use crate::looks::Only;
use crate::state::{Page, State};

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
    let Some(a) = &s.accounts else { return super::parts::on_its_way(s, Part::Accounts, "Accounts", f) };
    let (t, n) = (f.t, a.money_in.to_review);
    let tab = |key: &'static str, name: &'static str, money: bool| {
        subtab(key, name, s.on_money == money, if money { n } else { 0 }, f).on_press(move |s: &mut State, tx: &mut Tx| {
            if s.on_money != money {
                (s.on_money, s.held) = (money, None);
                tx.haptic(Haptic::Selection);
                tx.scroll_to_instant("accounts-scroll", 0.0, 0.0);
            }
        })
    };
    let new = (!s.on_money).then(|| {
        let new = tool("new-account", "New", None, f).label("New Account").on_press(|s: &mut State| s.account_form(None));
        let filter = (a.accounts.len() > 1).then(|| super::parts::round("only-filter", "Filter", &icons::FILTER, 20.0, t.accent).expanded(s.looks.choosing_only).on_press(|s: &mut State| s.looks.choosing_only = !s.looks.choosing_only));
        row().children(filter).child(new)
    });
    let head = subtabs(vec![tab("held", "Accounts", false), tab("money-in", "Money in", true)], new, f);
    let inside = if s.on_money {
        money_in(a, f)
    } else {
        let only = on_only(s, f);
        match (s.holding(), s.unseen().filter(|_| only.is_some())) {
            (Some(a), None) => held(a, only, s, f),
            (_, Some(code)) => col().key("held-accounts").children(only).child(super::explore::missed(code, f)),
            _ => col().key("held-accounts").children(only).child(text("Getting them…").role("status").font(BODY).color(t.muted)),
        }
    };
    let inside = col().gap(6.0).children(super::parts::older(s, Part::Accounts, f)).child(inside.w_full().gap(space::PARTS));
    let feed = feed("accounts-scroll", inside.w_full().px(space::EDGE).pt(8.0).pb(f.end()));
    col().key("accounts").w_full().h_full().child(head).child(feed).children(choosing(a, s, f))
}

/// Whose, and which kind: one of each at most.
fn choosing(a: &Accounts, s: &State, f: Frame) -> Vec<El> {
    if !s.looks.choosing_only || s.on_money {
        return vec![];
    }
    let now = &s.looks.only;
    type Press = Box<dyn Fn(&mut State, &mut Tx)>;
    let mut all: Vec<(String, bool, Press)> = vec![("All Accounts".into(), *now == Only::default(), Box::new(|s: &mut State, tx: &mut Tx| s.hold_only(|o| *o = Only::default(), tx)))];
    for who in a.owners.iter().filter(|o| a.accounts.iter().any(|x| x.is.owner == **o)) {
        let (who, on) = (who.clone(), now.person.as_ref() == Some(who));
        all.push((who.clone(), on, Box::new(move |s: &mut State, tx: &mut Tx| s.hold_only(|o| o.person = (!on).then(|| who.clone()), tx))));
    }
    for g in &a.groups {
        let (kind, on) = (g.title.clone(), now.kind.as_ref() == Some(&g.title));
        all.push((kind.clone(), on, Box::new(move |s: &mut State, tx: &mut Tx| s.hold_only(|o| o.kind = (!on).then(|| kind.clone()), tx))));
    }
    super::spending::menu("only", "Which Accounts", "only-filter", rune::Align::End, all, |s: &mut State| s.looks.choosing_only = false, f)
}

/// What the filter is on, each to take off.
fn on_only(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let now = &s.looks.only;
    let chip = |key: &'static str, name: &String| {
        row()
            .key(key)
            .role("button")
            .label(format!("Only {name}. Take it off"))
            .focusable(true)
            .h(TOUCH)
            .center_y()
            .child(row().h(34.0).pl(12.0).pr(8.0).gap(5.0).center_y().radius(17.0).fill(t.accent_soft).child(text(name.clone()).font(WORDS).color(t.accent)).child(rune::icon(&icons::CROSS, 14.0).color(t.accent)))
    };
    let whose = now.person.as_ref().map(|p| chip("only-who", p).on_press(|s: &mut State, tx: &mut Tx| s.hold_only(|o| o.person = None, tx)));
    let kind = now.kind.as_ref().map(|k| chip("only-kind", k).on_press(|s: &mut State, tx: &mut Tx| s.hold_only(|o| o.kind = None, tx)));
    (whose.is_some() || kind.is_some()).then(|| row().w_full().gap(8.0).flex_wrap().children(whose).children(kind))
}

// ------------------------------------------------------------ What's held

fn held(a: &Accounts, only: Option<El>, s: &State, f: Frame) -> El {
    let t = f.t;
    if a.accounts.is_empty() && only.is_some() {
        return col().key("held-accounts").children(only).child(text("No Accounts like that.").font(BODY).color(t.muted));
    }
    if a.accounts.is_empty() {
        return col()
            .key("no-accounts")
            .gap(8.0)
            .child(text("Add an Account and your net worth starts here.").font(BODY).color(t.muted).wrap())
            .children(connect(s, f));
    }
    let mut c = col().key("held-accounts").children(only.map(|o| o.mb(-16.0))).child(worth(a, s, f)).children(super::banks::note(s, f)).children(super::worth::twins_note(a, f));
    for g in &a.groups {
        let total = match g.equity {
            Some(x) => format!("{} yours", dollars(x, false)),
            None => dollars(g.total, false),
        };
        let end = (g.accounts.len() > 1).then(|| figure(format!("total-{}", g.title), total, BODY, t.muted, f));
        let list = g.accounts.iter().filter_map(|name| s.account(name)).map(|x| account(x, a, s, f));
        c = c.child(part(&g.title, end, list, f).key(format!("group-{}", g.title)));
    }
    let mut end = vec![];
    if !a.closed.is_empty() {
        let name = if s.all_held { "Hide the closed ones".to_string() } else { format!("{} closed", a.closed.len()) };
        end.push(here("closed", name, f).on_press(|s: &mut State| s.all_held = !s.all_held));
        if s.all_held {
            end.extend(a.closed.iter().filter_map(|name| s.account(name)).map(|x| account(x, a, s, f)));
        }
    }
    end.extend(super::updates::way_in(s, f));
    end.extend(connect(s, f));
    if end.is_empty() { c } else { c.child(above(rows(end, f), f)) }
}

/// The way to the bank connections, from a server that has them.
fn connect(s: &State, f: Frame) -> Option<El> {
    let b = s.banks.as_ref()?;
    let words = if b.connections.is_empty() { "Connect your banks" } else { "Banks" };
    Some(act("open-banks", words, f).on_press(|s: &mut State, tx: &mut Tx| s.open_banks(tx)))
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
        row().h(TOUCH).center_y().child(text(day(&a.time.dates[i], &a.today)).font(WORDS).color(t.muted))
    } else if let (Some(b), Some(first)) = (&a.baseline, line_of.first()) {
        let change = now - first;
        let word = if change < 0 { "Down" } else { "Up" };
        // More owed isn't good news.
        let good = (change >= 0) != (s.side == 2);
        let said = if change == 0 { "The same".to_string() } else { format!("{word} {}", dollars(change.abs(), false)) };
        words("worth-start", format!("{said} since {}", day(&b.date, &a.today)), None, Some(&icons::DOWN), if good || change == 0 { t.accent } else { t.over })
            .description("Changes the day it's counted from")
            .on_press(|s: &mut State| s.start_form())
    } else {
        el()
    };
    let mut c = col()
        .key("worth")
        .w_full()
        .gap(6.0)
        .child(row().w_full().gap(10.0).flex_wrap().items_baseline().child(total("worth-figure", dollars(shown, false), if shown < 0 { t.over } else { t.ink }, f)).child(under.my(-8.0)));
    if line_of.len() > 1 {
        c = c.child(line("worth-chart", "Since then, day by day".into(), line_of, ink, on, 92.0, f));
    }
    let sides = [(0, "Net worth", t.accent), (1, "Have", t.accent), (2, "Owe", t.over)];
    let sides = row().w(0.0).grow(1.0).min_w(0.0).child(choose("side", &sides, s.side, |s, x, _| (s.side, s.held) = (x, None), f));
    let made = (!a.time.groups.is_empty()).then(|| {
        super::parts::round("made-of-it", "What makes it up", &icons::CHARTS, 21.0, t.accent).mr(-10.0).on_press(|s: &mut State, tx: &mut Tx| {
            (s.held, s.kind) = (None, None);
            s.open_page(Page::Worth, "", tx)
        })
    });
    c.child(row().w_full().gap(6.0).center_y().justify_between().child(sides).children(made))
}

fn account(x: &Account, a: &Accounts, s: &State, f: Frame) -> El {
    let t = f.t;
    let name = x.name.clone();
    let money = x.balance.map_or("Add its balance".into(), |b| dollars(b, false));
    let (under, ink) = if x.stale {
        (x.as_of.as_ref().map(|d| format!("Last known {}", day(d, &a.today))), t.nice)
    } else if let Some(e) = &x.equity {
        (Some(format!("{} owed, {} yours", dollars(e.owed, false), dollars(e.left, false))), t.muted)
    } else {
        let used = x.last_purchase.as_ref().map(|d| format!("used {}", crate::model::away(d, &a.today)));
        (Some([x.is.institution.clone(), used].into_iter().flatten().collect::<Vec<_>>().join(" · ")).filter(|u| !u.is_empty()), t.muted)
    };
    let said = format!("{}, {money}{}", x.name, under.as_ref().map_or(String::new(), |u| format!(". {u}")));
    let mut r = thing(Thing::Account, x.shown()).chip(x.is.label.as_ref().map(|l| (chip(s, l, f), l.chars().count()))).quiet(x.is.closed);
    if let Some(u) = under {
        r = r.under(u, ink);
    }
    r.end(match x.balance {
        Some(_) => figure(format!("balance-{}", x.name), money.clone(), t.look(Thing::Account).end, if x.is.closed { t.muted } else { t.ink }, f),
        None => text(money.clone()).font(WORDS).color(t.accent),
    }, &money, f)
    .build(Some(format!("account-{}", x.name)), said, f)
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
    let (Some(a), Some(x)) = (&s.accounts, s.account(&s.looking)) else { return page("account-page", String::new(), None, el(), col(), f) };
    let name = x.name.clone();
    let on = s.held.filter(|i| *i < x.months.len());
    let name_it = x.shown().to_string();
    let label = x.is.label.as_ref().map(|l| chip(s, l, f));
    let set = (!x.is.closed).then(|| {
        let name = name.clone();
        tool("set-balance", if x.balance.is_some() { "Update" } else { "Add its balance" }, None, f).label(if x.balance.is_some() { "Update its balance" } else { "Add its balance" }).on_press(move |s: &mut State| s.balance_form(&name, None))
    });
    let top = match x.balance {
        Some(b) => {
            let shown = on.map_or(b, |i| x.months[i].value);
            let under = match on {
                Some(i) => month_title(&x.months[i].month, &a.today),
                None => format!("{}{}", if x.is.kind.debt() { "owed on " } else { "on " }, x.as_of.as_ref().map_or(String::new(), |d| day(d, &a.today))),
            };
            super::plan::headed("account-balance", dollars(shown, shown % 100 != 0), &under, t.ink, set, f)
        }
        None => row().w_full().children(set),
    };
    let mut inside = col().gap(space::PAGE_PARTS).child(top);
    if x.months.len() > 1 {
        let values: Vec<i64> = x.months.iter().map(|m| m.value).collect();
        inside = inside.child(line("account-chart", format!("{} by month", x.name), &values, if x.is.kind.debt() { t.over } else { t.accent }, on, 92.0, f));
    }
    let mut facts = vec![];
    if x.shown() != x.name {
        facts.push(fact("Name", x.name.clone(), f));
    }
    facts.extend([fact("Kind", x.is.kind.words().into(), f), fact("Whose", x.is.owner.clone(), f)]);
    if let Some(i) = &x.is.institution {
        facts.push(fact("Bank", i.clone(), f));
    }
    if let Some(h) = &x.is.secured_by {
        facts.push(fact("Against", h.clone(), f));
    }
    if let Some(e) = &x.equity {
        facts.extend([fact("Owed on it", dollars(e.owed, false), f), fact("Yours", dollars(e.left, false), f)]);
    }
    // With the other ways to update it, where there are any.
    if x.is.closed || s.update(&name).is_none() {
        facts.extend(super::banks::of_account(s, &name, x.is.closed, f));
    }
    inside = inside.child(above(rows(facts, f), f));
    if !x.is.closed {
        inside = inside.children(super::updates::of_account(s, &name, f));
    }
    if !x.balances.is_empty() {
        let mut list = vec![];
        for b in x.balances.iter().take(if s.all_held { usize::MAX } else { FEW }) {
            let (name, old) = (name.clone(), b.clone());
            list.push(
                row()
                    .key(format!("on-{}", b.date))
                    .role("button")
                    .label(format!("{}, {}", day(&b.date, &a.today), dollars(b.amount, true)))
                    .focusable(true)
                    .w_full()
                    .min_h(TOUCH)
                    .gap(12.0)
                    .center_y()
                    .justify_between()
                    .press_scale(motion::PRESS_ROW)
                    .child(text(day(&b.date, &a.today)).font(BODY).color(t.muted).w(0.0).grow(1.0))
                    .child(text(dollars(b.amount, true)).font(BODY).color(t.ink))
                    .on_press(move |s: &mut State| s.balance_form(&name, Some(old.clone()))),
            );
        }
        if x.balances.len() > FEW {
            list.push(super::tiles::more("all-balances", s.all_held, f).on_press(|s: &mut State| s.all_held = !s.all_held));
        }
        inside = inside.child(part("Balances", None, list, f));
    }
    let mut more = vec![];
    if x.purchases > 0 {
        let name = name.clone();
        let n = x.purchases;
        more.push(act("see-purchases", format!("See its {n} purchase{}", if n == 1 { "" } else { "s" }), f).on_press(move |s: &mut State, tx: &mut Tx| s.show_account(&name, tx)));
    }
    if x.starting > 0 {
        let (account, n) = (name.clone(), x.starting);
        more.push(danger("remove-starting", format!("Remove {n} from the first import"), f).on_press(move |s: &mut State| s.form = Some(Form::Starting { account: account.clone(), n })));
    }
    let close = name.clone();
    more.push(here("close-account", if x.is.closed { "Reopen" } else { "Close" }, f).on_press(move |s: &mut State, tx: &mut Tx| s.close_account(&close, tx)));
    if x.purchases == 0 {
        let account = name.clone();
        more.push(danger("delete-account", "Delete", f).on_press(move |s: &mut State| s.form = Some(Form::Sure { account: account.clone() })));
    }
    let edit = tool("edit-account", "Edit", None, f).on_press(move |s: &mut State| s.account_form(Some(&name)));
    page("account-page", name_it, label, edit, inside.child(above(rows(more, f), f)), f)
}

// ------------------------------------------------------------ Money in

fn money_in(a: &Accounts, f: Frame) -> El {
    let t = f.t;
    let m = &a.money_in;
    let Some(now) = m.months.first() else {
        return col().key("no-money").child(text("Money coming into checking and savings shows here after their next update.").font(BODY).color(t.muted).wrap());
    };
    let mut c = col().key("the-money").child(
        super::plan::headed("income", dollars(now.income, false), &format!("income in {}", month_title(&now.month, &a.today)), t.ink, None, f),
    );
    if m.to_review > 0 {
        let asks = m.items.iter().filter(|x| x.filing.is == Use::Review).map(|x| review(x, a, f));
        c = c.child(part("To review", None, asks, f).key("to-review"));
    }
    for month in &m.months {
        let all: Vec<&Money> = m.items.iter().filter(|x| x.month == month.month && x.filing.is != Use::Review).collect();
        if all.is_empty() {
            continue;
        }
        // The newest month's is the big figure already.
        let end = (month.month != now.month).then(|| figure(format!("in-total-{}", month.month), format!("{} income", dollars(month.income, false)), BODY, t.muted, f));
        c = c.child(part(&month_title(&month.month, &a.today), end, all.into_iter().map(|x| came(x, f)), f).key(format!("in-{}", month.month)));
    }
    c
}

/// One nobody has said what it is: two answers are a tap, the third asks which Category.
fn review(x: &Money, a: &Accounts, f: Frame) -> El {
    let t = f.t;
    let answer = |key: &str, name: &'static str| tool(format!("{key}-{}", x.id), name, None, f);
    let file = |is: Use| {
        let id = x.id.clone();
        move |s: &mut State, tx: &mut Tx| s.file_money(&id, is, tx)
    };
    let id = x.id.clone();
    let from = a.accounts.iter().find(|y| y.name == x.account).map_or(x.account.as_str(), Account::shown);
    col()
        .key(format!("review-{}", x.id))
        .w_full()
        .pt(8.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_baseline()
                .child(text(x.store.clone()).font(BODY_BOLD).color(t.ink).truncate().shrink().min_w(0.0))
                .child(text(format!("{} · {from}", day(&x.date, &a.today))).font(SMALL).color(t.muted).truncate().w(0.0).grow(1.0).min_w(0.0))
                .child(text(dollars(x.amount, true)).font(BODY_BOLD).color(t.accent)),
        )
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(answer("offset", "Pays us back").label(format!("{} pays us back", x.store)).on_press(move |s: &mut State| s.money_form(&id, true)))
                .child(answer("income", "Income").label(format!("{} is income", x.store)).on_press(file(Use::Income)))
                .child(answer("transfer", "Transfer").label(format!("{} is a transfer", x.store)).on_press(file(Use::Transfer))),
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
    let under = format!("{what}{}", x.filing.note.as_ref().map_or(String::new(), |n| format!(" · {n}")));
    let id = x.id.clone();
    let quiet = x.filing.is == Use::Transfer;
    let said = format!("{}, {}, {}. {under}", x.store, day_named(&x.date), dollars(x.amount, true));
    thing(Thing::MoneyIn, x.store.clone())
        .due(&day_named(&x.date), t.muted)
        .under(under, t.muted)
        .amount(dollars(x.amount, true), if quiet { t.muted } else { t.accent }, f)
        .build(Some(format!("money-{}", x.id)), said, f)
        .on_press(move |s: &mut State| s.money_form(&id, false))
}
