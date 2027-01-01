//! Bills by how often they're paid, and by date. The grouping is the server's (`src/lib/model/billGroups.ts`); this
//! does the same to a change made here, until the server's own answer is in.

use rune::{Haptic, Tx};

use crate::model::{Bill, BillGroup, BillGroups, BillLine, BillMonth, Cadence, DueDate, Plan, Unpaid, month_shape, next_month};
use crate::plan::Edit;
use crate::state::State;

/// Short names, January first.
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// The days it falls on, in order: in a month "21", in a year "02-05".
fn days(b: &Bill) -> Vec<String> {
    match b.cadence.months() {
        0 => vec![b.anchor.clone()],
        1 => vec![b.anchor.get(8..).unwrap_or("").into()],
        step => {
            let mut all: Vec<String> = (0..12 / step).map(|i| on_day(&next_month(b.anchor.get(..7).unwrap_or(""), i * step), &b.anchor)[5..].to_string()).collect();
            all.sort();
            all
        }
    }
}

/// The anchor's day in another month, or that month's last if it's shorter.
fn on_day(month: &str, anchor: &str) -> String {
    let day: u32 = anchor.get(8..).and_then(|d| d.parse().ok()).unwrap_or(1);
    format!("{month}-{:02}", day.min(month_shape(month).1))
}

fn a_month(b: &Bill) -> i64 {
    match b.cadence.months() {
        0 => 0,
        step => (b.amount as f64 / step as f64).round() as i64,
    }
}

pub fn groups(lines: &[BillLine], today: &str) -> BillGroups {
    let all: Vec<&BillLine> = lines.iter().filter(|b| !b.done(today)).collect();
    let mut done: Vec<&Bill> = lines.iter().filter(|b| b.done(today)).map(|b| &b.plan).collect();
    done.sort_by(|a, b| b.anchor.cmp(&a.anchor));
    let on = || all.iter().map(|b| &b.plan).filter(|b| b.active);
    let groups = Cadence::ALL
        .into_iter()
        .filter_map(|cadence| {
            let mut mine: Vec<(&Bill, String)> = all.iter().map(|b| &b.plan).filter(|b| b.cadence == cadence).map(|b| (b, days(b).swap_remove(0))).collect();
            mine.sort_by(|(a, x), (b, y)| b.active.cmp(&a.active).then_with(|| x.cmp(y)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            let active = || mine.iter().map(|m| m.0).filter(|b| b.active);
            (!mine.is_empty()).then(|| BillGroup { cadence, total: active().map(|b| b.amount).sum(), monthly: active().map(a_month).sum(), plans: mine.iter().map(|m| m.0.id.clone()).collect() })
        })
        .collect();
    BillGroups { monthly: on().map(a_month).sum(), yearly: on().filter(|b| b.cadence.months() > 0).map(|b| b.amount * 12 / b.cadence.months()).sum(), groups, done: Some(done.into_iter().map(|b| b.id.clone()).collect()) }
}

fn ordinal(n: u32) -> String {
    let end = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{n}{end}")
}

/// When it's paid, as suits how often: "21st", "Feb 5", "Feb 5 · Aug 5".
pub fn when(b: &Bill, today: &str) -> String {
    let part = |d: &str, r: std::ops::Range<usize>| d.get(r).and_then(|x| x.parse::<usize>().ok()).unwrap_or(1);
    let month = |d: &str| MONTHS[(part(d, 0..2) - 1).min(11)];
    let named = |d: &str| format!("{} {}", month(d), part(d, 3..5));
    let (all, day) = (days(b), part(&b.anchor, 8..10) as u32);
    match b.cadence {
        Cadence::Once => crate::model::day(&b.anchor, today),
        Cadence::Monthly if day == 31 => "Last day".into(),
        Cadence::Monthly => ordinal(day),
        Cadence::Quarterly => format!("{}, {}", all.iter().map(|d| month(d)).collect::<Vec<_>>().join(" "), ordinal(day)),
        _ => all.iter().map(|d| named(d)).collect::<Vec<_>>().join(" · "),
    }
}

/// What's still to be paid of a bill, in the months there are, as it is now; None when it's gone.
fn place(months: &mut [BillMonth], id: &str, now: Option<&Bill>, often: impl Fn(&str) -> bool, name: impl Fn(&str) -> String, today: &str) {
    for m in months {
        m.bills.retain(|d| d.plan != id || (now.is_some() && (d.paid.is_some() || d.due.as_str() < today)));
        if let Some(b) = now.filter(|b| b.active) {
            let apart = |a: &str| a.get(..4).and_then(|y| y.parse::<i64>().ok()).unwrap_or(0) * 12 + a.get(5..7).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            let gap = apart(&m.month) - apart(&b.anchor);
            let here = match b.cadence.months() {
                0 => gap == 0,
                step => gap % step == 0,
            };
            let due = on_day(&m.month, &b.anchor);
            if here && due.as_str() >= today && !m.bills.iter().any(|d| d.plan == id && d.due == due) {
                m.bills.push(DueDate { plan: id.into(), due, amount: b.amount, paid: None });
            }
        }
        m.bills.sort_by_cached_key(|d| (d.due.clone(), name(&d.plan).to_lowercase()));
        let sum = |x: bool| m.bills.iter().filter(|d| often(&d.plan) == x).map(|d| d.amount).sum();
        (m.monthly, m.rest) = (sum(true), sum(false));
    }
}

/// Bills as a change to one leaves them.
pub fn regroup(p: &mut Plan, id: &str) {
    let today = p.today.clone();
    p.by_cadence = Some(groups(&p.bills, &today));
    for b in p.bills.iter_mut().filter(|b| b.plan.id == id) {
        b.when = when(&b.plan, &today);
        b.unpaid = None;
    }
    let bills = &p.bills;
    let find = |id: &str| bills.iter().map(|b| &b.plan).find(|b| b.id == id);
    place(&mut p.by_month, id, find(id), |x| find(x).is_some_and(|b| b.cadence == Cadence::Monthly), |x| find(x).map_or(String::new(), |b| b.name.clone()), &today);
}

impl State {
    /// By how often, or by date.
    pub fn turn_bills(&mut self, tx: &mut Tx) {
        self.by_date = !self.by_date;
        (self.picked, self.looks.months) = (None, false);
        tx.haptic(Haptic::Selection);
        let on = self.by_date;
        if self.is_live() && !cfg!(test) {
            std::thread::spawn(move || crate::store::keep_flag("bills-by-date", on));
        }
    }

    /// The purchase that looks like a bill's payment is: from now on the bill knows it by that name.
    pub fn paid_by(&mut self, id: &str, tx: &mut Tx) {
        let Some(b) = self.plan.as_ref().and_then(|p| p.bills.iter().find(|b| b.plan.id == id)).cloned() else { return };
        let Some(Unpaid::Maybe { charge }) = b.unpaid else { return };
        let was = b.plan.clone();
        let mut to = was.clone();
        if was.store.as_ref() != Some(&charge.store) {
            to.store = Some(charge.store.clone());
        }
        if charge.category == crate::demo::UNSORTED {
            // It had no Category: it takes the bill's.
            self.move_one(&charge.id, &was.category, tx);
        } else {
            to.category = charge.category;
        }
        if to != was {
            self.edit(Edit::Bill { to: Some(to), was: Some(was) }, tx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_here_as_on_the_server() {
        let p = State::demo().plan.unwrap();
        assert_eq!(groups(&p.bills, &p.today), p.by_cadence.clone().unwrap());
        for b in &p.bills {
            assert_eq!(when(&b.plan, &p.today), b.when, "{}", b.plan.name);
            let mut again = p.clone();
            regroup(&mut again, &b.plan.id);
            assert_eq!(again.by_month, p.by_month, "{}", b.plan.name);
        }
    }

    #[test]
    fn a_one_off_is_done_when_someone_says_so_and_undo_brings_it_back() {
        let mut s = State::demo();
        let once = |s: &State| {
            let g = s.plan.as_ref().unwrap().by_cadence.clone().unwrap();
            (g.groups.iter().find(|g| g.cadence == Cadence::Once).unwrap().clone(), g.done.unwrap())
        };
        let sweep = s.plan.as_ref().unwrap().bills.iter().find(|b| b.plan.name == "Chimney sweep").unwrap().plan.clone();
        let (before, done) = once(&s);
        assert!(before.plans.contains(&sweep.id) && done.len() == 2);
        s.edit(Edit::Bill { to: Some(Bill { active: false, ..sweep.clone() }), was: Some(sweep.clone()) }, &mut Tx::at(1.0));
        let (now, over) = once(&s);
        assert!(!now.plans.contains(&sweep.id) && now.total == before.total - sweep.amount && over.contains(&sweep.id));
        assert_eq!(s.edited.as_ref().unwrap().words, "Chimney sweep is done");
        s.undo_edit(&mut Tx::at(2.0));
        assert_eq!(once(&s), (before, done));
    }

    #[test]
    fn a_bill_moved_or_gone_is_so_in_every_month() {
        let p = State::demo().plan.unwrap();
        let mut now = p.clone();
        let b = now.bills.iter_mut().find(|b| b.plan.cadence == Cadence::Semiannual).unwrap();
        (b.plan.cadence, b.plan.anchor) = (Cadence::Annual, "2027-05-31".into());
        let id = b.plan.id.clone();
        regroup(&mut now, &id);
        let its = |p: &Plan| p.by_month.iter().flat_map(|m| &m.bills).filter(|d| d.plan == id).map(|d| d.due.clone()).collect::<Vec<_>>();
        assert_eq!(its(&now), ["2027-05-31"]);
        now.bills.retain(|b| b.plan.id != id);
        regroup(&mut now, &id);
        assert!(its(&now).is_empty());
        assert!(now.by_cadence.unwrap().monthly < p.by_cadence.unwrap().monthly);
    }

    #[test]
    fn a_payment_under_another_name_is_taken() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        let b = s.plan.as_ref().unwrap().bills.iter().find(|b| matches!(b.unpaid, Some(Unpaid::Maybe { .. }))).unwrap().clone();
        let Some(Unpaid::Maybe { charge }) = b.unpaid else { unreachable!() };
        s.paid_by(&b.plan.id, tx);
        assert_eq!(s.purchase(&charge.id).unwrap().category, b.plan.category);
    }
}
