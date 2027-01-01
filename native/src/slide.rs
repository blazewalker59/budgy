//! Charts side by side: a finger moves along them, and the line under their names with it. Spending's and Overview's.

use rune::{Live, Tx};

use crate::state::TURN;

/// Long enough for `TURN` to come to rest.
const SETTLED: f64 = 0.5;

/// Where the names are, to draw the line under them: each's key, and their row's.
#[derive(Clone, Copy)]
pub struct Names {
    pub row: &'static str,
    pub each: [&'static str; 4],
    /// The line's own height, and how far over the foot of the name.
    pub thick: f32,
    pub foot: f32,
}

/// One more than there are names is the row they're in.
const N: usize = 4;

pub struct Slide {
    pub x: Live<[f32; 2]>,
    pub line: Live<[f32; 4]>,
    /// The chart sliding away, and which side of it the chosen one is laid out on.
    pub from: usize,
    pub step: f32,
    pub held: bool,
    pub until: Option<f64>,
    /// Where the finger took hold.
    grab: f32,
    thrown: (f32, f32, f64),
    names: Names,
    at: [Option<[f32; 4]>; N + 1],
    /// How wide the charts were as the names' places were read.
    wide: f32,
}

impl Slide {
    pub fn new(names: Names) -> Slide {
        Slide { x: Live::new([0.0; 2]), line: Live::new([0.0; 4]), from: 0, step: 0.0, held: false, until: None, grab: 0.0, thrown: (0.0, 0.0, 0.0), names, at: [None; N + 1], wide: 0.0 }
    }

    pub fn turning(&self) -> bool {
        self.held || self.until.is_some()
    }

    /// The line can be drawn by itself: where the names are is known, on a phone this wide.
    pub fn known(&self, width: f32) -> bool {
        self.wide == width && self.at.iter().all(Option::is_some)
    }

    /// The line under a place between two names.
    fn under(&self, p: f32) -> Option<[f32; 4]> {
        let p = p.clamp(0.0, (N - 1) as f32);
        let (a, b) = (self.at[p.floor() as usize]?, self.at[p.ceil() as usize]?);
        let row = self.at[N]?;
        let mix = |i: usize| a[i] + (b[i] - a[i]) * p.fract();
        Some([mix(0) - row[0], mix(1) - row[1] + mix(3) - self.names.foot - self.names.thick, mix(2), self.names.thick])
    }

    fn along(&self, at: usize, off: f32, width: f32) {
        if let Some(r) = self.under(at as f32 - off / width) {
            self.line.snap(r);
        }
    }

    /// Past the first or the last it gives, but less and less.
    fn give(&self, at: usize, off: f32) -> f32 {
        if (at == 0 && off > 0.0) || (at + 1 == N && off < 0.0) { off * 0.3 } else { off }
    }

    /// A finger is on it. One still sliding is caught where it is.
    pub fn down(&mut self, at: usize, width: f32, tx: &mut Tx) {
        let off = self.until.map_or(0.0, |_| {
            let (x, v, t) = self.thrown;
            TURN.sample(x, v, 0.0, (tx.clock() - t).max(0.0) as f32).0
        });
        (self.from, self.step, self.held, self.until, self.grab) = (at, 0.0, true, None, off);
        self.x.snap([off, 0.0]);
        self.along(at, off, width);
        tx.instant();
    }

    pub fn moved(&self, at: usize, dx: f32, width: f32) {
        let off = self.give(at, self.grab + dx);
        self.x.snap([off, 0.0]);
        self.along(at, off, width);
    }

    /// Let go: which one it goes to, by how far or how fast, and it's on its way there.
    pub fn up(&mut self, at: usize, dx: f32, speed: f32, cancelled: bool, width: f32, tx: &mut Tx) -> usize {
        let off = self.give(at, self.grab + dx);
        let way = if cancelled || dx.abs() < 12.0 {
            0.0
        } else if speed.abs() > 350.0 && speed * dx > 0.0 {
            -speed.signum()
        } else if off.abs() > width * 0.4 {
            -off.signum()
        } else {
            0.0
        };
        let to = (at as f32 + way).clamp(0.0, (N - 1) as f32) as usize;
        self.grab = off;
        self.go(at, to, speed, width, tx);
        to
    }

    /// From `from` to `to`, which comes in beside it however far along it is.
    pub fn go(&mut self, from: usize, to: usize, speed: f32, width: f32, tx: &mut Tx) {
        if !self.held {
            self.grab = 0.0;
            self.along(from, 0.0, width);
        }
        self.held = false;
        if to == from && self.grab == 0.0 {
            return self.rest(to);
        }
        (self.from, self.step) = (from, (to as f32 - from as f32).clamp(-1.0, 1.0));
        let (rest, now) = (-self.step * width, tx.clock());
        self.thrown = (self.grab - rest, speed, now);
        self.x.set_with_velocity([rest, 0.0], [speed, 0.0]);
        if let (Some(a), Some(b)) = (self.under(from as f32), self.under(to as f32)) {
            self.line.set_with_velocity(b, [(b[0] - a[0]) * speed.abs() / width, 0.0, (b[2] - a[2]) * speed.abs() / width, 0.0]);
        }
        self.until = Some(now + SETTLED);
        tx.wake_at(now + SETTLED);
    }

    pub fn rest(&mut self, at: usize) {
        (self.from, self.step, self.held, self.until, self.grab) = (at, 0.0, false, None, 0.0);
        self.x.snap([0.0; 2]);
        self.along(at, 0.0, 1.0);
    }

    /// Whether it has just come to rest.
    pub(crate) fn poll(&mut self, at: usize, now: f64, tx: &mut Tx) -> bool {
        match self.until {
            Some(t) if now >= t => {
                self.rest(at);
                tx.instant();
                true
            }
            Some(t) => {
                tx.wake_at(t);
                false
            }
            None => false,
        }
    }

    /// The names' places, as last laid out.
    pub fn read<S: 'static>(&self, width: f32, tx: &mut Tx, of: fn(&mut S) -> &mut Slide) {
        for (i, key) in self.names.each.into_iter().chain([self.names.row]).enumerate() {
            tx.read_layout(key, move |s: &mut S, r, tx: &mut Tx| {
                let it = of(s);
                let was = it.known(width);
                (it.at[i], it.wide) = (r.or(it.at[i]), width);
                if !it.turning() {
                    it.along(it.from, 0.0, 1.0);
                }
                // From now on it draws the line.
                if was || !it.known(width) {
                    tx.live_only();
                } else {
                    tx.instant();
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slide() -> Slide {
        let mut s = Slide::new(Names { row: "r", each: ["a", "b", "c", "d"], thick: 2.0, foot: 7.0 });
        s.at = [Some([20.0, 100.0, 70.0, 44.0]), Some([106.0, 100.0, 60.0, 44.0]), Some([182.0, 100.0, 42.0, 44.0]), Some([240.0, 100.0, 48.0, 44.0]), Some([20.0, 100.0, 300.0, 44.0])];
        s.wide = 400.0;
        s
    }

    #[test]
    fn it_goes_by_distance_or_speed_and_stops_at_the_ends() {
        let tx = &mut Tx::at(1.0);
        // From, how far, how fast, and where to.
        for (at, dx, speed, to) in [(0, -200.0, 0.0, 1), (0, -60.0, 0.0, 0), (0, -60.0, -900.0, 1), (1, 60.0, 900.0, 0), (1, -200.0, 900.0, 2), (0, 300.0, 900.0, 0), (3, -300.0, -900.0, 3), (2, -6.0, -900.0, 2)] {
            let mut s = slide();
            s.down(at, 400.0, tx);
            s.moved(at, dx, 400.0);
            assert_eq!(s.up(at, dx, speed, false, 400.0, tx), to, "{at} {dx} {speed}");
            assert!(!s.held && s.until.is_some());
            s.poll(to, 9.0, tx);
            assert!(!s.turning() && s.x.get() == [0.0; 2]);
        }
        let mut s = slide();
        s.down(0, 400.0, tx);
        assert_eq!(s.up(0, -300.0, -900.0, true, 400.0, tx), 0, "taken by a scroll");
    }

    #[test]
    fn the_line_is_between_the_names_as_the_charts_are() {
        let tx = &mut Tx::at(1.0);
        let mut s = slide();
        s.down(0, 400.0, tx);
        s.moved(0, -200.0, 400.0);
        assert_eq!(s.line.get(), [43.0, 35.0, 65.0, 2.0]);
        s.moved(0, 200.0, 400.0);
        assert!(s.line.get()[0] == 0.0 && (s.x.get()[0] - 60.0).abs() < 0.01, "it gives at the end, and the line stays");
    }

    #[test]
    fn one_still_sliding_is_caught_and_sent_on() {
        let tx = &mut Tx::at(1.0);
        let mut s = slide();
        s.down(0, 400.0, tx);
        let to = s.up(0, -200.0, -900.0, false, 400.0, tx);
        let tx = &mut Tx::at(1.05);
        s.down(to, 400.0, tx);
        assert!(s.x.get()[0] > 1.0, "where it was, short of the second");
        assert_eq!(s.up(to, -40.0, -900.0, false, 400.0, tx), 2);
    }
}
