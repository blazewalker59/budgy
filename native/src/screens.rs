//! Every screen by name, and the demo's data made awkward, for `scripts/texts.py`: it fails when one text is drawn over
//! another. Only without a window.

use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::plan::Form;
use crate::state::{Order, Page, State, Tab};

type Show = fn(&mut State, &mut Tx);

pub const ALL: &[(&str, Show)] = &[
    ("overview", |_, _| {}),
    ("spending", |s, _| s.tab = Tab::Spending),
    ("spending-oldest", |s, tx| {
        s.tab = Tab::Spending;
        s.order_by(Order::Oldest, tx);
        s.ordering = false
    }),
    ("spending-by-store", |s, tx| {
        s.tab = Tab::Spending;
        s.order_by(Order::Store, tx);
        s.ordering = false
    }),
    ("months", |s, _| s.choosing_month = true),
    ("month-before", |s, tx| s.turn_to(s.at - 1, 402.0, true, tx)),
    ("search", |s, tx| s.open_search(tx)),
    ("charts", |s, tx| {
        s.tab = Tab::Spending;
        s.open_charts(tx)
    }),
    ("purchase", |s, tx| {
        s.tab = Tab::Spending;
        let id = s.purchases.items[3].id.clone();
        s.open_sheet(&id, tx)
    }),
    ("filter", |s, _| s.lens_form(true)),
    ("rules", |s, tx| s.open_rules(tx)),
    ("rule", |s, tx| {
        s.open_rules(tx);
        let r = s.rules.as_ref().unwrap().rules[0].clone();
        s.open_rule(r)
    }),
    ("bank-names", |s, tx| s.open_names(tx)),
    ("bank-name", |s, tx| {
        s.open_names(tx);
        let it = s.bank_names().unwrap()[0].clone();
        s.name_form(&it)
    }),
    ("budget", |s, _| s.tab = Tab::Plan),
    ("category", |s, tx| {
        s.tab = Tab::Plan;
        let name = s.choices[0].name.clone();
        s.open_category(&name, tx)
    }),
    ("target", |s, _| {
        let name = s.choices[0].name.clone();
        s.target_form(&name)
    }),
    ("new-category", |s, _| s.category_form(None)),
    ("bills", |s, _| (s.tab, s.on_bills) = (Tab::Plan, true)),
    ("bills-by-date", |s, _| (s.tab, s.on_bills, s.by_date, s.looks.months) = (Tab::Plan, true, true, true)),
    ("bills-done", |s, _| (s.tab, s.on_bills, s.looks.done) = (Tab::Plan, true, true)),
    ("bill-gone-by", |s, tx| {
        s.tab = Tab::Plan;
        let id = s.plan.as_ref().unwrap().bills.iter().find(|b| b.plan.name.starts_with("Chimney")).unwrap().plan.id.clone();
        s.open_page(Page::Bill, &id, tx)
    }),
    ("bill", |s, tx| {
        s.tab = Tab::Plan;
        let id = s.plan.as_ref().unwrap().bills[0].plan.id.clone();
        s.open_page(Page::Bill, &id, tx)
    }),
    ("bill-form", |s, _| {
        let b = s.plan.as_ref().unwrap().bills[0].plan.clone();
        s.bill_form(Some(b))
    }),
    ("pay", |s, tx| s.open_page(Page::Pay, "", tx)),
    ("pay-form", |s, _| s.pay_form(None)),
    ("accounts", |s, _| s.tab = Tab::Accounts),
    ("money-in", |s, _| (s.tab, s.on_money) = (Tab::Accounts, true)),
    ("money", |s, _| {
        let id = s.accounts.as_ref().unwrap().money_in.items[0].id.clone();
        s.money_form(&id, false)
    }),
    ("account", |s, tx| {
        let name = s.accounts.as_ref().unwrap().accounts[0].name.clone();
        s.open_page(Page::Account, &name, tx)
    }),
    ("account-form", |s, _| {
        let name = s.accounts.as_ref().unwrap().accounts[0].name.clone();
        s.account_form(Some(&name))
    }),
    ("balance-form", |s, _| {
        let name = s.accounts.as_ref().unwrap().accounts[0].name.clone();
        s.balance_form(&name, None)
    }),
    ("worth", |s, tx| s.open_page(Page::Worth, "", tx)),
    ("worth-held", |s, tx| {
        s.open_page(Page::Worth, "", tx);
        s.held = Some(2)
    }),
    ("worth-kind", |s, tx| {
        s.open_page(Page::Worth, "", tx);
        let g = s.accounts.as_ref().unwrap().groups[0].title.clone();
        s.open_kind(&g, tx)
    }),
    ("twins", |s, tx| s.open_page(Page::Twins, "", tx)),
    ("accounts-only", |s, tx| {
        s.tab = Tab::Accounts;
        let who = s.accounts.as_ref().unwrap().owners[1].clone();
        s.hold_only(|o| o.person = Some(who), tx)
    }),
    ("updates", |s, tx| s.open_updates(tx)),
    ("wallet-came", |s, tx| {
        s.open_updates(tx);
        let days = |d: &str| Some(format!("2026-{d}"));
        s.wallet = Some(crate::wallet::Wallet::Came(crate::wallet::Came { count: 128, pending: 12, accounts: 2, from: days("05-28"), to: days("07-08"), again: 116 }))
    }),
    ("wallet-failed", |s, tx| {
        s.open_updates(tx);
        s.wallet = Some(crate::wallet::Wallet::Failed { code: "W-NOLIST".into() })
    }),
    ("account-behind", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[0].name.clone();
        s.open_page(Page::Account, &name, tx)
    }),
    ("file", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[1].name.clone();
        s.choose_file(&name, tx)
    }),
    ("file-balances", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[1].name.clone();
        s.choose_file(&name, tx);
        s.upload().unwrap().known = TextEdit::new("1250.40");
        s.know_balance(tx)
    }),
    ("file-known", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[1].name.clone();
        s.choose_file(&name, tx);
        s.upload().unwrap().pick = crate::updates::FilePick::Known
    }),
    ("file-done", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[1].name.clone();
        s.choose_file(&name, tx);
        s.save_file(tx)
    }),
    ("shortcut", |s, _| {
        let name = s.updates.as_ref().unwrap().accounts[0].name.clone();
        s.shortcut_form(&name)
    }),
    ("shortcut-steps", |s, tx| {
        let name = s.updates.as_ref().unwrap().accounts[0].name.clone();
        s.shortcut_form(&name);
        let ask = crate::updates::UpdateAsk::Token { account: name, format: "apple-card".into() };
        s.ask_house(crate::house::Ask::Updates(ask), tx)
    }),
    ("banks", |s, tx| s.open_banks(tx)),
    ("banks-add", |s, tx| {
        s.open_banks(tx);
        s.add_form(None)
    }),
    ("house", |s, tx| s.open_house(tx)),
    ("house-form", |s, tx| {
        s.open_house(tx);
        s.house_form(tx)
    }),
    ("setup-card", |s, _| s.setup.as_mut().unwrap().dismissed = false),
    ("setup", |s, tx| {
        s.setup.as_mut().unwrap().dismissed = false;
        s.open_setup(tx)
    }),
    ("setup-categories", |s, tx| s.open_page(Page::Tidy, "", tx)),
    ("first-targets", |s, tx| s.open_firsts(tx)),
    ("agents", |s, tx| s.open_agents(tx)),
    ("agent", |s, tx| {
        s.open_agents(tx);
        s.agent_form()
    }),
    ("agent-token", |s, tx| {
        s.open_agents(tx);
        s.agent_form();
        s.ask_house(crate::house::Ask::Own(crate::setup::Own::Agent { name: "Daily digest".into(), edits: false }), tx)
    }),
    ("invite", |s, tx| {
        s.open_house(tx);
        s.form = Some(Form::Invite { email: TextEdit::new(""), link: None })
    }),
];

/// Once, the screen asked for.
pub fn play(s: &mut State, tx: &mut Tx) -> bool {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !rune::is_headless() || DONE.swap(true, std::sync::atomic::Ordering::Relaxed) {
        return false;
    }
    let Ok(name) = std::env::var("BUDGY_SCREEN") else { return false };
    let Some((_, show)) = ALL.iter().find(|x| x.0 == name) else {
        eprintln!("no screen {name}; there are: {}", ALL.iter().map(|x| x.0).collect::<Vec<_>>().join(" "));
        std::process::exit(2)
    };
    show(s, tx);
    true
}

/// The demo's own data, or with BUDGY_AWKWARD the same with long names and large amounts. BUDGY_DEMO is a folder with the
/// same for another day.
pub fn data(name: &str, json: &str) -> String {
    let other = std::env::var("BUDGY_DEMO").ok().filter(|_| rune::is_headless()).and_then(|d| {
        assert!(std::path::Path::new(&d).is_dir(), "no demo in {d}");
        // What no day changes is only in the demo itself.
        std::fs::read_to_string(format!("{d}/{name}.json")).ok()
    });
    let json = other.as_deref().unwrap_or(json);
    if !rune::is_headless() || std::env::var("BUDGY_AWKWARD").is_err() {
        return json.into();
    }
    let mut x: Value = serde_json::from_str(json).expect("the demo's own");
    stretch(&mut x, "");
    // The last of the purchases from years ago: their days say so.
    if name == "purchases" {
        for p in x["items"].as_array_mut().into_iter().flatten().rev().take(9) {
            p["date"] = "2024-05-28".into();
        }
    }
    x.to_string()
}

/// What's a name of the Household's own, wherever it's written.
const NAMES: [&str; 12] = ["name", "store", "category", "account", "usual", "move", "rule", "suggest", "institution", "means", "note", "what"];

fn stretch(x: &mut Value, key: &str) {
    match x {
        Value::Object(all) => {
            // A bill once, in another year: its date is at its longest.
            if all.get("cadence").is_some_and(|c| c == "once") && all.contains_key("anchor") {
                all.insert("anchor".into(), "2028-11-27".into());
            }
            all.iter_mut().for_each(|(k, v)| stretch(v, k));
        }
        Value::Array(all) => all.iter_mut().for_each(|v| stretch(v, key)),
        // Every sum still adds up.
        Value::Number(n) => {
            if let Some(i) = n.as_i64().filter(|i| (1000..100_000_000).contains(&i.abs())) {
                *x = (i * 83).into();
            }
        }
        Value::String(s) if NAMES.contains(&key) && !s.is_empty() && s != crate::demo::UNSORTED => s.push_str(" & Wolverhampton Neighbors"),
        _ => {}
    }
}
