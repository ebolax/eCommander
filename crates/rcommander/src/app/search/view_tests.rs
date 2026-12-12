use super::feed_label;
use rc_engine::Keymap;

#[test]
fn feed_button_shows_the_active_mac_shortcut_only_when_assigned() {
    let mut map = Keymap::standard();
    assert_eq!(feed_label(&map), "Feed to listbox");
    map.assign("Meta+Shift+F12".parse().unwrap(), "files.feed_to_list")
        .unwrap();
    assert_eq!(feed_label(&map), "Feed to listbox (⇧⌘F12)");
}
