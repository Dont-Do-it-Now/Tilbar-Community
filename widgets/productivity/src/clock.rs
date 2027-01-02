// SPDX-License-Identifier: GPL-3.0-only

//! Pure UTC clock formatting for the productivity widgets.
const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

pub(crate) fn parts(timestamp: u64) -> (u64, u64, u64) {
    let seconds = timestamp % DAY;
    (seconds / HOUR, (seconds % HOUR) / MINUTE, seconds % MINUTE)
}

fn append_clock_at(output: &mut String, timestamp: u64, offset_hours: i64) {
    let shifted = ((timestamp % DAY) as i64 + offset_hours * HOUR as i64)
        .rem_euclid(DAY as i64) as u64;
    let hours = (shifted / HOUR) as u8;
    let minutes = ((shifted % HOUR) / MINUTE) as u8;
    // Values are constrained to two decimal digits by the day/hour modulo.
    output.push(char::from(b'0' + hours / 10));
    output.push(char::from(b'0' + hours % 10));
    output.push(':');
    output.push(char::from(b'0' + minutes / 10));
    output.push(char::from(b'0' + minutes % 10));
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
    // All zone values are five ASCII bytes, so the full label can be
    // constructed in one allocation without per-zone formatted strings.
    let mut output = String::with_capacity("UTC 00:00 · Tokyo 00:00 · New York 00:00".len());
    output.push_str("UTC ");
    append_clock_at(&mut output, timestamp, 0);
    output.push_str(" · Tokyo ");
    append_clock_at(&mut output, timestamp, 9);
    output.push_str(" · New York ");
    append_clock_at(&mut output, timestamp, eastern_offset(timestamp));
    output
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
    fn summary_matches_previous_format_across_full_timestamp_range() {
        fn previous_at(timestamp: u64, offset_hours: i64) -> String {
            let shifted = ((timestamp % DAY) as i64 + offset_hours * HOUR as i64)
                .rem_euclid(DAY as i64) as u64;
            format!("{:02}:{:02}", shifted / HOUR, (shifted % HOUR) / MINUTE)
        }
        let mut seed = 20270102u64;
        for timestamp in [0, 59, 60, 86_399, 86_400, u64::MAX]
            .into_iter()
            .chain((0..20_000).map(|_| {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                seed
            }))
        {
            let expected = format!("UTC {} · Tokyo {} · New York {}",
                previous_at(timestamp, 0), previous_at(timestamp, 9),
                previous_at(timestamp, eastern_offset(timestamp)));
            assert_eq!(world_summary(timestamp), expected);
        }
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
