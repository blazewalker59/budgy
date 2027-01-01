//! Overview's own filter: whose spending it shows, or which. Its figures are the server's, one month at a time, and
//! aren't kept on the phone.

use std::collections::HashMap;

use rune::{Haptic, TextEdit, Tx};

use crate::lens::{Filter, Lens};
use crate::live::Job;
use crate::model::{Overview, month_shape};
use crate::plan::Form;
use crate::state::State;

#[derive(Default)]
pub struct Glance {
    pub lens: Lens,
    /// Each month as last heard, with the filter and the moment it's from.
    pub views: HashMap<String, (Lens, String, Overview)>,
    /// Every bill, and every Store, not only the first few.
    pub all_bills: bool,
    pub all_stores: bool,
    /// The one on its way.
    pub asked: Option<(Lens, String)>,
}

impl State {
    /// A month as Overview shows it, and whether it's what the filter says: until the server answers it's the last
    /// there was, drawn as such.
    pub fn glimpse(&self, i: usize) -> Option<(&Overview, bool)> {
        let plain = self.month(i);
        if self.glance.lens.is_empty() {
            return plain.map(|o| (o, true));
        }
        match self.glance.views.get(self.months.get(i)?) {
            // One from before a change is right enough to read while the newest comes.
            Some((lens, _, o)) => Some((o, *lens == self.glance.lens)),
            None => plain.map(|o| (o, false)),
        }
    }

    /// What Overview's filter and Spending's each are, for the sheet they share.
    pub fn lens_of(&self, month: bool) -> &Lens {
        if month { &self.glance.lens } else { &self.lens }
    }

    /// Overview has one month, chosen at its top: dates and words are Spending's.
    pub fn use_glance(&mut self, lens: Lens, tx: &mut Tx) {
        self.glance.lens = Lens { from: None, to: None, q: None, ..lens };
        self.card.let_go();
        self.card = crate::card::Card { tab: self.card.tab, ..Default::default() };
        if !self.is_live() {
            self.glance.views = crate::demo::people(&self.glance.lens);
        }
        tx.animated();
        self.live_poll(tx);
    }

    pub fn filter_month(&mut self, f: Filter, tx: &mut Tx) {
        if let (Filter::Amount(..), Some(Form::Lens(form))) = (&f, &mut self.form) {
            (form.min, form.max) = (TextEdit::new(""), TextEdit::new(""));
        }
        let mut lens = self.glance.lens.clone();
        // The demo knows one person at a time.
        if let (Filter::Person(p), false) = (&f, self.is_live()) {
            lens.people.retain(|x| x == p);
        }
        lens.toggle(f);
        tx.haptic(Haptic::Selection);
        self.use_glance(lens, tx);
    }

    /// The purchases behind a figure on Overview: its month's, with its filter on too.
    pub fn in_month(&self, o: &Overview, mut lens: Lens) -> Lens {
        let all = &self.glance.lens;
        (lens.people, lens.accounts, lens.kinds) = (all.people.clone(), all.accounts.clone(), all.kinds.clone());
        (lens.tags, lens.flags, lens.min, lens.max) = (all.tags.clone(), all.flags.clone(), all.min, all.max);
        if lens.stores.is_empty() {
            lens.stores.clone_from(&all.stores);
        }
        if lens.categories.is_empty() {
            lens.categories.clone_from(&all.categories);
        }
        (lens.from, lens.to) = (Some(format!("{}-01", o.month)), Some(format!("{}-{:02}", o.month, month_shape(&o.month).1)));
        lens
    }

    /// The next month to ask for with the filter on: the one in view, then those beside it.
    pub(crate) fn next_glance(&self) -> Option<Job> {
        if self.glance.lens.is_empty() || self.glance.asked.is_some() {
            return None;
        }
        let near = [Some(self.at), self.at.checked_sub(1), Some(self.at + 1)];
        let old = |m: &&String| self.glance.views.get(*m).is_none_or(|(l, tag, _)| *l != self.glance.lens || *tag != self.live.tag);
        let m = near.into_iter().flatten().filter_map(|i| self.months.get(i)).find(old)?;
        Some(Job::Glance(Box::new(self.glance.lens.clone()), m.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_persons_overview_is_theirs_and_leads_to_their_purchases() {
        let mut s = State::demo();
        let all = s.glimpse(s.at).unwrap().0.clone();
        let mut sum = 0;
        for who in ["Sam", "Riley"] {
            s.filter_month(Filter::Person(who.into()), &mut Tx::at(1.0));
            let (o, fresh) = s.glimpse(s.at).unwrap();
            assert!(fresh && o.month == all.month && o.everyday.spent < all.everyday.spent);
            sum += o.everyday.spent;
            for c in &o.categories {
                let lens = s.in_month(o, Lens::category(&c.name));
                let kinds = s.kinds();
                let found: i64 = s.purchases.items.iter().filter(|p| lens.finds(p, &kinds)).map(|p| p.amount).sum();
                assert_eq!(found, c.spent, "{who} {}", c.name);
            }
        }
        // What's left is on the Account they share.
        assert!(sum <= all.everyday.spent);
        s.filter_month(Filter::Person("Riley".into()), &mut Tx::at(2.0));
        assert_eq!(s.glimpse(s.at).unwrap(), (&all, true));
    }
}
