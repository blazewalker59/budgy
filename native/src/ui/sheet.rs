//! A purchase, up close: tap a Category and it's there.

use rune::{Color, Drag, El, EnterKeyHint, Phase, ScrollSpec, Spring, TextStyle, Transition, Tx, col, el, row, text, text_input};

use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, tiles};
use crate::demo::UNSORTED;
use crate::model::{day_title, dollars};
use crate::state::State;

const SLIDE: Spring = motion::SHEET_IN;

/// The dimmed screen behind, and the sheet itself.
pub fn view(s: &State, f: Frame) -> Vec<El> {
    parts(s, f).map(Vec::from).unwrap_or_default()
}

fn parts(s: &State, f: Frame) -> Option<[El; 2]> {
    let t = f.t;
    let sheet = s.sheet.as_ref()?;
    let p = s.purchase(&sheet.id)?;
    let grab = el()
        .key("sheet-grab")
        .w_full()
        .h(28.0)
        .center()
        .child(el().size(40.0, 5.0).radius(2.5).fill(t.border))
        .a11y_hidden();
    // Focus starts here: left to itself it goes to the note, which brings the keyboard and hides the Categories.
    let head = row()
        .key("sheet-head")
        .focusable(true)
        .autofocus()
        .w_full()
        .gap(12.0)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .gap(3.0)
                .child(text(p.store.clone()).role("heading").font(HEAD).color(t.ink).wrap())
                .child(text(format!("{} · {}", day_title(&p.date, &s.purchases.today), p.account)).font(SMALL).color(t.muted)),
        )
        .child(if sheet.closing.is_some() {
            text(dollars(p.amount, true)).font(HEAD).color(t.ink).opacity(0.0).a11y_hidden()
        } else {
            text(dollars(p.amount, true)).font(HEAD).color(t.ink).matched(format!("money-{}", p.id))
        });
    let now = (p.category != UNSORTED).then_some(p.category.as_str());
    // Where it is, then where it could go.
    let mut names: Vec<String> = Some(&sheet.from).filter(|c| *c != UNSORTED).into_iter().chain(&p.suggest).cloned().collect();
    names.truncate(6);
    if sheet.every {
        names = tiles::all(s, &names);
    }
    let id = p.id.clone();
    let grid = tiles::grid(s, &names, now, f, |name| {
        let id = id.clone();
        move |s: &mut State, tx: &mut Tx| s.move_one(&id, &name, tx)
    });
    let ask = if p.category == UNSORTED { "Choose a Category" } else { "Category" };
    let more = row()
        .key("sheet-more")
        .role("button")
        .label(if sheet.every { "Fewer" } else { "More" })
        .focusable(true)
        .w_full()
        .h(TOUCH)
        .center()
        .child(text(if sheet.every { "Fewer" } else { "More" }).font(BODY_BOLD).color(t.accent))
        .on_press(|s: &mut State| {
            if let Some(sheet) = &mut s.sheet {
                sheet.every = !sheet.every;
            }
        });
    let note = text_input(&sheet.note, TextStyle::new(16.0, 500.0))
        .key("note")
        .label("Note")
        .single_line()
        .max_len(200)
        .enter_key_hint(EnterKeyHint::Done)
        .placeholder("Add a note", t.muted)
        .color(t.ink)
        .w_full()
        .h(TOUCH)
        .px(14.0)
        .py(12.0)
        .radius(shape::SEARCH)
        .fill(t.sunken)
        .on_edit(|s: &mut State| match &mut s.sheet {
            Some(sheet) => &mut sheet.note,
            None => &mut s.query,
        })
        .on_focus_change(|s: &mut State, on, tx: &mut Tx| s.writing(on, tx))
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
    let mut inside = col().w_full().gap(18.0).px(20.0).child(head).child(note);
    if !sheet.writing {
        inside = inside.child(col().w_full().gap(10.0).child(text(ask).font(SMALL).color(t.muted)).child(grid)).child(more);
    }
    // As tall as it needs to be, up to most of the screen; past that it scrolls.
    let body = col()
        .key("sheet-scroll")
        .w_full()
        .max_h(f.height * 0.66)
        .child(inside)
        .scroll(ScrollSpec::default());
    let panel = col()
        .key("sheet")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .raise()
        .role("dialog")
        .label(p.store.clone())
        .modal_tx(true, |s: &mut State, tx: &mut Tx| s.close_sheet(tx))
        .pb(if f.keyboard > f.bottom { f.keyboard + 20.0 } else { f.bottom + 12.0 })
        .corners([shape::SHEET, shape::SHEET, 0.0, 0.0])
        .fill(t.surface)
        .child(grab)
        .child(body)
        .live_offset(sheet.y.smooth(SLIDE))
        .on_drag(|s: &mut State, d: &mut Drag, tx: &mut Tx| {
            let Some(sheet) = &s.sheet else { return };
            match d.phase {
                Phase::Down => {}
                Phase::Move => {
                    // Up, it hardly gives; down, it's the finger's.
                    sheet.y.snap([0.0, if d.dy < 0.0 { d.dy * 0.12 } else { d.dy }]);
                    tx.live_only();
                }
                Phase::Up => {
                    if !d.cancelled() && (d.dy > 120.0 || (d.dy > 12.0 && d.velocity()[1] > 500.0)) {
                        s.close_sheet(tx);
                    } else {
                        sheet.y.set([0.0; 2]);
                    }
                }
            }
        })
        .claims_drag_axis(false)
        .transition(Transition::offset(0.0, 480.0))
        .transition_motion(SLIDE, motion::SHEET_OUT);
    let scrim = el()
        .key("sheet-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .raise()
        .a11y_hidden()
        .fill(Color::BLACK.alpha(if t.dark { 0.55 } else { 0.32 }))
        .on_press(|s: &mut State, tx: &mut Tx| s.close_sheet(tx))
        .focusable(false);
    Some([scrim, panel])
}
