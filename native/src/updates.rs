//! How each Account updates: what the server says of it, a file added by hand, and the iPhone Shortcut's token.
//!
//! Asked of the server while the person waits, as the banks are (`Ask::Updates`). A file is read into the sheet, shown
//! as the server would take it, and saved only then. A token is said once: it's shown, and never kept.

use std::sync::Arc;

use rune::{FileDialogOptions, Haptic, TextEdit, Tx};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::api::{Client, Error};
use crate::house::{Ask, Told};
use crate::live::Job;
use crate::model::parse_balance;
use crate::plan::Form;
use crate::state::{Page, State, Tab};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Updates {
    /// Where a Shortcut sends its file.
    pub url: String,
    /// What needs someone first, the worst first.
    pub accounts: Vec<Update>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tone {
    Over,
    Nice,
    #[serde(other)]
    Muted,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Update {
    pub name: String,
    pub tone: Tone,
    /// "Bank sync · through Dec 17".
    pub line: String,
    /// More of why, if something's wrong.
    pub says: Option<String>,
    /// `bridge`, `retry`, `link`, `setup` or `balance`.
    pub ask: Option<String>,
    pub needs: bool,
    /// `bank`, `shortcut` or `hand`.
    pub way: String,
    /// Takes purchases, not only balances.
    pub spending: bool,
    pub last: Option<Last>,
    pub issues: Vec<Issue>,
    pub format: Option<String>,
    pub shortcuts: Vec<Shortcut>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Last {
    pub added: u32,
    pub from: Option<String>,
    pub to: Option<String>,
}

/// A line of a file that couldn't be taken.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Issue {
    pub date: String,
    pub what: String,
    pub amount: i64,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Shortcut {
    pub id: String,
    /// Its token's first letters.
    pub starts: String,
    pub by: String,
    /// In seconds.
    pub used: Option<u64>,
}

/// A file as an Account would take it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileView {
    pub purchases: Option<Buys>,
    pub balances: Option<Balances>,
    /// Balances can be worked out from one the person knows.
    pub asks_balance: bool,
    pub format: Option<String>,
    pub formats: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Buys {
    pub from: Option<String>,
    pub to: Option<String>,
    pub added: u32,
    /// Here already.
    pub here: u32,
    /// Payments and transfers, left out.
    pub left: u32,
    pub money_in: u32,
    pub uncategorized: u32,
    /// The first import's over the same dates.
    pub starting: u32,
    pub some: Vec<Buy>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Buy {
    pub date: String,
    pub what: String,
    pub category: String,
    pub amount: i64,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Balances {
    pub count: u32,
    pub first: Held,
    pub last: Held,
    pub some: Vec<Held>,
    pub here: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Held {
    pub date: String,
    pub amount: i64,
}

/// A file and what's been said of it.
#[derive(Clone, PartialEq)]
pub struct Sent {
    pub account: String,
    pub text: Arc<str>,
    pub format: Option<String>,
    pub known: Option<(String, i64)>,
    /// Take out the first import's purchases over the same dates.
    pub starting: bool,
}

#[derive(Clone, PartialEq)]
pub enum UpdateAsk {
    Look,
    /// What a file would bring. Nothing is saved.
    Read(Sent),
    Save { sent: Sent, purchases: bool, balances: bool, replace: bool },
    Token { account: String, format: String },
    Revoke { id: String },
}

/// Without the file.
impl std::fmt::Debug for UpdateAsk {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.path())
    }
}

impl Sent {
    fn json(&self) -> Value {
        let mut x = json!({ "account": self.account, "text": &*self.text, "replaceStarting": self.starting });
        if let Some(f) = &self.format {
            x["format"] = json!(f);
        }
        if let Some((date, amount)) = &self.known {
            x["known"] = json!({ "date": date, "amount": amount });
        }
        x
    }
}

impl UpdateAsk {
    fn path(&self) -> &'static str {
        match self {
            UpdateAsk::Look => "updates",
            UpdateAsk::Read(_) => "uploads/look",
            UpdateAsk::Save { .. } => "uploads/save",
            UpdateAsk::Token { .. } => "uploads/token",
            UpdateAsk::Revoke { .. } => "uploads/revoke",
        }
    }

    pub fn run(&self, c: &Client) -> Result<Told, Error> {
        #[derive(Deserialize)]
        struct Saved {
            saved: FileView,
        }
        #[derive(Deserialize)]
        struct Got {
            token: Option<String>,
            updates: Updates,
        }
        let path = self.path();
        match self {
            UpdateAsk::Look => c.get(path).map(|u| Told::Updates(Box::new(u), None)),
            UpdateAsk::Read(sent) => c.send(path, &sent.json()).map(|v| Told::File(Box::new(v))),
            UpdateAsk::Save { sent, purchases, balances, replace } => {
                let mut x = sent.json();
                (x["purchases"], x["balances"], x["replaceBalances"]) = (json!(purchases), json!(balances), json!(replace));
                c.send::<Saved>(path, &x).map(|s| Told::File(Box::new(s.saved)))
            }
            UpdateAsk::Token { account, format } => c.send::<Got>(path, &json!({ "account": account, "format": format })).map(|g| Told::Updates(Box::new(g.updates), g.token)),
            UpdateAsk::Revoke { id } => c.send::<Got>(path, &json!({ "id": id })).map(|g| Told::Updates(Box::new(g.updates), None)),
        }
    }
}

/// How a file's amounts read, in words.
pub fn format_words(id: &str) -> (&'static str, &'static str) {
    match id {
        "apple-card" => ("Apple Card", "As Wallet exports it"),
        "spending-positive" => ("Purchases are positive", "Most card exports"),
        "money-out-negative" => ("Money out is negative", "Most bank exports"),
        "debit-credit" => ("Debit and credit columns", "One column for each"),
        _ => ("Another way", ""),
    }
}
pub const FORMATS: [&str; 4] = ["apple-card", "spending-positive", "money-out-negative", "debit-credit"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilePick {
    #[default]
    None,
    Format,
    /// A balance the person knows, and then its day.
    Known,
    Day,
}

pub struct FileForm {
    pub file: String,
    pub sent: Sent,
    /// None until the server has read it.
    pub seen: Option<FileView>,
    pub purchases: bool,
    pub balances: bool,
    pub replace: bool,
    pub pick: FilePick,
    pub known: TextEdit,
    pub date: String,
    pub month: String,
    /// It's saved, and this is what came of it.
    pub done: bool,
}

pub struct ShortcutForm {
    pub account: String,
    pub format: Option<String>,
    pub picking: bool,
    /// Said once.
    pub token: Option<String>,
    pub copied: Option<&'static str>,
}

impl FileForm {
    /// What its button would save.
    pub fn saves(&self) -> Option<(bool, bool)> {
        let v = self.seen.as_ref()?;
        let buys = self.purchases && v.purchases.as_ref().is_some_and(|b| b.added + b.money_in > 0 || (self.sent.starting && b.starting > 0));
        let holds = self.balances && v.balances.is_some();
        (buys || holds).then_some((buys, holds))
    }
}

/// The server's own limit.
const MOST: u64 = 2 * 1024 * 1024;
/// How often what shows them asks again.
const LOOK: f64 = 20.0;

/// A bank's file is often older than UTF-8.
pub fn read_text(bytes: &[u8]) -> String {
    let wide = |le: bool| {
        let all: Vec<u16> = bytes[2..].as_chunks::<2>().0.iter().map(|p| if le { u16::from_le_bytes(*p) } else { u16::from_be_bytes(*p) }).collect();
        String::from_utf16_lossy(&all)
    };
    match bytes {
        [0xff, 0xfe, ..] => wide(true),
        [0xfe, 0xff, ..] => wide(false),
        _ => std::str::from_utf8(bytes).map_or_else(|_| bytes.iter().map(|b| *b as char).collect(), Into::into),
    }
}

impl State {
    pub fn update(&self, account: &str) -> Option<&Update> {
        self.updates.as_ref()?.accounts.iter().find(|u| u.name == account)
    }

    pub fn open_updates(&mut self, tx: &mut Tx) {
        (self.asking.next_updates, self.asking.why) = (0.0, None);
        self.open_page(Page::Updates, "", tx);
        self.live_poll(tx);
    }

    /// While something on screen shows them, they're asked for again now and then.
    pub(crate) fn look_at_updates(&mut self, tx: &mut Tx) {
        let shown = match self.nav.top() {
            Page::Updates | Page::Account => true,
            Page::Tabs => self.tab == Tab::Accounts,
            _ => false,
        };
        if !shown || self.asking.looking_updates || self.asking.busy.is_some() || tx.clock() < self.asking.next_updates {
            return;
        }
        self.asking.looking_updates = true;
        self.ask(Job::House(Ask::Updates(UpdateAsk::Look)));
    }

    pub(crate) fn looked_at_updates(&mut self, now: f64) {
        (self.asking.looking_updates, self.asking.next_updates) = (false, now + LOOK);
    }

    /// The system's own way to choose a file, then what's in it.
    pub fn choose_file(&mut self, account: &str, tx: &mut Tx) {
        self.asking.why = None;
        if !self.is_live() {
            return self.file_form(account, "export.csv", crate::demo::FILE, tx);
        }
        let account = account.to_string();
        let what = FileDialogOptions { title: "Choose a CSV".into(), filters: vec![("CSV".into(), ["csv", "txt", "tsv"].map(String::from).into())], ..Default::default() };
        tx.pick_file(what, move |s: &mut State, answer, tx| {
            let Ok(Some(file)) = answer else {
                if answer.is_err() {
                    s.live.notice = Some("That file can't be opened.".into());
                }
                return;
            };
            if file.size().is_some_and(|n| n > MOST) {
                s.live.notice = Some("That file is over 2 MB. Choose fewer dates.".into());
                return;
            }
            match file.read_bytes() {
                Ok(bytes) => s.file_form(&account, file.name(), &read_text(&bytes), tx),
                Err(_) => s.live.notice = Some("That file can't be read.".into()),
            }
        });
    }

    pub fn file_form(&mut self, account: &str, file: &str, text: &str, tx: &mut Tx) {
        self.form = Some(Form::File(Box::new(FileForm {
            file: file.into(),
            sent: Sent { account: account.into(), text: text.into(), format: None, known: None, starting: false },
            seen: None,
            purchases: true,
            balances: true,
            replace: false,
            pick: FilePick::None,
            known: TextEdit::new(""),
            date: self.today.clone(),
            month: self.today.get(..7).unwrap_or_default().into(),
            done: false,
        })));
        self.read_file(tx);
    }

    pub fn upload(&mut self) -> Option<&mut FileForm> {
        if let Some(Form::File(x)) = &mut self.form { Some(x) } else { None }
    }

    /// Reads it again, as it's said to be now.
    pub fn read_file(&mut self, tx: &mut Tx) {
        let Some(x) = self.upload() else { return };
        x.pick = FilePick::None;
        let sent = x.sent.clone();
        self.ask_house(Ask::Updates(UpdateAsk::Read(sent)), tx);
    }

    /// The balance that's typed, as the one the others are worked back from.
    pub fn know_balance(&mut self, tx: &mut Tx) {
        let Some(x) = self.upload() else { return };
        let Some(amount) = parse_balance(&x.known.text) else { return };
        x.sent.known = Some((x.date.clone(), amount));
        self.read_file(tx);
    }

    pub fn save_file(&mut self, tx: &mut Tx) {
        let Some(x) = self.upload() else { return };
        let Some((purchases, balances)) = x.saves().filter(|_| !x.done) else { return };
        let ask = UpdateAsk::Save { sent: x.sent.clone(), purchases, balances, replace: balances && x.replace };
        self.ask_house(Ask::Updates(ask), tx);
    }

    pub fn shortcut_form(&mut self, account: &str) {
        self.asking.why = None;
        let credit = self.account(account).is_some_and(|a| a.is.kind == crate::model::Kind::Credit);
        let format = self.update(account).and_then(|u| u.format.clone()).or(credit.then(|| "apple-card".into()));
        self.form = Some(Form::Shortcut(Box::new(ShortcutForm { account: account.into(), format, picking: false, token: None, copied: None })));
    }

    pub(crate) fn heard_updates(&mut self, ask: &UpdateAsk, told: Told, tx: &mut Tx) {
        match told {
            Told::Updates(u, token) => {
                self.updates = Some(*u);
                match (&mut self.form, ask) {
                    (Some(Form::Shortcut(x)), UpdateAsk::Token { .. }) => x.token = token,
                    (Some(Form::Unshortcut { .. }), UpdateAsk::Revoke { .. }) => self.form = None,
                    _ => {}
                }
            }
            Told::File(v) => {
                let saved = matches!(ask, UpdateAsk::Save { .. });
                let sent = match ask {
                    UpdateAsk::Read(s) | UpdateAsk::Save { sent: s, .. } => s,
                    _ => return,
                };
                // A sheet closed meanwhile, or on another file, has no use for it.
                if let Some(x) = self.upload().filter(|x| x.sent == *sent) {
                    (x.seen, x.done) = (Some(*v), saved);
                }
                if saved && self.is_live() {
                    self.asking.next_updates = 0.0;
                    self.soon(tx);
                }
            }
            _ => {}
        }
        if *ask != UpdateAsk::Look && !matches!(ask, UpdateAsk::Read(_)) {
            tx.haptic(Haptic::Notify(rune::HapticOutcome::Success));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_shown_then_saved_once() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.choose_file("Sam's Card", tx);
        let x = s.upload().unwrap();
        assert!(!x.done && x.seen.as_ref().unwrap().purchases.as_ref().unwrap().added > 0);
        assert_eq!(x.saves(), Some((true, false)), "no balances in it yet");
        x.known = TextEdit::new("1,250.40");
        s.know_balance(tx);
        let x = s.upload().unwrap();
        assert_eq!(x.sent.known.as_ref().unwrap().1, 125040);
        assert_eq!(x.saves(), Some((true, true)));
        x.purchases = false;
        assert_eq!(x.saves(), Some((false, true)));
        x.balances = false;
        assert_eq!(x.saves(), None);
        x.purchases = true;
        s.save_file(tx);
        assert!(s.upload().unwrap().done);
    }

    #[test]
    fn a_token_is_said_once_and_neither_it_nor_a_file_is_written_out() {
        let (mut s, tx) = (State::demo(), &mut Tx::at(1.0));
        s.shortcut_form("Riley's Card");
        s.ask_house(Ask::Updates(UpdateAsk::Token { account: "Riley's Card".into(), format: "apple-card".into() }), tx);
        let Some(Form::Shortcut(x)) = &s.form else { panic!() };
        assert!(x.token.is_some());
        let id = s.update("Riley's Card").unwrap().shortcuts[0].id.clone();
        s.form = Some(Form::Unshortcut { id: id.clone() });
        s.ask_house(Ask::Updates(UpdateAsk::Revoke { id }), tx);
        assert!(s.form.is_none() && s.update("Riley's Card").unwrap().shortcuts.is_empty());
        let sent = Sent { account: "a".into(), text: "hush".into(), format: None, known: None, starting: false };
        assert!(!format!("{:?}", Ask::Updates(UpdateAsk::Read(sent))).contains("hush"));
    }

    /// Against the real server, on a throwaway database: as `api::tests::speaks_with_the_server`.
    #[test]
    #[ignore = "needs a local server"]
    fn a_file_reaches_both_phones() {
        use crate::looks::{Look, Only, Seen};
        let get = |k: &str| std::env::var(k).unwrap();
        let (a, b) = (Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_A")), Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_B")));
        let looked = |c: &Client| match UpdateAsk::Look.run(c).unwrap() {
            Told::Updates(u, None) => *u,
            _ => panic!(),
        };
        let account = looked(&a).accounts.iter().find(|u| u.spending).unwrap().name.clone();
        let text: Arc<str> = "Date,Description,Amount\n12/01/2026,Zinnia Shop,12.50\n12/03/2026,Zinnia Books,20.00\n12/05/2026,Payment Thank You,-100.00".into();
        let sent = Sent { account: account.clone(), text, format: Some("spending-positive".into()), known: Some(("2026-12-18".into(), 5000)), starting: false };
        let file = |c: &Client, ask: UpdateAsk| match ask.run(c).unwrap() {
            Told::File(v) => *v,
            _ => panic!(),
        };
        let (_, tag) = a.purchases().unwrap();
        let seen = file(&a, UpdateAsk::Read(sent.clone()));
        assert!(seen.purchases.as_ref().unwrap().added == 2 && seen.balances.is_some());
        assert_eq!(b.changes(&tag).unwrap(), None, "only looking changes nothing");
        let save = UpdateAsk::Save { sent: sent.clone(), purchases: true, balances: true, replace: false };
        assert_eq!(file(&a, save.clone()).purchases.unwrap().added, 2);
        assert!(b.changes(&tag).unwrap().is_some(), "the other phone hears");
        assert!(b.purchases().unwrap().0.items.iter().any(|p| p.store.contains("Zinnia Books")));
        let again = file(&b, save).purchases.unwrap();
        assert_eq!((again.added, again.here), (0, 2), "both at once add it once");

        let Told::Updates(u, Some(token)) = (UpdateAsk::Token { account: account.clone(), format: "spending-positive".into() }).run(&a).unwrap() else { panic!() };
        assert!(token.len() > 30 && u.url.ends_with("/api/updates/upload"));
        let id = looked(&b).accounts.iter().find(|u| u.name == account).unwrap().shortcuts[0].id.clone();
        UpdateAsk::Revoke { id }.run(&b).unwrap();
        assert!(looked(&a).accounts.iter().find(|u| u.name == account).unwrap().shortcuts.is_empty());

        let all = a.accounts().unwrap().unwrap().0;
        let whose = all.accounts[0].is.owner.clone();
        let Seen::Held(x) = a.look(&Look::Held(Only { person: Some(whose.clone()), kind: None })).unwrap().0 else { panic!() };
        assert!(!x.accounts.is_empty() && x.accounts.iter().all(|x| x.is.owner == whose));
    }

    #[test]
    fn files_from_older_banks_read_too() {
        assert_eq!(read_text("Café".as_bytes()), "Café");
        assert_eq!(read_text(b"Caf\xe9"), "Café");
        assert_eq!(read_text(&[0xff, 0xfe, b'C', 0, b'a', 0]), "Ca");
        assert_eq!(read_text(b""), "");
    }
}
