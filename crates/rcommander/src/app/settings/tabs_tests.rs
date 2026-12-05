use super::*;
use rc_engine::settings::{TEXT_SHAPING_KEY, TEXT_WEIGHT_KEY, setting};

#[test]
fn text_appearance_choices_are_visible_only_on_the_fonts_tab() {
    for key in [TEXT_WEIGHT_KEY, TEXT_SHAPING_KEY] {
        let spec = setting(key).expect("registered setting");
        assert_eq!(spec.page, rc_engine::settings::SettingPage::Appearance);
        assert!(here(key));
        assert!(shows(Some(Tab::Fonts), spec));
        assert!(!shows(Some(Tab::Window), spec));
        assert!(!shows(Some(Tab::Lists), spec));
        assert!(!spec.restart);
        let SettingKind::Choice { choices, .. } = spec.kind else {
            panic!("choice");
        };
        for choice in choices {
            assert!(spec.check(&serde_json::json!(choice.value)).is_ok());
            assert_ne!(crate::i18n::lookup(choice.label), choice.label);
        }
        assert!(spec.check(&serde_json::json!("invalid")).is_err());
    }
}
