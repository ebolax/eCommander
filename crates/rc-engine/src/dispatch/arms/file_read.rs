//! `Engine::dispatch` for the `file_read` group (`registry/file_read.rs`).

/// The `file_read` group's arms, in the order of its rows (`dispatch/arms.rs`).
macro_rules! arms {
    ($next:ident, $state:tt, $self:ident, { $($done:tt)* }) => {
        $next! { $state, $self, { $($done)*
            Command::ReadHex(request) => $self.read_hex(request).await,
            Command::ReadText(request) => $self.read_text(request).await,
        } }
    };
}
pub(crate) use arms;
