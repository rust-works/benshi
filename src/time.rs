//! Timestamp forms used in `sync` metadata sidecars and by date arguments.
//!
//! A sidecar outlives the binary that wrote it, so the written form is pinned:
//! the fraction has 0, 3, 6 or 9 digits, whichever is the fewest that hold the
//! value. These are the same bytes `omni-dev transcript youtube sync` writes, so
//! an existing output directory carries over.

use jiff::fmt::temporal::DateTimePrinter;
use jiff::tz::Offset;
use jiff::Timestamp;

/// `ts` as RFC 3339 in UTC with `Z`, and 0, 3, 6 or 9 fraction digits:
/// `2026-10-07T12:00:00.123450Z`.
#[must_use]
pub fn rfc3339(ts: Timestamp) -> String {
    let nanos = ts.subsec_nanosecond().rem_euclid(1_000_000_000);
    let precision = if nanos == 0 {
        0
    } else if nanos % 1_000_000 == 0 {
        3
    } else if nanos % 1_000 == 0 {
        6
    } else {
        9
    };
    DateTimePrinter::new()
        .precision(Some(precision))
        .timestamp_to_string(&ts)
}

/// Parses a `YYYY-MM-DD` date as the instant of its midnight in UTC.
///
/// # Errors
///
/// When `s` is not such a date.
pub fn parse_date_as_utc_midnight(s: &str) -> Result<Timestamp, jiff::Error> {
    let date = jiff::civil::Date::strptime("%Y-%m-%d", s)?;
    Offset::UTC.to_timestamp(date.to_datetime(jiff::civil::Time::midnight()))
}

/// `#[serde(with = "crate::time::serde_rfc3339")]` for a [`Timestamp`] field.
pub mod serde_rfc3339 {
    use jiff::Timestamp;
    use serde::{Deserialize, Deserializer, Serializer};

    /// Writes `ts` as [`rfc3339`](super::rfc3339).
    ///
    /// # Errors
    ///
    /// Only the serializer's own errors.
    pub fn serialize<S: Serializer>(ts: &Timestamp, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&super::rfc3339(*ts))
    }

    /// Reads an RFC 3339 timestamp with an offset (`Z` or numeric).
    ///
    /// # Errors
    ///
    /// When the value is not such a string.
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Timestamp, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Shared cases pinning how a timestamp field serializes.
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
pub(crate) mod test_forms {
    use std::fmt::Debug;
    use std::str::FromStr;

    use serde::de::DeserializeOwned;
    use serde::Serialize;
    use serde_json::Value;

    /// `(input, serialized)` pairs for a UTC timestamp field.
    pub(crate) const UTC: &[(&str, &str)] = &[
        ("2026-10-07T12:00:00Z", "2026-10-07T12:00:00Z"),
        ("2026-10-07T12:00:00.5Z", "2026-10-07T12:00:00.500Z"),
        ("2026-10-07T12:00:00.123Z", "2026-10-07T12:00:00.123Z"),
        ("2026-10-07T12:00:00.12345Z", "2026-10-07T12:00:00.123450Z"),
        ("2026-10-07T12:00:00.123456Z", "2026-10-07T12:00:00.123456Z"),
        (
            "2026-10-07T12:00:00.1234567Z",
            "2026-10-07T12:00:00.123456700Z",
        ),
        ("2026-10-07T22:30:00+10:30", "2026-10-07T12:00:00Z"),
        ("2026-10-07T07:00:00.25-05:00", "2026-10-07T12:00:00.250Z"),
    ];

    /// Parses `s` into whatever timestamp type the caller's field has.
    pub(crate) fn parse<T>(s: &str) -> T
    where
        T: FromStr,
        T::Err: Debug,
    {
        s.parse().unwrap_or_else(|e| panic!("parse {s:?}: {e:?}"))
    }

    /// For each of [`UTC`], writes the input at JSON `pointer` of `template`,
    /// round-trips it through `T` and asserts the expected form comes back.
    pub(crate) fn assert_round_trips<T: Serialize + DeserializeOwned>(
        template: &Value,
        pointer: &str,
    ) {
        for (input, expected) in UTC {
            let mut value = template.clone();
            *value.pointer_mut(pointer).unwrap() = Value::String((*input).to_string());
            let parsed: T = serde_json::from_value(value).unwrap();
            let json = serde_json::to_value(&parsed).unwrap();
            assert_eq!(
                json.pointer(pointer).and_then(Value::as_str),
                Some(*expected),
                "{pointer} for input {input:?}"
            );
        }
    }
}
