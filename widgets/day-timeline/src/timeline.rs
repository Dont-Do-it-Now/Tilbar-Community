// SPDX-License-Identifier: GPL-3.0-only

const DAY_SECONDS: u64 = 24 * 60 * 60;

/// A fixed offset, not a timezone database: no DST or local-zone provider.
pub(crate) fn timeline(timestamp: u64, offset: Option<&str>) -> (u64, String) {
    let minutes = offset
        .and_then(|value| value.trim().parse::<f64>().ok())
        .filter(|value| (-720.0..=840.0).contains(value) && value.fract() == 0.0)
        .map_or(0, |value| value as i64);
    let seconds = ((timestamp % DAY_SECONDS) as i64 + minutes * 60)
        .rem_euclid(DAY_SECONDS as i64) as u64;
    let label = if minutes == 0 {
        "UTC".to_owned()
    } else {
        let sign = if minutes < 0 { '-' } else { '+' };
        let absolute = minutes.unsigned_abs();
        format!("UTC{sign}{:02}:{:02}", absolute / 60, absolute % 60)
    };
    (seconds, label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_and_invalid_settings_preserve_utc() {
        for offset in [None, Some(""), Some("bad"), Some("NaN"), Some("Infinity"), Some("841"), Some("-721"), Some("0.5")] {
            assert_eq!(timeline(86_401, offset), (1, "UTC".to_owned()));
        }
    }

    #[test]
    fn positive_and_negative_offsets_cross_midnight() {
        assert_eq!(timeline(23 * 3600, Some("540")), (8 * 3600, "UTC+09:00".to_owned()));
        assert_eq!(timeline(60, Some("-210")), (20 * 3600 + 31 * 60, "UTC-03:30".to_owned()));
    }

    #[test]
    fn decimal_integral_values_fractional_zones_and_limits() {
        assert_eq!(timeline(0, Some("345.0")), (345 * 60, "UTC+05:45".to_owned()));
        assert_eq!(timeline(0, Some("-720")), (12 * 3600, "UTC-12:00".to_owned()));
        assert_eq!(timeline(0, Some("840")), (14 * 3600, "UTC+14:00".to_owned()));
        assert_eq!(timeline(u64::MAX, Some("540")), timeline(u64::MAX % DAY_SECONDS, Some("540")));
    }
}
