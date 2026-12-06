use super::Descriptions;

#[test]
fn existing_comments_keep_quoted_names_duplicates_and_multiline_text() {
    let comments = Descriptions::from_bytes(
        "\u{feff}\r\n\"two words.txt\" first\\nsecond\u{4}\u{c2}\r\nONE.txt original\r\none.txt duplicate\n\"unfinished\n"
            .as_bytes(),
    );
    assert_eq!(
        comments.get("TWO WORDS.TXT").as_deref(),
        Some("first\nsecond")
    );
    assert_eq!(comments.get("one.txt").as_deref(), Some("original"));
    assert_eq!(comments.entries().count(), 3);
    assert_eq!(comments.get("missing"), None);
}

#[test]
fn existing_comments_still_read_utf16_and_legacy_encoding() {
    let mut utf16 = vec![0xff, 0xfe];
    for unit in "file.txt café\r\n".encode_utf16() {
        utf16.extend_from_slice(&unit.to_le_bytes());
    }
    assert_eq!(
        Descriptions::from_bytes(&utf16).get("file.txt").as_deref(),
        Some("café")
    );
    assert_eq!(
        Descriptions::from_bytes(b"file.txt caf\xe9\r\n")
            .get("file.txt")
            .as_deref(),
        Some("café")
    );
}

#[test]
fn removed_comment_editor_cannot_be_invoked_or_restored_from_an_old_shortcut() {
    use crate::{Command, Keymap, Overrides, user_commands::tc_names};

    assert!(
        serde_json::from_value::<Command>(serde_json::json!({
            "command": "file.set_comment", "params": {"comment": "note"}
        }))
        .is_err()
    );
    assert!(tc_names::row_of("cm_editcomment").is_none());
    assert!(
        Keymap::standard()
            .holder(&"Ctrl+Z".parse().unwrap())
            .is_none()
    );
    let overrides = Overrides::parse("Meta+Shift+F12=file.set_comment").unwrap();
    let (map, stale) = Keymap::with_overrides(&overrides);
    assert_eq!(stale.len(), 1);
    assert!(map.holder(&"Meta+Shift+F12".parse().unwrap()).is_none());
}
