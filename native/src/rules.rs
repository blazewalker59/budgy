//! Rules: where a Store always goes. Made, changed and removed here; a tap on a purchase never makes one by itself.

use rune::{Haptic, HapticOutcome, TextEdit, Tx};
use rune_kit_core::shell::NavigationStack;

use crate::demo;
use crate::live::Save;
use crate::model::{Purchase, Rule, Rules, Suggested};
use crate::state::{Page, State, Tab, UNDO_FOR};

/// The sheet over Rules: a rule there is, or one being made.
pub struct Editing {
    /// None while a new one's Store is being chosen.
    pub store: Option<String>,
    pub rule: Option<Rule>,
    pub find: TextEdit,
    pub every: bool,
    /// Where its purchases are now, when it's no rule that says so.
    pub now: Option<String>,
}

/// A rule just changed, and what Undo puts back.
pub struct Ruled {
    pub words: String,
    before: Option<Rule>,
    after: Rule,
    rows: Vec<Purchase>,
    list: Option<Rules>,
    pub at: f64,
}

fn same(a: &Rule, store: &str, source: Option<&str>) -> bool {
    a.store.eq_ignore_ascii_case(store) && a.source.as_deref() == source
}

impl State {
    pub fn open_rules(&mut self, tx: &mut Tx) {
        tx.blur();
        NavigationStack::<Page>::push(&mut self.nav, Page::Rules, tx);
    }

    pub fn back(&mut self, tx: &mut Tx) {
        // One kind of Account is over the rest of net worth.
        if *self.nav.top() == Page::Worth && self.kind.take().is_some() {
            self.held = None;
            return tx.animated();
        }
        NavigationStack::<Page>::pop(&mut self.nav, tx);
    }

    pub fn open_rule(&mut self, rule: Rule) {
        self.editing = Some(Editing { store: Some(rule.store.clone()), rule: Some(rule), find: TextEdit::new(""), every: false, now: None });
    }

    pub fn new_rule(&mut self) {
        self.editing = Some(Editing { store: None, rule: None, find: TextEdit::new(""), every: false, now: None });
    }

    /// Stores with no rule yet, the busiest first, whose name has what's typed.
    pub fn stores_to_rule(&self) -> Vec<(String, usize)> {
        let typed = self.editing.as_ref().map_or(String::new(), |e| e.find.text.trim().to_lowercase());
        let mut by = std::collections::HashMap::<String, (String, usize)>::new();
        for p in self.purchases.items.iter().filter(|p| p.rule.is_none()) {
            let key = p.store.to_lowercase();
            if key.contains(&typed) {
                by.entry(key).or_insert_with(|| (p.store.clone(), 0)).1 += 1;
            }
        }
        let mut all: Vec<(String, usize)> = by.into_values().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        all
    }

    /// The Categories to offer for a Store, likeliest first.
    pub fn suggested_for(&self, store: &str) -> Vec<String> {
        let its: Vec<&Purchase> = self.purchases.items.iter().filter(|p| p.store.eq_ignore_ascii_case(store)).collect();
        let Some(p) = its.first() else { return self.choices.iter().take(6).map(|c| c.name.clone()).collect() };
        // Where it goes now is the first guess for where it always should.
        let now = Some(p.category.clone()).filter(|c| c != demo::UNSORTED);
        now.into_iter().chain(p.suggest.iter().cloned()).take(6).collect()
    }

    /// The Category tapped in the sheet.
    pub fn choose_rule(&mut self, category: &str, tx: &mut Tx) {
        let Some(e) = self.editing.take() else { return };
        let Some(store) = e.store else { return };
        if e.now.as_deref() == Some(category) || e.rule.as_ref().is_some_and(|r| r.category.as_deref() == Some(category)) {
            return;
        }
        let (source, tag) = e.rule.as_ref().map_or((None, None), |r| (r.source.clone(), r.tag));
        let after = Rule { store, source, category: Some(category.into()), tag, purchases: 0, last: None };
        self.change_rule(e.rule, after, tx);
    }

    /// A Store from its Category's page: its rule for what the bank calls it, or the start of one.
    pub fn open_store(&mut self, x: &crate::model::StoreIn, category: &str) {
        let rule = Rule { store: x.store.clone(), source: Some(x.source.clone()), category: x.rule.clone(), tag: x.tag, purchases: x.purchases, last: None };
        self.open_rule(rule);
        if let Some(e) = &mut self.editing {
            e.now = Some(category.into());
        }
    }

    /// How much this Store matters, whatever its Category says.
    pub fn tag_store(&mut self, tag: Option<crate::model::Tag>, tx: &mut Tx) {
        let Some(rule) = self.editing.take().and_then(|e| e.rule) else { return };
        if rule.tag != tag {
            let after = Rule { tag, ..rule.clone() };
            self.change_rule(Some(rule), after, tx);
        }
    }

    pub fn remove_rule(&mut self, tx: &mut Tx) {
        let Some(rule) = self.editing.take().and_then(|e| e.rule) else { return };
        let after = Rule { category: None, tag: None, ..rule.clone() };
        self.change_rule(Some(rule), after, tx);
    }

    /// A rule for one of the bank's Categories, for the Store's every purchase.
    pub fn widen_rule(&mut self, tx: &mut Tx) {
        let Some(rule) = self.editing.take().and_then(|e| e.rule) else { return };
        let before = self.rule_for(&rule.store);
        self.change_rule(before, Rule { source: None, ..rule }, tx);
    }

    /// The Store's rule for every purchase, if it has one.
    pub fn rule_for(&self, store: &str) -> Option<Rule> {
        self.rules.as_ref()?.rules.iter().find(|r| same(r, store, None)).cloned()
    }

    pub fn take_suggestion(&mut self, s: &Suggested, tx: &mut Tx) {
        let before = self.rule_for(&s.store);
        let tag = before.as_ref().and_then(|r| r.tag);
        let after = Rule { store: s.store.clone(), source: None, category: Some(s.category.clone()), tag, purchases: 0, last: None };
        self.change_rule(before, after, tx);
    }

    pub fn dismiss_suggestion(&mut self, s: &Suggested, tx: &mut Tx) {
        let save = Save::Dismiss { store: s.store.clone(), category: s.category.clone() };
        self.show(&save);
        self.save(save, tx);
        tx.haptic(Haptic::Selection);
    }

    fn change_rule(&mut self, before: Option<Rule>, after: Rule, tx: &mut Tx) {
        let its = |p: &&Purchase| p.store.eq_ignore_ascii_case(&after.store);
        let rows: Vec<Purchase> = self.purchases.items.iter().filter(its).cloned().collect();
        let words = match &after.category {
            Some(c) => format!("{} always goes in {c}", after.store),
            None if after.tag.is_some() => format!("{} is {}", after.store, after.tag.map_or("", |t| t.word())),
            None => format!("{}'s rule is gone", after.store),
        };
        let list = self.rules.clone();
        let tagged = before.as_ref().and_then(|r| r.tag) != after.tag && (after.tag.is_some() || after.category.is_some() || before.as_ref().is_some_and(|r| r.category.is_none()));
        let save = Save::Rule { rule: after.clone(), tagged, was: before.as_ref().and_then(|r| r.category.clone()), back: None };
        if self.is_live() {
            self.show(&save);
            self.save(save, tx);
        } else {
            for p in &rows {
                // A Move elsewhere stays as the exception it is.
                if p.moved.is_some() && p.moved != after.category {
                    continue;
                }
                let to = after.category.clone().unwrap_or_else(|| demo::came_as(p));
                self.put(&p.id, &p.category, &to, None);
            }
            self.show(&save);
        }
        (self.filed, self.edited) = (None, None);
        self.ruled = Some(Ruled { words, before, after, rows, list, at: tx.clock() });
        self.requeue();
        self.relist();
        tx.haptic(Haptic::Notify(HapticOutcome::Success));
        tx.wake_at(tx.clock() + UNDO_FOR);
    }

    pub fn undo_rule(&mut self, tx: &mut Tx) {
        let Some(r) = self.ruled.take() else { return };
        let put = r.after.category.clone().unwrap_or_default();
        for old in &r.rows {
            let Some(now) = self.purchase(&old.id).map(|p| p.category.clone()) else { continue };
            self.put(&old.id, &now, &old.category, old.moved.clone());
            if let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == old.id) {
                (p.rule, p.tag) = (old.rule.clone(), old.tag);
            }
        }
        self.rules = r.list;
        let rule = r.before.unwrap_or(Rule { category: None, tag: None, ..r.after.clone() });
        if self.is_live() {
            let took = self.took(&rule.store, &put);
            self.save(Save::Rule { rule, tagged: true, was: r.after.category, back: Some((put, took)) }, tx);
        }
        self.requeue();
        self.relist();
        tx.haptic(Haptic::Selection);
    }

    /// The list as a change leaves it, until the server's own is here.
    pub(crate) fn show_rule(&mut self, save: &Save) {
        match save {
            Save::Rule { rule, .. } => {
                let its = |p: &&Purchase| p.store.eq_ignore_ascii_case(&rule.store) && (p.moved.is_none() || p.moved == rule.category);
                let covers: Vec<&Purchase> = self.purchases.items.iter().filter(its).collect();
                let (purchases, last) = (covers.len() as u32, covers.iter().map(|p| p.date.clone()).max());
                let Some(list) = self.rules.as_mut() else { return };
                let old = list.rules.iter().position(|r| same(r, &rule.store, rule.source.as_deref())).map(|i| list.rules.remove(i));
                if rule.category.is_some() || rule.tag.is_some() {
                    let (purchases, last) = old.map_or((purchases, last), |o| (o.purchases, o.last));
                    list.rules.push(Rule { purchases, last, ..rule.clone() });
                    list.rules.sort_by_cached_key(|r| (r.store.to_lowercase(), r.source.clone()));
                }
                list.suggestions.retain(|s| !(s.store.eq_ignore_ascii_case(&rule.store) && Some(&s.category) == rule.category.as_ref()));
            }
            Save::Dismiss { store, category } => {
                if let Some(list) = self.rules.as_mut() {
                    list.suggestions.retain(|s| s.store != *store || s.category != *category);
                }
            }
            _ => {}
        }
    }

    /// "Always" on a purchase makes a rule too, and Undo takes it back.
    pub(crate) fn list_rule(&mut self, store: &str, category: Option<&str>) {
        let tag = self.rule_for(store).and_then(|r| r.tag);
        let rule = Rule { store: store.into(), source: None, category: category.map(Into::into), tag, purchases: 0, last: None };
        self.show_rule(&Save::Rule { rule, tagged: false, was: None, back: None });
    }

    /// Everything from a Store, in Spending.
    pub fn show_store(&mut self, store: &str, tx: &mut Tx) {
        self.editing = None;
        self.back(tx);
        (self.tab, self.lens) = (Tab::Spending, Default::default());
        self.query = TextEdit::new(store);
        self.from_elsewhere();
        self.look_again(tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(s: &State, store: &str) -> Option<String> {
        s.rule_for(store).and_then(|r| r.category)
    }

    #[test]
    fn a_rule_moves_what_it_covers_and_undo_puts_all_of_it_back() {
        for remove in [false, true] {
            let mut s = State::demo();
            let (items, list) = (s.purchases.items.clone(), s.rules.clone());
            s.open_rule(s.rule_for("Paws & Co").unwrap());
            if remove {
                s.remove_rule(&mut Tx::at(1.0));
                assert_eq!(rule(&s, "Paws & Co"), None);
                assert!(s.purchases.items.iter().filter(|p| p.store == "Paws & Co").all(|p| p.category == demo::UNSORTED));
            } else {
                s.choose_rule("Household", &mut Tx::at(1.0));
                assert_eq!(rule(&s, "Paws & Co").as_deref(), Some("Household"));
                assert!(s.purchases.items.iter().filter(|p| p.store == "Paws & Co").all(|p| p.category == "Household"));
            }
            s.undo_rule(&mut Tx::at(2.0));
            assert_eq!((&s.purchases.items, &s.rules), (&items, &list));
        }
    }

    #[test]
    fn a_suggestion_becomes_a_rule_or_goes_for_good() {
        let mut s = State::demo();
        let x = s.rules.as_ref().unwrap().suggestions[0].clone();
        s.dismiss_suggestion(&x, &mut Tx::at(1.0));
        assert!(s.rules.as_ref().unwrap().suggestions.is_empty() && rule(&s, &x.store).is_none());
        let mut s = State::demo();
        s.take_suggestion(&x, &mut Tx::at(1.0));
        assert!(s.rules.as_ref().unwrap().suggestions.is_empty());
        assert_eq!(rule(&s, &x.store), Some(x.category.clone()));
        assert!(!s.stores_to_rule().iter().any(|(n, _)| *n == x.store));
    }

    #[test]
    fn always_on_a_purchase_shows_in_rules_and_undo_takes_it_out() {
        let mut s = State::demo();
        let list = s.rules.clone();
        s.categorize_top("Shopping", &mut Tx::at(1.0));
        assert_eq!(s.rules, list, "a tap makes no rule");
        let store = s.filed.as_ref().unwrap().store.clone();
        s.always(&mut Tx::at(2.0));
        assert_eq!(rule(&s, &store).as_deref(), Some("Shopping"));
        s.undo(&mut Tx::at(3.0));
        assert_eq!(s.rules, list);
    }

    /// The icon's colour, the word and the filter read one thing, and it's right at once through a change and its Undo.
    #[test]
    fn a_rules_own_tag_is_its_purchases_until_one_is_moved_by_itself() {
        use crate::model::Tag;
        for live in [false, true] {
            let mut s = if live { crate::live::tests::ready().0 } else { State::demo() };
            let tx = &mut Tx::at(1.0);
            let was = s.purchases.items.clone();
            let its = |s: &State| s.purchases.items.iter().filter(|p| p.store == "Paws & Co").map(|p| p.tag).collect::<Vec<_>>();
            assert!(its(&s).len() > 1 && its(&s).iter().all(|t| *t == Tag::Need));
            s.open_rule(s.rule_for("Paws & Co").unwrap());
            s.tag_store(Some(Tag::Fluff), tx);
            assert!(its(&s).iter().all(|t| *t == Tag::Fluff));
            let fluff = crate::lens::Lens { tags: vec![Tag::Fluff], stores: vec!["Paws & Co".into()], ..Default::default() };
            let found = |s: &State| s.purchases.items.iter().filter(|p| fluff.finds(p, &Default::default())).count();
            assert_eq!(found(&s), its(&s).len());
            // One moved by itself is its Category's again; Undo, and it's the rule's.
            let id = s.purchases.items.iter().find(|p| p.store == "Paws & Co").unwrap().id.clone();
            s.move_one(&id, "Kids", tx);
            assert_eq!(s.purchase(&id).unwrap().tag, Tag::Nice);
            s.undo(tx);
            assert_eq!(s.purchase(&id).unwrap().tag, Tag::Fluff);
            s.open_rule(s.rule_for("Paws & Co").unwrap());
            s.tag_store(None, tx);
            s.undo_rule(tx);
            assert!(its(&s).iter().all(|t| *t == Tag::Fluff));
            s.open_rule(s.rule_for("Paws & Co").unwrap());
            s.tag_store(None, tx);
            assert!(s.purchases.items.iter().zip(&was).all(|(a, b)| a.tag == b.tag));
        }
    }
}
