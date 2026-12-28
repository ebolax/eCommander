use super::*;

#[test]
fn each_language_has_a_catalogue_and_falls_back_to_english() {
    assert_eq!(resolve(None, "settings.title"), Some("Settings"));
    assert_eq!(
        resolve(Some(&Language::load("unknown")), "settings.title"),
        Some("Settings")
    );
    for code in ["en", "de", "es", "fr", "tr"] {
        let mut language = Language::load(code);
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("locales/{code}.json"));
        let expected: Catalogue = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        for (key, value) in &expected {
            assert_eq!(
                resolve(Some(&language), key),
                Some(value.as_str()),
                "{code}: {key}"
            );
        }
        language.words.remove("settings.title");
        assert_eq!(resolve(Some(&language), "settings.title"), Some("Settings"));
        assert_eq!(resolve(Some(&language), "missing"), None);
    }
}

#[test]
fn french_zero_uses_singular_and_fallback_uses_english_rules() {
    let key = "props.files_and_folders.files";
    let mut language = Language::load("fr");
    let form = |lang: &Language, n| plural_in(key, Some(n), Some(lang)).unwrap().to_owned();
    assert_eq!(form(&language, 0), form(&language, 1));
    assert_ne!(form(&language, 1), form(&language, 2));
    language.words.clear();
    assert_eq!(form(&language, 0), "{count} files");
    assert_eq!(form(&language, 1), "{count} file");
}
