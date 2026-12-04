use super::{NetworkPath, drive_letter, network_path};

#[test]
fn a_share_on_another_machine_is_a_network_path_in_every_spelling() {
    let share = |text: &str| Some(NetworkPath::Share(text.to_owned()));
    let cases: &[(&str, Option<NetworkPath>)] = &[
        (r"\\attacker\share", share(r"\\attacker\share")),
        (r"\\attacker\share\deep\x", share(r"\\attacker\share")),
        ("//attacker/share/x", share(r"\\attacker\share")),
        (r"/\\attacker\share", share(r"\\attacker\share")),
        (r"\\\attacker\share", share(r"\\attacker\share")),
        (r"\\?\UNC\attacker\share\x", share(r"\\attacker\share")),
        (r"\\.\unc\attacker\share", share(r"\\attacker\share")),
        (
            r"\\attacker@SSL@443\DavWWWRoot",
            share(r"\\attacker@SSL@443\DavWWWRoot"),
        ),
        (r"\\attacker", Some(NetworkPath::Other)),
        (r"\\attacker\", Some(NetworkPath::Other)),
        (r"\\.\pipe\x", Some(NetworkPath::Other)),
        (
            r"\\?\GLOBALROOT\Device\Mup\attacker\share",
            Some(NetworkPath::Other),
        ),
        (r"\??\UNC\attacker\share", Some(NetworkPath::Other)),
    ];
    for (text, expected) in cases {
        assert_eq!(network_path(text), *expected, "{text}");
    }
}

#[test]
fn a_relative_path_and_a_unix_path_stay_on_this_machine() {
    for text in [
        r"C:\Users\x",
        "C:/Users/x",
        "/C:/Users/x",
        "C:",
        r"\\?\C:\long\path",
        r"\\.\D:\x",
        r"\Windows",
        "relative\\dir",
        "..",
        "/home/x",
        "/Volumes/NAS/media",
        "",
    ] {
        assert_eq!(network_path(text), None, "{text}");
    }
}

#[test]
fn a_drive_letter_is_a_letter_and_a_colon_whatever_follows() {
    assert_eq!(drive_letter("C:"), Some('C'));
    assert_eq!(drive_letter(r"C:\"), Some('C'));
    assert_eq!(drive_letter("c:/x"), Some('c'));
    assert_eq!(drive_letter("D:name"), Some('D'));
    for text in [
        "c",
        "",
        ":",
        "1:",
        "/C:",
        r"\\server\share",
        "C;x",
        "\u{e9}:",
    ] {
        assert_eq!(drive_letter(text), None, "{text:?}");
    }
}

/// The same rules over any input (RC-110-70): the examples above are the spellings people use,
/// these hold for every name a strategy can make.
mod props {
    use super::{NetworkPath, network_path};
    use proptest::prelude::*;

    proptest! {
        /// Whatever the text, a share is named `\\server\share` with both parts, and `/` reads
        /// as `\`.
        #[test]
        fn a_share_always_has_a_server_and_a_name(text in any::<String>()) {
            let found = network_path(&text);
            prop_assert_eq!(&found, &network_path(&text.replace('/', "\\")));
            if let Some(NetworkPath::Share(share)) = found {
                let rest = share.strip_prefix(r"\\").expect("a UNC form");
                let parts: Vec<&str> = rest.split('\\').collect();
                prop_assert_eq!(parts.len(), 2, "{}", share);
                prop_assert!(parts.iter().all(|part| !part.is_empty()), "{}", share);
            }
        }
    }
}
