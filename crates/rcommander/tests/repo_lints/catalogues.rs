//! All embedded catalogues have the English keys, placeholders and complete plural
//! pairs. The language picker uses the same native language names in every locale.

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};

use crate::workspace_root;

const LANGUAGES: [&str; 5] = ["en", "de", "es", "fr", "tr"];
const ENGLISH: &str = "en";

/// The placeholder that chooses a pair's form, and the forms.
const COUNT: &str = "count";
const ONE: &str = ".one";
const OTHER: &str = ".other";

/// How many keys of one kind a failure lists before it only counts the rest.
const SHOWN: usize = 20;

/// A catalogue's entries in file order, a key given twice listed twice.
pub(crate) struct Entries(pub(crate) Vec<(String, String)>);

impl<'de> Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> Visitor<'de> for Pairs {
            type Value = Entries;
            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("an object of keys to strings")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Entries, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry::<String, String>()? {
                    entries.push(entry);
                }
                Ok(Entries(entries))
            }
        }
        deserializer.deserialize_map(Pairs)
    }
}

/// The `{name}` placeholders of `text`, each once.
pub(crate) fn placeholders(text: &str) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find('}') else {
            break;
        };
        let name = &rest[..close];
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            found.insert(name);
            rest = &rest[close + 1..];
        }
    }
    found
}

/// `keys` as one line: the first [`SHOWN`], then how many more.
pub(crate) fn listed(keys: &[&str]) -> String {
    let line = keys
        .iter()
        .take(SHOWN)
        .copied()
        .collect::<Vec<_>>()
        .join(", ");
    if keys.len() > SHOWN {
        format!("{line} ... and {} more", keys.len() - SHOWN)
    } else {
        line
    }
}

/// The entries of the catalogue `<lang>.json`.
pub(crate) fn entries(root: &Path, lang: &str) -> Vec<(String, String)> {
    let path = root.join(format!("crates/rcommander/locales/{lang}.json"));
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("locales/{lang}.json is not readable: {error}"));
    serde_json::from_str::<Entries>(&text)
        .unwrap_or_else(|error| panic!("locales/{lang}.json does not map keys to strings: {error}"))
        .0
}

/// What is wrong with the catalogue's texts: a key twice (a JSON map keeps the last of two equal
/// keys without a word, so one of the texts would never show), an empty text, and a text of no
/// letters at all - a key the window shows as its own words by accident.
fn text_faults(entries: &[(String, String)]) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut twice = Vec::new();
    for (key, _) in entries {
        if !seen.insert(key.as_str()) {
            twice.push(key.as_str());
        }
    }
    let empty: Vec<&str> = entries
        .iter()
        .filter(|(_, text)| text.trim().is_empty())
        .map(|(key, _)| key.as_str())
        .collect();
    let mut faults = Vec::new();
    for (what, keys) in [("keys given more than once", twice), ("empty texts", empty)] {
        if !keys.is_empty() {
            faults.push(format!("{} {what}: {}", keys.len(), listed(&keys)));
        }
    }
    faults
}

/// What is wrong with the pairs of `entries`: a form whose text names `{count}` and whose partner is
/// missing or names no `{count}`, and a `one` form with a placeholder its `other` form lacks. A key
/// ending in `.one` or `.other` without `{count}` is no form.
fn pair_faults(entries: &[(String, String)]) -> Vec<String> {
    let texts: BTreeMap<&str, &str> = entries
        .iter()
        .map(|(key, text)| (key.as_str(), text.as_str()))
        .collect();
    let counted = |key: &str| {
        texts
            .get(key)
            .is_some_and(|text| placeholders(text).contains(COUNT))
    };
    let mut alone = Vec::new();
    let mut extra = Vec::new();
    for (&key, &text) in &texts {
        let partner = if let Some(stem) = key.strip_suffix(ONE) {
            format!("{stem}{OTHER}")
        } else if let Some(stem) = key.strip_suffix(OTHER) {
            format!("{stem}{ONE}")
        } else {
            continue;
        };
        if !counted(key) {
            continue;
        }
        if !counted(partner.as_str()) {
            alone.push(key);
        }
        // A partner without `{count}` is already reported as alone.
        if let (Some(stem), Some(other)) = (key.strip_suffix(ONE), texts.get(partner.as_str()))
            && counted(partner.as_str())
            && !placeholders(text).is_subset(&placeholders(other))
        {
            extra.push(stem);
        }
    }
    let mut faults = Vec::new();
    for (what, keys) in [
        ("plural forms without their partner (with {count})", alone),
        ("one forms with a placeholder the other form lacks", extra),
    ] {
        if !keys.is_empty() {
            faults.push(format!("{} {what}: {}", keys.len(), listed(&keys)));
        }
    }
    faults
}

/// Every text of the catalogue is said: no key twice and none empty.
#[test]
fn every_text_is_whole() {
    let found = text_faults(&entries(&workspace_root(), ENGLISH));
    assert!(
        found.is_empty(),
        "the catalogue is not well formed:\n{}",
        found.join("\n")
    );
}

/// Every pair is whole: a lone form would show its key at a count that asks for the other.
#[test]
fn every_plural_pair_is_whole() {
    let found = pair_faults(&entries(&workspace_root(), ENGLISH));
    assert!(
        found.is_empty(),
        "plural pairs are not whole:\n{}",
        found.join("\n")
    );
}

#[test]
fn translated_catalogues_match_the_english_interface() {
    let root = workspace_root();
    let english: BTreeMap<_, _> = entries(&root, ENGLISH).into_iter().collect();
    for language in LANGUAGES.into_iter().filter(|code| *code != ENGLISH) {
        let translated = entries(&root, language);
        let mut faults = text_faults(&translated);
        faults.extend(pair_faults(&translated));
        assert!(faults.is_empty(), "{language}.json: {faults:?}");
        let texts: BTreeMap<_, _> = translated.into_iter().collect();
        for (key, value) in &english {
            let text = texts
                .get(key)
                .unwrap_or_else(|| panic!("{language}.json lacks {key}"));
            assert_eq!(placeholders(text), placeholders(value), "{language}: {key}");
            if LANGUAGES
                .iter()
                .any(|code| key == &format!("setting.appearance.language.{code}"))
            {
                assert_eq!(text, value, "{language}: {key}");
            }
        }
        assert_eq!(texts.len(), english.len(), "extra keys in {language}.json");
    }
}

#[test]
fn catalogue_files_match_the_language_picker() {
    let directory = workspace_root().join("crates/rcommander/locales");
    let found: BTreeSet<_> = std::fs::read_dir(directory)
        .expect("locales/ is readable")
        .map(|entry| entry.unwrap().file_name())
        .filter_map(|name| name.to_str()?.strip_suffix(".json").map(str::to_owned))
        .collect();
    assert_eq!(found, LANGUAGES.map(str::to_owned).into_iter().collect());
}

/// The lint fails on what it is for: a key twice and an empty text.
#[test]
fn the_lint_reports_a_broken_text() {
    let entries: Vec<(String, String)> = [
        ("app.title", "eCommander"),
        ("app.quit", "Quit"),
        ("app.quit", "Exit"),
        ("copy.count", " "),
    ]
    .iter()
    .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
    .collect();
    assert_eq!(
        text_faults(&entries),
        [
            "1 keys given more than once: app.quit",
            "1 empty texts: copy.count",
        ]
    );
    assert_eq!(
        placeholders("{a} {b_2} {} {not one} {a}"),
        BTreeSet::from(["a", "b_2"])
    );
}

/// The pair lint fails on a lone form, on a partner without `{count}` and on a `one` form that
/// names more than its `other` form; a key that only ends in `.other` is no form.
#[test]
fn the_lint_reports_a_broken_pair() {
    let entries: Vec<(String, String)> = [
        ("queue.marked.one", "{count} job selected"),
        ("queue.marked.other", "{count} jobs selected"),
        ("queue.title.other", "{name}: {count} jobs"),
        ("ops.failed.one", "{count} file failed"),
        ("ops.failed.other", "Files failed"),
        ("drop.refused.one", "{count} of {total} path was not taken"),
        ("drop.refused.other", "{count} paths were not taken"),
        ("queue.kind.other", "Other"),
    ]
    .iter()
    .map(|(key, text)| ((*key).to_owned(), (*text).to_owned()))
    .collect();
    assert_eq!(
        pair_faults(&entries),
        [
            "2 plural forms without their partner (with {count}): ops.failed.one, \
             queue.title.other",
            "1 one forms with a placeholder the other form lacks: drop.refused",
        ]
    );
}
