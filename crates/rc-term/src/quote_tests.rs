//! The quoting is checked two ways: the exact line, and - `sh` being on every Mac - what the
//! shell itself makes of it (`posix_shell_reads_the_name_back`).

use super::{ShellSyntax, cd_line};

/// Names that would run something if a shell read them as code.
const HOSTILE: &[&str] = &[
    "it's here",
    "a b$HOME",
    "x; touch pwned",
    "x && touch pwned",
    "$(touch pwned)",
    "`touch pwned`",
    "a|b>c<d",
    "'; touch pwned; '",
    "-rf",
];

#[test]
fn posix_quotes_in_single_quotes() {
    let line = |path| cd_line(ShellSyntax::Posix, path);
    assert_eq!(line("/home/x").as_deref(), Some(" cd -- '/home/x'\r"));
    assert_eq!(
        line("/a b/it's $x").as_deref(),
        Some(" cd -- '/a b/it'\\''s $x'\r")
    );
}

#[test]
fn control_characters_and_empty_paths_get_no_line() {
    for path in ["", "/a\nrm -rf ~", "/a\rb", "/a\x1b[2Jb"] {
        assert_eq!(cd_line(ShellSyntax::Posix, path), None, "{path:?}");
    }
}

#[test]
fn every_hostile_name_stays_inside_its_quotes() {
    for name in HOSTILE {
        let posix = cd_line(ShellSyntax::Posix, name).expect("a line");
        let inner = posix
            .strip_prefix(" cd -- '")
            .and_then(|rest| rest.strip_suffix("'\r"))
            .expect("quoted");
        // Outside the quotes there is only the `'\''` of an embedded quote.
        assert_eq!(inner.replace(r"'\''", "'"), *name);
    }
}

#[test]
fn syntaxes_follow_the_shell_ids() {
    assert_eq!(ShellSyntax::of("bash"), Some(ShellSyntax::Posix));
    assert_eq!(ShellSyntax::of("zsh"), Some(ShellSyntax::Posix));
    assert_eq!(ShellSyntax::of("sh"), Some(ShellSyntax::Posix));
    assert_eq!(ShellSyntax::of("fish"), None);
    assert_eq!(ShellSyntax::of("nu"), None);
}

/// The real proof: `sh` itself runs the line in a fresh folder whose name is hostile, and must
/// land in it and create nothing.
#[test]
fn posix_shell_reads_the_name_back() {
    use std::process::Command;

    let root = tempfile::tempdir().expect("temp dir");
    for name in HOSTILE {
        let folder = root.path().join(name.replace('/', "_"));
        std::fs::create_dir(&folder).expect("mkdir");
        let path = folder.to_str().expect("utf-8");
        let line = cd_line(ShellSyntax::Posix, path).expect("a line");
        let script = format!("{}\npwd\n", line.trim_end_matches('\r'));
        let output = Command::new("sh")
            .arg("-c")
            .arg(&script)
            .current_dir(root.path())
            .output()
            .expect("sh runs");
        assert!(output.status.success(), "{name}: {output:?}");
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim_end(), path);
        assert!(!root.path().join("pwned").exists(), "{name} ran something");
    }
}
