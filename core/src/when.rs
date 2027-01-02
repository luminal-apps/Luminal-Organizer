//! The date and time of a task: what the clock on the wall shows, without a time zone.
use crate::Label;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

/// Always a date that exists. Stored as `2027-01-07T14:00`, which is also how Java's `LocalDateTime` writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DateTime {
    pub(crate) year: u16,
    pub(crate) month: u8,
    pub(crate) day: u8,
    pub(crate) hour: u8,
    pub(crate) minute: u8,
}

/// Days of the 400 years after which the calendar repeats.
const ERA: i64 = 146_097;
const DAY: i64 = 24 * 60;
/// The minutes from the start of the year 0 to the end of the year 9999.
const MINUTES: i64 = 25 * ERA * DAY;

impl DateTime {
    /// Minutes since the start of the year 0. The calendar part is Howard Hinnant's `days_from_civil`, whose years
    /// begin in March, so that the leap day comes last.
    fn to_minutes(self) -> i64 {
        let (month, day) = (i64::from(self.month), i64::from(self.day));
        let year = i64::from(self.year) - i64::from(month <= 2);
        let era = year.div_euclid(400);
        let in_era = year.rem_euclid(400);
        let in_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
        // The year 0 begins 60 days before its 1 March.
        let days = era * ERA + in_era * 365 + in_era / 4 - in_era / 100 + in_year + 60;
        days * DAY + i64::from(self.hour) * 60 + i64::from(self.minute)
    }

    /// The opposite of `to_minutes` (`civil_from_days`).
    fn from_minutes(minutes: i64) -> DateTime {
        let (days, rest) = (minutes.div_euclid(DAY) - 60, minutes.rem_euclid(DAY));
        let (era, in_era) = (days.div_euclid(ERA), days.rem_euclid(ERA));
        let year = (in_era - in_era / 1460 + in_era / 36_524 - in_era / (ERA - 1)) / 365;
        let in_year = in_era - (365 * year + year / 4 - year / 100);
        let month = (5 * in_year + 2) / 153;
        let day = in_year - (153 * month + 2) / 5 + 1;
        let month = (month + 2) % 12 + 1;
        DateTime {
            year: (era * 400 + year + i64::from(month <= 2)) as u16,
            month: month as u8,
            day: day as u8,
            hour: (rest / 60) as u8,
            minute: (rest % 60) as u8,
        }
    }

    /// So many minutes later, or earlier if negative. It stops at the years 0 and 9999.
    pub fn plus_minutes(self, minutes: i64) -> DateTime {
        DateTime::from_minutes(self.to_minutes().saturating_add(minutes).clamp(0, MINUTES - 1))
    }

    /// Whether both are on the same day.
    pub fn same_day(self, other: DateTime) -> bool {
        (self.year, self.month, self.day) == (other.year, other.month, other.day)
    }

    /// The colour that marks a date near the present: green in the 20 hours before it, orange in the 12 hours after it,
    /// and red from then on. Takes what the clock showed 12 hours ago, shows now, and will show in 20 hours.
    pub fn nearness(self, half_day_ago: DateTime, now: DateTime, in_20_hours: DateTime) -> Option<Label> {
        if self <= half_day_ago {
            Some(Label::Red)
        } else if self <= now {
            Some(Label::Orange)
        } else if self <= in_20_hours {
            Some(Label::Green)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotADateTime;

impl fmt::Display for NotADateTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("not a date and time like 2027-01-07T14:00")
    }
}

impl FromStr for DateTime {
    type Err = NotADateTime;

    /// Takes a space in place of the `T` too.
    fn from_str(s: &str) -> Result<Self, NotADateTime> {
        let b = s.as_bytes();
        let shape = b.len() == 16
            && b.iter().enumerate().all(|(i, c)| match i {
                4 | 7 => *c == b'-',
                10 => matches!(c, b'T' | b' '),
                13 => *c == b':',
                _ => c.is_ascii_digit(),
            });
        if !shape {
            return Err(NotADateTime);
        }
        let number = |from: usize, to: usize| b[from..to].iter().fold(0, |n, c| n * 10 + u16::from(c - b'0'));
        let two = |from: usize| number(from, from + 2) as u8;
        let when = DateTime { year: number(0, 4), month: two(5), day: two(8), hour: two(11), minute: two(14) };
        let leap = when.year.is_multiple_of(4) && (!when.year.is_multiple_of(100) || when.year.is_multiple_of(400));
        let days = match when.month {
            2 if leap => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            1..=12 => 31,
            _ => return Err(NotADateTime),
        };
        if (1..=days).contains(&when.day) && when.hour < 24 && when.minute < 60 { Ok(when) } else { Err(NotADateTime) }
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let DateTime { year, month, day, hour, minute } = self;
        write!(f, "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}")
    }
}

impl TryFrom<String> for DateTime {
    type Error = NotADateTime;
    fn try_from(s: String) -> Result<Self, NotADateTime> {
        s.parse()
    }
}

impl From<DateTime> for String {
    fn from(when: DateTime) -> String {
        when.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_near_the_present_and_in_the_past_get_a_colour() {
        let at = |s: &str| s.parse::<DateTime>().unwrap();
        let (ago, now, ahead) = (at("2026-12-31T21:30"), at("2027-01-01T09:30"), at("2027-01-02T05:30"));
        for (when, color) in [
            ("2027-01-02T05:31", None),
            ("2027-01-02T05:30", Some(Label::Green)),
            ("2027-01-01T09:31", Some(Label::Green)),
            ("2027-01-01T09:30", Some(Label::Orange)),
            ("2026-12-31T21:31", Some(Label::Orange)),
            ("2026-12-31T21:30", Some(Label::Red)),
            ("2025-06-01T23:00", Some(Label::Red)),
            ("2028-01-01T00:00", None),
        ] {
            assert_eq!(at(when).nearness(ago, now, ahead), color, "{when}");
        }
    }

    #[test]
    fn minutes_are_added_across_days_and_years() {
        for (from, minutes, to) in [
            ("2026-12-31T23:30", 30, "2027-01-01T00:00"),
            ("2027-01-01T00:10", -30, "2026-12-31T23:40"),
            ("2028-02-28T20:00", 420, "2028-02-29T03:00"),
            ("2027-02-28T20:00", 420, "2027-03-01T03:00"),
            ("2100-03-01T00:00", -1, "2100-02-28T23:59"),
            ("0000-01-01T00:05", -30, "0000-01-01T00:00"),
            ("9999-12-31T23:55", 30, "9999-12-31T23:59"),
        ] {
            assert_eq!(from.parse::<DateTime>().unwrap().plus_minutes(minutes).to_string(), to, "{from} {minutes}");
        }
        // Every day of the calendar once: each is real, and the next one is later.
        let mut last = DateTime::from_minutes(0);
        for day in 1..25 * ERA {
            let next = DateTime::from_minutes(day * DAY);
            assert!(next > last && next.to_minutes() == day * DAY, "{next}");
            last = next;
        }
        assert_eq!(last.to_string(), "9999-12-31T00:00");
    }

    #[test]
    fn only_dates_that_exist_are_read() {
        for s in ["2027-01-07T14:00", "2028-02-29T00:00", "2000-02-29T23:59"] {
            assert_eq!(s.parse::<DateTime>().unwrap().to_string(), s);
        }
        assert_eq!("2027-01-07 14:00".parse::<DateTime>(), "2027-01-07T14:00".parse());
        for s in [
            "",
            "2027-01-07",
            "2027-02-29T10:00",
            "2100-02-29T10:00",
            "2027-04-31T10:00",
            "2027-13-01T10:00",
            "2027-00-01T10:00",
            "2027-01-00T10:00",
            "2027-01-07T24:00",
            "2027-01-07T10:60",
            "2027-01-07T10:00:00",
            "2027-01-07Tяя:0",
        ] {
            assert_eq!(s.parse::<DateTime>(), Err(NotADateTime), "{s}");
        }
    }
}
