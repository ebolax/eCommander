//! The UI reads one catalogue for the lifetime of the application. Native menus and
//! dialog labels can retain their original strings, so a saved change takes effect
//! on the next launch. Before settings are available, lookups use English.

use std::{collections::HashMap, sync::OnceLock};

pub mod counted;

#[cfg(test)]
#[path = "i18n_tests.rs"]
mod tests;

type Catalogue = HashMap<String, String>;

struct Language {
    words: Catalogue,
    french: bool,
}

static ACTIVE: OnceLock<Language> = OnceLock::new();

fn english() -> &'static Catalogue {
    static ENGLISH: OnceLock<Catalogue> = OnceLock::new();
    ENGLISH.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/en.json")).unwrap_or_default()
    })
}

impl Language {
    fn load(code: &str) -> Self {
        let source = match code {
            "de" => include_str!("../locales/de.json"),
            "es" => include_str!("../locales/es.json"),
            "fr" => include_str!("../locales/fr.json"),
            "tr" => include_str!("../locales/tr.json"),
            _ => {
                return Self {
                    words: Catalogue::new(),
                    french: false,
                };
            }
        };
        Self {
            words: serde_json::from_str(source).unwrap_or_default(),
            french: code == "fr",
        }
    }
}

pub(crate) fn initialize(code: Option<&str>) {
    ACTIVE.get_or_init(|| Language::load(code.unwrap_or("en")));
}

fn translated<'a>(words: &'a Catalogue, key: &str) -> Option<&'a str> {
    words
        .get(key)
        .filter(|text| !text.is_empty())
        .map(String::as_str)
}

fn resolve<'a>(language: Option<&'a Language>, key: &str) -> Option<&'a str> {
    language
        .and_then(|lang| translated(&lang.words, key))
        .or_else(|| translated(english(), key))
}

fn find(key: &str) -> Option<&'static str> {
    resolve(ACTIVE.get(), key)
}

/// The string `key`, or the key itself where the catalogue has none.
pub fn lookup(key: &'static str) -> &'static str {
    find(key).unwrap_or(key)
}

/// The placeholder whose value chooses a pair's form.
const COUNT: &str = "count";

/// The number a `count` value reads as: its digits, whatever separates their groups
/// (`crate::format::count` puts a comma between them); `None` without a digit.
fn number(value: &str) -> Option<u64> {
    let digits: String = value.chars().filter(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// French uses the singular at zero as well. A fallback must use the English rule.
fn plural_in<'a>(key: &str, count: Option<u64>, language: Option<&'a Language>) -> Option<&'a str> {
    let form = |french: bool| {
        let suffix = if count == Some(1) || (french && count == Some(0)) {
            "one"
        } else {
            "other"
        };
        format!("{key}.{suffix}")
    };
    language
        .and_then(|lang| translated(&lang.words, &form(lang.french)))
        .or_else(|| translated(english(), &form(false)))
}

/// The string `key` with its `{placeholders}` filled from `values`; with a `count` among them and a
/// pair under `key`, the pair's form for that count.
pub fn fill(key: &'static str, values: &[(&str, String)]) -> String {
    let text = values
        .iter()
        .find(|(name, _)| *name == COUNT)
        .and_then(|(_, count)| plural_in(key, number(count), ACTIVE.get()))
        .or_else(|| find(key))
        .unwrap_or(key);
    values.iter().fold(text.to_owned(), |text, (name, value)| {
        text.replace(&format!("{{{name}}}"), value)
    })
}

/// The message of a stable error code (the key `error.<code>`), or the code itself where the
/// catalogue has none.
pub fn error_text(code: &str) -> String {
    find(&format!("error.{code}")).map_or_else(|| code.to_owned(), str::to_owned)
}

/// The text of a code the engine answers for the window to translate (the key `<prefix>.<code>`,
/// such as `ssh_import.status.new`), or the code itself where the catalogue has none.
pub fn code_text(prefix: &str, code: &str) -> String {
    find(&format!("{prefix}.{code}")).map_or_else(|| code.to_owned(), str::to_owned)
}

/// `t!("key")` is the string `key`; `t!("key", name = value, ...)` fills `{name}` placeholders, and
/// `count = n` among them chooses the form of a pair `key.one`/`key.other`.
macro_rules! t {
    ($key:literal) => {
        $crate::i18n::lookup($key)
    };
    ($key:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::i18n::fill($key, &[$((stringify!($name), $value.to_string())),+])
    };
}
pub(crate) use t;
