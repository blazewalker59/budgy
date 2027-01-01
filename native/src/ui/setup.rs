//! Setup's steps and the two done here, Agents' tokens, and starting a Household.

use rune::{El, InputMode, Tx, col, el, icon, row, text, text_input};

use super::door::wide;
use super::forms::{field, head};
use super::house::{sure, why};
use super::parts::{action, boxed, heading, main_action, page, part, rows, thing, tick, tool, words as press};
use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, icons};
use crate::demo::UNSORTED;
use crate::house::Ask;
use crate::model::{day, dollars};
use crate::plan::{Edit, Form};
use crate::setup::{AgentForm, Own, Setup, StartForm, Step, words};
use crate::state::State;

/// On Overview, until it's done or put away: how far it is, and the next step.
pub fn card(s: &State, f: Frame) -> Option<El> {
    let t = f.t;
    let x = s.to_set_up()?;
    let next = x.next()?;
    let (settled, all) = (x.settled(), x.steps.len());
    let id = next.id.clone();
    let (name, _) = words(&next.id);
    Some(
        col()
            .key("finish-setup")
            .w_full()
            .px(14.0)
            .pt(4.0)
            .pb(4.0)
            .radius(shape::FRONT)
            .fill(t.surface)
            .border(1.0, t.rim)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .justify_between()
                    .child(text(format!("Set up, {settled} of {all}")).role("heading").font(BODY_BOLD).color(t.ink).shrink().min_w(0.0))
                    .child(press("all-steps", "All steps", None, None, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.open_setup(tx))),
            )
            .child(bar(x, f))
            .child(press("next-step", name, None, Some(&icons::RIGHT), t.accent).w_full().on_press(move |s: &mut State, tx: &mut Tx| s.take_step(&id, tx))),
    )
}

fn bar(x: &Setup, f: Frame) -> El {
    let share = x.settled() as f32 / x.steps.len().max(1) as f32;
    el().w_full().h(4.0).radius(2.0).fill(f.t.border).a11y_hidden().child(el().absolute(0.0, 0.0).h_full().w_frac(share).radius(2.0).fill(f.t.accent))
}

pub fn view(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("setup").w_full().gap(space::PAGE_PARTS);
    let Some(x) = &s.setup else {
        return page("setup-page", "Set up".into(), None, el(), c.child(text(if s.live.offline { "Shows once this iPhone is online." } else { "Getting it…" }).role("status").font(BODY).color(t.muted)), f);
    };
    let count = text(format!("{} of {}", x.settled(), x.steps.len())).font(BODY_BOLD).color(t.muted);
    if s.form.is_none() {
        c = c.children(why(s, f));
    }
    c = c.child(bar(x, f)).child(rows(x.steps.iter().enumerate().map(|(i, p)| step(s, i, p, f)), f));
    if !x.finished && !x.dismissed {
        c = c.child(press("put-away", "Take this off Overview", None, None, t.accent).on_press(|s: &mut State, tx: &mut Tx| s.ask_house(Ask::Own(Own::PutAway), tx)));
    }
    page("setup-page", "Set up".into(), None, count, c, f)
}

fn step(s: &State, i: usize, p: &Step, f: Frame) -> El {
    let t = f.t;
    let (name, what) = words(&p.id);
    let mark = el().size(26.0, 26.0).radius(13.0).center();
    let mark = if p.done { mark.fill(t.accent).child(icon(&icons::CHECK, 16.0).color(t.on_accent)) } else { mark.border(1.5, t.outline).child(text((i + 1).to_string()).font(FINE_BOLD).color(t.accent)) };
    let under = if p.done { None } else if p.skipped { Some("Skipped") } else { Some(what) };
    let said = format!("{name}. {}", if p.done { "Done" } else { under.unwrap_or_default() });
    let (id, skip) = (p.id.clone(), p.id.clone());
    let open = row()
        .key(format!("step-{}", p.id))
        .role("button")
        .label(said)
        .focusable(true)
        .w(0.0)
        .grow(1.0)
        .min_w(0.0)
        .min_h(54.0)
        .py(6.0)
        .gap(12.0)
        .center_y()
        .press_scale(motion::PRESS_ROW)
        .child(mark)
        .child(col().w(0.0).grow(1.0).min_w(0.0).gap(1.0).child(text(name).font(BODY_BOLD).color(if p.done || p.skipped { t.muted } else { t.ink }).wrap()).children(under.map(|u| text(u).font(SMALL).color(t.muted).wrap())))
        .on_press(move |s: &mut State, tx: &mut Tx| s.take_step(&id, tx));
    let skip = (!p.done && !p.skipped).then(|| {
        press(format!("skip-{}", p.id), "Skip", None, None, t.muted).justify_end().label(format!("Skip {name}")).disabled(s.asking.busy.is_some()).on_press(move |s: &mut State, tx: &mut Tx| s.ask_house(Ask::Own(Own::Mark { step: skip.clone(), mark: Some("skipped") }), tx))
    });
    row().w_full().gap(10.0).center_y().child(open).children(skip)
}

// ------------------------------------------------------------ Which Categories there are

pub fn tidy(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("tidy").w_full().gap(space::PAGE_PARTS).child(text("Turn off what you don't need. Change or add one any time, on Plan.").font(BODY).color(t.muted).wrap());
    let all = s.plan.iter().flat_map(|p| &p.categories).filter(|c| c.name != UNSORTED);
    let (housing, everyday): (Vec<_>, Vec<_>) = all.partition(|c| c.housing);
    for (title, list) in [("Everyday", everyday), ("Housing", housing)] {
        if list.is_empty() {
            continue;
        }
        let ticks = list.into_iter().map(|c| {
            let (name, hidden) = (c.name.clone(), c.hidden);
            row().w_full().child(tick(format!("use-{name}"), &c.name, !hidden, f).on_press(move |s: &mut State, tx: &mut Tx| s.edit(Edit::Hide { name: name.clone(), hidden: !hidden }, tx)))
        });
        c = c.child(part(title, None, ticks, f));
    }
    let done = tool("tidy-done", "Done", None, f).on_press(|s: &mut State, tx: &mut Tx| {
        s.back(tx);
        s.ask_house(Ask::Own(Own::Mark { step: "categories".into(), mark: Some("done") }), tx)
    });
    page("tidy-page", "Your Categories".into(), None, done, c, f)
}

// ------------------------------------------------------------ The first Targets

pub fn firsts(s: &State, f: Frame) -> El {
    let t = f.t;
    let known = s.firsts.iter().any(|x| x.typical > 0);
    let why = if known { "Each starts at a typical month, rounded up. Change any, then save." } else { "Type the ones you know. Once a few months are in, Budgy can suggest the rest." };
    let list = s.firsts.iter().enumerate().map(|(i, x)| {
        let ok = x.amount.text.trim().is_empty() || crate::model::parse_dollars(&x.amount.text).is_some();
        let input = text_input(&x.amount, TYPED)
            .key(format!("first-{i}"))
            .label(format!("Target for {}", x.category))
            .single_line()
            .max_len(9)
            .input_mode(InputMode::Decimal)
            .placeholder("None", t.muted)
            .color(if ok { t.ink } else { t.over })
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .h(TOUCH)
            .py(11.0)
            .on_edit(move |s: &mut State| if i < s.firsts.len() { &mut s.firsts[i].amount } else { &mut s.query });
        let input = boxed(row().w(112.0).h(TOUCH).px(12.0).gap(3.0).center_y(), f).child(text("$").font(BODY).color(t.muted).a11y_hidden()).child(input);
        let name = col().grow(1.0).shrink().min_w(0.0).child(text(x.category.clone()).font(BODY_BOLD).color(t.ink).wrap()).children((x.typical > 0).then(|| text(format!("Typical {}", dollars(x.typical, false))).font(SMALL).color(t.muted)));
        // Large text puts what's typed under the name.
        let r = if f.narrow() { col().items_start() } else { row().center_y() };
        r.w_full().py(6.0).gap(10.0).child(if f.narrow() { name.w_full() } else { name.w(0.0) }).child(input)
    });
    let n = s.firsts_to_save().map_or(0, |a| a.len());
    // In reach however long the list is.
    let save = if n > 0 { tool("save-firsts", if n == 1 { "Save 1".into() } else { format!("Save {n}") }, None, f).label(if n == 1 { "Save 1 Target".into() } else { format!("Save {n} Targets") }).on_press(|s: &mut State, tx: &mut Tx| s.save_firsts(tx)) } else { el() };
    let c = col().key("firsts").w_full().gap(14.0).child(text(why).font(BODY).color(t.muted).wrap()).child(rows(list, f));
    // Typing, the last of them still clears the keyboard.
    let c = if f.keyboard > f.bottom { c.pb(f.keyboard - f.bottom) } else { c };
    page("firsts-page", "Targets".into(), None, save, c, f)
}

// ------------------------------------------------------------ Agents

/// Words to copy whole: their start, and the button.
fn copies(s: &State, key: &'static str, name: &'static str, said: String, f: Frame) -> El {
    let t = f.t;
    let to = said.clone();
    let done = s.asking.copied == Some(key);
    let copy = press(format!("copy-{key}"), if done { "Copied" } else { "Copy" }, None, None, if done { t.muted } else { t.accent }).justify_end().label(format!("Copy {name}")).on_press(move |s: &mut State, tx: &mut Tx| {
        tx.copy(to.clone());
        tx.haptic(rune::Haptic::Selection);
        s.asking.copied = Some(key);
    });
    row().w_full().px(14.0).gap(12.0).center_y().radius(shape::FIELD).fill(t.sunken).child(text(said).font(SMALL).color(t.ink).truncate().w(0.0).grow(1.0).min_w(0.0)).child(copy)
}

pub fn agents(s: &State, f: Frame) -> El {
    let t = f.t;
    let mut c = col().key("agents").w_full().gap(space::PAGE_PARTS).child(text("Let an AI agent, like Claude, answer questions about your budget and send you a daily digest.").font(BODY).color(t.muted).wrap());
    let Some(a) = &s.agents else {
        return page("agents-page", "Agents".into(), None, el(), c.child(text(if s.live.offline { "Shows once this iPhone is online." } else { "Getting them…" }).role("status").font(BODY).color(t.muted)), f);
    };
    let new = tool("new-agent", "New", None, f).label("New token").on_press(|s: &mut State| s.agent_form());
    if !a.tokens.is_empty() {
        let list = a.tokens.iter().map(|k| {
            let used = k.used.as_ref().and_then(|d| d.get(..10)).map_or("not used yet".into(), |d| format!("used {}", day(d, &s.today)));
            let under = format!("{}, {used}", if k.edits { "Reads and edits" } else { "Reads" });
            let id = k.id.clone();
            thing(Thing::Phone, k.name.clone()).under(under.clone(), t.muted).build(Some(format!("agent-{}", k.id)), format!("{}. {under}", k.name), f).on_press(move |s: &mut State| {
                s.asking.why = None;
                s.form = Some(Form::Unagent { id: id.clone() });
            })
        });
        c = c.child(part("Your tokens", None, list, f));
    }
    c = c
        .child(col().w_full().gap(10.0).child(heading("Connect one", None, f)).child(text("Add an MCP server at this address, with a token.").font(BODY).color(t.ink).wrap()).child(copies(s, "address", "Address", a.url.clone(), f)))
        .child(col().w_full().gap(10.0).child(heading("Each morning", None, f)).child(text("Ask it to do this on a schedule.").font(BODY).color(t.ink).wrap()).child(copies(s, "daily", "Instructions", a.daily.clone(), f)));
    page("agents-page", "Agents".into(), None, new, c, f)
}

fn agent(s: &State, x: &AgentForm, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    if let Some(token) = &x.token {
        let url = s.agents.as_ref().map(|a| a.url.clone()).unwrap_or_default();
        let header = format!("Authorization: Bearer {token}");
        let command = format!("claude mcp add --transport http budgy {url} --header \"{header}\"");
        return col()
            .key("agent-token")
            .w_full()
            .gap(12.0)
            .child(head("Copy its token now".into(), f))
            .child(text(format!("It won't be shown again. Anyone with it can {} your budget.", if x.edits { "read and change" } else { "read" })).font(BODY).color(t.nice).wrap())
            .child(copies(s, "token", "Token", token.clone(), f))
            .child(text("Or all of it, as a header or for Claude Code").font(SMALL).color(t.muted).wrap())
            .child(copies(s, "header", "Header", header, f))
            .child(copies(s, "command", "Command", command, f))
            .child(main_action("agent-done", "Done", true, false, f).on_press(|s: &mut State| s.form = None));
    }
    let on = !busy && !x.name.text.trim().is_empty();
    let send = |s: &mut State, tx: &mut Tx| {
        if let Some(Form::Agent(x)) = &s.form {
            let (name, edits) = (x.name.text.trim().to_string(), x.edits);
            if !name.is_empty() {
                s.ask_house(Ask::Own(Own::Agent { name, edits }), tx);
            }
        }
    };
    col()
        .key("agent-form")
        .w_full()
        .gap(14.0)
        .child(head("New token".into(), f))
        .child(field("agent-name", "Name", &x.name, "Name, like Daily digest", |form| if let Form::Agent(x) = form { Some(&mut x.name) } else { None }, f).on_submit(send))
        .child(row().w_full().child(tick("agent-edits".into(), "Can import and edit too", x.edits, f).on_press(|s: &mut State, tx: &mut Tx| {
            tx.haptic(rune::Haptic::Selection);
            if let Some(Form::Agent(x)) = &mut s.form {
                x.edits = !x.edits;
            }
        })))
        .children(why(s, f))
        .child(main_action("make-agent", if busy { "One moment…" } else { "Make a token" }, on, false, f).on_press(send))
}

pub fn inside(s: &State, form: &Form, f: Frame) -> Option<(&'static str, El)> {
    Some(match form {
        Form::Agent(x) => ("Token", agent(s, x, f)),
        Form::Unagent { id } => {
            let name = s.agents.as_ref()?.tokens.iter().find(|k| k.id == *id)?.name.clone();
            ("Token", sure(s, format!("Stop {name}?"), "Its agent can't read or change anything more.", "Stop it", true, Ask::Own(Own::Stop { id: id.clone() }), f))
        }
        _ => return None,
    })
}

// ------------------------------------------------------------ A Household of one's own

/// For someone who may start one: its name and theirs, or the invitation they have after all.
pub fn start(s: &State, f: Frame) -> El {
    let t = f.t;
    let busy = s.asking.busy.is_some();
    let Some(x) = s.may_start() else { return el() };
    let input = |key: &'static str, name: &'static str, now: &rune::TextEdit, max: usize, edit: fn(&mut StartForm) -> &mut rune::TextEdit| {
        let input = text_input(now, TYPED).key(key).label(name).single_line().max_len(max).placeholder(name, t.muted).color(t.ink).w_full().h(50.0).px(16.0).py(14.0).on_edit(move |s: &mut State| match &mut s.starting {
            Some(x) => edit(x),
            None => &mut s.query,
        }).on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
        col().w_full().gap(6.0).child(text(name).font(SMALL).color(t.muted)).child(boxed(input, f))
    };
    let on = !busy && !x.name.text.trim().is_empty() && !x.person.text.trim().is_empty();
    col()
        .key("start-household")
        .w_full()
        .gap(14.0)
        .child(input("start-name", "Household's name", &x.name, 60, |x| &mut x.name))
        .child(input("start-person", "Your first name", &x.person, 40, |x| &mut x.person))
        .children(why(s, f))
        .child(wide("start-it", if busy { "One moment…" } else { "Start" }, on, None, f).disabled(!on).on_press(|s: &mut State, tx: &mut Tx| s.start_household(tx)))
        .child(row().w_full().justify_center().child(action("have-invitation", "I have an invitation", f).on_press(|s: &mut State| {
            s.asking.why = None;
            if let Some(x) = &mut s.starting {
                x.invited = true;
            }
        })))
}
