//! Search, from any tab: what's typed read as filters ("kroger over 50 last month"), as the web's
//! `src/lib/model/lens.ts` reads it, and the purchases with those words in them.

use rune::{Haptic, TextEdit, Tx};

use crate::lens::{Filter, Flag, Lens};
use crate::model::{Kind, Purchase, Tag, month_shape, next_month, serial, day_of, parse_dollars};
use crate::state::{Page, State, Tab};

/// Something typed words can mean.
pub struct Term {
    pub filter: Filter,
    pub name: String,
    also: Vec<String>,
    /// How many purchases it has, where that's known.
    pub uses: usize,
}

const MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn money(w: Option<&&str>) -> Option<i64> {
    let w = w?.trim_start_matches('$');
    let (w, k) = w.strip_suffix('k').map_or((w, 1), |w| (w, 1000));
    w.starts_with(|c: char| c.is_ascii_digit()).then(|| parse_dollars(w)).flatten().map(|x| x * k)
}

fn amount_at(w: &[&str]) -> Option<(Filter, usize)> {
    let first = *w.first()?;
    if let Some((a, b)) = first.split_once('-') {
        return Some((Filter::Amount(Some(money(Some(&a))?), Some(money(Some(&b))?)), 1));
    }
    if let Some(x) = first.strip_prefix('>') {
        return Some((Filter::Amount(Some(money(Some(&x.trim_start_matches('=')))?), None), 1));
    }
    if let Some(x) = first.strip_prefix('<') {
        return Some((Filter::Amount(None, Some(money(Some(&x.trim_start_matches('=')))?)), 1));
    }
    match first {
        "over" | "above" => return Some((Filter::Amount(Some(money(w.get(1))?), None), 2)),
        "under" | "below" => return Some((Filter::Amount(None, Some(money(w.get(1))?)), 2)),
        "more" if w.get(1) == Some(&"than") => return Some((Filter::Amount(Some(money(w.get(2))?), None), 3)),
        "less" if w.get(1) == Some(&"than") => return Some((Filter::Amount(None, Some(money(w.get(2))?)), 3)),
        "between" if w.get(2) == Some(&"and") => return Some((Filter::Amount(Some(money(w.get(1))?), Some(money(w.get(3))?)), 4)),
        _ => {}
    }
    // An exact charge: "84.12" or "$84".
    let exact = first.starts_with('$') || first.rsplit_once('.').is_some_and(|(_, c)| c.len() == 2);
    let x = money(Some(&first)).filter(|_| exact)?;
    Some((Filter::Amount(Some(x), Some(x)), 1))
}

fn when_at(w: &[&str], today: &str) -> Option<(Filter, usize)> {
    let now = today.get(..7)?;
    let at = serial(today)?;
    let back = |n: i64| day_of(at - n);
    let last = |m: &str| format!("{m}-{:02}", month_shape(m).1);
    let span = |a: String, b: String, n: usize| Some((Filter::When(a, if b.as_str() > today { today.into() } else { b }), n));
    match (*w.first()?, w.get(1).copied()) {
        ("today", _) => return span(today.into(), today.into(), 1),
        ("yesterday", _) => return span(back(1), back(1), 1),
        // A whole month, as the filter's own "This month" is, so its chip says so.
        ("this", Some("month")) => return Some((Filter::When(format!("{now}-01"), last(now)), 2)),
        ("this", Some("week")) => return span(back(6), today.into(), 2),
        ("this", Some("year")) => return Some((Filter::When(format!("{}-01-01", &now[..4]), format!("{}-12-31", &now[..4])), 2)),
        ("last", Some("month")) => {
            let m = next_month(now, -1);
            return span(format!("{m}-01"), last(&m), 2);
        }
        ("last", Some("week")) => return span(back(13), back(7), 2),
        ("last", Some("year")) => {
            let y = now[..4].parse::<i64>().ok()? - 1;
            return span(format!("{y}-01-01"), format!("{y}-12-31"), 2);
        }
        ("last", Some(n)) => {
            if let (Ok(n), Some(unit)) = (n.parse::<i64>(), w.get(2)) {
                match *unit {
                    "day" | "days" => return span(back(n - 1), today.into(), 3),
                    "month" | "months" => return span(format!("{}-01", next_month(now, -n)), today.into(), 3),
                    _ => {}
                }
            }
        }
        _ => {}
    }
    let i = MONTHS.iter().position(|m| *m == w[0] || m[..3] == *w[0] || (*m == "september" && w[0] == "sept"))?;
    let year = w.get(1).filter(|y| y.len() == 4).and_then(|y| y.parse::<i64>().ok());
    // The latest such month that has started.
    let y = year.unwrap_or(now[..4].parse::<i64>().ok()? - i64::from(i + 1 > now[5..7].parse().ok()?));
    let m = format!("{y:04}-{:02}", i + 1);
    span(format!("{m}-01"), last(&m), 1 + usize::from(year.is_some()))
}

impl State {
    /// All the names there are to find.
    fn terms(&self) -> Vec<Term> {
        let mut out: Vec<Term> = vec![];
        let add = |out: &mut Vec<Term>, filter: Filter, name: &str, also: &[&str]| {
            if !out.iter().any(|t| t.filter == filter) {
                out.push(Term { filter, name: name.into(), also: also.iter().map(|x| x.to_string()).collect(), uses: 0 });
            }
        };
        let mut people: Vec<&String> = self.accounts.iter().flat_map(|a| &a.owners).chain(self.purchases.items.iter().map(|p| &p.owner)).collect();
        people.sort();
        people.dedup();
        for p in people {
            add(&mut out, Filter::Person(p.clone()), p, if p == "Joint" { &["ours", "shared"] } else { &[] });
        }
        for a in self.accounts.iter().flat_map(|a| &a.accounts) {
            add(&mut out, Filter::Account(a.name.clone()), &a.name, &[a.shown()]);
        }
        for k in Kind::ALL {
            let also: &[&str] = match k {
                Kind::Credit => &["credit cards", "cards", "credit"],
                Kind::Checking => &["bank", "debit"],
                Kind::Savings => &["saving"],
                _ => &[],
            };
            if self.accounts.iter().flat_map(|a| &a.accounts).any(|a| a.is.kind == k) {
                add(&mut out, Filter::Kind(k), k.words(), also);
            }
        }
        let mut stores: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        let mut categories: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for p in &self.purchases.items {
            *stores.entry(&p.store).or_default() += 1;
            *categories.entry(&p.category).or_default() += 1;
        }
        let mut named: Vec<(&str, usize)> = categories.into_iter().collect();
        named.extend(self.choices.iter().filter(|c| !named.iter().any(|n| n.0 == c.name)).map(|c| (c.name.as_str(), 0)).collect::<Vec<_>>());
        named.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let mut all: Vec<(&str, usize)> = stores.into_iter().collect();
        all.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        // Every one is its own already, so there's no looking through thousands of Stores for it.
        let rest = named.into_iter().map(|(c, n)| {
            let low = c.to_lowercase();
            let also = if low.contains('&') { low.split('&').map(|x| x.trim().to_string()).collect() } else { vec![] };
            Term { filter: Filter::Category(c.into()), name: c.into(), also, uses: n }
        });
        out.extend(rest.chain(all.into_iter().map(|(x, n)| Term { filter: Filter::Store(x.into()), name: x.into(), also: vec![], uses: n })));
        for t in Tag::ALL {
            let also: &[&str] = match t {
                Tag::Need => &["needs"],
                Tag::Nice => &["nice", "nice to haves"],
                Tag::Fluff => &["wants"],
            };
            out.push(Term { filter: Filter::Tag(t), name: t.word().into(), also: also.iter().map(|x| x.to_string()).collect(), uses: 0 });
        }
        for f in Flag::ALL {
            let also: &[&str] = match f {
                Flag::Refunds => &["refund", "returns"],
                Flag::Planned => &["planned", "bills"],
                Flag::Uncategorized => &["uncategorized", "unfiled"],
                Flag::Big => &["big", "large", "big purchases"],
            };
            out.push(Term { filter: Filter::Flag(f), name: f.words().into(), also: also.iter().map(|x| x.to_string()).collect(), uses: 0 });
        }
        out
    }

    /// What was typed, left to right, the longest name first. Words that are no filter stay words.
    pub fn read_search(&self, typed: &str) -> Lens {
        let low = typed.to_lowercase().replace(',', " ");
        let words: Vec<&str> = low.split_whitespace().collect();
        let terms = self.terms();
        let named = |phrase: &str| {
            let score = |t: &Term| {
                [t.name.to_lowercase()].iter().chain(&t.also).map(|n| {
                    if *n == phrase { 3 } else if phrase.chars().count() >= 4 && n.starts_with(phrase) { 2 } else { 0 }
                }).max().unwrap_or(0)
            };
            let mut best: Option<(&Term, i32)> = None;
            for t in terms.iter().filter(|_| phrase.chars().count() >= 3) {
                let x = score(t);
                if x > best.map_or(0, |b| b.1) {
                    best = Some((t, x));
                }
            }
            best.map(|b| b.0.filter.clone())
        };
        let (mut lens, mut rest, mut i) = (Lens::default(), vec![], 0);
        while i < words.len() {
            let here = &words[i..];
            let hit = amount_at(here).or_else(|| when_at(here, &self.today)).or_else(|| (1..=here.len().min(5)).rev().find_map(|n| named(&here[..n].join(" ")).map(|f| (f, n))));
            match hit {
                Some((f, n)) => {
                    if !lens.has(&f) {
                        lens.toggle(f);
                    }
                    i += n;
                }
                None => {
                    rest.push(here[0]);
                    i += 1;
                }
            }
        }
        lens.q = (!rest.is_empty()).then(|| rest.join(" "));
        lens
    }

    /// Names with these letters in them, the ones that start with them first.
    pub fn suggested(&self, typed: &str, most: usize) -> Vec<Term> {
        let q = typed.trim().to_lowercase();
        if q.is_empty() {
            return vec![];
        }
        let mut all: Vec<(usize, Term)> = self.terms().into_iter().filter_map(|t| {
            let name = t.name.to_lowercase();
            let near = if name.starts_with(&q) { 0 } else if name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&q)) { 1 } else if t.also.iter().any(|a| a.starts_with(&q)) { 2 } else { return None };
            Some((near, t))
        }).collect();
        all.sort_by_key(|x| x.0);
        all.into_iter().take(most).map(|x| x.1).collect()
    }

    /// The purchases with the words in them, newest first, and how many there are in all.
    pub fn with_words(&self, typed: &str, most: usize) -> (Vec<&Purchase>, usize) {
        let lens = self.read_search(typed);
        let kinds = self.kinds();
        let q = lens.q.clone().unwrap_or_default();
        let found: Vec<&Purchase> = self.purchases.items.iter().filter(|p| lens.finds(p, &kinds) && crate::lens::says(p, &q)).collect();
        let n = found.len();
        (found.into_iter().take(most).collect(), n)
    }

    pub fn open_search(&mut self, tx: &mut Tx) {
        (self.searching, self.find) = (true, TextEdit::new(""));
        (self.ordering, self.choosing_month) = (false, false);
        tx.haptic(Haptic::Selection);
    }

    pub fn close_search(&mut self, tx: &mut Tx) {
        self.searching = false;
        tx.blur();
    }

    /// Spending, with only these.
    pub fn find_only(&mut self, lens: Lens, tx: &mut Tx) {
        self.close_search(tx);
        if self.nav.can_pop() {
            self.back(tx);
        }
        self.show_only(lens, tx);
    }

    /// A page of its own, from Search.
    pub fn find_page(&mut self, page: Page, name: &str, tx: &mut Tx) {
        self.close_search(tx);
        if self.nav.can_pop() {
            self.back(tx);
        }
        self.tab = if page == Page::Account { Tab::Accounts } else { Tab::Plan };
        self.open_page(page, name, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_words_become_the_filters_they_say() {
        let s = State::demo();
        for (typed, want) in [
            ("groceries over 50 last month", vec![Filter::Category("Groceries".into()), Filter::Amount(Some(5000), None), Filter::When("2026-11-01".into(), "2026-11-30".into())]),
            ("sam corner pantry", vec![Filter::Person("Sam".into()), Filter::Store("Corner Pantry".into())]),
            ("between 20 and 30", vec![Filter::Amount(Some(2000), Some(3000))]),
            ("dining october", vec![Filter::Category("Drinks & dining".into()), Filter::When("2026-10-01".into(), "2026-10-31".into())]),
            ("refunds this year", vec![Filter::Flag(Flag::Refunds), Filter::When("2026-01-01".into(), "2026-12-31".into())]),
            ("$18", vec![Filter::Amount(Some(1800), Some(1800))]),
            ("last 30 days", vec![Filter::When("2026-11-19".into(), "2026-12-18".into())]),
        ] {
            let l = s.read_search(typed);
            assert!(want.iter().all(|f| l.has(f)) && l.filters().len() == want.len() && l.q.is_none(), "{typed}: {l:?}");
        }
        let l = s.read_search("birthday groceries");
        assert_eq!((l.q.as_deref(), l.categories.len()), (Some("birthday"), 1));
    }

    #[test]
    fn it_offers_names_as_theyre_typed_and_opens_spending_on_one() {
        let mut s = State::demo();
        let all = s.suggested("gro", 5);
        assert_eq!(all[0].filter, Filter::Category("Groceries".into()));
        assert!(all[0].uses > 0);
        s.open_search(&mut Tx::at(1.0));
        let n = s.with_words("groceries", 3).1;
        s.find_only(s.read_search("groceries"), &mut Tx::at(2.0));
        assert!(!s.searching && s.tab == Tab::Spending && s.found().0 == n && n > 3);
    }
}
