//! Bank connections: what SimpleFIN Bridge shares, which Account each of them feeds, and whether they're syncing.
//!
//! All of it is asked of the server while the person waits (`Ask::Banks`), and shows only once it's so. A setup token
//! works once: it's sent, and never kept.

use rune::{TextEdit, Tx};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::api::{Client, Error};
use crate::house::{Ask, Told};
use crate::live::Job;
use crate::model::Kind;
use crate::plan::Form;
use crate::state::{Page, State, Tab};

/// Where a person signs in to Bridge, for a token or to fix a bank.
pub const BRIDGE: &str = "https://bridge.simplefin.org/";
pub const SIGN_UP: &str = "https://bridge.simplefin.org/simplefin/create";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Banks {
    /// Whether one more can be connected.
    pub connects: bool,
    pub connections: Vec<Connection>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ready,
    Attention,
    Revoked,
    PaymentRequired,
    /// One this build doesn't know.
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub name: String,
    /// Who connected it.
    pub by: String,
    pub status: Status,
    /// "All 3 linked accounts syncing".
    pub syncing: String,
    /// When Bridge was last read, in seconds.
    pub checked: Option<u64>,
    /// What's wrong with all of it.
    pub problem: Option<String>,
    /// And with some of its banks.
    pub banks: Vec<Trouble>,
    pub accounts: Vec<Found>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Trouble {
    pub institution: String,
    /// `sign-in`, `failed` or `other`.
    pub trouble: String,
    /// Bridge's own words.
    pub said: Vec<String>,
    /// The Accounts that wait on it.
    pub affects: Vec<String>,
}

/// An account Bridge shares.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub id: String,
    pub name: String,
    pub bank: String,
    /// A guess, from its name.
    pub kind: Kind,
    /// The Account it feeds.
    pub feeds: Option<String>,
    pub usable: bool,
    pub problem: Option<String>,
}

/// Which one: its connection and its own id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub connection: String,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum What {
    Create { name: String, owner: String, kind: Kind, institution: Option<String> },
    Link(String),
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    #[serde(flatten)]
    pub from: Source,
    #[serde(flatten)]
    pub what: What,
}

/// What a sync brought to one Account.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Synced {
    pub account: String,
    pub added: u32,
    pub money_in: u32,
    pub error: Option<String>,
}

#[derive(Clone, PartialEq)]
pub enum BankAsk {
    Look,
    Connect { name: String, token: String },
    Reconnect { id: String, token: String },
    Refresh { id: String },
    Disconnect { id: String },
    Feed { account: String, from: Option<Source>, was: Option<Source> },
    Add(Vec<Choice>),
    /// Each connection with something linked, or one account that failed.
    Sync(Vec<String>),
    Again(Source),
}

/// Without the token.
impl std::fmt::Debug for BankAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.path())
    }
}

#[derive(Deserialize)]
struct Got {
    banks: Banks,
    #[serde(default)]
    synced: Vec<Synced>,
}

impl BankAsk {
    fn path(&self) -> &'static str {
        match self {
            BankAsk::Look => "banks",
            BankAsk::Connect { .. } => "banks/connect",
            BankAsk::Reconnect { .. } => "banks/reconnect",
            BankAsk::Refresh { .. } => "banks/refresh",
            BankAsk::Disconnect { .. } => "banks/disconnect",
            BankAsk::Feed { .. } => "banks/feed",
            BankAsk::Add(_) => "banks/add",
            BankAsk::Sync(_) | BankAsk::Again(_) => "banks/sync",
        }
    }

    pub fn run(&self, c: &Client) -> Result<Told, Error> {
        let sent = match self {
            BankAsk::Look => return c.banks().map(|b| Told::Banks(Box::new(b), vec![])),
            BankAsk::Sync(ids) => {
                // One that fails doesn't keep the others from theirs.
                let (mut last, mut all, mut why) = (None, vec![], None);
                for id in ids {
                    match c.send::<Got>(self.path(), &json!({ "id": id })) {
                        Ok(got) => {
                            all.extend(got.synced);
                            last = Some(got.banks);
                        }
                        Err(e) => why = Some(e),
                    }
                }
                return match (last, why) {
                    (Some(b), why) => {
                        if let Some(Error::Refused(why)) = why {
                            all.push(Synced { account: String::new(), added: 0, money_in: 0, error: Some(why) });
                        }
                        Ok(Told::Banks(Box::new(b), all))
                    }
                    (None, why) => Err(why.unwrap_or(Error::Offline)),
                };
            }
            BankAsk::Connect { name, token } => json!({ "name": name, "token": token }),
            BankAsk::Reconnect { id, token } => json!({ "id": id, "token": token }),
            BankAsk::Refresh { id } | BankAsk::Disconnect { id } => json!({ "id": id }),
            BankAsk::Feed { account, from, was } => json!({ "account": account, "from": from, "was": was }),
            BankAsk::Add(choices) => json!({ "choices": choices }),
            BankAsk::Again(from) => json!({ "id": from.connection, "only": from.id }),
        };
        c.send::<Got>(self.path(), &sent).map(|g| Told::Banks(Box::new(g.banks), g.synced))
    }
}

/// What to do with each account that feeds nothing yet.
pub struct AddForm {
    pub rows: Vec<AddRow>,
    /// The one being looked at, and what of it is being chosen.
    pub at: Option<usize>,
    pub part: AddPart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddPart {
    None,
    Kind,
    Owner,
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    New,
    Link,
    Skip,
}

pub struct AddRow {
    pub from: Source,
    pub found: String,
    pub bank: String,
    pub way: Way,
    pub name: TextEdit,
    pub kind: Kind,
    pub owner: String,
    pub link: Option<String>,
}

impl AddRow {
    /// Where it goes.
    pub fn to(&self) -> Option<String> {
        match self.way {
            Way::New => Some(self.name.text.trim().to_string()),
            Way::Link => self.link.clone(),
            Way::Skip => None,
        }
    }
}

/// How often what shows them asks again.
const LOOK: f64 = 15.0;

pub fn ago(at: u64, now: u64) -> String {
    let m = (now.saturating_sub(at) + 30) / 60;
    match m {
        0 => "just now".into(),
        1..60 => format!("{m} min ago"),
        60..90 => "1 hour ago".into(),
        90..1410 => format!("{} hours ago", (m + 30) / 60),
        1410..2160 => "yesterday".into(),
        _ => format!("{} days ago", (m + 720) / 1440),
    }
}

impl Banks {
    pub fn all(&self) -> impl Iterator<Item = (&Connection, &Found)> {
        self.connections.iter().flat_map(|c| c.accounts.iter().map(move |a| (c, a)))
    }

    pub fn feeding(&self, account: &str) -> Option<(&Connection, &Found)> {
        self.all().find(|(_, a)| a.feeds.as_deref() == Some(account))
    }

    /// Those that could feed an Account and don't.
    pub fn free(&self) -> Vec<(&Connection, &Found)> {
        self.all().filter(|(_, a)| a.usable && a.feeds.is_none()).collect()
    }

    /// What needs the person, in a few words.
    pub fn note(&self) -> Option<(String, bool)> {
        if self.connections.iter().any(|c| matches!(c.status, Status::Revoked | Status::PaymentRequired)) {
            return Some(("Your banks need reconnecting".into(), true));
        }
        let all: Vec<&Trouble> = self.connections.iter().flat_map(|c| &c.banks).collect();
        let sign = all.iter().filter(|b| b.trouble == "sign-in").count();
        match (sign, all.len()) {
            (0, 0) => self.connections.iter().any(|c| c.problem.is_some()).then(|| ("Your banks need a look".into(), false)),
            (0, 1) => Some(("1 bank had trouble".into(), false)),
            (0, n) => Some((format!("{n} banks had trouble"), false)),
            (1, _) => Some(("1 bank needs a sign-in".into(), false)),
            (n, _) => Some((format!("{n} banks need a sign-in"), false)),
        }
    }

    pub fn linked(&self) -> Vec<String> {
        self.connections.iter().filter(|c| c.accounts.iter().any(|a| a.feeds.is_some())).map(|c| c.id.clone()).collect()
    }
}

pub fn from(c: &Connection, a: &Found) -> Source {
    Source { connection: c.id.clone(), id: a.id.clone() }
}

impl State {
    pub fn open_banks(&mut self, tx: &mut Tx) {
        (self.asking.next_banks, self.asking.synced, self.asking.why) = (0.0, None, None);
        self.open_page(Page::Banks, "", tx);
        self.live_poll(tx);
    }

    /// While something on screen shows them, they're asked for again now and then.
    pub(crate) fn look_at_banks(&mut self, tx: &mut Tx) {
        let shown = match self.nav.top() {
            Page::Banks | Page::Account => true,
            Page::Tabs => self.tab == Tab::Accounts,
            _ => false,
        };
        if !shown || self.asking.looking_banks || self.asking.busy.is_some() || tx.clock() < self.asking.next_banks {
            return;
        }
        self.asking.looking_banks = true;
        self.ask(Job::House(Ask::Banks(BankAsk::Look)));
    }

    pub fn ask_banks(&mut self, ask: BankAsk, tx: &mut Tx) {
        self.asking.synced = None;
        self.ask_house(Ask::Banks(ask), tx);
    }

    pub(crate) fn heard_banks(&mut self, ask: &BankAsk, banks: Banks, synced: Vec<Synced>, tx: &mut Tx) {
        self.banks = Some(banks);
        self.asking.next_banks = tx.clock() + LOOK;
        if *ask == BankAsk::Look {
            return;
        }
        self.form = None;
        if matches!(ask, BankAsk::Sync(_) | BankAsk::Again(_)) {
            self.asking.synced = Some(synced);
        }
        // What was connected has Accounts to choose for it.
        if matches!(ask, BankAsk::Connect { .. }) {
            self.add_form(None);
        }
        if self.is_live() && matches!(ask, BankAsk::Sync(_) | BankAsk::Again(_) | BankAsk::Add(_)) {
            self.soon(tx);
        }
    }

    /// Every account that feeds nothing yet, or only one.
    pub fn add_form(&mut self, only: Option<&Source>) {
        let Some(b) = &self.banks else { return };
        let rows: Vec<AddRow> = b
            .free()
            .into_iter()
            .map(|(c, a)| (from(c, a), a))
            .filter(|(f, _)| only.is_none_or(|o| o == f))
            .map(|(from, a)| {
                let cut = |x: &str| x.trim().chars().take(60).collect::<String>();
                // One of its name here already is likely the same one.
                let same = self.linkable().into_iter().find(|n| n.to_lowercase() == a.name.trim().to_lowercase());
                AddRow { from, found: a.name.clone(), bank: cut(&a.bank), way: if same.is_some() { Way::Link } else { Way::New }, name: TextEdit::new(cut(&a.name)), kind: a.kind, owner: "Joint".into(), link: same }
            })
            .collect();
        if rows.is_empty() {
            return;
        }
        self.asking.why = None;
        self.form = Some(Form::Add(Box::new(AddForm { at: (rows.len() == 1).then_some(0), rows, part: AddPart::None })));
    }

    /// Open Accounts nothing feeds yet.
    pub fn linkable(&self) -> Vec<String> {
        let fed = |n: &str| self.banks.as_ref().is_some_and(|b| b.feeding(n).is_some());
        self.accounts.iter().flat_map(|a| &a.accounts).filter(|a| !a.is.closed && !fed(&a.name)).map(|a| a.name.clone()).collect()
    }

    /// What the sheet would add, or what's in the way.
    pub fn to_add(&self, form: &AddForm) -> Result<Vec<Choice>, &'static str> {
        let (mut out, mut names) = (vec![], vec![]);
        for r in form.rows.iter().filter(|r| r.way != Way::Skip) {
            let Some(to) = r.to() else { return Err("Choose the Account for each one you link.") };
            let low = to.to_lowercase();
            if names.contains(&low) {
                return Err("Two of them go to the same Account.");
            }
            if r.way == Way::New && (to.is_empty() || self.accounts.iter().flat_map(|a| &a.accounts).any(|a| a.name.to_lowercase() == low)) {
                return Err("Each new Account needs a name that isn't taken.");
            }
            names.push(low);
            let what = match r.way {
                Way::Link => What::Link(to),
                _ => What::Create { name: to, owner: r.owner.clone(), kind: r.kind, institution: Some(r.bank.clone()).filter(|b| !b.is_empty()) },
            };
            out.push(Choice { from: r.from.clone(), what });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sent_is_what_the_server_reads() {
        let from = Source { connection: "c".into(), id: "p".into() };
        let link = Choice { from: from.clone(), what: What::Link("Card".into()) };
        assert_eq!(serde_json::to_value(&link).unwrap(), json!({ "connection": "c", "id": "p", "link": "Card" }));
        let new = Choice { from, what: What::Create { name: "Visa".into(), owner: "Joint".into(), kind: Kind::Credit, institution: None } };
        assert_eq!(serde_json::to_value(&new).unwrap(), json!({ "connection": "c", "id": "p", "create": { "name": "Visa", "owner": "Joint", "kind": "credit", "institution": null } }));
    }

    #[test]
    fn a_token_is_never_written_out() {
        let ask = Ask::Banks(BankAsk::Connect { name: "x".into(), token: "hush".into() });
        assert!(!format!("{ask:?}").contains("hush"));
    }

    #[test]
    fn adding_needs_names_of_their_own() {
        let mut s = State::demo();
        s.add_form(None);
        let Some(Form::Add(mut f)) = s.form.take() else { panic!() };
        assert!(f.rows.len() > 1);
        assert_eq!(s.to_add(&f).unwrap().len(), f.rows.len());
        let taken = s.accounts.as_ref().unwrap().accounts[0].name.clone();
        f.rows[0].name = TextEdit::new(taken.to_uppercase());
        f.rows[0].way = Way::New;
        assert!(s.to_add(&f).is_err());
        f.rows[0].way = Way::Link;
        f.rows[0].link = None;
        assert!(s.to_add(&f).is_err());
        f.rows[0].way = Way::Skip;
        assert_eq!(s.to_add(&f).unwrap().len(), f.rows.len() - 1);
        f.rows[0].way = Way::New;
        f.rows[0].name = TextEdit::new(format!(" {} ", f.rows[1].to().unwrap()));
        assert!(s.to_add(&f).is_err());
    }

    #[test]
    fn the_demo_adds_links_and_lets_go() {
        let mut s = State::demo();
        let tx = &mut Tx::at(1.0);
        let free = s.banks.as_ref().unwrap().free().len();
        s.add_form(None);
        let Some(Form::Add(f)) = &s.form else { panic!() };
        let all = s.to_add(f).unwrap();
        s.ask_banks(BankAsk::Add(all), tx);
        assert!(free > 0 && s.form.is_none() && s.banks.as_ref().unwrap().free().is_empty());
        let (account, was) = {
            let b = s.banks.as_ref().unwrap();
            let (c, a) = b.all().find(|(_, a)| a.feeds.is_some()).unwrap();
            (a.feeds.clone().unwrap(), from(c, a))
        };
        s.ask_banks(BankAsk::Feed { account: account.clone(), from: None, was: Some(was) }, tx);
        assert!(s.banks.as_ref().unwrap().feeding(&account).is_none());
    }

    #[test]
    fn how_long_ago() {
        for (m, said) in [(0, "just now"), (12, "12 min ago"), (61, "1 hour ago"), (180, "3 hours ago"), (1500, "yesterday"), (4320, "3 days ago")] {
            assert_eq!(ago(1_000_000, 1_000_000 + m * 60), said);
        }
    }
}
