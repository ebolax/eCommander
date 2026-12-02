//! `Engine::dispatch` for the `secrets` group (`registry/secrets.rs`).

/// The `secrets` group's arms, in the order of its rows (`dispatch/arms.rs`).
macro_rules! arms {
    ($next:ident, $state:tt, $self:ident, { $($done:tt)* }) => {
        $next! { $state, $self, { $($done)*
            Command::ImportKey(crate::ImportKeyRequest {
                connection_id,
                path,
                passphrase,
            }) => {
                $self.import_key(connection_id, &path, passphrase.as_ref())
                    .await
            }
        } }
    };
}
pub(crate) use arms;
