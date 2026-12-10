//! External rclone jobs only operate on ordinary local backends.

use super::*;

impl Queue {
    pub(super) fn rclone_backends(
        &self,
        spec: &crate::rclone::Spec,
    ) -> Result<((BackendId, Backend), Backend), OpsError> {
        spec.check_local()?;
        Ok((
            (BackendId::Local, self.backend(&BackendId::Local)?),
            self.backend(&BackendId::Local)?,
        ))
    }
}
