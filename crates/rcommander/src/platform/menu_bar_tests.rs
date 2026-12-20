use super::entry_text;

#[test]
fn menu_shortcuts_are_visible_without_literal_tabs() {
    assert_eq!(entry_text("Copy\u{2026}\tF5"), "Copy\u{2026} (F5)");
    assert_eq!(
        entry_text("Find files\u{2026}\t⌥F7"),
        "Find files\u{2026} (⌥F7)"
    );
    assert_eq!(entry_text("Show &Hidden\t⇧⌘H"), "Show &Hidden (⇧⌘H)");
    assert_eq!(entry_text("Pack Here\u{2026}"), "Pack Here\u{2026}");
    assert_eq!(entry_text("Pack Here\u{2026}\t"), "Pack Here\u{2026}");
}
