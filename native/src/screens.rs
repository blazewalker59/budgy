//! Every screen by name, and the demo's data made awkward, for `scripts/texts.py`: it fails when one text is drawn over
//! another. Only without a window.

use rune::{TextEdit, Tx};
use serde_json::Value;

use crate::explore::{Chart, Size};
use crate::lens::Filter;
use crate::model::Period;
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
    ("spending-one", |s, tx| {
        s.tab = Tab::Spending;
        let name = s.spend().unwrap().0.categories[2].name.clone();
        s.tap_bar(&name, tx)
    }),
    ("spending-accounts", |s, tx| {
        s.tab = Tab::Spending;
        let name = s.spend().unwrap().0.categories[0].name.clone();
        s.tap_bar(&name, tx);
        s.use_chart(Chart::Accounts, tx)
    }),
    ("spending-stores", |s, tx| {
        s.tab = Tab::Spending;
        s.use_chart(Chart::Stores, tx)
    }),
    ("spending-months", |s, tx| {
        s.tab = Tab::Spending;
        s.use_chart(Chart::Months, tx);
        let m = s.spend().unwrap().0.trend[4].month.clone();
        s.tap_bar(&m, tx)
    }),
    // The last bar, and the last purchase with the way to the earlier ones.
    ("spending-ends", |s, tx| {
        s.tab = Tab::Spending;
        tx.scroll_to_instant("chart-0-scroll", 0.0, 1e6);
        tx.scroll_to_instant("spending-scroll", 0.0, 1e6)
    }),
    ("spending-year", |s, tx| {
        s.tab = Tab::Spending;
        s.use_chart(Chart::Months, tx);
        s.use_span(Period::Twelve, None, tx)
    }),
    ("spending-months-one", |s, tx| {
        s.tab = Tab::Spending;
        s.filter(Filter::Category("Groceries".into()), tx);
        s.use_chart(Chart::Months, tx)
    }),
    ("spending-person", |s, tx| {
        s.tab = Tab::Spending;
        s.filter(Filter::Person(s.accounts.as_ref().unwrap().owners[1].clone()), tx)
    }),
    ("spending-small", |s, tx| {
        s.tab = Tab::Spending;
        s.use_size(Size::Small, tx)
    }),
    ("spending-list", |s, tx| {
        s.tab = Tab::Spending;
        s.use_size(Size::Shut, tx)
    }),
    ("spending-periods", |s, _| (s.tab, s.explore.choosing) = (Tab::Spending, true)),
    ("spending-others", |s, tx| {
        s.tab = Tab::Spending;
        s.show_others(tx);
        tx.scroll_to_instant("spending-scroll", 0.0, 1e6)
    }),
    // A month with nothing in it, and a Household with no Targets.
    ("spending-none", |s, tx| {
        s.tab = Tab::Spending;
        s.use_span(Period::Month, Some("2026-07".into()), tx);
        let (ask, mut x) = (s.charting(Chart::Categories), s.spend().unwrap().0.clone());
        x.categories.iter_mut().for_each(|c| (c.total, c.selected) = (0, 0));
        (x.totals.total, x.totals.selected, x.count) = (0, 0, 0);
        s.explored(ask, String::new(), x);
        s.purchases.items.retain(|p| !p.date.starts_with("2026-07"));
        s.relist()
    }),
    ("spending-no-targets", |s, tx| {
        s.tab = Tab::Spending;
        let (ask, mut x) = (s.charting(Chart::Categories), s.spend().unwrap().0.clone());
        x.categories.iter_mut().for_each(|c| c.target = None);
        x.totals.target = 0;
        s.explored(ask, String::new(), x);
        tx.animated()
    }),
    ("spending-trouble", |s, _| {
        s.tab = Tab::Spending;
        s.explore.got.clear();
        s.explore.trouble = Some(("SP-S500".into(), 1e9))
    }),
    ("purchase", |s, tx| {
        s.tab = Tab::Spending;
        let id = s.purchases.items[3].id.clone();
        s.open_sheet(&id, tx)
    }),
    ("purchase-alone", |s, tx| {
        s.tab = Tab::Spending;
        let id = s.purchases.items.iter().find(|p| p.moved.is_some()).unwrap().id.clone();
        s.open_sheet(&id, tx)
    }),
    ("purchase-planned", |s, tx| {
        s.tab = Tab::Spending;
        let id = s.purchases.items.iter().find(|p| p.planned).unwrap().id.clone();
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
    ("invite-link", |s, tx| {
        s.open_house(tx);
        s.form = Some(Form::Invite { email: TextEdit::new("riley@example.com"), link: Some("https://budgy.example/join/a1b2c3".into()) })
    }),
    ("remove-member", |s, tx| {
        s.open_house(tx);
        let id = s.house.as_ref().unwrap().members[1].id.clone();
        s.form = Some(Form::Member { id, sure: Some(false) })
    }),
    ("make-owner", |s, tx| {
        s.open_house(tx);
        let id = s.house.as_ref().unwrap().members[1].id.clone();
        s.form = Some(Form::Member { id, sure: Some(true) })
    }),
    ("delete-account", |s, _| {
        let account = s.accounts.as_ref().unwrap().accounts[0].name.clone();
        s.form = Some(Form::Sure { account })
    }),
    ("bank-connect", |s, tx| {
        s.open_banks(tx);
        s.form = Some(Form::Connect { id: None, name: TextEdit::new("SimpleFIN"), token: TextEdit::new("") })
    }),
    ("bank-disconnect", |s, tx| {
        s.open_banks(tx);
        let id = s.banks.as_ref().unwrap().connections[0].id.clone();
        s.form = Some(Form::Disconnect { id })
    }),
    ("synced-from", |s, _| {
        let account = s.updates.as_ref().unwrap().accounts[0].name.clone();
        s.form = Some(Form::Feed { account })
    }),
    ("no-banks", |s, tx| {
        s.open_banks(tx);
        s.banks.as_mut().unwrap().connections.clear()
    }),
    ("no-rules", |s, tx| {
        let list = s.rules.as_mut().unwrap();
        list.rules.clear();
        list.suggestions.clear();
        s.open_rules(tx)
    }),
    ("no-accounts", |s, _| {
        s.tab = Tab::Accounts;
        s.accounts.as_mut().unwrap().accounts.clear()
    }),
    ("no-bills", |s, _| {
        (s.tab, s.on_bills) = (Tab::Plan, true);
        let p = s.plan.as_mut().unwrap();
        p.bills.clear();
        p.suggestions.clear()
    }),
    ("no-pay", |s, _| {
        s.tab = Tab::Plan;
        s.plan.as_mut().unwrap().pay.monthly = 0
    }),
    ("no-purchases", |s, _| {
        s.purchases.items.clear();
        s.to_categorize.clear();
        s.relist()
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
    // As many Categories as a long-lived Household's, one of them more money back than spent, and some with no Target.
    if name.starts_with("spending") {
        for v in x.as_array_mut().into_iter().flatten() {
            let v = if v.get("view").is_some() { &mut v["view"] } else { v };
            let Some(all) = v["categories"].as_array_mut() else { continue };
            for i in 0..9 {
                let mut c = all[i].clone();
                c["name"] = format!("{} {}", c["name"].as_str().unwrap_or(""), i + 2).into();
                for key in ["total", "selected"] {
                    c[key] = (c[key].as_i64().unwrap_or(0) / 40).into();
                }
                if i % 3 == 0 {
                    c["target"] = Value::Null;
                }
                if i == 8 {
                    (c["total"], c["selected"]) = ((-123_456).into(), (-123_456).into());
                }
                all.push(c);
            }
        }
    }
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
