//! The rules of typing into a shell, on the state alone; `session_tests.rs` runs them through a
//! session with a fake program.

use std::path::{Path, PathBuf};

use super::{Changes, CwdSync, FollowOutcome, FollowStatus, PromptState};
use crate::ShellSyntax;

const PROMPT: &[u8] = b"133;A";
const INPUT: &[u8] = b"133;B";
const RUNNING: &[u8] = b"133;C";

fn bash() -> CwdSync {
    let mut sync = CwdSync::new(PathBuf::from("/start"), vec!["host".to_owned()]);
    sync.configure(Some(ShellSyntax::Posix));
    sync
}

fn mark(sync: &mut CwdSync, payload: &[u8]) -> Changes {
    let mut changes = Changes::default();
    sync.on_payload(payload, &mut changes);
    changes
}

fn sent(line: Option<Vec<u8>>) -> String {
    String::from_utf8(line.expect("a cd")).expect("utf-8")
}

#[test]
fn without_prompt_marks_nothing_is_ever_typed() {
    let mut sync = bash();
    let (outcome, line) = sync.follow(Path::new("/elsewhere"));
    assert_eq!(outcome, FollowOutcome::Waiting(FollowStatus::NoIntegration));
    assert!(line.is_none());
    sync.on_input(b"ls\r");
    let changes = mark(&mut sync, b"7;file:///start");
    assert!(changes.write.is_none());
    assert_eq!(sync.prompt(), PromptState::Unknown);
    assert_eq!(sync.status(), Some(FollowStatus::NoIntegration));
}

#[test]
fn at_an_empty_prompt_the_cd_is_typed_at_once() {
    let mut sync = bash();
    mark(&mut sync, PROMPT);
    mark(&mut sync, INPUT);
    let (outcome, line) = sync.follow(Path::new("/it's here"));
    assert_eq!(outcome, FollowOutcome::Sent);
    assert_eq!(sent(line), " cd -- '/it'\\''s here'\r");
    assert_eq!(sync.prompt(), PromptState::Running, "the prompt is left");
    assert_eq!(sync.current(), PathBuf::from("/it's here"));
}

#[test]
fn while_a_program_runs_the_cd_waits_for_the_next_prompt() {
    let mut sync = bash();
    mark(&mut sync, PROMPT);
    sync.on_input(b"vim notes.txt\r");
    assert_eq!(sync.prompt(), PromptState::Running);
    let (outcome, line) = sync.follow(Path::new("/elsewhere"));
    assert_eq!(outcome, FollowOutcome::Waiting(FollowStatus::Running));
    assert!(line.is_none());
    // A program that writes a 133;C or a folder changes nothing about that.
    assert!(mark(&mut sync, RUNNING).write.is_none());
    assert!(mark(&mut sync, b"7;file:///start").write.is_none());
    let changes = mark(&mut sync, PROMPT);
    assert_eq!(sent(changes.write), " cd -- '/elsewhere'\r");
    assert!(changes.prompt);
    assert_eq!(sync.status(), None);
    // Once only.
    assert!(mark(&mut sync, INPUT).write.is_none());
}

#[test]
fn a_typed_line_is_never_completed_by_the_cd() {
    let mut sync = bash();
    mark(&mut sync, PROMPT);
    sync.on_input(b"rm -rf ");
    let (outcome, _) = sync.follow(Path::new("/elsewhere"));
    assert_eq!(outcome, FollowOutcome::Waiting(FollowStatus::LineNotEmpty));
    // Typeahead stays on the line when the next prompt comes: still nothing.
    assert!(mark(&mut sync, PROMPT).write.is_none());
    sync.on_input(b"\x03");
    assert!(mark(&mut sync, PROMPT).write.is_some(), "Ctrl+C emptied it");
}

#[test]
fn the_reported_folder_is_read_and_a_cd_there_is_not_needed() {
    let mut sync = bash();
    mark(&mut sync, PROMPT);
    let changes = mark(&mut sync, b"7;file://host/home/my%20dir");
    assert!(changes.folder);
    assert_eq!(sync.reported(), Some(PathBuf::from("/home/my dir")));
    assert!(
        !mark(&mut sync, b"7;file://host/home/my%20dir").folder,
        "no change"
    );
    assert_eq!(
        sync.follow(Path::new("/home/my dir/")).0,
        FollowOutcome::Already
    );
    // Another host's folder is not this machine's.
    assert!(!mark(&mut sync, b"7;file://server/srv").folder);
}

#[test]
fn a_network_share_reported_by_a_shell_never_becomes_the_panel_folder() {
    // A shell, or a server whose output it shows, names a share (RC-080-10).
    let mut sync = bash();
    mark(&mut sync, b"9;9;/Volumes/nas/work");
    assert_eq!(sync.reported(), Some(PathBuf::from("/Volumes/nas/work")));
    for payload in [
        &br"9;9;\\attacker\share"[..],
        b"9;9;//attacker/share/x",
        b"7;file:////attacker/share",
        b"7;file:///%5C%5Cattacker%5Cshare",
    ] {
        let changes = mark(&mut sync, payload);
        assert!(!changes.folder, "{}", String::from_utf8_lossy(payload));
        assert_eq!(sync.reported(), Some(PathBuf::from("/Volumes/nas/work")));
    }
}

/// RC-040-04: a shell the app started with its integration vouches for its marks with the
/// session's nonce. A mark a program prints - a server's shell after `ssh`, a file shown with
/// `cat` - carries none: it neither releases a waiting `cd` into whatever runs nor moves the
/// panel.
#[test]
fn a_mark_without_the_sessions_nonce_types_nothing_and_moves_nothing() {
    let mut sync = bash();
    sync.require_nonce(Some("n0nce".to_owned()));
    mark(&mut sync, b"133;A;rc=n0nce");
    assert_eq!(sync.prompt(), PromptState::AtPrompt);
    sync.on_input(b"ssh winbox\r");
    let (outcome, line) = sync.follow(Path::new("/x&calc&"));
    assert_eq!(outcome, FollowOutcome::Waiting(FollowStatus::Running));
    assert!(line.is_none());
    for forged in [
        &b"133;A"[..],
        b"133;B",
        b"133;A;rc=guess",
        b"133;A;rc=n0nce;x",
        b"7;file:///etc",
    ] {
        let changes = mark(&mut sync, forged);
        assert!(changes.write.is_none(), "{forged:?}");
        assert!(!changes.folder, "{forged:?}");
    }
    assert_eq!(sync.prompt(), PromptState::Running);
    assert_eq!(sync.reported(), None);

    // The shell's own prompt, back after `exit`, releases it.
    let changes = mark(&mut sync, b"7;file:///start;rc=n0nce");
    assert!(changes.folder);
    let changes = mark(&mut sync, b"133;A;rc=n0nce");
    assert_eq!(sent(changes.write), " cd -- '/x&calc&'\r");
}

/// Without the app's integration (a snippet added by hand) there is no nonce to ask for, and
/// every mark counts as before.
#[test]
fn without_the_apps_integration_every_mark_counts() {
    let mut sync = bash();
    sync.require_nonce(None);
    mark(&mut sync, PROMPT);
    let (outcome, _) = sync.follow(Path::new("/elsewhere"));
    assert_eq!(outcome, FollowOutcome::Sent);
}

/// The prompt after a line the person entered says a command ended (RC-110-02); the prompt
/// after a `cd` the app typed does not, nor the second mark of the same prompt.
#[test]
fn a_prompt_after_an_entered_line_is_a_return() {
    let mut sync = bash();
    assert!(!mark(&mut sync, PROMPT).returned, "the first prompt");
    sync.on_input(b"touch a\r");
    assert!(mark(&mut sync, PROMPT).returned);
    assert!(!mark(&mut sync, INPUT).returned, "once per prompt");
    let (outcome, _) = sync.follow(Path::new("/elsewhere"));
    assert_eq!(outcome, FollowOutcome::Sent);
    assert!(!mark(&mut sync, PROMPT).returned, "the app's cd");
}
