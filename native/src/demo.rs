//! The demo's stand-in for the server. Its months come from Budgy's own model code (budgy-api's
//! scripts/phone-demo.ts); this only carries a purchase from one Category to another, as an answer would.
//! Signed in, totals always come from the server.

use std::collections::HashMap;

use crate::accounts::{Held, regroup};
use crate::model::{CategoryRow, Overview, Plan, PlanCategory, Purchase, Tag, Use};
use crate::house::{Ask, House, Invite, Member, Phone, Setup, Told, Zone};
use crate::plan::Edit;
use crate::state::State;
use rune::Tx;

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
            }),
        }
    };
    add(from, -p.amount, -1);
    add(to, p.amount, 1);
}

/// Where a purchase goes with no rule and no Move: what its bank called it.
pub fn came_as(p: &Purchase) -> String {
    let first: crate::model::Purchases = serde_json::from_str(include_str!("demo/purchases.json")).expect("the demo's purchases");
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
        Ask::Look | Ask::Invited { .. } | Ask::Join { .. } => return,
    }
    s.heard_house(ask, Ok(Told::House(Box::new(h))), tx);
}
