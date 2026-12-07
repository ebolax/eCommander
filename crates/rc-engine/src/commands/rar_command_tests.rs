use super::*;
use crate::{
    settings::{SettingPage, setting},
    test_support::{headless_with_db, tree},
};
use rc_ops::PackFormat;

#[tokio::test]
async fn rar_command_is_an_optional_live_program_setting_and_never_a_shell_line() {
    let row = setting(RAR_COMMAND_KEY).unwrap();
    assert_eq!(row.page, SettingPage::Programs);
    assert!(!row.restart);
    assert!(row.protected);
    let root = tree(&[]);
    let engine = headless_with_db(root.path()).await;
    assert!(engine.rar_command(PackFormat::Zip).await.unwrap().is_none());
    assert_eq!(
        engine
            .rar_command(PackFormat::Rar)
            .await
            .unwrap_err()
            .code(),
        "rar_command_missing"
    );
    for path in ["/bin/echo", "/usr/bin/true"] {
        engine
            .set_protected_setting(RAR_COMMAND_KEY, &serde_json::json!(path))
            .await
            .unwrap();
        assert_eq!(
            engine.rar_command(PackFormat::Rar).await.unwrap(),
            Some(PathBuf::from(path))
        );
    }
    for path in ["/bin/echo --some-argument", "/not-an-installed-rar"] {
        engine
            .set_protected_setting(RAR_COMMAND_KEY, &serde_json::json!(path))
            .await
            .unwrap();
        assert_eq!(
            engine
                .rar_command(PackFormat::Rar)
                .await
                .unwrap_err()
                .code(),
            "rar_command_invalid"
        );
    }
    engine
        .set_protected_setting(RAR_COMMAND_KEY, &serde_json::json!(""))
        .await
        .unwrap();
    assert_eq!(
        engine
            .rar_command(PackFormat::Rar)
            .await
            .unwrap_err()
            .code(),
        "rar_command_missing"
    );
}
