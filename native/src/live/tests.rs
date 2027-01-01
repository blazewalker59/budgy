use crate::demo::UNSORTED;
use super::*;
use crate::model::Purchase;
use crate::state::State;
use serde_json::json;

/// Signed in, with the demo's budget as the Household's.
fn signed_in() -> (State, Budget) {
    let d = State::demo();
    let sort: Sort = serde_json::from_str(include_str!("../demo/sort.json")).unwrap();
    let b = Budget { tag: "t1".into(), me: None, overviews: vec![d.this_month().unwrap().clone()], sort: Some(sort), purchases: Some(d.purchases.clone()), rules: d.rules.clone(), plan: d.plan.clone(), ..Budget::default() };
    let mut s = State::empty();
    s.open(Client::new("http://127.0.0.1:9", "bgp_x"), 1, store::Copy::default(), &mut Tx::at(0.0));
    assert!(matches!(s.live.asked.pop(), Some(Job::Budget { .. })));
    (s, b)
}

fn copy(b: &Budget) -> Budget {
    Budget { tag: b.tag.clone(), me: None, overviews: b.overviews.clone(), sort: b.sort.clone(), purchases: b.purchases.clone(), rules: b.rules.clone(), plan: b.plan.clone(), ..Budget::default() }
}

pub(crate) fn ready() -> (State, Budget) {
    let (mut s, b) = signed_in();
    let epoch = s.live.epoch;
    s.hear(Answer::Budget(epoch, Ok(Some(Box::new(copy(&b))))), &mut Tx::at(0.5));
    s.live.asked.clear();
    (s, b)
}

fn sending(s: &mut State) -> Save {
    let at = s.live.asked.iter().position(|j| matches!(j, Job::Save(_))).expect("a change on its way");
    match s.live.asked.remove(at) {
        Job::Save(save) => save,
        _ => unreachable!(),
    }
}

fn answer(b: &Budget, row: Purchase, undo: Option<AlwaysWas>) -> Box<Changed> {
    Box::new(Changed { overviews: b.overviews.clone(), sort: b.sort.clone().unwrap(), purchases: vec![row], undo, rules: None, lenses: None, plan: None, accounts: None, tag: "t2".into() })
}

#[test]
fn a_tap_shows_at_once_and_its_totals_only_when_the_server_says() {
    let (mut s, mut b) = ready();
    let p = s.purchase(&s.to_categorize[0]).unwrap().clone();
    let before = s.this_month().unwrap().clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    assert_eq!(s.purchase(&p.id).unwrap().category, "Kids");
    s.poll(&mut Tx::at(1.6));
    assert_eq!(*s.this_month().unwrap(), before);
    assert!(!s.filed.as_ref().unwrap().confirmed);
    let save = sending(&mut s);
    assert_eq!(save, Save::Move { id: p.id.clone(), store: p.store.clone(), to: Some("Kids".into()), was: None });
    b.overviews[0].everyday.spent += 7;
    let row = Purchase { category: "Kids".into(), moved: Some("Kids".into()), ..p };
    s.hear(Answer::Saved(save, Ok(answer(&b, row, None))), &mut Tx::at(1.7));
    assert_eq!(s.this_month().unwrap().everyday.spent, before.everyday.spent + 7);
    assert!(s.filed.as_ref().unwrap().confirmed && s.live.saves.is_empty());
}

#[test]
fn offline_the_change_stays_on_screen_and_in_line_and_goes_when_it_can() {
    let (mut s, _) = ready();
    let id = s.to_categorize[0].clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    for i in 0..3 {
        let save = sending(&mut s);
        s.hear(Answer::Saved(save, Err(Error::Offline)), &mut Tx::at(2.0 + f64::from(i) * 40.0));
        assert!(s.live.offline && s.live.asked.is_empty(), "it waits before trying again");
        assert_eq!((s.live.saves.len(), s.purchase(&id).unwrap().category.as_str()), (1, "Kids"));
        s.poll(&mut Tx::at(2.0 + f64::from(i + 1) * 40.0 - 1.0));
    }
}

#[test]
fn a_budget_read_before_a_tap_never_takes_it_back() {
    let (mut s, b) = ready();
    let epoch = s.live.epoch;
    s.live.reading = true;
    let id = s.to_categorize[0].clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    s.hear(Answer::Budget(epoch, Ok(Some(Box::new(copy(&b))))), &mut Tx::at(1.1));
    assert_eq!(s.purchase(&id).unwrap().category, "Kids");
}

#[test]
fn someone_elses_change_is_shown_and_the_person_chooses() {
    let (mut s, _) = ready();
    let p = s.purchase(&s.to_categorize[0]).unwrap().clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    let save = sending(&mut s);
    s.hear(Answer::Saved(save, Err(Error::Changed(Some("Household".into()), String::new()))), &mut Tx::at(1.2));
    assert_eq!(s.purchase(&p.id).unwrap().category, "Household");
    let c = s.live.conflict.clone().unwrap();
    assert_eq!((c.keep.as_str(), c.instead.as_str()), ("Keep Household", "Use Kids"));
    // The rest is read again whatever they choose; here, theirs.
    assert!(matches!(s.live.asked.pop(), Some(Job::Budget { tag, .. }) if tag.is_empty()));
    s.use_mine(&mut Tx::at(2.0));
    assert_eq!(s.purchase(&p.id).unwrap().category, "Kids");
    assert_eq!(sending(&mut s), Save::Move { id: p.id, store: p.store, to: Some("Kids".into()), was: Some("Household".into()) });
}

#[test]
fn undoing_always_before_it_answers_sends_back_exactly_what_it_took() {
    let (mut s, b) = ready();
    let items = s.purchases.items.clone();
    let p = s.purchase(&s.to_categorize[0]).unwrap().clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    s.always(&mut Tx::at(1.1));
    s.undo(&mut Tx::at(1.2));
    assert_eq!(s.purchases.items, items);
    let taken = AlwaysWas { was: None, cleared: vec![p.id.clone()] };
    let mut sent = vec![];
    for i in 0..4 {
        let save = sending(&mut s);
        let undo = matches!(save, Save::Always { .. }).then(|| taken.clone());
        sent.push(save.clone());
        s.hear(Answer::Saved(save, Ok(answer(&b, p.clone(), undo))), &mut Tx::at(2.0 + f64::from(i)));
    }
    assert!(matches!(&sent[2], Save::Unalways { undo: Some(u), .. } if *u == taken));
    assert!(matches!(&sent[3], Save::Move { to: None, was: Some(w), .. } if w == "Kids"));
    assert!(s.live.saves.is_empty());
    assert_eq!(s.purchases.items, items);
}

#[test]
fn changes_left_in_line_are_there_when_the_app_opens_again() {
    let (mut s, b) = ready();
    let id = s.to_categorize[0].clone();
    s.categorize_top("Kids", &mut Tx::at(1.0));
    let kept = store::Copy {
        views: store::Views { tag: "t1".into(), at: 5, months: s.months.clone(), overviews: s.views.clone(), ..Default::default() },
        purchases: b.purchases.clone(),
        saves: s.live.saves.clone().into(),
    };
    let mut s = State::empty();
    s.open(Client::new("http://127.0.0.1:9", "bgp_x"), 2, kept, &mut Tx::at(0.0));
    assert_eq!(s.purchase(&id).unwrap().category, "Kids");
    assert!(!s.to_categorize.contains(&id) && s.this_month().is_some());
    assert!(matches!(sending(&mut s), Save::Move { .. }));
}

#[test]
fn signed_out_by_the_server_nothing_of_the_budget_is_left() {
    let (mut s, _) = ready();
    s.hear(Answer::Budget(0, Err(Error::SignedOut("Sign in to Budgy.".into()))), &mut Tx::at(1.0));
    assert_eq!(s.live.auth, Auth::Out(Some("Sign in to Budgy.".into())));
    assert!(s.purchases.items.is_empty() && s.views.is_empty() && s.live.saves.is_empty());
}

#[test]
fn an_answer_to_an_earlier_sheet_is_nobodys() {
    let mut s = State::empty();
    s.live.auth = Auth::Out(None);
    s.sign_in();
    let id = s.live.attempt.as_ref().unwrap().id;
    assert!(s.closed(id + 1, Closed::Cancelled).is_none() && s.live.auth == Auth::Waiting);
    // iOS wouldn't confirm the link: once more, by the app's scheme.
    assert!(s.closed(id, Closed::NoLink).is_none() && s.live.auth == Auth::Waiting);
    let id = s.live.attempt.as_ref().unwrap().id;
    s.closed(id, Closed::Cancelled);
    assert_eq!(s.live.auth, Auth::Out(None));
}

/// Everything asked is answered, then a check later, until both are quiet.
fn settled(phones: &mut [State; 2], clients: &[Client; 2], now: &mut f64) {
    let (mut quiet, mut lost) = (0, 0);
    while quiet < 6 {
        *now += CHECK + 1.0;
        quiet += 1;
        for (s, c) in phones.iter_mut().zip(clients) {
            s.poll(&mut Tx::at(*now));
            while !s.live.asked.is_empty() {
                let (job, epoch) = (s.live.asked.remove(0), s.live.epoch);
                s.hear(job.run(c, epoch), &mut Tx::at(*now));
            }
            // The local server falls over now and then, and comes back: nothing may be lost for it.
            if s.live.offline {
                lost += 1;
                assert!(lost < 60, "the server is gone");
                (quiet, *now) = (0, now.max(s.live.next));
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
    }
}

/// From signing in with nothing to a working Household, and a second person into it: on a throwaway database where
/// neither is in one.
#[test]
#[ignore = "needs a local server"]
fn someone_new_starts_a_household_and_another_joins() {
    use crate::house::Ask;
    use crate::setup::Own;
    use crate::updates::{Sent, UpdateAsk};
    let get = |k: &str| std::env::var(k).unwrap();
    let url = get("BUDGY_TEST_URL");
    let clients = [Client::new(&url, &get("BUDGY_TEST_A")), Client::new(&url, &get("BUDGY_TEST_B"))];
    let mut now = 0.0;
    let mut phones = clients.clone().map(|c| {
        let mut s = State::empty();
        s.open(c, 1, store::Copy::default(), &mut Tx::at(0.0));
        s
    });
    settled(&mut phones, &clients, &mut now);
    assert!(phones.iter().all(|s| s.live.homeless && s.live.joins && s.months.is_empty()));
    assert!(phones[0].may_start().is_some(), "the first person may start one");

    // Started, it opens at once, empty, with its steps.
    phones[0].starting.as_mut().unwrap().name = rune::TextEdit::new("Maple Street");
    phones[0].start_household(&mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    let s = &phones[0];
    assert!(!s.live.homeless && !s.months.is_empty() && s.live.missing.is_empty() && !s.live.offline, "{:?} {:?}", s.asking.why, s.live.missing);
    assert!(s.purchases.items.is_empty() && !s.choices.is_empty());
    let done = |s: &State, id: &str| s.setup.as_ref().unwrap().steps.iter().any(|x| x.id == id && x.done);
    assert!(s.to_set_up().is_some() && !done(s, "connect") && !done(s, "pay"));
    if let Ok(dir) = std::env::var("BUDGY_KEEP") {
        let put = |name: &str, x: serde_json::Value| std::fs::write(format!("{dir}/{name}.json"), x.to_string()).unwrap();
        put("overview", json!(s.months.iter().filter_map(|m| s.views.get(m)).collect::<Vec<_>>()));
        put("purchases", json!(s.purchases));
        put("sort", json!({ "categories": s.choices, "today": s.today, "stores": [] }));
        put("rules", json!(s.rules));
        put("plan", json!(s.plan));
        put("accounts", json!(s.accounts));
        put("updates", json!({ "url": "https://budgy.example/api/updates/upload", "accounts": [] }));
    }

    // A card, its history from a file, and everything in it given a Category.
    let today = phones[0].today.clone();
    let day = |ago: i64| crate::model::day_of(crate::model::serial(&today).unwrap() - ago);
    let card = Held::Account { name: "Sam's Card".into(), to: Some(crate::model::Fields { owner: "Joint".into(), kind: crate::model::Kind::Credit, ..crate::model::Fields::new() }), was: None, balance: None };
    phones[0].edit(Edit::Held(card), &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    let rows: String = (1..70).map(|i| format!("{},Corner Pantry {},{}.50\n", day(i * 2), i % 3, 10 + i)).collect();
    let sent = Sent { account: "Sam's Card".into(), text: format!("Date,Description,Amount\n{rows}").into(), format: Some("spending-positive".into()), known: None, starting: false };
    phones[0].ask_house(Ask::Updates(UpdateAsk::Save { sent, purchases: true, balances: false, replace: false }), &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    assert!(phones[0].purchases.items.len() == 69, "{} {:?}", phones[0].purchases.items.len(), phones[0].asking.why);
    while !phones[0].to_categorize.is_empty() {
        now += 1.0;
        phones[0].categorize_top("Groceries", &mut Tx::at(now));
        if phones[0].filed.as_ref().is_some_and(|f| !f.always) {
            phones[0].always(&mut Tx::at(now));
        }
        settled(&mut phones, &clients, &mut now);
    }

    // Pay, a bill, the first Targets, and the steps that are only said to be done.
    phones[0].edit(Edit::Pay { to: Some(crate::model::PaySchedule { id: "ps_firstpay".into(), name: "Sam".into(), amount: 250_000, cadence: crate::model::PayCadence::Biweekly, anchor: day(3), second_day: None }), was: None }, &mut Tx::at(now));
    let bill = crate::model::Bill { id: "pe_firstbill".into(), name: "Car insurance".into(), amount: 60_000, ..crate::model::Bill::new(&today) };
    phones[0].edit(Edit::Bill { to: Some(bill), was: None }, &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    phones[0].open_firsts(&mut Tx::at(now));
    assert!(phones[0].firsts[0].category == "Groceries" && phones[0].firsts[0].typical > 0);
    phones[0].save_firsts(&mut Tx::at(now));
    phones[0].ask_house(Ask::Own(Own::Mark { step: "categories".into(), mark: Some("done") }), &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    assert!(phones[0].plan_category("Groceries").unwrap().target.is_some_and(|t| t % 1000 == 0));

    // The second person, by the link.
    phones[0].open_house(&mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    phones[0].form = Some(crate::plan::Form::Invite { email: rune::TextEdit::new(""), link: None });
    phones[0].ask_house(Ask::Invite { email: get("BUDGY_TEST_EMAIL_B") }, &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    let Some(crate::plan::Form::Invite { link: Some(link), .. }) = &phones[0].form else { panic!("{:?}", phones[0].asking.why) };
    let link = link.clone();
    phones[1].open_link(&link, &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    let (token, name) = phones[1].asking.invited.clone().unwrap();
    assert!(name == "Maple Street" && phones[1].may_start().is_none());
    phones[1].ask_house(Ask::Join { token }, &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    assert!(!phones[1].live.homeless && phones[1].purchases == phones[0].purchases && phones[1].this_month() == phones[0].this_month());

    // And it's all done on both.
    for s in &mut phones {
        while s.nav.can_pop() {
            s.back(&mut Tx::at(now));
        }
        s.open_setup(&mut Tx::at(now));
    }
    settled(&mut phones, &clients, &mut now);
    for s in &phones {
        let left: Vec<_> = s.setup.as_ref().unwrap().steps.iter().filter(|x| !x.done).map(|x| x.id.clone()).collect();
        assert!(left.is_empty(), "{left:?}");
    }

    // Each has their own Agents, and nobody else's.
    phones[0].agent_form();
    phones[0].ask_house(Ask::Own(Own::Agent { name: "Digest".into(), edits: false }), &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    phones.iter_mut().for_each(|s| s.open_agents(&mut Tx::at(now)));
    settled(&mut phones, &clients, &mut now);
    assert_eq!(phones.each_ref().map(|s| s.agents.as_ref().unwrap().tokens.len()), [1, 0]);
    let Some(crate::plan::Form::Agent(x)) = &phones[0].form else { panic!() };
    assert!(x.token.as_ref().is_some_and(|t| t.len() > 20));
    let id = phones[0].agents.as_ref().unwrap().tokens[0].id.clone();
    phones[0].ask_house(Ask::Own(Own::Stop { id }), &mut Tx::at(now));
    settled(&mut phones, &clients, &mut now);
    assert!(phones[0].agents.as_ref().unwrap().tokens.is_empty());
}

/// Two Members' phones on the real server, on a throwaway database: BUDGY_TEST_URL and their tokens.
#[test]
#[ignore = "needs a local server"]
fn two_phones_keep_one_budget() {
    let get = |k: &str| std::env::var(k).unwrap();
    let url = get("BUDGY_TEST_URL");
    let clients = [Client::new(&url, &get("BUDGY_TEST_A")), Client::new(&url, &get("BUDGY_TEST_B"))];
    let mut now = 0.0;
    let settle = |phones: &mut [State; 2], now: &mut f64| settled(phones, &clients, now);
    let mut phones = clients.clone().map(|c| {
        let mut s = State::empty();
        s.open(c, 1, store::Copy::default(), &mut Tx::at(0.0));
        s
    });
    settle(&mut phones, &mut now);
    let start = phones[0].purchases.items.clone();
    assert!(!start.is_empty() && !phones[0].live.offline);
    let agree = |p: &[State; 2]| {
        assert_eq!(p[0].purchases, p[1].purchases);
        assert_eq!(p[0].this_month(), p[1].this_month());
        assert_eq!(p[0].to_categorize.len(), p[1].to_categorize.len());
    };
    agree(&phones);

    // What can't be undone: a purchase here twice, one that only looks it, and what the first import left. One phone
    // settles each, and the other has it too.
    let twice = |s: &State| s.accounts.as_ref().unwrap().duplicates.clone().unwrap();
    let old = |s: &State| s.account("Old Visa").map(|a| (a.starting, a.purchases)).unwrap();
    let pairs: Vec<_> = twice(&phones[0]).into_iter().filter(|x| x.account == "Old Visa").collect();
    assert_eq!((pairs.len(), old(&phones[0])), (2, (3, 5)));
    phones[0].settle_twin(&pairs[0], true, &mut Tx::at(now));
    phones[1].settle_twin(&pairs[1], false, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    for s in &phones {
        assert!(!twice(s).iter().any(|x| x.account == "Old Visa"));
        assert!(s.purchase(&pairs[0].goes.id).is_none() && s.purchase(&pairs[0].stays.id).is_some());
        assert!(s.purchase(&pairs[1].goes.id).is_some() && s.purchase(&pairs[1].stays.id).is_some());
    }
    let (n, all) = old(&phones[0]);
    phones[0].form = Some(crate::plan::Form::Starting { account: "Old Visa".into(), n });
    phones[0].delete_account(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(n > 0 && phones.iter().all(|s| old(s) == (0, all - n)));
    agree(&phones);

    // What the bank calls something, put in a Category and back.
    phones[0].open_names(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    let it = phones[0].bank_names().unwrap().iter().find(|x| x.name == "Merchandise").unwrap().clone();
    phones[0].name_form(&it);
    phones[0].name_goes(Some("Pets".into()), &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(phones[1].purchases.items.iter().any(|p| p.account == "Old Visa" && p.category == "Pets"));
    agree(&phones);
    let it = phones[0].bank_names().unwrap().iter().find(|x| x.name == "Merchandise").unwrap().clone();
    assert_eq!((it.means.as_deref(), it.unsorted), (Some("Pets"), 0));
    phones[0].name_form(&it);
    phones[0].name_goes(None, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[0].bank_names().unwrap().iter().find(|x| x.name == "Merchandise").unwrap().means, None);
    phones[0].back(&mut Tx::at(now));
    let start = phones[0].purchases.items.clone();

    // One categorizes; the other sees it, and its totals.
    let p = start.iter().find(|p| p.moved.is_none() && p.category != "Kids" && p.category != "Pets").unwrap().clone();
    phones[0].move_one(&p.id, "Kids", &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[1].purchase(&p.id).unwrap().category, "Kids");
    agree(&phones);

    // Both at once: the first to arrive stays, and the second is asked.
    phones[0].move_one(&p.id, "Groceries", &mut Tx::at(now));
    phones[1].move_one(&p.id, "Pets", &mut Tx::at(now));
    settle(&mut phones, &mut now);
    let c = phones[1].live.conflict.clone().unwrap();
    assert_eq!((c.keep.as_str(), c.instead.as_str()), ("Keep Groceries", "Use Pets"));
    agree(&phones);
    phones[1].use_mine(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[0].purchase(&p.id).unwrap().category, "Pets");
    agree(&phones);

    // Back as it was, then "Always" and its Undo leave no trace.
    phones[0].move_one(&p.id, "Kids", &mut Tx::at(now));
    phones[0].always(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(phones[1].purchases.items.iter().filter(|x| x.store == p.store && x.moved.is_none()).all(|x| x.category == "Kids"));
    agree(&phones);
    let session = phones[0].live.session;
    let last = Save::Move { id: p.id.clone(), store: p.store.clone(), to: None, was: None };
    let undo = phones[0].unalways(&p.store, "Kids");
    phones[0].save(undo, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    let moved = phones[0].purchase(&p.id).unwrap().moved.clone();
    let Save::Move { id, store, to, .. } = last else { unreachable!() };
    phones[0].save(Save::Move { id, store, to, was: moved }, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!((phones[1].purchases.items.clone(), session), (start, 1));
    agree(&phones);

    // A rule one makes is the other's too; removed and undone, it's exactly as it was.
    let (start, rules) = (phones[1].purchases.items.clone(), phones[1].rules.clone());
    assert!(rules.is_some());
    for category in [Some("Kids"), None] {
        let had = phones[0].rule_for(&p.store);
        match (category, had) {
            (Some(c), had) => {
                phones[0].editing = Some(crate::rules::Editing { store: Some(p.store.clone()), rule: had, find: rune::TextEdit::new(""), every: false, now: None });
                phones[0].choose_rule(c, &mut Tx::at(now));
            }
            (None, Some(had)) => {
                phones[0].open_rule(had);
                phones[0].remove_rule(&mut Tx::at(now));
            }
            (None, None) => continue,
        }
        // Undo is offered for less than the time this takes.
        let ruled = phones[0].ruled.take();
        settle(&mut phones, &mut now);
        assert_eq!(phones[1].rule_for(&p.store).and_then(|r| r.category).as_deref(), category);
        assert_eq!(phones[0].rules, phones[1].rules);
        agree(&phones);
        phones[0].ruled = ruled;
        phones[0].undo_rule(&mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert_eq!((&phones[1].purchases.items, &phones[1].rules), (&start, &rules));
        agree(&phones);
    }

    // Plan: each change is the other's too, and each Undo leaves no trace.
    use crate::model::{Bill, PayCadence, PaySchedule, Tag};
    use crate::plan::Edit;
    // The first change to one the bank named makes it Budgy's own: that much stays.
    let plan = phones[0].plan.clone().unwrap();
    let name = plan.categories.iter().find(|c| !c.housing && !c.hidden && c.name != UNSORTED).unwrap().name.clone();
    for (to, was) in [(Some(1), None), (None, Some(1))] {
        phones[0].edit(Edit::Target { category: name.clone(), month: "2030-01".into(), to, was }, &mut Tx::at(now));
    }
    settle(&mut phones, &mut now);
    let plan = phones[1].plan.clone().unwrap();
    let c = plan.categories.iter().find(|c| c.name == name).unwrap().clone();
    let was = c.targets.iter().find(|t| t.starts_month == plan.month).map(|t| t.amount);
    let bill = Bill { id: "pe_0123456789ab".into(), name: "Water".into(), category: c.name.clone(), amount: 12_345, ..Bill::new(&plan.today) };
    let pay = PaySchedule { id: "ps_0123456789ab".into(), name: "Sam".into(), amount: 100_001, cadence: PayCadence::Semimonthly, anchor: plan.today.clone(), second_day: Some(31) };
    for e in [
        Edit::Target { category: c.name.clone(), month: plan.month.clone(), to: Some(43_210), was },
        Edit::Kind { name: c.name.clone(), tag: if c.tag == Tag::Need { Tag::Fluff } else { Tag::Need }, housing: true, was: Some((c.tag, false)) },
        Edit::Kind { name: "Hobbies 2".into(), tag: Tag::Nice, housing: false, was: None },
        Edit::Hide { name: c.name.clone(), hidden: true },
        Edit::Bill { to: Some(bill), was: None },
        Edit::Pay { to: Some(pay), was: None },
        Edit::Rename { from: c.name.clone(), to: "Renamed".into() },
    ] {
        phones[0].edit(e.clone(), &mut Tx::at(now));
        let undo = phones[0].edited.take();
        settle(&mut phones, &mut now);
        assert!(phones[0].live.notice.is_none(), "{e:?} {:?}", phones[0].live.notice);
        assert_ne!(phones[1].plan.as_ref(), Some(&plan), "{e:?}");
        assert_eq!(phones[0].plan, phones[1].plan);
        agree(&phones);
        phones[0].edited = undo;
        phones[0].undo_edit(&mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert!(phones[1].plan.as_ref() == Some(&plan), "{e:?}");
        agree(&phones);
    }
    // Both set one Target at once: the second is asked, and neither is lost unseen.
    for (i, amount) in [(0, 10_000), (1, 20_000)] {
        phones[i].edit(Edit::Target { category: c.name.clone(), month: plan.month.clone(), to: Some(amount), was }, &mut Tx::at(now));
    }
    settle(&mut phones, &mut now);
    let asked = phones[1].live.conflict.clone().unwrap();
    assert_eq!((asked.keep.as_str(), asked.instead.as_str()), ("Keep $100", "Use $200"));
    phones[1].use_mine(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[0].plan_category(&c.name).unwrap().target, Some(20_000));
    phones[0].edit(Edit::Target { category: c.name.clone(), month: plan.month.clone(), to: was, was: Some(20_000) }, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(phones[1].plan.as_ref() == Some(&plan));

    // Accounts: the same, with Money in where there is some.
    use crate::accounts::{Day, Held};
    use crate::model::{Fields, Label};
    let held = |s: &State| s.accounts.clone().unwrap();
    let today = plan.today.clone();
    let day = |to, was| Day { date: today.clone(), to, was };
    let jar = Held::Account { name: "Jar".into(), to: Some(Fields::new()), was: None, balance: Some(day(Some(5_000), None)) };
    for (i, h) in [(0, jar.clone()), (1, Held::Label { to: Some(Label { name: "Kid".into(), color: "teal".into() }), was: None, on: vec![("Jar".into(), None)] })] {
        phones[i].edit(Edit::Held(h), &mut Tx::at(now));
        settle(&mut phones, &mut now);
    }
    let was = held(&phones[0]);
    let of = phones[0].account("Jar").unwrap().is.clone();
    assert_eq!((was.worth.net, of.label.as_deref()), (5_000, Some("Kid")));
    let kid = was.labels[0].clone();
    for h in [
        Held::Account { name: "Jar".into(), to: Some(Fields { owner: "Riley".into(), institution: Some("Bank".into()), ..of.clone() }), was: Some(of.clone()), balance: None },
        Held::Account { name: "Jar".into(), to: Some(Fields { closed: true, ..of.clone() }), was: Some(of.clone()), balance: Some(day(Some(0), Some(5_000))) },
        Held::Balance { account: "Jar".into(), day: day(Some(7_000), Some(5_000)) },
        Held::Balance { account: "Jar".into(), day: Day { date: "2026-01-05".into(), to: Some(-900), was: None } },
        Held::Label { to: Some(Label { name: "Child".into(), ..kid.clone() }), was: Some(kid.clone()), on: vec![] },
        Held::Label { to: None, was: Some(kid), on: vec![("Jar".into(), None)] },
        Held::Start { to: Some("2026-02-01".into()), was: None },
    ] {
        phones[0].edit(Edit::Held(h.clone()), &mut Tx::at(now));
        let undo = phones[0].edited.take();
        settle(&mut phones, &mut now);
        assert!(phones[0].live.notice.is_none(), "{h:?} {:?}", phones[0].live.notice);
        assert_ne!(held(&phones[1]), was, "{h:?}");
        assert_eq!(phones[0].accounts, phones[1].accounts);
        phones[0].edited = undo;
        phones[0].undo_edit(&mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert_eq!(held(&phones[1]), was, "{h:?}");
        agree(&phones);
    }
    for (i, amount) in [(0, 100), (1, 200)] {
        phones[i].edit(Edit::Held(Held::Balance { account: "Jar".into(), day: day(Some(amount), Some(5_000)) }), &mut Tx::at(now));
    }
    settle(&mut phones, &mut now);
    assert_eq!(phones[1].live.conflict.clone().unwrap().instead, "Use $2");
    phones[1].use_mine(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[0].account("Jar").unwrap().balance, Some(200));
    let gone = Held::Account { name: "Jar".into(), to: None, was: Some(of), balance: Some(Day { to: None, ..day(None, Some(200)) }) };
    phones[0].edit(Edit::Held(gone), &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(phones[1].account("Jar").is_none());

    // Kept filters.
    use crate::lens::{Lens, Named};
    let named = |n: &str| Named { name: n.into(), lens: Lens { min: Some(500), ..Lens::category("Kids") } };
    let keep = |to: Option<Named>, was: Option<Named>| Edit::Lens { id: "ln_test01".into(), to, was };
    phones[0].edit(keep(Some(named("Kids")), None), &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[1].lenses.as_ref().unwrap()[0].is, named("Kids"));
    phones[0].edit(keep(Some(named("Theirs")), Some(named("Kids"))), &mut Tx::at(now));
    phones[1].edit(keep(None, Some(named("Kids"))), &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones.iter_mut().filter_map(|p| p.live.notice.take()).count(), 1);
    assert_eq!(phones[0].lenses, phones[1].lenses);

    // What feeds an Account, where the server has bank connections for phones.
    phones.iter_mut().for_each(|p| p.tab = crate::state::Tab::Accounts);
    settle(&mut phones, &mut now);
    if let Some(b) = phones[0].banks.clone() {
        use crate::banks::{BankAsk, Source};
        let fed = |p: &State| p.banks.as_ref().unwrap().all().filter_map(|(_, a)| a.feeds.clone().map(|f| (a.id.clone(), f))).collect::<Vec<_>>();
        let from = |i: usize| Source { connection: b.connections[0].id.clone(), id: b.connections[0].accounts[i].id.clone() };
        let name = "Fed".to_string();
        phones[0].edit(Edit::Held(crate::accounts::Held::Account { name: name.clone(), to: Some(crate::model::Fields::new()), was: None, balance: None }), &mut Tx::at(now));
        settle(&mut phones, &mut now);
        let feed = |i: usize, was: Option<Source>| Ask::Banks(BankAsk::Feed { account: name.clone(), from: Some(from(i)), was });
        phones[0].ask_house(feed(0, None), &mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert_eq!(fed(&phones[0]), [(from(0).id, name.clone())], "{:?}", phones[0].asking.why);
        // The other still sees nothing there: it's told, and then sees it.
        phones[1].ask_house(feed(1, None), &mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert!(phones[1].asking.why.take().unwrap().contains("Someone else"));
        phones[1].ask_house(feed(1, Some(from(0))), &mut Tx::at(now));
        settle(&mut phones, &mut now);
        assert_eq!(fed(&phones[1]), [(from(1).id, name.clone())]);
        phones[0].add_form(None);
        let Some(crate::plan::Form::Add(f)) = &phones[0].form else { panic!() };
        assert!(phones[0].to_add(f).is_ok());
        phones[0].form = None;
    }

    // The Household's setup: the same, and of two at once the second is told.
    use crate::house::{Ask, Setup};
    for p in &mut phones {
        p.open_house(&mut Tx::at(now));
    }
    settle(&mut phones, &mut now);
    let was = phones[1].house.clone().unwrap().basics;
    let named = |n: &str| Edit::House { to: Setup { name: n.into(), people: vec!["Kai".into()], ..was.clone() }, was: was.clone() };
    phones[0].edit(named("One"), &mut Tx::at(now));
    let undo = phones[0].edited.take();
    settle(&mut phones, &mut now);
    for p in &phones {
        assert_eq!((p.house.as_ref().unwrap().basics.name.as_str(), held(p).owners), ("One", vec!["Joint".to_string(), "Kai".into()]));
    }
    phones[0].edited = undo;
    phones[0].undo_edit(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert_eq!(phones[1].house.clone().unwrap().basics, was);
    for (i, n) in [(0, "Mine"), (1, "Yours")] {
        phones[i].edit(named(n), &mut Tx::at(now));
    }
    settle(&mut phones, &mut now);
    // Whichever came first: the local server may have fallen over between them.
    let told: Vec<bool> = phones.iter_mut().map(|p| p.live.notice.take().is_some()).collect();
    let name = if told[1] { "Mine" } else { "Yours" };
    let names = phones.each_ref().map(|p| p.house.as_ref().unwrap().basics.name.clone());
    assert!(told[0] != told[1] && names == [name, name], "{told:?} {names:?}");

    // Out of the Household nothing of it is left on that phone; its person's invitation brings it back.
    if !phones[0].house.as_ref().unwrap().manage {
        return;
    }
    let other = phones[0].house.as_ref().unwrap().members.iter().find(|m| !m.you).unwrap().clone();
    phones[0].ask_house(Ask::Remove { member: other.id }, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(phones[1].live.homeless && phones[1].live.joins && phones[1].is_live());
    assert!(phones[1].purchases.items.is_empty() && phones[1].views.is_empty() && phones[1].accounts.is_none() && phones[1].house.is_none());
    phones[0].form = Some(crate::plan::Form::Invite { email: rune::TextEdit::new(""), link: None });
    phones[0].ask_house(Ask::Invite { email: other.email }, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    let Some(crate::plan::Form::Invite { link: Some(link), .. }) = &phones[0].form else { panic!("{:?}", phones[0].asking.why) };
    phones[1].asking.link = rune::TextEdit::new(link.clone());
    phones[1].read_invitation(&mut Tx::at(now));
    settle(&mut phones, &mut now);
    let (token, name) = phones[1].asking.invited.clone().unwrap();
    assert_eq!(Some(name), phones[0].house.as_ref().map(|h| h.basics.name.clone()));
    phones[1].ask_house(Ask::Join { token }, &mut Tx::at(now));
    settle(&mut phones, &mut now);
    assert!(!phones[1].live.homeless && phones[0].house.as_ref().unwrap().members.len() == 2);
    agree(&phones);
}

/// The missing Accounts tab: what a phone had kept had no Plan or Accounts, from a server that hadn't them yet, and its
/// tag still passed for the newest.
#[test]
fn a_kept_copy_with_a_part_missing_is_read_again_whole() {
    let d = State::demo();
    let full = store::Views { tag: "t1".into(), months: d.months.clone(), overviews: d.views.clone(), choices: d.choices.clone(), rules: d.rules.clone(), plan: d.plan.clone(), accounts: d.accounts.clone(), lenses: d.lenses.clone(), ..Default::default() };
    let asked = |views: store::Views| {
        let mut s = State::empty();
        s.open(Client::new("http://127.0.0.1:9", "bgp_x"), 1, store::Copy { views, purchases: Some(d.purchases.clone()), saves: vec![] }, &mut Tx::at(0.0));
        match s.live.asked.pop() {
            Some(Job::Budget { tag, .. }) => tag,
            _ => panic!("nothing asked"),
        }
    };
    assert_eq!(asked(full.clone()), "t1");
    for cut in [|v: &mut store::Views| v.accounts = None, |v: &mut store::Views| v.plan.as_mut().unwrap().by_cadence = None, |v: &mut store::Views| v.plan = None, |v: &mut store::Views| v.rules = None, |v: &mut store::Views| v.lenses = None] {
        let mut v = full.clone();
        cut(&mut v);
        assert_eq!(asked(v), "", "it passed for the newest");
    }
}

#[test]
fn overviews_filter_shows_only_what_the_server_says_for_it() {
    use crate::lens::{Filter, Lens};
    let (mut s, b) = ready();
    let o = b.overviews[0].clone();
    s.filter_month(Filter::Person("Sam".into()), &mut Tx::at(1.0));
    let sam = Lens { people: vec!["Sam".into()], ..Lens::default() };
    assert!(s.live.asked.iter().any(|j| matches!(j, Job::Glance(l, m) if **l == sam && *m == o.month)));
    assert!(!s.glimpse(s.at).unwrap().1, "the whole Household's isn't Sam's");
    // Riley is chosen before Sam's is heard: it's dropped, and Riley's is asked for.
    s.live.asked.clear();
    s.use_glance(Lens { people: vec!["Riley".into()], ..Lens::default() }, &mut Tx::at(1.1));
    let mut theirs = o.clone();
    theirs.everyday.spent = 5;
    s.hear(Answer::Glance(Box::new(sam), o.month.clone(), Ok(Box::new((theirs.clone(), "t1".into())))), &mut Tx::at(1.2));
    assert!(!s.glimpse(s.at).unwrap().1);
    let Some(Job::Glance(l, m)) = s.live.asked.iter().position(|j| matches!(j, Job::Glance(..))).map(|i| s.live.asked.remove(i)) else { panic!("not asked") };
    s.hear(Answer::Glance(l, m, Ok(Box::new((theirs, "t1".into())))), &mut Tx::at(1.3));
    let (o, fresh) = s.glimpse(s.at).unwrap();
    assert!(fresh && o.everyday.spent == 5);
}

/// Every shape of Household the server can answer for, made up (scripts/shapes.ts), decoded as the app does.
#[test]
fn shapes_of_every_household_decode() {
    use crate::model::{Accounts, Plan, Purchases, Rules};
    use serde_json::{Value, from_value};
    let big = std::env::var("BUDGY_SHAPES").ok().map(|p| std::fs::read_to_string(p).unwrap());
    let all: Vec<Value> = serde_json::from_str(big.as_deref().unwrap_or(include_str!("shapes.json"))).unwrap();
    assert!(!all.is_empty());
    fn read<T: serde::de::DeserializeOwned>(h: &Value, part: &str) -> T {
        from_value(h[part].clone()).unwrap_or_else(|e| panic!("{} {part}: {e}", h["name"]))
    }
    for h in &all {
        let _: Me = read(h, "me");
        for o in h["overviews"].as_array().unwrap() {
            let _: Overview = from_value(o.clone()).unwrap_or_else(|e| panic!("{} overview {}: {e}", h["name"], o["month"]));
        }
        let _: Vec<crate::model::Spend> = read(h, "spending");
        let (_, _, _, _): (Sort, Rules, Plan, Accounts) = (read(h, "sort"), read(h, "rules"), read(h, "plan"), read(h, "accounts"));
        let _: Purchases = read(h, "purchases");
        let _: Vec<crate::lens::Saved> = from_value(h["lenses"]["lenses"].clone()).unwrap();
    }
}

/// Budgy's answers as the phone gets them, one connection each. `tag` and `reply` say how each is sent.
fn served(tag: fn(&str, usize) -> String, reply: fn(&str, String) -> (u16, String)) -> String {
    use std::io::{Read, Write};
    let all: Vec<serde_json::Value> = serde_json::from_str(include_str!("shapes.json")).unwrap();
    let h = all.into_iter().find(|h| h["name"] == "first of the month").unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut buf = [0u8; 4096];
            let n = s.read(&mut buf).unwrap();
            let asked = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = asked.split(' ').nth(1).unwrap().trim_start_matches("/api/v1/").split('?').next().unwrap().to_string();
            let body = match path.as_str() {
                "changes" => "{}".into(),
                // No filters kept: an answer too small for Cloudflare to compress.
                "lenses" => r#"{"lenses":[]}"#.into(),
                "overview" => h["overviews"].as_array().unwrap().iter().rfind(|o| o["person"].is_null()).unwrap().to_string(),
                p => h[p].to_string(),
            };
            let tag = tag(&path, body.len());
            let (status, body) = reply(&path, body);
            let _ = write!(s, "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nETag: {tag}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        }
    });
    base
}

/// Signs in with nothing kept on the phone, and hears one answer.
fn first_time(base: &str) -> State {
    let c = Client::new(base, "bgp_x");
    let mut s = State::empty();
    s.open(c.clone(), 1, store::Copy::default(), &mut Tx::at(0.0));
    let (job, epoch) = (s.live.asked.remove(0), s.live.epoch);
    s.hear(job.run(&c, epoch), &mut Tx::at(1.0));
    s
}

/// 31 December 2026: nobody could get in. Cloudflare weakens the tag of an answer it compresses and not of a small
/// one, so no two readings of one moment ever agreed.
#[test]
fn tags_weakened_on_their_way_are_the_same_moment() {
    let s = first_time(&served(|_, size| if size > 50 { "W/\"2.7.x\"".into() } else { "\"2.7.x\"".into() }, |_, b| (200, b)));
    assert!(!s.months.is_empty() && !s.live.offline && s.live.again.is_none() && s.live.missing.is_empty());
    assert!(s.plan.is_some() && s.accounts.is_some() && s.loaded);
}

#[test]
fn a_budget_that_never_settles_still_shows() {
    let s = first_time(&served(|path, _| format!("\"{path}\""), |_, b| (200, b)));
    assert!(s.loaded && !s.months.is_empty() && s.plan.is_some() && s.accounts.is_some());
    assert!(s.live.again.is_some(), "asked for again");
    assert!(s.live.next >= 1.0 + AGAIN, "but not over and over");
}

#[test]
fn no_one_part_keeps_the_rest_away() {
    fn same(_: &str, _: usize) -> String {
        "\"1\"".into()
    }
    macro_rules! without {
        ($path:literal, $status:expr, $body:expr) => {
            first_time(&served(same, |p, b| if p == $path { ($status, $body.into()) } else { (200, b) }))
        };
    }
    let s = without!("accounts", 200, r#"{"today":7}"#);
    assert!(s.loaded && s.plan.is_some() && s.accounts.is_none() && s.missed(Part::Accounts) == Some("AC-D"));
    let s = without!("plan", 503, "<html>");
    assert!(s.loaded && s.plan.is_none() && s.accounts.is_some() && s.missed(Part::Plan) == Some("PL-S503"));
    let s = without!("overview", 500, "");
    assert!(s.loaded && !s.months.is_empty() && s.plan.is_some() && s.missed(Part::Overview) == Some("OV-S500"));
    let s = without!("purchases", 200, r#"{"items":[{}]}"#);
    assert!(!s.loaded && s.this_month().is_some() && s.missed(Part::Purchases) == Some("PU-D"));
    for s in [without!("sort", 500, ""), without!("rules", 500, ""), without!("lenses", 200, "[]"), without!("me", 500, "")] {
        assert!(s.loaded && s.plan.is_some() && s.live.missing.len() == 1 && s.live.again.is_some());
    }
    // All of it: it says so, and it isn't the connection.
    let s = first_time(&served(same, |_, _| (503, "<html>".into())));
    assert!(s.months.is_empty() && s.live.offline && s.live.trouble.is_some());
    let s = first_time("http://127.0.0.1:9");
    assert!(s.live.offline && s.live.trouble.is_none());
}

#[test]
fn what_is_missing_comes_when_it_can_and_what_was_there_stays() {
    let (mut s, b) = ready();
    let epoch = s.live.epoch;
    let plan = s.plan.clone();
    s.hear(Answer::Budget(epoch, Ok(Some(Box::new(Budget { plan: None, missing: vec![(Part::Plan, "PL-D".into())], ..copy(&b) })))), &mut Tx::at(1.0));
    assert!(plan.is_some() && s.plan == plan && s.missed(Part::Plan).is_some());
    s.live.asked.clear();
    s.try_again(&mut Tx::at(2.0));
    assert!(s.live.asked.iter().any(|j| matches!(j, Job::Budget { tag, .. } if tag.is_empty())));
    s.hear(Answer::Budget(epoch, Ok(Some(Box::new(copy(&b))))), &mut Tx::at(3.0));
    assert!(s.live.missing.is_empty() && s.live.again.is_none());
}

#[test]
fn the_charts_are_asked_for_once_and_their_trouble_is_theirs() {
    let (mut s, _) = ready();
    let whole = crate::demo::spend(&State::demo().exploring()).unwrap();
    s.tab = crate::state::Tab::Spending;
    s.explore.got.clear();
    s.explore.asked = None;
    s.look_again(&mut Tx::at(1.0));
    let take = |s: &mut State| s.live.asked.iter().position(|j| matches!(j, Job::Explore(_))).map(|i| s.live.asked.remove(i));
    let Some(Job::Explore(ask)) = take(&mut s) else { panic!("not asked") };
    s.live_poll(&mut Tx::at(1.1));
    assert!(take(&mut s).is_none(), "twice");
    s.hear(Answer::Explore(ask.clone(), Err(Error::Trouble("S500".into()))), &mut Tx::at(1.2));
    assert!(s.unexplored() == Some("SP-S500") && !s.live.offline && s.live.fails == 0);
    assert!(take(&mut s).is_none(), "over and over");
    s.try_again(&mut Tx::at(1.3));
    s.live.reading = false;
    s.live.next = 9.0;
    s.live_poll(&mut Tx::at(1.4));
    let Some(Job::Explore(ask)) = take(&mut s) else { panic!("not asked again") };
    let tag = s.live.tag.clone();
    s.hear(Answer::Explore(ask, Ok(Box::new((whole, tag)))), &mut Tx::at(1.5));
    assert!(s.spend().unwrap().1 && s.unexplored().is_none() && take(&mut s).is_none());
}

/// Every bar there is, tapped: what's listed is what the server counted and added up.
#[test]
#[ignore = "needs a local server"]
fn every_bar_lists_what_it_says() {
    use crate::explore::Chart;
    let get = |k: &str| std::env::var(k).unwrap();
    let clients = [Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_A")), Client::new(&get("BUDGY_TEST_URL"), &get("BUDGY_TEST_B"))];
    let mut now = 0.0;
    let mut phones = clients.clone().map(|c| {
        let mut s = State::empty();
        s.open(c, 1, store::Copy::default(), &mut Tx::at(0.0));
        s
    });
    settled(&mut phones, &clients, &mut now);
    assert!(phones[0].spend().is_some_and(|x| x.1), "had before it's opened");
    phones[0].tab = crate::state::Tab::Spending;
    // Once it's quiet, every chart's figures are here: one slides in with its own.
    assert!(Chart::ALL.iter().all(|c| phones[0].spend_by(c.0).is_some_and(|x| x.1)));
    let mut bars = 0;
    for (chart, _) in Chart::ALL {
        phones[0].use_chart(chart, &mut Tx::at(now));
        settled(&mut phones, &clients, &mut now);
        let (x, fresh) = phones[0].spend().map(|(x, f)| (x.clone(), f)).unwrap();
        assert!(fresh);
        let planned = |s: &State| s.lines.iter().any(|l| s.purchases.items[l.at].planned);
        // Each, and what it says: a month, or all of it.
        let months = x.months.len() as i64;
        let all: Vec<(String, i64, i64)> = match chart {
            Chart::Categories => x.categories.iter().map(|c| (c.name.clone(), c.total, months)).collect(),
            Chart::Accounts => x.sources.iter().map(|a| (a.account.clone(), a.amount, months)).collect(),
            Chart::Stores => x.stores.iter().map(|a| (a.store.clone(), a.amount, 1)).collect(),
            Chart::Months => x.trend.iter().map(|m| (m.month.clone(), m.total, 1)).collect(),
        };
        for (id, amount, over) in all {
            phones[0].tap_bar(&id, &mut Tx::at(now));
            settled(&mut phones, &clients, &mut now);
            let s = &phones[0];
            assert!(s.spend().is_some_and(|(y, f)| f && y.trend.len() == x.trend.len() && y.categories.len() == x.categories.len()), "{id}: the others stay");
            let f = s.figures().unwrap();
            assert!(f.fresh, "{id}");
            assert!(Chart::ALL.iter().all(|c| s.spend_by(c.0).is_some_and(|x| x.1)), "{id}: and so are the ones beside it");
            // Everyday spending leaves out housing and what's planned; a Store's sum leaves out nothing.
            if chart == Chart::Stores {
                assert_eq!(s.listed.1, amount, "{id}");
            } else if chart == Chart::Categories && !planned(s) {
                assert!((s.listed.1 - amount * over).abs() <= over, "{id}: {} and {amount} over {over}", s.listed.1);
            }
            if chart != Chart::Stores {
                assert!((f.spent - amount).abs() <= 1, "{id}: {} and {amount}", f.spent);
            }
            if let Some(y) = s.explore.got.iter().rev().find(|g| g.0 == s.exploring()) {
                assert_eq!(s.listed.0 as u32, y.2.count, "{id}");
            }
            phones[0].tap_bar(&id, &mut Tx::at(now));
            assert!(phones[0].lens.is_empty() && phones[0].explore.zoom.is_none());
            bars += 1;
        }
    }
    println!("{bars} bars, {} purchases", phones[0].purchases.items.len());
    assert!(bars > 20);
}
