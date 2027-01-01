//! The demo's stand-in for the server. Its months come from Budgy's own model code (budgy-api's
//! scripts/phone-demo.ts); this only carries a purchase from one Category to another, as an answer would.
//! Signed in, totals always come from the server.

use std::collections::HashMap;

use crate::model::{CategoryRow, Overview, Plan, PlanCategory, Purchase, Tag};
use crate::state::State;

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
