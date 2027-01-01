//! Setup's steps, Agents' tokens, starting a Household, and how the app looks. The first three are the server's, asked
//! while the person waits (`Ask::Own`); a token is said once, shown, and never kept.

use std::sync::atomic::{AtomicU8, Ordering};

use rune::{Haptic, HapticOutcome, TextEdit, Tx};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{Client, Error};
use crate::house::{Ask, Told};
use crate::live::Job;
use crate::model::parse_dollars;
use crate::plan::{Edit, Form, typed};
use crate::state::{Page, State, Tab};

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Setup {
    pub steps: Vec<Step>,
    pub finished: bool,
    /// Put away: it isn't on Overview any more.
    pub dismissed: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Step {
    pub id: String,
    pub done: bool,
    pub skipped: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Agents {
    pub url: String,
    /// What to ask one to do each morning.
    pub daily: String,
    pub tokens: Vec<Token>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Token {
    pub id: String,
    pub name: String,
    pub used: Option<String>,
    /// It may import and change things, not only read.
    pub edits: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Own {
    Setup,
    /// `skipped`, `done`, or neither.
    Mark { step: String, mark: Option<&'static str> },
    PutAway,
    Agents,
    Agent { name: String, edits: bool },
    Stop { id: String },
    /// A Household of one's own.
    Start { name: String, zone: Option<String>, person: String },
}

impl Own {
    /// Nobody is waiting for it.
    pub fn quiet(&self) -> bool {
        matches!(self, Own::Setup | Own::Agents)
    }

    pub fn run(&self, c: &Client) -> Result<Told, Error> {
        #[derive(Deserialize)]
        struct Got {
            token: Option<String>,
            agents: Agents,
        }
        let agents = |path: &str, sent: Value| c.send::<Got>(path, &sent).map(|g| Told::Agents(Box::new(g.agents), g.token));
        let mark = |sent: Value| c.send("setup/mark", &sent).map(Told::Setup);
        match self {
            Own::Setup => c.get("setup").map(Told::Setup),
            Own::Mark { step, mark: to } => mark(json!({ "step": step, "mark": to })),
            Own::PutAway => mark(json!({ "dismissed": true })),
            Own::Agents => c.get("agents").map(|a| Told::Agents(Box::new(a), None)),
            Own::Agent { name, edits } => agents("agents/create", json!({ "name": name, "edits": edits })),
            Own::Stop { id } => agents("agents/revoke", json!({ "id": id })),
            Own::Start { name, zone, person } => {
                let mut sent = json!({ "name": name, "people": [person] });
                if let Some(z) = zone {
                    sent["timeZone"] = json!(z);
                }
                c.send::<Value>("household/start", &sent).map(|_| Told::Joined)
            }
        }
    }
}

/// A step's name and what it's for.
pub fn words(step: &str) -> (&'static str, &'static str) {
    match step {
        "household" => ("Your Household", "Its name, and who's in it"),
        "partner" => ("Invite your partner", "You both see and change one budget"),
        "categories" => ("Choose your Categories", "Hide the ones you don't need"),
        "connect" => ("Connect your money", "Your cards and bank accounts"),
        "history" => ("Bring in history", "A few months back, so there's a typical month"),
        "sort" => ("Categorize your spending", "What came in with no Category"),
        "pay" => ("Add your pay", "So you see what's left of it"),
        "targets" => ("Set your Targets", "What each Category should cost a month"),
        "bills" => ("Add your bills", "Insurance, renewals and the like"),
        _ => ("Another step", ""),
    }
}

impl Setup {
    /// The first that's neither done nor skipped.
    pub fn next(&self) -> Option<&Step> {
        self.steps.iter().find(|s| !s.done && !s.skipped)
    }

    pub fn settled(&self) -> usize {
        self.steps.iter().filter(|s| s.done || s.skipped).count()
    }
}

/// A Category on its way to a first Target.
pub struct First {
    pub category: String,
    pub typical: i64,
    pub was: Option<i64>,
    pub amount: TextEdit,
}

pub struct AgentForm {
    pub name: TextEdit,
    pub edits: bool,
    /// Said once.
    pub token: Option<String>,
}

/// Someone signed in to no Household, starting theirs.
pub struct StartForm {
    pub name: TextEdit,
    pub person: TextEdit,
    /// They have an invitation instead.
    pub invited: bool,
}

/// How often Setup's own page asks again.
const LOOK: f64 = 10.0;

impl State {
    /// Overview's line for it, while there's something left and nobody put it away.
    pub fn to_set_up(&self) -> Option<&Setup> {
        self.setup.as_ref().filter(|s| !s.finished && !s.dismissed)
    }

    pub fn open_setup(&mut self, tx: &mut Tx) {
        self.asking.why = None;
        (self.asking.setup_tag, self.asking.next_own) = (None, 0.0);
        self.open_page(Page::Setup, "", tx);
        self.live_poll(tx);
    }

    pub fn open_agents(&mut self, tx: &mut Tx) {
        (self.asking.why, self.asking.next_own, self.asking.copied) = (None, 0.0, None);
        self.open_page(Page::Agents, "", tx);
        self.live_poll(tx);
    }

    /// What's asked for while it's looked at: Setup on Overview only once something has changed.
    pub(crate) fn look_at_own(&mut self, tx: &mut Tx) {
        if self.asking.looking_own || self.asking.busy.is_some() {
            return;
        }
        let (now, tag) = (tx.clock(), &self.live.tag);
        let over = self.setup.as_ref().is_some_and(|s| s.finished || s.dismissed);
        let own = match self.nav.top() {
            Page::Setup if now >= self.asking.next_own => Own::Setup,
            Page::Agents if now >= self.asking.next_own => Own::Agents,
            Page::Tabs if self.tab == Tab::Overview && self.loaded && !over && !tag.is_empty() && now >= self.asking.next_own && self.asking.setup_tag.as_ref() != Some(tag) => Own::Setup,
            _ => return,
        };
        if own == Own::Setup {
            self.asking.setup_tag = Some(self.live.tag.clone());
        }
        self.asking.looking_own = true;
        self.ask(Job::House(Ask::Own(own)));
    }

    pub(crate) fn looked_at_own(&mut self, own: &Own, had: bool, now: f64) {
        (self.asking.looking_own, self.asking.next_own) = (false, now + LOOK);
        if *own == Own::Setup && !had {
            self.asking.setup_tag = None;
        }
    }

    /// To where a step is done.
    pub fn take_step(&mut self, step: &str, tx: &mut Tx) {
        let to = |s: &mut State, tab: Tab, tx: &mut Tx| {
            while s.nav.can_pop() {
                s.back(tx);
            }
            s.tab = tab;
        };
        match step {
            "household" => {
                self.open_house(tx);
                self.house_form(tx);
            }
            "partner" => {
                self.open_house(tx);
                if self.house.as_ref().is_some_and(|h| h.manage) {
                    self.form = Some(Form::Invite { email: TextEdit::new(""), link: None });
                }
            }
            "categories" => self.open_page(Page::Tidy, "", tx),
            "connect" => {
                to(self, Tab::Accounts, tx);
                self.on_money = false;
            }
            "history" if self.accounts.as_ref().is_some_and(|a| !a.accounts.is_empty()) => self.open_updates(tx),
            "history" => to(self, Tab::Accounts, tx),
            "sort" => {
                to(self, Tab::Overview, tx);
                let mut lens = crate::lens::Lens::default();
                lens.toggle(crate::lens::Filter::Flag(crate::lens::Flag::Uncategorized));
                self.show_only(lens, tx);
            }
            "pay" => {
                self.open_page(Page::Pay, "", tx);
                if self.plan.as_ref().is_some_and(|p| p.pay.schedules.is_empty()) {
                    self.pay_form(None);
                }
            }
            "targets" => self.open_firsts(tx),
            _ => {
                to(self, Tab::Plan, tx);
                self.on_bills = true;
            }
        }
    }

    /// Every Everyday Category, each at its Target or starting from its typical month, the largest first.
    pub fn open_firsts(&mut self, tx: &mut Tx) {
        let Some(p) = &self.plan else { return };
        let at = p.spans.iter().position(|s| s.months == 3).unwrap_or(0);
        let mut all: Vec<First> = p
            .categories
            .iter()
            .filter(|c| !c.housing && !c.hidden && c.name != crate::demo::UNSORTED)
            .map(|c| {
                let typical = c.typical.get(at).copied().unwrap_or(0);
                // The next $10 up.
                let start = if typical > 0 { (typical + 999) / 1000 * 1000 } else { 0 };
                First { category: c.name.clone(), typical, was: c.target, amount: typed(c.target.unwrap_or(start)) }
            })
            .collect();
        all.sort_by(|a, b| b.typical.cmp(&a.typical).then_with(|| a.category.cmp(&b.category)));
        self.firsts = all;
        self.open_page(Page::Firsts, "", tx);
    }

    /// What's typed that isn't a Target yet; None if one can't be read.
    pub fn firsts_to_save(&self) -> Option<Vec<(String, i64, Option<i64>)>> {
        let mut out = vec![];
        for x in &self.firsts {
            if x.amount.text.trim().is_empty() {
                continue;
            }
            let to = parse_dollars(&x.amount.text)?;
            if to > 0 && x.was != Some(to) {
                // As that month has it: one from an earlier month stays there.
                let p = self.plan.as_ref()?;
                let was = self.plan_category(&x.category)?.targets.iter().find(|t| t.starts_month == p.month).map(|t| t.amount);
                out.push((x.category.clone(), to, was));
            }
        }
        Some(out)
    }

    pub fn save_firsts(&mut self, tx: &mut Tx) {
        let Some(all) = self.firsts_to_save().filter(|a| !a.is_empty()) else { return };
        let month = self.plan.as_ref().map_or(String::new(), |p| p.month.clone());
        for (category, to, was) in all {
            self.edit(Edit::Target { category, month: month.clone(), to: Some(to), was }, tx);
        }
        // Undo would take back only the last of them.
        self.edited = None;
        self.back(tx);
    }

    pub fn agent_form(&mut self) {
        (self.asking.why, self.asking.copied) = (None, None);
        self.form = Some(Form::Agent(Box::new(AgentForm { name: TextEdit::new(""), edits: false, token: None })));
    }

    /// Their name as Google has it, to start from. What's typed already stays.
    pub(crate) fn begin_start(&mut self, name: &str) {
        let first = name.split_whitespace().next().unwrap_or_default();
        self.starting.get_or_insert_with(|| StartForm { name: TextEdit::new("Home"), person: TextEdit::new(first), invited: false });
    }

    /// They may start one, and haven't an invitation in hand.
    pub fn may_start(&self) -> Option<&StartForm> {
        self.starting.as_ref().filter(|x| self.live.starts && !x.invited && self.asking.invited.is_none() && self.asking.link.text.is_empty())
    }

    pub fn start_household(&mut self, tx: &mut Tx) {
        let Some(x) = &self.starting else { return };
        let (name, person) = (x.name.text.trim().to_string(), x.person.text.trim().to_string());
        if name.is_empty() || person.is_empty() {
            return;
        }
        self.ask_house(Ask::Own(Own::Start { name, zone: iana_time_zone::get_timezone().ok(), person }), tx);
    }

    pub(crate) fn heard_own(&mut self, own: &Own, told: Told, tx: &mut Tx) {
        match told {
            Told::Setup(s) => self.setup = Some(s),
            Told::Agents(a, token) => {
                self.agents = Some(*a);
                match (&mut self.form, own) {
                    (Some(Form::Agent(x)), Own::Agent { .. }) => x.token = token,
                    (Some(Form::Unagent { .. }), Own::Stop { .. }) => self.form = None,
                    _ => {}
                }
            }
            _ => {}
        }
        if !own.quiet() {
            tx.haptic(Haptic::Notify(HapticOutcome::Success));
        }
    }
}

// ------------------------------------------------------------ Light or dark

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Shade {
    /// As the iPhone is.
    Auto,
    Light,
    Dark,
}

/// The phone's own, whoever is signed in.
static SHADE: AtomicU8 = AtomicU8::new(0);

pub fn shade() -> Shade {
    match SHADE.load(Ordering::Relaxed) {
        1 => Shade::Light,
        2 => Shade::Dark,
        _ => Shade::Auto,
    }
}

pub fn is_dark(system: bool) -> bool {
    match shade() {
        Shade::Auto => system,
        x => x == Shade::Dark,
    }
}

pub fn set_shade(to: Shade) {
    SHADE.store(to as u8, Ordering::Relaxed);
    crate::store::keep_shade(to as u8);
}

/// As it was left, before the first frame.
pub fn load_shade() {
    SHADE.store(crate::store::shade(), Ordering::Relaxed);
}

/// The status bar, the keyboard and the share sheet too.
#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
pub fn tell_system() {
    static TOLD: AtomicU8 = AtomicU8::new(0);
    let to = SHADE.load(Ordering::Relaxed);
    if TOLD.load(Ordering::Relaxed) == to || objc2::MainThreadMarker::new().is_none() {
        return;
    }
    if let Some(window) = crate::auth_sheet::window() {
        // UIUserInterfaceStyle: unspecified, light, dark. On the main thread.
        let _: () = unsafe { objc2::msg_send![&*window, setOverrideUserInterfaceStyle: isize::from(to)] };
        TOLD.store(to, Ordering::Relaxed);
    }
}

#[cfg(not(target_os = "ios"))]
pub fn tell_system() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_leads_to_where_its_done() {
        let steps = State::demo().setup.unwrap().steps;
        assert_eq!(steps.len(), 9);
        for step in steps {
            let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
            s.open_setup(tx);
            s.take_step(&step.id, tx);
            let went = *s.nav.top() != Page::Setup || s.form.is_some();
            assert!(went && words(&step.id).0 != "Another step", "{}", step.id);
        }
    }

    #[test]
    fn first_targets_start_from_a_typical_month_and_save_only_what_changed() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.open_firsts(tx);
        assert!(!s.firsts.is_empty() && s.firsts.windows(2).all(|w| w[0].typical >= w[1].typical));
        let fresh = s.firsts_to_save().unwrap().len();
        let i = s.firsts.iter().position(|x| x.was.is_some()).unwrap();
        s.firsts[i].amount = TextEdit::new("123");
        let name = s.firsts[i].category.clone();
        assert_eq!(s.firsts_to_save().unwrap().len(), fresh + 1);
        s.firsts[i].amount = TextEdit::new("12x");
        assert!(s.firsts_to_save().is_none());
        s.firsts[i].amount = TextEdit::new("123");
        s.save_firsts(tx);
        assert_eq!(s.plan_category(&name).unwrap().target, Some(12300));
        assert!(*s.nav.top() == Page::Tabs && s.edited.is_none());
    }

    #[test]
    fn an_agents_token_is_said_once_and_stopped() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        let n = s.agents.as_ref().unwrap().tokens.len();
        s.agent_form();
        s.ask_house(Ask::Own(Own::Agent { name: "Digest".into(), edits: false }), tx);
        let Some(Form::Agent(x)) = &s.form else { panic!() };
        assert!(x.token.is_some() && s.agents.as_ref().unwrap().tokens.len() == n + 1);
        let id = s.agents.as_ref().unwrap().tokens[0].id.clone();
        s.form = Some(Form::Unagent { id: id.clone() });
        s.ask_house(Ask::Own(Own::Stop { id }), tx);
        assert!(s.form.is_none() && s.agents.as_ref().unwrap().tokens.len() == n);
    }
}
