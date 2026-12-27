//! The clock, injected so tests can fix it (see AGENTS.md for everything
//! tests fake). It gives today's date for Done dates and "this week", and
//! the time for naming kept conflict copies.

use jiff::civil::{Date, DateTime};

pub trait Clock: Send + Sync + std::fmt::Debug {
    fn today(&self) -> Date;
    /// The local date and time now.
    fn now(&self) -> DateTime;
}

/// The computer's clock, in its local time zone.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Date {
        jiff::ZonedDateTime::now().date()
    }

    fn now(&self) -> DateTime {
        jiff::ZonedDateTime::now().datetime()
    }
}

/// A clock stopped at the start of one day.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Date);

impl Clock for FixedClock {
    fn today(&self) -> Date {
        self.0
    }

    fn now(&self) -> DateTime {
        self.0.to_datetime(jiff::civil::Time::midnight())
    }
}

/// The clock `slate mcp` uses: fixed to `SLATE_TODAY` (`YYYY-MM-DD`) when
/// that is set, for tests; otherwise the system clock.
pub fn from_env() -> Result<std::sync::Arc<dyn Clock>, String> {
    match std::env::var("SLATE_TODAY") {
        Ok(day) => day
            .parse()
            .map(|d| std::sync::Arc::new(FixedClock(d)) as std::sync::Arc<dyn Clock>)
            .map_err(|_| format!("SLATE_TODAY `{day}` isn't a date; use YYYY-MM-DD")),
        Err(_) => Ok(std::sync::Arc::new(SystemClock)),
    }
}

/// The calendar day in `tz` of `time` (seconds since the epoch).
pub(crate) fn date_of(time: i64, tz: &jiff::tz::TimeZone) -> Option<Date> {
    Some(
        tz.to_datetime(jiff::Timestamp::from_second(time).ok()?)
            .date(),
    )
}
