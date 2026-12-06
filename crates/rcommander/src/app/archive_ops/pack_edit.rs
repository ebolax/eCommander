//! Pack draft edits keep encryption secrets out of settings and clear them for other formats.

use super::{ArchiveMsg, FormatChoice, PackDialog, PackOption, Typed};
use rc_vault::ExposeSecret as _;

pub(super) fn supports_password(pack: &PackDialog) -> bool {
    !pack.adding
        && matches!(
            pack.settings.format,
            rc_engine::PackFormat::Zip | rc_engine::PackFormat::SevenZ
        )
}

pub(super) fn passwords_match(pack: &PackDialog) -> bool {
    pack.password.expose_secret() == pack.password_confirm.expose_secret()
}

/// An edit in the pack dialog. A new format changes the archive's ending with it.
pub(super) fn edit_pack(pack: &mut PackDialog, message: ArchiveMsg) {
    let settings = &mut pack.settings;
    match message {
        ArchiveMsg::PackPassword(typed) => pack.password = typed,
        ArchiveMsg::PackPasswordConfirm(typed) => pack.password_confirm = typed,
        ArchiveMsg::Name(name) => pack.name = name,
        ArchiveMsg::Format(FormatChoice(format)) => {
            let old = format!(".{}", settings.format.extension());
            if !settings.each_own_archive
                && let Some(stem) = pack.name.strip_suffix(&old)
            {
                pack.name = format!("{stem}.{}", format.extension());
            }
            settings.format = format;
            if !matches!(
                format,
                rc_engine::PackFormat::Zip | rc_engine::PackFormat::SevenZ
            ) {
                pack.password = Typed::from(String::new());
                pack.password_confirm = Typed::from(String::new());
            }
        }
        ArchiveMsg::Level(level) => settings.level = level.min(9),
        ArchiveMsg::Option(option, on) => match option {
            PackOption::Solid => settings.solid = on,
            PackOption::Recurse => settings.recurse = on,
            PackOption::KeepPaths => settings.keep_paths = on,
            PackOption::EachOwn => settings.each_own_archive = on,
            PackOption::DeleteSources => settings.delete_sources = on,
            PackOption::StoreLinks => settings.store_links = on,
        },
        _ => {}
    }
}

#[cfg(test)]
#[path = "pack_edit_tests.rs"]
mod tests;
