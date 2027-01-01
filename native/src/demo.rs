//! The demo's stand-in for the server. Its months come from Budgy's own model code (budgy-api's
//! scripts/phone-demo.ts); this only carries a purchase from one Category to another, as an answer would.
//! Signed in, totals always come from the server.

use std::collections::HashMap;

use crate::accounts::{Held, regroup};
use crate::banks::{BankAsk, Banks, Connection, Found, Source, Status, Synced, Trouble, What};
use crate::model::{CategoryRow, Fields, Kind, Overview, Plan, PlanCategory, Purchase, Tag, Use};
use crate::house::{Ask, House, Invite, Member, Phone, Setup, Told, Zone};
use crate::plan::Edit;
use crate::setup::{Agents, Own, Step, Token};
use crate::state::State;
use crate::updates::{FileView, Shortcut, Tone, UpdateAsk, Updates};
use rune::Tx;

/// Overview with one person's filter on.
pub fn people(lens: &crate::lens::Lens) -> HashMap<String, (crate::lens::Lens, String, Overview)> {
    let all: Vec<Overview> = serde_json::from_str(&crate::screens::data("people", include_str!("demo/people.json"))).expect("the demo's people");
    all.into_iter().filter(|o| lens.people.len() == 1 && o.person == lens.people.first().cloned()).map(|o| (o.month.clone(), (lens.clone(), String::new(), o))).collect()
}

/// What's read only when it's looked at.
pub fn seen(look: &crate::looks::Look) -> Option<crate::looks::Seen> {
    use crate::looks::{Look, Seen};
    let named = |all: &str, key: &str, name: &str| -> Option<serde_json::Value> {
        let all: Vec<serde_json::Value> = serde_json::from_str(all).expect("the demo's own");
        all.into_iter().find(|x| x[key] == name)
    };
    Some(match look {
        Look::Stores(name) => Seen::Stores(serde_json::from_value(named(&crate::screens::data("stores", include_str!("demo/stores.json")), "name", name)?).expect("the demo's Stores")),
        Look::Names => Seen::Names(serde_json::from_str(&crate::screens::data("bank-categories", include_str!("demo/bank-categories.json"))).expect("the demo's bank")),
        Look::Held(only) => {
            let all: Vec<serde_json::Value> = serde_json::from_str(&crate::screens::data("accounts-only", include_str!("demo/accounts-only.json"))).expect("the demo's own");
            let is = |x: &serde_json::Value, key: &str, want: &Option<String>| x[key].as_str() == want.as_deref();
            let serde_json::Value::Object(some) = all.into_iter().find(|x| is(x, "person", &only.person) && is(x, "kind", &only.kind))?["view"].take() else { return None };
            let mut x: serde_json::Value = serde_json::from_str(&crate::screens::data("accounts", include_str!("demo/accounts.json"))).expect("the demo's own");
            let names: Vec<serde_json::Value> = some["groups"].as_array()?.iter().filter_map(|g| g["accounts"].as_array().cloned()).flatten().collect();
            x["accounts"].as_array_mut()?.retain(|a| names.contains(&a["name"]));
            for (k, v) in some {
                x[k] = v;
            }
            Seen::Held(serde_json::from_value(x).expect("the demo's Accounts"))
        }
        Look::Theirs(who) => Seen::Theirs(serde_json::from_value(named(&crate::screens::data("plan-people", include_str!("demo/plan-people.json")), "person", who)?["plan"].take()).expect("the demo's people")),
    })
}

/// Spending's charts: any period, or the last three months with one filter on.
pub fn spend(ask: &crate::explore::Ask) -> Option<crate::model::Spend> {
    use crate::model::{Period, Spend};
    #[derive(serde::Deserialize)]
    struct Only {
        lens: crate::lens::Lens,
        view: Spend,
    }
    if ask.lens == crate::lens::Lens::default() {
        let all: Vec<Spend> = serde_json::from_str(&crate::screens::data("spending", include_str!("demo/spending.json"))).expect("the demo's spending");
        let n = [1, 3, 6, 12][ask.period as usize];
        return all.into_iter().find(|x| x.months.len() == n && ask.month.as_ref().is_none_or(|m| x.months[0] == *m));
    }
    if ask.period != Period::Three {
        return None;
    }
    let all: Vec<Only> = serde_json::from_str(&crate::screens::data("spending-only", include_str!("demo/spending-only.json"))).expect("the demo's filters");
    all.into_iter().find(|x| x.lens == ask.lens).map(|x| x.view)
}

pub const UNSORTED: &str = "Uncategorized";

pub fn moved(views: &mut HashMap<String, Overview>, p: &Purchase, from: &str, to: &str) {
    let Some(o) = p.date.get(..7).and_then(|m| views.get_mut(m)) else { return };
    let mut add = |name: &str, amount: i64, n: i32| {
        let rows = if o.housing.iter().any(|r| r.name == name) { &mut o.housing } else { &mut o.categories };
        match rows.iter_mut().find(|r| r.name == name) {
            Some(r) => (r.spent, r.purchases) = (r.spent + amount, r.purchases.saturating_add_signed(n)),
            None => rows.push(CategoryRow {
                name: name.into(),
                tag: Tag::Nice,
                spent: amount,
                target: None,
                purchases: n.max(0) as u32,
                planned_paid: 0,
                planned_left: 0,
                stores: vec![],
            }),
        }
    };
    add(from, -p.amount, -1);
    add(to, p.amount, 1);
}

/// Where a purchase goes with no rule and no Move: what its bank called it.
pub fn came_as(p: &Purchase) -> String {
    let first: crate::model::Purchases = serde_json::from_str(&crate::screens::data("purchases", include_str!("demo/purchases.json"))).expect("the demo's purchases");
    first.items.into_iter().find(|x| x.id == p.id && x.rule.is_none()).map_or(UNSORTED.into(), |x| x.usual)
}

/// The Plan's totals after a change, as the server works them out.
pub fn replan(p: &mut Plan) {
    for b in &mut p.bills {
        let step = b.plan.cadence.months();
        b.in_target = step == 1;
        b.monthly = if step <= 1 { 0 } else { (b.plan.amount as f64 / step as f64).round() as i64 };
    }
    p.set_aside = p.bills.iter().filter(|b| b.plan.active).map(|b| b.monthly).sum();
    for s in &mut p.pay.schedules {
        s.monthly = (s.schedule.amount as f64 * s.schedule.cadence.a_year() as f64 / 12.0).round() as i64;
    }
    p.pay.monthly = p.pay.schedules.iter().map(|s| s.monthly).sum();
    p.targets = p.categories.iter().filter(|c| !c.housing).filter_map(|c| c.target).sum();
    let income = p.pay.monthly;
    for (i, span) in p.spans.iter_mut().enumerate() {
        let sum = |housing: bool, f: &dyn Fn(&PlanCategory) -> i64| p.categories.iter().filter(|c| c.housing == housing).map(f).sum::<i64>();
        let typical = |c: &PlanCategory| c.typical[i];
        let planned = |c: &PlanCategory| c.target.unwrap_or(c.typical[i]);
        span.typical = sum(false, &typical);
        for (split, amounts) in [
            (&mut span.spends, [span.typical, sum(true, &typical), p.set_aside]),
            (&mut span.budget, [sum(false, &planned), sum(true, &planned), p.set_aside]),
        ] {
            for (part, amount) in split.parts.iter_mut().zip(amounts) {
                (part.amount, part.share) = (amount, if income > 0 { amount as f32 / income as f32 } else { 0.0 });
            }
            split.spent = amounts.iter().sum();
            split.left = income - split.spent;
            split.spent_share = if income > 0 { split.spent as f32 / income as f32 } else { 0.0 };
        }
    }
}

/// This month's Targets, as the Plan has them.
pub fn retarget(s: &mut State) {
    let Some(p) = &s.plan else { return };
    let Some(o) = s.views.get_mut(&p.month) else { return };
    for r in o.categories.iter_mut().chain(&mut o.housing) {
        if let Some(c) = p.categories.iter().find(|c| c.name == r.name) {
            (r.target, r.tag) = (c.target, c.tag);
        }
    }
    o.everyday.target = p.targets;
}

/// Accounts' totals after a change, as the server works them out.
pub fn reworth(s: &mut State, edit: &Edit) {
    let (Edit::Held(h), Some(a)) = (edit, &mut s.accounts) else { return };
    regroup(a, true);
    let side = |debt: bool| a.accounts.iter().filter(|x| !x.is.closed && x.is.kind.debt() == debt).filter_map(|x| x.balance).sum::<i64>();
    let (assets, debts) = (side(false), side(true));
    let change = assets - debts - a.worth.net;
    (a.worth.assets, a.worth.debts, a.worth.net) = (assets, debts, assets - debts);
    for (line, now) in [(&mut a.time.net, assets - debts), (&mut a.time.assets, assets), (&mut a.time.debts, debts)] {
        if let Some(last) = line.last_mut() {
            *last = now;
        }
    }
    if let Some(b) = &mut a.baseline {
        b.change += change;
    }
    let Held::Money { id, to, was, .. } = h else { return };
    let Some(month) = a.money_in.items.iter().find(|m| m.id == *id).map(|m| m.month.clone()) else { return };
    if let Some(m) = a.money_in.months.iter_mut().find(|m| m.month == month) {
        (m.income, m.offsets, m.transfers, m.to_review) = (0, 0, 0, 0);
        for x in a.money_in.items.iter().filter(|x| x.month == month) {
            match x.filing.is {
                Use::Income => m.income += x.amount,
                Use::Transfer => m.transfers += x.amount,
                Use::Offset => m.offsets += x.filing.offset.unwrap_or(x.amount),
                Use::Review => m.to_review += x.amount,
            }
        }
    }
    // What pays them back comes off its Category.
    for (f, sign) in [(was, 1), (to, -1)] {
        let (Some(o), Some(off)) = (s.views.get_mut(&month), f.offset) else { continue };
        let all = o.categories.iter_mut().chain(&mut o.housing);
        if let Some(r) = all.into_iter().find(|r| Some(&r.name) == f.category.as_ref()) {
            r.spent += sign * off;
        }
        o.everyday.spent += sign * off;
    }
}

/// The demo's Household: made up, like the rest.
pub fn first_house() -> House {
    let member = |id: &str, name: &str, owner: bool, you: bool| Member { id: id.into(), name: name.into(), email: format!("{id}@example.com"), owner, you };
    let phone = |id: &str, name: &str, day: &str, here: bool| Phone { id: id.into(), name: name.into(), last_used_at: format!("{day}T12:00:00Z"), here };
    House {
        basics: Setup { name: "Maple Street".into(), time_zone: "America/New_York".into(), people: vec!["Riley".into(), "Sam".into()] },
        zone: "New York (America)".into(),
        manage: true,
        members: vec![member("sam", "Sam", true, true), member("riley", "Riley", false, false)],
        invites: vec![],
        phones: vec![phone("this", "iPhone", "2026-12-18", true), phone("old", "iPhone", "2026-10-02", false)],
    }
}

/// Answers for the server, at once. Its links go nowhere.
pub fn house(s: &mut State, ask: &Ask, tx: &mut Tx) {
    if let Ask::Banks(ask) = ask {
        return banks(s, ask, tx);
    }
    if let Ask::Updates(ask) = ask {
        return updates(s, ask, tx);
    }
    if let Ask::Own(own) = ask {
        return own_of(s, own, tx);
    }
    let Some(mut h) = s.house.clone() else { return };
    match ask {
        Ask::SignOut { phone } => h.phones.retain(|p| p.id != *phone),
        Ask::Uninvite { id } => h.invites.retain(|i| i.id != *id),
        Ask::Remove { member } => h.members.retain(|m| m.id != *member),
        Ask::Owner { member } => {
            h.members.iter_mut().for_each(|m| m.owner = m.id == *member);
            (h.manage, h.invites) = (false, vec![]);
        }
        Ask::Invite { email } => {
            h.invites.retain(|i| i.email != *email);
            h.invites.push(Invite { id: email.clone(), email: email.clone(), expires: "2026-12-25T12:00:00Z".into() });
            return s.heard_house(ask, Ok(Told::Link("https://budgy.example/join/only-a-demo".into(), Box::new(h))), tx);
        }
        Ask::Zones => {
            let some = [("America/Chicago", "Chicago (America)"), ("America/Denver", "Denver (America)"), ("America/Los_Angeles", "Los Angeles (America)"), ("America/New_York", "New York (America)")];
            s.asking.zones = some.map(|(id, name)| Zone { id: id.into(), name: name.into() }).into();
            return;
        }
        Ask::Look | Ask::Banks(_) | Ask::Updates(_) | Ask::Own(_) | Ask::Invited { .. } | Ask::Join { .. } => return,
    }
    s.heard_house(ask, Ok(Told::House(Box::new(h))), tx);
}

/// The demo's bank connection, with one bank that wants the person.
pub fn first_banks() -> Banks {
    let found = |id: &str, name: &str, bank: &str, kind: Kind, feeds: Option<&str>| Found { id: id.into(), name: name.into(), bank: bank.into(), kind, feeds: feeds.map(Into::into), usable: true, problem: None };
    let (near, far) = ("Northwind Bank", "Harbor Credit Union");
    Banks {
        connects: true,
        connections: vec![Connection {
            id: "demo".into(),
            name: "SimpleFIN".into(),
            by: "sam@example.com".into(),
            status: Status::Ready,
            syncing: "3 of 4 linked accounts syncing".into(),
            checked: Some(crate::live::unix_now() - 720),
            problem: None,
            banks: vec![Trouble { institution: far.into(), trouble: "sign-in".into(), said: vec![], affects: vec!["Riley's Card".into()] }],
            accounts: vec![
                found("p1", "Everyday Checking", near, Kind::Checking, Some("Joint Checking")),
                found("p2", "Platinum Visa", near, Kind::Credit, Some("Sam's Card")),
                found("p3", "Savings Plus", near, Kind::Savings, Some("Rainy Day")),
                Found { problem: Some(format!("{far} needs you to sign in again in SimpleFIN Bridge.")), ..found("p4", "Rewards Mastercard", far, Kind::Credit, Some("Riley's Card")) },
                found("p5", "Car Loan", far, Kind::Loan, None),
                found("p6", "Travel Visa", far, Kind::Credit, None),
            ],
        }],
    }
}

pub fn first_updates() -> Updates {
    serde_json::from_str(&crate::screens::data("updates", include_str!("demo/updates.json"))).expect("the demo's updates")
}

pub fn first_setup() -> crate::setup::Setup {
    let step = |id: &str| Step { id: id.into(), done: !matches!(id, "targets" | "categories"), skipped: false };
    crate::setup::Setup { steps: ["household", "partner", "categories", "connect", "history", "sort", "pay", "targets", "bills"].map(step).into(), finished: false, dismissed: true }
}

pub fn first_agents() -> Agents {
    let token = Token { id: "digest".into(), name: "Daily digest".into(), used: Some("2026-12-18T12:00:00Z".into()), edits: false };
    Agents { url: "https://budgy.example/mcp".into(), daily: "Every morning: call get_daily_digest for yesterday and send me a short summary.".into(), tokens: vec![token] }
}

fn own_of(s: &mut State, own: &Own, tx: &mut Tx) {
    let (Some(mut x), Some(mut a)) = (s.setup.clone(), s.agents.clone()) else { return };
    let told = match own {
        Own::Setup | Own::Agents | Own::Start { .. } => return,
        Own::PutAway => {
            x.dismissed = true;
            Told::Setup(x)
        }
        Own::Mark { step, mark } => {
            for p in x.steps.iter_mut().filter(|p| p.id == *step) {
                (p.done, p.skipped) = (p.done || *mark == Some("done"), *mark == Some("skipped"));
            }
            x.finished = x.steps.iter().all(|p| p.done || p.skipped);
            Told::Setup(x)
        }
        Own::Agent { name, edits } => {
            a.tokens.insert(0, Token { id: "demo-new".into(), name: name.clone(), used: None, edits: *edits });
            Told::Agents(Box::new(a), Some("bgy_only-a-demo-this-token-opens-nothing".into()))
        }
        Own::Stop { id } => {
            a.tokens.retain(|k| k.id != *id);
            Told::Agents(Box::new(a), None)
        }
    };
    s.heard_house(&Ask::Own(own.clone()), Ok(told), tx);
}

/// Any file is this one.
pub const FILE: &str = "Date,Description,Amount";

fn updates(s: &mut State, ask: &UpdateAsk, tx: &mut Tx) {
    let Some(mut u) = s.updates.clone() else { return };
    let told = match ask {
        UpdateAsk::Look => return,
        UpdateAsk::Read(sent) | UpdateAsk::Save { sent, .. } => {
            let mut v: FileView = serde_json::from_str(&crate::screens::data("file", include_str!("demo/file.json"))).expect("the demo's file");
            if sent.known.is_none() {
                v.balances = None;
            }
            Told::File(Box::new(v))
        }
        UpdateAsk::Token { account, .. } => {
            for a in u.accounts.iter_mut().filter(|a| a.name == *account) {
                a.shortcuts.push(Shortcut { id: "demo-new".into(), starts: "bgu_demo".into(), by: "sam@example.com".into(), used: None });
                (a.way, a.line, a.tone, a.needs) = ("shortcut".into(), "Shortcut · not used yet".into(), Tone::Muted, false);
            }
            Told::Updates(Box::new(u), Some("bgu_only-a-demo-this-token-opens-nothing".into()))
        }
        UpdateAsk::Revoke { id } => {
            u.accounts.iter_mut().for_each(|a| a.shortcuts.retain(|x| x.id != *id));
            Told::Updates(Box::new(u), None)
        }
    };
    s.heard_house(&Ask::Updates(ask.clone()), Ok(told), tx);
}

fn banks(s: &mut State, ask: &BankAsk, tx: &mut Tx) {
    let Some(mut b) = s.banks.clone() else { return };
    let mut synced = vec![];
    let mut feed = |from: &Source, to: Option<String>| {
        for c in b.connections.iter_mut().filter(|c| c.id == from.connection) {
            for a in c.accounts.iter_mut().filter(|a| a.id == from.id) {
                (a.feeds, a.problem) = (to.clone(), None);
            }
            let n = c.accounts.iter().filter(|a| a.feeds.is_some()).count();
            c.syncing = format!("All {n} linked accounts syncing");
            c.banks.clear();
        }
    };
    match ask {
        BankAsk::Look => return,
        BankAsk::Feed { from, was, account } => {
            if let Some(w) = was {
                feed(w, None);
            }
            if let Some(x) = from {
                feed(x, Some(account.clone()));
            }
        }
        BankAsk::Add(all) => {
            for c in all {
                match &c.what {
                    What::Link(n) => feed(&c.from, Some(n.clone())),
                    What::Create { name, owner, kind, institution } => {
                        feed(&c.from, Some(name.clone()));
                        let to = Fields { owner: owner.clone(), kind: *kind, institution: institution.clone(), ..Fields::new() };
                        s.edit(Edit::Held(Held::Account { name: name.clone(), to: Some(to), was: None, balance: None }), tx);
                        s.edited = None;
                    }
                }
            }
        }
        BankAsk::Disconnect { id } => b.connections.retain(|c| c.id != *id),
        BankAsk::Connect { name, .. } => {
            let n = b.connections.len();
            b.connections.push(Connection { id: format!("demo{n}"), name: name.clone(), syncing: "Nothing linked yet".into(), banks: vec![], accounts: vec![], ..first_banks().connections.remove(0) });
        }
        BankAsk::Reconnect { .. } | BankAsk::Refresh { .. } => b.connections.iter_mut().for_each(|c| c.checked = Some(crate::live::unix_now())),
        BankAsk::Sync(_) | BankAsk::Again(_) => {
            synced = b.all().filter_map(|(_, a)| a.feeds.clone()).map(|account| Synced { account, added: 0, money_in: 0, error: None }).collect();
            b.connections.iter_mut().for_each(|c| c.checked = Some(crate::live::unix_now()));
        }
    }
    s.heard_house(&Ask::Banks(ask.clone()), Ok(Told::Banks(Box::new(b), synced)), tx);
}
