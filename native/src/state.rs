//! What the app knows, and what a tap does to it.

use std::collections::HashMap;

use rune_kit_core::shell::NavigationStackState;

use rune::{Haptic, ImpactStrength, Spring, TextEdit, Tx};

use crate::house::{Asking, House};
use crate::lens::{Lens, Saved};
use crate::demo;
use crate::live::{Auth, Live, Save};
use crate::model::{Accounts, Choice, Overview, Plan, Purchase, Purchases, Rules, Sort, Tag};
use crate::plan::{Edited, Form};
use crate::rules::Editing;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Overview,
    Spending,
    Plan,
    Accounts,
}

/// A purchase as it was, for Undo.
#[derive(Clone, Debug)]
struct Was {
    id: String,
    category: String,
    moved: Option<String>,
    tag: Tag,
}

impl Was {
    fn of(p: &Purchase) -> Was {
        Was { id: p.id.clone(), category: p.category.clone(), moved: p.moved.clone(), tag: p.tag }
    }
}

/// What's on the screen under the tab bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Page {
    Tabs,
    Rules,
    /// One Category, one bill, or the pay, from Plan.
    Category,
    Bill,
    Pay,
    /// One Account.
    Account,
    /// The Household, this person's phones, and the way out.
    House,
    /// The bank connections.
    Banks,
    /// How each Account updates.
    Updates,
    /// What net worth is made of, or one kind of Account.
    Worth,
    /// Purchases that may be here twice.
    Twins,
    /// What the bank's own Categories mean.
    Names,
    /// Setup's steps, which Categories there are, and the first Targets.
    Setup,
    Tidy,
    Firsts,
    /// This person's tokens for Agents.
    Agents,
}

/// The purchase just given a Category: what Undo returns, and whether the totals have answered yet.
#[derive(Clone, Debug)]
pub struct Filed {
    pub id: String,
    pub store: String,
    pub category: String,
    /// In cents, as its tile takes it in.
    pub amount: i64,
    /// It, and with "Always" the rest of its Store's.
    was: Vec<Was>,
    /// From Overview's card, which offers Undo itself.
    on_card: bool,
    /// Where its Store always went before, if anywhere.
    rule: Option<String>,
    /// Asked for apart: everything from the Store goes there, from now on.
    pub always: bool,
    /// The server's own totals are in. Until then the ones on screen aren't given as saved.
    pub confirmed: bool,
    pub at: f64,
}

/// How the months lie side by side while one is being turned to.
pub struct Pager {
    pub x: rune::Live<[f32; 2]>,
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
    pub y: rune::Live<[f32; 2]>,
    pub closing: Option<f64>,
}

/// How Spending is ordered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    #[default]
    Newest,
    Oldest,
    Largest,
    Smallest,
    Store,
}

impl Order {
    pub const ALL: [Order; 5] = [Order::Newest, Order::Oldest, Order::Largest, Order::Smallest, Order::Store];

    pub fn name(self) -> &'static str {
        match self {
            Order::Newest => "Newest",
            Order::Oldest => "Oldest",
            Order::Largest => "Largest",
            Order::Smallest => "Smallest",
            Order::Store => "Store",
        }
    }

    /// Purchases of a day stand together, under it.
    pub fn by_day(self) -> bool {
        matches!(self, Order::Newest | Order::Oldest)
    }
}

/// A line of Spending: which purchase, and what it says of its day.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub at: usize,
    /// It says the day: the day's first, or any when they aren't in order of days.
    pub dated: bool,
    /// What its day comes to here, on the second of two or more.
    pub sum: Option<i64>,
    /// Over it: what these and the ones after it are, when the list has more than one part.
    pub head: Option<Head>,
}

/// A part of Spending's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    /// This month so far, which the charts' whole months leave out, and what it comes to.
    Now(i64),
    /// The charts' own months.
    Asked,
    /// Any other time.
    Others,
}

pub struct State {
    pub live: Live,
    /// The Household's day.
    pub today: String,
    /// The purchases are here, not only the totals.
    pub loaded: bool,
    /// What the Household's reads were at when each month was read.
    pub tags: HashMap<String, String>,
    /// Where Stores always go; None from a server that doesn't say yet.
    pub rules: Option<Rules>,
    pub nav: NavigationStackState<Page>,
    /// The rule being looked at or made.
    pub editing: Option<Editing>,
    /// The rule just changed, for Undo.
    pub ruled: Option<crate::rules::Ruled>,
    pub plan: Option<Plan>,
    pub accounts: Option<Accounts>,
    pub house: Option<House>,
    /// The token of an invitation that was opened in the app, until it can be read.
    pub invitation: Option<String>,
    /// None from a server that doesn't have them for phones yet.
    pub banks: Option<crate::banks::Banks>,
    pub updates: Option<crate::updates::Updates>,
    pub setup: Option<crate::setup::Setup>,
    pub agents: Option<crate::setup::Agents>,
    /// Categories on their way to a first Target.
    pub firsts: Vec<crate::setup::First>,
    /// A Household about to be started.
    pub starting: Option<crate::setup::StartForm>,
    pub asking: Asking,
    /// Accounts shows Money in, not the Accounts.
    pub on_money: bool,
    /// What the big chart on Accounts is of: net worth, what's held, what's owed.
    pub side: usize,
    /// The day of a line under the finger; it goes with the finger.
    pub held: Option<usize>,
    /// A list on Accounts is open to its end: the closed ones, or an Account's Balances.
    pub all_held: bool,
    /// Plan shows its bills, not the Budget.
    pub on_bills: bool,
    /// The kind of Account open on net worth's page.
    pub kind: Option<String>,
    /// Bills go by date, not by how often.
    pub by_date: bool,
    /// Which of the Plan's spans a typical month averages.
    pub span: usize,
    /// The Category or bill whose page is open.
    pub looking: String,
    /// The month of a chart under the finger, or last was.
    pub picked: Option<usize>,
    /// Plan shows the Categories with nothing in them too.
    pub empty_too: bool,
    pub form: Option<Form>,
    /// The change to Plan just made, for Undo.
    pub edited: Option<Edited>,
    pub tab: Tab,
    pub views: HashMap<String, Overview>,
    pub months: Vec<String>,
    pub at: usize,
    /// The purchases still Uncategorized, newest first but for those put off.
    pub to_categorize: Vec<String>,
    /// Every Category there is to choose.
    pub choices: Vec<Choice>,
    pub filed: Option<Filed>,
    /// The purchase just categorized is still showing where it landed, until then.
    pub landing: Option<f64>,
    pub every: bool,
    pub purchases: Purchases,
    pub query: TextEdit,
    /// What Spending is narrowed to, besides the search.
    pub lens: Lens,
    /// Overview's own.
    pub glance: crate::glance::Glance,
    /// What Plan reads only when it's looked at.
    pub looks: crate::looks::Looks,
    /// Spending's charts.
    pub explore: crate::explore::Explore,
    /// The ones kept; None from a server that doesn't say yet.
    pub lenses: Option<Vec<Saved>>,
    pub order: Order,
    /// The list of orders is open.
    pub ordering: bool,
    pub lines: Vec<Line>,
    /// How many of them are in the charts' months, and what they come to.
    pub listed: (usize, i64),
    /// How many more it finds at other times.
    pub others: usize,
    /// A date in the list says its year.
    pub dated_far: bool,
    /// Counts the changes to `lines`.
    pub lines_rev: u64,
    pub sheet: Option<Sheet>,
    /// Search is open, over any tab, and what's typed in it.
    pub searching: bool,
    pub find: TextEdit,
    /// Overview's charts: which, and how far into it.
    pub card: crate::card::Card,
    /// The Accounts said to be behind that someone has dismissed.
    pub behind_seen: String,
    /// The list of months is open.
    pub choosing_month: bool,
    pub pager: Pager,
    /// The same, for the charts in Overview's card.
    pub card_slide: crate::slide::Slide,
}

/// Months settle without a bounce: money shouldn't wobble.
pub const TURN: Spring = Spring::new(0.36, 0.0);
/// Long enough for `TURN` to come to rest.
const SETTLED: f64 = 0.5;
/// How long the demo's server takes to answer.
const DEMO_ANSWER: f64 = 0.3;
/// How long a tile shows what it took before the next purchase comes.
const LAND: f64 = 0.75;
/// How long Undo is offered.
pub(crate) const UNDO_FOR: f64 = 7.0;

impl State {
    /// A chart's month, under the finger.
    pub fn pick(&mut self, i: usize, tx: &mut Tx) {
        if self.picked != Some(i) {
            self.picked = Some(i);
            tx.haptic(Haptic::Selection);
        }
    }

    pub fn empty() -> State {
        State {
            live: Live::default(),
            today: String::new(),
            loaded: false,
            tags: HashMap::new(),
            rules: None,
            nav: NavigationStackState::new(Page::Tabs),
            editing: None,
            ruled: None,
            plan: None,
            accounts: None,
            house: None,
            invitation: None,
            banks: None,
            updates: None,
            setup: None,
            agents: None,
            firsts: vec![],
            starting: None,
            asking: Asking::default(),
            on_money: false,
            side: 0,
            held: None,
            all_held: false,
            on_bills: false,
            kind: None,
            by_date: false,
            span: 0,
            looking: String::new(),
            picked: None,
            empty_too: false,
            form: None,
            edited: None,
            tab: Tab::Overview,
            at: 0,
            pager: Pager { x: rune::Live::new([0.0; 2]), from: 0, grab: 0.0, held: false, until: None, thrown: (0.0, 0.0, 0.0) },
            card_slide: crate::slide::Slide::new(crate::card::NAMES),
            months: vec![],
            views: HashMap::new(),
            to_categorize: vec![],
            choices: vec![],
            filed: None,
            landing: None,
            every: false,
            purchases: Purchases { today: String::new(), count: 0, total: 0, items: vec![], next: None },
            query: TextEdit::new(""),
            lens: Lens::default(),
            glance: Default::default(),
            explore: Default::default(),
            looks: Default::default(),
            lenses: None,
            order: Order::Newest,
            ordering: false,
            lines: vec![],
            listed: (0, 0),
            others: 0,
            dated_far: false,
            lines_rev: 0,
            sheet: None,
            searching: false,
            find: TextEdit::new(""),
            card: crate::card::Card::default(),
            behind_seen: String::new(),
            choosing_month: false,
        }
    }

    pub fn demo() -> State {
        let all: Vec<Overview> = serde_json::from_str(&crate::screens::data("overview", include_str!("demo/overview.json"))).expect("the demo's months");
        let months: Vec<String> = all.iter().map(|o| o.month.clone()).collect();
        let at = months.len() - 1;
        let purchases: Purchases = serde_json::from_str(&crate::screens::data("purchases", include_str!("demo/purchases.json"))).expect("the demo's purchases");
        let mut s = State {
            at,
            months,
            today: purchases.today.clone(),
            views: all.into_iter().map(|o| (o.month.clone(), o)).collect(),
            choices: serde_json::from_str::<Sort>(&crate::screens::data("sort", include_str!("demo/sort.json"))).expect("the demo's Categories").categories,
            purchases,
            loaded: true,
            rules: serde_json::from_str(&crate::screens::data("rules", include_str!("demo/rules.json"))).expect("the demo's rules"),
            plan: serde_json::from_str(&crate::screens::data("plan", include_str!("demo/plan.json"))).expect("the demo's Plan"),
            accounts: serde_json::from_str(&crate::screens::data("accounts", include_str!("demo/accounts.json"))).expect("the demo's Accounts"),
            house: Some(crate::demo::first_house()),
            banks: Some(crate::demo::first_banks()),
            updates: Some(crate::demo::first_updates()),
            setup: Some(crate::demo::first_setup()),
            agents: Some(crate::demo::first_agents()),
            lenses: Some(vec![]),
            ..State::empty()
        };
        s.pager.from = at;
        s.requeue();
        s.relist();
        let ask = s.exploring();
        if let Some(x) = crate::demo::spend(&ask) {
            s.explored(ask, String::new(), x);
        }
        s
    }

    /// The demo as it first was.
    pub fn start_over(&mut self, tx: &mut Tx) {
        // The list's changes still count up, or it would take the old rows for these.
        let rev = self.lines_rev + 1;
        *self = State { tab: self.tab, lines_rev: rev, ..State::demo() };
        self.relist();
        tx.haptic(Haptic::Selection);
        tx.scroll_to_y("overview-scroll", 0.0);
    }

    pub fn month(&self, i: usize) -> Option<&Overview> {
        self.views.get(self.months.get(i)?)
    }

    /// This month's: whose Targets a tile shows.
    pub fn this_month(&self) -> Option<&Overview> {
        self.views.get(self.today.get(..7)?)
    }

    pub fn on_this_month(&self) -> bool {
        self.months.get(self.at).map(String::as_str) == self.today.get(..7)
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
        self.card.let_go();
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

    pub(crate) fn rest(&mut self) {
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
                self.card.let_go();
                tx.haptic(Haptic::Selection);
            }
        }
        self.settle(width, speed, still, tx);
    }

    // ------------------------------------------------------------ Categories

    /// The purchase on the card goes to `category`, and only it.
    pub fn categorize_top(&mut self, category: &str, tx: &mut Tx) {
        // The one still landing is done: this tap is for the next.
        self.landed();
        let Some(p) = self.to_categorize.first().and_then(|id| self.purchase(id)).cloned() else { return };
        self.landing = Some(tx.clock() + LAND);
        tx.wake_at(tx.clock() + LAND);
        self.file(&p, category, true, tx);
    }

    /// One purchase goes to `category`, and only it.
    pub fn move_one(&mut self, id: &str, category: &str, tx: &mut Tx) {
        let Some(p) = self.purchase(id).cloned() else { return };
        // One tap is one Move: the sheet is on its way out.
        if self.sheet.as_ref().is_some_and(|s| s.closing.is_some()) {
            return;
        }
        if p.category == category {
            return self.close_sheet(tx);
        }
        if let Some(sheet) = &mut self.sheet {
            sheet.closing = Some(tx.clock() + LAND);
            tx.wake_at(tx.clock() + LAND);
        }
        self.file(&p, category, false, tx);
    }

    /// "Always", asked for by itself: the rest of that Store's follow the purchase just categorized, and any to come.
    pub fn always(&mut self, tx: &mut Tx) {
        self.answered();
        let Some(mut filed) = self.filed.take() else { return };
        if !filed.always {
            // Moves of their own stay as the exceptions they are.
            let rest = |p: &&Purchase| p.store.eq_ignore_ascii_case(&filed.store) && p.moved.is_none() && p.category != filed.category;
            let more: Vec<Was> = self.purchases.items.iter().filter(rest).map(Was::of).collect();
            for w in &more {
                self.put(&w.id, &w.category, &filed.category, None);
            }
            filed.was.extend(more);
            self.set_rule(&filed.store, Some(&filed.category));
            self.save(Save::Always { store: filed.store.clone(), category: filed.category.clone(), was: filed.rule.clone() }, tx);
            (filed.always, filed.at) = (true, tx.clock());
            self.requeue();
            self.relist();
            tx.haptic(Haptic::Notify(rune::HapticOutcome::Success));
            tx.wake_at(tx.clock() + UNDO_FOR);
        }
        self.filed = Some(filed);
    }

    fn file(&mut self, p: &Purchase, category: &str, on_card: bool, tx: &mut Tx) {
        self.answered();
        // The list says so at once; the totals wait for the server's.
        if let Some(x) = self.purchases.items.iter_mut().find(|x| x.id == p.id) {
            (x.category, x.moved) = (category.into(), Some(category.into()));
        }
        self.retag(|x| x.id == p.id);
        (self.ruled, self.edited) = (None, None);
        self.filed = Some(Filed {
            id: p.id.clone(),
            store: p.store.clone(),
            category: category.into(),
            amount: p.amount,
            was: vec![Was::of(p)],
            rule: p.rule.clone(),
            on_card,
            always: false,
            confirmed: false,
            at: tx.clock(),
        });
        self.every = false;
        self.requeue();
        self.relist();
        tx.haptic(Haptic::Impact(ImpactStrength::Light));
        if self.is_live() {
            tx.wake_at(tx.clock() + UNDO_FOR);
            self.save(Save::Move { id: p.id.clone(), store: p.store.clone(), to: Some(category.into()), was: p.moved.clone() }, tx);
        } else {
            tx.wake_at(tx.clock() + DEMO_ANSWER);
        }
    }

    pub fn undo(&mut self, tx: &mut Tx) {
        self.answered();
        let Some(filed) = self.filed.take() else { return };
        let first = filed.was.first().map(|w| w.moved.clone());
        for w in filed.was {
            self.put(&w.id, &filed.category, &w.category, w.moved);
            self.tagged(&w.id, w.tag);
        }
        self.landing = None;
        if filed.always {
            self.set_rule(&filed.store, filed.rule.as_deref());
            let save = self.unalways(&filed.store, &filed.category);
            self.save(save, tx);
        }
        if let Some(to) = first {
            self.save(Save::Move { id: filed.id, store: filed.store, to, was: Some(filed.category) }, tx);
        }
        self.requeue();
        self.relist();
        tx.haptic(Haptic::Selection);
    }

    /// A purchase, and the money it is, from one Category to another.
    pub(crate) fn put(&mut self, id: &str, from: &str, to: &str, moved: Option<String>) {
        let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == id) else { return };
        (p.category, p.moved) = (to.into(), moved);
        // Signed in, the totals are the server's to say.
        if self.live.auth != Auth::In {
            demo::moved(&mut self.views, p, from, to);
        }
        self.retag(|p| p.id == id);
    }

    /// A purchase's Tag is its Store's rule's, unless it was moved by itself, and else its Category's: as the server
    /// has it, until the server's own is here. The icon, the word and the filter all read it.
    pub(crate) fn retag(&mut self, which: impl Fn(&Purchase) -> bool) {
        let tags: Vec<(usize, Tag)> = self.purchases.items.iter().enumerate().filter(|(_, p)| which(p)).map(|(i, p)| {
            let rule = p.moved.is_none().then(|| self.rule_for(&p.store)).flatten().and_then(|r| r.tag);
            (i, rule.or_else(|| self.choices.iter().find(|c| c.name == p.category).map(|c| c.tag)).unwrap_or(Tag::Nice))
        }).collect();
        for (i, tag) in tags {
            self.purchases.items[i].tag = tag;
        }
    }

    /// As it was before, for an Undo.
    pub(crate) fn tagged(&mut self, id: &str, tag: Tag) {
        if let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == id) {
            p.tag = tag;
        }
    }

    fn set_rule(&mut self, store: &str, category: Option<&str>) {
        for p in self.purchases.items.iter_mut().filter(|p| p.store.eq_ignore_ascii_case(store)) {
            p.rule = category.map(Into::into);
        }
        self.list_rule(store, category);
    }

    /// What's still to categorize, however it changed. One that comes back is next.
    pub(crate) fn requeue(&mut self) {
        let landing = self.landing.and_then(|_| self.to_categorize.first().cloned());
        let open: Vec<&String> = self.purchases.items.iter().filter(|p| p.category == demo::UNSORTED).map(|p| &p.id).collect();
        self.to_categorize.retain(|id| landing.as_ref() == Some(id) || open.contains(&id));
        let back: Vec<String> = open.into_iter().filter(|id| !self.to_categorize.contains(id)).cloned().collect();
        self.to_categorize.splice(0..0, back);
    }

    /// The demo's server answers with its totals.
    fn answered(&mut self) -> bool {
        if self.is_live() {
            return false;
        }
        let Some(filed) = self.filed.as_mut().filter(|f| !f.confirmed) else { return false };
        filed.confirmed = true;
        let filed = filed.clone();
        for w in &filed.was {
            self.put(&w.id, &w.category, &filed.category, Some(filed.category.clone()));
        }
        true
    }

    fn landed(&mut self) -> bool {
        let up = self.landing.take().is_some();
        self.requeue();
        up
    }

    pub fn skip_top(&mut self) {
        self.landed();
        self.every = false;
        if self.to_categorize.len() > 1 {
            self.to_categorize.rotate_left(1);
        }
    }

    // ------------------------------------------------------------ A purchase's sheet

    pub fn open_sheet(&mut self, id: &str, tx: &mut Tx) {
        let Some(p) = self.purchase(id) else { return };
        let (from, note) = (p.category.clone(), TextEdit::new(p.note.clone().unwrap_or_default()));
        self.sheet = Some(Sheet { id: id.into(), from, every: false, note, writing: false, y: rune::Live::new([0.0; 2]), closing: None });
        tx.blur();
    }

    pub fn close_sheet(&mut self, tx: &mut Tx) {
        self.save_note(tx);
        self.sheet = None;
    }

    /// What's typed is the purchase's note, or none if it's empty.
    pub fn save_note(&mut self, tx: &mut Tx) {
        let Some(sheet) = &self.sheet else { return };
        let (id, note) = (sheet.id.clone(), Some(sheet.note.text.trim().to_string()).filter(|n| !n.is_empty()));
        let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == id) else { return };
        if p.note != note {
            let save = Save::Note { id, store: p.store.clone(), to: note.clone(), was: p.note.take() };
            p.note = note;
            self.relist();
            self.save(save, tx);
        }
    }

    pub fn writing(&mut self, on: bool, tx: &mut Tx) {
        if !on {
            self.save_note(tx);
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

    /// The purchase just categorized, when the card is there to offer Undo, not the bar over it.
    pub fn categorized_here(&self) -> Option<&Filed> {
        let card = self.tab == Tab::Overview && self.on_this_month();
        self.filed.as_ref().filter(|d| card && d.on_card)
    }

    // ------------------------------------------------------------ Spending

    pub fn order_by(&mut self, order: Order, tx: &mut Tx) {
        self.ordering = false;
        if self.order != order {
            self.order = order;
            self.relist();
            tx.haptic(Haptic::Selection);
            tx.scroll_to_instant("spending-scroll", 0.0, 0.0);
        }
    }

    /// What the search and the filter leave, in the order chosen.
    pub fn relist(&mut self) {
        let q = self.query.text.trim().to_lowercase();
        self.lines.clear();
        self.lines_rev += 1;
        let items = &self.purchases.items;
        let kinds = self.kinds();
        let found: Vec<usize> =
            (0..items.len()).filter(|i| self.lens.finds(&items[*i], &kinds) && crate::lens::says(&items[*i], &q)).collect();
        let sum = |all: &[usize]| all.iter().map(|i| &items[*i]).filter(|p| p.category != "Transfer").map(|p| p.amount).sum::<i64>();
        // The charts' months, this one so far if they leave it out, and any other time.
        let (mut here, mut now, mut others) = (vec![], vec![], vec![]);
        if let Some((a, b)) = self.asked_months() {
            let this = self.today.get(..7).filter(|m| a != b && *m > b.as_str());
            for i in found {
                let month = items[i].date.get(..7).unwrap_or("");
                if (a.as_str()..=b.as_str()).contains(&month) {
                    here.push(i)
                } else if this == Some(month) {
                    now.push(i)
                } else {
                    others.push(i)
                }
            }
        } else {
            here = found;
        }
        self.listed = (here.len(), sum(&here));
        // With none in the months asked for, the others are the answer.
        if !self.explore.others && self.query.text.trim().is_empty() && !(here.is_empty() && now.is_empty()) {
            self.others = others.len();
            others.clear();
        } else {
            self.others = 0;
        }
        let mut parts = vec![(Head::Now(sum(&now)), now), (Head::Asked, here)];
        // Earlier ones come first where the oldest do.
        let before = self.order == Order::Oldest && self.explore.zoom.is_none() && self.explore.period != crate::model::Period::Month;
        parts.push((Head::Others, others));
        if before {
            parts.reverse();
        }
        parts.retain(|p| !p.1.is_empty());
        let heads = parts.len() > 1 || parts.first().is_some_and(|p| p.0 != Head::Asked);
        for (_, part) in &mut parts {
            // They come newest first, and stay so where the order says nothing. Money back is as large as it is.
            match self.order {
                Order::Newest => {}
                Order::Oldest => part.reverse(),
                Order::Largest => part.sort_by_key(|i| std::cmp::Reverse(items[*i].amount.abs())),
                Order::Smallest => part.sort_by_key(|i| items[*i].amount.abs()),
                Order::Store => part.sort_by_cached_key(|i| items[*i].store.to_lowercase()),
            }
        }
        let starts: Vec<(usize, Head)> = parts.iter().scan(0, |at, (h, p)| Some((std::mem::replace(at, *at + p.len()), *h))).filter(|_| heads).collect();
        let found: Vec<usize> = parts.into_iter().flat_map(|p| p.1).collect();
        let by_day = self.order.by_day();
        self.dated_far = found.iter().any(|i| !crate::model::near(&items[*i].date, &self.today));
        let mut from = 0;
        while from < found.len() {
            let day = &items[found[from]].date;
            let n = if by_day { found[from..].iter().take_while(|i| items[**i].date == *day).count() } else { 1 };
            let sum = found[from..from + n].iter().map(|i| items[*i].amount).sum();
            self.lines.extend(found[from..from + n].iter().enumerate().map(|(k, at)| Line { at: *at, dated: k == 0, sum: (k == 1).then_some(sum), head: None }));
            from += n;
        }
        for (at, head) in starts {
            self.lines[at].head = Some(head);
        }
    }

    // ------------------------------------------------------------ The clock

    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let now = tx.clock();
        let mut changed = false;
        self.live_poll(tx);
        self.follow_invitation(tx);
        if let Some(t) = self.ruled.as_ref().map(|r| r.at + UNDO_FOR) {
            if now >= t {
                self.ruled = None;
                tx.animated();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        if let Some(t) = self.edited.as_ref().map(|e| e.at + UNDO_FOR) {
            if now >= t {
                self.edited = None;
                tx.animated();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        if let Some(t) = self.pager.until {
            if now >= t {
                self.rest();
                tx.instant();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        changed |= self.explore.slide.poll(self.explore.chart as usize, now, tx);
        changed |= self.card_slide.poll(self.card.tab, now, tx);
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
                self.close_sheet(tx);
                tx.animated();
                changed = true;
            } else {
                tx.wake_at(t);
            }
        }
        if let Some((at, confirmed)) = self.filed.as_ref().map(|f| (f.at, f.confirmed)) {
            let done = confirmed || self.is_live();
            let next = at + if done { UNDO_FOR } else { DEMO_ANSWER };
            if now < next {
                tx.wake_at(next);
            } else {
                if done {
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
    fn a_tap_categorizes_that_purchase_and_no_other() {
        let mut s = State::demo();
        // Two from Daily Loaf Bakery are waiting; one is put off to reach the other's turn.
        s.skip_top();
        let p = s.purchase(&s.to_categorize[0]).unwrap().clone();
        assert_eq!(p.store, "Daily Loaf Bakery");
        let (count, before) = (s.to_categorize.len(), spent(&s, "Kids"));
        s.categorize_top("Kids", &mut Tx::at(1.0));
        assert_eq!(spent(&s, "Kids"), before, "no total is given before the server's");
        s.poll(&mut Tx::at(1.0 + DEMO_ANSWER));
        assert_eq!(spent(&s, "Kids"), before + p.amount);
        s.poll(&mut Tx::at(1.0 + LAND));
        assert_eq!(s.to_categorize.len(), count - 1);
        let others = |s: &State| s.purchases.items.iter().filter(|x| x.store == p.store && x.id != p.id).cloned().collect::<Vec<_>>();
        assert_eq!(others(&s), others(&State::demo()));
        assert!(!s.categorized_here().unwrap().always);
        s.tab = Tab::Spending;
        assert!(s.categorized_here().is_none(), "the bar offers Undo where the card isn't");
        // Asked for by itself, "Always" takes the other one too.
        s.always(&mut Tx::at(3.0));
        assert_eq!(s.to_categorize.len(), count - 2);
        assert!(others(&s).iter().all(|x| x.category == "Kids"));
    }

    #[test]
    fn undo_puts_everything_back_whenever_its_tapped() {
        for (after, always) in [(0.0, false), (DEMO_ANSWER, false), (LAND, false), (3.0, false), (0.1, true), (3.0, true)] {
            let mut s = State::demo();
            let (before, views, items) = (s.to_categorize.clone(), s.views.clone(), s.purchases.items.clone());
            s.categorize_top("Household", &mut Tx::at(1.0));
            s.poll(&mut Tx::at(1.0 + after));
            s.poll(&mut Tx::at(1.0 + after));
            if always {
                s.always(&mut Tx::at(1.0 + after));
            }
            s.undo(&mut Tx::at(1.0 + after));
            assert_eq!(s.to_categorize, before, "{after}");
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
    fn one_categorized_in_spending_leaves_the_card() {
        let mut s = State::demo();
        let id = s.to_categorize[2].clone();
        s.move_one(&id, "Kids", &mut Tx::at(1.0));
        assert!(!s.to_categorize.contains(&id));
        assert!(s.categorized_here().is_none());
    }

    #[test]
    fn spending_keeps_its_order_through_a_filter_and_a_search() {
        let mut s = State::demo();
        let shown = |s: &State| -> Vec<Purchase> {
            s.lines.iter().map(|l| s.purchases.items[l.at].clone()).collect()
        };
        let all = shown(&s).len();
        s.order_by(Order::Largest, &mut Tx::at(1.0));
        assert_eq!(shown(&s).len(), all);
        assert!(s.lines.iter().all(|l| l.dated && l.sum.is_none()), "each says its own day");
        s.show_only(Lens::category("Groceries"), &mut Tx::at(1.0));
        s.query = TextEdit::new("a");
        s.relist();
        let found = shown(&s);
        assert!(found.len() > 2 && found.iter().all(|p| p.category == "Groceries"));
        let part = s.lines.iter().skip(1).take_while(|l| l.head.is_none()).count() + 1;
        assert!(part > 2 && found[..part].windows(2).all(|w| w[0].amount.abs() >= w[1].amount.abs()), "in each part");
        s.order_by(Order::Oldest, &mut Tx::at(1.0));
        assert!(shown(&s).windows(2).all(|w| w[0].date <= w[1].date)  && s.lines[0].dated);
        s.order_by(Order::Store, &mut Tx::at(1.0));
        let part = s.lines.iter().skip(1).take_while(|l| l.head.is_none()).count() + 1;
        assert!(shown(&s)[..part].windows(2).all(|w| (w[0].store.to_lowercase(), &w[1].date) <= (w[1].store.to_lowercase(), &w[0].date)));
    }

    #[test]
    fn a_day_says_its_date_once_and_its_total_only_when_theres_more_than_one() {
        let s = State::demo();
        let day = |l: &Line| &s.purchases.items[l.at].date;
        for (i, l) in s.lines.iter().enumerate() {
            let same: Vec<&Line> = s.lines.iter().filter(|x| day(x) == day(l)).collect();
            assert_eq!(l.dated, i == 0 || day(&s.lines[i - 1]) != day(l));
            assert_eq!(same.iter().filter(|x| x.sum.is_some()).count(), usize::from(same.len() > 1));
            if let Some(sum) = l.sum {
                assert_eq!(sum, same.iter().map(|x| s.purchases.items[x.at].amount).sum::<i64>());
            }
        }
    }

    #[test]
    fn the_last_one_can_be_undone_and_the_demo_started_over() {
        let mut s = State::demo();
        let (before, items) = (s.to_categorize.clone(), s.purchases.items.clone());
        for i in 0..before.len() {
            s.categorize_top("Kids", &mut Tx::at(1.0 + i as f64));
        }
        s.poll(&mut Tx::at(9.0));
        assert!(s.to_categorize.is_empty() && s.categorized_here().is_some());
        s.undo(&mut Tx::at(9.1));
        assert_eq!(s.to_categorize.len(), 1);
        let rev = s.lines_rev;
        s.start_over(&mut Tx::at(10.0));
        assert_eq!((s.to_categorize, s.purchases.items), (before, items));
        assert!(s.lines_rev > rev);
    }

    #[test]
    fn quick_taps_each_categorize_the_purchase_shown() {
        let mut s = State::demo();
        let first: Vec<String> = s.to_categorize[..3].to_vec();
        for (i, id) in first.iter().enumerate() {
            s.categorize_top("Kids", &mut Tx::at(1.0 + i as f64 * 0.1));
            assert_eq!(s.filed.as_ref().unwrap().id, *id);
        }
        s.poll(&mut Tx::at(9.0));
        assert!(first.iter().all(|id| s.purchase(id).unwrap().category == "Kids"));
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
            s.writing(true, &mut Tx::at(0.6));
            s.sheet.as_mut().unwrap().note = TextEdit::new(typed);
            s.close_sheet(&mut Tx::at(0.7));
            assert_eq!(s.purchase(&id).unwrap().note.as_deref(), kept);
        }
    }
}
