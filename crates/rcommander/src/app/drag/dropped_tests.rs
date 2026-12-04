//! `transfer` decides the operation from where the paths came: a drop leaves a file where it
//! lies, a paste of a copy duplicates it beside its source (RC-080-01).

use std::path::Path;

use rc_engine::{Command, ConflictChoice, PanelId, VfsPath};

use super::dropped::{Origin, Refusal, transfer};

fn folder(path: &str) -> VfsPath {
    VfsPath::local(Path::new(path))
}

/// The one source of a job named by the command `ops.copy_to` takes.
fn copied_to(command: &Command) -> (Vec<String>, String, Option<ConflictChoice>) {
    match command {
        Command::OpsCopyTo {
            sources,
            target,
            options,
            ..
        } => (sources.clone(), target.clone(), options.on_conflict),
        other => panic!("expected a copy to a typed target, got {other:?}"),
    }
}

#[test]
fn a_drop_of_a_file_onto_its_own_folder_is_nothing() {
    let held = Path::new("/a/x.txt");
    let error = transfer(
        PanelId::Left,
        &folder("/a"),
        &folder("/b"),
        vec![held.to_path_buf()],
        false,
        Origin::Drop,
    )
    .expect_err("the file lies where it was dropped");
    assert_eq!(error, Refusal::Nothing);
}

/// Pasting a file into the folder it lies in is what asking for a copy of it means: it goes back
/// into that folder under the next free name, so the target is the folder and the answer to a
/// taken name is a rename.
#[test]
fn a_paste_of_a_file_into_its_own_folder_duplicates_it() {
    let held = Path::new("/a/x.txt");
    let command = transfer(
        PanelId::Left,
        &folder("/a"),
        &folder("/b"),
        vec![held.to_path_buf()],
        false,
        Origin::Paste,
    )
    .expect("the paste has something to copy");
    let (sources, target, on_conflict) = copied_to(&command);
    assert_eq!(sources, vec!["/a/x.txt".to_owned()]);
    assert_eq!(Path::new(&target), Path::new("/a"));
    assert!(target.ends_with(std::path::is_separator), "{target}");
    assert_eq!(on_conflict, Some(ConflictChoice::Rename));
}

/// A cut pasted where it lies stays the nothing a move onto itself is: renaming would leave the
/// source behind, which is not a move.
#[test]
fn a_paste_of_a_cut_into_its_own_folder_is_nothing() {
    let held = Path::new("/a/x.txt");
    let error = transfer(
        PanelId::Left,
        &folder("/a"),
        &folder("/b"),
        vec![held.to_path_buf()],
        true,
        Origin::Paste,
    )
    .expect_err("a move onto itself is nothing");
    assert_eq!(error, Refusal::Nothing);
}

/// Files from elsewhere keep the ordinary copy: the other panel's folder is their target and no
/// name is taken by a source, so nothing is renamed on its account.
#[test]
fn a_paste_from_another_folder_stays_an_ordinary_copy() {
    let elsewhere = Path::new("/b/x.txt");
    let command = transfer(
        PanelId::Left,
        &folder("/a"),
        &folder("/b"),
        vec![elsewhere.to_path_buf()],
        false,
        Origin::Paste,
    )
    .expect("the paste has something to copy");
    match command {
        Command::OpsCopy(request) => {
            assert_eq!(request.sources, vec!["/b/x.txt".to_owned()]);
            assert_eq!(request.target, None);
            assert_eq!(request.options.on_conflict, None);
        }
        other => panic!("expected the panels' own copy, got {other:?}"),
    }
}

/// A paste with one file in the folder and one outside it duplicates the first and copies the
/// second in: both go into the same folder by the same job.
#[test]
fn a_paste_mixing_both_keeps_every_source() {
    let command = transfer(
        PanelId::Left,
        &folder("/a"),
        &folder("/b"),
        vec![
            Path::new("/a/x.txt").to_path_buf(),
            Path::new("/b/y.txt").to_path_buf(),
        ],
        false,
        Origin::Paste,
    )
    .expect("both files go into the folder");
    let (sources, _, on_conflict) = copied_to(&command);
    assert_eq!(sources, vec!["/a/x.txt".to_owned(), "/b/y.txt".to_owned()]);
    assert_eq!(on_conflict, Some(ConflictChoice::Rename));
}
