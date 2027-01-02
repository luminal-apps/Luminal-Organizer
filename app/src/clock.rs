//! What the clock on the wall shows, for comparing it with the dates of tasks.
use organizer_core::{DateTime, Label};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HOUR: u64 = 60 * 60;

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// The local date and time at this moment, in the phone's present time zone.
fn local(seconds: u64) -> Option<DateTime> {
    let time = libc::time_t::try_from(seconds).ok()?;
    // SAFETY: `tm` is plain data, for which zeros are valid, and both pointers live through the call.
    let tm = unsafe {
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&raw const time, &raw mut tm).is_null() {
            return None;
        }
        tm
    };
    let (year, month) = (tm.tm_year + 1900, tm.tm_mon + 1);
    format!("{year:04}-{month:02}-{:02}T{:02}:{:02}", tm.tm_mday, tm.tm_hour, tm.tm_min).parse().ok()
}

pub fn now() -> Option<DateTime> {
    local(since_epoch().as_secs())
}

/// The colour that marks a task's date now: see `DateTime::nearness`.
pub fn nearness(when: DateTime) -> Option<Label> {
    let now = since_epoch().as_secs();
    // Counting the hours before the conversion keeps them real hours when the clocks change.
    when.nearness(local(now.saturating_sub(12 * HOUR))?, local(now)?, local(now + 20 * HOUR)?)
}

/// How long the clock still shows the same minute.
pub fn until_next_minute() -> Duration {
    let now = since_epoch();
    Duration::from_secs(now.as_secs() / 60 * 60 + 60).saturating_sub(now)
}
