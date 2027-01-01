//! Accounts: what each one is and holds, their labels, where net worth starts, and what Money in is. Changed as the
//! Plan is (`plan::Edit`): at once, saying what the person saw, and undone exactly. Totals are the server's.

use rune::{TextEdit, Tx};
use serde::{Deserialize, Serialize};

use crate::model::{Twin, Account, Accounts, Balance, Fields, Filing, Group, Kind, Label, Point, Use, dollars, parse_balance, parse_dollars};
use crate::plan::{Edit, Form, typed};
use crate::state::{State};

/// A Balance on a day; None is none.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    pub date: String,
    pub to: Option<i64>,
    pub was: Option<i64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Held {
    /// `to` None deletes it, `was` None makes it. Its first Balance, or its last, goes with it.
    Account { name: String, to: Option<Fields>, was: Option<Fields>, balance: Option<Day> },
    Balance { account: String, day: Day },
    /// `on`: the Accounts that have one being deleted, or are given one that's made, and what each is shown as.
    Label { to: Option<Label>, was: Option<Label>, on: Vec<(String, Option<String>)> },
    /// The day net worth is counted from; None lets Budgy choose.
    Start { to: Option<String>, was: Option<String> },
    Money { id: String, store: String, to: Filing, was: Filing },
    /// One purchase here twice: one of them goes, or (`both`) it's two after all. Neither is undone.
    Twins { goes: String, stays: String, store: String, both: bool },
    /// Its purchases from the first bulk import go. Not undone either.
    Starting { account: String, n: u32 },
}

fn back(d: Day) -> Day {
    Day { date: d.date, to: d.was, was: d.to }
}

impl Held {
    pub fn undone(self) -> Held {
        match self {
            Held::Account { name, to, was, balance } => Held::Account { name, to: was, was: to, balance: balance.map(back) },
            Held::Balance { account, day } => Held::Balance { account, day: back(day) },
            Held::Label { to, was, on } => Held::Label { to: was, was: to, on },
            Held::Start { to, was } => Held::Start { to: was, was: to },
            Held::Money { id, store, to, was } => Held::Money { id, store, to: was, was: to },
            x @ (Held::Twins { .. } | Held::Starting { .. }) => x,
        }
    }

    /// Whether the two are about the same thing.
    pub fn with(&self, other: &Held) -> bool {
        fn account(h: &Held) -> Option<&str> {
            match h {
                Held::Account { name, .. } | Held::Balance { account: name, .. } | Held::Starting { account: name, .. } => Some(name),
                _ => None,
            }
        }
        match (self, other) {
            (Held::Money { id: a, .. }, Held::Money { id: b, .. }) => a == b,
            (Held::Twins { goes: a, .. }, Held::Twins { goes: b, .. }) => a == b,
            (Held::Label { .. }, Held::Label { .. }) | (Held::Start { .. }, Held::Start { .. }) => true,
            _ => account(self).is_some() && account(self) == account(other),
        }
    }

    /// It changes nothing.
    pub fn same(&self) -> bool {
        match self {
            Held::Account { to, was, balance, .. } => to == was && balance.is_none(),
            Held::Balance { day, .. } => day.to == day.was,
            Held::Label { to, was, .. } => to == was,
            Held::Start { to, was } => to == was,
            Held::Money { to, was, .. } => to == was,
            Held::Twins { .. } | Held::Starting { .. } => false,
        }
    }

    pub fn words(&self) -> String {
        match self {
            Held::Account { name, to: None, .. } => format!("{name} deleted"),
            Held::Account { name, was: None, .. } => format!("{name} added"),
            Held::Account { name, to: Some(a), was: Some(b), .. } if a.closed != b.closed => format!("{name} {}", if a.closed { "closed" } else { "reopened" }),
            Held::Account { name, .. } => format!("{name} saved"),
            Held::Balance { account, day: Day { to: Some(x), .. } } => format!("{account} is {}", dollars(*x, x % 100 != 0)),
            Held::Balance { .. } => "Balance deleted".into(),
            Held::Label { to: Some(l), was: None, .. } => format!("{} added", l.name),
            Held::Label { to: Some(l), .. } => format!("{} saved", l.name),
            Held::Label { was, .. } => format!("{} deleted", was.as_ref().map_or("", |l| &l.name)),
            Held::Start { .. } => "Net worth starts there now".into(),
            Held::Twins { store, both, .. } => format!("{store}: kept {}", if *both { "both" } else { "one" }),
            Held::Starting { account, .. } => format!("{account}'s first import removed"),
            Held::Money { store, to, was, .. } => match (to.is, &to.category) {
                _ if to.is == was.is && to.category == was.category && to.offset == was.offset => format!("{store}'s note saved"),
                (Use::Income, _) => format!("{store} is income"),
                (Use::Transfer, _) => format!("{store} is a transfer"),
                (Use::Offset, Some(c)) => format!("{} off {c}", dollars(to.offset.unwrap_or(0), true)),
                _ => format!("{store} is to review"),
            },
        }
    }

    /// Accounts as it leaves them, their totals aside.
    pub fn apply(&self, a: &mut Accounts) {
        match self {
            Held::Account { name, to, balance, .. } => {
                let Some(to) = to else {
                    a.accounts.retain(|x| x.name != *name);
                    return regroup(a, false);
                };
                match a.accounts.iter_mut().find(|x| x.name == *name) {
                    Some(x) => x.is = to.clone(),
                    None => a.accounts.push(Account {
                        name: name.clone(),
                        is: to.clone(),
                        balance: None,
                        as_of: None,
                        stale: false,
                        equity: None,
                        purchases: 0,
                        last_purchase: None,
                        starting: 0,
                        months: vec![],
                        balances: vec![],
                    }),
                }
                if let Some(d) = balance {
                    put(a, name, d);
                }
                if !a.owners.contains(&to.owner) {
                    a.owners.push(to.owner.clone());
                }
                regroup(a, false);
            }
            Held::Balance { account, day } => {
                put(a, account, day);
                regroup(a, false);
            }
            Held::Label { to, was, on } => {
                if let Some(w) = was {
                    a.labels.retain(|l| l.name != w.name);
                    for x in a.accounts.iter_mut().filter(|x| x.is.label.as_ref() == Some(&w.name)) {
                        x.is.label = to.as_ref().map(|l| l.name.clone());
                    }
                }
                let Some(l) = to else { return };
                a.labels.push(l.clone());
                a.labels.sort_by(|x, y| x.name.cmp(&y.name));
                if was.is_none() {
                    for (name, shown) in on {
                        if let Some(x) = a.accounts.iter_mut().find(|x| x.name == *name) {
                            (x.is.label, x.is.display_name) = (Some(l.name.clone()), shown.clone());
                        }
                    }
                }
            }
            Held::Start { to, .. } => {
                if let (Some(b), Some(d)) = (&mut a.baseline, to) {
                    (b.date, b.auto) = (d.clone(), false);
                } else if let Some(b) = &mut a.baseline {
                    b.auto = true;
                }
            }
            Held::Twins { goes, .. } => a.duplicates.iter_mut().for_each(|all| all.retain(|x| x.goes.id != *goes)),
            Held::Starting { account, n } => {
                if let Some(x) = a.accounts.iter_mut().find(|x| x.name == *account) {
                    (x.starting, x.purchases) = (0, x.purchases.saturating_sub(*n));
                }
            }
            Held::Money { id, to, .. } => {
                if let Some(m) = a.money_in.items.iter_mut().find(|m| m.id == *id) {
                    m.filing = to.clone();
                }
                a.money_in.to_review = a.money_in.items.iter().filter(|m| m.filing.is == Use::Review).count() as u32;
            }
        }
    }
}

/// One Account's Balance on a day, and what follows from it there.
fn put(a: &mut Accounts, name: &str, d: &Day) {
    let Some(x) = a.accounts.iter_mut().find(|x| x.name == name) else { return };
    x.balances.retain(|b| b.date != d.date);
    if let Some(amount) = d.to {
        x.balances.push(Balance { date: d.date.clone(), amount });
        x.balances.sort_by(|p, q| q.date.cmp(&p.date));
    }
    let last = x.balances.first();
    (x.balance, x.as_of) = (last.map(|b| b.amount), last.map(|b| b.date.clone()));
    x.stale &= last.is_some_and(|b| b.date != d.date);
    let month = d.date.get(..7).unwrap_or("").to_string();
    let value = x.balances.iter().find(|b| b.date.starts_with(&month)).map(|b| b.amount);
    match (x.months.iter().position(|m| m.month == month), value) {
        (Some(i), Some(v)) => x.months[i].value = v,
        (None, Some(value)) => {
            x.months.push(Point { month, value });
            x.months.sort_by(|p, q| p.month.cmp(&q.month));
        }
        // What it was the month before carries on; the server knows.
        (Some(i), None) => drop(x.months.remove(i)),
        (None, None) => {}
    }
}

/// Each Account under its kind, largest first. A group that was there keeps the server's total, unless `sum`.
pub(crate) fn regroup(a: &mut Accounts, sum: bool) {
    let old = std::mem::take(&mut a.groups);
    a.closed = a.accounts.iter().filter(|x| x.is.closed).map(|x| x.name.clone()).collect();
    for title in ["Cash", "Credit cards", "Investments", "Retirement", "Education", "Home & property", "Loans", "Other"] {
        let mut own: Vec<&Account> = a.accounts.iter().filter(|x| !x.is.closed && x.is.kind.group() == title).collect();
        own.sort_by(|x, y| y.balance.unwrap_or(0).cmp(&x.balance.unwrap_or(0)).then_with(|| x.name.cmp(&y.name)));
        if own.is_empty() {
            continue;
        }
        let had = old.iter().find(|g| g.title == title);
        let all = own.iter().filter_map(|x| x.balance).sum();
        a.groups.push(Group {
            title: title.into(),
            debt: own[0].is.kind.debt(),
            total: had.filter(|_| !sum).map_or(all, |g| g.total),
            equity: had.and_then(|g| g.equity),
            accounts: own.iter().map(|x| x.name.clone()).collect(),
        });
    }
}

// ------------------------------------------------------------ Forms

pub struct BalanceForm {
    pub account: String,
    pub kind: Kind,
    pub date: String,
    pub amount: TextEdit,
    /// One already there is being put right: its day stays.
    pub old: bool,
    /// The calendar is open.
    pub picking: bool,
    pub month: String,
}

/// What's open over an Account's own fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Part {
    #[default]
    None,
    Kind,
    Owner,
    Against,
    Label,
}

pub struct AccountForm {
    was: Option<(String, Fields)>,
    pub now: Fields,
    pub name: TextEdit,
    pub shown: TextEdit,
    pub institution: TextEdit,
    /// A new one's first Balance.
    pub amount: TextEdit,
    pub part: Part,
    /// A new person or label.
    pub typed: TextEdit,
    pub color: String,
}

impl AccountForm {
    pub fn is_new(&self) -> bool {
        self.was.is_none()
    }

    pub fn title(&self) -> String {
        self.was.as_ref().map_or("New Account".into(), |w| w.0.clone())
    }
}

pub struct MoneyForm {
    pub id: String,
    was: Filing,
    pub to: Filing,
    pub amount: TextEdit,
    pub note: TextEdit,
    /// Only to say what it comes off: choosing that is the whole of it.
    pub quick: bool,
}

pub const COLORS: [&str; 10] = ["teal", "blue", "violet", "pink", "red", "orange", "amber", "green", "sky", "slate"];

/// "529" for "Theo 529" once its label is Theo.
fn short(name: &str, label: &str) -> Option<String> {
    let rest = name.get(label.len()..).filter(|_| name.to_lowercase().starts_with(&label.to_lowercase()))?;
    let rest = rest.strip_prefix("'s").or_else(|| rest.strip_prefix("’s")).unwrap_or(rest);
    rest.strip_prefix(' ').map(|r| r.trim().to_string()).filter(|r| !r.is_empty())
}

fn said(t: &TextEdit) -> Option<String> {
    Some(t.text.trim().to_string()).filter(|n| !n.is_empty())
}

impl State {
    pub fn account(&self, name: &str) -> Option<&Account> {
        self.accounts.as_ref()?.accounts.iter().find(|a| a.name == name)
    }

    pub fn balance_form(&mut self, account: &str, old: Option<Balance>) {
        let Some(a) = self.account(account) else { return };
        let today = self.accounts.as_ref().map_or(String::new(), |a| a.today.clone());
        let (kind, date) = (a.is.kind, old.as_ref().map_or(today, |b| b.date.clone()));
        let amount = old.as_ref().map_or(TextEdit::new(""), |b| if b.amount == 0 { TextEdit::new("0") } else { typed(b.amount) });
        let month = date.get(..7).unwrap_or("").into();
        self.form = Some(Form::Balance(Box::new(BalanceForm { account: account.into(), kind, date, amount, old: old.is_some(), picking: false, month })));
    }

    pub fn account_form(&mut self, name: Option<&str>) {
        let was = name.and_then(|n| self.account(n)).map(|a| (a.name.clone(), a.is.clone()));
        let now = was.as_ref().map_or_else(Fields::new, |w| w.1.clone());
        let used: Vec<String> = self.accounts.iter().flat_map(|a| &a.labels).map(|l| l.color.clone()).collect();
        self.form = Some(Form::Account(Box::new(AccountForm {
            name: TextEdit::new(""),
            shown: TextEdit::new(now.display_name.clone().unwrap_or_default()),
            institution: TextEdit::new(now.institution.clone().unwrap_or_default()),
            amount: TextEdit::new(""),
            part: Part::None,
            typed: TextEdit::new(""),
            color: COLORS.iter().find(|c| !used.iter().any(|u| u == *c)).unwrap_or(&"teal").to_string(),
            was,
            now,
        })));
    }

    pub fn money_form(&mut self, id: &str, quick: bool) {
        let Some(m) = self.accounts.as_ref().and_then(|a| a.money_in.items.iter().find(|m| m.id == id)) else { return };
        let mut to = m.filing.clone();
        if quick {
            to.is = Use::Offset;
        }
        let form = MoneyForm { id: id.into(), was: m.filing.clone(), to, amount: typed(m.filing.offset.unwrap_or(m.amount)), note: TextEdit::new(m.filing.note.clone().unwrap_or_default()), quick };
        self.form = Some(Form::Money(Box::new(form)));
    }

    pub fn start_form(&mut self) {
        let Some(b) = self.accounts.as_ref().and_then(|a| a.baseline.as_ref()) else { return };
        self.form = Some(Form::Start { month: b.date.get(..7).unwrap_or("").into(), date: b.date.clone() });
    }

    pub fn auto_start(&mut self, tx: &mut Tx) {
        let Some(was) = self.accounts.as_ref().and_then(|a| a.baseline.as_ref()).map(|b| b.date.clone()) else { return };
        self.edit(Edit::Held(Held::Start { to: None, was: Some(was) }), tx);
    }

    /// A label chosen for the Account being changed; its name gets short to match.
    pub fn choose_label(&mut self, label: Option<String>) {
        let Some(Form::Account(f)) = &mut self.form else { return };
        let name = f.was.as_ref().map_or(f.name.text.trim().to_string(), |w| w.0.clone());
        if let Some(s) = label.as_ref().filter(|_| f.shown.text.trim().is_empty()).and_then(|l| short(&name, l)) {
            f.shown = TextEdit::new(s);
        }
        (f.now.label, f.part, f.typed) = (label, Part::None, TextEdit::new(""));
    }

    /// The label typed in an Account's form, made and given to it.
    pub fn make_label(&mut self, tx: &mut Tx) {
        let Some(Form::Account(f)) = &self.form else { return };
        let Some(name) = said(&f.typed).filter(|n| n.chars().count() <= 30) else { return };
        let have = self.accounts.iter().flat_map(|a| &a.labels).find(|l| l.name.to_lowercase() == name.to_lowercase()).map(|l| l.name.clone());
        if have.is_none() {
            let to = Label { name: name.clone(), color: f.color.clone() };
            // Made by itself, so the form stays open under it.
            let form = self.form.take();
            self.edit(Edit::Held(Held::Label { to: Some(to), was: None, on: vec![] }), tx);
            self.form = form;
        }
        self.choose_label(Some(have.unwrap_or(name)));
        tx.blur();
    }

    /// What the form's Save would do.
    pub(crate) fn held_edit(&self, form: &Form) -> Option<Held> {
        Some(match form {
            Form::Balance(b) => {
                let to = parse_balance(&b.amount.text)?;
                Held::Balance { account: b.account.clone(), day: Day { was: self.account(&b.account)?.on(&b.date), date: b.date.clone(), to: Some(to) } }
            }
            Form::Account(f) => {
                let mut to = Fields { institution: said(&f.institution), display_name: said(&f.shown), ..f.now.clone() };
                if to.kind != Kind::Loan {
                    to.secured_by = None;
                }
                let all = &self.accounts.as_ref()?.accounts;
                match &f.was {
                    Some((name, was)) => Held::Account { name: name.clone(), to: Some(to), was: Some(was.clone()), balance: None },
                    None => {
                        let name = said(&f.name).filter(|n| !all.iter().any(|a| a.name.to_lowercase() == n.to_lowercase()))?;
                        let amount = if f.amount.text.trim().is_empty() { None } else { Some(parse_balance(&f.amount.text)?) };
                        let today = self.accounts.as_ref()?.today.clone();
                        Held::Account { name, to: Some(to), was: None, balance: amount.map(|x| Day { date: today, to: Some(x), was: None }) }
                    }
                }
            }
            Form::Money(f) => {
                let m = self.accounts.as_ref()?.money_in.items.iter().find(|m| m.id == f.id)?;
                let mut to = Filing { note: said(&f.note), ..f.to.clone() };
                if to.is == Use::Offset {
                    to.category.as_ref()?;
                    to.offset = Some(parse_dollars(&f.amount.text).filter(|x| (1..=m.amount).contains(x))?);
                } else {
                    (to.category, to.offset) = (None, None);
                }
                Held::Money { id: f.id.clone(), store: m.store.clone(), to, was: f.was.clone() }
            }
            Form::Start { date, .. } => {
                let b = self.accounts.as_ref()?.baseline.as_ref()?;
                Held::Start { to: Some(date.clone()), was: (!b.auto).then(|| b.date.clone()) }
            }
            Form::Label { was, name, color } => {
                let name = said(name)?;
                let taken = self.accounts.as_ref()?.labels.iter().any(|l| l.name != was.name && l.name.to_lowercase() == name.to_lowercase());
                if taken {
                    return None;
                }
                Held::Label { to: Some(Label { name, color: color.clone() }), was: Some(was.clone()), on: vec![] }
            }
            Form::Starting { account, n } => Held::Starting { account: account.clone(), n: *n },
            Form::Sure { account } => {
                let a = self.account(account)?;
                let last = a.balances.first().map(|b| Day { date: b.date.clone(), to: None, was: Some(b.amount) });
                Held::Account { name: a.name.clone(), to: None, was: Some(a.is.clone()), balance: last }
            }
            _ => return None,
        })
    }

    /// Close an Account, at zero from today, or open it again.
    pub fn close_account(&mut self, name: &str, tx: &mut Tx) {
        let today = self.accounts.as_ref().map_or(String::new(), |a| a.today.clone());
        let Some(a) = self.account(name) else { return };
        let closed = !a.is.closed;
        let day = Day { was: a.on(&today), date: today, to: Some(0) };
        let balance = (closed && a.balance.is_some() && day.was != day.to).then_some(day);
        let held = Held::Account { name: a.name.clone(), to: Some(Fields { closed, ..a.is.clone() }), was: Some(a.is.clone()), balance };
        self.edit(Edit::Held(held), tx);
    }

    /// For good: its Balances go with it, so there's no Undo to offer.
    pub fn delete_account(&mut self, tx: &mut Tx) {
        if let Some(edit) = self.form_edit() {
            self.edit(edit, tx);
            self.edited = None;
        }
    }

    /// One of the two goes, or both stay. There's no undoing it, so nothing offers to.
    pub fn settle_twin(&mut self, x: &Twin, one: bool, tx: &mut Tx) {
        let held = Held::Twins { goes: x.goes.id.clone(), stays: x.stays.id.clone(), store: x.stays.store.clone(), both: !one };
        self.edit(Edit::Held(held), tx);
        self.edited = None;
        tx.animated();
        let left = self.accounts.as_ref().and_then(|a| a.duplicates.as_ref()).map_or(0, Vec::len);
        if left == 0 && *self.nav.top() == crate::state::Page::Twins {
            self.back(tx);
        }
    }

    /// One kind of Account, over what net worth is made of.
    pub fn open_kind(&mut self, title: &str, tx: &mut Tx) {
        self.kind = Some(title.into());
        tx.haptic(rune::Haptic::Selection);
        tx.animated();
    }

    pub fn delete_balance(&mut self, tx: &mut Tx) {
        let Some(Form::Balance(b)) = &self.form else { return };
        let day = Day { date: b.date.clone(), to: None, was: self.account(&b.account).and_then(|a| a.on(&b.date)) };
        self.edit(Edit::Held(Held::Balance { account: b.account.clone(), day }), tx);
    }

    pub fn delete_label(&mut self, tx: &mut Tx) {
        let Some(Form::Label { was, .. }) = &self.form else { return };
        let all = self.accounts.iter().flat_map(|a| &a.accounts);
        let on = all.filter(|a| a.is.label.as_ref() == Some(&was.name)).map(|a| (a.name.clone(), a.is.display_name.clone())).collect();
        self.edit(Edit::Held(Held::Label { to: None, was: Some(was.clone()), on }), tx);
    }

    /// Say what one Money in is, without opening it.
    pub fn file_money(&mut self, id: &str, is: Use, tx: &mut Tx) {
        let Some(m) = self.accounts.as_ref().and_then(|a| a.money_in.items.iter().find(|m| m.id == id)) else { return };
        let to = Filing { is, category: None, offset: None, note: m.filing.note.clone() };
        self.edit(Edit::Held(Held::Money { id: id.into(), store: m.store.clone(), to, was: m.filing.clone() }), tx);
    }

    /// An Account's purchases, in Spending, from its page.
    pub fn show_account(&mut self, name: &str, tx: &mut Tx) {
        self.back(tx);
        self.show_only(crate::lens::Lens::account(name), tx);
    }

    /// Its purchases that are in no Category yet.
    pub fn show_new(&mut self, name: &str, tx: &mut Tx) {
        self.back(tx);
        let mut lens = crate::lens::Lens::account(name);
        lens.toggle(crate::lens::Filter::Flag(crate::lens::Flag::Uncategorized));
        self.show_only(lens, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn the_demos_own_sums_are_the_servers() {
        let s = State::demo();
        let a = s.accounts.clone().unwrap();
        let mut again = State::demo();
        demo::reworth(&mut again, &Edit::Held(Held::Start { to: None, was: None }));
        assert_eq!(again.accounts, s.accounts);
        assert_eq!(a.time.net.last().unwrap() - a.time.net[0], a.baseline.unwrap().change);
        assert!(a.groups.iter().all(|g| g.accounts.iter().all(|n| s.account(n).unwrap().is.kind.group() == g.title)));
    }

    #[test]
    fn every_change_shows_and_undo_puts_it_back() {
        let s = State::demo();
        let a = s.account("Theo 529").unwrap().clone();
        let theo = s.accounts.as_ref().unwrap().labels[0].clone();
        let m = s.accounts.as_ref().unwrap().money_in.items.iter().find(|m| m.filing.is == Use::Review).unwrap().clone();
        let day = Day { date: "2026-12-18".into(), to: Some(1), was: None };
        let to = Filing { is: Use::Offset, category: Some("Kids".into()), offset: Some(1000), note: None };
        for h in [
            Held::Account { name: a.name.clone(), to: Some(Fields { closed: true, ..a.is.clone() }), was: Some(a.is.clone()), balance: Some(Day { to: Some(0), ..day.clone() }) },
            Held::Account { name: "Jar".into(), to: Some(Fields::new()), was: None, balance: Some(day.clone()) },
            Held::Balance { account: a.name.clone(), day },
            Held::Label { to: None, was: Some(theo.clone()), on: vec![(a.name.clone(), a.is.display_name.clone())] },
            Held::Label { to: Some(Label { name: "Kid".into(), ..theo.clone() }), was: Some(theo), on: vec![] },
            Held::Start { to: Some("2026-06-01".into()), was: None },
            Held::Money { id: m.id.clone(), store: m.store.clone(), to, was: m.filing.clone() },
        ] {
            let mut s = State::demo();
            let (was, views) = (s.accounts.clone(), s.views.clone());
            s.edit(Edit::Held(h.clone()), &mut Tx::at(1.0));
            assert_ne!(s.accounts, was, "{h:?}");
            assert_eq!(h.clone().undone().undone(), h);
            // As a signed-in phone does it, without the demo's own copy; only Start's day is the server's to give back.
            let mut live = s.accounts.clone().unwrap();
            h.clone().undone().apply(&mut live);
            if !matches!(h, Held::Start { .. }) {
                for a in &live.accounts {
                    let b = was.as_ref().unwrap().accounts.iter().find(|b| b.name == a.name);
                    assert_eq!(b.map(|b| (&b.is, b.balance, &b.balances)), Some((&a.is, a.balance, &a.balances)), "{h:?}");
                }
                assert_eq!((live.labels, live.money_in.items), (was.as_ref().unwrap().labels.clone(), was.as_ref().unwrap().money_in.items.clone()), "{h:?}");
            }
            s.undo_edit(&mut Tx::at(2.0));
            assert!(s.accounts == was && s.views == views, "{h:?}");
        }
    }

    #[test]
    fn what_pays_us_back_comes_off_its_category() {
        let mut s = State::demo();
        let spent = |s: &State| s.this_month().unwrap().categories.iter().find(|c| c.name == "Kids").unwrap().spent;
        let (before, id) = (spent(&s), s.accounts.as_ref().unwrap().money_in.items.iter().find(|m| m.filing.is == Use::Review).unwrap().id.clone());
        s.money_form(&id, true);
        assert!(s.form_edit().is_none(), "not before its Category");
        if let Some(Form::Money(m)) = &mut s.form {
            (m.to.category, m.amount) = (Some("Kids".into()), TextEdit::new("10"));
        }
        s.save_form(&mut Tx::at(1.0));
        assert_eq!(spent(&s), before - 1000);
        assert!(s.form.is_none() && s.accounts.as_ref().unwrap().money_in.to_review == 1);
    }

    #[test]
    fn a_label_is_made_and_given_without_losing_whats_typed() {
        let mut s = State::demo();
        s.account_form(Some("Rainy Day"));
        if let Some(Form::Account(f)) = &mut s.form {
            (f.typed, f.institution) = (TextEdit::new("Rainy"), TextEdit::new("New Bank"));
        }
        s.make_label(&mut Tx::at(1.0));
        s.save_form(&mut Tx::at(2.0));
        let a = s.account("Rainy Day").unwrap();
        assert_eq!((a.is.label.as_deref(), a.shown(), a.is.institution.as_deref()), (Some("Rainy"), "Day", Some("New Bank")));
        assert!(s.accounts.as_ref().unwrap().labels.iter().any(|l| l.name == "Rainy" && l.color != "teal"));
    }
}
