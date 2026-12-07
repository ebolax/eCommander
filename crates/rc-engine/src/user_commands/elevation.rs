//! macOS authorization for Program actions and explicitly elevated command lines.
//! Credentials belong to the system dialog. Script source travels over stdin so command
//! arguments are not exposed in osascript's process arguments or written to temporary files.

use std::{path::Path, process::Stdio};

use tokio::{io::AsyncWriteExt as _, process::Command};

use super::{UserCommandError, launch::Started};
use crate::{Engine, EngineEvent};

pub(super) async fn start(
    program: &Path,
    args: &[String],
    folder: Option<&Path>,
    engine: &Engine,
) -> Result<Started, UserCommandError> {
    let shell = shell_command(program, args, folder)?;
    let script = authorization_script(&shell);
    let mut command = Command::new("/usr/bin/osascript");
    command.arg("-");
    submit(engine.clone(), command, script);
    Ok(Started::Authorizing)
}

fn invalid() -> UserCommandError {
    UserCommandError::Invalid {
        reason: "an elevated command needs valid UTF-8 paths and no NUL characters".into(),
    }
}

/// Quote every argument independently, including the executable and working directory.
/// Only the fixed launch envelope is shell syntax; parameter values remain literal data.
fn quote(value: &str) -> Result<String, UserCommandError> {
    if value.contains('\0') {
        return Err(invalid());
    }
    Ok(format!("'{}'", value.replace('\'', "'\\''")))
}

fn shell_command(
    program: &Path,
    args: &[String],
    folder: Option<&Path>,
) -> Result<String, UserCommandError> {
    let program =
        std::path::absolute(program).map_err(|source| UserCommandError::Failed { source })?;
    let program = quote(program.to_str().ok_or_else(invalid)?)?;
    let folder = match folder {
        Some(folder) => folder.to_path_buf(),
        None => std::env::current_dir().map_err(|source| UserCommandError::Failed { source })?,
    };
    let folder =
        std::path::absolute(folder).map_err(|source| UserCommandError::Failed { source })?;
    let folder = quote(folder.to_str().ok_or_else(invalid)?)?;
    let mut command =
        format!("cd {folder} || exit 1; test -x {program} || exit 126; exec {program}");
    for arg in args {
        command.push(' ');
        command.push_str(&quote(arg)?);
    }
    // Keep the privileged child in the authorization scope until it exits. Detaching
    // here hides exec failures and can outlive the system authorization session.
    // The Rust task waits independently of the engine command queue.
    command.push_str(" </dev/null >/dev/null 2>&1");
    Ok(command)
}

fn authorization_script(shell: &str) -> String {
    let literal = shell
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
    // StandardAdditions.sdef defines do shell script as sysoexec and administrator
    // privileges as badm. Raw event syntax avoids loading its terminology dictionary
    // during compilation; authorization is still performed by Standard Additions.
    // The maximum AppleScript timeout avoids cutting off long-running programs.
    // Return only an error number: AppleScript diagnostics can include sensitive arguments.
    format!(
        "use scripting additions\nwith timeout of 2147483647 seconds\ntry\n \u{00ab}event sysoexec\u{00bb} \"{literal}\" given \u{00ab}class badm\u{00bb}:true\n return 0\non error number errorNumber\n return errorNumber\nend try\nend timeout\n"
    )
}

fn submit(engine: Engine, command: Command, script: String) {
    engine.publish(EngineEvent::RunAsAdminPending);
    tokio::spawn(async move {
        let event = match authorize(command, &script).await {
            Ok(Started::Started) => EngineEvent::RunAsAdminFinished { code: 0 },
            Ok(Started::Cancelled) => EngineEvent::RunAsAdminCancelled,
            Err(UserCommandError::RunAsAdminFailed { code }) => {
                EngineEvent::RunAsAdminFinished { code }
            }
            // A spawn, input or wait error carries no privileged command output.
            Err(_) | Ok(Started::Authorizing) => EngineEvent::RunAsAdminFinished { code: -1 },
        };
        engine.publish(event);
    });
}

async fn authorize(mut command: Command, script: &str) -> Result<Started, UserCommandError> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|source| UserCommandError::Failed { source })?;
    let mut stdin = child.stdin.take().expect("piped authorization input");
    let written = stdin.write_all(script.as_bytes()).await;
    drop(stdin);
    // Reap even if osascript exits before accepting its input.
    let output = child
        .wait_with_output()
        .await
        .map_err(|source| UserCommandError::Failed { source })?;
    written.map_err(|source| UserCommandError::Failed { source })?;
    if !output.status.success() {
        return Err(UserCommandError::RunAsAdminFailed {
            code: output.status.code().unwrap_or(-1),
        });
    }
    match std::str::from_utf8(&output.stdout)
        .ok()
        .and_then(|text| text.trim().parse::<i32>().ok())
    {
        Some(0) => Ok(Started::Started),
        Some(-128) => Ok(Started::Cancelled),
        code => Err(UserCommandError::RunAsAdminFailed {
            code: code.unwrap_or(-1),
        }),
    }
}

#[cfg(test)]
#[path = "elevation_tests.rs"]
mod tests;
