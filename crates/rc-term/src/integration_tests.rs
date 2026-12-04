use std::path::Path;

use super::{BASH_SNIPPET, InheritedEnv, Integration, ZSH_SNIPPET, zsh_dotdir};
use crate::LocalCommand;

fn var<'a>(integration: &'a Integration, name: &str) -> Option<&'a str> {
    integration
        .env
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}


#[test]
fn bash_evaluates_its_snippet_before_the_users_prompt_command() {
    let plain = Integration::local("bash", &InheritedEnv::default(), None).expect("bash");
    assert!(plain.args.is_empty());
    assert_eq!(
        var(&plain, "PROMPT_COMMAND"),
        Some("eval \"$RC_SHELL_INTEGRATION\"")
    );
    assert_eq!(
        var(&plain, "RC_SHELL_INTEGRATION"),
        Some(BASH_SNIPPET.replace("\r\n", "\n").as_str())
    );
    let inherited = InheritedEnv {
        prompt_command: Some("history -a".to_owned()),
        ..InheritedEnv::default()
    };
    let kept = Integration::local("bash", &inherited, None).expect("bash");
    assert_eq!(
        var(&kept, "PROMPT_COMMAND"),
        Some("eval \"$RC_SHELL_INTEGRATION\";history -a")
    );
}



#[test]
fn zsh_needs_its_folder_and_keeps_the_users_zdotdir() {
    let inherited = InheritedEnv {
        zdotdir: Some("/home/x/.config/zsh".to_owned()),
        ..InheritedEnv::default()
    };
    assert_eq!(Integration::local("zsh", &inherited, None), None);
    let zsh = Integration::local("zsh", &inherited, Some(Path::new("/data/zsh"))).expect("zsh");
    assert_eq!(var(&zsh, "ZDOTDIR"), Some("/data/zsh"));
    assert_eq!(var(&zsh, "RC_USER_ZDOTDIR"), Some("/home/x/.config/zsh"));
}

#[test]
fn shells_without_integration_get_none() {
    for shell in ["sh", "fish", "nu"] {
        assert_eq!(
            Integration::local(shell, &InheritedEnv::default(), None),
            None,
            "{shell}"
        );
    }
}

#[test]
fn the_integration_is_added_to_the_command() {
    let mut command = LocalCommand {
        program: "/bin/bash".into(),
        args: vec!["--login".to_owned()],
        cwd: None,
        env: vec![("A".to_owned(), "1".to_owned())],
        end_programs_on_close: false,
    };
    let integration = Integration {
        args: vec!["-NoExit".to_owned()],
        env: vec![("B".to_owned(), "2".to_owned())],
        nonce: "00".to_owned(),
    };
    integration.apply(&mut command);
    assert_eq!(command.args, ["--login", "-NoExit"]);
    assert_eq!(command.env.len(), 2);
    assert!(
        !command.end_programs_on_close,
        "the start's own choice stays"
    );
}

#[test]
fn zshs_folder_is_written_once_and_private() {
    let base = tempfile::tempdir().expect("temp dir");
    let dir = zsh_dotdir(base.path()).expect("written");
    let file = dir.join(".zshenv");
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        ZSH_SNIPPET.replace("\r\n", "\n")
    );
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(&dir).expect("meta").permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
    assert_eq!(zsh_dotdir(base.path()).expect("again"), dir);
}

#[test]
fn the_snippets_report_folder_and_prompt() {
    for snippet in [BASH_SNIPPET, ZSH_SNIPPET] {
        assert!(snippet.contains("133;A"), "a prompt mark");
        assert!(
            snippet.contains("]7;") || snippet.contains("]9;9;"),
            "a folder"
        );
    }
}

/// Every integration hands its shell a nonce of its own - 32 hex digits, new each time - which
/// its marks carry (RC-040-04).
#[test]
fn every_integration_carries_a_fresh_nonce() {
    let shells = ["bash", "zsh"];
    let mut seen = std::collections::HashSet::new();
    for shell in shells {
        for _ in 0..2 {
            let integration = Integration::local(
                shell,
                &InheritedEnv::default(),
                Some(Path::new("/data/zsh")),
            )
            .expect("integration");
            assert_eq!(integration.nonce.len(), 32, "{shell}");
            assert!(
                integration
                    .nonce
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit())
            );
            assert_eq!(
                var(&integration, super::NONCE_VARIABLE),
                Some(integration.nonce.as_str()),
                "{shell}"
            );
            assert!(
                seen.insert(integration.nonce.clone()),
                "a new one each time"
            );
        }
    }
}
