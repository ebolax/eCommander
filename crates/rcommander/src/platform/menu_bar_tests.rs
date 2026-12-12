use super::entry_text;

#[test]
fn menu_shortcuts_are_visible_without_literal_tabs() {
    assert_eq!(entry_text("Copy...\tF5"), "Copy... (F5)");
    assert_eq!(entry_text("Find files...\t⌥F7"), "Find files... (⌥F7)");
    assert_eq!(entry_text("Show &Hidden\t⇧⌘H"), "Show &Hidden (⇧⌘H)");
    assert_eq!(entry_text("Pack Here..."), "Pack Here...");
    assert_eq!(entry_text("Pack Here...\t"), "Pack Here...");
}
