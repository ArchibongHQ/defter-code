//! Time helpers for the curator — Phase 2, DF-2.03.
//!
//! The store writes UTC RFC 3339 timestamps (`YYYY-MM-DDTHH:MM:SSZ`);
//! the curator compares them with plain integer arithmetic, no date
//! crate. A skill's age is whole days: 13 days 23 hours is 13 days
//! old, not stale at a 14-day threshold.

/// Parse a `YYYY-MM-DDTHH:MM:SSZ` timestamp to seconds since the
/// Unix epoch. Returns `None` on any shape it does not recognise
/// (wrong length, wrong separators, out-of-range fields).
#[must_use]
pub fn parse_rfc3339_to_secs(ts: &str) -> Option<i64> {
    let b = ts.as_bytes();
    if b.len() != 20
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'Z'
    {
        return None;
    }
    let num = |lo: usize, hi: usize| -> Option<i64> { ts.get(lo..hi)?.parse::<i64>().ok() };
    let year = num(0, 4)?;
    let month = num(5, 7)?;
    let day = num(8, 10)?;
    let hour = num(11, 13)?;
    let minute = num(14, 16)?;
    let second = num(17, 19)?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || hour > 23
        || minute > 59
        || second > 60
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + minute * 60 + second)
}

/// Days since the Unix epoch for a civil date (Howard Hinnant's
/// days-from-civil algorithm).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Whole days between two RFC 3339 timestamps (`later - earlier`),
/// or `None` when either timestamp does not parse. A negative result
/// means `later` is before `earlier`.
#[must_use]
pub fn days_between(earlier: &str, later: &str) -> Option<i64> {
    let a = parse_rfc3339_to_secs(earlier)?;
    let b = parse_rfc3339_to_secs(later)?;
    Some((b - a).div_euclid(86_400))
}

/// A `YYYY-MM-DD` frontmatter date as a midnight-UTC timestamp, or
/// `None` when the date does not parse.
#[must_use]
pub fn date_to_midnight_rfc3339(date: &str) -> Option<String> {
    let b = date.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let num = |lo: usize, hi: usize| -> Option<i64> { date.get(lo..hi)?.parse::<i64>().ok() };
    // The year must still be digits (the parse rejects anything
    // else); only month/day need range checks for a midnight stamp.
    num(0, 4)?;
    let month = num(5, 7)?;
    let day = num(8, 10)?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(format!("{date}T00:00:00Z"))
}

/// A filesystem-safe snapshot id for an RFC 3339 timestamp:
/// `2026-12-08T01-30-00Z` (colons become dashes).
#[must_use]
pub fn snapshot_id_for(now: &str) -> String {
    now.replace(':', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn epoch_parses_to_zero() {
        assert_eq!(parse_rfc3339_to_secs("1970-01-01T00:00:00Z"), Some(0));
    }

    #[test]
    fn known_date_parses() {
        // 2026-12-08T01:30:00Z == 1796693400 (verified with `date -u`).
        assert_eq!(
            parse_rfc3339_to_secs("2026-12-08T01:30:00Z"),
            Some(1_796_693_400)
        );
    }

    #[test]
    fn malformed_timestamps_return_none() {
        assert_eq!(parse_rfc3339_to_secs("2026-12-08"), None);
        assert_eq!(parse_rfc3339_to_secs("2026-13-08T00:00:00Z"), None);
        assert_eq!(parse_rfc3339_to_secs("2026-12-08 00:00:00Z"), None);
        assert_eq!(parse_rfc3339_to_secs(""), None);
    }

    #[test]
    fn days_between_counts_whole_days_only() {
        // 13 days 23 hours is 13 whole days — not stale at 14.
        assert_eq!(
            days_between("2026-11-24T02:00:00Z", "2026-12-08T01:00:00Z"),
            Some(13)
        );
        assert_eq!(
            days_between("2026-11-24T01:00:00Z", "2026-12-08T01:00:00Z"),
            Some(14)
        );
        assert_eq!(
            days_between("2026-11-08T01:00:00Z", "2026-12-08T01:00:00Z"),
            Some(30)
        );
        assert_eq!(
            days_between("2026-12-08T01:00:00Z", "2026-11-24T01:00:00Z"),
            Some(-14)
        );
        assert_eq!(days_between("bogus", "2026-12-08T01:00:00Z"), None);
    }

    #[test]
    fn frontmatter_date_becomes_midnight() {
        assert_eq!(
            date_to_midnight_rfc3339("2026-11-24"),
            Some("2026-11-24T00:00:00Z".to_string())
        );
        assert_eq!(date_to_midnight_rfc3339("2026-13-01"), None);
        assert_eq!(date_to_midnight_rfc3339("2026-11-24T00:00:00Z"), None);
    }

    #[test]
    fn snapshot_id_has_no_colons() {
        assert_eq!(
            snapshot_id_for("2026-12-08T01:30:00Z"),
            "2026-12-08T01-30-00Z"
        );
    }
}
