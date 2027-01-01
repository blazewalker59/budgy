//! Overview's charts: which one shows, and how far into it a person has gone. Every figure is the server's; this only
//! picks among them.

use rune::{Haptic, Tx};

use crate::lens::Lens;
use crate::model::{CategoryRow, CategoryStore, Overview, RingSlice};
use crate::slide::{Names, Slide};
use crate::state::State;
use crate::ui::stage::{self, Touched};

pub const TABS: [(&str, &str); 4] = [("pace", "Pace"), ("where", "Where it went"), ("days", "Day by day"), ("flow", "Flow")];

pub const NAMES: Names = Names { row: "card-tabs", each: ["card-pace", "card-where", "card-days", "card-flow"], thick: 3.0, foot: 4.0 };

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub tab: usize,
    /// The slice brought forward, a Category inside one of several, and a Store of its.
    pub open: Option<String>,
    pub inner: Option<String>,
    pub store: Option<String>,
    /// All of its list, not only the first few.
    pub all: bool,
    /// The day under a finger on Pace, from 0.
    pub day: Option<usize>,
    /// The day chosen on the calendar, from 0.
    pub picked: Option<usize>,
    pub flow: Option<Touched>,
}

impl Card {
    /// The same chart, with nothing picked.
    pub fn let_go(&mut self) {
        *self = Card { tab: self.tab, ..Card::default() };
    }

    pub fn slice<'a>(&self, o: &'a Overview) -> Option<&'a RingSlice> {
        o.rings.slices.iter().find(|x| Some(&x.name) == self.open.as_ref())
    }

    /// The Category looked into: the slice's own, or the one chosen inside it.
    pub fn category<'a>(&self, o: &'a Overview) -> Option<&'a CategoryRow> {
        let slice = self.slice(o)?;
        let name = match (&self.inner, slice.holds.as_slice()) {
            (Some(x), _) => x,
            (None, [one]) => one,
            _ => return None,
        };
        o.categories.iter().find(|c| c.name == *name)
    }

    pub fn store<'a>(&self, o: &'a Overview) -> Option<&'a CategoryStore> {
        self.category(o)?.stores.iter().find(|x| Some(&x.store) == self.store.as_ref())
    }
}

impl State {
    /// Whether the slice in front is only part of its Categories: a Store's rule gave some of them another Tag.
    fn card_split(&self, o: &Overview) -> Option<crate::model::Tag> {
        let x = self.card.slice(o)?;
        let whole: i64 = o.categories.iter().filter(|c| x.holds.contains(&c.name)).map(|c| c.spent).sum();
        (whole != x.value).then_some(x.tag)
    }

    /// A Category of the slice in front, as much of it as the slice holds.
    pub fn card_part(&self, o: &Overview, name: &str) -> Option<CategoryRow> {
        let mut c = o.categories.iter().find(|c| c.name == name)?.clone();
        let Some(tag) = self.card_split(o) else { return Some(c) };
        for x in &mut c.stores {
            let its: Vec<&crate::model::Purchase> = x.ids.iter().filter_map(|id| self.purchase(id)).collect();
            if its.len() == x.ids.len() {
                x.amount = its.iter().filter(|p| p.tag == tag).map(|p| p.amount).sum();
                x.ids = its.into_iter().filter(|p| p.tag == tag).map(|p| p.id.clone()).collect();
            }
        }
        c.stores.retain(|x| !x.ids.is_empty());
        c.stores.sort_by_key(|x| std::cmp::Reverse(x.amount));
        (c.spent, c.purchases) = (c.stores.iter().map(|x| x.amount).sum(), c.stores.iter().map(|x| x.ids.len() as u32).sum());
        Some(c)
    }

    /// The Category looked into, and the Store in it, as much of them as the slice holds.
    pub fn card_in(&self, o: &Overview) -> (Option<CategoryRow>, Option<CategoryStore>) {
        let c = self.card.category(o).and_then(|c| self.card_part(o, &c.name));
        let x = c.as_ref().and_then(|c| c.stores.iter().find(|x| Some(&x.store) == self.card.store.as_ref())).cloned();
        (c, x)
    }

    /// It opens on the chart last shown.
    fn keep_card(&self) {
        let tab = self.card.tab;
        if self.is_live() {
            std::thread::spawn(move || crate::store::keep_chart(tab));
        }
    }

    pub fn turn_card(&mut self, to: usize, tx: &mut Tx) {
        if to >= TABS.len() || to == self.card.tab {
            return;
        }
        self.card.tab = to;
        if !self.card_slide.turning() {
            self.card_slide.rest(to);
        }
        self.card.let_go();
        self.keep_card();
        tx.haptic(Haptic::Selection);
        tx.animated();
    }

    pub(crate) fn card_slide(s: &mut State) -> &mut Slide {
        &mut s.card_slide
    }

    /// A name tapped: its chart comes in from its side.
    pub fn slide_card(&mut self, to: usize, width: f32, still: bool, tx: &mut Tx) {
        if !still && to < TABS.len() && to != self.card.tab {
            self.card_slide.read(width, tx, State::card_slide);
            self.card_slide.go(self.card.tab, to, 0.0, width, tx);
        }
        self.turn_card(to, tx);
    }

    pub fn card_down(&mut self, width: f32, tx: &mut Tx) {
        self.card_slide.read(width, tx, State::card_slide);
        self.card_slide.down(self.card.tab, width, tx);
    }

    pub fn card_up(&mut self, dx: f32, speed: f32, cancelled: bool, width: f32, still: bool, tx: &mut Tx) {
        let to = self.card_slide.up(self.card.tab, dx, speed, cancelled, width, tx);
        if still {
            self.card_slide.rest(to);
        }
        self.turn_card(to, tx);
        tx.animated();
    }

    /// A slice comes forward, or goes back if it was.
    pub fn open_slice(&mut self, name: Option<String>, tx: &mut Tx) {
        let name = name.filter(|n| Some(n) != self.card.open.as_ref());
        if name.is_none() && self.card.open.is_none() {
            return;
        }
        self.card = Card { tab: self.card.tab, open: name, ..Card::default() };
        tx.animated();
        tx.haptic(Haptic::Selection);
        stage::wake(tx);
    }

    /// The same, as a finger goes round: it never closes one.
    pub fn sweep_slice(&mut self, name: &str, tx: &mut Tx) {
        if self.card.open.as_deref() != Some(name) {
            self.open_slice(Some(name.into()), tx);
        }
    }

    /// One step out: from a Store's purchases, to its Category's, to the slice's, to all of it.
    pub fn card_back(&mut self, tx: &mut Tx) {
        self.card.all = false;
        if self.card.store.take().is_none() && self.card.inner.take().is_none() {
            self.card.open = None;
        }
        tx.haptic(Haptic::Selection);
        stage::wake(tx);
    }

    /// What the card is into, as Spending's filters, in its month.
    pub fn card_lens(&self, o: &Overview) -> Lens {
        let mut lens = Lens::default();
        match (self.card.category(o), self.card.slice(o)) {
            (Some(c), _) => lens.categories = vec![c.name.clone()],
            (None, Some(x)) => lens.categories = x.holds.clone(),
            _ => {}
        }
        if let Some(x) = self.card.store(o) {
            lens.stores = vec![x.store.clone()];
        }
        let mut lens = self.in_month(o, lens);
        if let Some(tag) = self.card_split(o) {
            lens.tags = vec![tag];
        }
        lens
    }

    /// The everyday purchases of a day, as the server counts them, largest first.
    pub fn on_day(&self, o: &Overview, date: &str) -> Vec<&crate::model::Purchase> {
        let ids: std::collections::HashSet<&String> = o.categories.iter().flat_map(|c| &c.stores).flat_map(|x| &x.ids).collect();
        let mut all: Vec<_> = self.purchases.items.iter().filter(|p| p.date == date && ids.contains(&p.id)).collect();
        all.sort_by_key(|p| std::cmp::Reverse(p.amount));
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The months the demo has every purchase of.
    fn listed(s: &State) -> Vec<Overview> {
        let oldest = s.purchases.items.last().unwrap().date[..7].to_string();
        let all: Vec<Overview> = s.views.values().filter(|o| o.month > oldest).cloned().collect();
        assert!(all.len() > 1);
        all
    }

    #[test]
    fn a_slice_opens_to_its_stores_and_they_to_their_purchases_to_the_cent() {
        let mut s = State::demo();
        let tx = &mut Tx::at(1.0);
        for o in listed(&s) {
            for x in &o.rings.slices {
                s.card = Card::default();
                s.open_slice(Some(x.name.clone()), tx);
                let mut sum = 0;
                for name in &x.holds {
                    s.card.inner = (x.holds.len() > 1).then(|| name.clone());
                    let c = s.card.category(&o).unwrap().clone();
                    assert_eq!(c.stores.iter().map(|y| y.amount).sum::<i64>(), c.spent, "{} {}", o.month, c.name);
                    for y in &c.stores {
                        assert_eq!(y.ids.iter().map(|id| s.purchase(id).unwrap().amount).sum::<i64>(), y.amount);
                    }
                    sum += c.spent;
                }
                assert_eq!(sum, x.value);
            }
        }
    }

    #[test]
    fn back_goes_out_a_step_at_a_time() {
        let mut s = State::demo();
        let tx = &mut Tx::at(1.0);
        let o = s.this_month().unwrap().clone();
        s.open_slice(Some("Groceries".into()), tx);
        s.card.store = Some(o.categories.iter().find(|c| c.name == "Groceries").unwrap().stores[0].store.clone());
        let l = s.card_lens(&o);
        assert_eq!((l.categories.len(), l.stores.len(), l.from.as_deref(), l.to.as_deref()), (1, 1, Some("2026-12-01"), Some("2026-12-31")));
        s.card_back(tx);
        assert!(s.card.store.is_none() && s.card.open.is_some());
        s.card_back(tx);
        assert!(s.card.open.is_none());
        s.open_slice(Some("Kids".into()), tx);
        s.open_slice(Some("Kids".into()), tx);
        assert!(s.card.open.is_none(), "a second tap closes it");
    }

    #[test]
    fn a_days_purchases_come_to_what_the_chart_has_for_it() {
        let s = State::demo();
        for o in &listed(&s) {
            for (i, sum) in o.pace.daily.iter().enumerate() {
                let date = format!("{}-{:02}", o.month, i + 1);
                assert_eq!(s.on_day(o, &date).iter().map(|p| p.amount).sum::<i64>(), *sum, "{date}");
            }
        }
    }

    /// A Store's rule made some of a Category another Tag: each slice holds its own part of it, to the cent.
    #[test]
    fn a_category_in_two_slices_shows_each_its_own() {
        use crate::model::Tag;
        let mut s = State::demo();
        for p in s.purchases.items.iter_mut().filter(|p| p.store == "Little Sprouts") {
            p.tag = Tag::Need;
        }
        let mut o = listed(&s).into_iter().find(|o| o.month == "2026-12").unwrap();
        let at = o.rings.slices.iter().position(|x| x.name == "Kids").unwrap();
        let kids = o.categories.iter().find(|c| c.name == "Kids").unwrap();
        let need = kids.stores.iter().find(|x| x.store == "Little Sprouts").unwrap().amount;
        let (mut part, all) = (o.rings.slices[at].clone(), kids.spent);
        (part.name, part.tag, part.value) = ("Kids · Need".into(), Tag::Need, need);
        o.rings.slices[at].value = all - need;
        o.rings.slices.push(part);
        for (name, tag, value) in [("Kids", Tag::Nice, all - need), ("Kids · Need", Tag::Need, need)] {
            s.card = Card { open: Some(name.into()), ..Card::default() };
            let c = s.card_in(&o).0.unwrap();
            assert_eq!((c.spent, c.stores.iter().map(|x| x.amount).sum::<i64>()), (value, value));
            let l = s.card_lens(&o);
            assert_eq!((l.categories, l.tags), (vec!["Kids".to_string()], vec![tag]));
        }
    }
}
