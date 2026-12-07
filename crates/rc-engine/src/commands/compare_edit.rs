//! Compare by content opens the built-in diff window. `compare.apply_blocks` copies blocks
//! of differing lines to the other side and saves it; the engine calls below also support
//! the diff window's edit mode ([`Engine::edit_paths`], [`Engine::save_compared`]).

use rc_vfs::{VfsPath, unix_seconds};
use tokio_util::sync::CancellationToken;

use super::archive::refuse_archive_change;
use crate::{
    CompareError, Engine, EngineError, EngineEvent, Outcome,
    compare::{
        self, ApplyBlocksRequest, ByContentRequest, CompareSide, EditSession, FileStamp, Origin,
        ReadOnly, Side, edit, save,
    },
    dispatch::call_token,
    read_guard, shown_path,
};

#[cfg(test)]
#[path = "compare_edit_tests.rs"]
mod tests;

impl Engine {
    /// `compare.by_content`: the two files given, else picked as `compare.files` picks them,
    /// announced for the built-in diff window.
    pub(crate) async fn compare_by_content(
        &self,
        request: ByContentRequest,
    ) -> Result<Outcome, EngineError> {
        let (left, right) = match (request.left, request.right) {
            (Some(left), Some(right)) => (left, right),
            _ => self.files_to_compare(None, None)?,
        };
        self.publish(EngineEvent::CompareFiles { left, right });
        Ok(Outcome::Panel(self.snapshot(None)))
    }

    /// `compare.apply_blocks`: both files compared again under the request's options, the
    /// blocks named copied in its direction, the side they land on saved - only when both files
    /// are still as `expect_left` and `expect_right` say. Answers the comparison afterwards.
    /// Under MCP both files pass the read guard first, as for `compare.files`.
    pub(crate) async fn apply_blocks(
        &self,
        request: ApplyBlocksRequest,
    ) -> Result<Outcome, EngineError> {
        let (left, right) = self.files_to_compare(Some(&request.left), Some(&request.right))?;
        for side in [&left, &right] {
            if let Some(guard) = read_guard::current(&side.backend) {
                guard.check(&side.path).await?;
            }
        }
        let (_, to) = request.direction.sides();
        let target = match to {
            CompareSide::Left => &left,
            CompareSide::Right => &right,
        };
        refuse_archive_change(target)?;
        let (left_vfs, right_vfs) = (self.vfs(&left)?, self.vfs(&right)?);
        let cancel = call_token();
        let (left_side, right_side) = (
            Side {
                vfs: &*left_vfs,
                path: &left,
            },
            Side {
                vfs: &*right_vfs,
                path: &right,
            },
        );
        let mut session = save::load(left_side, right_side, &cancel)
            .await?
            .ok_or_else(|| not_editable(target, "it is binary or too large to compare by line"))?;
        for (side, expected) in [
            (CompareSide::Left, request.expect_left),
            (CompareSide::Right, request.expect_right),
        ] {
            let origin = session.origin(side);
            if !as_expected(origin, expected) {
                return Err(EngineError::Compare(CompareError::CompareChanged {
                    name: shown_path(&origin.path).display().to_string(),
                }));
            }
        }
        if let Some(reason) = session.read_only(to) {
            return Err(not_editable(target, read_only_reason(reason)));
        }
        let (left_text, right_text) = session.files();
        let diff = compare::diff_texts(left_text, right_text, &request.options).await?;
        let all = edit::blocks(&diff);
        let chosen = request
            .blocks
            .iter()
            .map(|&block| {
                all.get(block).cloned().ok_or(EngineError::Compare(
                    CompareError::CompareBlockNotFound { block },
                ))
            })
            .collect::<Result<Vec<_>, _>>()?;
        session.copy_blocks(&diff, &chosen, request.direction);
        if session.dirty(to) {
            let bytes = session.encoded(to).map_err(|_| {
                not_editable(target, "a copied line holds a character its encoding lacks")
            })?;
            let vfs = match to {
                CompareSide::Left => &left_vfs,
                CompareSide::Right => &right_vfs,
            };
            save::save(&**vfs, session.origin(to), &bytes, false).await?;
        }
        let comparison =
            compare::compare_files(left_side, right_side, &request.options, 0, &cancel).await?;
        Ok(Outcome::FileComparison(comparison))
    }

    /// The two files of the diff window as an [`EditSession`] ([`save::load`]): `None` when
    /// either is binary or too large to compare by line.
    ///
    /// # Errors
    ///
    /// Either file cannot be read, or `cancel` was cancelled.
    pub async fn edit_paths(
        &self,
        left: &VfsPath,
        right: &VfsPath,
        cancel: &CancellationToken,
    ) -> Result<Option<EditSession>, EngineError> {
        let (left_vfs, right_vfs) = (self.vfs(left)?, self.vfs(right)?);
        save::load(
            Side {
                vfs: &*left_vfs,
                path: left,
            },
            Side {
                vfs: &*right_vfs,
                path: right,
            },
            cancel,
        )
        .await
    }

    /// Writes `bytes` as the file of `origin` for the edit mode ([`save::save`]): refused with
    /// `compare_changed` when it changed since, unless `force`.
    ///
    /// # Errors
    ///
    /// `compare_changed`, `archive_read_only`, or what the file system answers.
    pub async fn save_compared(
        &self,
        origin: &Origin,
        bytes: &[u8],
        force: bool,
    ) -> Result<Origin, EngineError> {
        let vfs = self.vfs(&origin.path)?;
        save::save(&*vfs, origin, bytes, force).await
    }
}

/// The file is as a comparison reported it.
fn as_expected(origin: &Origin, expected: FileStamp) -> bool {
    origin.size == expected.size && origin.modified.and_then(unix_seconds) == expected.modified_unix
}

fn not_editable(path: &VfsPath, reason: &'static str) -> EngineError {
    EngineError::Compare(CompareError::CompareNotEditable {
        name: shown_path(path).display().to_string(),
        reason,
    })
}

fn read_only_reason(reason: ReadOnly) -> &'static str {
    match reason {
        ReadOnly::Archive => "it is inside an archive",
        ReadOnly::TooLarge => "it is larger than 4 MiB",
        ReadOnly::NotLossless => "written back it would not keep its bytes",
    }
}
