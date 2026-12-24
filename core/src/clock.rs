//! The clock, injected so tests can fix it (see AGENTS.md for everything
//! tests fake). It gives today's date for Done dates and "this week".

use jiff::civil::Date;

pub trait Clock: Send + Sync + std::fmt::Debug {
    fn today(&self) -> Date;
}

/// The computer's clock, in its local time zone.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> Date {
        jiff::ZonedDateTime::now().date()
    }
}

/// A clock stopped on one day.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub Date);

impl Clock for FixedClock {
    fn today(&self) -> Date {
        self.0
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
