//! Bank connections: each one's health and accounts, connecting one, and choosing what feeds an Account.

use rune::{El, TextEdit, Tx, col, icon, row, text};

use super::forms::{fact as opens, field, head};
use super::house::{sure, why};
use super::parts::{action, choose, danger, heading, main_action, page, thing};
use super::theme::*;
use super::{Frame, icons};
use crate::banks::{AddForm, AddPart, AddRow, BRIDGE, BankAsk, Banks, Connection, SIGN_UP, Source, Status, Way, ago, from};
use crate::house::Ask;
use crate::live::unix_now;
use crate::model::Kind;
use crate::plan::Form;
use crate::state::{Page, State};

/// A quiet action that opens Bridge.
fn bridge(key: &'static str, words: &'static str, url: &'static str, f: Frame) -> El {
    action(key, words, f).role("link").on_press(move |_: &mut State, tx: &mut Tx| {
        let _ = tx.open_url(url);
    })
}

fn open(s: &mut State, form: Form) {
    s.asking.why = None;
    s.form = Some(form);
}

/// On Accounts: the way in, and first of all what needs the person.
pub fn note(s: &State, f: Frame) -> Option<El> {
    let (words, bad) = s.banks.as_ref()?.note()?;
    let ink = if bad { f.t.over } else { f.t.nice };
    Some(super::parts::action_in("banks-note", words, ink).on_press(|s: &mut State, tx: &mut Tx| s.open_banks(tx)))
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let Some(b) = &s.banks else { return page("banks-page", row(), col(), f) };
    let busy = s.asking.busy.as_ref().and_then(|a| if let Ask::Banks(b) = a { Some(b) } else { None });
    let linked = b.linked();
    let mut tool = row();
    if !linked.is_empty() {
        let on = matches!(busy, Some(BankAsk::Sync(_)));
        tool = action("sync-now", if on { "Syncing…" } else { "Sync now" }, f).disabled(busy.is_some()).on_press(move |s: &mut State, tx: &mut Tx| s.ask_banks(BankAsk::Sync(linked.clone()), tx));
    }
    let mut c = col().key("banks").w_full().gap(space::PAGE_PARTS).child(text("Banks").role("heading").font(TITLE).color(t.ink));
    if s.form.is_none() {
        c = c.children(why(s, f));
    }
    c = c.children(synced(s, f));
    let free = b.free().len();
    if free > 0 {
        c = c.child(main_action("add-found", if free == 1 { "Add 1 account".to_string() } else { format!("Add {free} accounts") }, true, false, f).on_press(|s: &mut State| s.add_form(None)));
    }
    for x in &b.connections {
        c = c.child(connection(x, busy, f));
    }
    if b.connections.is_empty() {
        c = c.child(text("SimpleFIN Bridge reads your banks, and Budgy gets their purchases and balances from it. Your bank logins stay there.").font(BODY).color(t.muted).wrap());
    }
    if b.connects {
        let words = if b.connections.is_empty() { "Connect SimpleFIN" } else { "Add another connection" };
        c = c.child(action("connect", words, f).on_press(|s: &mut State| open(s, Form::Connect { id: None, name: TextEdit::new("SimpleFIN"), token: TextEdit::new("") })));
    } else if b.connections.is_empty() {
        c = c.child(text("This Budgy server isn't set up for banks yet.").font(BODY).color(t.muted).wrap());
    }
    page("banks-page", tool, c, f)
}

/// What the last sync brought.
fn synced(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let all = s.asking.synced.as_ref()?;
    let bad: Vec<_> = all.iter().filter(|x| x.error.is_some()).collect();
    let (added, money): (u32, u32) = all.iter().fold((0, 0), |(a, m), x| (a + x.added, m + x.money_in));
    let count = |n: u32, one: &str, many: &str| format!("{n} new {}", if n == 1 { one } else { many });
    let mut said = match all.len() - bad.len() {
        0 => "Nothing synced".to_string(),
        1 => "Synced 1 Account".into(),
        n => format!("Synced {n} Accounts"),
    };
    if bad.len() < all.len() {
        said += &match (added, money) {
            (0, 0) => ", nothing new".to_string(),
            (a, 0) => format!(", {}", count(a, "purchase", "purchases")),
            (0, m) => format!(", {} under Money in", count(m, "one", "ones")),
            (a, m) => format!(", {} and {} under Money in", count(a, "purchase", "purchases"), count(m, "one", "ones")),
        };
    }
    let mut c = col().key("synced").role("status").w_full().gap(4.0).child(text(said).font(BODY_BOLD).color(t.accent).wrap());
    for x in bad {
        let why = x.error.clone().unwrap_or_default();
        c = c.child(text(if x.account.is_empty() { why } else { format!("{}: {why}", x.account) }).font(BODY).color(t.over).wrap());
    }
    Some(c)
}

fn connection(x: &Connection, busy: Option<&BankAsk>, f: Frame) -> El {
    let t = f.t;
    let id = x.id.clone();
    let stopped = matches!(x.status, Status::Revoked | Status::PaymentRequired);
    let when = x.checked.map_or(String::new(), |at| format!(", checked {}", ago(at, unix_now())));
    let mut c = col().key(format!("connection-{}", x.id)).w_full().gap(12.0).child(
        col().w_full().gap(2.0).child(heading(&x.name, f).wrap()).child(text(format!("{}{when}", x.syncing)).font(SMALL).color(if stopped { t.over } else { t.muted }).wrap()),
    );
    if let Some(p) = &x.problem {
        c = c.child(text(p.clone()).role("alert").font(BODY).color(t.over).wrap());
    }
    match x.status {
        Status::Revoked => {
            let id = id.clone();
            c = c.child(main_action("reconnect", "Reconnect", busy.is_none(), false, f).on_press(move |s: &mut State| open(s, Form::Connect { id: Some(id.clone()), name: TextEdit::new(""), token: TextEdit::new("") })));
        }
        Status::PaymentRequired => c = c.child(bridge("renew", "Renew in SimpleFIN Bridge", BRIDGE, f)),
        _ => {}
    }
    for b in &x.banks {
        let what = match b.trouble.as_str() {
            "sign-in" => "Sign in to this bank again in SimpleFIN Bridge.",
            "failed" => "SimpleFIN couldn't read it this time. Budgy will try again.",
            _ => "SimpleFIN reported a problem.",
        };
        let mut card = col().key(format!("trouble-{}", b.institution)).w_full().gap(4.0).child(text(b.institution.clone()).font(BODY_BOLD).color(t.nice).wrap()).child(text(what).font(BODY).color(t.ink).wrap());
        if !b.affects.is_empty() {
            card = card.child(text(format!("Waiting: {}", b.affects.join(", "))).font(SMALL).color(t.muted).wrap());
        }
        if !b.said.is_empty() {
            card = card.child(text(format!("SimpleFIN says: {}", b.said.join(" "))).font(SMALL).color(t.muted).wrap());
        }
        c = c.child(card);
    }
    if x.banks.iter().any(|b| b.trouble == "sign-in") {
        c = c.child(bridge("open-bridge", "Open SimpleFIN Bridge", BRIDGE, f));
    }
    if x.accounts.is_empty() {
        c = c.child(text("No accounts yet. Connect your banks in SimpleFIN Bridge, then look again.").font(BODY).color(t.muted).wrap());
    }
    let mut list = col().w_full().gap(2.0);
    for a in &x.accounts {
        let feeds = match (&a.feeds, a.usable) {
            (Some(n), _) => n.clone(),
            (None, true) => "Add".into(),
            (None, false) => "Can't be used".into(),
        };
        let ink = if a.feeds.is_none() && a.usable { t.accent } else { t.muted };
        let said = match &a.feeds {
            Some(n) => format!("{}, {}, feeds {n}", a.name, a.bank),
            None => format!("{}, {}. {feeds}", a.name, a.bank),
        };
        // Both names can be long: what it feeds goes under it.
        let mut r = thing(Thing::Account, a.name.clone()).quiet(a.feeds.is_none() && !a.usable).under(if let Some(n) = &a.feeds { format!("{} → {n}", a.bank) } else { a.bank.clone() }, t.muted);
        if a.feeds.is_none() {
            r = r.end(text(feeds).font(SMALL).color(ink));
        }
        let r = r.build(Some(format!("bank-{}", a.id)), said, f);
        let (to, key) = (a.feeds.clone(), from(x, a));
        list = list.child(if to.is_none() && !a.usable {
            r.role("group").focusable(false).press_scale(1.0)
        } else {
            r.on_press(move |s: &mut State, tx: &mut Tx| match &to {
                Some(n) => s.open_page(Page::Account, n, tx),
                None => s.add_form(Some(&key)),
            })
        });
    }
    let looking = matches!(busy, Some(BankAsk::Refresh { id: i }) if *i == id);
    let (again, gone) = (id.clone(), id);
    let mut tools = row().w_full().gap(24.0).flex_wrap();
    if !stopped {
        tools = tools.child(action(format!("refresh-{again}"), if looking { "Looking…" } else { "Look for accounts" }, f).disabled(busy.is_some()).on_press(move |s: &mut State, tx: &mut Tx| s.ask_banks(BankAsk::Refresh { id: again.clone() }, tx)));
    }
    c.child(list).child(tools.child(danger(format!("disconnect-{gone}"), "Disconnect", f).on_press(move |s: &mut State| open(s, Form::Disconnect { id: gone.clone() }))))
}

fn token_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Connect { token, .. } = form { Some(token) } else { None }
}

fn name_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Connect { name, .. } = form { Some(name) } else { None }
}

fn adding(s: &mut State) -> Option<&mut AddForm> {
    if let Some(Form::Add(a)) = &mut s.form { Some(a) } else { None }
}

fn row_of(form: &mut Form) -> Option<&mut AddRow> {
    if let Form::Add(a) = form { a.at.and_then(|i| a.rows.get_mut(i)) } else { None }
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    let b = s.banks.as_ref()?;
    Some(match form {
        Form::Connect { id, name, token } => ("Connect", connect(s, id.as_deref(), name, token, f)),
        Form::Disconnect { id } => {
            let c = b.connections.iter().find(|c| c.id == *id)?;
            ("Disconnect", sure(s, format!("Disconnect {}?", c.name), "What's in Budgy stays, but nothing new comes in. Take its access back in SimpleFIN Bridge too.", "Disconnect", true, Ask::Banks(BankAsk::Disconnect { id: id.clone() }), f))
        }
        Form::Feed { account } => ("Synced from", feed(s, b, account, f)),
        Form::Add(a) => ("Add accounts", add(s, a, f)),
        _ => return None,
    })
}

fn connect(s: &State, id: Option<&str>, name: &TextEdit, token: &TextEdit, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    let again = id.is_some();
    let ok = !busy && !token.text.trim().is_empty() && (again || !name.text.trim().is_empty());
    let send = |s: &mut State, tx: &mut Tx| {
        if let Some(Form::Connect { id, name, token }) = &s.form {
            let (name, token) = (name.text.trim().to_string(), token.text.split_whitespace().collect::<String>());
            if token.is_empty() || (id.is_none() && name.is_empty()) {
                return;
            }
            let ask = match id {
                Some(id) => BankAsk::Reconnect { id: id.clone(), token },
                None => BankAsk::Connect { name, token },
            };
            s.ask_banks(ask, tx);
        }
    };
    let mut c = col().key("connect-form").w_full().gap(14.0).child(head(if again { "Reconnect" } else { "Connect SimpleFIN" }.into(), f));
    c = if again {
        c.child(text("Make a new setup token in SimpleFIN Bridge. What's linked stays linked.").font(BODY).color(t.muted).wrap()).child(bridge("get-token", "Open SimpleFIN Bridge", BRIDGE, f))
    } else {
        c.child(text("SimpleFIN Bridge is a separate service, about $1.50 a month or $15 a year, for up to 25 banks. It can't reach every card: Apple Card, for one.").font(BODY).color(t.muted).wrap())
            .child(text("Connect your banks there, make a setup token, and paste it here.").font(BODY).color(t.ink).wrap())
            .child(row().w_full().gap(24.0).flex_wrap().child(bridge("sign-up", "Sign up", SIGN_UP, f)).child(bridge("get-token", "I have an account", BRIDGE, f)))
            .child(field("connect-name", "Name", name, "Name", name_of, f))
    };
    c.child(field("setup-token", "Setup token", token, "Setup token", token_of, f).max_len(4096).on_submit(send))
        .children(why(s, f))
        .child(main_action("connect-it", if busy { "Connecting…" } else if again { "Reconnect" } else { "Connect" }, ok, false, f).on_press(send))
}

/// One of a list, ticked if it's the one.
fn choice(key: String, name: String, under: Option<String>, on: bool, f: Frame) -> El {
    let t = f.t;
    let words = col().w(0.0).grow(1.0).min_w(0.0).gap(2.0).child(text(name.clone()).font(if on { BODY_BOLD } else { BODY }).color(if on { t.accent } else { t.ink }).truncate()).children(under.as_ref().map(|u| text(u.clone()).font(SMALL).color(t.muted).truncate()));
    row().key(key).role("radio").label(under.map_or(name.clone(), |u| format!("{name}, {u}"))).checked(on).focusable(true).w_full().min_h(54.0).gap(12.0).center_y().child(words).children(on.then(|| icon(&icons::CHECK, 18.0).color(t.accent)))
}

/// What feeds an Account.
fn feed(s: &State, b: &Banks, account: &str, f: Frame) -> El {
    let busy = s.asking.busy.is_some();
    let now = b.feeding(account).map(|(c, a)| from(c, a));
    let press = |to: Option<Source>| {
        let (account, was) = (account.to_string(), now.clone());
        move |s: &mut State, tx: &mut Tx| {
            if to == was {
                s.form = None;
            } else {
                s.ask_banks(BankAsk::Feed { account: account.clone(), from: to.clone(), was: was.clone() }, tx);
            }
        }
    };
    let mut list = col().w_full().role("radiogroup").child(choice("feed-none".into(), "Nothing".into(), None, now.is_none(), f).disabled(busy).on_press(press(None)));
    for (c, a) in b.all().filter(|(_, a)| a.feeds.as_deref() == Some(account) || (a.usable && a.feeds.is_none())) {
        let key = from(c, a);
        list = list.child(choice(format!("feed-{}", a.id), a.name.clone(), Some(a.bank.clone()), now.as_ref() == Some(&key), f).disabled(busy).on_press(press(Some(key))));
    }
    let spends = s.account(account).is_some_and(|a| matches!(a.is.kind, Kind::Credit | Kind::Checking | Kind::Savings));
    let what = if busy {
        "One moment…"
    } else if spends {
        "Its purchases and balance come in with each sync, and up to 6 months from before."
    } else {
        "Its balance comes in with each sync."
    };
    col().key("feed-form").w_full().gap(12.0).child(head("Synced from".into(), f)).child(text(what).role("status").font(BODY).color(f.t.muted).wrap()).children(why(s, f)).child(list)
}

fn set(s: &mut State, tx: &mut Tx, to: impl FnOnce(&mut AddRow)) {
    tx.blur();
    if let Some(a) = adding(s) {
        a.part = AddPart::None;
        if let Some(r) = a.at.and_then(|i| a.rows.get_mut(i)) {
            to(r);
        }
    }
}

fn add(s: &State, a: &AddForm, f: Frame) -> El {
    let t = f.t;
    let back = |key: &'static str| action(key, "Back", f).on_press(|s: &mut State, tx: &mut Tx| set(s, tx, |_| {}));
    let alone = a.rows.len() == 1;
    if let Some((i, r)) = a.at.and_then(|i| Some((i, a.rows.get(i)?))) {
        match a.part {
            AddPart::Kind => {
                let mut c = col().key("add-kind").role("radiogroup").w_full().child(head("Kind".into(), f));
                for k in Kind::ALL {
                    c = c.child(choice(format!("kind-{}", k.words()), k.words().into(), None, r.kind == k, f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |r| r.kind = k)));
                }
                return c.child(back("add-back"));
            }
            AddPart::Owner => {
                let mut c = col().key("add-owner").role("radiogroup").w_full().child(head("Whose".into(), f));
                for o in s.accounts.iter().flat_map(|a| &a.owners) {
                    let to = o.clone();
                    c = c.child(choice(format!("owner-{o}"), o.clone(), None, r.owner == *o, f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |r| r.owner = to.clone())));
                }
                return c.child(back("add-back"));
            }
            AddPart::Link => {
                let mut c = col().key("add-link").role("radiogroup").w_full().child(head("Account".into(), f));
                for n in s.linkable() {
                    let to = n.clone();
                    c = c.child(choice(format!("link-{n}"), n.clone(), None, r.link.as_ref() == Some(&n), f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |r| r.link = Some(to.clone()))));
                }
                return c.child(back("add-back"));
            }
            AddPart::None => {}
        }
        let part = |p: AddPart| {
            move |s: &mut State, tx: &mut Tx| {
                tx.blur();
                if let Some(a) = adding(s) {
                    a.part = p;
                }
            }
        };
        let ways = [(Way::New, "New Account", t.accent), (Way::Link, "One I have", t.accent), (Way::Skip, "Skip", t.accent)];
        let mut c = col()
            .key(format!("add-{i}"))
            .w_full()
            .gap(14.0)
            .child(col().w_full().gap(2.0).child(head(r.found.clone(), f)).child(text(r.bank.clone()).font(SMALL).color(t.muted).wrap()))
            .child(choose("way", if alone { &ways[..2] } else { &ways }, r.way, |s, w, tx| set(s, tx, |r| r.way = w), f));
        match r.way {
            Way::New => {
                c = c.child(field("add-name", "Name", &r.name, "Name", |x| row_of(x).map(|r| &mut r.name), f)).child(
                    col().w_full().child(opens("add-row-kind", "Kind", r.kind.words().into(), f).on_press(part(AddPart::Kind))).child(opens("add-row-owner", "Whose", r.owner.clone(), f).on_press(part(AddPart::Owner))),
                );
            }
            Way::Link => c = c.child(opens("add-row-link", "Account", r.link.clone().unwrap_or_else(|| "Choose".into()), f).on_press(part(AddPart::Link))),
            Way::Skip => {}
        }
        if !alone {
            return c.child(main_action("add-done", "Done", true, false, f).on_press(|s: &mut State, tx: &mut Tx| {
                tx.blur();
                if let Some(a) = adding(s) {
                    a.at = None;
                }
            }));
        }
        return c.children(add_foot(s, a, f));
    }
    let mut list = col().w_full().gap(2.0);
    for (i, r) in a.rows.iter().enumerate() {
        let to = match r.way {
            Way::New => format!("New: {}", r.name.text.trim()),
            Way::Link => r.link.as_ref().map_or("Choose an Account".into(), |l| format!("To {l}")),
            Way::Skip => "Skipped".into(),
        };
        let x = thing(Thing::Account, r.found.clone()).quiet(r.way == Way::Skip).under(format!("{to} · {}", r.bank), t.muted).end(icon(&icons::RIGHT, 16.0).color(t.accent)).build(Some(format!("add-row-{i}")), format!("{}, {}. {to}", r.found, r.bank), f);
        list = list.child(x.on_press(move |s: &mut State, _: &mut Tx| {
            if let Some(a) = adding(s) {
                (a.at, a.part) = (Some(i), AddPart::None);
            }
        }));
    }
    col().key("add-form").w_full().gap(14.0).child(head("Add accounts".into(), f)).child(list).children(add_foot(s, a, f))
}

fn add_foot(s: &State, a: &AddForm, f: Frame) -> Vec<El> {
    let busy = s.asking.busy.is_some();
    let (n, problem) = match s.to_add(a) {
        Ok(all) => (all.len(), None),
        Err(why) => (0, Some(why)),
    };
    let words = match n {
        _ if busy => "Adding…".to_string(),
        0 => "Add".into(),
        1 => "Add 1 account".into(),
        n => format!("Add {n} accounts"),
    };
    let mut out: Vec<El> = problem.map(|p| text(p).role("status").font(BODY).color(f.t.nice).wrap()).into_iter().chain(why(s, f)).collect();
    out.push(main_action("add-all", words, n > 0 && !busy, false, f).on_press(|s: &mut State, tx: &mut Tx| {
        if let Some(Form::Add(a)) = &s.form
            && let Ok(all) = s.to_add(a)
        {
            s.ask_banks(BankAsk::Add(all), tx);
        }
    }));
    out
}

/// On an Account's own page: what feeds it, and what's wrong with that.
pub fn of_account(s: &State, name: &str, closed: bool, f: Frame) -> Option<El> {
    let b = s.banks.as_ref().filter(|b| !b.connections.is_empty())?;
    let now = b.feeding(name);
    if closed && now.is_none() {
        return None;
    }
    let account = name.to_string();
    let mut c = col().key("fed").w_full().child(opens("account-feed", "Synced from", now.map_or("Nothing".into(), |(_, a)| a.name.clone()), f).on_press(move |s: &mut State| open(s, Form::Feed { account: account.clone() })));
    if let Some((x, a)) = now
        && let Some(p) = &a.problem
    {
        let key = from(x, a);
        let busy = s.asking.busy.is_some();
        c = c.child(text(p.clone()).font(BODY).color(f.t.nice).wrap()).children(if s.form.is_none() { why(s, f) } else { None }).child(action("sync-again", if busy { "One moment…" } else { "Try again" }, f).disabled(busy).on_press(move |s: &mut State, tx: &mut Tx| s.ask_banks(BankAsk::Again(key.clone()), tx)));
    }
    Some(c)
}
