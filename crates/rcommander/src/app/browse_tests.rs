use super::*;

#[test]
fn terminal_app_picker_fills_the_setting_and_cancel_changes_nothing() {
    let spec = rc_engine::settings::setting(rc_engine::settings::EXTERNAL_TERMINAL_KEY).unwrap();
    let field = PathField::Setting(spec);
    assert!(is_terminal_app(field));
    assert!(button(field, "", true).is_some());
    assert!(!is_terminal_app(PathField::ChecksumTarget));
    assert!(chosen(field, None).is_none());
    assert!(
        matches!(chosen(field, Some(PathBuf::from("/Applications/Custom.app"))),
        Some(Message::Settings(SettingsMessage::Edit(key, path)))
        if key == spec.key && path == "/Applications/Custom.app")
    );
}
