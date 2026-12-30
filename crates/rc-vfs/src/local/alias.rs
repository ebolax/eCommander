//! Finder aliases are bookmark files, including when their targets are directories.
use super::LocalFs;
use objc2_foundation::{NSURL, NSURLBookmarkCreationOptions};
use std::{
    io,
    path::{Path, PathBuf},
};

impl LocalFs {
    /// Blocking. Publish a sibling alias without overwriting an existing entry.
    pub fn make_alias(source: &Path) -> io::Result<PathBuf> {
        objc2::rc::autoreleasepool(|_| {
            let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
            let folder = source
                .parent()
                .filter(|p| p.is_absolute())
                .ok_or_else(invalid)?;
            let name = source.file_name().ok_or_else(invalid)?;
            std::fs::symlink_metadata(source)?;
            let url = NSURL::from_file_path(source).ok_or_else(invalid)?;
            let data = url
                .bookmarkDataWithOptions_includingResourceValuesForKeys_relativeToURL_error(
                    NSURLBookmarkCreationOptions::SuitableForBookmarkFile,
                    None,
                    None,
                )
                .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;

            // Foundation can replace the output, so write privately before an exclusive rename.
            let staging = tempfile::Builder::new()
                .prefix(".ecommander-alias-")
                .tempdir_in(folder)?;
            let file = staging.path().join("alias");
            let output = NSURL::from_file_path(&file).ok_or_else(invalid)?;
            NSURL::writeBookmarkData_toURL_options_error(&data, &output, 0)
                .map_err(|e| io::Error::other(e.localizedDescription().to_string()))?;
            let mut base = name.to_owned();
            base.push(" alias");
            let mut destination = folder.join(&base);
            let mut number = 2_u64;
            loop {
                match super::exfat::rename_no_replace(&file, &destination) {
                    Ok(()) => return Ok(destination),
                    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                        destination = folder.join(&base);
                        destination.as_mut_os_string().push(format!(" {number}"));
                        number += 1;
                    }
                    Err(e) => return Err(e),
                }
            }
        })
    }
}

#[cfg(test)]
#[path = "alias_tests.rs"]
mod tests;
