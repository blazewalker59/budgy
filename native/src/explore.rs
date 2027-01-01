//! Spending's charts: one filter over a month, or the last 3, 6 or 12 whole ones. The filter is Spending's own; the
//! figures are the server's, and aren't kept on the phone.

use rune::{Haptic, Tx};

use crate::lens::Lens;
use crate::live::{Job, Part};
use crate::model::{Period, Spend, month_shape};
use crate::state::{Page, State};

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub lens: Lens,
    pub period: Period,
    /// For one month: which.
    pub month: Option<String>,
}

#[derive(Default)]
pub struct Explore {
    pub period: Period,
    /// The month chosen; this one if none is.
    pub month: Option<String>,
    /// What's been heard, the latest last, each with the moment it's from.
    pub got: Vec<(Ask, String, Spend)>,
    /// The one on its way.
    pub asked: Option<Ask>,
    /// Why there's nothing, and when to ask again.
    pub trouble: Option<(String, f64)>,
    /// The Categories with nothing in them, and every Store there is.
    pub every: bool,
    pub stores: bool,
}

/// How many answers are kept: going back to one shows it at once.
const KEPT: usize = 12;

impl State {
    pub fn open_charts(&mut self, tx: &mut Tx) {
        self.ordering = false;
        self.open_page(Page::Charts, "", tx);
        self.look_again(tx);
    }

    /// What the page is of now.
    pub fn exploring(&self) -> Ask {
        let period = self.explore.period;
        let month = (period == Period::Month && self.lens.from.is_none()).then(|| self.explore.month.clone().unwrap_or_else(|| self.today.get(..7).unwrap_or_default().into()));
        Ask { lens: self.whole_lens(), period, month }
    }

    /// The figures, and whether they're what was asked: until the server answers it's the last there was, drawn as such.
    pub fn spend(&self) -> Option<(&Spend, bool)> {
        let now = self.exploring();
        let got = &self.explore.got;
        got.iter().rev().find(|(a, ..)| *a == now).map(|(_, _, x)| (x, true)).or_else(|| got.last().map(|(_, _, x)| (x, false)))
    }

    /// The filter or the period is another.
    pub fn look_again(&mut self, tx: &mut Tx) {
        if *self.nav.top() != Page::Charts {
            return;
        }
        self.picked = None;
        if !self.is_live() {
            let now = self.exploring();
            if let Some(x) = crate::demo::spend(&now) {
                self.explored(now, String::new(), x);
            }
        }
        tx.animated();
        self.live_poll(tx);
    }

    pub fn use_period(&mut self, period: Period, tx: &mut Tx) {
        self.explore.period = period;
        self.look_again(tx);
    }

    pub fn use_month(&mut self, month: String, tx: &mut Tx) {
        (self.explore.period, self.explore.month) = (Period::Month, Some(month));
        tx.haptic(Haptic::Selection);
        self.look_again(tx);
    }

    /// The purchases behind the page's figures, in Spending.
    pub fn show_explored(&mut self, tx: &mut Tx) {
        let Some((x, true)) = self.spend() else { return };
        let mut lens = self.whole_lens();
        if let (None, Some(a), Some(b)) = (&lens.from, x.months.first(), x.months.last()) {
            (lens.from, lens.to) = (Some(format!("{a}-01")), Some(format!("{b}-{:02}", month_shape(b).1)));
        }
        self.find_only(lens, tx);
    }

    pub(crate) fn explored(&mut self, ask: Ask, tag: String, x: Spend) {
        let got = &mut self.explore.got;
        got.retain(|(a, ..)| *a != ask);
        if got.len() >= KEPT {
            got.remove(0);
        }
        got.push((ask, tag, x));
        self.explore.trouble = None;
    }

    /// What to ask for next, while the page is open.
    pub(crate) fn next_explore(&self, now: f64) -> Option<Job> {
        let e = &self.explore;
        if *self.nav.top() != Page::Charts || e.asked.is_some() || e.trouble.as_ref().is_some_and(|(_, at)| now < *at) {
            return None;
        }
        let ask = self.exploring();
        let have = e.got.iter().any(|(a, tag, _)| *a == ask && *tag == self.live.tag);
        (!have).then(|| Job::Explore(Box::new(ask)))
    }

    /// Why the page isn't here, if it's Budgy's doing.
    pub fn unexplored(&self) -> Option<&str> {
        self.explore.trouble.as_ref().map(|(code, _)| code.as_str()).or_else(|| self.missed(Part::Spending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::Filter;

    #[test]
    fn the_page_follows_the_filter_and_the_period() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_charts(tx);
        let (all, fresh) = s.spend().map(|(x, f)| (x.clone(), f)).unwrap();
        assert!(fresh && !all.selecting && all.months.len() == 3 && all.totals.selected == all.totals.total);
        let mut sum = 0;
        for who in ["Sam", "Riley"] {
            s.use_lens(Lens::default(), tx);
            s.filter(Filter::Person(who.into()), tx);
            let (x, fresh) = s.spend().unwrap();
            assert!(fresh && x.selecting && x.totals.total == all.totals.total);
            sum += x.totals.selected;
        }
        assert!((sum - all.totals.total).abs() < 30, "a cent or so a Category from rounding");
        s.use_lens(Lens::default(), tx);
        s.use_month("2026-11".into(), tx);
        let (x, fresh) = s.spend().unwrap();
        assert!(fresh && x.months == ["2026-11"]);
        let n = x.count as usize;
        s.show_explored(tx);
        assert_eq!((s.found().0, s.lens.from.as_deref()), (n, Some("2026-11-01")), "the list is what the page counted");
    }

    #[test]
    fn a_filter_with_no_answer_yet_shows_the_last_as_such() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_charts(tx);
        s.filter(Filter::Store("Harbor Coffee".into()), tx);
        assert!(!s.spend().unwrap().1);
    }
}
