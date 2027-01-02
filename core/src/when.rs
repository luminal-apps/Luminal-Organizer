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

impl DateTime {
    /// The colour that marks a date in the past: red from 12 hours on, orange before. Takes what the clock shows now,
    /// and what it showed 12 hours ago.
    pub fn overdue(self, now: DateTime, half_day_ago: DateTime) -> Option<Label> {
        if self <= half_day_ago {
            Some(Label::Red)
        } else if self <= now {
            Some(Label::Orange)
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
    fn dates_in_the_past_get_a_colour() {
        let at = |s: &str| s.parse::<DateTime>().unwrap();
        let (now, ago) = (at("2027-01-01T09:30"), at("2026-12-31T21:30"));
        for (when, color) in [
            ("2027-01-01T09:31", None),
            ("2027-01-01T09:30", Some(Label::Orange)),
            ("2026-12-31T21:31", Some(Label::Orange)),
            ("2026-12-31T21:30", Some(Label::Red)),
            ("2025-06-01T23:00", Some(Label::Red)),
            ("2028-01-01T00:00", None),
        ] {
            assert_eq!(at(when).overdue(now, ago), color, "{when}");
        }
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
