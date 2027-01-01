//! Budgy's server, `/api/v1` (budgy-api's src/lib/api/v1.ts), and this phone's sign-in in the Keychain. All of it
//! blocks: never on the UI thread.

use std::io::Read as _;
use std::time::Duration;

use rune::credentials::Credentials;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::banks::Banks;
use crate::connect::encode;
use crate::house::{House, Zone};
use crate::lens::Saved;
use crate::accounts::Held;
use crate::model::{Accounts, AlwaysWas, Changed, Me, Overview, Plan, Purchases, Rule, Rules, Sort};
use crate::plan::Edit;

pub const PRODUCTION: &str = "https://budgy.bid";
/// Purchases a page: a few years come in a handful.
const PAGE: usize = 1000;

#[derive(Clone, Debug, PartialEq)]
pub enum Error {
    /// The token is spent, or the person is no longer admitted: forget what's on the phone.
    SignedOut(String),
    NoHousehold(Box<Homeless>),
    /// Someone else changed it first, to this. Nothing was saved.
    Changed(Option<String>, String),
    /// It answered, but not with anything this app can use: "S503" its status, "D" an answer it can't read, "T" parts
    /// that never agreed. No fault of the connection.
    Trouble(String),
    /// No answer. A change may or may not be saved; asking again is safe, since it says what it saw.
    Offline,
    /// The server's words for the person.
    Refused(String),
}

/// Someone in no Household, and what they can do about it from here.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Homeless {
    pub name: String,
    /// Take an invitation.
    pub joins: bool,
    /// Start one of their own.
    pub starts: bool,
}

/// An answer, unless it's the one the phone already has.
#[derive(Clone, Debug, PartialEq)]
pub enum Read<T> {
    Same,
    New(T, String),
}

/// No `Debug`: it holds the token.
#[derive(Clone)]
pub struct Client {
    base: String,
    token: String,
    agent: ureq::Agent,
}

impl Client {
    pub fn new(base: &str, token: &str) -> Client {
        // A redirect would send the token somewhere else.
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(20)).redirects(0).build();
        Client { base: base.trim_end_matches('/').into(), token: token.into(), agent }
    }

    fn request(&self, method: &str, path: &str) -> ureq::Request {
        self.agent.request(method, &format!("{}/api/v1/{path}", self.base)).set("Authorization", &format!("Bearer {}", self.token))
    }

    fn read<T: DeserializeOwned>(&self, path: &str, tag: Option<&str>) -> Result<Read<T>, Error> {
        let mut r = self.request("GET", path);
        if let Some(tag) = tag {
            r = r.set("If-None-Match", tag);
        }
        let r = answer(r.call())?;
        if r.status() == 304 {
            return Ok(Read::Same);
        }
        // Weakened on its way or not, it's the same moment.
        let tag = r.header("etag").unwrap_or("").trim_start_matches("W/").to_string();
        Ok(Read::New(body(r)?, tag))
    }

    pub fn me(&self) -> Result<Me, Error> {
        body(answer(self.request("GET", "me").call())?)
    }

    pub fn house(&self) -> Result<House, Error> {
        body(answer(self.request("GET", "household").call())?)
    }

    pub fn zones(&self) -> Result<Vec<Zone>, Error> {
        #[derive(serde::Deserialize)]
        struct All {
            zones: Vec<Zone>,
        }
        body::<All>(answer(self.request("GET", "household/zones").call())?).map(|a| a.zones)
    }

    /// Something asked for while the person looks at it. A server that doesn't have it yet refuses.
    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        body(answer(self.request("GET", path).call())?)
    }

    /// A server that doesn't have them for phones yet refuses.
    pub fn banks(&self) -> Result<Banks, Error> {
        body(answer(self.request("GET", "banks").call())?)
    }

    /// Something the person waits for: a bank can take its time.
    pub fn send<T: DeserializeOwned>(&self, path: &str, sent: &Value) -> Result<T, Error> {
        body(answer(self.request("POST", path).timeout(Duration::from_secs(100)).set("Content-Type", "application/json").send_string(&sent.to_string()))?)
    }

    /// Something about who's here: one name and its value.
    pub fn tell<T: DeserializeOwned>(&self, path: &str, name: &str, value: &str) -> Result<T, Error> {
        body(answer(self.request("POST", path).set("Content-Type", "application/json").send_string(&json!({ name: value }).to_string()))?)
    }

    /// Whether anything is new since `tag`: its new one if so.
    pub fn changes(&self, tag: &str) -> Result<Option<String>, Error> {
        Ok(match self.read::<Value>("changes", Some(tag))? {
            Read::Same => None,
            Read::New(_, tag) => Some(tag),
        })
    }

    pub fn overview(&self, month: Option<&str>, tag: Option<&str>) -> Result<Read<Overview>, Error> {
        self.read(&month.map_or("overview".into(), |m| format!("overview?month={}", encode(m))), tag)
    }

    /// A month through a filter.
    pub fn glance(&self, month: &str, lens: &crate::lens::Lens) -> Result<(Overview, String), Error> {
        let lens = serde_json::to_string(lens).unwrap_or_default();
        match self.read(&format!("overview?month={}&lens={}", encode(month), encode(&lens)), None)? {
            Read::New(o, tag) => Ok((o, tag)),
            Read::Same => Err(Error::Offline),
        }
    }

    /// What's read only when it's looked at.
    pub fn look(&self, look: &crate::looks::Look) -> Result<(crate::looks::Seen, String), Error> {
        use crate::looks::{Look, Seen};
        fn new<T>(r: Read<T>) -> Result<(T, String), Error> {
            match r {
                Read::New(x, tag) => Ok((x, tag)),
                Read::Same => Err(Error::Trouble("T".into())),
            }
        }
        match look {
            Look::Stores(name) => new(self.read(&format!("category?name={}", encode(name)), None)?).map(|(x, tag)| (Seen::Stores(x), tag)),
            Look::Held(only) => {
                let part = |k: &str, v: &Option<String>| v.as_ref().map(|v| format!("{k}={}", encode(v)));
                let query: Vec<String> = [part("person", &only.person), part("kind", &only.kind)].into_iter().flatten().collect();
                let (x, tag) = new(self.read::<Accounts>(&format!("accounts?{}", query.join("&")), None)?)?;
                // A server that doesn't know the filter yet answers with everyone's.
                let theirs = only.person.as_ref().is_none_or(|p| x.accounts.iter().all(|a| a.is.owner == *p)) && only.kind.as_ref().is_none_or(|k| x.groups.iter().all(|g| g.title == *k));
                if theirs { Ok((Seen::Held(x), tag)) } else { Err(Error::Trouble("F".into())) }
            }
            Look::Names => new(self.read("bank-categories", None)?).map(|(x, tag)| (Seen::Names(x), tag)),
            Look::Theirs(who) => new(self.read(&format!("plan?person={}", encode(who)), None)?).map(|(x, tag)| (Seen::Theirs(x), tag)),
        }
    }

    /// Spending's charts.
    pub fn spending(&self, ask: &crate::explore::Ask) -> Result<(crate::model::Spend, String), Error> {
        let lens = serde_json::to_string(&ask.lens).unwrap_or_default();
        let month = ask.month.as_ref().map_or(String::new(), |m| format!("&month={}", encode(m)));
        match self.read(&format!("spending?period={}{month}&lens={}", ask.period.id(), encode(&lens)), None)? {
            Read::New(x, tag) => Ok((x, tag)),
            Read::Same => Err(Error::Trouble("T".into())),
        }
    }

    pub fn sort(&self, tag: Option<&str>) -> Result<Read<Sort>, Error> {
        self.read("sort", tag)
    }

    /// None from a server that doesn't have them yet.
    pub fn rules(&self) -> Result<Option<(Rules, String)>, Error> {
        self.newer("rules")
    }

    pub fn plan(&self) -> Result<Option<(Plan, String)>, Error> {
        self.newer("plan")
    }

    pub fn accounts(&self) -> Result<Option<(Accounts, String)>, Error> {
        self.newer("accounts")
    }

    pub fn lenses(&self) -> Result<Option<(Vec<Saved>, String)>, Error> {
        #[derive(serde::Deserialize)]
        struct All {
            lenses: Vec<Saved>,
        }
        Ok(self.newer::<All>("lenses")?.map(|(a, tag)| (a.lenses, tag)))
    }

    fn newer<T: DeserializeOwned>(&self, path: &str) -> Result<Option<(T, String)>, Error> {
        match self.read(path, None) {
            Ok(Read::New(r, tag)) => Ok(Some((r, tag))),
            Ok(Read::Same) | Err(Error::Refused(_)) => Ok(None),
            Err(e) => Err(e),
        }
    }

    pub fn edit(&self, edit: &Edit) -> Result<Changed, Error> {
        let group = |housing: bool| if housing { "housing" } else { "everyday" };
        let (path, sent) = match edit {
            Edit::Target { category, month, to, was } => ("targets/save", json!({ "category": category, "startsMonth": month, "amount": to, "was": was })),
            Edit::Kind { name, tag, housing, was } => {
                let was = was.map(|(tag, housing)| json!({ "tag": tag, "group": group(housing) }));
                ("categories/save", json!({ "name": name, "tag": tag, "group": group(*housing), "was": was }))
            }
            Edit::Rename { from, to } => ("categories/rename", json!({ "from": from, "to": to })),
            Edit::Hide { name, hidden } => ("categories/hide", json!({ "name": name, "hidden": hidden })),
            Edit::Drop { name, .. } => ("categories/delete", json!({ "name": name })),
            Edit::Bill { to: Some(to), was } => {
                let mut sent = json!(to);
                sent["was"] = json!(was);
                ("bills/save", sent)
            }
            Edit::Bill { to: None, was } => ("bills/delete", json!({ "was": was })),
            Edit::Pay { to: Some(to), was } => ("pay/save", json!({ "pay": to, "was": was })),
            Edit::Pay { to: None, was } => ("pay/delete", json!({ "was": was })),
            Edit::Lens { id, to, was } => ("lenses/save", json!({ "id": id, "lens": to, "was": was })),
            Edit::Name { name, to, was } => ("bank-categories/file", json!({ "name": name, "category": to, "was": was })),
            Edit::House { to, was } => ("household/save", json!({ "setup": to, "was": was })),
            Edit::Held(h) => match h {
                Held::Account { name, to: Some(to), was, balance } => {
                    let mut sent = json!({ "name": name, "account": to, "was": was });
                    if let Some(b) = balance {
                        sent["balance"] = json!({ "date": b.date, "amount": b.to, "was": b.was });
                    }
                    ("accounts/save", sent)
                }
                Held::Account { name, to: None, balance, .. } => ("accounts/delete", json!({ "name": name, "was": balance.as_ref().and_then(|b| b.was) })),
                Held::Balance { account, day } => ("balances/save", json!({ "account": account, "date": day.date, "amount": day.to, "was": day.was })),
                Held::Label { to: Some(to), was, on } => {
                    let on: Vec<Value> = on.iter().map(|(name, shown)| json!({ "name": name, "displayName": shown })).collect();
                    ("labels/save", json!({ "label": to, "was": was, "accounts": on }))
                }
                Held::Label { to: None, was, .. } => ("labels/delete", json!({ "name": was.as_ref().map(|l| &l.name) })),
                Held::Start { to, was } => ("worth/start", json!({ "date": to, "was": was })),
                Held::Twins { goes, stays, both, .. } => (if *both { "duplicates/keep" } else { "duplicates/merge" }, json!({ "goes": goes, "stays": stays })),
                Held::Starting { account, n } => ("accounts/remove-starting", json!({ "name": account, "was": n })),
                Held::Money { id, to, was, .. } => ("money-in/save", json!({ "id": id, "filing": to, "was": was })),
            },
        };
        self.change(path, sent)
    }

    /// Every purchase. A change between two pages starts it over, so none is missed or there twice.
    pub fn purchases(&self) -> Result<(Purchases, String), Error> {
        'again: for _ in 0..4 {
            let mut all: Option<(Purchases, String)> = None;
            loop {
                let after = all.as_ref().and_then(|(p, _)| p.next.as_deref()).map_or(String::new(), |id| format!("&after={}", encode(id)));
                let Read::New(page, tag) = self.read::<Purchases>(&format!("purchases?limit={PAGE}{after}"), None)? else {
                    return Err(Error::Offline);
                };
                let done = page.next.is_none();
                match &mut all {
                    None => all = Some((page, tag)),
                    Some((_, first)) if *first != tag => continue 'again,
                    Some((p, _)) => {
                        p.items.extend(page.items);
                        p.next = page.next;
                    }
                }
                if done {
                    return all.ok_or(Error::Offline);
                }
            }
        }
        Err(Error::Trouble("T".into()))
    }

    fn change(&self, path: &str, sent: Value) -> Result<Changed, Error> {
        body(answer(self.request("POST", path).set("Content-Type", "application/json").send_string(&sent.to_string()))?)
    }

    /// `was` is the purchase's own Move as the person saw it.
    pub fn move_one(&self, id: &str, category: Option<&str>, was: Option<&str>) -> Result<Changed, Error> {
        self.change("purchases/move", json!({ "id": id, "category": category, "was": was }))
    }

    pub fn note(&self, id: &str, note: Option<&str>, was: Option<&str>) -> Result<Changed, Error> {
        self.change("purchases/note", json!({ "id": id, "note": note, "was": was }))
    }

    pub fn always(&self, store: &str, category: Option<&str>, was: Option<&str>) -> Result<Changed, Error> {
        self.change("stores/always", json!({ "store": store, "category": category, "was": was }))
    }

    /// Make `rule` so; `was` is the Category it gave as the person saw it. `back`, when this undoes another, is where
    /// the Moves that one cleared were.
    pub fn rule(&self, rule: &Rule, tagged: bool, was: Option<&str>, back: Option<(&str, &AlwaysWas)>) -> Result<Changed, Error> {
        let mut sent = json!({ "store": rule.store, "source": rule.source, "category": rule.category, "was": was });
        if tagged {
            sent["tag"] = json!(rule.tag);
        }
        if let Some((category, undo)) = back {
            sent["tag"] = json!(rule.tag);
            // A removal took no Moves.
            if !category.is_empty() {
                sent["restore"] = json!({ "ids": undo.cleared, "category": category });
            }
        }
        self.change("rules/save", sent)
    }

    pub fn dismiss(&self, store: &str, category: &str) -> Result<Changed, Error> {
        self.change("rules/dismiss", json!({ "store": store, "category": category }))
    }

    /// Undo an "Always" to `category`: its rule as it was, and the Moves it cleared.
    pub fn undo_always(&self, store: &str, category: &str, undo: &AlwaysWas) -> Result<Changed, Error> {
        let restore = json!({ "ids": undo.cleared, "category": category });
        self.change("stores/always", json!({ "store": store, "category": undo.was, "was": category, "restore": restore }))
    }

    /// Sign this phone out on the server.
    pub fn sign_out(&self) -> Result<(), Error> {
        answer(self.request("DELETE", "me/device").call()).map(|_| ())
    }
}

fn body<T: DeserializeOwned>(r: ureq::Response) -> Result<T, Error> {
    // Cut off, or not from Budgy (a hotel's sign-in page): no answer.
    let mut all = vec![];
    r.into_reader().read_to_end(&mut all).map_err(|_| Error::Offline)?;
    serde_json::from_slice(&all).map_err(|_| if serde_json::from_slice::<serde::de::IgnoredAny>(&all).is_ok() { Error::Trouble("D".into()) } else { Error::Offline })
}

fn answer(sent: Result<ureq::Response, ureq::Error>) -> Result<ureq::Response, Error> {
    let (status, r) = match sent {
        Ok(r) if matches!(r.status(), 200 | 304) => return Ok(r),
        Ok(r) | Err(ureq::Error::Status(_, r)) => (r.status(), r),
        Err(ureq::Error::Transport(_)) => return Err(Error::Offline),
    };
    let told: Value = r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let error = &told["error"];
    let said = error["message"].as_str().unwrap_or("Something went wrong. Try again.").to_string();
    Err(match (status, error["code"].as_str().unwrap_or("")) {
        // Only Budgy's own word for it clears the phone: anything between could answer 401 or 403.
        (401, "signed_out") | (403, "not_allowed") => Error::SignedOut(said),
        (403, "no_household") => Error::NoHousehold(Box::default()),
        (409, "changed") => Error::Changed(
            // Money comes as cents.
            error["now"].as_str().map(Into::into).or_else(|| error["now"].as_i64().map(|n| n.to_string())),
            said,
        ),
        // No fault of the change: it's tried again.
        (429 | 500.., _) => Error::Trouble(format!("S{status}")),
        (_, "") => Error::Offline,
        _ => Error::Refused(said),
    })
}

// ------------------------------------------------------------ The Keychain

fn service(base: &str) -> String {
    format!("bid.budgy.phone {base}")
}

pub fn saved_token(base: &str) -> Option<String> {
    let found = Credentials::system().read(&service(base)).ok().flatten()?;
    String::from_utf8(found.secret().to_vec()).ok().filter(|t| t.starts_with("bgp_"))
}

pub fn save_token(base: &str, token: &str) -> Result<(), String> {
    Credentials::system().write(&service(base), "token", token.as_bytes()).map_err(|e| format!("{e:?}"))
}

pub fn forget_token(base: &str) -> Result<(), String> {
    Credentials::system().delete(&service(base)).map(|_| ()).map_err(|e| format!("{e:?}"))
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use super::*;

    fn told(reply: &'static str) -> Error {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let t = std::thread::spawn(move || {
            let (mut s, _) = l.accept().unwrap();
            let _ = s.read(&mut [0u8; 4096]).unwrap();
            s.write_all(reply.as_bytes()).unwrap();
        });
        let e = Client::new(&base, "bgp_x").me().unwrap_err();
        t.join().unwrap();
        e
    }

    #[test]
    fn only_budgys_own_word_signs_the_phone_out() {
        let r = "HTTP/1.1 401 No\r\nConnection: close\r\n\r\n{\"error\":{\"code\":\"signed_out\",\"message\":\"Sign in to Budgy.\"}}";
        assert_eq!(told(r), Error::SignedOut("Sign in to Budgy.".into()));
        for r in [
            "HTTP/1.1 401 No\r\nConnection: close\r\n\r\n<html>",
            "HTTP/1.1 403 No\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:1/\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n<html>Welcome to the hotel",
            "",
        ] {
            assert_eq!(told(r), Error::Offline, "{r}");
        }
        for (r, code) in [
            ("HTTP/1.1 503 Busy\r\nConnection: close\r\n\r\n<html>error code: 1102", "S503"),
            ("HTTP/1.1 429 Busy\r\nConnection: close\r\n\r\n", "S429"),
            ("HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n{\"name\":7}", "D"),
        ] {
            assert_eq!(told(r), Error::Trouble(code.into()), "{r}");
        }
    }

    /// Against the real server, on a throwaway database: BUDGY_TEST_URL and two Members' tokens.
    #[test]
    #[ignore = "needs a local server"]
    fn speaks_with_the_server() {
        let get = |k: &str| std::env::var(k).unwrap();
        let (a, b) = (Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_A")), Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_B")));
        assert!(a.me().unwrap().household.is_some());
        let (all, tag) = a.purchases().unwrap();
        assert_eq!(all.items.len(), all.count as usize);
        assert_eq!(a.changes(&tag).unwrap(), None);
        assert_eq!(a.sort(Some(&tag)).unwrap(), Read::Same);
        let p = all.items.iter().find(|p| p.moved.is_none() && p.category != "Kids" && p.category != "Pets").unwrap();

        // One Moves it; the other hears, and can't save over it unseen.
        let moved = a.move_one(&p.id, Some("Kids"), None).unwrap();
        assert_eq!(moved.purchases[0].category, "Kids");
        assert_eq!(b.changes(&tag).unwrap(), Some(moved.tag.clone()));
        assert!(matches!(b.move_one(&p.id, Some("Pets"), None).unwrap_err(), Error::Changed(Some(now), _) if now == "Kids"));
        let Read::New(month, _) = b.overview(Some(&p.date[..7]), None).unwrap() else { panic!() };
        assert!(moved.overviews.contains(&month));

        // "Always", then exactly back.
        let always = a.always(&p.store, Some("Kids"), p.rule.as_deref()).unwrap();
        let undo = always.undo.unwrap();
        assert!(undo.cleared.contains(&p.id));
        a.undo_always(&p.store, "Kids", &undo).unwrap();
        a.move_one(&p.id, None, Some("Kids")).unwrap();
        a.note(&p.id, Some("Gift"), p.note.as_deref()).unwrap();
        a.note(&p.id, p.note.as_deref(), Some("Gift")).unwrap();
        assert_eq!(a.purchases().unwrap().0, all);

        b.sign_out().unwrap();
        assert!(matches!(b.me().unwrap_err(), Error::SignedOut(_)));
    }
}
