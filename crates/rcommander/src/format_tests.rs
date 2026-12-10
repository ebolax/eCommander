use super::*;

#[test]
fn size_formats_preserve_binary_rounding_and_use_decimal_thresholds_with_requested_labels() {
    for (bytes, binary, decimal) in [
        (0, "0 B", "0 B"),
        (999, "999 B", "999 B"),
        (1000, "1000 B", "1.0 KiB"),
        (1023, "1023 B", "1.0 KiB"),
        (1024, "1.0 KiB", "1.0 KiB"),
        (10_000, "9.8 KiB", "10 KiB"),
        (1_000_000, "977 KiB", "1.0 MiB"),
        (1_000_000_000, "954 MiB", "1.0 GiB"),
        (1_000_000_000_000, "931 GiB", "1.0 TiB"),
        (1_099_511_627_776, "1.0 TiB", "1.1 TiB"),
    ] {
        assert_eq!(size_in(bytes, SizeFormat::Binary), binary, "{bytes}");
        assert_eq!(size_in(bytes, SizeFormat::Decimal), decimal, "{bytes}");
        assert_eq!(
            size(bytes),
            binary,
            "other UI surfaces retain their original format"
        );
    }
}

#[test]
fn byte_sizes_use_dotted_groups_without_units_and_keep_full_integer_precision() {
    for (bytes, expected) in [
        (0, "0"),
        (596, "596"),
        (999, "999"),
        (1000, "1.000"),
        (10_000, "10.000"),
        (1_000_000, "1.000.000"),
        (4_194_304_000, "4.194.304.000"),
        (3_611_074_560, "3.611.074.560"),
        (9_007_199_254_740_993, "9.007.199.254.740.993"),
        (u64::MAX, "18.446.744.073.709.551.615"),
    ] {
        assert_eq!(size_in(bytes, SizeFormat::Bytes), expected);
    }
    assert_eq!(count(4_194_304_000), "4,194,304,000");
    for setting in ["", "binary", "invalid"] {
        assert_eq!(SizeFormat::from_setting(setting), SizeFormat::Binary);
    }
}
