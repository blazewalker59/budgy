//! What net worth is made of: how each kind of Account moved, what it comes to now, and one kind's Accounts. And one
//! purchase that came twice, and what the bank's own Categories mean.

use rune::{Color, El, Tx, col, el, icon, row, text};

use super::chart::lines;
use super::parts::{above, act, choose, danger, page, part, rows, thing, tool, total, words};
use super::theme::{motion, space, *};
use super::{Frame, TOUCH, icons, tiles};
use crate::looks::BankName;
use crate::model::{Accounts, Copy, Group, Twin, day, dollars};
use crate::state::{Page, State};

/// The web's own colour for each kind (src/lib/format.ts).
fn ink_of(title: &str) -> Color {
    Color::srgb(match title {
        "Cash" => 0x1f9a78,
        "Credit cards" => 0xe0663f,
        "Investments" => 0x2f7fc1,
        "Retirement" => 0x7d5cf0,
        "Education" => 0xd39a2a,
        "Home & property" => 0x3db3c9,
        "Loans" => 0xd1497f,
        _ => 0x8a8f98,
    })
}

/// One kind's Accounts, told apart.
const MIX: [u32; 8] = [0x1f9a78, 0x7d5cf0, 0xe0663f, 0x2f7fc1, 0xd39a2a, 0xd1497f, 0x3db3c9, 0x8a8f98];

fn percent(part: i64, all: i64) -> Option<String> {
    (all > 0 && part >= 0).then(|| match part as f64 / all as f64 * 100.0 {
        x if x > 0.0 && x < 1.0 => "under 1%".into(),
        x => format!("{x:.0}%"),
    })
}

/// A line of the chart, and the row that names it.
struct Strand {
    key: String,
    name: String,
    ink: Color,
    /// Now; what's owed is above zero too.
    now: i64,
    debt: bool,
    /// Toward net worth, day by day: what's owed is below zero.
    values: Vec<i64>,
    opens: bool,
}

/// What's on screen: every kind on this side, or one kind's Accounts.
fn strands(a: &Accounts, s: &State) -> Vec<Strand> {
    let line = |title: &str| a.time.groups.iter().find(|g| g.title == title);
    let side = |g: &&Group| s.side == 0 || g.debt == (s.side == 2);
    if let Some(g) = s.kind.as_ref().and_then(|k| a.groups.iter().find(|g| g.title == *k)) {
        let own = line(&g.title);
        return g
            .accounts
            .iter()
            .filter_map(|n| s.account(n))
            .enumerate()
            .filter_map(|(i, x)| {
                let values = own.and_then(|l| l.accounts.iter().find(|v| v.name == x.name)).map_or(vec![], |v| v.values.clone());
                Some(Strand { key: x.name.clone(), name: x.shown().into(), ink: Color::srgb(MIX[i % MIX.len()]), now: x.balance?, debt: g.debt, values, opens: true })
            })
            .collect();
    }
    let mut all: Vec<Strand> = a
        .groups
        .iter()
        .filter(side)
        .map(|g| Strand { key: g.title.clone(), name: g.title.clone(), ink: ink_of(&g.title), now: g.total, debt: g.debt, values: line(&g.title).map_or(vec![], |l| l.values.clone()), opens: false })
        .collect();
    all.sort_by_key(|x| -x.now);
    all
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(a) = s.holding().or(s.accounts.as_ref()) else { return page("worth-page", "Net worth".into(), None, row(), col(), f) };
    let all = strands(a, s);
    let kind = s.kind.as_ref().and_then(|k| a.groups.iter().find(|g| g.title == *k));
    let whole = all.iter().map(|x| x.now).sum::<i64>();
    let n = a.time.dates.len();
    let on = s.held.filter(|i| *i < n);
    // The bold line: all of what's here, as it counts toward net worth.
    let sum: Vec<i64> = match kind {
        Some(g) => a.time.groups.iter().find(|l| l.title == g.title).map_or(vec![], |l| l.values.clone()),
        None if s.side == 0 => a.time.net.clone(),
        None => (0..n).map(|i| a.time.groups.iter().filter(|g| g.debt == (s.side == 2)).map(|g| g.values[i]).sum()).collect(),
    };
    let owed = kind.map_or(s.side == 2, |g| g.debt);
    let now = match (kind, s.side) {
        (None, 0) => a.worth.net,
        _ => whole,
    };
    let shown = on.and_then(|i| sum.get(i)).map_or(now, |v| if owed { -v } else { *v });
    let since = a.time.dates.first().filter(|_| n > 1).map(|d| day(d, &a.today));
    let mut head = col().w_full().gap(4.0).child(
        row()
            .w_full()
            .gap(8.0)
            .flex_wrap()
            .items_baseline()
            .child(total("made-of", dollars(shown, false), if shown < 0 { t.over } else { t.ink }, f))
            .children(since.as_ref().map(|d| text(match on { Some(i) => day(&a.time.dates[i], &a.today), None => format!("and how it moved since {d}") }).font(SMALL).color(t.muted).wrap())),
    );
    let strand: Vec<(&[i64], Color)> = all.iter().filter(|x| x.values.len() == n && n > 1).map(|x| (x.values.as_slice(), x.ink)).collect();
    if !strand.is_empty() && sum.len() == n {
        let said = all.iter().filter_map(|x| Some(format!("{} {}", x.name, moved(*x.values.last()? - *x.values.first()?)))).collect::<Vec<_>>().join(", ");
        head = head.child(lines("worth-lines", said, &strand, &sum, on, 150.0, f));
    }
    let list = all.iter().map(|x| strand_row(x, if s.side == 0 && kind.is_none() { None } else { Some(whole) }, on, f));
    let name = kind.map_or("Net worth".to_string(), |g| g.title.clone());
    let mut c = col().gap(space::PAGE_PARTS).child(head);
    if kind.is_none() {
        let sides = [(0, "Net worth", t.accent), (1, "Have", t.accent), (2, "Owe", t.over)];
        c = c.child(choose("made-side", &sides, s.side, |s, x, _| (s.side, s.held) = (x, None), f).my(-8.0));
    }
    c = c.child(above(rows(list, f), f));
    page("worth-page", name, None, row(), c, f)
}

/// Up or down, by the dollars shown.
fn moved(by: i64) -> String {
    if (by as f64 / 100.0).round() == 0.0 {
        return "no change".into();
    }
    format!("{}{}", if by > 0 { "+" } else { "" }, dollars(by, false))
}

fn strand_row(x: &Strand, whole: Option<i64>, on: Option<usize>, f: Frame) -> El {
    let t = f.t;
    let at = on.and_then(|i| x.values.get(i).copied());
    // What's owed counts against: it shows below zero, as it does in the sum.
    let figure = at.unwrap_or(if x.debt { -x.now } else { x.now });
    let change = x.values.first().zip(at.or(x.values.last().copied())).filter(|_| x.values.len() > 1).map(|(a, b)| b - a);
    let share = whole.and_then(|w| percent(x.now, w)).filter(|_| on.is_none());
    let said = format!("{}, {}{}{}", x.name, dollars(figure, false), share.as_ref().map_or(String::new(), |p| format!(", {p}")), change.map_or(String::new(), |c| format!(", {}", moved(c))));
    let (key, opens) = (x.key.clone(), x.opens);
    let ink = change.map_or(t.muted, |c| match (c as f64 / 100.0).round() {
        x if x > 0.0 => t.accent,
        x if x < 0.0 => t.over,
        _ => t.muted,
    });
    let name = row()
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .gap(8.0)
        .center_y()
        .child(el().size(12.0, 4.0).radius(2.0).fill(x.ink))
        .child(text(x.name.clone()).font(BODY_BOLD).color(t.ink).truncate().shrink().min_w(0.0))
        .children(share.map(|p| text(p).font(SMALL).color(t.muted)));
    let change = change.map(|c| text(moved(c)).font(SMALL_BOLD).color(ink));
    let end = if f.tight() {
        col().items_end().child(text(dollars(figure, false)).font(BODY).color(t.ink)).children(change)
    } else {
        row().gap(10.0).items_baseline().child(text(dollars(figure, false)).font(BODY).color(t.ink)).child(row().w(82.0).justify_end().children(change))
    };
    row()
        .key(format!("strand-{}", x.key))
        .role("button")
        .label(said)
        .focusable(true)
        .w_full()
        .min_h(TOUCH)
        .gap(10.0)
        .center_y()
        .press_scale(motion::PRESS_ROW)
        .child(name)
        .child(end)
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.held = None;
            if opens { s.open_page(Page::Account, &key, tx) } else { s.open_kind(&key, tx) }
        })
}

// ------------------------------------------------------------ Here twice

/// On Accounts, when there's something to settle.
pub fn twins_note(a: &Accounts, f: Frame) -> Option<El> {
    let n = a.duplicates.as_ref().map_or(0, Vec::len);
    let said = if n == 1 { "1 purchase may be here twice".to_string() } else { format!("{n} purchases may be here twice") };
    (n > 0).then(|| words("twins", said, None, Some(&icons::RIGHT), f.t.nice).my(-12.0).on_press(|s: &mut State, tx: &mut Tx| s.open_page(Page::Twins, "", tx)))
}

pub fn twins(s: &State, f: Frame) -> El {
    let t = f.t;
    let all = s.accounts.iter().flat_map(|a| a.duplicates.iter().flatten());
    let list: Vec<El> = all.map(|x| twin(x, s, f)).collect();
    let c = if list.is_empty() { col().child(text("Nothing is here twice.").font(BODY).color(t.muted)) } else { col().child(rows(list, f)) };
    page("twins-page", "Here twice?".into(), None, row(), c, f)
}

fn twin(x: &Twin, s: &State, f: Frame) -> El {
    let t = f.t;
    let account = s.account(&x.account).map_or(x.account.as_str(), |a| a.shown()).to_string();
    let from = |c: &Copy| match c.from.as_str() {
        "bank" => "your bank",
        "starting" => "the first import",
        _ => "an upload",
    };
    let other = if x.goes.store.eq_ignore_ascii_case(&x.stays.store) && x.goes.date == x.stays.date {
        format!("Both from {}", from(&x.goes))
    } else if x.goes.date == x.stays.date {
        format!("Also as {}, from {}", x.goes.store, from(&x.goes))
    } else {
        format!("Also as {} on {}, from {}", x.goes.store, day(&x.goes.date, &s.today), from(&x.goes))
    };
    let (one, both) = (x.clone(), x.clone());
    let what = col()
        .w_full()
        .gap(1.0)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_baseline()
                .child(text(x.stays.store.clone()).font(BODY_BOLD).color(t.ink).truncate().shrink().min_w(0.0))
                .child(text(format!("{} · {account}", day(&x.stays.date, &s.today))).font(SMALL).color(t.muted).truncate().w(0.0).grow(1.0).min_w(0.0))
                .child(text(dollars(x.amount, true)).font(BODY_BOLD).color(t.ink)),
        )
        .child(text(other).font(SMALL).color(t.muted).wrap());
    col()
        .key(format!("twin-{}", x.key))
        .w_full()
        .pt(8.0)
        .pb(2.0)
        .child(what)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .flex_wrap()
                .child(tool(format!("merge-{}", x.key), "Keep one", None, f).label(format!("Keep one {}", x.stays.store)).on_press(move |s: &mut State, tx: &mut Tx| s.settle_twin(&one, true, tx)))
                .child(tool(format!("both-{}", x.key), "Keep both", None, f).label(format!("Keep both {}", x.stays.store)).on_press(move |s: &mut State, tx: &mut Tx| s.settle_twin(&both, false, tx))),
        )
}

// ------------------------------------------------------------ What the bank calls them

pub fn names(s: &State, f: Frame) -> El {
    let t = f.t;
    let title = "Your bank's Categories".to_string();
    let Some(all) = s.bank_names() else {
        let c = match s.unseen() {
            Some(code) => super::explore::missed(code, f),
            None => text("Getting them…").role("status").font(BODY).color(t.muted),
        };
        return page("names-page", title, None, row(), col().child(c), f);
    };
    let c = if all.is_empty() {
        col().child(text("When your bank names a Category you don't have, you say here where it goes.").font(BODY).color(t.muted).wrap())
    } else {
        col().child(rows(all.iter().map(|x| name_row(x, f)), f))
    };
    page("names-page", title, None, row(), c, f)
}

fn name_row(x: &BankName, f: Frame) -> El {
    let t = f.t;
    let n = x.purchases;
    let (under, ink) = if x.unsorted > 0 { (format!("{} to categorize", x.unsorted), t.nice) } else { (format!("{n} purchase{}", if n == 1 { "" } else { "s" }), t.muted) };
    let place = x.means.clone().unwrap_or_else(|| "Choose".into());
    let said = format!("{}, {under}. {}", x.name, x.means.as_ref().map_or("Goes nowhere yet".into(), |m| format!("Goes in {m}")));
    let it = x.clone();
    thing(Thing::Rule, x.name.clone())
        .under(under, ink)
        .end(row().gap(6.0).center_y().shrink().min_w(0.0).child(icon(&icons::ARROW, 15.0).color(t.muted)).child(text(place.clone()).font(WORDS).color(t.accent).wrap().shrink().min_w(0.0)), &format!("{place}   "), f)
        .build(Some(format!("bank-name-{}", x.name)), said, f)
        .on_press(move |s: &mut State| s.name_form(&it))
}

/// The sheet that says where one goes.
pub fn name_sheet(s: &State, x: &BankName, every: bool, f: Frame) -> El {
    let t = f.t;
    let all = tiles::all(s, &[]);
    let few = all.len() > 9 && !every;
    let mut names = if few { all[..8].to_vec() } else { all };
    if let Some(m) = x.means.as_ref().filter(|m| !names.contains(m)) {
        names.insert(0, m.clone());
    }
    let grid = tiles::grid(s, &names, x.means.as_deref(), None, f, |name| move |s: &mut State, tx: &mut Tx| s.name_goes(Some(name.clone()), tx));
    let mut c = col()
        .key("bank-name")
        .w_full()
        .gap(14.0)
        .child(
            col()
                .gap(3.0)
                .child(super::forms::head(format!("Put {} in", x.name), f))
                .child(text("What's in no Category yet goes there, and so does what comes next").font(SMALL).color(t.muted).wrap()),
        )
        .child(grid)
        .child(row().w_full().my(-8.0).child(tiles::more("name-more", every, f).on_press(|s: &mut State| {
            if let Some(crate::plan::Form::Name { every, .. }) = &mut s.form {
                *every = !*every;
            }
        })));
    if x.means.is_some() {
        c = c.child(danger("name-none", "Let it go nowhere", f).on_press(|s: &mut State, tx: &mut Tx| s.name_goes(None, tx)));
    }
    c
}

/// On Rules, from a server that has them.
pub fn names_way(s: &State, f: Frame) -> Option<El> {
    s.accounts.as_ref()?.duplicates.as_ref()?;
    Some(part("From your bank", None, [act("bank-names", "Where your bank's Categories go", f).on_press(|s: &mut State, tx: &mut Tx| s.open_names(tx))], f))
}
