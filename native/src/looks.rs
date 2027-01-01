//! What's read only when it's looked at, on Plan: the Stores behind a Category, and the Plan against one person's
//! months. The server's, and not kept on the phone.

use rune::{Haptic, Tx};

use serde::Deserialize;

use crate::model::{Accounts, CategoryStores, Plan};
use crate::plan::{Edit, Form};
use crate::state::{Page, State, Tab};

#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// A Category's Stores.
    Stores(String),
    /// The Plan with one person's typical months.
    Theirs(String),
    /// What the bank's own Categories mean.
    Names,
    /// Accounts of one person, one kind, or both, and what those come to.
    Held(Only),
}

/// Which Accounts: whose, and of which kind (its group's title). Neither is all of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Only {
    pub person: Option<String>,
    pub kind: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BankNames {
    pub categories: Vec<BankName>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct BankName {
    pub name: String,
    pub purchases: u32,
    /// Of them, in no Category yet.
    pub unsorted: u32,
    pub means: Option<String>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum Seen {
    Stores(CategoryStores),
    Theirs(Plan),
    Names(BankNames),
    Held(Accounts),
}

#[derive(Default)]
pub struct Looks {
    /// Each with the moment it's from, the latest last.
    pub got: Vec<(Look, String, Seen)>,
    pub asked: Option<Look>,
    /// Which couldn't be had, why, and when to ask again.
    pub trouble: Option<(Look, String, f64)>,
    /// Whose months Plan shows; everyone's if none.
    pub who: Option<String>,
    /// The list of people is open.
    pub choosing: bool,
    /// Which Accounts show.
    pub only: Only,
    pub choosing_only: bool,
    /// Every Store and every month, not only the first few.
    pub stores: bool,
    pub months: bool,
    /// Bills that are over with.
    pub done: bool,
}

const KEPT: usize = 8;

impl State {
    fn seen(&self, look: &Look) -> Option<&Seen> {
        self.looks.got.iter().find(|(l, ..)| l == look).map(|(_, _, x)| x)
    }

    pub fn stores_in(&self, name: &str) -> Option<&CategoryStores> {
        match self.seen(&Look::Stores(name.into()))? {
            Seen::Stores(x) => Some(x),
            _ => None,
        }
    }

    pub fn theirs(&self) -> Option<&Plan> {
        match self.seen(&Look::Theirs(self.looks.who.clone()?))? {
            Seen::Theirs(x) => Some(x),
            _ => None,
        }
    }

    pub fn bank_names(&self) -> Option<&[BankName]> {
        match self.seen(&Look::Names)? {
            Seen::Names(x) => Some(&x.categories),
            _ => None,
        }
    }

    /// The Accounts on screen: all of them, or those the filter leaves once they're here.
    pub fn holding(&self) -> Option<&Accounts> {
        if self.looks.only == Only::default() {
            return self.accounts.as_ref();
        }
        match self.seen(&Look::Held(self.looks.only.clone()))? {
            Seen::Held(x) => Some(x),
            _ => None,
        }
    }

    /// Chosen again, it's taken off.
    pub fn hold_only(&mut self, to: impl FnOnce(&mut Only), tx: &mut Tx) {
        to(&mut self.looks.only);
        (self.looks.choosing_only, self.held, self.all_held) = (false, None, false);
        tx.haptic(Haptic::Selection);
        tx.animated();
        self.look(tx);
    }

    pub fn open_names(&mut self, tx: &mut Tx) {
        self.open_page(Page::Names, "", tx);
        self.look(tx);
    }

    pub fn name_form(&mut self, it: &BankName) {
        self.form = Some(Form::Name { it: it.clone(), every: false });
    }

    /// The Category chosen for it, or none.
    pub fn name_goes(&mut self, to: Option<String>, tx: &mut Tx) {
        let Some(Form::Name { it, .. }) = self.form.take() else { return };
        if it.means != to {
            self.edit(Edit::Name { name: it.name, to, was: it.means }, tx);
        }
    }

    pub(crate) fn show_name(&mut self, name: &str, to: Option<&String>) {
        for (_, _, x) in &mut self.looks.got {
            if let Seen::Names(all) = x
                && let Some(x) = all.categories.iter_mut().find(|x| x.name == name)
            {
                x.means = to.cloned();
            }
        }
    }

    /// Why what's being looked at isn't here, if it's Budgy's doing.
    pub fn unseen(&self) -> Option<&str> {
        let now = self.looking_at()?;
        self.looks.trouble.as_ref().filter(|(l, ..)| *l == now).map(|(_, code, _)| code.as_str())
    }

    fn looking_at(&self) -> Option<Look> {
        match self.nav.top() {
            Page::Names => Some(Look::Names),
            Page::Worth => self.only_held(),
            Page::Tabs if self.tab == Tab::Accounts && !self.on_money => self.only_held(),
            Page::Category => Some(Look::Stores(self.looking.clone())),
            Page::Tabs if self.tab == Tab::Plan && !self.on_bills => self.looks.who.clone().map(Look::Theirs),
            _ => None,
        }
    }

    fn only_held(&self) -> Option<Look> {
        (self.looks.only != Only::default()).then(|| Look::Held(self.looks.only.clone()))
    }

    pub(crate) fn next_look(&self, now: f64) -> Option<Look> {
        let look = self.looking_at()?;
        let wait = self.looks.trouble.as_ref().is_some_and(|(l, _, at)| *l == look && now < *at);
        let have = self.looks.got.iter().any(|(l, tag, _)| *l == look && *tag == self.live.tag);
        (self.looks.asked.is_none() && !wait && !have).then_some(look)
    }

    pub(crate) fn saw(&mut self, look: Look, tag: String, x: Seen) {
        let got = &mut self.looks.got;
        got.retain(|(l, ..)| *l != look);
        if got.len() >= KEPT {
            got.remove(0);
        }
        got.push((look, tag, x));
        self.looks.trouble = None;
    }

    /// What's looked at is another: ask for it now.
    pub(crate) fn look(&mut self, tx: &mut Tx) {
        if self.is_live() {
            return self.live_poll(tx);
        }
        if let Some(look) = self.next_look(tx.clock())
            && let Some(x) = crate::demo::seen(&look)
        {
            self.saw(look, String::new(), x);
        }
    }

    pub fn plan_for(&mut self, who: Option<String>, tx: &mut Tx) {
        (self.looks.who, self.looks.choosing) = (who, false);
        tx.haptic(Haptic::Selection);
        tx.animated();
        self.look(tx);
    }

    pub fn open_category(&mut self, name: &str, tx: &mut Tx) {
        (self.looks.stores, self.looks.months) = (false, false);
        self.open_page(Page::Category, name, tx);
        self.look(tx);
    }

    /// Everyone there is, to choose one by.
    pub fn people(&self) -> Vec<String> {
        let mut people: Vec<String> = self.accounts.iter().flat_map(|a| a.owners.clone()).collect();
        for p in self.purchases.items.iter().map(|p| &p.owner) {
            if !people.contains(p) {
                people.push(p.clone());
            }
        }
        people
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_persons_accounts_are_part_of_everyones() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.tab = Tab::Accounts;
        let all = s.holding().unwrap().worth.net;
        let mut sum = 0;
        for who in s.accounts.as_ref().unwrap().owners.clone() {
            s.hold_only(|o| o.person = Some(who.clone()), tx);
            let a = s.holding().unwrap();
            assert!(a.accounts.iter().all(|x| x.is.owner == who));
            assert_eq!(a.time.net.last(), Some(&a.worth.net));
            sum += a.worth.net;
        }
        assert_eq!(sum, all);
        s.hold_only(|o| *o = Only { person: None, kind: Some("Cash".into()) }, tx);
        assert!(s.holding().unwrap().groups.len() == 1);
        s.hold_only(|o| *o = Only::default(), tx);
        assert_eq!(s.holding().unwrap().worth.net, all);
    }

    #[test]
    fn a_persons_months_are_part_of_everyones() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.tab = Tab::Plan;
        let all = s.plan.as_ref().unwrap().spans[0].typical;
        let mut sum = 0;
        for who in ["Sam", "Riley"] {
            s.plan_for(Some(who.into()), tx);
            let p = s.theirs().unwrap();
            assert!(p.targets == s.plan.as_ref().unwrap().targets && p.spans[0].typical < all);
            sum += p.spans[0].typical;
        }
        assert!((sum - all).abs() < 30);
        s.plan_for(None, tx);
        assert!(s.theirs().is_none());
    }

    #[test]
    fn a_banks_category_is_put_somewhere_and_back() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_names(tx);
        let it = s.bank_names().unwrap()[0].clone();
        s.name_form(&it);
        s.name_goes(Some("Shopping".into()), tx);
        assert_eq!(s.bank_names().unwrap()[0].means.as_deref(), Some("Shopping"));
        s.undo_edit(tx);
        assert_eq!(s.bank_names().unwrap()[0], it);
    }

    #[test]
    fn one_here_twice_is_settled_and_the_list_closes_after_the_last() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_page(Page::Twins, "", tx);
        for one in [true, false] {
            let x = s.accounts.as_ref().unwrap().duplicates.as_ref().unwrap()[0].clone();
            s.settle_twin(&x, one, tx);
            assert!(s.edited.is_none());
        }
        assert!(s.accounts.as_ref().unwrap().duplicates.as_ref().unwrap().is_empty() && *s.nav.top() == Page::Tabs);
    }

    #[test]
    fn a_stores_tag_is_set_from_its_category_and_undone() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_category("Groceries", tx);
        let x = s.stores_in("Groceries").unwrap().stores[0].clone();
        let list = s.rules.clone();
        s.open_store(&x, "Groceries");
        s.tag_store(Some(crate::model::Tag::Fluff), tx);
        let r = s.rules.as_ref().unwrap().rules.iter().find(|r| r.store == x.store).unwrap();
        assert!(r.tag == Some(crate::model::Tag::Fluff) && r.category.is_none() && r.source.as_deref() == Some("Groceries"));
        s.undo_rule(tx);
        assert_eq!(s.rules, list);
    }
}
