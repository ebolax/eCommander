use super::*;
use rc_engine::settings::themes::FILE_EXTENSION;

#[tokio::test]
async fn exported_theme_round_trips_with_a_safe_suggested_stem() {
    let dir = tempfile::tempdir().unwrap();
    let mut theme = Theme {
        id: "custom".into(),
        name: "Dev/Test: Blue".into(),
        dark: true,
        accent: ThemeAccent::Colour("#123456".into()),
        tokens: BTreeMap::new(),
        builtin: false,
    };
    let stem = suggested_stem(&theme);
    assert_eq!(stem, "Dev-Test- Blue Dark");
    let path = dir.path().join(format!("{stem}.{FILE_EXTENSION}"));
    assert_eq!(path.file_name().unwrap(), "Dev-Test- Blue Dark.ectheme");
    write(path.clone(), exported(&theme)).await.unwrap();
    let imported = read(path).await.unwrap();
    assert_eq!(imported.name, theme.name);
    assert_eq!(imported.accent, theme.accent);
    assert!(imported.dark);
    theme.dark = false;
    theme.name = "Mac".into();
    assert_eq!(suggested_stem(&theme), "Mac Light");
}
