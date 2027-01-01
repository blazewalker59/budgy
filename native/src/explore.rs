//! Spending's charts, over its purchases: one filter and one span of months for both. The figures are the server's; the
//! ones with no filter on are kept on the phone.

use rune::{Haptic, Tx};
use serde::{Deserialize, Serialize};

use crate::lens::{Filter, Lens};
use crate::live::{Job, Part};
use crate::model::{Period, Spend, month_name, month_shape, near, next_month};
use crate::slide::{Names, Slide};
use crate::state::{State, Tab};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ask {
    pub lens: Lens,
    pub period: Period,
    /// For one month: which.
    pub month: Option<String>,
}

/// What the chart is of.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chart {
    #[default]
    Categories,
    Accounts,
    Stores,
    Months,
}

impl Chart {
    pub const ALL: [(Chart, &'static str); 4] = [(Chart::Categories, "Categories"), (Chart::Accounts, "Accounts"), (Chart::Stores, "Stores"), (Chart::Months, "Months")];
}

/// How much of the screen the charts have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Size {
    #[default]
    Half,
    Small,
    /// The figures alone.
    Shut,
}

impl Size {
    pub const ALL: [(Size, &'static str); 3] = [(Size::Half, "Half"), (Size::Small, "Small"), (Size::Shut, "Hidden")];
}

/// One answer: what was asked, the moment it's from, and the figures.
pub type Got = (Ask, String, Spend);

pub struct Explore {
    pub period: Period,
    /// The month chosen; this one if none is.
    pub month: Option<String>,
    /// One of the Months tapped, inside or beside the period.
    pub zoom: Option<String>,
    pub chart: Chart,
    /// The charts side by side, while one comes in.
    pub slide: Slide,
    /// How far down each has been scrolled.
    pub tops: [rune::Live<f32>; 4],
    pub size: Size,
    /// How tall the charts are while a finger has the handle.
    pub held: Option<f32>,
    /// The list of periods is open.
    pub choosing: bool,
    /// The purchases from other times are listed too.
    pub others: bool,
    /// What's been heard, the latest last.
    pub got: Vec<Got>,
    /// The one on its way.
    pub asked: Option<Ask>,
    /// Why there's nothing, and when to ask again.
    pub trouble: Option<(String, f64)>,
}

const NAMES: Names = Names { row: "by", each: ["of-Categories", "of-Accounts", "of-Stores", "of-Months"], thick: 2.0, foot: 7.0 };

impl Default for Explore {
    fn default() -> Self {
        Explore {
            period: Period::default(),
            month: None,
            zoom: None,
            chart: Chart::default(),
            slide: Slide::new(NAMES),
            tops: std::array::from_fn(|_| rune::Live::new(0.0)),
            size: Size::default(),
            held: None,
            choosing: false,
            others: false,
            got: vec![],
            asked: None,
            trouble: None,
        }
    }
}

/// What the purchases on screen come to, a month.
#[derive(Clone, Debug, PartialEq)]
pub struct Figures {
    pub spent: i64,
    /// Of everyone's, with a filter on.
    pub of: Option<i64>,
    /// The Targets, or the one Category's own.
    pub target: i64,
    /// It's one Category's.
    pub one: bool,
    /// They're what was asked, not the last there was.
    pub fresh: bool,
}

/// How many answers are kept: going back to one shows it at once.
const KEPT: usize = 24;

fn no_part(l: &Lens, c: Chart) -> bool {
    match c {
        Chart::Categories => l.categories.is_empty(),
        Chart::Accounts => l.accounts.is_empty(),
        Chart::Stores => l.stores.is_empty(),
        Chart::Months => true,
    }
}

/// Only this one; or, if it's among them already, not it.
fn only(all: &mut Vec<String>, x: &str) {
    if all.iter().any(|y| y == x) { all.retain(|y| y != x) } else { *all = vec![x.into()] }
}

impl State {
    fn ask_of(&self, lens: Lens, zoomed: bool) -> Ask {
        let e = &self.explore;
        let zoom = e.zoom.clone().filter(|_| zoomed && lens.from.is_none());
        let period = if zoom.is_some() { Period::Month } else { e.period };
        let month = (period == Period::Month && lens.from.is_none()).then(|| zoom.or_else(|| e.month.clone()).unwrap_or_else(|| self.today.get(..7).unwrap_or_default().into()));
        Ask { lens, period, month }
    }

    /// What the purchases on screen are, asked of the server.
    pub fn exploring(&self) -> Ask {
        self.ask_of(self.whole_lens(), true)
    }

    /// What the chart is of: the same without its own part of the filter, so the rest of it stays when a bar is tapped.
    pub fn charting(&self, chart: Chart) -> Ask {
        let mut lens = self.whole_lens();
        match chart {
            Chart::Categories => lens.categories.clear(),
            Chart::Accounts => lens.accounts.clear(),
            Chart::Stores => lens.stores.clear(),
            Chart::Months => return self.ask_of(lens, false),
        }
        self.ask_of(lens, true)
    }

    fn heard(&self, ask: &Ask) -> Option<&Spend> {
        self.explore.got.iter().rev().find(|(a, ..)| a == ask).map(|(.., x)| x)
    }

    /// The chart's figures, and whether they're what was asked: until the server answers it's the last there was, drawn
    /// as such.
    pub fn spend(&self) -> Option<(&Spend, bool)> {
        self.spend_by(self.explore.chart)
    }

    pub fn spend_by(&self, chart: Chart) -> Option<(&Spend, bool)> {
        let last = || self.explore.got.iter().rev().find(|(a, ..)| no_part(&a.lens, chart));
        self.heard(&self.charting(chart)).map(|x| (x, true)).or_else(|| last().map(|(.., x)| (x, false)))
    }

    /// The one Category on, as the chart beside it already has it.
    fn told(&self) -> Option<Figures> {
        let [name] = self.lens.categories.as_slice() else { return None };
        let x = self.heard(&self.exploring()).or_else(|| self.heard(&self.charting(Chart::Categories)))?;
        let c = x.categories.iter().find(|c| c.name == *name);
        Some(Figures { spent: c.map_or(0, |c| c.selected), of: Some(x.totals.total), target: c.and_then(|c| c.target).unwrap_or(0), one: true, fresh: true })
    }

    pub fn figures(&self) -> Option<Figures> {
        let of = |x: &Spend, fresh| Figures { spent: x.totals.selected, of: x.selecting.then_some(x.totals.total), target: x.totals.target, one: false, fresh };
        self.told().or_else(|| self.heard(&self.exploring()).map(|x| of(x, true))).or_else(|| self.explore.got.last().map(|(.., x)| of(x, false)))
    }

    /// The months asked for, first and last. None when the filter has dates of its own.
    pub fn asked_months(&self) -> Option<(String, String)> {
        let now = self.today.get(..7)?;
        if self.lens.from.is_some() {
            return None;
        }
        let e = &self.explore;
        let one = |m: &String| (m.clone(), m.clone());
        let back = match (&e.zoom, e.period) {
            (Some(m), _) => return Some(one(m)),
            (_, Period::Month) => return Some(one(&e.month.clone().unwrap_or_else(|| now.into()))),
            (_, Period::Three) => 3,
            (_, Period::Six) => 6,
            (_, Period::Twelve) => 12,
        };
        Some((next_month(now, -back), next_month(now, -1)))
    }

    /// How many months the figures are a month of.
    pub fn spend_months(&self) -> usize {
        match (&self.explore.zoom, self.lens.from.is_some()) {
            (None, false) => [1, 3, 6, 12][self.explore.period as usize],
            (Some(_), false) => 1,
            _ => self.heard(&self.exploring()).map_or(1, |x| x.months.len().max(1)),
        }
    }

    /// "Sep to Nov", or the one month.
    pub fn asked_words(&self) -> String {
        self.asked_months().map_or(String::new(), |(a, b)| span(&a, &b, &self.today))
    }

    /// The filter or the period is another: both halves follow.
    pub fn look_again(&mut self, tx: &mut Tx) {
        (self.picked, self.explore.others) = (None, false);
        if self.lens.from.is_some() {
            self.explore.zoom = None;
        }
        self.relist();
        if !self.is_live() {
            for ask in Chart::ALL.map(|c| self.charting(c.0)).into_iter().chain([self.exploring()]) {
                if let Some(x) = crate::demo::spend(&ask) {
                    self.explored(ask, String::new(), x);
                }
            }
        }
        tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        tx.animated();
        self.live_poll(tx);
    }

    /// Sent here from another screen: one month looked at before would hide most of what it's for.
    pub(crate) fn from_elsewhere(&mut self) {
        let e = &mut self.explore;
        (e.zoom, e.month) = (None, None);
        if e.period == Period::Month {
            e.period = Period::default();
        }
    }

    /// The last 3, 6 or 12 whole months, or one.
    pub fn use_span(&mut self, period: Period, month: Option<String>, tx: &mut Tx) {
        let e = &mut self.explore;
        (e.period, e.month, e.zoom, e.choosing) = (period, month, None, false);
        tx.haptic(Haptic::Selection);
        self.look_again(tx);
    }

    pub fn use_chart(&mut self, chart: Chart, tx: &mut Tx) {
        if self.explore.chart != chart {
            self.explore.chart = chart;
            if !self.explore.slide.turning() {
                self.explore.slide.rest(chart as usize);
            }
            if self.is_live() {
                std::thread::spawn(move || crate::store::keep_small("spending-chart", chart as u8));
            }
            tx.haptic(Haptic::Selection);
            // The list is the same one, and stays where it is.
            tx.animated();
            self.live_poll(tx);
        }
    }

    /// A chart coming in is where it was left.
    fn place(&self, i: usize, tx: &mut Tx) {
        if let Some(top) = self.explore.tops.get(i) {
            tx.scroll_to_instant(format!("chart-{i}-scroll"), 0.0, top.get());
        }
    }

    pub(crate) fn slide(s: &mut State) -> &mut Slide {
        &mut s.explore.slide
    }

    /// A name tapped, or the next one asked for aloud: its chart comes in from its side.
    pub fn slide_to(&mut self, to: usize, width: f32, still: bool, tx: &mut Tx) {
        let from = self.explore.chart as usize;
        let Some((chart, _)) = Chart::ALL.get(to).filter(|_| to != from) else { return };
        if !still {
            self.explore.slide.read(width, tx, State::slide);
            self.explore.slide.go(from, to, 0.0, width, tx);
        }
        self.use_chart(*chart, tx);
        self.place(to, tx);
    }

    pub fn charts_down(&mut self, width: f32, tx: &mut Tx) {
        let at = self.explore.chart as usize;
        self.explore.slide.read(width, tx, State::slide);
        self.explore.slide.down(at, width, tx);
        for i in [at.wrapping_sub(1), at + 1] {
            self.place(i, tx);
        }
    }

    /// With Reduce Motion nothing follows the finger: the next one fades in when it's let go.
    pub fn charts_up(&mut self, dx: f32, speed: f32, cancelled: bool, width: f32, still: bool, tx: &mut Tx) {
        let to = self.explore.slide.up(self.explore.chart as usize, dx, speed, cancelled, width, tx);
        if still {
            self.explore.slide.rest(to);
        }
        self.use_chart(Chart::ALL[to].0, tx);
        if still {
            self.place(to, tx);
        }
        tx.animated();
    }

    pub fn use_size(&mut self, size: Size, tx: &mut Tx) {
        self.explore.held = None;
        if self.explore.size != size {
            self.explore.size = size;
            crate::store::keep_small("spending-size", size as u8);
            tx.haptic(Haptic::Selection);
        }
        tx.animated();
    }

    /// As this phone last had them.
    pub(crate) fn recall(&mut self, chart: u8, size: u8) {
        self.explore.chart = Chart::ALL.get(usize::from(chart)).map_or(Chart::default(), |x| x.0);
        self.explore.slide.rest(self.explore.chart as usize);
        self.explore.size = Size::ALL.get(usize::from(size)).map_or(Size::default(), |x| x.0);
    }

    /// A bar: the purchases are only its own, or everyone's again.
    pub fn tap_bar(&mut self, name: &str, tx: &mut Tx) {
        match self.explore.chart {
            Chart::Categories => only(&mut self.lens.categories, name),
            Chart::Accounts => only(&mut self.lens.accounts, name),
            Chart::Stores => only(&mut self.lens.stores, name),
            Chart::Months if self.lens.from.is_some() => self.lens.toggle(Filter::When(format!("{name}-01"), format!("{name}-{:02}", month_shape(name).1))),
            Chart::Months => {
                // The only one there is is on already.
                if self.explore.zoom.is_none() && self.asked_months().is_some_and(|(a, b)| a == b && a == name) {
                    return;
                }
                let e = &mut self.explore;
                e.zoom = if e.zoom.as_deref() == Some(name) { None } else { Some(name.into()) };
            }
        }
        tx.haptic(Haptic::Selection);
        self.look_again(tx);
    }

    pub fn show_others(&mut self, tx: &mut Tx) {
        self.explore.others = true;
        self.relist();
        if self.order == crate::state::Order::Oldest {
            tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        }
        tx.haptic(Haptic::Selection);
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

    /// The ones to keep on the phone.
    pub(crate) fn plain_spend(&self) -> Vec<Got> {
        self.explore.got.iter().filter(|(a, ..)| a.lens == Lens::default()).cloned().collect()
    }

    /// What to ask for next, while it's on screen; and the first before then, so it's there.
    pub(crate) fn next_explore(&self, now: f64) -> Option<Job> {
        let e = &self.explore;
        let here = self.tab == Tab::Spending && !self.nav.can_pop();
        if !(here || self.loaded && e.got.is_empty()) || e.asked.is_some() || e.trouble.as_ref().is_some_and(|(_, at)| now < *at) {
            return None;
        }
        let have = |ask: &Ask| e.got.iter().any(|(a, tag, _)| a == ask && *tag == self.live.tag);
        let (chart, whole) = (self.charting(e.chart), self.exploring());
        if !have(&chart) {
            return Some(Job::Explore(Box::new(chart)));
        }
        // Then the ones beside it, before a finger brings them in; most are the same figures.
        let near = |c: &Chart| (*c as usize).abs_diff(e.chart as usize);
        let mut rest = Chart::ALL.map(|c| c.0);
        rest.sort_by_key(near);
        let told = self.told().is_some();
        let mut asks: Vec<Ask> = rest.into_iter().map(|c| self.charting(c)).collect();
        asks.insert(if told { asks.len() } else { 0 }, whole);
        asks.into_iter().find(|a| !have(a)).map(|a| Job::Explore(Box::new(a)))
    }

    /// Why the charts aren't here, if it's Budgy's doing.
    pub fn unexplored(&self) -> Option<&str> {
        self.explore.trouble.as_ref().map(|(code, _)| code.as_str()).or_else(|| self.missed(Part::Spending))
    }
}

pub fn span(a: &str, b: &str, today: &str) -> String {
    let short = |m: &str| month_name(&format!("{m}-01")).get(..3).unwrap_or("").to_string();
    let year = |m: &str| if near(m, today) { String::new() } else { format!(" ’{}", m.get(2..4).unwrap_or("")) };
    if a == b { format!("{}{}", if year(a).is_empty() { month_name(a).to_string() } else { short(a) }, year(a)) } else { format!("{} to {}", short(a), short(b)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Head;

    fn listed(s: &State) -> Vec<String> {
        s.lines.iter().map(|l| s.purchases.items[l.at].date[..7].to_string()).collect()
    }

    #[test]
    fn both_halves_follow_the_filter_and_the_period() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.tab = Tab::Spending;
        let (all, fresh) = s.spend().map(|(x, f)| (x.clone(), f)).unwrap();
        assert!(fresh && !all.selecting && all.months.len() == 3);
        assert_eq!(s.listed.0 as u32, all.count, "the list is what the charts counted");
        for m in all.every.iter().filter(|m| ["2026-09", "2026-10", "2026-11"].contains(&m.as_str())) {
            s.use_span(Period::Month, Some(m.clone()), tx);
            let (x, fresh) = s.spend().unwrap();
            assert!(fresh && x.months == [m.clone()]);
            assert_eq!(s.listed.0 as u32, x.count, "{m}");
            assert!(listed(&s).iter().all(|d| d == m));
        }
        s.use_span(Period::Three, None, tx);
        let mut sum = 0;
        for who in ["Sam", "Riley"] {
            s.use_lens(Lens::default(), tx);
            s.filter(Filter::Person(who.into()), tx);
            let (x, fresh) = s.spend().unwrap();
            assert!(fresh && x.selecting && s.listed.0 as u32 == x.count);
            sum += s.figures().unwrap().spent;
        }
        assert!((sum - all.totals.total).abs() < 30, "a cent or so a Category from rounding");
    }

    #[test]
    fn a_bar_narrows_the_list_and_leaves_the_others() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        let all = s.spend().unwrap().0.clone();
        s.tap_bar("Groceries", tx);
        assert_eq!(s.spend().unwrap(), (&all, true), "the chart is the same");
        assert!(s.lines.iter().all(|l| s.purchases.items[l.at].category == "Groceries") && !s.lines.is_empty());
        let (f, c) = (s.figures().unwrap(), &all.categories[0]);
        assert_eq!((f.spent, f.target, f.one, f.fresh), (c.total, c.target.unwrap(), true, true));
        // Another takes its place, and again is none.
        s.tap_bar("Kids", tx);
        assert_eq!(s.lens.categories, ["Kids"]);
        // By Account: this Category's, of each.
        s.use_chart(Chart::Accounts, tx);
        let (x, fresh) = s.spend().unwrap();
        assert!(fresh && x.selecting);
        assert!((x.sources.iter().filter_map(|a| a.part).sum::<i64>() - s.figures().unwrap().spent).abs() <= 2);
        s.use_chart(Chart::Categories, tx);
        s.tap_bar("Kids", tx);
        assert!(s.lens.is_empty() && s.figures().unwrap().spent == all.totals.total);
    }

    #[test]
    fn a_month_tapped_is_the_list_and_every_other_chart() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.use_chart(Chart::Months, tx);
        let all = s.spend().unwrap().0.trend.clone();
        s.tap_bar("2026-10", tx);
        assert_eq!(s.spend().unwrap().0.trend, all, "its months stay");
        assert!(listed(&s).iter().all(|d| d == "2026-10"));
        let m = all.iter().find(|m| m.month == "2026-10").unwrap();
        assert!((s.figures().unwrap().spent - m.total).abs() <= 1 && s.figures().unwrap().fresh);
        s.use_chart(Chart::Categories, tx);
        assert_eq!(s.spend().unwrap().0.months, ["2026-10"]);
        s.use_chart(Chart::Months, tx);
        s.tap_bar("2026-10", tx);
        assert!(s.explore.zoom.is_none() && listed(&s).len() > all.len());
        s.tap_bar("2026-10", tx);
        s.show_only(Lens::category("Groceries"), tx);
        assert!(s.explore.zoom.is_none() && listed(&s).iter().any(|d| d != "2026-10"), "not only October's");
    }

    #[test]
    fn what_the_charts_leave_out_is_said_and_can_be_had() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        let total = s.purchases.items.len();
        let now = s.lines.iter().take_while(|l| s.purchases.items[l.at].date.starts_with("2026-12")).count();
        assert!(now > 0 && matches!(s.lines[0].head, Some(Head::Now(_))) && s.lines[now].head == Some(Head::Asked));
        assert_eq!(now + s.listed.0 + s.others, total, "none is lost");
        s.show_others(tx);
        assert_eq!(s.lines.len(), total);
        assert_eq!(s.lines[now + s.listed.0].head, Some(Head::Others));
        // Oldest first ends with this month.
        s.order_by(crate::state::Order::Oldest, tx);
        s.use_span(Period::Three, None, tx);
        assert!(s.lines[0].head == Some(Head::Asked) && listed(&s).last().unwrap() == "2026-12");
        // Nothing in the period: the ones at other times show by themselves.
        s.use_span(Period::Month, Some("2031-01".into()), tx);
        assert!(s.listed.0 == 0 && s.lines.len() == total && s.lines[0].head == Some(Head::Others));
    }

    #[test]
    fn a_filter_with_no_answer_yet_shows_the_last_as_such() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.filter(Filter::Store("Harbor Coffee".into()), tx);
        assert!(!s.spend().unwrap().1 && !s.figures().unwrap().fresh);
        assert!(s.lines.iter().all(|l| s.purchases.items[l.at].store == "Harbor Coffee"), "the list doesn't wait");
    }
}
