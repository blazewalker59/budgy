//! The Household: its setup, who's in it, and this person's phones.
//!
//! Its setup changes as the Plan does: at once, in line, with Undo. Who's in it doesn't: that's asked of the server
//! while the person waits, and shows only once it's so. What a phone may do is the server's to say (`manage`).

use rune::{Haptic, HapticOutcome, TextEdit, Tx};
use serde::{Deserialize, Serialize};

use crate::api::{Client, Error};
use crate::banks::{BankAsk, Banks, Synced};
use crate::live::{Auth, Job};
use crate::plan::{Edit, Form};
use crate::setup::{self, Own};
use crate::state::{Page, State};
use crate::updates::{FileView, UpdateAsk, Updates};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Setup {
    pub name: String,
    pub time_zone: String,
    /// Whom Accounts are filed to, besides Joint.
    pub people: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct House {
    pub basics: Setup,
    /// Its time zone, in words.
    pub zone: String,
    /// Whether this person may say who's in it, from here.
    #[serde(default)]
    pub manage: bool,
    pub members: Vec<Member>,
    pub invites: Vec<Invite>,
    pub phones: Vec<Phone>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    pub email: String,
    pub owner: bool,
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invite {
    pub id: String,
    pub email: String,
    pub expires: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phone {
    pub id: String,
    pub name: String,
    pub last_used_at: String,
    /// This one.
    pub here: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    pub id: String,
    pub name: String,
}

/// Something asked of the server while the person waits.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Look,
    Zones,
    Banks(BankAsk),
    Updates(UpdateAsk),
    Own(Own),
    SignOut { phone: String },
    Invite { email: String },
    Uninvite { id: String },
    Remove { member: String },
    /// Hand the Household over.
    Owner { member: String },
    /// Whose Household an invitation is to, and then into it.
    Invited { token: String },
    Join { token: String },
}

pub enum Told {
    House(Box<House>),
    Zones(Vec<Zone>),
    /// An invitation's link, which the server says only once.
    Link(String, Box<House>),
    Invited(String),
    Joined,
    Banks(Box<Banks>, Vec<Synced>),
    /// And a token just made, which the server says only once.
    Updates(Box<Updates>, Option<String>),
    File(Box<FileView>),
    Setup(setup::Setup),
    /// And a token just made.
    Agents(Box<setup::Agents>, Option<String>),
}

impl Ask {
    pub fn run(&self, c: &Client) -> Result<Told, Error> {
        let house = |r: Result<House, Error>| r.map(|h| Told::House(Box::new(h)));
        match self {
            Ask::Look => house(c.house()),
            Ask::Banks(ask) => ask.run(c),
            Ask::Updates(ask) => ask.run(c),
            Ask::Own(own) => own.run(c),
            Ask::Zones => c.zones().map(Told::Zones),
            Ask::SignOut { phone } => house(c.tell("phones/sign-out", "id", phone)),
            Ask::Invite { email } => {
                #[derive(Deserialize)]
                struct Made {
                    link: String,
                    household: House,
                }
                c.tell::<Made>("household/invite", "email", email).map(|m| Told::Link(m.link, Box::new(m.household)))
            }
            Ask::Uninvite { id } => house(c.tell("household/uninvite", "id", id)),
            Ask::Remove { member } => house(c.tell("household/remove", "member", member)),
            Ask::Owner { member } => house(c.tell("household/owner", "member", member)),
            Ask::Invited { token } => {
                #[derive(Deserialize)]
                struct To {
                    name: String,
                }
                c.tell::<To>("join/look", "token", token).map(|t| Told::Invited(t.name))
            }
            Ask::Join { token } => c.tell::<serde_json::Value>("join", "token", token).map(|_| Told::Joined),
        }
    }
}

/// What's read and under way, signed in.
#[derive(Default)]
pub struct Asking {
    pub zones: Vec<Zone>,
    /// What the person is waiting for.
    pub busy: Option<Ask>,
    /// Why it didn't happen.
    pub why: Option<String>,
    looking: bool,
    next: f64,
    pub looking_banks: bool,
    pub next_banks: f64,
    pub looking_updates: bool,
    pub next_updates: f64,
    /// What was last copied, for its button to say so.
    pub copied: Option<&'static str>,
    pub looking_own: bool,
    pub next_own: f64,
    /// What the Household was at when Overview last asked how far its setup is.
    pub setup_tag: Option<String>,
    /// What the last sync brought.
    pub synced: Option<Vec<Synced>>,
    /// The invitation link typed by someone in no Household yet, and whose it is.
    pub link: TextEdit,
    pub invited: Option<(String, String)>,
}

pub struct HouseForm {
    pub name: TextEdit,
    pub people: Vec<TextEdit>,
    pub zone: String,
    pub picking: bool,
    pub find: TextEdit,
}

/// The server's own limit.
pub const MOST_PEOPLE: usize = 12;
/// How often a page that shows who's in the Household asks again.
const LOOK: f64 = 5.0;

/// The token in an invitation's link, or by itself.
pub fn token(link: &str) -> Option<String> {
    let last = link.trim().trim_end_matches('/').rsplit('/').next()?;
    let last = last.split(['?', '#']).next()?;
    (last.len() == 43 && last.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')).then(|| last.to_string())
}

impl State {
    pub fn open_house(&mut self, tx: &mut Tx) {
        self.asking.next = 0.0;
        self.open_page(Page::House, "", tx);
        self.live_poll(tx);
    }

    /// While its page is open, it's asked for again every few seconds.
    pub(crate) fn look_at_house(&mut self, tx: &mut Tx) {
        if *self.nav.top() != Page::House || self.asking.looking || self.asking.busy.is_some() || tx.clock() < self.asking.next {
            return;
        }
        // One with its setup still to save would show as it was.
        if self.live.saves.iter().any(|s| matches!(s, crate::live::Save::Plan(Edit::House { .. }))) {
            return;
        }
        self.asking.looking = true;
        self.ask(Job::House(Ask::Look));
    }

    /// Asks it, and the person waits.
    pub fn ask_house(&mut self, ask: Ask, tx: &mut Tx) {
        if self.asking.busy.is_some() {
            return;
        }
        tx.blur();
        self.asking.why = None;
        if !self.is_live() {
            return crate::demo::house(self, &ask, tx);
        }
        self.asking.busy = Some(ask.clone());
        self.ask(Job::House(ask));
    }

    pub(crate) fn heard_house(&mut self, ask: &Ask, r: Result<Told, Error>, tx: &mut Tx) {
        let quiet = matches!(ask, Ask::Look | Ask::Zones | Ask::Banks(BankAsk::Look) | Ask::Updates(UpdateAsk::Look)) || matches!(ask, Ask::Own(o) if o.quiet());
        if *ask == Ask::Banks(BankAsk::Look) {
            self.asking.looking_banks = false;
            self.asking.next_banks = tx.clock() + 15.0;
        } else if *ask == Ask::Updates(UpdateAsk::Look) {
            self.looked_at_updates(tx.clock());
        } else if let Ask::Own(own) = ask
            && quiet
        {
            self.looked_at_own(own, r.is_ok(), tx.clock());
        } else if *ask == Ask::Look {
            self.asking.looking = false;
            self.asking.next = tx.clock() + LOOK;
        } else if !quiet {
            self.asking.busy = None;
        }
        match r {
            Ok(Told::Zones(z)) => self.asking.zones = z,
            // One begun before a change that's under way now is out of date.
            Ok(Told::House(_) | Told::Banks(..) | Told::Updates(..) | Told::Setup(_) | Told::Agents(..)) if quiet && self.asking.busy.is_some() => {}
            Ok(Told::Banks(b, synced)) => {
                if let Ask::Banks(ask) = ask {
                    self.heard_banks(ask, *b, synced, tx);
                }
                if !quiet {
                    tx.haptic(Haptic::Notify(HapticOutcome::Success));
                }
            }
            Ok(told @ (Told::Updates(..) | Told::File(_))) => {
                if let Ask::Updates(ask) = ask {
                    self.heard_updates(ask, told, tx);
                }
            }
            Ok(told @ (Told::Setup(_) | Told::Agents(..))) => {
                if let Ask::Own(own) = ask {
                    self.heard_own(own, told, tx);
                }
            }
            Ok(Told::House(h)) => {
                self.house = Some(*h);
                if !quiet {
                    self.form = None;
                    tx.haptic(Haptic::Notify(HapticOutcome::Success));
                }
            }
            Ok(Told::Link(link, h)) => {
                self.house = Some(*h);
                if let Some(Form::Invite { link: to, .. }) = &mut self.form {
                    *to = Some(link);
                }
                tx.haptic(Haptic::Notify(HapticOutcome::Success));
            }
            Ok(Told::Invited(name)) => {
                if let Ask::Invited { token } = ask {
                    self.asking.invited = Some((token.clone(), name));
                }
            }
            Ok(Told::Joined) => {
                self.asking = Asking::default();
                self.soon(tx);
                tx.haptic(Haptic::Notify(HapticOutcome::Success));
            }
            Err(e @ (Error::SignedOut(_) | Error::NoHousehold(_))) => self.failed(e, tx),
            // A server that doesn't have it yet, or none at all: what's known stays.
            Err(_) if quiet => {}
            Err(e) => {
                self.asking.why = Some(match e {
                    Error::Refused(why) | Error::Changed(_, why) => why,
                    _ if matches!(ask, Ask::Updates(UpdateAsk::Read(_))) => "Can't reach Budgy. Try again.".into(),
                    _ => "Can't reach Budgy. Check before trying again: it may have gone through.".into(),
                });
                (self.asking.next, self.asking.next_banks) = (0.0, 0.0);
                tx.haptic(Haptic::Notify(HapticOutcome::Warning));
            }
        }
    }

    pub fn house_form(&mut self, tx: &mut Tx) {
        let Some(h) = &self.house else { return };
        let people = h.basics.people.iter().map(|p| TextEdit::new(p.clone())).collect();
        self.form = Some(Form::House(Box::new(HouseForm { name: TextEdit::new(h.basics.name.clone()), people, zone: h.basics.time_zone.clone(), picking: false, find: TextEdit::new("") })));
        if self.is_live() && self.asking.zones.is_empty() {
            self.ask(Job::House(Ask::Zones));
        } else if !self.is_live() {
            crate::demo::house(self, &Ask::Zones, tx);
        }
    }

    /// The setup as the form has it, tidied as the server would.
    pub(crate) fn house_edit(&self, form: &HouseForm) -> Option<Edit> {
        let was = self.house.as_ref()?.basics.clone();
        let name = form.name.text.trim().to_string();
        if name.is_empty() || name.chars().count() > 60 {
            return None;
        }
        let mut people: Vec<String> = vec![];
        for p in &form.people {
            let p = p.text.split_whitespace().collect::<Vec<_>>().join(" ");
            let same = |x: &str| x.to_lowercase() == p.to_lowercase();
            if p.chars().count() > 40 {
                return None;
            }
            if !p.is_empty() && !same("Joint") && !people.iter().any(|x| same(x)) {
                people.push(p);
            }
        }
        Some(Edit::House { to: Setup { name, time_zone: form.zone.clone(), people }, was })
    }

    /// Puts its setup on screen.
    pub(crate) fn show_house(&mut self, to: &Setup) {
        if let Some(a) = &mut self.accounts {
            a.owners = std::iter::once("Joint".to_string()).chain(to.people.iter().cloned()).collect();
        }
        if let Some(h) = self.live.me.as_mut().and_then(|m| m.household.as_mut()) {
            h.name.clone_from(&to.name);
        }
        if let Some(h) = &mut self.house {
            if h.basics.time_zone != to.time_zone {
                h.zone = self.asking.zones.iter().find(|z| z.id == to.time_zone).map_or_else(|| to.time_zone.replace('_', " "), |z| z.name.clone());
            }
            h.basics = to.clone();
        }
    }

    /// An invitation's link, opened from a message. Every other link stays the browser's.
    pub fn open_link(&mut self, url: &str, tx: &mut Tx) {
        let ours = url.split_once("://").and_then(|(_, rest)| rest.split_once('/')).is_some_and(|(_, path)| path.starts_with("join/"));
        if let Some(t) = token(url).filter(|_| ours) {
            self.invitation = Some(t);
            // Signed out, or looking at the demo: signing in is first.
            if self.live.auth == Auth::Demo {
                self.anew();
                self.live.auth = Auth::Out(None);
            }
            self.follow_invitation(tx);
        }
    }

    /// Reads the one that was opened, once it's known who this is.
    pub(crate) fn follow_invitation(&mut self, tx: &mut Tx) {
        if self.invitation.is_none() || self.live.auth != Auth::In || self.asking.busy.is_some() {
            return;
        }
        if self.live.homeless {
            let Some(token) = self.invitation.take() else { return };
            // Typed in for them, to try again if it can't be reached.
            (self.asking.link, self.asking.invited) = (TextEdit::new(token.clone()), None);
            self.ask_house(Ask::Invited { token }, tx);
        } else if !self.months.is_empty() {
            self.invitation = None;
            let name = self.live.me.as_ref().and_then(|m| m.household.as_ref()).map_or("a Household".into(), |h| h.name.clone());
            self.live.notice = Some(format!("You're already in {name}. An invitation is for someone in no Household yet."));
        }
    }

    /// Reads a typed invitation link.
    pub fn read_invitation(&mut self, tx: &mut Tx) {
        match token(&self.asking.link.text) {
            Some(token) => self.ask_house(Ask::Invited { token }, tx),
            None => self.asking.why = Some("That isn't an invitation link.".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_is_read_however_it_was_copied() {
        let t = "a-_9".repeat(10) + "abc";
        for link in [t.clone(), format!("https://budgy.bid/join/{t}"), format!("  https://budgy.bid/join/{t}/?x=1\n").replace("/?x=1", "/"), format!("https://budgy.bid/join/{t}?ref=1#a")] {
            assert_eq!(token(&link), Some(t.clone()), "{link}");
        }
        for bad in ["", "https://budgy.bid/", "https://budgy.bid/join/short", &format!("https://budgy.bid/join/{}!", &t[..42])] {
            assert_eq!(token(bad), None, "{bad}");
        }
    }

    #[test]
    fn an_opened_invitation_waits_for_who_it_is() {
        let t = "a-_9".repeat(10) + "abc";
        let link = format!("https://budgy.bid/join/{t}");
        let tx = &mut Tx::at(1.0);

        // Signed out: it's kept through signing in.
        let mut s = State::demo();
        s.open_link("https://budgy.bid/spending", tx);
        assert!(s.invitation.is_none() && !s.months.is_empty());
        s.open_link(&link, tx);
        assert!(s.live.auth == Auth::Out(None) && s.months.is_empty());
        s.anew();
        s.live.auth = Auth::In;
        s.follow_invitation(tx);
        assert_eq!(s.invitation, Some(t.clone()), "not known yet whether they're in a Household");
        (s.live.homeless, s.live.joins) = (true, true);
        s.follow_invitation(tx);
        assert_eq!(s.asking.busy, Some(Ask::Invited { token: t.clone() }));
        assert!(s.invitation.is_none() && token(&s.asking.link.text) == Some(t.clone()));

        // In one already: it says so, and nothing is asked.
        let mut s = State::demo();
        s.live.auth = Auth::In;
        s.open_link(&link, tx);
        assert!(s.asking.busy.is_none() && s.invitation.is_none());
        assert!(s.live.notice.as_ref().is_some_and(|n| n.starts_with("You're already in ")));
    }

    #[test]
    fn its_setup_is_tidied_shown_at_once_and_undone_exactly() {
        let mut s = State::demo();
        let (was, accounts) = (s.house.clone().unwrap(), s.accounts.clone().unwrap());
        s.house_form(&mut Tx::at(0.5));
        let Some(Form::House(f)) = &mut s.form else { panic!() };
        f.name = TextEdit::new(" Ours ");
        f.people = ["Sam", " sam", "joint", "", "Kai  Lee"].map(TextEdit::new).into();
        s.save_form(&mut Tx::at(1.0));
        let now = s.house.clone().unwrap().basics;
        assert_eq!((now.name.as_str(), now.people), ("Ours", vec!["Sam".to_string(), "Kai Lee".into()]));
        assert_eq!(s.accounts.as_ref().unwrap().owners, ["Joint", "Sam", "Kai Lee"]);
        s.undo_edit(&mut Tx::at(2.0));
        assert_eq!((s.house.clone().unwrap(), s.accounts.clone().unwrap()), (was, accounts));
        s.house_form(&mut Tx::at(0.5));
        let Some(Form::House(f)) = &mut s.form else { panic!() };
        f.name = TextEdit::new("  ");
        assert!(s.form_edit().is_none());
    }
}
