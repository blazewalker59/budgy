//! The signed-in side: reading the Household's budget, and saving what's done to it.
//!
//! A tap shows at once and its change waits in line here; they go to the server one at a time, in order, each
//! saying what the person saw. The line is kept on the phone too, so closing the app or losing the network loses
//! none. The budget is read again whenever the server's change number moves, but only while the line is empty, so
//! an older answer never takes back what was just done. Totals only ever come from the server.

use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{AppHandle, Haptic, HapticOutcome, Tx};
use serde::{Deserialize, Serialize};

use crate::api::{self, Client, Error, Read};
use crate::house::{Ask, Told};
use crate::connect::{Attempt, Closed, SignInError, Way};
use crate::accounts::{Day, Held};
use crate::model::{Accounts, AlwaysWas, Changed, Me, Overview, Plan, Purchases, Rule, Rules, Sort, dollars};
use crate::plan::Edit;
use crate::state::State;
use crate::store;

/// A change to save, with what the person saw there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
// A few at a time: their size is no matter.
#[allow(clippy::large_enum_variant)]
pub enum Save {
    Move { id: String, store: String, to: Option<String>, was: Option<String> },
    Note { id: String, store: String, to: Option<String>, was: Option<String> },
    Always { store: String, category: String, was: Option<String> },
    /// Undoing one. `undo` is what its answer said it takes; None until it has answered.
    Unalways { store: String, category: String, undo: Option<AlwaysWas> },
    /// A rule as it should be, no Category to remove it. `back`, when it undoes one: where that one put things, and
    /// what its answer said it took.
    /// `tagged` when its Tag is what changes: otherwise the server keeps the one there is.
    Rule {
        rule: Rule,
        #[serde(default)]
        tagged: bool,
        was: Option<String>,
        back: Option<(String, Option<AlwaysWas>)>,
    },
    Dismiss { store: String, category: String },
    Plan(Edit),
}

impl Save {
    fn store(&self) -> &str {
        match self {
            Save::Move { store, .. } | Save::Note { store, .. } | Save::Always { store, .. } | Save::Unalways { store, .. } | Save::Dismiss { store, .. } => store,
            Save::Rule { rule, .. } => &rule.store,
            Save::Plan(_) => "",
        }
    }

    /// Whether one that failed takes this later one with it: they're about the same thing.
    fn follows(&self, failed: &Save) -> bool {
        match (failed, self) {
            (Save::Move { id: a, .. }, Save::Move { id: b, .. }) | (Save::Note { id: a, .. }, Save::Note { id: b, .. }) => a == b,
            (Save::Always { store: a, .. } | Save::Unalways { store: a, .. }, Save::Always { store: b, .. } | Save::Unalways { store: b, .. }) => a == b,
            (Save::Rule { rule: a, .. }, Save::Rule { rule: b, .. }) => a.store == b.store && a.source == b.source,
            (Save::Plan(a), Save::Plan(b)) => a.with(b),
            _ => false,
        }
    }

    /// Whether a purchase of this id and Store is part of what it changes.
    fn touches(&self, id: &str, store: &str) -> bool {
        match self {
            Save::Move { id: i, .. } | Save::Note { id: i, .. } => i == id,
            Save::Always { store: s, .. } | Save::Unalways { store: s, .. } => s.eq_ignore_ascii_case(store),
            Save::Rule { rule, .. } => rule.store.eq_ignore_ascii_case(store),
            Save::Dismiss { .. } | Save::Plan(_) => false,
        }
    }
}

/// Something else was there when a change arrived. Nothing was saved: the person says which stays.
#[derive(Clone, Debug, PartialEq)]
pub struct Conflict {
    pub title: String,
    pub keep: String,
    pub instead: String,
    retry: Save,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Auth {
    /// Looking for a sign-in on this phone.
    Checking,
    Out(Option<String>),
    /// The sign-in page is open, or its answer is on the way.
    Waiting,
    #[default]
    Demo,
    In,
}

#[derive(Default)]
pub struct Live {
    pub auth: Auth,
    pub me: Option<Me>,
    /// The person isn't in a Household yet.
    pub homeless: bool,
    /// An invitation can be taken here.
    pub joins: bool,
    /// Or a Household started.
    pub starts: bool,
    /// The last try got nothing from Budgy.
    pub offline: bool,
    /// It was Budgy's doing, not the connection's: the code to send.
    pub trouble: Option<String>,
    /// The parts the last reading couldn't have: what's shown of them is older, or nothing.
    pub missing: Vec<(Part, String)>,
    /// What's shown isn't all of one moment, so the tag says nothing of it: all of it is asked for again, not before this.
    again: Option<f64>,
    /// When what's shown was last known to be the newest, in Unix seconds.
    pub at: u64,
    pub conflict: Option<Conflict>,
    pub notice: Option<String>,
    pub saves: VecDeque<Save>,
    client: Option<Client>,
    session: u64,
    pub(crate) tag: String,
    sending: bool,
    reading: bool,
    /// Counts the changes made here: a read begun before one is out of date.
    epoch: u64,
    /// The month being read by itself.
    month: Option<String>,
    fails: u32,
    next: f64,
    /// What undoing the last "Always" takes: its Store, its Category, and that.
    always: Option<(String, String, AlwaysWas)>,
    attempt: Option<Attempt>,
    /// iOS couldn't confirm budgy.bid names this app: use the app's scheme.
    skip_link: bool,
    /// What tests run by hand, in place of threads.
    #[cfg(test)]
    pub asked: Vec<Job>,
}

// A few at a time: their size is no matter.
#[allow(clippy::large_enum_variant)]
pub enum Job {
    Save(Save),
    /// All of it, unless it's still at `tag`.
    Budget { tag: String, month: Option<String> },
    Month(String),
    /// A month with Overview's filter on.
    Glance(Box<crate::lens::Lens>, String),
    /// What's read only when it's looked at.
    Look(crate::looks::Look),
    /// Spending's charts.
    Explore(Box<crate::explore::Ask>),
    House(Ask),
}

// A few at a time: their size is no matter.
#[allow(clippy::large_enum_variant)]
pub enum Answer {
    Saved(Save, Result<Box<Changed>, Error>),
    Budget(u64, Result<Option<Box<Budget>>, Error>),
    Month(String, Result<Box<(Overview, String)>, Error>),
    Look(crate::looks::Look, Result<Box<(crate::looks::Seen, String)>, Error>),
    Explore(Box<crate::explore::Ask>, Result<Box<(crate::model::Spend, String)>, Error>),
    Glance(Box<crate::lens::Lens>, String, Result<Box<(Overview, String)>, Error>),
    House(Ask, Result<Told, Error>),
}

/// What a phone reads, each by itself: one that can't be had never keeps the rest away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Me,
    Overview,
    Purchases,
    Categories,
    Rules,
    Plan,
    Accounts,
    Filters,
    /// Its charts.
    Spending,
}

impl Part {
    /// For someone to send on: which part, and what went wrong with it.
    fn code(self, e: &Error) -> String {
        let part = match self {
            Part::Me => "ME",
            Part::Overview => "OV",
            Part::Purchases => "PU",
            Part::Categories => "CA",
            Part::Rules => "RU",
            Part::Plan => "PL",
            Part::Accounts => "AC",
            Part::Filters => "FI",
            Part::Spending => "SP",
        };
        match e {
            Error::Trouble(why) => format!("{part}-{why}"),
            _ => format!("{part}-N"),
        }
    }
}

#[derive(Default)]
pub struct Budget {
    pub tag: String,
    pub me: Option<Me>,
    pub overviews: Vec<Overview>,
    pub sort: Option<Sort>,
    pub purchases: Option<Purchases>,
    pub rules: Option<Rules>,
    pub plan: Option<Plan>,
    pub accounts: Option<Accounts>,
    pub lenses: Option<Vec<crate::lens::Saved>>,
    /// What couldn't be had, each with its code.
    pub missing: Vec<(Part, String)>,
    /// Its parts are from different moments.
    pub torn: bool,
}

/// How often an open phone asks whether anything changed.
const CHECK: f64 = 5.0;
/// How long before asking again for what couldn't be had.
const AGAIN: f64 = 30.0;
/// How long to leave a server that isn't answering, at most.
const LONGEST: f64 = 30.0;

static HANDLE: OnceLock<AppHandle<State>> = OnceLock::new();

/// Called once, before the app runs.
pub fn install(handle: AppHandle<State>) {
    let _ = HANDLE.set(handle);
}

fn on_ui(f: impl FnOnce(&mut State, &mut Tx) + Send + 'static) {
    if let Some(h) = HANDLE.get() {
        h.update(f);
    }
}

/// The server, and for a simulator a sign-in, from outside. A shipped build has neither.
fn dev(name: &str) -> Option<String> {
    let on = cfg!(debug_assertions) || cfg!(feature = "tour");
    if on { std::env::var(name).ok().filter(|v| !v.is_empty()) } else { None }
}

pub fn base() -> String {
    dev("BUDGY_URL").unwrap_or_else(|| api::PRODUCTION.into())
}

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl Job {
    pub fn run(self, c: &Client, epoch: u64) -> Answer {
        match self {
            Job::Save(s) => {
                let r = match &s {
                    Save::Move { id, to, was, .. } => c.move_one(id, to.as_deref(), was.as_deref()),
                    Save::Note { id, to, was, .. } => c.note(id, to.as_deref(), was.as_deref()),
                    Save::Always { store, category, was } => c.always(store, Some(category), was.as_deref()),
                    Save::Unalways { store, category, undo } => c.undo_always(store, category, undo.as_ref().unwrap_or(&AlwaysWas::default())),
                    Save::Rule { rule, tagged, was, back } => {
                        let back = back.as_ref().and_then(|(c, u)| Some((c.as_str(), u.as_ref()?)));
                        c.rule(rule, *tagged, was.as_deref(), back)
                    }
                    Save::Dismiss { store, category } => c.dismiss(store, category),
                    Save::Plan(edit) => c.edit(edit),
                };
                Answer::Saved(s, r.map(Box::new))
            }
            Job::Budget { tag, month } => Answer::Budget(epoch, budget(c, &tag, month.as_deref()).map(|b| b.map(Box::new))),
            Job::House(ask) => {
                let r = ask.run(c);
                Answer::House(ask, r)
            }
            Job::Glance(lens, m) => {
                let r = c.glance(&m, &lens).map(Box::new);
                Answer::Glance(lens, m, r)
            }
            Job::Look(look) => {
                let r = c.look(&look).map(Box::new);
                Answer::Look(look, r)
            }
            Job::Explore(ask) => {
                let r = c.spending(&ask).map(Box::new);
                Answer::Explore(ask, r)
            }
            Job::Month(m) => {
                let r = match c.overview(Some(&m), None) {
                    Ok(Read::New(o, tag)) => Ok(Box::new((o, tag))),
                    Ok(Read::Same) => Err(Error::Offline),
                    Err(e) => Err(e),
                };
                Answer::Month(m, r)
            }
        }
    }
}

/// The whole budget as of one moment: if it changes while it's being read, it's read again. If it never settles, what
/// there is will do for now.
fn budget(c: &Client, tag: &str, month: Option<&str>) -> Result<Option<Budget>, Error> {
    if !tag.is_empty() && matches!(c.changes(tag), Ok(None)) {
        return Ok(None);
    }
    let mut b = read_all(c, month)?;
    for _ in 0..2 {
        if !b.torn {
            break;
        }
        b = read_all(c, month)?;
    }
    Ok(Some(b))
}

fn read_all(c: &Client, month: Option<&str>) -> Result<Budget, Error> {
    let mut b = Budget::default();
    let mut tags: Vec<String> = vec![];
    // What it is, or why not. Only being signed out or in no Household stops it all.
    macro_rules! part {
        ($part:expr, $read:expr) => {
            match $read {
                Ok((x, tag)) => {
                    tags.push(tag);
                    Some(x)
                }
                Err(e @ (Error::SignedOut(_) | Error::NoHousehold(_))) => return Err(e),
                Err(e) => {
                    b.missing.push(($part, $part.code(&e)));
                    None
                }
            }
        };
    }
    fn new<T>(r: Result<Read<T>, Error>) -> Result<(T, String), Error> {
        match r? {
            Read::New(x, tag) => Ok((x, tag)),
            Read::Same => Err(Error::Trouble("T".into())),
        }
    }
    match c.me() {
        Ok(me) if me.household.is_none() => return Err(Error::NoHousehold(Box::new(api::Homeless { name: me.name, joins: me.joins, starts: me.starts }))),
        Ok(me) => b.me = Some(me),
        Err(e @ Error::Trouble(_)) => b.missing.push((Part::Me, Part::Me.code(&e))),
        Err(e) => return Err(e),
    }
    let first = part!(Part::Overview, new(c.overview(None, None)));
    let more = month.filter(|m| first.as_ref().is_some_and(|o| o.month != *m));
    b.overviews.extend(first);
    if let Some(m) = more {
        let o = part!(Part::Overview, new(c.overview(Some(m), None)));
        b.overviews.extend(o);
    }
    b.purchases = part!(Part::Purchases, c.purchases());
    if b.overviews.is_empty() && b.purchases.is_none() {
        // Nothing to show: why not is all there is to say.
        let code = b.missing[0].1.clone();
        return Err(if b.missing.iter().all(|(_, c)| c.ends_with("-N")) { Error::Offline } else { Error::Trouble(code) });
    }
    b.sort = part!(Part::Categories, new(c.sort(None)));
    // None from a server that doesn't have them yet.
    macro_rules! newer {
        ($part:expr, $read:expr) => {
            match $read.transpose() {
                Some(r) => part!($part, r),
                None => None,
            }
        };
    }
    b.rules = newer!(Part::Rules, c.rules());
    b.plan = newer!(Part::Plan, c.plan());
    b.accounts = newer!(Part::Accounts, c.accounts());
    b.lenses = newer!(Part::Filters, c.lenses());
    b.tag = tags.first().cloned().unwrap_or_default();
    b.torn = tags.iter().any(|t| *t != b.tag);
    Ok(b)
}

impl State {
    /// The app as it opens: whoever is signed in on this phone, or the way in.
    pub fn boot() -> State {
        let mut s = State::empty();
        s.live.auth = Auth::Checking;
        std::thread::spawn(|| {
            let base = base();
            let token = dev("BUDGY_TOKEN").or_else(|| api::saved_token(&base));
            let Some(token) = token else {
                store::clear();
                return on_ui(|s, _| s.live.auth = Auth::Out(None));
            };
            let session = store::begin();
            let (copy, chart, by_date) = (store::load(), store::chart(), store::flag("bills-by-date"));
            let (bars, size) = (store::small("spending-chart"), store::small("spending-size"));
            on_ui(move |s, tx| {
                s.card.tab = chart;
                s.card_slide.rest(chart.min(3));
                s.open(Client::new(&base, &token), session, copy, tx);
                s.by_date = by_date;
                s.recall(bars, size);
                tx.instant();
            });
        });
        s
    }

    pub fn is_live(&self) -> bool {
        self.live.auth == Auth::In
    }

    /// Signed in: the last known budget, and the changes still to save, then the newest.
    pub fn open(&mut self, client: Client, session: u64, copy: store::Copy, tx: &mut Tx) {
        self.anew();
        let v = copy.views;
        // Two halves from different moments show, but aren't taken for the newest.
        let whole = copy.purchases.is_some() && !v.overviews.is_empty();
        self.live = Live { auth: Auth::In, client: Some(client), session, at: v.at, me: v.me, saves: copy.saves.into(), ..Live::default() };
        // Nor one with a part missing: an older build, or an older server, may have left it out.
        let whole = whole && v.rules.is_some() && v.plan.as_ref().is_some_and(|p| p.by_cadence.is_some()) && v.accounts.as_ref().is_some_and(|a| a.duplicates.is_some()) && v.lenses.is_some();
        self.live.tag = if whole { v.tag } else { String::new() };
        (self.months, self.views, self.choices, self.rules, self.plan, self.accounts) = (v.months, v.overviews, v.choices, v.rules, v.plan, v.accounts);
        (self.house, self.lenses, self.banks) = (v.house, v.lenses, v.banks);
        self.explore.got = v.spent;
        if let Some(o) = self.views.values().next() {
            self.today = o.today.clone();
        }
        if let Some(p) = copy.purchases {
            self.today = p.today.clone();
            self.purchases = p;
            self.loaded = true;
        }
        self.show_month(None);
        for save in self.live.saves.clone() {
            self.show(&save);
        }
        self.requeue();
        self.relist();
        self.live.next = tx.clock();
        self.live_poll(tx);
    }

    /// Puts a change on screen, as its tap did: for the ones still in line when the app opens.
    pub(crate) fn show(&mut self, save: &Save) {
        self.show_rule(save);
        if let Save::Plan(edit) = save {
            return self.show_edit(edit);
        }
        let usual = |p: &crate::model::Purchase| p.usual.clone();
        for p in &mut self.purchases.items {
            match save {
                Save::Move { id, to, .. } if p.id == *id => (p.category, p.moved) = (to.clone().unwrap_or_else(|| usual(p)), to.clone()),
                Save::Note { id, to, .. } if p.id == *id => p.note = to.clone(),
                Save::Always { store, category, .. } if p.store.eq_ignore_ascii_case(store) => {
                    p.rule = Some(category.clone());
                    if p.moved.is_none() {
                        p.category = category.clone();
                    }
                }
                Save::Rule { rule, .. } if rule.source.is_none() && p.store.eq_ignore_ascii_case(&rule.store) => {
                    p.rule = rule.category.clone();
                    // Where they go without a rule is the server's to say.
                    if let (None, Some(c)) = (&p.moved, &rule.category) {
                        p.category = c.clone();
                    }
                }
                _ => {}
            }
        }
        match save {
            Save::Move { id, .. } => self.retag(|p| p.id == *id),
            Save::Always { store, .. } => self.retag(|p| p.store.eq_ignore_ascii_case(store)),
            Save::Rule { rule, .. } if rule.source.is_none() => self.retag(|p| p.store.eq_ignore_ascii_case(&rule.store)),
            _ => {}
        }
    }

    /// The month to show: by name, or this one.
    fn show_month(&mut self, name: Option<&str>) {
        let this = self.today.get(..7).unwrap_or("").to_string();
        let find = |m: &str| self.months.iter().position(|x| x == m);
        let at = name.and_then(find).or_else(|| find(&this)).unwrap_or(self.months.len().saturating_sub(1));
        let still = self.at == at && self.pager.from < self.months.len();
        self.at = at;
        if !still || !self.turning() {
            self.rest();
        }
    }

    // ------------------------------------------------------------ Asking

    pub(crate) fn ask(&mut self, job: Job) {
        #[cfg(test)]
        self.live.asked.push(job);
        #[cfg(not(test))]
        if let Some(c) = self.live.client.clone() {
            let (epoch, session) = (self.live.epoch, self.live.session);
            std::thread::spawn(move || {
                let answer = job.run(&c, epoch);
                if let Answer::Budget(_, Ok(Some(b))) = &answer
                    && let Some(p) = &b.purchases
                {
                    store::keep_purchases(session, p);
                }
                on_ui(move |s, tx| {
                    if s.live.session == session && s.is_live() {
                        s.hear(answer, tx);
                    }
                });
            });
        }
    }

    /// A change, already on screen, joins the line.
    pub fn save(&mut self, save: Save, tx: &mut Tx) {
        if !self.is_live() {
            return;
        }
        self.live.epoch += 1;
        self.live.saves.push_back(save);
        self.keep_saves();
        self.live_poll(tx);
    }

    fn keep_saves(&self) {
        let (session, saves) = (self.live.session, Vec::from(self.live.saves.clone()));
        if HANDLE.get().is_some() {
            store::keep_saves(session, &saves);
        }
    }

    fn keep_views(&self) {
        if HANDLE.get().is_none() {
            return;
        }
        let v = store::Views {
            tag: self.live.tag.clone(),
            at: self.live.at,
            me: self.live.me.clone(),
            months: self.months.clone(),
            overviews: self.views.clone(),
            choices: self.choices.clone(),
            rules: self.rules.clone(),
            plan: self.plan.clone(),
            accounts: self.accounts.clone(),
            house: self.house.clone(),
            banks: self.banks.clone(),
            lenses: self.lenses.clone(),
            spent: self.plain_spend(),
        };
        let session = self.live.session;
        std::thread::spawn(move || store::keep_views(session, &v));
    }

    /// Does whatever is next: a change to save, else the newest budget, else the months beside the one shown.
    pub fn live_poll(&mut self, tx: &mut Tx) {
        if !self.is_live() || self.live.sending {
            return;
        }
        let now = tx.clock();
        let waiting = self.live.fails > 0 && now < self.live.next;
        if let Some(save) = self.live.saves.front().cloned() {
            if waiting {
                return tx.wake_at(self.live.next);
            }
            if matches!(save, Save::Unalways { undo: None, .. } | Save::Rule { back: Some((_, None)), .. }) {
                // What it undoes never took.
                self.live.saves.pop_front();
                self.keep_saves();
                return self.live_poll(tx);
            }
            self.live.sending = true;
            return self.ask(Job::Save(save));
        }
        self.look_at_house(tx);
        self.look_at_banks(tx);
        self.look_at_updates(tx);
        self.look_at_own(tx);
        if self.live.reading {
            return;
        }
        if now < self.live.next {
            tx.wake_at(self.live.next);
            if self.live.fails == 0
                && let Some(look) = self.next_look(now)
            {
                self.looks.asked = Some(look.clone());
                self.ask(Job::Look(look));
            }
            if self.live.fails == 0
                && let Some(job) = self.next_explore(now)
            {
                if let Job::Explore(ask) = &job {
                    self.explore.asked = Some((**ask).clone());
                }
                self.ask(job);
            }
            if self.live.fails == 0
                && self.loaded
                && let Some(job) = self.next_glance()
            {
                if let Job::Glance(lens, m) = &job {
                    self.glance.asked = Some(((**lens).clone(), m.clone()));
                }
                self.ask(job);
            }
            if self.live.month.is_none() && self.live.fails == 0 && self.loaded {
                let near = [Some(self.at), self.at.checked_sub(1), Some(self.at + 1)];
                let old = |m: &String| self.tags.get(m) != Some(&self.live.tag);
                let next = near.into_iter().flatten().filter_map(|i| self.months.get(i)).find(|m| old(m)).cloned();
                if let Some(m) = next {
                    self.live.month = Some(m.clone());
                    self.ask(Job::Month(m));
                }
            }
            return;
        }
        self.live.reading = true;
        let month = self.months.get(self.at).cloned();
        let tag = if self.live.again.is_some() { String::new() } else { self.live.tag.clone() };
        self.ask(Job::Budget { tag, month });
    }

    // ------------------------------------------------------------ Hearing back

    pub fn hear(&mut self, answer: Answer, tx: &mut Tx) {
        match answer {
            Answer::Saved(save, r) => self.heard_save(&save, r, tx),
            Answer::House(ask, r) => self.heard_house(&ask, r, tx),
            Answer::Budget(epoch, r) => {
                self.live.reading = false;
                match r {
                    Ok(got) => {
                        self.reached(tx);
                        self.live.homeless = false;
                        match got {
                            None => {}
                            // Something was done here meanwhile: this answer doesn't have it.
                            Some(_) if epoch != self.live.epoch => self.live.next = tx.clock(),
                            Some(b) => self.newest(*b, tx),
                        }
                        self.keep_views();
                    }
                    Err(e) => self.failed(e, tx),
                }
            }
            Answer::Look(look, r) => {
                self.looks.asked = None;
                match r {
                    Ok(got) => {
                        let (x, tag) = *got;
                        if tag != self.live.tag {
                            self.sooner(tx);
                        }
                        self.saw(look, tag, x);
                        tx.animated();
                    }
                    Err(e @ (Error::Trouble(_) | Error::Refused(_))) => {
                        let part = match look {
                            crate::looks::Look::Stores(_) => Part::Categories,
                            crate::looks::Look::Names => Part::Rules,
                            crate::looks::Look::Theirs(_) => Part::Plan,
                            crate::looks::Look::Held(_) => Part::Accounts,
                        };
                        self.looks.trouble = Some((look, part.code(&e), tx.clock() + AGAIN));
                    }
                    Err(e) => self.failed(e, tx),
                }
            }
            Answer::Explore(ask, r) => {
                self.explore.asked = None;
                match r {
                    Ok(got) => {
                        let (x, tag) = *got;
                        if tag != self.live.tag {
                            self.sooner(tx);
                        }
                        let plain = ask.lens == crate::lens::Lens::default();
                        self.explored(*ask, tag, x);
                        if plain {
                            self.keep_views();
                        }
                        tx.animated();
                    }
                    // Only the charts: the rest of Budgy is as it was.
                    Err(e @ Error::Trouble(_)) => self.explore.trouble = Some((Part::Spending.code(&e), tx.clock() + AGAIN)),
                    Err(e) => self.failed(e, tx),
                }
            }
            Answer::Glance(lens, m, r) => {
                self.glance.asked = None;
                match r {
                    Ok(got) => {
                        let (o, tag) = *got;
                        if tag != self.live.tag {
                            self.sooner(tx);
                        }
                        // Chosen again meanwhile: this is nobody's now.
                        if *lens == self.glance.lens {
                            self.glance.views.insert(m, (*lens, tag, o));
                            tx.animated();
                        }
                    }
                    Err(e) => self.failed(e, tx),
                }
            }
            Answer::Month(m, r) => {
                self.live.month = None;
                match r {
                    Ok(got) => {
                        let (o, tag) = *got;
                        self.tags.insert(m.clone(), tag.clone());
                        self.views.insert(m, o);
                        if tag != self.live.tag {
                            self.sooner(tx);
                        }
                    }
                    Err(e) => self.failed(e, tx),
                }
            }
        }
        self.live_poll(tx);
    }

    fn reached(&mut self, tx: &mut Tx) {
        (self.live.offline, self.live.fails, self.live.at, self.live.trouble) = (false, 0, unix_now(), None);
        self.live.next = tx.clock() + CHECK;
    }

    /// Something's newer: ask, but never over and over for a budget that won't come whole.
    fn sooner(&mut self, tx: &mut Tx) {
        self.live.next = self.live.again.map_or(tx.clock(), |at| at.max(tx.clock()));
    }

    /// Why a part isn't here, or isn't the newest: its code.
    pub fn missed(&self, part: Part) -> Option<&str> {
        self.live.missing.iter().find(|(p, _)| *p == part).map(|(_, code)| code.as_str())
    }

    /// Someone's asked for it.
    pub fn try_again(&mut self, tx: &mut Tx) {
        self.soon(tx);
        (self.explore.trouble, self.looks.trouble) = (None, None);
        tx.haptic(rune::Haptic::Selection);
        self.live_poll(tx);
    }

    /// Ask for the newest right away.
    pub(crate) fn soon(&mut self, tx: &mut Tx) {
        (self.live.next, self.live.fails, self.live.again) = (tx.clock(), 0, None);
        self.live.tag.clear();
    }

    pub(crate) fn failed(&mut self, e: Error, tx: &mut Tx) {
        match e {
            Error::SignedOut(why) => self.ended(why),
            Error::NoHousehold(x) => {
                if !self.live.homeless {
                    self.out_of_house();
                }
                (self.live.homeless, self.live.joins, self.live.starts) = (true, x.joins, x.starts);
                self.begin_start(&x.name);
                self.live.next = tx.clock() + CHECK;
            }
            e => {
                self.live.offline = true;
                self.live.trouble = if let Error::Trouble(code) = e { Some(code) } else { None };
                self.live.fails += 1;
                // With no connection nothing leaves the phone, so it keeps looking, and is back soon after that is. Budgy
                // in trouble is given longer each time.
                let wait = if self.live.trouble.is_none() { CHECK } else { (CHECK * f64::from(1 << self.live.fails.min(4)) / 2.0).min(LONGEST) };
                self.live.next = tx.clock() + wait;
            }
        }
    }

    /// What was had takes the place of what was there; what wasn't leaves it be.
    fn newest(&mut self, b: Budget, tx: &mut Tx) {
        let shown = self.months.get(self.at).cloned();
        let was_now = shown.as_deref() == self.today.get(..7);
        self.live.tag = b.tag.clone();
        self.live.again = (b.torn || !b.missing.is_empty()).then(|| tx.clock() + AGAIN);
        if let Some(at) = self.live.again {
            self.live.next = at;
        }
        self.live.missing = b.missing;
        self.live.me = b.me.or(self.live.me.take());
        if let Some(day) = b.purchases.as_ref().map(|p| &p.today).or(b.overviews.first().map(|o| &o.today)) {
            self.today = day.clone();
        }
        let none = b.overviews.is_empty();
        for o in b.overviews {
            self.months.clone_from(&o.months);
            self.tags.insert(o.month.clone(), b.tag.clone());
            self.views.insert(o.month.clone(), o);
        }
        self.views.retain(|m, _| self.months.contains(m));
        self.rules = b.rules.or(self.rules.take());
        self.plan = b.plan.or(self.plan.take());
        self.accounts = b.accounts.or(self.accounts.take());
        self.lenses = b.lenses.or(self.lenses.take());
        if let Some(sort) = b.sort {
            self.choices = sort.categories;
        }
        if let Some(p) = b.purchases {
            self.purchases = p;
            self.loaded = true;
        }
        // Without Overview the purchases still say which months there are.
        if none && self.months.is_empty() {
            let months = self.purchases.items.iter().filter_map(|p| p.date.get(..7)).chain(self.today.get(..7));
            self.months = months.map(String::from).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        }
        // Left open over midnight on the last of a month, this month is still what's shown.
        self.show_month(shown.as_deref().filter(|_| !was_now));
        if self.sheet.as_ref().is_some_and(|s| self.purchase(&s.id).is_none()) {
            self.sheet = None;
        }
        self.requeue();
        self.relist();
    }

    fn heard_save(&mut self, save: &Save, r: Result<Box<Changed>, Error>, tx: &mut Tx) {
        self.live.sending = false;
        self.live.epoch += 1;
        let r = match r {
            // Saved, in words this app can't read: what came of it is in the whole budget, asked for again.
            Err(Error::Trouble(why)) if why == "D" => {
                self.live.saves.pop_front();
                self.live.again = Some(tx.clock());
                (self.live.offline, self.live.fails, self.live.next) = (false, 0, tx.clock());
                return self.keep_saves();
            }
            Err(e @ (Error::Offline | Error::Trouble(_))) => return self.failed(e, tx),
            Err(Error::SignedOut(why)) => return self.ended(why),
            r => r,
        };
        self.live.saves.pop_front();
        // Whatever this was, the rest of the budget is read again once the line is empty.
        (self.live.offline, self.live.fails, self.live.next) = (false, 0, tx.clock());
        match r {
            Ok(c) => self.saved(save, *c),
            Err(e) => {
                self.live.saves.retain(|s| !s.follows(save));
                self.live.tag.clear();
                self.edited = None;
                if self.filed.as_ref().is_some_and(|f| f.store.eq_ignore_ascii_case(save.store())) {
                    self.filed = None;
                }
                tx.haptic(Haptic::Notify(HapticOutcome::Warning));
                match e {
                    Error::Changed(now, said) => self.conflicted(save, now, said),
                    Error::Refused(why) => self.live.notice = Some(why),
                    _ => self.live.notice = Some("That wasn't saved.".into()),
                }
            }
        }
        self.keep_saves();
    }

    fn saved(&mut self, save: &Save, c: Changed) {
        for o in c.overviews {
            self.tags.insert(o.month.clone(), c.tag.clone());
            self.views.insert(o.month.clone(), o);
        }
        self.choices = c.sort.categories;
        for row in c.purchases {
            // One still to save shows as it will be.
            if self.live.saves.iter().any(|s| s.touches(&row.id, &row.store)) {
                continue;
            }
            if let Some(p) = self.purchases.items.iter_mut().find(|p| p.id == row.id) {
                *p = row;
            }
        }
        // A later change to the rules isn't in this answer.
        if let Some(rules) = c.rules
            && !self.live.saves.iter().any(|s| matches!(s, Save::Rule { .. } | Save::Dismiss { .. } | Save::Always { .. } | Save::Unalways { .. }))
        {
            self.rules = Some(rules);
        }
        if let Some(plan) = c.plan
            && !self.live.saves.iter().any(|s| matches!(s, Save::Plan(_)))
        {
            self.plan = Some(plan);
        }
        if let Some(lenses) = c.lenses
            && !self.live.saves.iter().any(|s| matches!(s, Save::Plan(_)))
        {
            self.lenses = Some(lenses);
        }
        if let Some(accounts) = c.accounts
            && !self.live.saves.iter().any(|s| matches!(s, Save::Plan(_)))
        {
            self.accounts = Some(accounts);
        }
        let made = match save {
            Save::Always { store, category, .. } => Some((store.clone(), category.clone())),
            Save::Rule { rule, back: None, .. } => Some((rule.store.clone(), rule.category.clone().unwrap_or_default())),
            _ => None,
        };
        if let (Some((store, category)), Some(undo)) = (made, c.undo) {
            let waiting = self.live.saves.iter_mut().find_map(|s| match s {
                Save::Unalways { store: a, category: b, undo: u @ None } if *a == store && *b == category => Some(u),
                Save::Rule { rule, back: Some((b, u @ None)), .. } if rule.store == store && *b == category => Some(u),
                _ => None,
            });
            match waiting {
                Some(u) => *u = Some(undo),
                None => self.live.always = Some((store, category, undo)),
            }
        }
        if let Some(f) = self.filed.as_mut() {
            f.confirmed |= match save {
                Save::Move { id, to, .. } => *id == f.id && to.as_ref() == Some(&f.category),
                Save::Always { store, .. } => *store == f.store,
                _ => false,
            };
        }
        self.requeue();
        self.relist();
    }

    /// What the last rule to put `store` in `category` took, if it has answered.
    pub(crate) fn took(&mut self, store: &str, category: &str) -> Option<AlwaysWas> {
        self.live.always.take().filter(|(s, c, _)| s == store && c == category).map(|(_, _, u)| u)
    }

    /// To undo an "Always".
    pub fn unalways(&mut self, store: &str, category: &str) -> Save {
        let undo = self.took(store, category);
        Save::Unalways { store: store.into(), category: category.into(), undo }
    }

    fn conflicted(&mut self, save: &Save, now: Option<String>, said: String) {
        let retry = match save.clone() {
            Save::Move { id, store, to, .. } => Save::Move { id, store, to, was: now.clone() },
            Save::Note { id, store, to, .. } => Save::Note { id, store, to, was: now.clone() },
            Save::Always { store, category, .. } => Save::Always { store, category, was: now.clone() },
            Save::Dismiss { .. } => return,
            Save::Plan(Edit::Target { category, month, to, .. }) => Save::Plan(Edit::Target { category, month, to, was: now.as_ref().and_then(|n| n.parse().ok()) }),
            Save::Plan(Edit::Held(Held::Balance { account, day })) => {
                let was = now.as_ref().and_then(|n| n.parse().ok());
                Save::Plan(Edit::Held(Held::Balance { account, day: Day { was, ..day } }))
            }
            // Who changed a bill or a Category by now, and that this wasn't saved; what it is now is on its way.
            Save::Plan(_) => {
                self.live.notice = Some(said);
                return;
            }
            Save::Rule { rule, tagged, back: None, .. } => Save::Rule { rule, tagged, was: now.clone(), back: None },
            Save::Unalways { store, .. } | Save::Rule { rule: Rule { store, .. }, .. } => {
                self.live.notice = Some(format!("{store}'s rule was just changed, so it stays."));
                return;
            }
        };
        let usual = match &retry {
            Save::Move { id, .. } => self.purchase(id).map(|p| p.usual.clone()),
            _ => None,
        };
        let name = |c: &Option<String>| c.clone().or_else(|| usual.clone()).unwrap_or_else(|| "it as it is".into());
        // What's there now shows at once; the budget is on its way too.
        match &retry {
            Save::Move { id, store, .. } => {
                self.show(&Save::Move { id: id.clone(), store: store.clone(), to: now.clone(), was: None });
            }
            Save::Note { id, store, .. } => {
                self.show(&Save::Note { id: id.clone(), store: store.clone(), to: now.clone(), was: None });
            }
            _ => {}
        }
        let (title, keep, instead) = match &retry {
            Save::Move { store, to, .. } => (format!("{store} was just put in {}", name(&now)), format!("Keep {}", name(&now)), format!("Use {}", name(to))),
            Save::Note { store, to, .. } => (
                now.as_ref().map_or(format!("{store}'s note was just removed"), |n| format!("{store}'s note is now “{n}”")),
                "Keep it".into(),
                to.as_ref().map_or("Remove it".into(), |n| format!("Use “{n}”")),
            ),
            Save::Always { store, category, .. } => (
                now.as_ref().map_or(format!("{store}'s rule was just removed"), |n| format!("{store} always goes in {n} now")),
                now.as_ref().map_or("No rule".into(), |n| format!("Keep {n}")),
                format!("Use {category}"),
            ),
            Save::Rule { rule, .. } => (
                now.as_ref().map_or(format!("{}'s rule was just removed", rule.store), |n| format!("{} always goes in {n} now", rule.store)),
                now.as_ref().map_or("No rule".into(), |n| format!("Keep {n}")),
                rule.category.as_ref().map_or("Remove it".into(), |c| format!("Use {c}")),
            ),
            Save::Plan(Edit::Target { category, to, was, .. }) => {
                let money = |x: &Option<i64>| x.map_or("no Target".to_string(), |x| dollars(x, x % 100 != 0));
                (format!("{category} was just set to {}", money(was)), format!("Keep {}", money(was)), format!("Use {}", money(to)))
            }
            Save::Plan(Edit::Held(Held::Balance { account, day })) => {
                let money = |x: &Option<i64>| x.map_or("none".to_string(), |x| dollars(x, x % 100 != 0));
                (format!("{account}'s balance was just set to {}", money(&day.was)), format!("Keep {}", money(&day.was)), format!("Use {}", money(&day.to)))
            }
            Save::Unalways { .. } | Save::Dismiss { .. } | Save::Plan(_) => return,
        };
        self.live.conflict = Some(Conflict { title, keep, instead, retry });
        self.requeue();
        self.relist();
    }

    /// The person's own, over what someone else just saved.
    pub fn use_mine(&mut self, tx: &mut Tx) {
        if let Some(c) = self.live.conflict.take() {
            self.show(&c.retry);
            self.requeue();
            self.relist();
            tx.haptic(Haptic::Selection);
            self.save(c.retry, tx);
        }
    }

    // ------------------------------------------------------------ Signing in and out

    /// "Continue with Google": the system's sheet, on Budgy's sign-in page.
    pub fn sign_in(&mut self) {
        let first = Way::first(&base());
        self.attempt(if self.live.skip_link { Way::Scheme } else { first });
    }

    /// Until a sign-in finishes the link is tried once: a link iOS won't confirm can look like a cancel.
    fn attempt(&mut self, way: Way) {
        self.live.skip_link |= way == Way::Link;
        match Attempt::new(way).and_then(|a| show_sheet(&a.url(&base(), "iPhone"), a.way, a.id).map(|()| a)) {
            Ok(a) => (self.live.attempt, self.live.auth) = (Some(a), Auth::Waiting),
            Err(_) if way == Way::Link => self.attempt(Way::Scheme),
            Err(e) => {
                eprintln!("no sign-in sheet: {e}");
                self.live.auth = Auth::Out(Some("The sign-in page didn't open. Try again.".into()));
            }
        }
    }

    pub fn cancel_sign_in(&mut self) {
        #[cfg(target_os = "ios")]
        crate::auth_sheet::close();
        (self.live.attempt, self.live.auth) = (None, Auth::Out(None));
    }

    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    /// The sheet for attempt `id` closed: a code to trade, or None when it's settled here.
    fn closed(&mut self, id: u64, how: Closed) -> Option<(Attempt, String)> {
        // An earlier sheet's, or one given up on.
        if self.live.auth != Auth::Waiting || self.live.attempt.as_ref().map(|a| a.id) != Some(id) {
            return None;
        }
        let tried = self.live.attempt.take()?;
        let why = match how {
            Closed::Url(url) => match tried.code(&url) {
                Ok(code) => return Some((tried, code)),
                Err(SignInError::Denied) => None,
                Err(SignInError::Server(e)) if e == "not_allowed" => Some("That Google account can't use Budgy. Try another."),
                Err(_) => Some("That sign-in didn't finish. Start again."),
            },
            Closed::Cancelled => None,
            Closed::NoLink | Closed::Failed(_) if tried.way == Way::Link => {
                self.attempt(Way::Scheme);
                return None;
            }
            Closed::NoLink | Closed::Failed(_) => Some("The sign-in page didn't open. Try again."),
        };
        self.live.auth = Auth::Out(why.map(Into::into));
        None
    }

    /// The token this phone was given, if it's still waiting for one.
    fn signed_in(&mut self, token: String, tx: &mut Tx) {
        let base = base();
        if self.live.auth != Auth::Waiting {
            // Given up on meanwhile: don't leave a phone signed in.
            std::thread::spawn(move || {
                let _ = api::forget_token(&base);
                let _ = Client::new(&base, &token).sign_out();
            });
            return;
        }
        store::clear();
        self.open(Client::new(&base, &token), store::begin(), store::Copy::default(), tx);
        tx.haptic(Haptic::Notify(HapticOutcome::Success));
    }

    pub fn sign_out(&mut self) {
        let client = self.live.client.take();
        self.leave(None);
        std::thread::spawn(move || {
            store::clear();
            if let Err(e) = api::forget_token(&base()) {
                eprintln!("couldn't forget the sign-in: {e}");
            }
            // Offline, it stays on the web's Household page, to end there.
            if let Some(c) = client {
                let _ = c.sign_out();
            }
        });
    }

    /// Taken out of the Household, or not in one yet: still signed in, but none of a budget stays here.
    fn out_of_house(&mut self) {
        let live = std::mem::take(&mut self.live);
        self.anew();
        self.live = Live { auth: Auth::In, client: live.client, fails: live.fails, epoch: live.epoch + 1, ..Live::default() };
        if HANDLE.get().is_some() {
            store::clear();
        }
        self.live.session = if HANDLE.get().is_some() { store::begin() } else { live.session };
    }

    /// The server no longer takes this sign-in.
    fn ended(&mut self, why: String) {
        self.leave(Some(why));
        std::thread::spawn(|| {
            store::clear();
            let _ = api::forget_token(&base());
        });
    }

    /// Nothing of a budget, as when the app was new. An invitation being followed isn't part of one.
    pub(crate) fn anew(&mut self) {
        *self = State { lines_rev: self.lines_rev + 1, invitation: self.invitation.take(), ..State::empty() };
    }

    fn leave(&mut self, why: Option<String>) {
        self.anew();
        self.live.auth = Auth::Out(why);
    }
}

#[cfg(target_os = "ios")]
fn show_sheet(url: &str, way: Way, id: u64) -> Result<(), String> {
    crate::auth_sheet::open(url, way, move |how| {
        // `Closed` is only words; it's moved, never shared.
        on_ui(move |s, _| {
            if let Some((attempt, code)) = s.closed(id, how) {
                redeem(attempt, code);
            }
        });
    })
}

/// On a Mac no sheet opens: the sign-in just waits.
#[cfg(not(target_os = "ios"))]
fn show_sheet(_: &str, _: Way, _: u64) -> Result<(), String> {
    Ok(())
}

#[cfg_attr(not(target_os = "ios"), allow(dead_code))]
fn redeem(attempt: Attempt, code: String) {
    std::thread::spawn(move || {
        let base = base();
        match attempt.redeem(&base, &code) {
            Ok(token) => {
                if let Err(e) = api::save_token(&base, &token) {
                    eprintln!("couldn't keep the sign-in: {e}");
                }
                on_ui(move |s, tx| s.signed_in(token, tx));
            }
            Err(why) => on_ui(move |s, _| {
                if s.live.auth == Auth::Waiting {
                    s.live.auth = Auth::Out(Some(why));
                }
            }),
        }
    });
}

#[cfg(test)]
pub(crate) mod tests;
