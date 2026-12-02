//! Whether the user is away from Solar, for the Team screen's summary on
//! return (cadrage §2, §6): the app in the background, no input, or the Mac
//! asleep, for at least `AWAY_AFTER`. Clock in ms since the epoch, passed in so
//! tests can drive it.

/// How long away counts as an absence worth a summary (cadrage: 20 min,
/// hypothesis to confirm by testing).
pub(crate) const AWAY_AFTER: u64 = 20 * 60_000;
/// How often the app checks, while it runs.
pub(crate) const TICK: u64 = 60_000;
/// A check this late means the Mac slept in between.
const SLEPT_AFTER: u64 = 3 * TICK;

#[derive(Debug)]
pub(crate) struct Presence {
    away_since: Option<u64>,
    last_input: u64,
    last_tick: u64,
    /// `AWAY_AFTER`, or `SOLAR_AWAY_AFTER_SECS` for testing the summary
    /// without waiting 20 minutes.
    away_after: u64,
}

/// The absence threshold in effect (see `Presence::away_after`).
pub(crate) fn away_after() -> u64 {
    std::env::var("SOLAR_AWAY_AFTER_SECS")
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|s| *s > 0)
        .map_or(AWAY_AFTER, |s| s * 1000)
}

/// How often to check: every minute, or faster under a short threshold.
pub(crate) fn tick_every() -> u64 {
    TICK.min(away_after() / 4).max(1000)
}

impl Presence {
    pub(crate) fn new(now: u64) -> Self {
        Self {
            away_since: None,
            last_input: now,
            last_tick: now,
            away_after: AWAY_AFTER,
        }
    }
    /// The threshold from the environment (`away_after`), for the app.
    pub(crate) fn from_env(now: u64) -> Self {
        Self {
            away_after: away_after(),
            ..Self::new(now)
        }
    }
    /// The window came to the front (`active`) or went to the background.
    /// Coming back may end an absence: `Some((since, until))`.
    pub(crate) fn activated(&mut self, active: bool, now: u64) -> Option<(u64, u64)> {
        if active {
            self.last_input = now;
            self.back(now)
        } else {
            self.away_since.get_or_insert(now);
            None
        }
    }
    /// A key, click or pointer move in the window.
    pub(crate) fn input(&mut self, now: u64) -> Option<(u64, u64)> {
        self.last_input = now;
        self.back(now)
    }
    /// The periodic check: notices sleep and input idle long enough, whether
    /// the window is in front or not.
    pub(crate) fn tick(&mut self, now: u64) {
        if now.saturating_sub(self.last_tick) > SLEPT_AFTER {
            let slept = self.last_tick;
            let since = self.away_since.map_or(slept, |since| since.min(slept));
            self.away_since = Some(since);
        }
        self.last_tick = now;
        if self.away_since.is_none() && now.saturating_sub(self.last_input) >= self.away_after {
            self.away_since = Some(self.last_input);
        }
    }
    #[cfg(test)]
    pub(crate) fn away(&self) -> bool {
        self.away_since.is_some()
    }
    fn back(&mut self, now: u64) -> Option<(u64, u64)> {
        let since = self.away_since.take()?;
        (now.saturating_sub(since) >= self.away_after).then_some((since, now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: u64 = 60_000;

    #[test]
    fn the_background_for_twenty_minutes_is_an_absence() {
        let mut p = Presence::new(0);
        p.activated(false, MIN);
        assert_eq!(p.activated(true, 5 * MIN), None, "5 min is no absence");
        p.activated(false, 10 * MIN);
        assert!(p.away());
        assert_eq!(p.activated(true, 31 * MIN), Some((10 * MIN, 31 * MIN)));
        assert!(!p.away());
    }

    #[test]
    fn no_input_for_twenty_minutes_is_an_absence_that_the_next_input_ends() {
        let mut p = Presence::new(0);
        for minute in 1..=19 {
            p.tick(minute * MIN);
        }
        assert!(!p.away());
        p.tick(20 * MIN);
        assert!(p.away());
        assert_eq!(p.input(45 * MIN), Some((0, 45 * MIN)));
        assert_eq!(p.input(46 * MIN), None);
    }

    #[test]
    fn a_late_check_means_the_mac_slept() {
        let mut p = Presence::new(0);
        for minute in 1..=10 {
            p.input(minute * MIN);
            p.tick(minute * MIN);
        }
        assert!(!p.away());
        // The next check comes 2 h later: asleep since the last one.
        p.tick(130 * MIN);
        assert!(p.away());
        assert_eq!(p.input(131 * MIN), Some((10 * MIN, 131 * MIN)));
    }
}
