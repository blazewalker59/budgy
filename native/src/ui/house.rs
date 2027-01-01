//! The Household's page: who's in it, its setup, this person's phones, and the way out.

use rune::{El, EnterKeyHint, TextEdit, Tx, col, el, row, text, text_input};

use super::door::wide;
use super::forms::{fact as opens, field, head, save};
use super::parts::{above, act, action, boxed, choice, choose, danger, fact, heading, main_action, page, part, round, rows, thing, tool};
use super::theme::{shape, *};
use super::{Frame, TOUCH, icons};
use crate::house::{Ask, HouseForm, MOST_PEOPLE};
use crate::live::Auth;
use crate::model::day;
use crate::plan::Form;
use crate::setup::Shade;
use crate::state::State;

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let me = s.live.me.as_ref();
    let name = s.house.as_ref().map(|h| h.basics.name.clone()).or_else(|| me?.household.as_ref().map(|h| h.name.clone())).unwrap_or_else(|| "Your Household".into());
    let mut c = col().key("house").w_full().gap(space::PAGE_PARTS);
    let mut edit = el();
    if let Some(h) = &s.house {
        edit = tool("edit-house", "Edit", None, f).on_press(|s: &mut State, tx: &mut Tx| s.house_form(tx));
        let mut who = vec![];
        for m in &h.members {
            let name = if m.you { format!("{} (you)", m.name) } else { m.name.clone() };
            let role = if m.owner { "Owner" } else { "" };
            let opens = h.manage && !m.you;
            let r = thing(Thing::Person, name.clone()).still(!opens).under(m.email.clone(), t.muted);
            let r = if m.owner { r.amount(role.into(), t.muted, f) } else { r };
            let r = r.build(Some(format!("member-{}", m.id)), format!("{name}, {} {role}", m.email), f);
            let id = m.id.clone();
            who.push(if opens { r.on_press(move |s: &mut State| open(s, Form::Member { id: id.clone(), sure: None })) } else { r });
        }
        for i in &h.invites {
            let until = format!("Invited, until {}", i.expires.get(..10).map_or(String::new(), |d| day(d, &s.today)));
            let id = i.id.clone();
            let r = thing(Thing::Person, i.email.clone()).quiet(true).still(!h.manage).under(until.clone(), t.muted).build(Some(format!("invite-{}", i.id)), format!("{}, {until}", i.email), f);
            who.push(if h.manage { r.on_press(move |s: &mut State| open(s, Form::Invited { id: id.clone() })) } else { r });
        }
        if h.manage {
            who.push(act("invite", "Invite someone", f).on_press(|s: &mut State| open(s, Form::Invite { email: TextEdit::new(""), link: None })));
        }
        c = c.child(part("Members", None, who, f));
        let people = if h.basics.people.is_empty() { "Joint".into() } else { h.basics.people.join(", ") };
        c = c.child(part("Setup", None, [fact("People", people, f), fact("Time zone", h.zone.clone(), f)], f));
        if !h.phones.is_empty() {
            let mut phones = vec![];
            for p in &h.phones {
                let when = if p.here { "This one".to_string() } else { format!("Last used {}", p.last_used_at.get(..10).map_or(String::new(), |d| day(d, &s.today))) };
                let r = thing(Thing::Phone, p.name.clone()).still(p.here).under(when.clone(), t.muted).build(Some(format!("phone-{}", p.id)), format!("{}, {when}", p.name), f);
                let id = p.id.clone();
                phones.push(if p.here { r } else { r.on_press(move |s: &mut State| open(s, Form::Phone { id: id.clone() })) });
            }
            c = c.child(part("Your iPhones", None, phones, f));
        }
    }
    // Light, dark, or as the iPhone is.
    let shades = [(Shade::Auto, "Automatic", t.accent), (Shade::Light, "Light", t.accent), (Shade::Dark, "Dark", t.accent)];
    let shade = choose("shade", &shades, crate::setup::shade(), |_, to, tx| {
        crate::setup::set_shade(to);
        tx.haptic(rune::Haptic::Selection);
    }, f);
    c = c.child(col().w_full().gap(10.0).child(heading("Light or dark", None, f)).child(shade));
    if s.house.is_some() {
        let more = [
            act("open-agents", "Agents", f).on_press(|s: &mut State, tx: &mut Tx| s.open_agents(tx)),
            act("open-setup", "Setup steps", f).on_press(|s: &mut State, tx: &mut Tx| s.open_setup(tx)),
        ];
        c = c.child(part("More", None, more, f));
    }
    let mut out = col().w_full().gap(12.0);
    if s.is_live() {
        if s.house.is_none() {
            out = out.children(me.map(|m| text(m.email.clone()).font(BODY).color(t.muted).wrap()));
        }
        // Signing out leaves these behind.
        let n = s.live.saves.len();
        if n > 0 {
            let words = if n == 1 { "1 change isn't saved yet.".into() } else { format!("{n} changes aren't saved yet.") };
            out = out.child(text(words).font(BODY).color(t.over).wrap());
        }
        out = out.child(wide("sign-out", "Sign out", false, None, f).on_press(|s: &mut State| s.sign_out()));
    } else {
        out = out
            .child(wide("leave-demo", "Sign in", true, None, f).on_press(|s: &mut State| {
                s.anew();
                s.live.auth = Auth::Out(None);
            }))
            .child(wide("restart", "Restart demo", false, None, f).on_press(|s: &mut State, tx: &mut Tx| s.start_over(tx)));
    }
    page("house-page", name, None, edit, c.child(out), f)
}

fn open(s: &mut State, form: Form) {
    s.asking.why = None;
    s.form = Some(form);
}

fn house_of(form: &mut Form) -> Option<&mut HouseForm> {
    if let Form::House(h) = form { Some(h) } else { None }
}

/// Why it didn't happen.
pub fn why(s: &State, f: Frame) -> Option<El> {
    s.asking.why.as_ref().map(|w| text(w.clone()).key("why").role("alert").font(BODY).color(f.t.over).wrap())
}

/// A question with one answer that asks the server, and a way to leave it be.
pub fn sure(s: &State, title: String, words: &'static str, verb: &'static str, takes_away: bool, ask: Ask, f: Frame) -> El {
    let busy = s.asking.busy.is_some();
    col()
        .key("sure")
        .w_full()
        .gap(12.0)
        .child(head(title, f))
        .child(text(words).font(BODY).color(f.t.muted).wrap())
        .children(why(s, f))
        .child(main_action("sure-yes", if busy { "One moment…" } else { verb }, !busy, takes_away, f).on_press(move |s: &mut State, tx: &mut Tx| s.ask_house(ask.clone(), tx)))
        .child(row().w_full().justify_center().child(action("sure-no", "Cancel", f).on_press(|s: &mut State| s.form = None)))
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    let t = f.t;
    let h = s.house.as_ref()?;
    Some(match form {
        Form::House(x) => ("Household", setup(s, x, f)),
        Form::Member { id, sure: which } => {
            let m = h.members.iter().find(|m| m.id == *id)?;
            let c = match which {
                Some(true) => sure(s, format!("Make {} the owner?", m.name), "You stay in the Household, but only they can invite and remove people.", "Make owner", false, Ask::Owner { member: id.clone() }, f),
                Some(false) => sure(s, format!("Remove {}?", m.name), "They can't see or change the budget any more. What they did stays.", "Remove", true, Ask::Remove { member: id.clone() }, f),
                None => {
                    let ask = |which: bool| {
                        move |s: &mut State| {
                            if let Some(Form::Member { sure, .. }) = &mut s.form {
                                *sure = Some(which);
                            }
                        }
                    };
                    col()
                        .key("member")
                        .w_full()
                        .gap(4.0)
                        .child(head(m.name.clone(), f))
                        .child(text(m.email.clone()).font(BODY).color(t.muted).wrap())
                        .child(above(rows([act("make-owner", "Make owner", f).on_press(ask(true)), danger("remove-member", "Remove", f).on_press(ask(false))], f), f).mt(12.0))
                }
            };
            ("Member", c)
        }
        Form::Invited { id } => {
            let i = h.invites.iter().find(|i| i.id == *id)?;
            ("Invitation", sure(s, format!("Take back {}'s invitation?", i.email), "Its link stops working.", "Take it back", true, Ask::Uninvite { id: id.clone() }, f))
        }
        Form::Phone { id } => {
            let p = h.phones.iter().find(|p| p.id == *id)?;
            ("iPhone", sure(s, format!("Sign out {}?", p.name), "It needs Google to sign in again.", "Sign out", true, Ask::SignOut { phone: id.clone() }, f))
        }
        Form::Invite { email, link } => ("Invite", invite(s, email, link.as_deref(), f)),
        _ => return None,
    })
}

fn invite(s: &State, email: &TextEdit, link: Option<&str>, f: Frame) -> El {
    let t = f.t;
    if let Some(link) = link {
        let link = link.to_string();
        let copied = s.asking.why.as_deref() == Some("Copied");
        return col()
            .key("invite-link")
            .w_full()
            .gap(12.0)
            .child(head("Send them this link".into(), f))
            .child(text(format!("It works once, for {}, until a week from now. It won't be shown again.", email.text.trim())).font(BODY).color(t.muted).wrap())
            .child(el().w_full().px(16.0).py(14.0).radius(shape::FIELD).fill(t.sunken).child(text(link.clone()).key("link").font(SMALL).color(t.ink).wrap()))
            .child(main_action("share-link", if cfg!(target_os = "ios") { "Share" } else if copied { "Copied" } else { "Copy" }, true, false, f).on_press(move |s: &mut State, tx: &mut Tx| {
                #[cfg(target_os = "ios")]
                if crate::share::open(&link) {
                    return;
                }
                tx.copy(link.clone());
                tx.haptic(rune::Haptic::Selection);
                s.asking.why = Some("Copied".into());
            }));
    }
    let busy = s.asking.busy.is_some();
    let typed = email.text.trim();
    let ok = !busy && typed.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.'));
    let send = |s: &mut State, tx: &mut Tx| {
        if let Some(Form::Invite { email, link: None }) = &s.form {
            let email = email.text.trim().to_string();
            s.ask_house(Ask::Invite { email }, tx);
        }
    };
    col()
        .key("invite-form")
        .w_full()
        .gap(14.0)
        .child(head("Invite someone".into(), f))
        .child(text("Everyone here sees and changes the whole budget.").font(BODY).color(t.muted).wrap())
        .child(
            field("invite-email", "Their Google email", email, "Their Google email", |x| if let Form::Invite { email, .. } = x { Some(email) } else { None }, f)
                .max_len(254)
                .input_mode(rune::InputMode::Email)
                .on_submit(send),
        )
        .children(why(s, f))
        .child(main_action("make-link", if busy { "One moment…" } else { "Make a link" }, ok, false, f).on_press(send))
}

fn setup(s: &State, x: &HouseForm, f: Frame) -> El {
    let t = f.t;
    if x.picking {
        let typed = x.find.text.trim().to_lowercase();
        let mut list = vec![];
        let all = s.asking.zones.iter().filter(|z| z.name.to_lowercase().contains(&typed));
        // The one chosen first, so it's seen.
        let (now, rest): (Vec<_>, Vec<_>) = all.partition(|z| z.id == x.zone);
        for z in now.into_iter().chain(rest).take(40) {
            let id = z.id.clone();
            list.push(choice(format!("zone-{}", z.id), z.name.clone(), None, z.id == x.zone, f).on_press(move |s: &mut State, tx: &mut Tx| {
                tx.blur();
                if let Some(h) = s.form.as_mut().and_then(house_of) {
                    (h.zone, h.picking) = (id.clone(), false);
                }
            }));
        }
        let close = |s: &mut State, tx: &mut Tx| {
            tx.blur();
            if let Some(h) = s.form.as_mut().and_then(house_of) {
                h.picking = false;
            }
        };
        let waiting = s.asking.zones.is_empty().then(|| text("Can't get the time zones yet.").font(BODY).color(t.muted).wrap());
        return col().key("zones").w_full().gap(14.0).child(head("Time zone".into(), f)).child(field("find-zone", "Find a city", &x.find, "Find a city", |x| house_of(x).map(|h| &mut h.find), f)).children(waiting).child(rows(list, f).role("radiogroup")).child(action("zone-back", "Back", f).on_press(close));
    }
    let zone = s.asking.zones.iter().find(|z| z.id == x.zone).map(|z| z.name.clone()).or_else(|| s.house.as_ref().filter(|h| h.basics.time_zone == x.zone).map(|h| h.zone.clone())).unwrap_or_else(|| x.zone.clone());
    let pick = |s: &mut State, tx: &mut Tx| {
        tx.blur();
        if let Some(h) = s.form.as_mut().and_then(house_of) {
            (h.picking, h.find) = (true, TextEdit::new(""));
        }
    };
    let mut people = col().w_full().gap(8.0).child(text("Whose an Account can be, besides Joint").font(SMALL).color(t.muted).wrap());
    for (i, p) in x.people.iter().enumerate() {
        let take = round(format!("drop-person-{i}"), format!("Remove {}", if p.text.trim().is_empty() { "this one" } else { p.text.trim() }), &icons::CROSS, 18.0, t.muted).on_press(move |s: &mut State, tx: &mut Tx| {
            tx.blur();
            if let Some(h) = s.form.as_mut().and_then(house_of).filter(|h| i < h.people.len()) {
                h.people.remove(i);
            }
        });
        let name = field(format!("person-{i}"), format!("Person {}", i + 1), p, "Name", move |x| house_of(x).and_then(|h| h.people.get_mut(i)), f).max_len(40);
        people = people.child(row().w_full().gap(4.0).center_y().child(name.w(0.0).grow(1.0).min_w(0.0)).child(take));
    }
    if x.people.len() < MOST_PEOPLE {
        people = people.child(action("add-person", "Add someone", f).on_press(|s: &mut State, tx: &mut Tx| {
            if let Some(h) = s.form.as_mut().and_then(house_of) {
                h.people.push(TextEdit::new(""));
                tx.focus(format!("person-{}", h.people.len() - 1), false);
            }
        }));
    }
    col()
        .key("house-form")
        .w_full()
        .gap(16.0)
        .child(head("Household".into(), f))
        .child(field("house-name", "Name", &x.name, "Name", |x| house_of(x).map(|h| &mut h.name), f))
        .child(opens("house-zone", "Time zone", zone, f).on_press(pick))
        .child(people)
        .child(save(s, f))
}

/// For someone signed in to no Household yet: their invitation's link, then whose it is.
pub fn join(s: &State, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    let c = col().key("join").w_full().gap(12.0);
    if let Some((token, name)) = &s.asking.invited {
        let token = token.clone();
        return c
            .child(text(format!("You're invited to {name}")).role("status").font(HEAD).color(t.ink).wrap())
            .child(text("Everyone there sees and changes the whole budget.").font(BODY).color(t.muted).wrap())
            .children(why(s, f))
            .child(wide("join-it", if busy { "One moment…" } else { "Join" }, true, None, f).disabled(busy).on_press(move |s: &mut State, tx: &mut Tx| s.ask_house(Ask::Join { token: token.clone() }, tx)));
    }
    let link = text_input(&s.asking.link, TYPED)
        .key("join-link")
        .label("Invitation link")
        .single_line()
        .max_len(300)
        .input_mode(rune::InputMode::Url)
        .enter_key_hint(EnterKeyHint::Go)
        .placeholder("Invitation link", t.muted)
        .color(t.ink)
        .w_full()
        .h(50.0)
        .px(16.0)
        .py(14.0)
        .on_edit(|s: &mut State| &mut s.asking.link)
        .on_submit(|s: &mut State, tx: &mut Tx| s.read_invitation(tx));
    let on = !busy && !s.asking.link.text.trim().is_empty();
    c.child(boxed(link, f)).children(why(s, f)).child(row().min_h(TOUCH).w_full().child(wide("read-link", if busy { "One moment…" } else { "Continue" }, on, None, f).disabled(!on).on_press(|s: &mut State, tx: &mut Tx| s.read_invitation(tx))))
}
