use super::*;

fn names(order: NameOrder, numbers: bool) -> Names {
    Names::resolve(order, &VfsPath::local("/tmp"), numbers)
}

fn sorted<'a>(values: &[&'a str], order: NameOrder, numbers: bool) -> Vec<&'a str> {
    let mut result = values.to_vec();
    result.sort_by(|a, b| compare_names(a, b, names(order, numbers)).then_with(|| a.cmp(b)));
    result
}

#[test]
fn punctuation_groups_rc_folders_without_changing_legacy_order() {
    let input = ["rcommander", "rc-vfs", "rc-engine", "rc-ops", "rc-cert"];
    assert_eq!(
        sorted(&input, NameOrder::WithPunctuation, true),
        ["rc-cert", "rc-engine", "rc-ops", "rc-vfs", "rcommander"]
    );
    assert_eq!(
        sorted(&input, NameOrder::Windows, true),
        ["rc-cert", "rc-engine", "rcommander", "rc-ops", "rc-vfs"]
    );
    for (a, b) in [("a-b", "aa"), ("a'b", "aa"), ("a-\u{F6}", "aa")] {
        assert_eq!(
            compare_names(a, b, names(NameOrder::WithPunctuation, true)),
            Ordering::Less
        );
        assert_eq!(compare_names(a, b, Names::WINDOWS), Ordering::Greater);
    }
}

#[test]
fn punctuation_retains_case_accent_and_german_folding() {
    let order = names(NameOrder::WithPunctuation, true);
    assert_eq!(compare_names("Apple", "apple", order), Ordering::Equal);
    for (a, b) in [
        ("\u{E4}pfel", "zebra"),
        ("\u{FC}ber", "vogel"),
        ("stra\u{DF}e", "strassez"),
    ] {
        assert_eq!(compare_names(a, b, order), Ordering::Less);
    }
    assert_eq!(compare_names("apfel", "\u{E4}pfel", order), Ordering::Less);
}

#[test]
fn ascii_fast_path_agrees_with_unicode_word_passes() {
    for punctuation in [false, true] {
        for numbers in [false, true] {
            for a in [
                "",
                "rc-ops",
                "rcommander",
                "a'b",
                "ab",
                "a b",
                "a_b",
                "a.b",
                "A",
                "a",
                "a2",
                "a10",
                "a002",
                "-",
                "'",
                "0",
            ] {
                for b in [
                    "", "rc-vfs", "rcops", "a'b", "ab", "a b", "a_b", "a.b", "A", "a", "a2", "a10",
                    "a002", "-", "'", "00",
                ] {
                    assert_eq!(
                        ascii::compare(a, b, numbers, punctuation),
                        Some(word_order(a, b, numbers, punctuation)),
                        "{a:?} {b:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn alphabetical_groups_case_variants_at_their_turkish_letter_positions() {
    let lower = [
        "a", "b", "c", "\u{E7}", "d", "e", "f", "g", "\u{11F}", "h", "\u{131}", "i", "j", "k", "l",
        "m", "n", "o", "\u{F6}", "p", "q", "r", "s", "\u{15F}", "t", "u", "\u{FC}", "v", "w", "x",
        "y", "z",
    ];
    let upper = [
        "A", "B", "C", "\u{C7}", "D", "E", "F", "G", "\u{11E}", "H", "I", "\u{130}", "J", "K", "L",
        "M", "N", "O", "\u{D6}", "P", "Q", "R", "S", "\u{15E}", "T", "U", "\u{DC}", "V", "W", "X",
        "Y", "Z",
    ];
    let expected: Vec<_> = upper
        .into_iter()
        .zip(lower)
        .flat_map(|(a, b)| [a, b])
        .collect();
    let mut input = expected.clone();
    input.reverse();
    assert_eq!(sorted(&input, NameOrder::Alphabetical, true), expected);
    assert_eq!(
        sorted(
            &["zebra", "\u{E7}ilek", "cilek", "\u{15F}eker"],
            NameOrder::Alphabetical,
            true
        ),
        ["cilek", "\u{E7}ilek", "\u{15F}eker", "zebra"]
    );
    assert_eq!(
        sorted(&["a", "Z", "A", "z"], NameOrder::Alphabetical, true),
        ["A", "a", "Z", "z"]
    );
}

#[test]
fn alphabetical_sorts_mixed_case_names_by_the_whole_name_before_case() {
    let order = names(NameOrder::Alphabetical, true);
    let input = [
        "\u{130}dENEME46 cover (5).mp3",
        "jdENEME46 cover (5).mp3",
        "aDENEME46 cover (1).mp3",
        "\u{131}DENEME46 cover (5).mp3",
        "hDENEME46 cover (5).mp3",
        "IdENEME46 cover (5).mp3",
        "idENEME46 cover (5).mp3",
    ];
    assert_eq!(
        sorted(&input, NameOrder::Alphabetical, true),
        [
            "aDENEME46 cover (1).mp3",
            "hDENEME46 cover (5).mp3",
            "IdENEME46 cover (5).mp3",
            "\u{131}DENEME46 cover (5).mp3",
            "\u{130}dENEME46 cover (5).mp3",
            "idENEME46 cover (5).mp3",
            "jdENEME46 cover (5).mp3",
        ]
    );
    for (a, b) in [
        ("apple", "Apricot"),
        ("izmir", "Jale"),
        ("Isparta", "izmir"),
        ("a2", "A10"),
    ] {
        assert_eq!(compare_names(a, b, order), Ordering::Less);
    }
    assert_eq!(compare_names("Apple", "apple", order), Ordering::Less);
    assert_eq!(compare_names("\u{130}zmir", "izmir", order), Ordering::Less);
    assert_eq!(
        compare_names("Isparta", "\u{131}sparta", order),
        Ordering::Less
    );
    assert_eq!(compare_names("a002B", "A2b", order), Ordering::Greater);
    assert_eq!(
        compare_names("a10", "A2", names(NameOrder::Alphabetical, false)),
        Ordering::Less
    );
}

#[test]
fn normalized_turkish_names_and_long_numbers_compare_consistently() {
    let order = names(NameOrder::Alphabetical, true);
    for (a, b) in [
        ("\u{E7}", "c\u{327}"),
        ("\u{11F}", "g\u{306}"),
        ("\u{130}", "I\u{307}"),
        ("\u{F6}", "o\u{308}"),
        ("\u{15F}", "s\u{327}"),
        ("\u{FC}", "u\u{308}"),
    ] {
        assert_eq!(compare_names(a, b, order), Ordering::Equal);
        assert_eq!(
            compare_names(&format!("{a}2"), &format!("{b}10"), order),
            Ordering::Less
        );
    }
    assert_eq!(
        compare_names("\u{E7}0002", "\u{E7}2", order),
        Ordering::Equal
    );
    assert_eq!(
        compare_names("\u{E7}0a", "\u{E7}00b", order),
        Ordering::Less
    );
    assert_eq!(
        compare_names(
            "\u{E7}999999999999999999999999",
            "\u{E7}1000000000000000000000000",
            order
        ),
        Ordering::Less
    );
}

#[test]
fn numbers_switch_and_byte_order_remain_independent() {
    for order in [
        NameOrder::Windows,
        NameOrder::WithPunctuation,
        NameOrder::Alphabetical,
        NameOrder::Linux,
    ] {
        assert_eq!(
            compare_names("file2", "file10", names(order, true)),
            Ordering::Less
        );
        assert_eq!(
            compare_names("file2", "file10", names(order, false)),
            Ordering::Greater
        );
    }
    assert_eq!(
        sorted(&["z", "\u{E7}", "c"], NameOrder::Linux, false),
        ["c", "z", "\u{E7}"]
    );
    assert_eq!(names(NameOrder::ByTarget, true).order, NameOrder::Linux);
}

#[test]
fn schema_default_and_stored_modes_agree() {
    use crate::settings::{SettingKind, SettingPage, setting};
    let spec = setting("sort.names").unwrap();
    let SettingKind::Choice { choices, default } = spec.kind else {
        panic!("choice");
    };
    assert_eq!(spec.page, SettingPage::Folders);
    assert!(!spec.restart);
    assert_eq!(default, "with_punctuation");
    assert_eq!(NameOrder::from_setting(default), NameOrder::default());
    assert_eq!(NameOrder::from_setting(""), NameOrder::default());
    assert_eq!(NameOrder::from_setting("invalid"), NameOrder::default());
    for (key, order) in [
        ("windows", NameOrder::Windows),
        ("linux", NameOrder::Linux),
        ("by_target", NameOrder::ByTarget),
        ("with_punctuation", NameOrder::WithPunctuation),
        ("alphabetical", NameOrder::Alphabetical),
    ] {
        assert!(choices.iter().any(|choice| choice.value == key));
        assert_eq!(NameOrder::from_setting(key), order);
    }
}
