// SPDX-License-Identifier: GPL-3.0-only

//! Pure UTC clock formatting for the productivity widgets.
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

pub(crate) fn parts(timestamp: u64) -> (u64, u64, u64) {
    let seconds = timestamp % DAY;
    (seconds / HOUR, (seconds % HOUR) / MINUTE, seconds % MINUTE)
}

fn clock_at(timestamp: u64, offset_hours: i64) -> String {
    let shifted = ((timestamp % DAY) as i64 + offset_hours * HOUR as i64)
        .rem_euclid(DAY as i64) as u64;
    format!("{:02}:{:02}", shifted / HOUR, (shifted % HOUR) / MINUTE)
}

fn civil_date(timestamp: u64) -> (i64, i64, i64) {
    let days = (timestamp / DAY) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

pub(crate) fn date(timestamp: u64) -> String {
    let (year, month, day) = civil_date(timestamp);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Current US Eastern rules (since 2007): March's second Sunday
/// at 07:00 UTC to November's first Sunday at 06:00 UTC.
/// This live clock does not attempt historical pre-2007 zone data.
fn eastern_offset(timestamp: u64) -> i64 {
    let (year, month, day) = civil_date(timestamp);
    if year < 2007 {
        return -5;
    }
    // Unix epoch was Thursday, with Sunday numbered zero.
    let weekday = (((timestamp / DAY) + 4) % 7) as i64;
    let first_weekday = (weekday - (day - 1)).rem_euclid(7);
    let first_sunday = 1 + (7 - first_weekday) % 7;
    let hour = (timestamp % DAY) / HOUR;
    let daylight = match month {
        3 => day > first_sunday + 7 || (day == first_sunday + 7 && hour >= 7),
        4..=10 => true,
        11 => day < first_sunday || (day == first_sunday && hour < 6),
        _ => false,
    };
    if daylight { -4 } else { -5 }
}

pub(crate) fn world_summary(timestamp: u64) -> String {
    format!(
        "UTC {} · Tokyo {} · New York {}",
        clock_at(timestamp, 0),
        clock_at(timestamp, 9),
        clock_at(timestamp, eastern_offset(timestamp)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_winter_clock_uses_whole_utc_timestamp() {
        assert_eq!(world_summary(1798808400), "UTC 13:00 · Tokyo 22:00 · New York 08:00");
    }

    #[test]
    fn summer_and_midnight_crossing() {
        assert_eq!(world_summary(1782909296), "UTC 12:34 · Tokyo 21:34 · New York 08:34");
        assert_eq!(world_summary(1782950340), "UTC 23:59 · Tokyo 08:59 · New York 19:59");
    }

    #[test]
    fn daylight_start_and_end_at_exact_utc_hour() {
        assert_eq!(world_summary(1772953140), "UTC 06:59 · Tokyo 15:59 · New York 01:59");
        assert_eq!(world_summary(1772953200), "UTC 07:00 · Tokyo 16:00 · New York 03:00");
        assert_eq!(world_summary(1793512740), "UTC 05:59 · Tokyo 14:59 · New York 01:59");
        assert_eq!(world_summary(1793512800), "UTC 06:00 · Tokyo 15:00 · New York 01:00");
    }

    #[test]
    fn calendar_and_clock_consume_same_snapshot() {
        assert_eq!(date(1798808400), "2027-01-01");
        assert_eq!(parts(1782909296), (12, 34, 56));
        assert_eq!(date(0), "1970-01-01");
        assert_eq!(parts(0), (0, 0, 0));
        assert_eq!(parts(u64::MAX), parts(u64::MAX % DAY));
    }
}
