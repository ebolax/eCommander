use super::*;
use serde_json::json;

#[test]
fn documented_datetime_patterns_format_the_requested_local_timestamp() {
    let sample = "2026-12-08T18:55:12Z"
        .parse::<jiff::Timestamp>()
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::fixed(
            jiff::tz::Offset::from_hours(3).unwrap(),
        ));
    for (pattern, expected) in [
        (DEFAULT_DATE_TIME_FORMAT, "2026-12-08 21:55:12"),
        ("%d.%m.%Y %H:%M", "08.12.2026 21:55"),
        ("%m/%d/%Y %I:%M:%S %p", "12/08/2026 09:55:12 PM"),
        ("%a, %d %b %Y", "Tue, 08 Dec 2026"),
        ("%F %T %:z", "2026-12-08 21:55:12 +03:00"),
        ("%y %A %B %z %%", "26 Tuesday December +0300 %"),
    ] {
        assert!(DATE_TIME_FORMAT.check(&json!(pattern)).is_ok(), "{pattern}");
        assert_eq!(
            jiff::fmt::strtime::format(pattern, &sample).unwrap(),
            expected
        );
    }
    assert_eq!(
        DATE_TIME_FORMAT.default_value(),
        json!(DEFAULT_DATE_TIME_FORMAT)
    );
    for invalid in ["", " ", "%", "%J", "%n", "%t", "%Y\n%m", "%Y\t%d"] {
        assert!(
            DATE_TIME_FORMAT.check(&json!(invalid)).is_err(),
            "{invalid:?}"
        );
    }
    assert!(DATE_TIME_FORMAT.check(&json!(false)).is_err());
    assert!(DATE_TIME_FORMAT.check(&json!("x".repeat(257))).is_err());
}

#[tokio::test]
async fn datetime_format_persists_and_invalid_stored_values_fall_back() {
    use crate::settings::stored_setting;
    let db = rc_db::Db::open_in_memory().await.unwrap();
    assert_eq!(
        stored_setting(&db, DATE_TIME_FORMAT_KEY).await,
        Some(json!(DEFAULT_DATE_TIME_FORMAT))
    );
    db.set(DATE_TIME_FORMAT_KEY, "%d.%m.%Y %T").await.unwrap();
    assert_eq!(
        stored_setting(&db, DATE_TIME_FORMAT_KEY).await,
        Some(json!("%d.%m.%Y %T"))
    );
    db.set(DATE_TIME_FORMAT_KEY, "%J").await.unwrap();
    assert_eq!(
        stored_setting(&db, DATE_TIME_FORMAT_KEY).await,
        Some(json!(DEFAULT_DATE_TIME_FORMAT))
    );
}
