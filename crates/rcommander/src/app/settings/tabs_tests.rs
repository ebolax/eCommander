use super::*;
use rc_engine::settings::{
    ROW_HEIGHT_PADDING_KEY, SETTINGS, SettingPage, TEXT_SHAPING_KEY, TEXT_WEIGHT_KEY, VIEWER_KEY,
    setting,
};

#[test]
fn rclone_path_and_exclusions_are_visible_together_on_programs_after_rar() {
    use rc_engine::settings::{
        RAR_COMMAND_KEY, RCLONE_CLEAN_METADATA_KEY, RCLONE_COMMAND_KEY, RCLONE_EXCLUDES_KEY,
    };
    let programs: Vec<_> = SETTINGS
        .iter()
        .filter(|spec| spec.page == SettingPage::Programs)
        .collect();
    let rar = programs
        .iter()
        .position(|spec| spec.key == RAR_COMMAND_KEY)
        .unwrap();
    assert_eq!(programs[rar + 1].key, RCLONE_COMMAND_KEY);
    assert_eq!(programs[rar + 2].key, RCLONE_EXCLUDES_KEY);
    assert_eq!(programs[rar + 3].key, RCLONE_CLEAN_METADATA_KEY);
    assert!(matches!(
        programs[rar + 3].kind,
        SettingKind::Bool { default: false }
    ));
    for spec in &programs[rar + 1..=rar + 3] {
        assert!(here(spec.key) && shows(None, spec));
        assert!(!spec.restart);
        assert_ne!(crate::i18n::lookup(spec.label), spec.label);
        assert_ne!(crate::i18n::lookup(spec.help), spec.help);
    }
    assert!(matches!(programs[rar + 1].kind, SettingKind::Path { .. }));
    assert!(matches!(
        programs[rar + 2].kind,
        SettingKind::MaskLines { .. }
    ));
}

#[test]
fn size_format_has_three_radio_choices_immediately_after_datetime_on_columns() {
    use rc_engine::settings::{DATE_TIME_FORMAT_KEY, SIZE_FORMAT_KEY};
    let (_, keys) = APPEARANCE
        .iter()
        .find(|(tab, _)| *tab == Tab::Columns)
        .unwrap();
    let at = keys
        .iter()
        .position(|key| *key == DATE_TIME_FORMAT_KEY)
        .unwrap();
    assert_eq!(keys[at + 1], SIZE_FORMAT_KEY);
    let spec = setting(SIZE_FORMAT_KEY).unwrap();
    assert!(here(spec.key) && shows(Some(Tab::Columns), spec));
    assert!(!shows(Some(Tab::Lists), spec));
    assert!(!spec.restart);
    assert_eq!(spec.default_value(), serde_json::json!("binary"));
    let SettingKind::Choice { choices, .. } = spec.kind else {
        panic!("radio choices")
    };
    assert_eq!(
        choices
            .iter()
            .map(|choice| choice.value)
            .collect::<Vec<_>>(),
        ["binary", "decimal", "bytes"]
    );
    for choice in choices {
        assert!(spec.check(&serde_json::json!(choice.value)).is_ok());
        assert_ne!(crate::i18n::lookup(choice.label), choice.label);
    }
    assert!(spec.check(&serde_json::json!("invalid")).is_err());
    assert!(spec.check(&serde_json::json!(1024)).is_err());
}

#[test]
fn external_terminal_is_visible_on_terminal_and_uses_the_system_app_by_default() {
    use rc_engine::settings::{DEFAULT_EXTERNAL_TERMINAL, EXTERNAL_TERMINAL_KEY};
    let spec = setting(EXTERNAL_TERMINAL_KEY).unwrap();
    assert_eq!(spec.page, SettingPage::Terminal);
    assert!(here(spec.key) && shows(None, spec));
    assert!(!spec.restart);
    assert!(spec.protected);
    assert_eq!(
        spec.default_value(),
        serde_json::json!(DEFAULT_EXTERNAL_TERMINAL)
    );
}

#[test]
fn escape_deselection_is_no_longer_a_folder_setting() {
    assert!(setting("selection.escape_deselects_all").is_none());
}

#[test]
fn only_the_external_viewer_setting_remains() {
    assert!(!SETTINGS.iter().any(|spec| spec.key.starts_with("viewer.")));
    assert_eq!(setting(VIEWER_KEY).unwrap().page, SettingPage::Programs);
}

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

#[test]
fn row_height_padding_is_on_the_lists_tab() {
    let key = ROW_HEIGHT_PADDING_KEY;
    let spec = setting(key).expect("registered setting");
    assert_eq!(spec.page, rc_engine::settings::SettingPage::Appearance);
    assert!(here(key));
    assert!(shows(Some(Tab::Lists), spec));
    assert!(!shows(Some(Tab::Fonts), spec));
    assert!(!shows(Some(Tab::Window), spec));
    assert!(!spec.restart);
    let SettingKind::Int { min, max, default } = spec.kind else {
        panic!("int");
    };
    assert_eq!(min, -8);
    assert_eq!(max, 24);
    assert_eq!(default, 0);
    assert!(spec.check(&serde_json::json!(0)).is_ok());
    assert!(spec.check(&serde_json::json!(-5)).is_ok());
    assert!(spec.check(&serde_json::json!(10)).is_ok());
    assert!(spec.check(&serde_json::json!(24)).is_ok());
    assert!(spec.check(&serde_json::json!(-9)).is_err());
    assert!(spec.check(&serde_json::json!(25)).is_err());
}

#[tokio::test]
async fn window_language_defaults_to_english_and_persists_for_next_start() {
    use crate::app::harness::{Harness, tree};
    use rc_engine::settings::{LANGUAGE_KEY, stored_setting};
    use serde_json::json;

    let spec = setting(LANGUAGE_KEY).unwrap();
    assert!(spec.restart && shows(Some(Tab::Window), spec));
    assert_eq!(spec.page, SettingPage::Appearance);
    assert!(spec.check(&json!("auto")).is_err());
    let SettingKind::Choice { choices, .. } = spec.kind else {
        panic!("expected a language picker");
    };
    let codes: Vec<_> = choices.iter().map(|option| option.value).collect();
    assert_eq!(codes, ["en", "de", "es", "fr", "tr"]);

    let db = rc_db::Db::open_in_memory().await.unwrap();
    let root = tree(&[]);
    let harness = Harness::on_db(root.path(), db.clone()).await;
    assert_eq!(stored_setting(&db, LANGUAGE_KEY).await, Some(json!("en")));
    for code in codes {
        harness
            .app
            .engine()
            .dispatch(rc_engine::Command::SetSetting {
                key: LANGUAGE_KEY.into(),
                value: json!(code),
            })
            .await
            .unwrap();
        assert_eq!(stored_setting(&db, LANGUAGE_KEY).await, Some(json!(code)));
    }
}

#[tokio::test]
async fn drive_switch_choice_is_editable_on_folders_and_saved_without_restart() {
    use crate::app::settings::{
        draft::{Draft, Field, Loaded},
        save,
    };
    use rc_engine::settings::{DRIVE_SWITCH_KEY, stored_setting};
    use serde_json::json;

    let spec = setting(DRIVE_SWITCH_KEY).unwrap();
    assert_eq!(spec.page, SettingPage::Folders);
    assert!(here(spec.key) && shows(None, spec) && !spec.restart);
    let SettingKind::Choice { choices, .. } = spec.kind else {
        panic!("expected a drive destination picker");
    };
    let values: Vec<_> = choices.iter().map(|choice| choice.value).collect();
    assert_eq!(values, ["last_visited", "other_panel", "root"]);

    let db = rc_db::Db::open_in_memory().await.unwrap();
    let root = tempfile::tempdir().unwrap();
    let engine = rc_engine::Engine::headless(rc_vfs::VfsPath::local(root.path()))
        .await
        .unwrap();
    assert!(engine.attach_db(db.clone()));
    let rc_engine::Outcome::Settings { settings: values } = engine
        .dispatch(rc_engine::Command::GetSettings { key: None })
        .await
        .unwrap()
    else {
        panic!("missing settings");
    };
    let mut draft = Draft::new(Loaded {
        values,
        retention: vec![],
        shells: vec![],
        workspaces: vec![],
        fonts: vec![],
    });
    assert_eq!(
        draft.field(spec.key),
        Some(&Field::Text("last_visited".into()))
    );
    draft.edit(spec.key, Field::Text("root".into()));
    let changes = draft.changes().unwrap();
    assert_eq!(changes.settings, [(spec.key, json!("root"))]);
    assert_eq!(save::store(engine, db.clone(), changes).await.error, None);
    assert_eq!(stored_setting(&db, spec.key).await, Some(json!("root")));
}
