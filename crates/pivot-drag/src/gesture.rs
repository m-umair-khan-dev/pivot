// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The gesture, apart from X11 so it can be tested: during a drag, Shift
//! held as it starts, or a tap (pressed and released within [`TAP_MS`]),
//! opens the wheel. The same rules as the GNOME Shell extension.

/// The longest press that still counts as a tap.
pub const TAP_MS: u64 = 450;

#[derive(Debug, Default)]
pub struct Gesture {
    shift_was: bool,
    pressed_at: Option<u64>,
    open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Show,
}

impl Gesture {
    /// A drag starts, with Shift held or not.
    pub fn begin(shift: bool) -> (Self, Step) {
        let g = Gesture {
            shift_was: shift,
            pressed_at: None,
            open: shift,
        };
        (g, if shift { Step::Show } else { Step::Nothing })
    }

    /// One look at Shift, `now_ms` from any fixed start.
    pub fn sample(&mut self, now_ms: u64, shift: bool) -> Step {
        let mut step = Step::Nothing;
        if self.open {
            // Open already: nothing more to watch until the drag ends.
        } else if shift && !self.shift_was {
            self.pressed_at = Some(now_ms);
        } else if !shift && self.shift_was {
            if self
                .pressed_at
                .is_some_and(|at| now_ms.saturating_sub(at) < TAP_MS)
            {
                self.open = true;
                step = Step::Show;
            }
            self.pressed_at = None;
        }
        self.shift_was = shift;
        step
    }

    pub fn is_open(&self) -> bool {
        self.open
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: bool, samples: &[(u64, bool)]) -> Vec<u64> {
        let (mut g, first) = Gesture::begin(start);
        let mut shown = Vec::new();
        if first == Step::Show {
            shown.push(0);
        }
        for &(t, shift) in samples {
            if g.sample(t, shift) == Step::Show {
                shown.push(t);
            }
        }
        shown
    }

    #[test]
    fn a_tap_during_the_drag_opens_the_wheel_once() {
        let taps = [
            (40, false),
            (80, true),
            (200, true),
            (240, false),
            (400, true),
            (440, false),
        ];
        assert_eq!(run(false, &taps), vec![240]);
    }

    #[test]
    fn shift_held_as_the_drag_starts_opens_it_at_once() {
        assert_eq!(
            run(true, &[(40, true), (80, false), (120, true), (160, false)]),
            vec![0]
        );
    }

    #[test]
    fn a_long_press_is_not_a_tap() {
        assert_eq!(
            run(false, &[(40, true), (600, true), (640, false)]),
            Vec::<u64>::new()
        );
        // …and a tap after it still is.
        assert_eq!(
            run(
                false,
                &[(40, true), (600, false), (640, true), (700, false)]
            ),
            vec![700]
        );
    }

    #[test]
    fn no_shift_no_wheel() {
        assert_eq!(run(false, &[(40, false), (80, false)]), Vec::<u64>::new());
    }
}
