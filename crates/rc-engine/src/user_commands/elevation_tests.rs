use super::*;

#[tokio::test]
async fn authorization_distinguishes_success_cancellation_and_errors_without_diagnostics() {
    for (output, expected) in [
        ("0", 0),
        ("-128", -128),
        ("-60005", -60005),
        ("unexpected", -1),
    ] {
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "/bin/cat >/dev/null; printf '%s' \"$1\"",
            "probe",
            output,
        ]);
        let result = authorize(command, "sensitive arguments stay on stdin").await;
        match expected {
            0 => assert_eq!(result.unwrap(), Started::Started),
            -128 => assert_eq!(result.unwrap(), Started::Cancelled),
            code => {
                let error = result.unwrap_err();
                assert!(
                    matches!(error, UserCommandError::RunAsAdminFailed { code: actual } if actual == code)
                );
                assert!(!error.to_string().contains("sensitive"));
            }
        }
    }
    let mut command = Command::new("/bin/sh");
    command.args(["-c", "/bin/cat >/dev/null; echo sensitive >&2; exit 7"]);
    let error = authorize(command, "secret").await.unwrap_err();
    assert!(matches!(
        error,
        UserCommandError::RunAsAdminFailed { code: 7 }
    ));
    assert!(!error.to_string().contains("sensitive"));
}

#[tokio::test]
async fn elevated_envelope_preserves_arguments_and_working_directory_without_elevation() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("folder ' with $ and spaces");
    std::fs::create_dir(&folder).unwrap();
    let output = root.path().join("arguments");
    let injected = root.path().join("must-not-exist");
    let values = vec![
        "".to_owned(),
        "name with spaces".to_owned(),
        "single' double\" back\\slash\nnext\rline\ttab".to_owned(),
        format!("$(touch {})", injected.display()),
        "; exit 9 #".to_owned(),
        "\u{00e7}\u{0131}".to_owned(),
    ];
    let mut args = vec![
        "-c".into(),
        "output=$1; shift; { printf '%s\\0' \"$PWD\"; printf '%s\\0' \"$@\"; } > \"$output\""
            .into(),
        "probe".into(),
        output.to_str().unwrap().into(),
    ];
    args.extend(values.clone());
    let shell = shell_command(Path::new("/bin/sh"), &args, Some(&folder)).unwrap();
    assert!(
        Command::new("/bin/sh")
            .args(["-c", &shell])
            .status()
            .await
            .unwrap()
            .success()
    );
    let mut expected = folder.to_str().unwrap().as_bytes().to_vec();
    expected.push(0);
    for value in values {
        expected.extend(value.as_bytes());
        expected.push(0);
    }
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        loop {
            if std::fs::read(&output).ok().as_deref() == Some(expected.as_slice()) {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert!(!injected.exists());
}

#[tokio::test]
async fn invalid_input_and_missing_launch_targets_fail_before_starting() {
    let error = shell_command(Path::new("/bin/echo"), &["bad\0argument".into()], None).unwrap_err();
    assert!(matches!(error, UserCommandError::Invalid { .. }));
    let root = tempfile::tempdir().unwrap();
    for (program, folder, code) in [
        (root.path().join("missing"), root.path().to_path_buf(), 126),
        ("/bin/echo".into(), root.path().join("missing"), 1),
    ] {
        let shell = shell_command(&program, &[], Some(&folder)).unwrap();
        let result = Command::new("/bin/sh")
            .args(["-c", &shell])
            .output()
            .await
            .unwrap();
        assert_eq!(result.status.code(), Some(code));
    }
}

#[test]
fn generated_applescript_compiles_without_running_or_requesting_authorization() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("authorize.applescript");
    let compiled = root.path().join("authorize.scpt");
    let shell = shell_command(
        Path::new("/bin/echo"),
        &["quote'\"\\\n\r\t\u{00e7}".into()],
        None,
    )
    .unwrap();
    let script = authorization_script(&shell);
    assert!(script.contains("event sysoexec"));
    assert!(script.contains("class badm"));
    assert!(!script.contains("password"));
    std::fs::write(&source, script).unwrap();
    let result = std::process::Command::new("/usr/bin/osacompile")
        .arg("-o")
        .arg(&compiled)
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[tokio::test]
async fn applescript_literal_round_trips_the_exact_shell_command_without_authorization() {
    let shell = shell_command(
        Path::new("/bin/echo"),
        &["quote'\"\\\n\r\t\u{00e7}".into()],
        None,
    )
    .unwrap();
    // Evaluate only the string expression, never the privileged Apple event.
    let script = authorization_script(&shell)
        .replace("\u{00ab}event sysoexec\u{00bb}", "return")
        .replace(" given \u{00ab}class badm\u{00bb}:true", "");
    let mut child = Command::new("/usr/bin/osascript")
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(script.as_bytes()).await.unwrap();
    drop(stdin);
    let output = child.wait_with_output().await.unwrap();
    assert!(output.status.success());
    let returned = String::from_utf8(output.stdout).unwrap();
    assert_eq!(returned.strip_suffix('\n').unwrap(), shell);
}

#[tokio::test]
async fn nonzero_program_exit_is_reported_instead_of_background_launch_success() {
    let shell =
        shell_command(Path::new("/bin/sh"), &["-c".into(), "exit 42".into()], None).unwrap();
    let result = Command::new("/bin/sh")
        .args(["-c", &shell])
        .output()
        .await
        .unwrap();
    assert_eq!(result.status.code(), Some(42));
    assert!(result.stdout.is_empty());
    assert!(result.stderr.is_empty());
}

#[tokio::test]
async fn pending_authorization_does_not_block_the_engine_and_reports_completion() {
    use crate::test_support::{headless_with_db, tree};
    let root = tree(&[]);
    let engine = headless_with_db(root.path()).await;
    for (output, expected) in [("0", 0), ("42", 42), ("-128", -128)] {
        let mut events = engine.subscribe();
        let mut command = Command::new("/bin/sh");
        command.args([
            "-c",
            "/bin/cat >/dev/null; printf '%s' \"$1\"",
            "probe",
            output,
        ]);
        submit(engine.clone(), command, "source on stdin".into());
        assert!(matches!(
            events.recv().await.unwrap(),
            EngineEvent::RunAsAdminPending
        ));
        engine
            .dispatch(crate::Command::Refresh { panel: None })
            .await
            .unwrap();
        let completion = tokio::time::timeout(std::time::Duration::from_secs(3), async {
            loop {
                match events.recv().await.unwrap() {
                    EngineEvent::RunAsAdminCancelled => break -128,
                    EngineEvent::RunAsAdminFinished { code } => break code,
                    _ => {}
                }
            }
        })
        .await
        .unwrap();
        assert_eq!(completion, expected);
    }
}
