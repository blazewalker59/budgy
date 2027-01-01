//! A purchase, up close: tap a Category and it's there.

use rune::{Color, Drag, El, EnterKeyHint, Phase, ScrollSpec, Spring, TextStyle, Transition, Tx, col, el, icon, row, text, text_input};

use super::theme::{motion, shape, *};
use super::{Frame, TOUCH, glyphs, icons, tiles};
use super::parts::boxed;
use crate::demo::UNSORTED;
use crate::lens::Filter;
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
    // What it cost goes under a name with no room beside it.
    let word = p.store.split_whitespace().map(|x| super::parts::wide(x, HEAD.size) * 1.08).fold(0.0, f32::max);
    let stacks = word + 33.0 + super::parts::wide(&dollars(p.amount, true), HEAD.size) * 1.08 + 12.0 > f.width - 40.0;
    let head = if stacks { col() } else { row() }
        .key("sheet-head")
        .focusable(true)
        .autofocus()
        .w_full()
        .gap(12.0)
        .child(
            if stacks { col().w_full() } else { col().w(0.0).grow(1.0).min_w(0.0) }
                .child(like("sheet-store", p.store.clone(), HEAD, t.ink, Filter::Store(p.store.clone()), f))
                .child(text(day_title(&p.date, &s.purchases.today)).font(SMALL).color(t.muted)),
        )
        .child(row().min_h(TOUCH).center_y().child(if sheet.closing.is_some() {
            text(dollars(p.amount, true)).font(HEAD).color(t.ink).opacity(0.0).a11y_hidden()
        } else {
            text(dollars(p.amount, true)).font(HEAD).color(t.ink).matched(format!("money-{}", p.id))
        }));
    let now = (p.category != UNSORTED).then_some(p.category.as_str());
    // Where it is, then where it could go.
    let mut names = first(&sheet.from, &p.suggest);
    if sheet.every {
        names = tiles::all(s, &names);
    }
    let id = p.id.clone();
    let grid = tiles::grid(s, &names, now, None, f, |name| {
        let id = id.clone();
        move |s: &mut State, tx: &mut Tx| s.move_one(&id, &name, tx)
    });
    // What its mark in the lists means, and why its Store's rule passes it by.
    let about = |words: String| text(words).font(SMALL).color(t.muted).wrap();
    let bill = p.planned.then(|| {
        row().w_full().gap(6.0).child(el().h(20.0).center().child(icon(&icons::BILL, 14.0).color(t.planned)).a11y_hidden()).child(about("A planned bill, kept out of everyday spending.".into()).w(0.0).grow(1.0).min_w(0.0))
    });
    let alone = sheet.alone.then(|| about(format!("Categorized on its own. A rule for {} won’t move it.", p.store)));
    let ask = if p.category == UNSORTED { "Choose a Category" } else { "Category" };
    // What its icon's colour says in the lists.
    let tag = glyphs::tag(s, &p.category).map(|x| text(x.word()).key(format!("tag-{}", x.word())).font(SMALL_BOLD).color(t.tag(x)).transition(Transition::none()));
    let ask = row().gap(8.0).items_baseline().child(text(ask).font(SMALL_BOLD).color(t.muted)).children(tag);
    let more = tiles::more("sheet-more", sheet.every, f).on_press(|s: &mut State| {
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
        .on_edit(|s: &mut State| match &mut s.sheet {
            Some(sheet) => &mut sheet.note,
            None => &mut s.query,
        })
        .on_focus_change(|s: &mut State, on, tx: &mut Tx| s.writing(on, tx))
        .on_submit(|_: &mut State, tx: &mut Tx| tx.blur());
    let note = boxed(note, f);
    let mut inside = col().w_full().gap(18.0).px(20.0).child(head).child(note);
    if !sheet.writing {
        inside = inside.child(col().w_full().gap(12.0).child(col().w_full().gap(3.0).child(ask).children(alone).children(bill)).child(grid)).child(row().w_full().mt(-10.0).gap(16.0).justify_between().child(more).child(like("sheet-account", p.account.clone(), WORDS, t.accent, Filter::Account(p.account.clone()), f)));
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

/// The purchase's Store or Account, and the way to all the others like it.
fn like(key: &'static str, name: String, font: TextStyle, ink: Color, to: Filter, f: Frame) -> El {
    row()
        .key(key)
        .role("button")
        .label(format!("All from {name}"))
        .focusable(true)
        .min_h(TOUCH)
        .min_w(0.0)
        .shrink()
        .gap(5.0)
        .center_y()
        .press_scale(motion::PRESS_WORDS)
        .child(text(name).font(font).color(ink).wrap().shrink().min_w(0.0))
        .child(icon(&icons::RIGHT, 16.0).color(f.t.accent))
        .on_press(move |s: &mut State, tx: &mut Tx| s.more_like(to.clone(), tx))
}

/// The Categories shown first: where it was when it was opened, then the suggested, each once.
fn first(from: &str, suggest: &[String]) -> Vec<String> {
    let from = (from != UNSORTED).then(|| from.to_string());
    let others = suggest.iter().filter(|c| Some(*c) != from.as_ref()).cloned();
    from.iter().cloned().chain(others).take(6).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tag;

    #[test]
    fn a_category_is_offered_once() {
        let suggest = ["Groceries", "Shopping", "Kids"].map(String::from);
        assert_eq!(first("Shopping", &suggest), ["Shopping", "Groceries", "Kids"]);
        assert_eq!(first(UNSORTED, &suggest), suggest);
    }

    /// The word is the icon's colour, goes with the Category at once, and isn't there without one.
    #[test]
    fn the_tag_goes_with_the_category() {
        let mut s = State::demo();
        let t = theme(true);
        let p = s.purchases.items.iter().find(|p| p.category == UNSORTED).unwrap().clone();
        assert_eq!(glyphs::tag(&s, &p.category), None);
        for (to, tag) in [("Groceries", Tag::Need), ("Kids", Tag::Nice), ("Entertainment", Tag::Fluff)] {
            s.sheet = None;
            s.open_sheet(&p.id, &mut Tx::at(0.0));
            s.move_one(&p.id, to, &mut Tx::at(0.0));
            let now = &s.purchase(&p.id).unwrap().category;
            assert_eq!(glyphs::tag(&s, now), Some(tag));
            assert!(glyphs::mark(&s, now, &t).1 == t.tag(tag));
        }
    }

    /// A note doesn't count, and neither does a Category that came from the Store or the bank.
    #[test]
    fn only_one_categorized_by_itself_says_so() {
        let mut s = State::demo();
        let all: Vec<(String, bool)> = s.purchases.items.iter().map(|p| (p.id.clone(), p.moved.is_some())).collect();
        assert!(all.iter().any(|x| x.1) && s.purchases.items.iter().any(|p| p.note.is_some() && p.moved.is_none()));
        for (id, moved) in all {
            s.open_sheet(&id, &mut Tx::at(0.0));
            assert_eq!(s.sheet.as_ref().unwrap().alone, moved);
        }
    }
}
