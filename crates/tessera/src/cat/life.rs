// SPDX-License-Identifier: GPL-3.0-only
// Copyright (C) 2026 Tessera contributors.

//! What the cat does, one thing after another, as time goes on.

use std::time::Duration;

use super::frames::{BLINK, EAT, Frame, GLAD, SIT, SLEEP, TAIL, WALK};
use crate::motion::Calm;

/// How long a picture of each motion is shown.
const STEP: Duration = Duration::from_millis(160);
const BREATH: Duration = Duration::from_millis(900);

/// How long a meal is, and a bite of it.
const MEAL: Duration = Duration::from_millis(4200);
const BITE: Duration = Duration::from_millis(300);

/// How many dots the cat walks in a second.
const PACE: f32 = 9.;

/// How long the cat is glad after a click.
const GLADNESS: Duration = Duration::from_millis(2600);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Doing {
    Sit,
    Sleep,
    /// Goes to this place.
    Walk(f32),
    Glad,
    Eat,
}

/// The life of the cat. Its places are dots from the left end of its way.
pub(super) struct Life {
    doing: Doing,
    /// For how long it has done so, and how long it will.
    spent: Duration,
    whole: Duration,
    /// Where it is, and how long its way is.
    place: f32,
    way: f32,
    pub(super) looks_left: bool,
    still: bool,
    /// The state of the numbers that choose what comes next.
    chance: u64,
}

impl Life {
    pub(super) fn new(still: bool, seed: u64) -> Self {
        let mut life = Self {
            doing: Doing::Sit,
            spent: Duration::ZERO,
            whole: Duration::ZERO,
            place: 0.,
            way: 0.,
            looks_left: false,
            still,
            chance: seed | 1,
        };
        life.whole = life.seconds(6., 14.);
        life
    }

    /// A number from 0 to below 1 (xorshift64).
    fn roll(&mut self) -> f32 {
        self.chance ^= self.chance << 13;
        self.chance ^= self.chance >> 7;
        self.chance ^= self.chance << 17;
        (self.chance >> 40) as f32 / (1_u64 << 24) as f32
    }

    fn seconds(&mut self, least: f32, most: f32) -> Duration {
        Duration::from_secs_f32(least + (most - least) * self.roll())
    }

    /// Sets how long its way is; the first time it is put in the middle.
    pub(super) fn set_way(&mut self, way: f32) {
        if self.way == 0. {
            self.place = way / 2.;
        }
        self.way = way.max(0.);
        self.place = self.place.clamp(0., self.way);
    }

    pub(super) fn place(&self) -> f32 {
        self.place
    }

    fn does(&mut self, doing: Doing, whole: Duration) {
        (self.doing, self.spent, self.whole) = (doing, Duration::ZERO, whole);
    }

    /// Whether it may walk: not where the user wants it still, or wants
    /// nothing to slide over the screen.
    fn strolls(&self) -> bool {
        !self.still && self.way > 0. && Calm::now() == Calm::Full
    }

    /// Chooses what comes after what it did.
    fn next(&mut self) {
        let (chance, last) = (self.roll(), self.doing);
        match last {
            Doing::Eat => self.stroke(),
            Doing::Sit if chance < 0.45 && self.strolls() => {
                let to = self.roll() * self.way;
                self.looks_left = to < self.place;
                let whole = Duration::from_secs_f32((to - self.place).abs() / PACE);
                self.does(Doing::Walk(to), whole);
            }
            Doing::Sit if chance < 0.7 => {
                let whole = self.seconds(25., 80.);
                self.does(Doing::Sleep, whole);
            }
            _ => {
                let whole = self.seconds(8., 24.);
                self.does(Doing::Sit, whole);
            }
        }
    }

    /// Lets `time` pass.
    pub(super) fn pass(&mut self, time: Duration) {
        self.spent += time;
        if let Doing::Walk(to) = self.doing {
            let step = PACE * time.as_secs_f32();
            let left = to - self.place;
            self.place += left.clamp(-step, step);
            self.place = self.place.clamp(0., self.way);
        }
        if self.spent >= self.whole {
            self.next();
        }
    }

    /// It is stroked.
    pub(super) fn stroke(&mut self) {
        self.does(Doing::Glad, GLADNESS);
    }

    /// It is given something to eat.
    pub(super) fn feed(&mut self) {
        self.does(Doing::Eat, MEAL);
    }

    /// How much of its gladness has passed, from 0 to 1, while it is glad.
    pub(super) fn gladness(&self) -> Option<f32> {
        let share = self.spent.as_secs_f32() / self.whole.as_secs_f32().max(0.001);
        (self.doing == Doing::Glad).then(|| share.min(1.))
    }

    /// How long the picture shown now stays as it is, at the most.
    pub(super) fn wait(&self) -> Duration {
        match self.doing {
            Doing::Walk(_) => Duration::from_millis(40),
            Doing::Glad => Duration::from_millis(50),
            Doing::Sit | Doing::Sleep | Doing::Eat => STEP,
        }
    }

    pub(super) fn frame(&self) -> &'static Frame {
        let turn = |each: Duration| (self.spent.as_millis() / each.as_millis()) as usize;
        match self.doing {
            Doing::Glad => &GLAD,
            Doing::Eat => &EAT[turn(BITE) % EAT.len()],
            Doing::Sleep => &SLEEP[turn(BREATH) % SLEEP.len()],
            Doing::Walk(_) => &WALK[turn(STEP) % WALK.len()],
            // A blink now and then, and the tail between two of them.
            Doing::Sit => match turn(STEP) % 48 {
                20 | 46 => &BLINK,
                30..=36 => &TAIL,
                _ => &SIT,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cat::frames::WIDTH;

    #[test]
    fn it_never_leaves_its_way() {
        let mut life = Life::new(false, 7);
        life.set_way(120.);
        let (mut least, mut most) = (life.place(), life.place());
        for _ in 0..60_000 {
            life.pass(Duration::from_millis(40));
            least = least.min(life.place());
            most = most.max(life.place());
        }
        assert!(least >= 0. && most <= 120.);
        // It did go somewhere in the forty minutes.
        assert!(most - least > 20.);
    }

    #[test]
    fn a_cat_that_has_eaten_is_glad() {
        let mut life = Life::new(true, 7);
        life.feed();
        life.pass(MEAL / 2);
        assert_eq!(life.gladness(), None);
        life.pass(MEAL / 2);
        assert_eq!(life.gladness(), Some(0.));
    }

    #[test]
    fn every_picture_is_as_wide_as_the_others() {
        let pictures = [&SIT, &BLINK, &TAIL, &GLAD];
        let rows = pictures
            .into_iter()
            .chain(&SLEEP)
            .chain(&WALK)
            .chain(&EAT)
            .flatten();
        assert!(rows.into_iter().all(|row| row.len() == WIDTH));
    }
}
