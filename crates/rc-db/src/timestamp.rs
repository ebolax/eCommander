//! The time a row is stamped with, as the text the SQLite columns held.
//!
//! Every stored time is UTC in the shape `strftime('%Y-%m-%dT%H:%M:%fZ')` wrote - `jiff` rather
//! than `chrono` (RC-110-36), with the fraction kept at the three digits the old column gave, so a
//! value that crossed over from the database reads the same as one written here. A time is stored
//! as text because the files are meant to be read by a person, and because the retention sweep
//! compares them as text, which sorts the same way as the instants.

use jiff::Timestamp;

/// Now, as `2026-12-03T09:30:00.000Z`.
#[must_use]
pub fn now_iso8601() -> String {
    // jiff prints a `Timestamp` with its `Z`; the precision gives the three fraction digits the
    // old column always wrote, so a read of two rows' times orders them as their instants are.
    format!("{:.3}", Timestamp::now())
}

/// `days` before now, in the same shape: the limit the retention sweep compares a stored time
/// against, which is why it is text and not an instant.
#[must_use]
pub fn days_ago(days: u32) -> String {
    let span = jiff::SignedDuration::from_secs(i64::from(days).saturating_mul(86_400));
    let then = Timestamp::now()
        .checked_sub(span)
        .unwrap_or_else(|_| Timestamp::now());
    format!("{:.3}", then)
}

#[cfg(test)]
#[path = "timestamp_tests.rs"]
mod tests;
