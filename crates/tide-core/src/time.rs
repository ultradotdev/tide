//! RFC 3339 timestamps in the exact form Tide has always stored them.
//!
//! Query history, secrets and query results store times as RFC 3339 text,
//! and query history sorts that text directly. These helpers keep the form
//! chrono's `to_rfc3339` wrote: a `+00:00`-style offset (never `Z`), and
//! fractional seconds left out when zero, otherwise 3, 6 or 9 digits.

use jiff::Timestamp;
use jiff::tz::Offset;

/// The current time in UTC, for example `2026-12-01T01:02:03.123456+00:00`.
#[must_use]
pub fn now_rfc3339() -> String {
    rfc3339(Timestamp::now(), Offset::UTC)
}

/// The time `millis` milliseconds after the Unix epoch, in UTC.
#[must_use]
pub fn epoch_millis_rfc3339(millis: i64) -> Option<String> {
    Timestamp::from_millisecond(millis)
        .ok()
        .map(|time| rfc3339(time, Offset::UTC))
}

/// Parses an RFC 3339 timestamp, which must carry an offset or `Z`.
#[must_use]
pub fn parse_rfc3339(value: &str) -> Option<Timestamp> {
    value.parse().ok()
}

/// Rewrites an RFC 3339 timestamp in the stored form, keeping its offset.
#[must_use]
pub fn normalize_rfc3339(value: &str) -> Option<String> {
    let pieces = jiff::fmt::temporal::Pieces::parse(value).ok()?;
    let offset = pieces.offset()?.to_numeric_offset();
    let time = parse_rfc3339(value)?;
    Some(rfc3339(time, offset))
}

/// Formats `time` at `offset` the way chrono's `to_rfc3339` did.
#[must_use]
pub fn rfc3339(time: Timestamp, offset: Offset) -> String {
    let local = offset.to_datetime(time);
    let mut text = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        local.year(),
        local.month(),
        local.day(),
        local.hour(),
        local.minute(),
        local.second(),
    );
    let nanos = local.subsec_nanosecond();
    if nanos != 0 {
        if nanos % 1_000_000 == 0 {
            text.push_str(&format!(".{:03}", nanos / 1_000_000));
        } else if nanos % 1_000 == 0 {
            text.push_str(&format!(".{:06}", nanos / 1_000));
        } else {
            text.push_str(&format!(".{nanos:09}"));
        }
    }
    let seconds = offset.seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.unsigned_abs() / 60;
    text.push_str(&format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60));
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_like_chrono() {
        let at = |nanos: i64| {
            Timestamp::from_nanosecond(1_764_550_923_000_000_000 + i128::from(nanos)).unwrap()
        };
        assert_eq!(rfc3339(at(0), Offset::UTC), "2025-12-01T01:02:03+00:00");
        assert_eq!(
            rfc3339(at(120_000_000), Offset::UTC),
            "2025-12-01T01:02:03.120+00:00"
        );
        assert_eq!(
            rfc3339(at(123_456_000), Offset::UTC),
            "2025-12-01T01:02:03.123456+00:00"
        );
        assert_eq!(
            rfc3339(at(123_456_789), Offset::UTC),
            "2025-12-01T01:02:03.123456789+00:00"
        );
        let india = Offset::from_seconds(5 * 3600 + 30 * 60).unwrap();
        assert_eq!(rfc3339(at(0), india), "2025-12-01T06:32:03+05:30");
        let west = Offset::from_seconds(-8 * 3600).unwrap();
        assert_eq!(rfc3339(at(0), west), "2025-11-30T17:02:03-08:00");
    }

    #[test]
    fn epoch_millis_and_normalizing_keep_the_stored_form() {
        assert_eq!(
            epoch_millis_rfc3339(1_764_550_923_500).as_deref(),
            Some("2025-12-01T01:02:03.500+00:00")
        );
        assert_eq!(
            normalize_rfc3339("2026-01-01T11:00:00Z").as_deref(),
            Some("2026-01-01T11:00:00+00:00")
        );
        assert_eq!(
            normalize_rfc3339("2026-01-01T11:00:00.25-05:00").as_deref(),
            Some("2026-01-01T11:00:00.250-05:00")
        );
        assert_eq!(normalize_rfc3339("2026-01-01"), None);
        assert_eq!(normalize_rfc3339("not a time"), None);
    }

    #[test]
    fn parses_stored_and_zulu_forms_alike() {
        assert_eq!(
            parse_rfc3339("2026-01-01T11:00:00+00:00"),
            parse_rfc3339("2026-01-01T11:00:00Z")
        );
        assert!(parse_rfc3339("2026-01-01T11:00:00").is_none());
    }
}
