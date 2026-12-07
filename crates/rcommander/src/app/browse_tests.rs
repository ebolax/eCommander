use super::*;

#[test]
fn application_picker_fills_the_setting_and_cancel_changes_nothing() {
    use rc_engine::settings::{EDITOR_KEY, EXTERNAL_TERMINAL_KEY, VIEWER_KEY, setting};
    for key in [EXTERNAL_TERMINAL_KEY, VIEWER_KEY, EDITOR_KEY] {
        let spec = setting(key).unwrap();
        let field = PathField::Setting(spec);
        assert!(is_application(field));
        assert!(button(field, "", true).is_some());
        assert!(chosen(field, None).is_none());
        assert!(
            matches!(chosen(field, Some(PathBuf::from("/Applications/My Tools/Custom.app"))),
            Some(Message::Settings(SettingsMessage::Edit(picked_key, path)))
            if picked_key == key && path == "/Applications/My Tools/Custom.app")
        );
    }
    assert!(!is_application(PathField::ChecksumTarget));
}
