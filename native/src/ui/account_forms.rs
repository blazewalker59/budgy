//! The sheets that change something on Accounts.

use rune::{El, TextEdit, Tx, col, el, icon, row, text};

use super::accounts::{chip, paint};
use super::forms::{calendar, fact, field, head, money, save};
use super::parts::{action, choice, choose, danger, main_action, rows};
use super::theme::{motion, *};
use super::{Frame, TOUCH, icons, tiles};
use crate::accounts::{AccountForm, BalanceForm, COLORS, MoneyForm, Part};
use crate::demo::UNSORTED;
use crate::model::{Kind, Use, day, day_year};
use crate::plan::Form;
use crate::state::State;

fn balance_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Balance(b) = form { Some(&mut b.amount) } else { None }
}

fn label_of(form: &mut Form) -> Option<&mut TextEdit> {
    if let Form::Label { name, .. } = form { Some(name) } else { None }
}

fn account_of(form: &mut Form) -> Option<&mut AccountForm> {
    if let Form::Account(a) = form { Some(a) } else { None }
}

fn money_of(form: &mut Form) -> Option<&mut MoneyForm> {
    if let Form::Money(m) = form { Some(m) } else { None }
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    let t = f.t;
    Some(match form {
        Form::Balance(b) => ("Balance", balance(s, b, f)),
        Form::Account(a) => ("Account", account(s, a, f)),
        Form::Money(m) => ("Money in", filing(s, m, f)),
        Form::Start { date, month } => {
            let mut c = col().key("start").w_full().gap(10.0).child(head("Count net worth from".into(), f)).child(calendar(month, date, &s.today, true, f)).child(save(s, f));
            if s.accounts.as_ref().and_then(|a| a.baseline.as_ref()).is_some_and(|b| !b.auto) {
                c = c.child(action("start-auto", "Let Budgy choose", f).on_press(|s: &mut State, tx: &mut Tx| s.auto_start(tx)));
            }
            ("Net worth", c)
        }
        Form::Label { was, name, color } => {
            let pick = |s: &mut State, c: String| {
                if let Some(Form::Label { color, .. }) = &mut s.form {
                    *color = c;
                }
            };
            let c = col()
                .key("label-form")
                .w_full()
                .gap(16.0)
                .child(head(was.name.clone(), f))
                .child(field("label-name", "Name", name, "Name", label_of, f))
                .child(colors(color, pick, f))
                .child(save(s, f))
                .child(danger("delete-label", "Delete", f).on_press(|s: &mut State, tx: &mut Tx| s.delete_label(tx)));
            ("Label", c)
        }
        Form::Name { it, every } => ("Where it goes", super::worth::name_sheet(s, it, *every, f)),
        Form::Starting { account, n } => (
            "Remove",
            col()
                .key("sure-starting")
                .w_full()
                .gap(12.0)
                .child(head(format!("Remove {n} purchase{} from {account}?", if *n == 1 { "" } else { "s" }), f))
                .child(text("They came with the first import. Their Categories and notes go too, and this can't be undone.").font(BODY).color(t.muted).wrap())
                .child(main_action("sure-remove", "Remove", true, true, f).on_press(|s: &mut State, tx: &mut Tx| s.delete_account(tx)))
                .child(row().w_full().justify_center().child(action("keep-starting", "Keep them", f).on_press(|s: &mut State| s.form = None))),
        ),
        Form::Sure { account } => (
            "Delete",
            col()
                .key("sure")
                .w_full()
                .gap(12.0)
                .child(head(format!("Delete {account}?"), f))
                .child(text("Its balances go with it, and this can't be undone.").font(BODY).color(t.muted).wrap())
                .child(
                    main_action("sure-delete", "Delete", true, true, f)
                        .on_press(|s: &mut State, tx: &mut Tx| s.delete_account(tx)),
                )
                .child(row().w_full().justify_center().child(action("keep-account", "Keep it", f).on_press(|s: &mut State| s.form = None))),
        ),
        _ => return None,
    })
}

fn balance(s: &State, b: &BalanceForm, f: Frame) -> El {
    let t = f.t;
    if b.picking {
        return col().key("balance-day").w_full().gap(10.0).child(head("As of".into(), f)).child(calendar(&b.month, &b.date, &s.today, true, f));
    }
    let what = match b.kind {
        Kind::Property => "What it's worth",
        k if k.debt() => "What's owed",
        _ => "Balance",
    };
    let title = text(s.account(&b.account).map_or(b.account.clone(), |a| a.shown().to_string())).role("heading").font(HEAD).color(t.ink).wrap();
    let c = col().key("balance-form").w_full().gap(14.0).child(title).child(text(what).font(SMALL).color(t.muted)).child(money(&b.amount, what, balance_of, f).key("balance-money"));
    if b.old {
        return c.child(text(day_year(&b.date, &s.today)).font(BODY_BOLD).color(t.ink)).child(save(s, f)).child(danger("delete-balance", "Delete", f).on_press(|s: &mut State, tx: &mut Tx| s.delete_balance(tx)));
    }
    let open = |s: &mut State, tx: &mut Tx| {
        tx.blur();
        if let Some(Form::Balance(b)) = &mut s.form {
            b.picking = true;
        }
    };
    c.child(fact("balance-on", "As of", if b.date == s.today { "Today".into() } else { day_year(&b.date, &s.today) }, f).on_press(open)).child(save(s, f))
}

/// The ten colours a label can have.
fn colors(now: &str, pick: impl Fn(&mut State, String) + Copy + 'static, f: Frame) -> El {
    let mut r = row().key("colors").role("radiogroup").w_full().flex_wrap().gap(4.0);
    for c in COLORS {
        let (ground, ink) = paint(c, &f.t);
        let on = c == now;
        r = r.child(
            el().key(format!("color-{c}")).role("radio").label(c).checked(on).focusable(true).size(TOUCH, TOUCH).center().press_scale(motion::PRESS_ICON).child(
                el().size(34.0, 34.0).radius(17.0).center().fill(ground).border(if on { 2.5 } else { 0.0 }, ink).child(if on { icon(&icons::CHECK, 16.0).color(ink) } else { el().size(12.0, 12.0).radius(6.0).fill(ink) }),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                pick(s, c.into());
                tx.haptic(rune::Haptic::Selection);
            }),
        );
    }
    r
}

fn set(s: &mut State, tx: &mut Tx, f: impl FnOnce(&mut AccountForm)) {
    tx.blur();
    if let Some(a) = s.form.as_mut().and_then(account_of) {
        a.part = Part::None;
        f(a);
    }
}

fn account(s: &State, a: &AccountForm, f: Frame) -> El {
    let t = f.t;
    let back = || action("part-back", "Back", f).on_press(|s: &mut State, tx: &mut Tx| set(s, tx, |_| {}));
    let all = s.accounts.as_ref();
    match a.part {
        Part::Kind => {
            let list = Kind::ALL.into_iter().map(|k| choice(format!("kind-{}", k.words()), k.words().into(), None, a.now.kind == k, f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |a| a.now.kind = k)));
            col().key("account-kind").role("radiogroup").w_full().child(head("Kind".into(), f)).child(rows(list, f)).child(back())
        }
        Part::Owner => {
            let list = all.iter().flat_map(|a| &a.owners).map(|o| {
                let to = o.clone();
                choice(format!("owner-{o}"), o.clone(), None, a.now.owner == *o, f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |a| a.now.owner = to.clone()))
            });
            let new = field("owner-new", "Someone else", &a.typed, "Someone else", |x| account_of(x).map(|a| &mut a.typed), f).on_submit(|s: &mut State, tx: &mut Tx| {
                set(s, tx, |a| {
                    let name = a.typed.text.trim().chars().take(40).collect::<String>();
                    if !name.is_empty() {
                        (a.now.owner, a.typed) = (name, TextEdit::new(""));
                    }
                });
            });
            col().key("account-owner").role("radiogroup").w_full().child(head("Whose".into(), f)).child(rows(list, f)).child(new).child(back())
        }
        Part::Against => {
            let none = choice("against-none".into(), "Nothing".into(), None, a.now.secured_by.is_none(), f).on_press(|s: &mut State, tx: &mut Tx| set(s, tx, |a| a.now.secured_by = None));
            let homes = all.iter().flat_map(|a| &a.accounts).filter(|x| x.is.kind == Kind::Property && !x.is.closed).map(|h| {
                let to = h.name.clone();
                choice(format!("against-{}", h.name), h.name.clone(), None, a.now.secured_by.as_ref() == Some(&h.name), f).on_press(move |s: &mut State, tx: &mut Tx| set(s, tx, |a| a.now.secured_by = Some(to.clone())))
            });
            col().key("account-against").role("radiogroup").w_full().child(head("Against".into(), f)).child(rows(std::iter::once(none).chain(homes), f)).child(back())
        }
        Part::Label => {
            let none = choice("label-none".into(), "None".into(), None, a.now.label.is_none(), f).on_press(|s: &mut State| s.choose_label(None));
            let list = all.iter().flat_map(|a| &a.labels).map(|l| {
                let (to, old, on) = (l.name.clone(), l.clone(), a.now.label.as_ref() == Some(&l.name));
                let one = row()
                    .key(format!("label-{}", l.name))
                    .role("radio")
                    .label(l.name.clone())
                    .checked(on)
                    .focusable(true)
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .min_h(TOUCH)
                    .gap(10.0)
                    .center_y()
                    .child(chip(s, &l.name, f))
                    .children(on.then(|| icon(&icons::CHECK, 18.0).color(t.accent)))
                    .on_press(move |s: &mut State| s.choose_label(Some(to.clone())));
                let edit = action(format!("edit-label-{}", l.name), "Edit", f).on_press(move |s: &mut State| s.form = Some(Form::Label { name: TextEdit::new(old.name.clone()), color: old.color.clone(), was: old.clone() }));
                row().w_full().center_y().gap(12.0).child(one).child(edit)
            });
            let pick = |s: &mut State, c: String| {
                if let Some(a) = s.form.as_mut().and_then(account_of) {
                    a.color = c;
                }
            };
            let mut c = col()
                .key("account-label")
                .w_full()
                .gap(4.0)
                .child(head("Label".into(), f))
                .child(rows(std::iter::once(none).chain(list), f))
                .child(field("label-new", "New label", &a.typed, "New label", |x| account_of(x).map(|a| &mut a.typed), f).on_submit(|s: &mut State, tx: &mut Tx| s.make_label(tx)));
            if !a.typed.text.trim().is_empty() {
                c = c.child(colors(&a.color, pick, f)).child(action("add-label", "Add it", f).on_press(|s: &mut State, tx: &mut Tx| s.make_label(tx)));
            }
            c.child(back())
        }
        Part::None => {
            let open = |part: Part| {
                move |s: &mut State, tx: &mut Tx| {
                    tx.blur();
                    if let Some(a) = s.form.as_mut().and_then(account_of) {
                        (a.part, a.typed) = (part, TextEdit::new(""));
                    }
                }
            };
            let mut c = col().key("account-form").w_full().gap(14.0).child(head(a.title(), f));
            if a.is_new() {
                c = c.child(field("account-name", "Name", &a.name, "Name", |x| account_of(x).map(|a| &mut a.name), f)).child(money(&a.amount, if a.now.kind.debt() { "What's owed today" } else { "Balance today" }, |x| account_of(x).map(|a| &mut a.amount), f));
            }
            let mut facts = vec![fact("account-kind", "Kind", a.now.kind.words().into(), f).on_press(open(Part::Kind)), fact("account-owner", "Whose", a.now.owner.clone(), f).on_press(open(Part::Owner))];
            if a.now.kind == Kind::Loan {
                facts.push(fact("account-against", "Against", a.now.secured_by.clone().unwrap_or_else(|| "Nothing".into()), f).on_press(open(Part::Against)));
            }
            facts.push(fact("account-label", "Label", a.now.label.clone().unwrap_or_else(|| "None".into()), f).on_press(open(Part::Label)));
            c = c.child(rows(facts, f)).child(field("account-bank", "Bank", &a.institution, "Bank", |x| account_of(x).map(|a| &mut a.institution), f));
            if !a.is_new() {
                c = c.child(field("account-shown", "Shown as", &a.shown, "Shown as", |x| account_of(x).map(|a| &mut a.shown), f));
            }
            c.child(save(s, f))
        }
    }
}

fn filing(s: &State, m: &MoneyForm, f: Frame) -> El {
    let t = f.t;
    let Some(x) = s.accounts.as_ref().and_then(|a| a.money_in.items.iter().find(|x| x.id == m.id)) else { return el() };
    let title = col().w_full().gap(3.0).child(head(x.store.clone(), f)).child(text(format!("{} · {}", day(&x.date), x.account)).font(SMALL).color(t.muted).wrap());
    let mut c = col().key("money-form").w_full().gap(16.0).child(title);
    if !m.quick {
        let uses = [(Use::Offset, "Pays us back", t.accent), (Use::Income, "Income", t.accent), (Use::Transfer, "Transfer", t.accent), (Use::Review, "Not sure", t.accent)];
        let set = |s: &mut State, is, tx: &mut Tx| {
            tx.blur();
            if let Some(m) = s.form.as_mut().and_then(money_of) {
                m.to.is = is;
            }
        };
        c = c.child(choose("use", &uses, m.to.is, set, f));
    }
    if m.to.is == Use::Offset {
        let mut names = tiles::all(s, &[]);
        names.retain(|n| n != UNSORTED);
        let quick = m.quick;
        let grid = tiles::grid(s, &names, m.to.category.as_deref(), None, f, |name| {
            move |s: &mut State, tx: &mut Tx| {
                if let Some(m) = s.form.as_mut().and_then(money_of) {
                    m.to.category = Some(name.clone());
                }
                if quick { s.save_form(tx) } else { tx.haptic(rune::Haptic::Selection) }
            }
        });
        c = c.child(money(&m.amount, "How much comes off", |x| money_of(x).map(|m| &mut m.amount), f)).child(text("Comes off").font(SMALL_BOLD).color(t.muted)).child(grid);
    }
    if !m.quick {
        c = c.child(field("money-note", "Note", &m.note, "Note", |x| money_of(x).map(|m| &mut m.note), f).max_len(200)).child(save(s, f));
    }
    c
}
