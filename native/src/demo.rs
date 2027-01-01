//! The demo's stand-in for the server. Its months come from Budgy's own model code (budgy-api's
//! scripts/phone-demo.ts); this only carries a purchase from one Category to another, as an answer would.
//! Signed in, totals always come from the server.

use std::collections::HashMap;

use crate::model::{CategoryRow, Overview, Purchase, Tag};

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
