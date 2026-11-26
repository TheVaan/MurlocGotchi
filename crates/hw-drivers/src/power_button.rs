//! PWR button logic: a short press and a long press from a stream of (time, pressed) samples.
//!
//! - released before [`LONG_PRESS_MS`] (and held at least [`MIN_PRESS_MS`]) = [`PowerEvent::Short`],
//!   reported on release;
//! - still held after [`LONG_PRESS_MS`] = [`PowerEvent::Long`], reported once at that moment,
//!   while the button is still down, and nothing more on release;
//! - [`PowerButton::ignore_until_release`] swallows the press in progress, for the press that
//!   just woke the device or switched it on (otherwise holding it would turn it off again).

/// Holding for this long counts as a long press.
pub const LONG_PRESS_MS: u32 = 3000;
/// A press shorter than this is contact bounce and ignored.
pub const MIN_PRESS_MS: u32 = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerEvent {
    Short,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Idle,
    Down { since_ms: u32, long_sent: bool },
    /// Waiting for the button to be released before anything counts again.
    Ignoring,
}

pub struct PowerButton {
    state: State,
}

impl PowerButton {
    pub const fn new() -> Self {
        Self { state: State::Idle }
    }

    /// Ignore the press in progress (and, if the button is already up, nothing at all).
    pub fn ignore_until_release(&mut self) {
        self.state = State::Ignoring;
    }

    /// Feed one sample; `now_ms` may wrap around.
    pub fn update(&mut self, now_ms: u32, pressed: bool) -> Option<PowerEvent> {
        match (self.state, pressed) {
            (State::Idle, true) => {
                self.state = State::Down { since_ms: now_ms, long_sent: false };
                None
            }
            (State::Idle, false) => None,
            (State::Ignoring, true) => None,
            (State::Ignoring, false) => {
                self.state = State::Idle;
                None
            }
            (State::Down { since_ms, long_sent }, true) => {
                if !long_sent && now_ms.wrapping_sub(since_ms) >= LONG_PRESS_MS {
                    self.state = State::Down { since_ms, long_sent: true };
                    Some(PowerEvent::Long)
                } else {
                    None
                }
            }
            (State::Down { since_ms, long_sent }, false) => {
                self.state = State::Idle;
                let held = now_ms.wrapping_sub(since_ms);
                (!long_sent && held >= MIN_PRESS_MS).then_some(PowerEvent::Short)
            }
        }
    }
}

impl Default for PowerButton {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Press at `start`, hold for `hold_ms` sampling every 10 ms, then release; collects events.
    fn press(b: &mut PowerButton, start: u32, hold_ms: u32) -> Vec<(u32, PowerEvent)> {
        let mut events = Vec::new();
        let mut elapsed = 0;
        while elapsed < hold_ms {
            let t = start.wrapping_add(elapsed);
            if let Some(e) = b.update(t, true) {
                events.push((t, e));
            }
            elapsed += 10;
        }
        let t = start.wrapping_add(elapsed);
        if let Some(e) = b.update(t, false) {
            events.push((t, e));
        }
        events
    }

    #[test]
    fn a_short_press_reports_on_release() {
        let mut b = PowerButton::new();
        let ev = press(&mut b, 1000, 230);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].1, PowerEvent::Short);
        assert_eq!(ev[0].0, 1230); // at the release
    }

    #[test]
    fn contact_bounce_is_ignored() {
        let mut b = PowerButton::new();
        assert!(press(&mut b, 0, 20).is_empty());
    }

    #[test]
    fn a_long_press_fires_once_while_held_and_not_again_on_release() {
        let mut b = PowerButton::new();
        let ev = press(&mut b, 5000, 5000);
        assert_eq!(ev, vec![(8000, PowerEvent::Long)]);
    }

    #[test]
    fn just_under_the_threshold_is_still_short() {
        let mut b = PowerButton::new();
        let ev = press(&mut b, 0, 2900);
        assert_eq!(ev.iter().map(|e| e.1).collect::<Vec<_>>(), vec![PowerEvent::Short]);
    }

    #[test]
    fn the_press_that_woke_the_device_is_ignored_even_when_held_long() {
        let mut b = PowerButton::new();
        b.update(100, true); // pressed when the device wakes
        b.ignore_until_release();
        assert!(press(&mut b, 110, 6000).is_empty());
        // Back to normal afterwards.
        assert_eq!(press(&mut b, 20_000, 200).len(), 1);
    }

    #[test]
    fn ignoring_with_the_button_already_up_costs_nothing() {
        let mut b = PowerButton::new();
        b.ignore_until_release();
        b.update(0, false);
        assert_eq!(press(&mut b, 100, 200).len(), 1);
    }

    #[test]
    fn two_presses_in_a_row_report_two_events() {
        let mut b = PowerButton::new();
        let mut all = press(&mut b, 0, 150);
        all.extend(press(&mut b, 600, 150));
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn time_wrap_around_does_not_break_the_hold_time() {
        let mut b = PowerButton::new();
        let ev = press(&mut b, u32::MAX - 1000, 3500);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].1, PowerEvent::Long);
    }
}
