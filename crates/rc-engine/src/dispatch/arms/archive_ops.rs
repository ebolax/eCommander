//! `Engine::dispatch` for the `archive_ops` group (`registry/archive_ops.rs`).

/// The `archive_ops` group's arms, in the order of its rows (`dispatch/arms.rs`).
macro_rules! arms {
    ($next:ident, $state:tt, $self:ident, { $($done:tt)* }) => {
        $next! { $state, $self, { $($done)*
            Command::ArchiveAdd {
                panel,
                sources,
                target,
                settings,
                options,
            } => {
                $self.archive_add(panel, &sources, target.as_deref(), settings, options).await
            }
            Command::ArchiveDelete {
                panel,
                entries,
                options,
            } => $self.archive_delete(panel, &entries, options).await,
            Command::ArchiveExtract {
                panel,
                target_panel,
                archives,
                target,
                settings,
                options,
            } => {
                $self.archive_extract(panel, target_panel, &archives, target.as_deref(), settings, options).await
            }
            Command::ArchiveExtractHere {} => {
                $self.publish(crate::EngineEvent::WindowRow { name: "archive.extract_here".into() });
                Ok(Outcome::Panel($self.snapshot(None)))
            }
            Command::ArchivePack {
                password,
                panel,
                target_panel,
                sources,
                target,
                settings,
                options,
            } => {
                $self.archive_pack(panel, target_panel, &sources, target.as_deref(), settings, options, password.as_ref()).await
            }
            Command::ArchivePackHere {} => {
                $self.publish(crate::EngineEvent::WindowRow { name: "archive.pack_here".into() });
                Ok(Outcome::Panel($self.snapshot(None)))
            }
            Command::ArchivePassword { job, password } => {
                $self.archive_password(job, password.as_ref())
            }
        } }
    };
}
pub(crate) use arms;
