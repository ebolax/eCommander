//! The shape of a stored time: what a row's `saved_at` and the sweep's comparisons rely on.

use super::{days_ago, now_iso8601};

#[test]
fn a_time_is_utc_with_three_fraction_digits() {
    let text = now_iso8601();
    assert!(text.ends_with('Z'), "{text}");
    let fraction = text
        .split(['.', 'Z'])
        .nth(1)
        .expect("a fraction before the Z");
    assert_eq!(fraction.len(), 3, "{text}");
    assert_eq!(
        text.split('T').next().expect("a date and a time").len(),
        10,
        "{text}"
    );
}

#[test]
fn a_later_now_reads_after_an_earlier_one() {
    let first = now_iso8601();
    std::thread::sleep(std::time::Duration::from_millis(3));
    assert!(now_iso8601().as_str() > first.as_str());
}

/// The sweep's cutoff: `days` before now, in the shape the stored times have, so a comparison of
/// the two texts orders them as their instants - as `strftime('%Y-%m-%dT%H:%M:%fZ','now','-N days')`
/// did while the retained tables were in the database.
#[test]
fn days_ago_is_older_text_of_the_same_shape() {
    let now = now_iso8601();
    let yesterday = days_ago(1);
    let year = days_ago(365);
    assert_eq!(yesterday.len(), now.len(), "{yesterday} vs {now}");
    assert!(yesterday.ends_with('Z'), "{yesterday}");
    assert!(yesterday < now, "{yesterday} is before {now}");
    assert!(year < yesterday, "{year} is before {yesterday}");
    assert_eq!(days_ago(0).len(), now.len());
}
