//! Plan: the Budget's Targets, the Categories themselves, bills and pay. Every change says what the person saw, shows
//! at once, and can be undone exactly. Totals are the server's.

use std::collections::HashMap;

use rune::{Haptic, TextEdit, Tx};
use rune_kit_core::shell::NavigationStack;
use serde::{Deserialize, Serialize};

use crate::accounts::{AccountForm, BalanceForm, Held, MoneyForm};
use crate::demo;
use crate::house::{HouseForm, Setup};
use crate::lens::{LensForm, Named};
use crate::live::Save;
use crate::model::{Accounts, Bill, BillLine, Cadence, Label, Overview, PayCadence, PayLine, PaySchedule, Plan, PlanCategory, Status, Tag, TargetFrom, dollars, month_title, next_month, parse_dollars};
use crate::state::{Page, State, UNDO_FOR};

/// One change to the Plan, and what was there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[allow(clippy::large_enum_variant)]
pub enum Edit {
    /// What a Category's Target is from `month` on; None takes that month's away.
    Target { category: String, month: String, to: Option<i64>, was: Option<i64> },
    /// A Category's Tag and group; `was` None makes it.
    Kind { name: String, tag: Tag, housing: bool, was: Option<(Tag, bool)> },
    Rename { from: String, to: String },
    Hide { name: String, hidden: bool },
    Drop { name: String, tag: Tag, housing: bool },
    /// `to` None deletes it, `was` None makes it.
    Bill { to: Option<Bill>, was: Option<Bill> },
    Pay { to: Option<PaySchedule>, was: Option<PaySchedule> },
    /// Something on Accounts.
    Held(Held),
    /// Filters kept under a name; `to` None forgets them.
    Lens { id: String, to: Option<Named>, was: Option<Named> },
    /// What one of the bank's own Categories means; None is nothing.
    Name { name: String, to: Option<String>, was: Option<String> },
    /// The Household's name, day and people.
    House { to: Setup, was: Setup },
}

impl Edit {
    /// What puts it back.
    pub fn undone(&self) -> Edit {
        match self.clone() {
            Edit::Target { category, month, to, was } => Edit::Target { category, month, to: was, was: to },
            Edit::Kind { name, tag, housing, was: Some((t, h)) } => Edit::Kind { name, tag: t, housing: h, was: Some((tag, housing)) },
            Edit::Kind { name, tag, housing, was: None } => Edit::Drop { name, tag, housing },
            Edit::Drop { name, tag, housing } => Edit::Kind { name, tag, housing, was: None },
            Edit::Rename { from, to } => Edit::Rename { from: to, to: from },
            Edit::Hide { name, hidden } => Edit::Hide { name, hidden: !hidden },
            Edit::Bill { to, was } => Edit::Bill { to: was, was: to },
            Edit::Pay { to, was } => Edit::Pay { to: was, was: to },
            Edit::Held(h) => Edit::Held(h.undone()),
            Edit::Name { name, to, was } => Edit::Name { name, to: was, was: to },
            Edit::House { to, was } => Edit::House { to: was, was: to },
            Edit::Lens { id, to, was } => Edit::Lens { id, to: was, was: to },
        }
    }

    /// Whether the two are about the same thing.
    pub fn with(&self, other: &Edit) -> bool {
        fn bill(e: &Edit) -> Option<&str> {
            match e {
                Edit::Bill { to, was } => to.as_ref().or(was.as_ref()).map(|b| b.id.as_str()),
                Edit::Pay { to, was } => to.as_ref().or(was.as_ref()).map(|p| p.id.as_str()),
                _ => None,
            }
        }
        fn category(e: &Edit) -> Option<&str> {
            match e {
                Edit::Target { category, .. } => Some(category),
                Edit::Kind { name, .. } | Edit::Hide { name, .. } | Edit::Drop { name, .. } => Some(name),
                Edit::Rename { to, .. } => Some(to),
                _ => None,
            }
        }
        if let (Edit::Held(a), Edit::Held(b)) = (self, other) {
            return a.with(b);
        }
        if let (Edit::Lens { id: a, .. }, Edit::Lens { id: b, .. }) = (self, other) {
            return a == b;
        }
        if let (Edit::House { .. }, Edit::House { .. }) = (self, other) {
            return true;
        }
        (bill(self).is_some() && bill(self) == bill(other)) || (category(self).is_some() && category(self) == category(other))
    }

    fn words(&self, today: &str) -> String {
        match self {
            Edit::Target { category, to: Some(x), .. } => format!("{category} is {} a month", dollars(*x, x % 100 != 0)),
            Edit::Target { category, .. } => format!("{category} has no Target"),
            Edit::Kind { name, was: None, .. } => format!("{name} added"),
            Edit::Kind { name, tag, housing, was: Some((t, _)) } => {
                if tag != t { format!("{name} is {}", tag.word()) } else { format!("{name} is in {}", if *housing { "Housing" } else { "Everyday" }) }
            }
            Edit::Rename { from, to } => format!("{from} is now {to}"),
            Edit::Hide { name, hidden } => format!("{name} {}", if *hidden { "hidden" } else { "shown" }),
            Edit::Drop { name, .. } => format!("{name} deleted"),
            Edit::Bill { to: Some(b), was: Some(w) } if b.active != w.active => format!("{} {}", b.name, match (b.active, b.cadence == Cadence::Once && b.anchor.as_str() < today) { (true, true) => "isn't done", (false, true) => "is done", (true, _) => "resumed", _ => "paused" }),
            Edit::Bill { to: Some(b), was } => format!("{} {}", b.name, if was.is_some() { "saved" } else { "added" }),
            Edit::Pay { to: Some(p), was } => format!("{}'s pay {}", p.name, if was.is_some() { "saved" } else { "added" }),
            Edit::Bill { was: Some(b), .. } => format!("{} deleted", b.name),
            Edit::Pay { was: Some(p), .. } => format!("{}'s pay deleted", p.name),
            Edit::Held(h) => h.words(),
            Edit::House { .. } => "Household saved".into(),
            Edit::Name { name, to: Some(c), .. } => format!("{name} goes in {c}"),
            Edit::Name { name, .. } => format!("{name} goes nowhere"),
            Edit::Lens { to: Some(l), .. } => format!("{} kept", l.name),
            Edit::Lens { was, .. } => format!("{} forgotten", was.as_ref().map_or("", |l| &l.name)),
            Edit::Bill { .. } | Edit::Pay { .. } => String::new(),
        }
    }

    /// The Plan as it leaves it, its totals aside.
    fn apply(&self, plan: &mut Plan) {
        let now = plan.month.clone();
        let find = |plan: &mut Plan, name: &str| plan.categories.iter().position(|c| c.name == name);
        match self {
            Edit::Target { category, month, to, .. } => {
                let Some(i) = find(plan, category) else { return };
                let c = &mut plan.categories[i];
                c.targets.retain(|t| t.starts_month != *month);
                if let Some(amount) = to {
                    c.targets.push(TargetFrom { starts_month: month.clone(), amount: *amount });
                    c.targets.sort_by(|a, b| a.starts_month.cmp(&b.starts_month));
                }
                c.target = c.targets.iter().rev().find(|t| t.starts_month <= now).map(|t| t.amount);
            }
            Edit::Kind { name, tag, housing, .. } => match find(plan, name) {
                Some(i) => (plan.categories[i].tag, plan.categories[i].housing) = (*tag, *housing),
                None => plan.categories.push(PlanCategory {
                    name: name.clone(),
                    tag: *tag,
                    housing: *housing,
                    hidden: false,
                    target: None,
                    typical: vec![0; plan.spans.len()],
                    everyday: vec![0; plan.months.len()],
                    all: vec![0; plan.months.len()],
                    targets: vec![],
                    unused: true,
                }),
            },
            Edit::Rename { from, to } => {
                if let Some(i) = find(plan, from) {
                    plan.categories[i].name.clone_from(to);
                }
                for b in plan.bills.iter_mut().filter(|b| b.plan.category == *from) {
                    b.plan.category.clone_from(to);
                }
            }
            Edit::Hide { name, hidden } => {
                if let Some(i) = find(plan, name) {
                    plan.categories[i].hidden = *hidden;
                }
            }
            Edit::Drop { name, .. } => plan.categories.retain(|c| c.name != *name),
            Edit::Bill { to, was } => {
                let id = to.as_ref().or(was.as_ref()).map(|b| b.id.clone()).unwrap_or_default();
                let at = plan.bills.iter().position(|b| b.plan.id == id);
                let Some(b) = to else {
                    plan.bills.retain(|b| b.plan.id != id);
                    return crate::bills::regroup(plan, &id);
                };
                let status = if b.active { Status::Later } else { Status::Paused };
                // A one-off its day has gone by has nothing more due.
                let next = (b.active && (b.cadence != Cadence::Once || b.anchor >= plan.today)).then(|| b.anchor.clone());
                match at {
                    Some(i) => {
                        let line = &mut plan.bills[i];
                        if line.plan.active != b.active || line.plan.anchor != b.anchor {
                            (line.status, line.next) = (status, next);
                        }
                        line.plan = b.clone();
                    }
                    None => plan.bills.push(BillLine { next, plan: b.clone(), status, more: 0, monthly: 0, in_target: b.cadence == Cadence::Monthly, when: String::new(), unpaid: None, paid: vec![] }),
                }
                crate::bills::regroup(plan, &id);
            }
            Edit::Pay { to, was } => {
                let id = to.as_ref().or(was.as_ref()).map(|p| p.id.clone()).unwrap_or_default();
                let Some(p) = to else { return plan.pay.schedules.retain(|s| s.schedule.id != id) };
                match plan.pay.schedules.iter_mut().find(|s| s.schedule.id == id) {
                    Some(s) => s.schedule = p.clone(),
                    None => plan.pay.schedules.push(PayLine { next: p.anchor.clone(), schedule: p.clone(), monthly: 0 }),
                }
            }
            Edit::Held(_) | Edit::Name { .. } | Edit::House { .. } | Edit::Lens { .. } => {}
        }
    }
}

/// What the demo's own sums are made from.
struct Before {
    plan: Option<Plan>,
    accounts: Option<Accounts>,
    views: HashMap<String, Overview>,
}

/// The change just made, for Undo.
pub struct Edited {
    pub words: String,
    edit: Edit,
    /// The demo as it was.
    before: Option<Box<Before>>,
    pub at: f64,
}

/// What's open in a form over the bill's or the pay's own fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Pick {
    #[default]
    None,
    Category,
    Store,
    Day,
}

pub struct BillForm {
    was: Option<Bill>,
    pub now: Bill,
    pub name: TextEdit,
    pub amount: TextEdit,
    pub pick: Pick,
    pub find: TextEdit,
    /// The calendar's month.
    pub month: String,
}

impl BillForm {
    pub fn is_new(&self) -> bool {
        self.was.is_none()
    }
}

pub struct PayForm {
    was: Option<PaySchedule>,
    pub now: PaySchedule,
    pub name: TextEdit,
    pub amount: TextEdit,
    pub pick: Pick,
    pub month: String,
}

impl PayForm {
    pub fn is_new(&self) -> bool {
        self.was.is_none()
    }
}

/// The sheet over Plan, to change something.
#[allow(clippy::large_enum_variant)]
pub enum Form {
    Target { category: String, amount: TextEdit, from: String },
    /// A new Category, or an old one's new name.
    Category { was: Option<String>, name: TextEdit, tag: Tag, housing: bool },
    Bill(Box<BillForm>),
    Pay(Box<PayForm>),
    Balance(Box<BalanceForm>),
    Account(Box<AccountForm>),
    Money(Box<MoneyForm>),
    /// Where net worth is counted from.
    Start { date: String, month: String },
    Label { was: Label, name: TextEdit, color: String },
    House(Box<HouseForm>),
    Lens(Box<LensForm>),
    /// Someone here: hand the Household over (true), or take them out of it.
    Member { id: String, sure: Option<bool> },
    /// The link, once it's made.
    Invite { email: TextEdit, link: Option<String> },
    Invited { id: String },
    Phone { id: String },
    /// A new connection, or with `id` a new token for one.
    Connect { id: Option<String>, name: TextEdit, token: TextEdit },
    Disconnect { id: String },
    Feed { account: String },
    Add(Box<crate::banks::AddForm>),
    /// A file for an Account, and what it would bring.
    File(Box<crate::updates::FileForm>),
    Shortcut(Box<crate::updates::ShortcutForm>),
    /// A Shortcut to stop.
    Unshortcut { id: String },
    /// A new token for an Agent, or one to stop.
    Agent(Box<crate::setup::AgentForm>),
    Unagent { id: String },
    /// Whether to delete an Account, which can't be undone.
    Sure { account: String },
    /// Nor can removing what came with the first import.
    Starting { account: String, n: u32 },
    /// Where what the bank calls something goes.
    Name { it: crate::looks::BankName, every: bool },
}

impl Form {
    /// The day its calendar is on, and the month it shows.
    pub fn day(&mut self) -> Option<(&mut String, &mut String)> {
        match self {
            Form::Bill(b) => Some((&mut b.now.anchor, &mut b.month)),
            Form::Pay(p) => Some((&mut p.now.anchor, &mut p.month)),
            Form::Balance(b) => Some((&mut b.date, &mut b.month)),
            Form::File(x) => Some((&mut x.date, &mut x.month)),
            Form::Start { date, month } => Some((date, month)),
            _ => None,
        }
    }
}

pub(crate) fn typed(cents: i64) -> TextEdit {
    let (sign, size) = (if cents < 0 { "-" } else { "" }, cents.abs());
    let words = if size % 100 == 0 { format!("{sign}{}", size / 100) } else { format!("{sign}{}.{:02}", size / 100, size % 100) };
    TextEdit::new(if cents == 0 { String::new() } else { words })
}

pub(crate) fn new_id(kind: &str) -> String {
    let mut b = [0u8; 6];
    // Two the same would only be refused.
    let _ = getrandom::getrandom(&mut b);
    b.iter().fold(format!("{kind}_"), |s, x| format!("{s}{x:02x}"))
}

impl State {
    pub fn plan_category(&self, name: &str) -> Option<&PlanCategory> {
        self.plan.as_ref()?.categories.iter().find(|c| c.name == name)
    }

    pub fn open_page(&mut self, page: Page, looking: &str, tx: &mut Tx) {
        tx.blur();
        self.looking = looking.into();
        self.picked = None;
        NavigationStack::<Page>::push(&mut self.nav, page, tx);
    }

    /// Makes a change: on screen now, on its way to the server, and undoable.
    pub fn edit(&mut self, edit: Edit, tx: &mut Tx) {
        let before = (!self.is_live()).then(|| Box::new(Before { plan: self.plan.clone(), accounts: self.accounts.clone(), views: self.views.clone() }));
        let words = edit.words(&self.today);
        self.form = None;
        tx.blur();
        self.change_plan(&edit, tx);
        (self.filed, self.ruled) = (None, None);
        self.edited = Some(Edited { words, edit: edit.undone(), before, at: tx.clock() });
        tx.haptic(Haptic::Notify(rune::HapticOutcome::Success));
        tx.wake_at(tx.clock() + UNDO_FOR);
    }

    pub fn undo_edit(&mut self, tx: &mut Tx) {
        let Some(e) = self.edited.take() else { return };
        self.change_plan(&e.edit, tx);
        if let Some(b) = e.before {
            (self.plan, self.accounts, self.views) = (b.plan, b.accounts, b.views);
        }
        tx.haptic(Haptic::Selection);
    }

    fn change_plan(&mut self, edit: &Edit, tx: &mut Tx) {
        let save = Save::Plan(edit.clone());
        self.show(&save);
        self.save(save, tx);
        // Its page goes with it.
        let gone = match edit {
            Edit::Drop { name, .. } => *name == self.looking,
            Edit::Bill { to: None, was: Some(b) } => b.id == self.looking,
            Edit::Held(Held::Account { name, to: None, .. }) => *name == self.looking,
            _ => false,
        };
        if gone && self.nav.can_pop() {
            self.back(tx);
        }
        if !self.is_live() {
            demo::reworth(self, edit);
            if let Some(p) = &mut self.plan {
                demo::replan(p);
            }
            demo::retarget(self);
        }
    }

    /// Puts a change on screen.
    pub(crate) fn show_edit(&mut self, edit: &Edit) {
        if let Edit::Lens { id, to, .. } = edit {
            return self.show_lens(id, to.as_ref());
        }
        if let Edit::House { to, .. } = edit {
            return self.show_house(to);
        }
        if let Edit::Name { name, to, .. } = edit {
            return self.show_name(name, to.as_ref());
        }
        if let (Edit::Held(h), Some(a)) = (edit, &mut self.accounts) {
            return h.apply(a);
        }
        if let Some(p) = &mut self.plan {
            edit.apply(p);
        }
        if let Edit::Kind { name, tag, .. } = edit {
            self.choices.iter_mut().filter(|c| c.name == *name).for_each(|c| c.tag = *tag);
            self.retag(|p| p.category == *name);
            return self.relist();
        }
        let Edit::Rename { from, to } = edit else { return };
        let swap = |n: &mut String| {
            if n == from {
                n.clone_from(to);
            }
        };
        for p in &mut self.purchases.items {
            swap(&mut p.category);
            swap(&mut p.usual);
            p.suggest.iter_mut().for_each(swap);
            p.moved.iter_mut().for_each(swap);
            p.rule.iter_mut().for_each(swap);
        }
        self.choices.iter_mut().for_each(|c| swap(&mut c.name));
        self.rules.iter_mut().flat_map(|r| &mut r.rules).filter_map(|r| r.category.as_mut()).for_each(swap);
        for o in self.views.values_mut() {
            o.categories.iter_mut().chain(&mut o.housing).for_each(|c| swap(&mut c.name));
        }
        self.lens.categories.iter_mut().for_each(swap);
        self.lenses.iter_mut().flatten().flat_map(|l| &mut l.is.lens.categories).for_each(swap);
        swap(&mut self.looking);
        self.relist();
    }

    // ------------------------------------------------------------ Forms

    pub fn target_form(&mut self, category: &str) {
        let Some(c) = self.plan_category(category) else { return };
        let (amount, from) = (typed(c.target.unwrap_or(0)), self.plan.as_ref().map_or(String::new(), |p| p.month.clone()));
        self.form = Some(Form::Target { category: category.into(), amount, from });
    }

    /// The next month, or back as far as the last one.
    pub fn target_from(&mut self, later: bool) {
        let now = self.plan.as_ref().map_or(String::new(), |p| p.month.clone());
        if let Some(Form::Target { from, .. }) = &mut self.form {
            *from = if later { next_month(from, 1) } else if *from >= now { next_month(from, -1) } else { from.clone() };
        }
    }

    pub fn category_form(&mut self, was: Option<&str>) {
        let c = was.and_then(|n| self.plan_category(n));
        let (tag, housing) = c.map_or((Tag::Nice, false), |c| (c.tag, c.housing));
        self.form = Some(Form::Category { was: was.map(Into::into), name: TextEdit::new(was.unwrap_or("")), tag, housing });
    }

    pub fn bill_form(&mut self, start: Option<Bill>) {
        let was = start.clone().filter(|b| !b.id.is_empty());
        let now = Bill { id: was.as_ref().map_or_else(|| new_id("pe"), |b| b.id.clone()), ..start.unwrap_or_else(|| Bill::new(&self.today)) };
        let form = BillForm { name: TextEdit::new(now.name.clone()), amount: typed(now.amount), pick: Pick::None, find: TextEdit::new(""), month: now.anchor.get(..7).unwrap_or("").into(), was, now };
        self.form = Some(Form::Bill(Box::new(form)));
    }

    pub fn pay_form(&mut self, was: Option<PaySchedule>) {
        let now = was.clone().unwrap_or_else(|| PaySchedule { id: new_id("ps"), name: String::new(), amount: 0, cadence: PayCadence::Biweekly, anchor: self.today.clone(), second_day: None });
        let form = PayForm { name: TextEdit::new(now.name.clone()), amount: typed(now.amount), pick: Pick::None, month: now.anchor.get(..7).unwrap_or("").into(), was, now };
        self.form = Some(Form::Pay(Box::new(form)));
    }

    /// What the form's Save would do; None while it can't yet.
    pub fn form_edit(&self) -> Option<Edit> {
        let named = |t: &TextEdit| Some(t.text.trim().to_string()).filter(|n| !n.is_empty() && n.chars().count() <= 60);
        Some(match self.form.as_ref()? {
            form @ (Form::Balance(_) | Form::Account(_) | Form::Money(_) | Form::Start { .. } | Form::Label { .. } | Form::Sure { .. } | Form::Starting { .. }) => Edit::Held(self.held_edit(form)?),
            Form::House(h) => self.house_edit(h)?,
            Form::Lens(l) => self.lens_edit(l)?,
            Form::Connect { .. } | Form::Disconnect { .. } | Form::Feed { .. } | Form::File(_) | Form::Shortcut(_) | Form::Unshortcut { .. } | Form::Agent(_) | Form::Unagent { .. } | Form::Add(_) | Form::Member { .. } | Form::Invite { .. } | Form::Invited { .. } | Form::Phone { .. } | Form::Name { .. } => return None,
            Form::Target { category, amount, from } => {
                let to = if amount.text.trim().is_empty() { None } else { Some(parse_dollars(&amount.text)?) };
                let was = self.plan_category(category)?.targets.iter().find(|t| t.starts_month == *from).map(|t| t.amount);
                if to.is_none() && was.is_none() {
                    return None;
                }
                Edit::Target { category: category.clone(), month: from.clone(), to, was }
            }
            Form::Category { was, name, tag, housing } => {
                let name = named(name)?;
                let taken = |c: &&PlanCategory| c.name.to_lowercase() == name.to_lowercase() && Some(&c.name) != was.as_ref();
                let fixed = ["transfer", "uncategorized"].contains(&name.to_lowercase().as_str());
                if fixed || self.plan.as_ref()?.categories.iter().find(taken).is_some() {
                    return None;
                }
                match was {
                    Some(from) => Edit::Rename { from: from.clone(), to: name },
                    None => Edit::Kind { name, tag: *tag, housing: *housing, was: None },
                }
            }
            Form::Bill(b) => {
                let amount = parse_dollars(&b.amount.text).filter(|a| *a > 0)?;
                Edit::Bill { to: Some(Bill { name: named(&b.name)?, amount, ..b.now.clone() }), was: b.was.clone() }
            }
            Form::Pay(p) => {
                let amount = parse_dollars(&p.amount.text).filter(|a| *a > 0)?;
                let second_day = (p.now.cadence == PayCadence::Semimonthly).then(|| p.now.second_day.unwrap_or(31));
                Edit::Pay { to: Some(PaySchedule { name: named(&p.name)?, amount, second_day, ..p.now.clone() }), was: p.was.clone() }
            }
        })
    }

    pub fn save_form(&mut self, tx: &mut Tx) {
        let Some(edit) = self.form_edit() else { return };
        let same = match &edit {
            // Carried over from an earlier month, it's the same.
            Edit::Target { category, month, to, .. } => {
                let now = self.plan_category(category).and_then(|c| c.targets.iter().rev().find(|t| t.starts_month <= *month));
                to.is_some() && *to == now.map(|t| t.amount)
            }
            Edit::Rename { from, to } => from == to,
            Edit::Bill { to, was } => to == was,
            Edit::Pay { to, was } => to == was,
            Edit::Held(h) => h.same(),
            Edit::House { to, was } => to == was,
            Edit::Lens { to, was, .. } => to == was,
            _ => false,
        };
        if same {
            self.form = None;
            tx.blur();
        } else {
            self.edit(edit, tx);
        }
    }

    pub fn remove_form(&mut self, tx: &mut Tx) {
        if let Some(Form::Pay(p)) = &self.form
            && let Some(was) = p.was.clone()
        {
            self.edit(Edit::Pay { to: None, was: Some(was) }, tx);
        }
    }

    /// A Category's purchases, in Spending, from its page.
    pub fn show_category(&mut self, name: &str, tx: &mut Tx) {
        self.back(tx);
        self.show_only(crate::lens::Lens::category(name), tx);
    }

    /// "From January", or "Now" for this month.
    pub fn from_words(&self, month: &str) -> String {
        if self.plan.as_ref().is_some_and(|p| p.month == month) { "This month on".into() } else { format!("From {}", month_title(month, &self.today)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(s: &State, name: &str) -> Option<i64> {
        s.plan_category(name).unwrap().target
    }

    #[test]
    fn the_demos_own_sums_are_the_servers() {
        let s = State::demo();
        let plan = s.plan.clone().unwrap();
        let mut again = plan.clone();
        demo::replan(&mut again);
        for (a, b) in again.spans.iter().zip(&plan.spans) {
            assert_eq!((a.budget.left, a.budget.spent, a.spends.left), (b.budget.left, b.budget.spent, b.spends.left));
        }
        assert_eq!((again.targets, again.set_aside, again.pay.monthly), (plan.targets, plan.set_aside, plan.pay.monthly));
    }

    #[test]
    fn every_change_shows_and_undo_puts_it_back() {
        let s = State::demo();
        let plan = s.plan.as_ref().unwrap();
        let bill = plan.bills[0].plan.clone();
        let pay = plan.pay.schedules[0].schedule.clone();
        let edits = [
            Edit::Target { category: "Kids".into(), month: plan.month.clone(), to: Some(1), was: None },
            Edit::Kind { name: "Kids".into(), tag: Tag::Fluff, housing: true, was: Some((Tag::Nice, false)) },
            Edit::Kind { name: "Hobbies".into(), tag: Tag::Need, housing: false, was: None },
            Edit::Rename { from: "Kids".into(), to: "Children".into() },
            Edit::Hide { name: "Kids".into(), hidden: true },
            Edit::Bill { to: Some(Bill { active: false, ..bill.clone() }), was: Some(bill.clone()) },
            Edit::Bill { to: None, was: Some(bill) },
            Edit::Pay { to: None, was: Some(pay) },
        ];
        for e in edits {
            let mut s = State::demo();
            let (plan, items, views) = (s.plan.clone(), s.purchases.items.clone(), s.views.clone());
            s.edit(e.clone(), &mut Tx::at(1.0));
            assert_ne!(s.plan, plan, "{e:?}");
            assert_eq!(e.undone().undone(), e);
            s.undo_edit(&mut Tx::at(2.0));
            assert!(s.plan == plan && s.purchases.items == items && s.views == views, "{e:?}");
        }
    }

    #[test]
    fn a_target_can_wait_for_a_later_month() {
        let mut s = State::demo();
        let was = target(&s, "Kids");
        s.target_form("Kids");
        s.target_from(true);
        if let Some(Form::Target { amount, .. }) = &mut s.form {
            *amount = TextEdit::new("1,234.50");
        }
        s.save_form(&mut Tx::at(1.0));
        assert_eq!(target(&s, "Kids"), was, "this month's stays");
        assert_eq!(s.plan_category("Kids").unwrap().targets.last().unwrap(), &TargetFrom { starts_month: "2027-01".into(), amount: 123_450 });
        s.target_form("Kids");
        if let Some(Form::Target { amount, .. }) = &mut s.form {
            *amount = TextEdit::new("99");
        }
        s.save_form(&mut Tx::at(2.0));
        assert_eq!(target(&s, "Kids"), Some(9900));
        assert_eq!(s.this_month().unwrap().categories.iter().find(|c| c.name == "Kids").unwrap().target, Some(9900));
    }

    #[test]
    fn a_form_saves_only_what_makes_sense() {
        let mut s = State::demo();
        let with = |s: &mut State, n: &str| {
            s.category_form(None);
            if let Some(Form::Category { name, .. }) = &mut s.form {
                *name = TextEdit::new(n);
            }
            s.form_edit().is_some()
        };
        assert!(with(&mut s, "Hobbies") && !with(&mut s, " kids ") && !with(&mut s, "  ") && !with(&mut s, "Transfer"));
        s.bill_form(None);
        assert!(s.form_edit().is_none());
        if let Some(Form::Bill(b)) = &mut s.form {
            (b.name, b.amount) = (TextEdit::new("Water"), TextEdit::new("$60"));
        }
        let Some(Edit::Bill { to: Some(b), was: None }) = s.form_edit() else { panic!() };
        assert!(b.amount == 6000 && b.id.len() == 15 && b.id.starts_with("pe_"));
    }
}
