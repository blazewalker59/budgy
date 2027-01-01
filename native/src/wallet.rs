//! Apple Wallet's own list, where the person ticks purchases and Budgy is handed those and no others. So far only a
//! test of whether an app like this one may show it: it says how many came back, and adds and sends nothing.

use rune::Tx;
use serde::Deserialize;

use crate::state::State;

/// What Wallet handed over, counted.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Came {
    pub count: u32,
    /// Not final yet: the amount, date or id can still change.
    pub pending: u32,
    pub accounts: u32,
    pub from: Option<String>,
    pub to: Option<String>,
    /// How many an earlier pick had too, since the app opened.
    pub again: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Wallet {
    /// Apple's list is up, or on its way.
    Open,
    Came(Came),
    /// Closed with nothing ticked; whether the phone has anything to show.
    Nothing { has: bool },
    Failed { code: String },
}

impl Wallet {
    /// What the app says of it, and what's wrong if something is.
    pub fn says(&self, today: &str) -> Option<String> {
        let many = |n: u32, one: &str, more: &str| format!("{n} {}", if n == 1 { one } else { more });
        Some(match self {
            Wallet::Open => return None,
            Wallet::Came(c) => {
                let mut all = vec![format!("{} came back", many(c.count, "purchase", "purchases"))];
                if let (Some(a), Some(b)) = (&c.from, &c.to) {
                    let (a, b) = (crate::model::day(a, today), crate::model::day(b, today));
                    all.push(if a == b { a } else { format!("{a} to {b}") });
                }
                all.push(format!("from {}", many(c.accounts, "card or account", "cards or accounts")));
                if c.pending > 0 {
                    all.push(format!("{} still pending", c.pending));
                }
                if c.again > 0 {
                    all.push(format!("{} picked before", c.again));
                }
                all.join(" · ")
            }
            Wallet::Nothing { has: true } => "Nothing was picked.".into(),
            Wallet::Nothing { has: false } => "Nothing came back. This iPhone says Wallet has no purchases to share.".into(),
            Wallet::Failed { code } => match code.as_str() {
                "W-CLOSED" => "Budgy closed when it asked for Wallet's list. Apple may not allow it. W-CLOSED".into(),
                code => format!("Wallet's list didn't open. Apple may not allow it. {code}"),
            },
        })
    }

    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    fn read(words: &str) -> Option<Wallet> {
        #[derive(Deserialize)]
        struct Said {
            at: String,
            code: Option<String>,
            has: bool,
            #[serde(flatten)]
            came: Came,
        }
        let s: Said = serde_json::from_str(words).ok()?;
        Some(match s.at.as_str() {
            "open" => Wallet::Open,
            "picked" => Wallet::Came(s.came),
            "closed" => Wallet::Nothing { has: s.has },
            _ => Wallet::Failed { code: s.code.unwrap_or_else(|| "W-LIST".into()) },
        })
    }
}

impl State {
    pub fn pick_from_wallet(&mut self, tx: &mut Tx) {
        tx.blur();
        if self.wallet == Some(Wallet::Open) {
            return;
        }
        // Apple closes an app that asks for what it may not have. If so, the next launch can say that.
        crate::store::keep_flag(TRYING, true);
        self.wallet = Some(if phone::pick() {
            Wallet::Open
        } else {
            crate::store::keep_flag(TRYING, false);
            Wallet::Failed { code: "W-START".into() }
        });
    }
}

const TRYING: &str = "wallet-trying";

/// At launch: whether the last one ended as it asked for Wallet's list.
pub fn left_over() -> Option<Wallet> {
    crate::store::flag(TRYING).then(|| {
        crate::store::keep_flag(TRYING, false);
        Wallet::Failed { code: "W-CLOSED".into() }
    })
}

pub use phone::offered;

#[cfg(target_os = "ios")]
#[allow(unsafe_code)]
mod phone {
    use std::ffi::{CStr, c_char, c_void};

    use super::{TRYING, Wallet};

    unsafe extern "C" {
        fn budgy_wallet_offered() -> bool;
        fn budgy_wallet_pick(window: *const c_void, tell: extern "C" fn(*const c_char)) -> bool;
    }

    /// Whether this iOS has the list (18 and later).
    pub fn offered() -> bool {
        unsafe { budgy_wallet_offered() }
    }

    extern "C" fn tell(words: *const c_char) {
        // Swift keeps it good for this call.
        let words = unsafe { CStr::from_ptr(words) }.to_string_lossy().into_owned();
        crate::store::keep_flag(TRYING, false);
        crate::live::on_ui(move |s, _| s.wallet = Wallet::read(&words));
    }

    pub fn pick() -> bool {
        let Some(window) = crate::auth_sheet::window() else { return false };
        // The window outlives the call, which is on the main thread like every press.
        objc2::MainThreadMarker::new().is_some() && unsafe { budgy_wallet_pick(objc2::rc::Retained::as_ptr(&window).cast(), tell) }
    }
}

/// On a Mac the button is there to look at.
#[cfg(not(target_os = "ios"))]
mod phone {
    pub fn offered() -> bool {
        true
    }

    pub fn pick() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_came_back() {
        let said = |w: &str| Wallet::read(w).unwrap().says("2027-01-01");
        assert_eq!(said(r#"{"at":"open","count":0,"pending":0,"accounts":0,"again":0,"has":true}"#), None);
        assert_eq!(
            said(r#"{"at":"picked","count":12,"pending":2,"accounts":1,"from":"2026-12-03","to":"2026-12-30","again":4,"has":true}"#).unwrap(),
            "12 purchases came back · Dec 3 to Dec 30 · from 1 card or account · 2 still pending · 4 picked before"
        );
        assert_eq!(said(r#"{"at":"closed","count":0,"pending":0,"accounts":0,"again":0,"has":true}"#).unwrap(), "Nothing was picked.");
        assert!(said(r#"{"at":"failed","code":"W-NOLIST","count":0,"pending":0,"accounts":0,"again":0,"has":false}"#).unwrap().ends_with("W-NOLIST"));
    }
}
