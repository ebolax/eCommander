//! The interface's words, by key, from the English catalogue in `locales/en.json` compiled in.
//!
//! Every visible string goes through a key: `t!("key")`, or [`error_text`] for a stable error code.
//! A key the catalogue lacks shows itself, and the repo lint `i18n_keys` keeps that from shipping by
//! holding the `t!` keys and `locales/en.json` against each other. A text that names a number is a
//! pair, `<key>.one` and `<key>.other` (RC-110-82): `t!("key", count = n)` takes the form English
//! asks for `n` - `one` for 1 alone. A text that names several numbers is a frame of parts, each a
//! pair of its own ([`counted`], RC-110-91).
//!
//! eCommander speaks English only: the other catalogues, the `appearance.language` setting and the
//! system-language lookup went on the owner's decision of 2026-12-03, which retired RC-100-47. What
//! stays is the key machinery, because a user-visible text is never a literal in code (AGENTS.md).

use std::{collections::HashMap, sync::OnceLock};

pub mod counted;

/// The interface's strings, by key.
type Catalogue = HashMap<String, String>;

/// The catalogue, parsed on first use. One that does not parse is empty and every lookup then
/// shows its key; the tests keep that from shipping.
fn words() -> &'static Catalogue {
    static CATALOGUE: OnceLock<Catalogue> = OnceLock::new();
    CATALOGUE.get_or_init(|| {
        serde_json::from_str(include_str!("../locales/en.json")).unwrap_or_default()
    })
}

/// The text of `key`, none when the catalogue lacks it or holds an empty text.
fn find(key: &str) -> Option<&'static str> {
    words()
        .get(key)
        .filter(|text| !text.is_empty())
        .map(String::as_str)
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

/// The pair `key.one`/`key.other` in the form `count` asks for, `None` where the catalogue has no
/// such form - an empty text being none.
fn plural(key: &str, count: Option<u64>) -> Option<&'static str> {
    // English's cardinal rule (CLDR): `one` for 1 alone, `other` for everything else, 0 included.
    let form = if count == Some(1) { "one" } else { "other" };
    find(&format!("{key}.{form}"))
}

/// The string `key` with its `{placeholders}` filled from `values`; with a `count` among them and a
/// pair under `key`, the pair's form for that count.
pub fn fill(key: &'static str, values: &[(&str, String)]) -> String {
    let text = values
        .iter()
        .find(|(name, _)| *name == COUNT)
        .and_then(|(_, count)| plural(key, number(count)))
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
