//! What Spending is narrowed to: Budgy's Lens (the web's `src/lib/model/lens.ts`). Filters of one kind widen it,
//! filters of different kinds narrow it. Worked out here, over the purchases on the phone, so it answers as it's
//! tapped and with no network.

use std::collections::HashMap;

use rune::{Haptic, TextEdit, Tx};
use serde::{Deserialize, Serialize};

use crate::demo::UNSORTED;
use crate::model::{Account, Kind, Purchase, Tag, day_year, dollars, month_shape, next_month, parse_dollars};
use crate::plan::{Edit, Form, typed};
use crate::state::{State, Tab};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Flag {
    Refunds,
    Planned,
    Uncategorized,
    Big,
}

impl Flag {
    pub const ALL: [Flag; 4] = [Flag::Uncategorized, Flag::Refunds, Flag::Planned, Flag::Big];

    pub fn words(self) -> &'static str {
        match self {
            Flag::Refunds => "Refunds",
            Flag::Planned => "Planned bills",
            Flag::Uncategorized => "To categorize",
            Flag::Big => "$300 and up",
        }
    }
}

fn none<T>(list: &[T]) -> bool {
    list.is_empty()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lens {
    #[serde(skip_serializing_if = "none")]
    pub people: Vec<String>,
    #[serde(skip_serializing_if = "none")]
    pub accounts: Vec<String>,
    /// Kinds of Account: only ones saved on the web have them.
    #[serde(skip_serializing_if = "none")]
    pub kinds: Vec<Kind>,
    #[serde(skip_serializing_if = "none")]
    pub stores: Vec<String>,
    #[serde(skip_serializing_if = "none")]
    pub categories: Vec<String>,
    #[serde(skip_serializing_if = "none")]
    pub tags: Vec<Tag>,
    #[serde(skip_serializing_if = "none")]
    pub flags: Vec<Flag>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub q: Option<String>,
}

/// One of them, as a chip shows it.
#[derive(Clone, Debug, PartialEq)]
pub enum Filter {
    Person(String),
    Account(String),
    Kind(Kind),
    Store(String),
    Category(String),
    Tag(Tag),
    Flag(Flag),
    Amount(Option<i64>, Option<i64>),
    When(String, String),
}

/// A Lens kept under a name, for the whole Household.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub id: String,
    #[serde(flatten)]
    pub is: Named,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub lens: Lens,
}

fn toggle<T: PartialEq>(list: &mut Vec<T>, x: T) {
    match list.iter().position(|y| *y == x) {
        Some(i) => {
            list.remove(i);
        }
        None => list.push(x),
    }
}

impl Lens {
    pub fn category(name: &str) -> Lens {
        Lens { categories: vec![name.into()], ..Lens::default() }
    }

    pub fn account(name: &str) -> Lens {
        Lens { accounts: vec![name.into()], ..Lens::default() }
    }

    /// Nothing but words, which the search has.
    pub fn is_empty(&self) -> bool {
        self.filters().is_empty()
    }

    pub fn filters(&self) -> Vec<Filter> {
        let mut out: Vec<Filter> = self.people.iter().cloned().map(Filter::Person).collect();
        out.extend(self.accounts.iter().cloned().map(Filter::Account));
        out.extend(self.kinds.iter().copied().map(Filter::Kind));
        out.extend(self.stores.iter().cloned().map(Filter::Store));
        out.extend(self.categories.iter().cloned().map(Filter::Category));
        out.extend(self.tags.iter().copied().map(Filter::Tag));
        out.extend(self.flags.iter().copied().map(Filter::Flag));
        if self.min.is_some() || self.max.is_some() {
            out.push(Filter::Amount(self.min, self.max));
        }
        if let (Some(a), Some(b)) = (&self.from, &self.to) {
            out.push(Filter::When(a.clone(), b.clone()));
        }
        out
    }

    pub fn has(&self, f: &Filter) -> bool {
        self.filters().contains(f)
    }

    /// In, or out if it was in. An amount or dates replace the last.
    pub fn toggle(&mut self, f: Filter) {
        let on = self.has(&f);
        match f {
            Filter::Person(x) => toggle(&mut self.people, x),
            Filter::Account(x) => toggle(&mut self.accounts, x),
            Filter::Kind(x) => toggle(&mut self.kinds, x),
            Filter::Store(x) => toggle(&mut self.stores, x),
            Filter::Category(x) => toggle(&mut self.categories, x),
            Filter::Tag(x) => toggle(&mut self.tags, x),
            Filter::Flag(x) => toggle(&mut self.flags, x),
            Filter::Amount(a, b) => (self.min, self.max) = if on { (None, None) } else { (a, b) },
            Filter::When(a, b) => (self.from, self.to) = if on { (None, None) } else { (Some(a), Some(b)) },
        }
    }

    /// Whether it finds this one. `kinds` is each Account's, by name.
    pub fn finds(&self, p: &Purchase, kinds: &HashMap<&str, Kind>) -> bool {
        fn any<T: PartialEq>(list: &[T], x: &T) -> bool {
            list.is_empty() || list.contains(x)
        }
        let size = p.amount.abs();
        self.from.as_ref().is_none_or(|d| p.date >= *d)
            && self.to.as_ref().is_none_or(|d| p.date <= *d)
            && self.min.is_none_or(|m| size >= m)
            && self.max.is_none_or(|m| size <= m)
            && any(&self.people, &p.owner)
            && any(&self.accounts, &p.account)
            && (self.kinds.is_empty() || kinds.get(p.account.as_str()).is_some_and(|k| self.kinds.contains(k)))
            && any(&self.stores, &p.store)
            && any(&self.categories, &p.category)
            && any(&self.tags, &p.tag)
            && (self.flags.is_empty()
                || self.flags.iter().any(|f| match f {
                    Flag::Refunds => p.amount < 0,
                    Flag::Planned => p.planned,
                    Flag::Big => p.amount >= 30_000,
                    Flag::Uncategorized => p.category == UNSORTED,
                }))
    }
}

impl Filter {
    pub fn words(&self, today: &str) -> String {
        match self {
            Filter::Person(x) | Filter::Account(x) | Filter::Store(x) | Filter::Category(x) => x.clone(),
            Filter::Kind(k) => k.words().into(),
            Filter::Tag(t) => t.word().into(),
            Filter::Flag(f) => f.words().into(),
            Filter::Amount(a, b) => {
                let money = |x: i64| dollars(x, x % 100 != 0);
                match (a, b) {
                    (Some(a), Some(b)) if a == b => money(*a),
                    (Some(a), Some(b)) => format!("{} to {}", money(*a), money(*b)),
                    (Some(a), None) => format!("{} and up", money(*a)),
                    (None, Some(b)) => format!("Up to {}", money(*b)),
                    (None, None) => String::new(),
                }
            }
            Filter::When(a, b) => spans(today).into_iter().find(|(_, x, y)| x == a && y == b).map_or_else(|| format!("{} to {}", day_year(a, today), day_year(b, today)), |(n, _, _)| n.into()),
        }
    }
}

/// The spans offered, each with its first and last day.
pub fn spans(today: &str) -> Vec<(&'static str, String, String)> {
    let Some(now) = today.get(..7) else { return vec![] };
    let first = |n: i64| format!("{}-01", next_month(now, n));
    let last = |n: i64| {
        let m = next_month(now, n);
        format!("{m}-{:02}", month_shape(&m).1)
    };
    let year = &now[..4];
    vec![("This month", first(0), last(0)), ("Last month", first(-1), last(-1)), ("3 months", first(-2), last(0)), ("This year", format!("{year}-01-01"), format!("{year}-12-31"))]
}

/// The filters' sheet: what's chosen is on screen behind it already.
pub struct LensForm {
    pub min: TextEdit,
    pub max: TextEdit,
    pub name: TextEdit,
    /// Naming these, to keep them.
    pub naming: bool,
    /// Overview's, not Spending's.
    pub month: bool,
    /// Every Account or Category, not only the ones most used.
    pub every: bool,
}

/// Whether it has these words in it, `q` in small letters.
pub fn says(p: &Purchase, q: &str) -> bool {
    let words = [Some(&p.store), Some(&p.category), Some(&p.description), p.note.as_ref()];
    q.is_empty() || words.into_iter().flatten().any(|w| w.to_lowercase().contains(q))
}

impl State {
    /// From a purchase, all there are like it: narrowed further in Spending, or only these from anywhere else.
    pub fn more_like(&mut self, f: Filter, tx: &mut Tx) {
        let here = self.tab == Tab::Spending && !self.searching && !self.nav.can_pop();
        self.close_sheet(tx);
        if !here {
            let mut lens = Lens::default();
            lens.toggle(f);
            self.find_only(lens, tx);
        } else if !self.lens.has(&f) {
            self.filter(f, tx);
        }
    }

    /// How many purchases it finds.
    pub fn count(&self, lens: &Lens) -> usize {
        let kinds = self.kinds();
        self.purchases.items.iter().filter(|p| lens.finds(p, &kinds)).count()
    }

    pub(crate) fn kinds(&self) -> HashMap<&str, Kind> {
        self.accounts.iter().flat_map(|a| &a.accounts).map(|a: &Account| (a.name.as_str(), a.is.kind)).collect()
    }

    /// Only these purchases, in Spending, from a line or a page of their own.
    pub fn show_only(&mut self, lens: Lens, tx: &mut Tx) {
        self.tab = Tab::Spending;
        self.use_lens(lens, tx);
    }

    pub fn use_lens(&mut self, mut lens: Lens, tx: &mut Tx) {
        self.query = TextEdit::new(lens.q.take().unwrap_or_default());
        self.lens = lens;
        self.relist();
        tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        self.look_again(tx);
    }

    pub fn filter(&mut self, f: Filter, tx: &mut Tx) {
        if let (Filter::Amount(..), Some(Form::Lens(form))) = (&f, &mut self.form) {
            (form.min, form.max) = (TextEdit::new(""), TextEdit::new(""));
        }
        self.lens.toggle(f);
        self.relist();
        tx.haptic(Haptic::Selection);
        tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        self.look_again(tx);
    }

    pub fn lens_form(&mut self, month: bool) {
        let money = |x: Option<i64>| typed(x.unwrap_or(0));
        let now = self.lens_of(month);
        self.form = Some(Form::Lens(Box::new(LensForm { min: money(now.min), max: money(now.max), name: TextEdit::new(""), naming: false, month, every: false })));
    }

    /// As an amount is typed. One that isn't a sum yet filters nothing.
    pub fn read_amounts(&mut self, tx: &mut Tx) {
        let Some(Form::Lens(f)) = &self.form else { return };
        let read = |t: &TextEdit| parse_dollars(&t.text).filter(|x| *x > 0);
        let (min, max) = (read(&f.min), read(&f.max));
        if f.month {
            let lens = Lens { min, max, ..self.glance.lens.clone() };
            return self.use_glance(lens, tx);
        }
        (self.lens.min, self.lens.max) = (min, max);
        self.relist();
        tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        self.look_again(tx);
    }

    /// What's on screen now: the filters, and the words searched for.
    pub fn whole_lens(&self) -> Lens {
        let q = self.query.text.trim();
        Lens { q: (!q.is_empty()).then(|| q.to_string()), ..self.lens.clone() }
    }

    /// The one kept that is what's on screen.
    pub fn kept_lens(&self) -> Option<&Saved> {
        let now = self.whole_lens();
        self.lenses.iter().flatten().find(|l| l.is.lens == now)
    }

    pub(crate) fn lens_edit(&self, form: &LensForm) -> Option<Edit> {
        let name = form.name.text.trim().to_string();
        let lens = self.whole_lens();
        if !form.naming || name.is_empty() || name.chars().count() > 40 || (lens.is_empty() && lens.q.is_none()) {
            return None;
        }
        // One of that name becomes these.
        let old = self.lenses.iter().flatten().find(|l| l.is.name.to_lowercase() == name.to_lowercase());
        let id = old.map_or_else(|| crate::plan::new_id("ln"), |l| l.id.clone());
        Some(Edit::Lens { id, to: Some(Named { name, lens }), was: old.map(|l| l.is.clone()) })
    }

    pub fn forget_lens(&mut self, id: &str, tx: &mut Tx) {
        let Some(l) = self.lenses.iter().flatten().find(|l| l.id == id).cloned() else { return };
        self.edit(Edit::Lens { id: l.id, to: None, was: Some(l.is) }, tx);
    }

    pub(crate) fn show_lens(&mut self, id: &str, to: Option<&Named>) {
        let Some(all) = &mut self.lenses else { return };
        all.retain(|l| l.id != id);
        if let Some(to) = to {
            all.push(Saved { id: id.into(), is: to.clone() });
            all.sort_by(|a, b| a.is.name.cmp(&b.is.name));
        }
    }

    /// How many are listed and what they come to: Transfers aren't spending.
    pub fn found(&self) -> (usize, i64) {
        self.lines.iter().filter_map(|l| self.purchases.items.get(l.at)).fold((0, 0), |(n, sum), p| (n + 1, if p.category == "Transfer" { sum } else { sum + p.amount }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_of_a_kind_widen_it_and_of_different_kinds_narrow_it() {
        let mut s = State::demo();
        let tx = &mut Tx::at(1.0);
        let count = |s: &State, f: &dyn Fn(&Purchase) -> bool| s.purchases.items.iter().filter(|p| f(p)).count();
        for (f, want) in [
            (Filter::Category("Groceries".into()), count(&s, &|p| p.category == "Groceries")),
            (Filter::Category("Kids".into()), count(&s, &|p| ["Groceries", "Kids"].contains(&p.category.as_str()))),
            (Filter::Person("Sam".into()), count(&s, &|p| ["Groceries", "Kids"].contains(&p.category.as_str()) && p.owner == "Sam")),
        ] {
            s.filter(f, tx);
            assert_eq!(s.found().0, want);
            assert!(want > 0);
        }
        s.filter(Filter::Category("Kids".into()), tx);
        s.filter(Filter::Category("Groceries".into()), tx);
        s.filter(Filter::Person("Sam".into()), tx);
        assert!(s.lens.is_empty() && s.found().0 == s.purchases.items.len());
        for f in Flag::ALL {
            s.use_lens(Lens { flags: vec![f], ..Lens::default() }, tx);
            assert_eq!(s.found().0, count(&s, &|p| match f {
                Flag::Refunds => p.amount < 0,
                Flag::Planned => p.planned,
                Flag::Uncategorized => p.category == UNSORTED,
                Flag::Big => p.amount >= 30_000,
            }));
        }
    }

    #[test]
    fn spans_start_and_end_on_their_days() {
        let all = spans("2027-01-31");
        assert_eq!(all[1], ("Last month", "2026-12-01".into(), "2026-12-31".into()));
        assert_eq!((all[2].1.as_str(), all[2].2.as_str()), ("2026-11-01", "2027-01-31"));
        assert_eq!(Filter::When("2026-12-01".into(), "2026-12-31".into()).words("2027-01-31"), "Last month");
    }

    #[test]
    fn it_reads_and_writes_the_webs_own_json() {
        let j = r#"{"people":["Sam"],"kinds":["loan"],"tags":["nice"],"flags":["big"],"min":500,"from":"2026-01-01","to":"2026-02-01","q":"x"}"#;
        let l: Lens = serde_json::from_str(j).unwrap();
        assert_eq!(serde_json::to_string(&l).unwrap(), j);
    }

    #[test]
    fn kept_found_again_and_forgotten_with_undo() {
        let mut s = State::demo();
        let was = s.lenses.clone();
        s.show_only(Lens { q: Some("coffee".into()), ..Lens::account("Riley's Card") }, &mut Tx::at(1.0));
        let found = s.found();
        s.lens_form(false);
        assert!(s.form_edit().is_none());
        if let Some(Form::Lens(f)) = &mut s.form {
            (f.naming, f.name) = (true, TextEdit::new("Coffee"));
        }
        s.save_form(&mut Tx::at(2.0));
        let kept = s.kept_lens().unwrap().clone();
        s.use_lens(Lens::default(), &mut Tx::at(3.0));
        assert!(s.kept_lens().is_none());
        s.use_lens(kept.is.lens.clone(), &mut Tx::at(4.0));
        assert_eq!((s.found(), s.query.text.as_str()), (found, "coffee"));
        s.forget_lens(&kept.id, &mut Tx::at(5.0));
        assert_eq!(s.lenses, was);
        s.undo_edit(&mut Tx::at(6.0));
        assert_eq!(s.kept_lens(), Some(&kept));
    }
}
