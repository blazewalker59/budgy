//! Charts side by side, as they're drawn: at rest only the one chosen, and its neighbours while a finger or a slide
//! needs them.

use rune::{Color, El, Transition, col, el};

use crate::slide::Slide;
use crate::state::TURN;

/// `page` draws one, `width` wide.
pub fn pages(s: &Slide, at: usize, width: f32, still: bool, page: impl Fn(usize) -> El) -> El {
    // The chosen one is what the others are laid out around, and how tall they are.
    let mut all = vec![(at, s.step)];
    if s.held && !still {
        all.extend(at.checked_sub(1).map(|i| (i, -1.0)));
        all.extend((at + 1 < 4).then_some((at + 1, 1.0)));
    } else if s.step != 0.0 {
        all.push((s.from, 0.0));
    }
    all.sort_by_key(|x| x.0);
    // With Reduce Motion it fades where it is.
    let comes = || if still { Transition::opacity() } else { Transition::none() };
    let strip = col().key("strip").w(width).children(all.into_iter().map(|(i, x)| {
        let p = page(i).key(format!("page-{i}")).w(width).transition(comes());
        // One that slides in is whole from the start; what changes in it later still moves.
        let p = if still { p } else { p.mount_whole() };
        if i == at { p.ml(x * width) } else { p.absolute(x * width, 0.0).inert().a11y_hidden() }
    }));
    col().w(width).child(if still { strip } else { strip.live_offset(s.x.smooth(TURN)) })
}

/// The line under the names, on its way with the charts.
pub fn line(s: &Slide, width: f32, ink: Color) -> Option<El> {
    s.known(width).then(|| el().key("line").absolute(0.0, 0.0).live_rect(s.line.smooth(TURN)).radius(1.5).fill(ink).inert().a11y_hidden().transition(Transition::none()))
}
