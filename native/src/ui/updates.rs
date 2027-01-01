//! How each Account updates: all of them, one of them on its own page, a file added by hand, and the iPhone Shortcut.

use rune::{El, Tx, col, el, row, text};

use super::forms::{calendar, fact as opens, head, money};
use super::house::{sure, why};
use super::parts::{act, action, choice, heading, main_action, page, rows, thing, tick, words};
use super::theme::{shape, *};
use super::{Frame, figure, icons};
use crate::banks::{BRIDGE, ago};
use crate::house::Ask;
use crate::live::unix_now;
use crate::model::{day, dollars, is_balance};
use crate::plan::Form;
use crate::state::{Page, State};
use crate::updates::{Balances, Buys, FORMATS, FileForm, FilePick, ShortcutForm, Tone, Update, UpdateAsk, format_words};
use crate::wallet::Wallet;

fn ink(tone: Tone, t: &Theme) -> rune::Color {
    match tone {
        Tone::Over => t.over,
        Tone::Nice => t.nice,
        Tone::Muted => t.muted,
    }
}

fn many(n: u32, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// On Accounts: the way in, and how many need someone.
pub fn way_in(s: &State, f: Frame) -> Option<El> {
    let all = &s.updates.as_ref()?.accounts;
    let n = all.iter().filter(|u| u.needs).count();
    let end = (n > 0).then(|| text(format!("{n} to look at")).font(SMALL).color(f.t.nice));
    let name = if n > 0 { format!("Updates, {n} to look at") } else { "Updates".into() };
    Some(act("open-updates", "Updates", f).label(name).children(end).on_press(|s: &mut State, tx: &mut Tx| s.open_updates(tx)))
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("updates").w_full().gap(space::PAGE_PARTS);
    let Some(u) = &s.updates else {
        return page("updates-page", "Updates".into(), None, el(), c.child(text("Getting them…").role("status").font(BODY).color(t.muted)), f);
    };
    let (needs, fine): (Vec<&Update>, Vec<&Update>) = u.accounts.iter().partition(|u| u.needs);
    let line = |u: &&Update| {
        let name = u.name.clone();
        let shown = s.account(&name).map_or(name.clone(), |a| a.shown().to_string());
        thing(Thing::Account, shown.clone()).chip(s.account(&name).and_then(|a| a.is.label.as_ref()).map(|l| (super::accounts::chip(s, l, f), l.chars().count()))).under(u.line.clone(), ink(u.tone, &t)).build(Some(format!("update-{name}")), format!("{shown}. {}", u.line), f).on_press(move |s: &mut State, tx: &mut Tx| s.open_page(Page::Account, &name, tx))
    };
    if !needs.is_empty() {
        c = c.child(super::parts::part("To look at", None, needs.iter().map(line), f));
    }
    if !fine.is_empty() {
        c = c.child(super::parts::part(if needs.is_empty() { "All up to date" } else { "Up to date" }, None, fine.iter().map(line), f));
    }
    if u.accounts.is_empty() {
        c = c.child(text("Add an Account first.").font(BODY).color(t.muted));
    }
    if crate::wallet::offered() {
        c = c.child(wallet(s, f));
    }
    page("updates-page", "Updates".into(), None, el(), c, f)
}

/// Apple Wallet's own list. A test for now, and says so.
fn wallet(s: &State, f: Frame) -> El {
    let t = f.t;
    let said = s.wallet.as_ref().and_then(|w| Some((w.says(&s.today)?, matches!(w, Wallet::Failed { .. }))));
    let (line, ink) = said.map_or(("A test: it counts what you pick and adds nothing.".into(), t.muted), |(l, bad)| (l, if bad { t.over } else { t.ink }));
    super::parts::part("Apple Wallet", None, [act("from-wallet", "Add from Apple Wallet", f).on_press(|s: &mut State, tx: &mut Tx| s.pick_from_wallet(tx))], f)
        .child(text(line).key("wallet-said").role("status").font(SMALL).color(ink).wrap())
}

/// On an Account's own page: how it updates, and every way to.
pub fn of_account(s: &State, name: &str, f: Frame) -> Option<El> {
    let t = f.t;
    let u = s.update(name)?;
    let bank = super::banks::of_account(s, name, false, f);
    // The bank's own trouble is said where the bank is.
    let told = matches!(u.ask.as_deref(), Some("bridge" | "retry")) && bank.is_some();
    let mut c = col().key("its-updates").w_full().child(heading("Updates", None, f));
    let mut said = col().w_full().pt(8.0).gap(3.0);
    // A balance by itself is at the top of the page already.
    if !told && (u.spending || u.way != "hand" || u.needs) {
        said = said.child(text(u.line.clone()).font(BODY_BOLD).color(if u.tone == Tone::Muted { t.ink } else { ink(u.tone, &t) }).wrap());
    }
    if let Some(why) = u.says.as_ref().filter(|_| !told) {
        said = said.child(text(why.clone()).font(BODY).color(t.ink).wrap());
    }
    if let Some(l) = &u.last {
        let covers = match (&l.from, &l.to) {
            (Some(a), Some(b)) => format!(", {} to {}", day(a, &s.today), day(b, &s.today)),
            _ => String::new(),
        };
        said = said.child(text(format!("Last time: {} new{covers}", l.added)).font(SMALL).color(t.muted).wrap());
    }
    for i in &u.issues {
        said = said.child(text(format!("{} {} {}: {}", day(&i.date, &s.today), i.what, dollars(i.amount, true), i.why)).font(SMALL).color(t.muted).wrap());
    }
    c = c.child(said);
    let mut list: Vec<El> = bank.into_iter().collect();
    if u.ask.as_deref() == Some("bridge") {
        list.push(act("update-bridge", "Open SimpleFIN Bridge", f).role("link").on_press(|_: &mut State, tx: &mut Tx| {
            let _ = tx.open_url(BRIDGE);
        }));
    }
    let account = name.to_string();
    list.push(act("add-file", "Add from a file", f).on_press(move |s: &mut State, tx: &mut Tx| s.choose_file(&account, tx)));
    if u.spending {
        for x in &u.shortcuts {
            let used = x.used.map_or("not used yet".into(), |at| format!("used {}", ago(at, unix_now())));
            let id = x.id.clone();
            let who = format!("{used} · {}", x.by);
            list.push(thing(Thing::Phone, "Shortcut").under(who.clone(), t.muted).build(Some(format!("shortcut-{}", x.id)), format!("Shortcut, {who}"), f).on_press(move |s: &mut State| {
                s.asking.why = None;
                s.form = Some(Form::Unshortcut { id: id.clone() });
            }));
        }
        let account = name.to_string();
        list.push(act("set-up-shortcut", if u.shortcuts.is_empty() { "Set up a Shortcut" } else { "Set up another Shortcut" }, f).on_press(move |s: &mut State| s.shortcut_form(&account)));
    }
    Some(c.child(rows(list, f)))
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    Some(match form {
        Form::File(x) => ("Add a file", file(s, x, f)),
        Form::Shortcut(x) => ("Shortcut", shortcut(s, x, f)),
        Form::Unshortcut { id } => ("Shortcut", sure(s, "Stop this Shortcut?".into(), "It can't send Budgy anything more. What it sent stays.", "Stop it", true, Ask::Updates(UpdateAsk::Revoke { id: id.clone() }), f)),
        _ => return None,
    })
}

// ------------------------------------------------------------ A file

fn pick(to: FilePick) -> impl Fn(&mut State, &mut Tx) + 'static {
    move |s: &mut State, tx: &mut Tx| {
        tx.blur();
        if let Some(x) = s.upload() {
            x.pick = to;
        }
    }
}

fn flip(key: &'static str, name: &str, on: bool, set: fn(&mut FileForm), f: Frame) -> El {
    row().w_full().child(tick(key.into(), name, on, f).on_press(move |s: &mut State, tx: &mut Tx| {
        tx.haptic(rune::Haptic::Selection);
        if let Some(x) = s.upload() {
            set(x);
        }
    }))
}

fn file(s: &State, x: &FileForm, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    let shown = s.account(&x.sent.account).map_or(x.sent.account.clone(), |a| a.shown().to_string());
    match x.pick {
        FilePick::Format => {
            let all = x.seen.as_ref().map_or(FORMATS.map(String::from).to_vec(), |v| v.formats.clone());
            let now = x.seen.as_ref().and_then(|v| v.format.clone()).or_else(|| x.sent.format.clone());
            let list = all.into_iter().map(|id| {
                let (name, under) = format_words(&id);
                choice(format!("format-{id}"), name.into(), Some(under.into()), now.as_ref() == Some(&id), f).on_press(move |s: &mut State, tx: &mut Tx| {
                    if let Some(x) = s.upload() {
                        x.sent.format = Some(id.clone());
                    }
                    s.read_file(tx);
                })
            });
            return col().key("file-format").role("radiogroup").w_full().child(head("How its amounts read".into(), f)).child(rows(list, f)).child(action("file-back", "Back", f).on_press(pick(FilePick::None)));
        }
        FilePick::Day => return col().key("file-day").w_full().gap(10.0).child(head("Balance as of".into(), f)).child(calendar(&x.month, &x.date, &s.today, true, f)).child(action("file-back", "Back", f).on_press(pick(FilePick::Known))),
        FilePick::Known => {
            let on = !busy && is_balance(&x.known.text);
            return col()
                .key("file-known")
                .w_full()
                .gap(14.0)
                .child(head("A balance you know".into(), f))
                .child(text("Budgy works out the older ones from it and the file.").font(BODY).color(t.muted).wrap())
                .child(money(&x.known, "Balance", |form| if let Form::File(x) = form { Some(&mut x.known) } else { None }, f).key("known-money"))
                .child(opens("known-on", "As of", if x.date == s.today { "Today".into() } else { day(&x.date, &s.today) }, f).on_press(pick(FilePick::Day)))
                .child(main_action("know-it", "Work them out", on, false, f).on_press(|s: &mut State, tx: &mut Tx| s.know_balance(tx)))
                .child(action("file-back", "Back", f).on_press(pick(FilePick::None)));
        }
        FilePick::None => {}
    }
    let c = col().key("file-form").w_full().gap(14.0).child(col().w_full().gap(2.0).child(head(shown, f)).child(text(x.file.clone()).font(SMALL).color(t.muted).wrap()));
    let Some(v) = &x.seen else {
        let c = c.children(why(s, f));
        return if busy {
            c.child(text("Reading it…").role("status").font(BODY).color(t.muted))
        } else {
            let account = x.sent.account.clone();
            c.child(opens("file-reads", "Amounts", x.sent.format.as_ref().map_or("Choose", |id| format_words(id).0).into(), f).on_press(pick(FilePick::Format)))
                .child(main_action("file-other", "Choose another file", true, false, f).on_press(move |s: &mut State, tx: &mut Tx| s.choose_file(&account, tx)))
        };
    };
    if x.done {
        return c.child(finished(x, f));
    }
    let both = v.purchases.is_some() && v.balances.is_some();
    let mut c = c;
    if let Some(b) = &v.purchases {
        c = c.child(buys(s, x, b, both, f));
    }
    if let Some(b) = &v.balances {
        c = c.child(holds(s, x, b, both, f));
    }
    let mut more = vec![];
    if let Some(id) = v.format.as_ref().filter(|_| v.purchases.is_some()) {
        more.push(opens("file-reads", "Amounts", format_words(id).0.into(), f).disabled(busy).on_press(pick(FilePick::Format)));
    }
    if v.asks_balance && v.balances.is_none() {
        more.push(act("file-known", "Work out balances too", f).disabled(busy).on_press(pick(FilePick::Known)));
    }
    let saves = x.saves();
    let words = match (saves, &v.purchases, &v.balances) {
        _ if busy => "One moment…".into(),
        (Some((true, holds)), Some(b), _) if b.added > 0 => format!("Add {}{}", many(b.added, "purchase", "purchases"), if holds { " and the balances" } else { "" }),
        (Some((false, true)), _, Some(b)) => format!("Add {}", many(b.count, "balance", "balances")),
        (Some(_), ..) => "Save".into(),
        (None, ..) => "Nothing new to add".into(),
    };
    c.child(rows(more, f)).children(why(s, f)).child(main_action("save-file", words, saves.is_some() && !busy, false, f).on_press(|s: &mut State, tx: &mut Tx| s.save_file(tx)))
}

/// One line of what's in it.
fn line(at: &str, what: String, amount: i64, s: &State, f: Frame) -> El {
    let t = f.t;
    let money = dollars(amount, true);
    thing(Thing::MoneyIn, what.clone()).due(&day(at, &s.today), t.muted).still(true).amount(money.clone(), t.ink, f).build(None, format!("{}, {what}, {money}", day(at, &s.today)), f)
}

fn buys(s: &State, x: &FileForm, b: &Buys, both: bool, f: Frame) -> El {
    let t = f.t;
    let span = match (&b.from, &b.to) {
        (Some(a), Some(z)) => format!("{} to {}", day(a, &s.today), day(z, &s.today)),
        _ => String::new(),
    };
    let title = if b.added == 0 { "No new purchases".into() } else { many(b.added, "new purchase", "new purchases") };
    let mut c = col().key("file-buys").w_full().gap(6.0).child(heading(&title, None, f));
    if both {
        c = c.child(flip("take-buys", "Add the purchases", x.purchases, |x| x.purchases = !x.purchases, f));
    }
    let rest = [(b.here, "already here".to_string()), (b.left, if b.left == 1 { "payment or transfer left out" } else { "payments and transfers left out" }.into()), (b.money_in, "to Money in".into())].into_iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {w}"));
    let rest: Vec<String> = std::iter::once(span).filter(|s| !s.is_empty()).chain(rest).collect();
    if !rest.is_empty() {
        c = c.child(text(rest.join(" · ")).font(SMALL).color(t.muted).wrap());
    }
    if b.starting > 0 {
        let now = x.sent.starting;
        let name = format!("Replace {} from the first import", b.starting);
        c = c.child(row().w_full().child(tick("take-starting".into(), &name, now, f).disabled(s.asking.busy.is_some()).on_press(move |s: &mut State, tx: &mut Tx| {
            if let Some(x) = s.upload() {
                x.sent.starting = !now;
            }
            s.read_file(tx);
        })));
    }
    c.child(rows(b.some.iter().take(5).map(|p| line(&p.date, p.what.clone(), p.amount, s, f)), f))
}

fn holds(s: &State, x: &FileForm, b: &Balances, both: bool, f: Frame) -> El {
    let t = f.t;
    let span = text(format!("{} to {}", day(&b.first.date, &s.today), day(&b.last.date, &s.today))).font(SMALL).color(t.muted);
    let mut c = col().key("file-holds").w_full().gap(6.0).child(heading(&many(b.count, "balance", "balances"), None, f)).child(span);
    if both {
        c = c.child(flip("take-balances", "Add the balances", x.balances, |x| x.balances = !x.balances, f));
    }
    if b.here > 0 && x.balances {
        c = c.child(flip("replace-balances", &format!("In place of the {} here", b.here), x.replace, |x| x.replace = !x.replace, f));
    }
    c.child(rows(
        b.some.iter().take(4).map(|p| {
            let (on, money) = (day(&p.date, &s.today), dollars(p.amount, true));
            row().w_full().min_h(38.0).gap(12.0).center_y().justify_between().child(text(on).font(BODY).color(t.muted)).child(text(money).font(BODY).color(t.ink))
        }),
        f,
    ))
}

fn finished(x: &FileForm, f: Frame) -> El {
    let t = f.t;
    let v = x.seen.as_ref();
    let mut all = vec![];
    let buys = v.and_then(|v| v.purchases.as_ref());
    if let Some(b) = buys {
        all.push(format!("{} added", many(b.added, "purchase", "purchases")));
        if b.money_in > 0 {
            all.push(format!("{} to Money in", b.money_in));
        }
    }
    if let Some(b) = v.and_then(|v| v.balances.as_ref()).filter(|_| x.balances) {
        all.push(format!("{} added", many(b.count, "balance", "balances")));
    }
    let left = buys.map_or(0, |b| b.uncategorized);
    let mut c = col().key("file-done").w_full().gap(14.0);
    for (i, words) in all.into_iter().enumerate() {
        c = c.child(row().gap(8.0).center_y().child(rune::icon(&icons::CHECK, 18.0).color(t.accent)).child(figure(format!("done-{i}"), words, BODY_BOLD, t.ink, f)));
    }
    let close = |s: &mut State, _: &mut Tx| s.form = None;
    if left == 0 {
        return c.child(main_action("file-close", "Done", true, false, f).on_press(close));
    }
    let account = x.sent.account.clone();
    c.child(main_action("file-sort", format!("Categorize {left}"), true, false, f).on_press(move |s: &mut State, tx: &mut Tx| {
        s.form = None;
        s.show_new(&account, tx)
    }))
    .child(row().w_full().justify_center().child(action("file-close", "Done", f).on_press(close)))
}

// ------------------------------------------------------------ The Shortcut

fn copies(key: &'static str, name: &'static str, said: String, now: Option<&'static str>, f: Frame) -> El {
    let t = f.t;
    let on = now == Some(key);
    let copy = words(format!("copy-{key}"), if on { "Copied" } else { "Copy" }, on.then_some(&icons::CHECK), None, t.accent).label(format!("Copy {name}"));
    let to = said.clone();
    let copy = copy.on_press(move |s: &mut State, tx: &mut Tx| {
        tx.copy(to.clone());
        tx.haptic(rune::Haptic::Selection);
        if let Some(Form::Shortcut(x)) = &mut s.form {
            x.copied = Some(key);
        }
    });
    row().w_full().pl(14.0).pr(14.0).gap(12.0).center_y().radius(shape::FIELD).fill(t.sunken).child(text(said).font(SMALL).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0)).child(copy)
}

fn step(n: usize, words: &str, more: Option<El>, f: Frame) -> El {
    let t = f.t;
    row()
        .w_full()
        .gap(10.0)
        .items_baseline()
        .child(text(format!("{n}")).font(BODY_BOLD).color(t.accent))
        .child(col().w(0.0).grow(1.0).min_w(0.0).gap(8.0).child(text(words.to_string()).font(BODY).color(t.ink).wrap()).children(more))
}

fn shortcut(s: &State, x: &ShortcutForm, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    let account = s.account(&x.account);
    let shown = account.map_or(x.account.clone(), |a| a.shown().to_string());
    let credit = account.is_some_and(|a| a.is.kind == crate::model::Kind::Credit);
    if let Some(token) = &x.token {
        let url = s.updates.as_ref().map(|u| u.url.clone()).unwrap_or_default();
        let send = if x.format.as_deref() == Some("apple-card") { "In Wallet: Apple Card, Card Balance, Export Transactions, CSV. Share it to this Shortcut." } else { "Export a CSV from your bank, and share it to this Shortcut." };
        let steps = [
            step(1, &format!("In Shortcuts, make one named Send to Budgy ({shown}). In its details, turn on Show in Share Sheet, for Files."), None, f),
            step(2, "Add Get Contents of URL, with this address:", Some(copies("url", "the address", url, x.copied, f)), f),
            step(3, "Set Method to POST. Add a header named Authorization, with this value:", Some(copies("token", "the value", format!("Bearer {token}"), x.copied, f)), f),
            step(4, "Set Request Body to File, and choose Shortcut Input.", None, f),
            step(5, "Add Show Notification, with Contents of URL.", None, f),
        ];
        return col()
            .key("shortcut-steps")
            .w_full()
            .gap(16.0)
            .child(head("Build the Shortcut".into(), f))
            .child(text("The value in step 3 won't be shown again.").font(BODY).color(t.nice).wrap())
            .children(steps)
            .child(text(format!("Then, whenever you like: {send} Dates can overlap.")).font(BODY).color(t.muted).wrap())
            .child(main_action("open-shortcuts", "Open Shortcuts", true, false, f).role("link").on_press(|_: &mut State, tx: &mut Tx| {
                let _ = tx.open_url("shortcuts://create-shortcut");
            }))
            .child(row().w_full().justify_center().child(action("shortcut-done", "Done", f).on_press(|s: &mut State| s.form = None)));
    }
    if x.picking {
        let list = FORMATS.into_iter().filter(|id| credit || *id != "apple-card").map(|id| {
            let (name, under) = format_words(id);
            choice(format!("format-{id}"), name.into(), Some(under.into()), x.format.as_deref() == Some(id), f).on_press(move |s: &mut State| {
                if let Some(Form::Shortcut(x)) = &mut s.form {
                    (x.format, x.picking) = (Some(id.into()), false);
                }
            })
        });
        return col().key("shortcut-format").role("radiogroup").w_full().child(head("How its amounts read".into(), f)).child(rows(list, f));
    }
    let to = (x.account.clone(), x.format.clone());
    col()
        .key("shortcut-form")
        .w_full()
        .gap(14.0)
        .child(head(format!("A Shortcut for {shown}"), f))
        .child(text("Share an export from Wallet or your bank, and its purchases land here. It can add purchases to this Account, and nothing else.").font(BODY).color(t.muted).wrap())
        .child(opens("shortcut-reads", "Amounts", x.format.as_ref().map_or("Choose", |id| format_words(id).0).into(), f).on_press(|s: &mut State| {
            if let Some(Form::Shortcut(x)) = &mut s.form {
                x.picking = true;
            }
        }))
        .children(why(s, f))
        .child(main_action("make-token", if busy { "One moment…" } else { "Next" }, to.1.is_some() && !busy, false, f).on_press(move |s: &mut State, tx: &mut Tx| {
            if let (account, Some(format)) = to.clone() {
                s.ask_house(Ask::Updates(UpdateAsk::Token { account, format }), tx);
            }
        }))
}
