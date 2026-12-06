use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use super::{ShellEnv, detect_shells, on_path};

/// An empty program file at `dir/name`, executable.
fn program(dir: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(dir).expect("mkdir");
    let path = dir.join(name);
    fs::write(&path, b"").expect("write");
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod");
    path
}

fn joined(dirs: &[&Path]) -> OsString {
    let parts: Vec<String> = dirs.iter().map(|dir| dir.display().to_string()).collect();
    parts.join(":").into()
}

fn ids(shells: &[super::ShellProfile]) -> Vec<&str> {
    shells.iter().map(|shell| shell.id.as_str()).collect()
}

#[test]
fn the_login_shell_comes_first_and_is_not_repeated() {
    let root = tempfile::tempdir().expect("temp");
    let bin = root.path().join("bin");
    let zsh = program(&bin, "zsh");
    let bash = program(&bin, "bash");
    program(&bin, "sh");
    let env = ShellEnv {
        path: Some(joined(&[&bin])),
        shell: Some(zsh.clone().into_os_string()),
    };
    let shells = detect_shells(&env);
    assert_eq!(ids(&shells), ["zsh", "bash", "sh"]);
    assert_eq!(shells[0].program, zsh);
    assert_eq!(shells[1].program, bash);
    assert!(shells.iter().all(|shell| shell.args == ["-l"]));
}

#[test]
fn a_relative_login_shell_is_not_a_shell() {
    let root = tempfile::tempdir().expect("temp");
    let bin = root.path().join("bin");
    program(&bin, "zsh");
    let env = ShellEnv {
        path: Some(joined(&[&bin])),
        // What a person's environment may hold after a build replaced it.
        shell: Some(OsString::from("zsh")),
    };
    assert_eq!(ids(&detect_shells(&env)), ["zsh"]);
    assert_eq!(
        detect_shells(&env)[0].program,
        bin.join("zsh"),
        "taken from PATH, not the relative name"
    );
}

#[test]
fn an_unknown_login_shell_is_named_by_its_file() {
    let root = tempfile::tempdir().expect("temp");
    let nu = program(&root.path().join("opt"), "nu");
    let env = ShellEnv {
        path: Some(joined(&[&root.path().join("nothing")])),
        shell: Some(nu.into_os_string()),
    };
    let shells = detect_shells(&env);
    assert_eq!(ids(&shells), ["nu"]);
    assert_eq!(shells[0].label_key, "terminal.shell.other");
    assert!(shells[0].args.is_empty());
}

#[test]
fn nothing_found_still_offers_sh() {
    let shells = detect_shells(&ShellEnv::default());
    assert_eq!(ids(&shells), ["sh"]);
    assert_eq!(shells[0].program, PathBuf::from("/bin/sh"));
    assert_eq!(shells[0].args, ["-l"]);
}

#[test]
fn a_file_that_is_not_executable_is_no_shell() {
    use std::os::unix::fs::PermissionsExt as _;
    let root = tempfile::tempdir().expect("temp");
    let bin = root.path().join("bin");
    let bash = program(&bin, "bash");
    fs::set_permissions(&bash, fs::Permissions::from_mode(0o644)).expect("chmod");
    program(&bin, "sh");
    let env = ShellEnv {
        path: Some(joined(&[&bin])),
        shell: Some(bash.into_os_string()),
    };
    assert_eq!(ids(&detect_shells(&env)), ["sh"]);
}

/// A relative `PATH` entry is read against the folder the app runs in: passed over, so a file
/// beside the checkout is never the shell (RC-080-43).
#[test]
fn a_relative_path_entry_is_passed_over() {
    let root = tempfile::tempdir().expect("temp");
    let bin = root.path().join("bin");
    let sh = program(&bin, "sh");
    // The same folder spelled relative is read against the folder the tests run in, which holds
    // no program of that name (RC-080-43).
    let relative = ShellEnv {
        path: Some(OsString::from("bin")),
        ..ShellEnv::default()
    };
    assert_eq!(on_path(&relative, "sh"), None);
    let absolute = ShellEnv {
        path: Some(joined(&[&bin])),
        ..ShellEnv::default()
    };
    assert_eq!(on_path(&absolute, "sh"), Some(sh));
}
