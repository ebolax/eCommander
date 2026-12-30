use super::*;
use objc2_foundation::NSURLBookmarkResolutionOptions;
use std::fs;

#[test]
fn finder_aliases_resolve_to_files_and_folders_without_replacement() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("file.txt"), "original").unwrap();
    fs::create_dir(dir.join("folder")).unwrap();
    for name in ["file.txt", "folder"] {
        let source = dir.join(name);
        let taken = dir.join(format!("{name} alias"));
        fs::write(&taken, "keep").unwrap();
        for n in [2, 3] {
            let alias = LocalFs::make_alias(&source).unwrap();
            assert_eq!(alias, dir.join(format!("{name} alias {n}")));
            assert!(fs::symlink_metadata(&alias).unwrap().is_file());
            let url = NSURL::from_file_path(alias).unwrap();
            let resolved = NSURL::URLByResolvingAliasFileAtURL_options_error(
                &url,
                NSURLBookmarkResolutionOptions::WithoutUI,
            )
            .unwrap();
            assert_eq!(
                resolved.to_file_path().unwrap().canonicalize().unwrap(),
                source.canonicalize().unwrap()
            );
        }
        assert_eq!(fs::read_to_string(taken).unwrap(), "keep");
    }
    assert!(LocalFs::make_alias(&dir.join("missing")).is_err());
    assert_eq!(fs::read_dir(dir).unwrap().count(), 8);
}
