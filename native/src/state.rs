//! What the app knows, and what a tap does to it.

use std::collections::HashMap;

use rune::{Haptic, ImpactStrength, Live, Spring, TextEdit, Tx};

use crate::demo;
use crate::model::{Overview, Purchase, Purchases, Sort, Unsorted};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Spending,
}

/// Purchases just put in a Category: what Undo returns, and whether the totals have answered yet.
#[derive(Clone, Debug)]
pub struct Filed {
    pub store: String,
    pub category: String,
    /// What was put there, in cents, as its tile takes it in.
    pub amount: i64,
    /// Each purchase, and where it was.
    was: Vec<(String, String)>,
    /// The pile's own entry, when it came from there.
    pile: Option<Unsorted>,
    /// Everything from the Store goes there, from now on.
    pub always: bool,
    /// The server's own totals are in. Until then the ones on screen aren't given as saved.
    pub confirmed: bool,
    pub at: f64,
}

/// How the months lie side by side while one is being turned to.
pub struct Pager {
    pub x: Live<[f32; 2]>,
    /// The month the row is laid out from; it differs from the one chosen until the slide ends.
    pub from: usize,
    pub grab: f32,
    pub held: bool,
    pub until: Option<f64>,
    thrown: (f32, f32, f64),
}

/// The sheet over a purchase.
pub struct Sheet {
    pub id: String,
    /// Where the purchase was when this opened: its tiles keep their places while one takes it in.
    pub from: String,
    pub every: bool,
    pub note: TextEdit,
    /// The note is being typed: the tiles step aside for the keyboard.
    pub writing: bool,
    /// How far down a finger has it.
    pub y: Live<[f32; 2]>,
    pub closing: Option<f64>,
}

/// A line of Spending: a day, or one of its purchases.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Day(String),
    Purchase(usize),
}

pub struct State {
    pub tab: Tab,
    pub views: HashMap<String, Overview>,
    pub months: Vec<String>,
    pub at: usize,
    pub sort: Sort,
    pub filed: Option<Filed>,
    /// The Store just sorted is still showing where it landed, until then.
    pub landing: Option<f64>,
    pub every: bool,
    pub purchases: Purchases,
    pub query: TextEdit,
    pub only: Option<String>,
    pub lines: Vec<Line>,
    /// Counts the changes to `lines`.
    pub lines_rev: u64,
    pub sheet: Option<Sheet>,
    pub pager: Pager,
}

/// Months settle without a bounce: money shouldn't wobble.
pub const TURN: Spring = Spring::new(0.36, 0.0);
/// Long enough for `TURN` to come to rest.
const SETTLED: f64 = 0.5;
/// How long the demo's server takes to answer.
const DEMO_ANSWER: f64 = 0.3;
/// How long a tile shows what it took before the next Store comes.
const LAND: f64 = 0.75;
/// How long Undo is offered.
const UNDO_FOR: f64 = 7.0;

impl State {
    pub fn demo() -> State {
        let all: Vec<Overview> = serde_json::from_str(include_str!("demo/overview.json")).expect("the demo's months");
        let months: Vec<String> = all.iter().map(|o| o.month.clone()).collect();
        let at = months.len() - 1;
        let mut s = State {
            tab: Tab::Overview,
            at,
            pager: Pager { x: Live::new([0.0; 2]), from: at, grab: 0.0, held: false, until: None, thrown: (0.0, 0.0, 0.0) },
            months,
            views: all.into_iter().map(|o| (o.month.clone(), o)).collect(),
            sort: serde_json::from_str(include_str!("demo/sort.json")).expect("the demo's Stores to sort"),
            filed: None,
            landing: None,
            every: false,
            purchases: serde_json::from_str(include_str!("demo/purchases.json")).expect("the demo's purchases"),
            query: TextEdit::new(""),
            only: None,
            lines: vec![],
            lines_rev: 0,
            sheet: None,
        };
        s.relist();
        s
    }

    pub fn month(&self, i: usize) -> Option<&Overview> {
        self.views.get(self.months.get(i)?)
    }

    /// This month's: whose Targets a tile shows.
    pub fn this_month(&self) -> Option<&Overview> {
        self.views.get(self.sort.today.get(..7)?)
    }

    pub fn purchase(&self, id: &str) -> Option<&Purchase> {
        self.purchases.items.iter().find(|p| p.id == id)
    }

    // ------------------------------------------------------------ Months

    pub fn turning(&self) -> bool {
        self.pager.held || self.pager.until.is_some()
    }

    fn rest_x(&self, width: f32) -> f32 {
        -(self.at as f32 - self.pager.from as f32) * width
    }

    pub fn turn_to(&mut self, i: usize, width: f32, still: bool, tx: &mut Tx) {
        if i >= self.months.len() || i == self.at {
            return;
        }
        if self.pager.until.is_none() {
            self.pager.grab = 0.0;
        }
        self.at = i;
        tx.haptic(Haptic::Selection);
        self.settle(width, 0.0, still, tx);
    }

    fn settle(&mut self, width: f32, speed: f32, still: bool, tx: &mut Tx) {
        let to = self.rest_x(width);
        self.pager.held = false;
        if still {
            self.rest();
            return;
        }
        let now = tx.clock();
        self.pager.thrown = (self.pager.grab - to, speed, now);
        self.pager.x.set_with_velocity([to, 0.0], [speed, 0.0]);
        self.pager.until = Some(now + SETTLED);
        tx.wake_at(now + SETTLED);
    }

    fn rest(&mut self) {
        (self.pager.from, self.pager.until, self.pager.grab) = (self.at, None, 0.0);
        self.pager.x.snap([0.0; 2]);
    }

    pub fn drag_down(&mut self, width: f32, tx: &mut Tx) {
        // A month still sliding is caught where it is.
        let off = match self.pager.until {
            Some(_) => {
                let (x, v, t) = self.pager.thrown;
                TURN.sample(x, v, 0.0, (tx.clock() - t).max(0.0) as f32).0
            }
            None => 0.0,
        };
        self.pager.grab = self.rest_x(width) + off;
        (self.pager.held, self.pager.until) = (true, None);
        self.pager.x.snap([self.pager.grab, 0.0]);
    }

    /// Past the first or last month it gives, but less and less.
    fn give(&self, dx: f32) -> f32 {
        let past = (self.at == 0 && dx > 0.0) || (self.at + 1 == self.months.len() && dx < 0.0);
        if past { dx * 0.3 } else { dx }
    }

    pub fn drag_move(&mut self, dx: f32) {
        self.pager.x.snap([self.pager.grab + self.give(dx), 0.0]);
    }

    pub fn drag_up(&mut self, dx: f32, speed: f32, cancelled: bool, width: f32, still: bool, tx: &mut Tx) {
        self.pager.grab += self.give(dx);
        let thrown = speed.abs() > 350.0 && speed * dx > 0.0;
        if !cancelled && dx.abs() > 12.0 && (thrown || dx.abs() > width * 0.4) {
            let to = self.at as i64 - dx.signum() as i64;
            if (0..self.months.len() as i64).contains(&to) {
                self.at = to as usize;
                tx.haptic(Haptic::Selection);
            }
        }
        self.settle(width, speed, still, tx);
    }

    // ------------------------------------------------------------ Categories

    /// The Store on top of the pile goes to `category`, with all its purchases and any to come.
    pub fn sort_top(&mut self, category: &str, tx: &mut Tx) {
        // The one still landing is done: this tap is for the next.
        self.landed();
        let Some(top) = self.sort.stores.first().cloned() else { return };
        let ids = |p: &&Purchase| p.store.eq_ignore_ascii_case(&top.store) && p.category == demo::UNSORTED;
        let was = self.purchases.items.iter().filter(ids).map(|p| (p.id.clone(), p.category.clone())).collect();
        self.landing = Some(tx.clock() + LAND);
        tx.wake_at(tx.clock() + LAND);
        self.file(
            Filed {
                store: top.store.clone(),
                category: category.into(),
                amount: top.spent,
                was,
                pile: Some(top),
                always: true,
                confirmed: false,
                at: tx.clock(),
            },
            tx,
        );
    }

    /// One purchase goes to `category`, and only it.
    pub fn move_one(&mut self, id: &str, category: &str, tx: &mut Tx) {
        let Some(p) = self.purchase(id).cloned() else { return };
        // One tap is one Move: the sheet is on its way out.
        if self.sheet.as_ref().is_some_and(|s| s.closing.is_some()) {
            return;
        }
        if p.category == category {
            return self.close_sheet();
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.closing = Some(tx.clock() + LAND);
            tx.wake_at(tx.clock() + LAND);
        }
        let filed = Filed {
            store: p.store,
            category: category.into(),
            amount: p.amount,
            was: vec![(p.id, p.category)],
            pile: None,
            always: false,
            confirmed: false,
            at: tx.clock(),
        };
        self.file(filed, tx);
    }

    /// "Always": the rest of that Store's follow the purchase just Moved.
    pub fn always(&mut self, tx: &mut Tx) {
        self.answered();
        let Some(mut filed) = self.filed.take().filter(|f| !f.always) else { return };
        // Moves of their own stay as the exceptions they are.
        let rest = |p: &&Purchase| p.store.eq_ignore_ascii_case(&filed.store) && p.moved.is_none() && p.category != filed.category;
        let more: Vec<(String, String)> = self.purchases.items.iter().filter(rest).map(|p| (p.id.clone(), p.category.clone())).collect();
        self.carry(&more, &filed.category.clone());
        filed.was.extend(more);
        if let Some(i) = self.sort.stores.iter().position(|u| u.store.eq_ignore_ascii_case(&filed.store)) {
            filed.pile = Some(self.sort.stores.remove(i));
        }
        (filed.always, filed.at) = (true, tx.clock());
        self.filed = Some(filed);
        tx.haptic(Haptic::Notify(rune::HapticOutcome::Success));
        tx.wake_at(tx.clock() + UNDO_FOR);
    }

    fn file(&mut self, filed: Filed, tx: &mut Tx) {
        self.answered();
        // The list says so at once; the totals wait for the server's.
        for (id, _) in &filed.was {
            if let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == *id) {
                p.category = filed.category.clone();
            }
        }
        self.filed = Some(filed);
        self.every = false;
        self.relist();
        tx.haptic(Haptic::Impact(ImpactStrength::Light));
        tx.wake_at(tx.clock() + DEMO_ANSWER);
    }

    pub fn undo(&mut self, tx: &mut Tx) {
        self.answered();
        let Some(filed) = self.filed.take() else { return };
        for (id, category) in &filed.was {
            self.carry(&[(id.clone(), filed.category.clone())], category);
        }
        let still_there = self.landing.take().is_some();
        if let Some(pile) = filed.pile.filter(|_| !still_there) {
            self.sort.stores.insert(0, pile);
        }
        self.relist();
        tx.haptic(Haptic::Selection);
    }

    /// Purchases, and the money they are, from where each is to `to`.
    fn carry(&mut self, ids: &[(String, String)], to: &str) {
        for (id, from) in ids {
            let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == *id) else { continue };
            p.category = to.into();
            demo::moved(&mut self.views, p, from, to);
        }
        self.relist();
    }

    /// The demo's server answers with its totals.
    fn answered(&mut self) -> bool {
        let Some(filed) = self.filed.as_mut().filter(|f| !f.confirmed) else { return false };
        filed.confirmed = true;
        let (was, to) = (filed.was.clone(), filed.category.clone());
        self.carry(&was, &to);
        true
    }

    fn landed(&mut self) -> bool {
        let up = self.landing.take().is_some();
        if up && !self.sort.stores.is_empty() {
            self.sort.stores.remove(0);
        }
        up
    }

    pub fn skip_top(&mut self) {
        self.landed();
        self.every = false;
        if self.sort.stores.len() > 1 {
            self.sort.stores.rotate_left(1);
        }
    }

    // ------------------------------------------------------------ A purchase's sheet

    pub fn open_sheet(&mut self, id: &str, tx: &mut Tx) {
        let Some(p) = self.purchase(id) else { return };
        let (from, note) = (p.category.clone(), TextEdit::new(p.note.clone().unwrap_or_default()));
        self.sheet = Some(Sheet { id: id.into(), from, every: false, note, writing: false, y: Live::new([0.0; 2]), closing: None });
        tx.blur();
    }

    pub fn close_sheet(&mut self) {
        self.save_note();
        self.sheet = None;
    }

    /// What's typed is the purchase's note, or none if it's empty.
    pub fn save_note(&mut self) {
        let Some(sheet) = &self.sheet else { return };
        let (id, note) = (sheet.id.clone(), Some(sheet.note.text.trim().to_string()).filter(|n| !n.is_empty()));
        let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == id) else { return };
        if p.note != note {
            p.note = note;
            self.relist();
        }
    }

    pub fn writing(&mut self, on: bool) {
        if !on {
            self.save_note();
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.writing = on;
        }
    }

    /// The Category whose tile is taking money in just now.
    pub fn taking(&self) -> Option<&Filed> {
        let seen = self.landing.is_some() || self.sheet.as_ref().is_some_and(|s| s.closing.is_some());
        self.filed.as_ref().filter(|_| seen)
    }

    /// A Store just sorted, when the sorting card is there to say so and offer Undo, not the bar over it.
    pub fn sorted_here(&self) -> Option<&Filed> {
        let card = self.tab == Tab::Overview && self.at + 1 == self.months.len() && !self.sort.stores.is_empty();
        self.filed.as_ref().filter(|d| card && d.always && d.pile.is_some())
    }

    // ------------------------------------------------------------ Spending

    /// Only one Category's purchases, from its line on Overview.
    pub fn show_only(&mut self, category: &str, tx: &mut Tx) {
        (self.tab, self.only) = (Tab::Spending, Some(category.into()));
        self.query = TextEdit::new("");
        self.relist();
        tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
    }

    /// What the search and the filter leave, by day.
    pub fn relist(&mut self) {
        let q = self.query.text.trim().to_lowercase();
        let has = |p: &Purchase| {
            let words = [Some(&p.store), Some(&p.category), p.note.as_ref()];
            q.is_empty() || words.into_iter().flatten().any(|w| w.to_lowercase().contains(&q))
        };
        self.lines.clear();
        self.lines_rev += 1;
        let mut day = "";
        for (i, p) in self.purchases.items.iter().enumerate() {
            if self.only.as_ref().is_some_and(|c| *c != p.category) || !has(p) {
                continue;
            }
            if p.date != day {
                day = &p.date;
                self.lines.push(Line::Day(p.date.clone()));
            }
            self.lines.push(Line::Purchase(i));
        }
    }

    // ------------------------------------------------------------ The clock

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let now = tx.clock();
        let mut changed = false;
        if let Some(t) = self.pager.until {
            if now >= t {
                self.rest();
                tx.instant();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        if let Some(t) = self.landing {
            if now >= t {
                changed |= self.landed();
                tx.animated();
            } else {
                tx.wake_at(t);
            }
        }
        if let Some(t) = self.sheet.as_ref().and_then(|s| s.closing) {
            if now >= t {
                self.close_sheet();
                tx.animated();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        if let Some((at, confirmed)) = self.filed.as_ref().map(|f| (f.at, f.confirmed)) {
            let next = at + if confirmed { UNDO_FOR } else { DEMO_ANSWER };
            if now < next {
                tx.wake_at(next);
            } else {
                if confirmed {
                    self.filed = None;
                } else {
                    self.answered();
                    tx.wake_at(at + UNDO_FOR);
                }
                tx.animated();
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spent(s: &State, name: &str) -> i64 {
        s.this_month().unwrap().categories.iter().find(|c| c.name == name).map_or(0, |c| c.spent)
    }

    #[test]
    fn a_store_leaves_the_pile_and_its_category_takes_it_in() {
        let mut s = State::demo();
        let (pile, before) = (s.sort.stores.len(), spent(&s, "Shopping"));
        let top = s.sort.stores[0].clone();
        s.sort_top("Shopping", &mut Tx::at(1.0));
        assert_eq!(spent(&s, "Shopping"), before, "no total is given before the server's");
        s.poll(&mut Tx::at(1.0 + DEMO_ANSWER));
        assert_eq!(spent(&s, "Shopping"), before + top.spent);
        s.poll(&mut Tx::at(1.0 + LAND));
        assert_eq!(s.sort.stores.len(), pile - 1);
        assert!(s.sorted_here().is_some());
        s.tab = Tab::Spending;
        assert!(s.sorted_here().is_none(), "the bar offers Undo where the card isn't");
    }

    #[test]
    fn undo_puts_everything_back_whenever_its_tapped() {
        for after in [0.0, DEMO_ANSWER, LAND, 3.0] {
            let mut s = State::demo();
            let (sort, views, items) = (s.sort.clone(), s.views.clone(), s.purchases.items.clone());
            s.sort_top("Household", &mut Tx::at(1.0));
            s.poll(&mut Tx::at(1.0 + after));
            s.poll(&mut Tx::at(1.0 + after));
            s.undo(&mut Tx::at(1.0 + after));
            assert_eq!(s.sort, sort, "{after}");
            assert_eq!(s.purchases.items, items, "{after}");
            for (m, o) in &views {
                assert_eq!(s.views[m].everyday, o.everyday);
                for c in &o.categories {
                    let now = s.views[m].categories.iter().find(|x| x.name == c.name).unwrap();
                    assert_eq!((now.spent, now.purchases), (c.spent, c.purchases), "{m} {} {after}", c.name);
                }
            }
        }
    }

    #[test]
    fn quick_taps_each_file_the_store_shown() {
        let mut s = State::demo();
        let first: Vec<String> = s.sort.stores.iter().take(3).map(|u| u.store.clone()).collect();
        for (i, store) in first.iter().enumerate() {
            s.sort_top("Kids", &mut Tx::at(1.0 + i as f64 * 0.1));
            assert_eq!(s.filed.as_ref().unwrap().store, *store);
        }
        s.poll(&mut Tx::at(9.0));
        assert!(s.purchases.items.iter().filter(|p| first.contains(&p.store)).all(|p| p.category == "Kids"));
    }

    #[test]
    fn always_takes_the_rest_of_the_store_and_undo_returns_them() {
        let mut s = State::demo();
        let items = s.purchases.items.clone();
        let p = items.iter().find(|p| p.store == "Luna Tacos").unwrap();
        s.move_one(&p.id, "Kids", &mut Tx::at(1.0));
        assert_eq!(s.purchases.items.iter().filter(|x| x.store == p.store && x.category == "Kids").count(), 1);
        s.poll(&mut Tx::at(2.0));
        s.always(&mut Tx::at(2.0));
        assert!(s.purchases.items.iter().filter(|x| x.store == p.store).all(|x| x.category == "Kids"));
        s.undo(&mut Tx::at(3.0));
        assert_eq!(s.purchases.items, items);
    }

    #[test]
    fn the_sheet_stays_until_the_tile_has_taken_it_and_takes_one_tap() {
        let mut s = State::demo();
        let p = s.purchases.items.iter().find(|p| p.store == "Corner Pantry").unwrap().clone();
        s.open_sheet(&p.id, &mut Tx::at(0.5));
        s.move_one(&p.id, "Household", &mut Tx::at(1.0));
        s.move_one(&p.id, "Kids", &mut Tx::at(1.1));
        assert_eq!(s.purchase(&p.id).unwrap().category, "Household");
        assert!(s.sheet.is_some() && s.taking().is_some());
        s.poll(&mut Tx::at(1.0 + LAND));
        assert!(s.sheet.is_none());
    }

    #[test]
    fn a_note_is_kept_however_the_sheet_goes_and_emptying_it_removes_it() {
        let mut s = State::demo();
        let id = s.purchases.items[0].id.clone();
        for (typed, kept) in [("  Gift ", Some("Gift")), ("Gift for Theo", Some("Gift for Theo")), ("  ", None)] {
            s.open_sheet(&id, &mut Tx::at(0.5));
            s.writing(true);
            s.sheet.as_mut().unwrap().note = TextEdit::new(typed);
            s.close_sheet();
            assert_eq!(s.purchase(&id).unwrap().note.as_deref(), kept);
        }
    }
}
