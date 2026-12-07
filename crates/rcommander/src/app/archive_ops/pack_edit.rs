//! Pack draft edits keep encryption secrets out of settings and clear them for other formats.

use super::{ArchiveMsg, FormatChoice, PackDialog, PackOption, Typed};
use rc_vault::ExposeSecret as _;

pub(super) fn normalize_settings(settings: &mut rc_engine::PackSettings, sources: usize) {
    if settings.format == rc_engine::PackFormat::Gzip && sources > 1 {
        settings.each_own_archive = true;
    }
    if settings.format == rc_engine::PackFormat::Rar {
        settings.level = settings.level.min(5);
    }
}

pub(super) fn supports_password(pack: &PackDialog) -> bool {
    !pack.adding && pack.settings.format.supports_password()
}

pub(super) fn password_valid(pack: &PackDialog) -> bool {
    pack.settings
        .format
        .valid_password(pack.password.expose_secret())
}

pub(super) fn ready(pack: &PackDialog) -> bool {
    passwords_match(pack) && password_valid(pack) && selection_valid(pack)
}

pub(super) fn passwords_match(pack: &PackDialog) -> bool {
    pack.password.expose_secret() == pack.password_confirm.expose_secret()
}

pub(super) fn selection_valid(pack: &PackDialog) -> bool {
    let gzip_valid = pack.settings.format != rc_engine::PackFormat::Gzip
        || pack.sources.len() == 1
        || pack.settings.each_own_archive;
    gzip_valid
        && (pack.volume_size_mib.trim().is_empty()
            || (supports_password(pack)
                && volume_bytes(&pack.volume_size_mib).is_some()
                && (pack.settings.each_own_archive
                    || pack
                        .name
                        .trim()
                        .to_ascii_lowercase()
                        .ends_with(&format!(".{}", pack.settings.format.extension())))))
}

fn volume_bytes(value: &str) -> Option<u64> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|&size| size > 0)?
        .checked_mul(1 << 20)
}

pub(super) async fn output_exists(
    path: &std::path::Path,
    settings: rc_engine::PackSettings,
) -> std::io::Result<bool> {
    let rar = settings.format == rc_engine::PackFormat::Rar;
    if settings.each_own_archive || (!rar && settings.volume_size.is_none()) {
        return tokio::fs::try_exists(path).await;
    }
    if rar && tokio::fs::try_exists(path).await? {
        return Ok(true);
    }
    let Some(base) = path.file_name().and_then(|name| name.to_str()) else {
        return Ok(false);
    };
    let mut folder =
        tokio::fs::read_dir(path.parent().unwrap_or(std::path::Path::new("."))).await?;
    while let Some(entry) = folder.next_entry().await? {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if (rar && settings.format.is_volume(&entry.path(), path))
            || name.rsplit_once('.').is_some_and(|(stem, digits)| {
                stem.eq_ignore_ascii_case(base)
                    && digits.len() >= 3
                    && digits.bytes().all(|byte| byte.is_ascii_digit())
            })
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// An edit in the pack dialog. A new format changes the archive's ending with it.
pub(super) fn edit_pack(pack: &mut PackDialog, message: ArchiveMsg) {
    let settings = &mut pack.settings;
    match message {
        ArchiveMsg::VolumeSize(value) => {
            settings.volume_size = volume_bytes(&value);
            pack.volume_size_mib = value;
        }
        ArchiveMsg::PackPassword(typed) => pack.password = typed,
        ArchiveMsg::PackPasswordConfirm(typed) => pack.password_confirm = typed,
        ArchiveMsg::Name(name) => pack.name = name,
        ArchiveMsg::Format(FormatChoice(format)) => {
            let old = format!(".{}", settings.format.extension());
            if !settings.each_own_archive
                && let Some(stem) = pack.name.strip_suffix(&old).map(str::to_owned)
            {
                pack.name = format!("{stem}.{}", format.extension());
                // Gzip preserves the source's complete filename, including its extension.
                if format == rc_engine::PackFormat::Gzip && pack.sources.len() == 1 {
                    let source = std::path::Path::new(&pack.sources[0]);
                    if std::path::Path::new(&stem).file_name() == source.file_stem() {
                        pack.name = std::path::Path::new(&stem)
                            .with_file_name(format!(
                                "{}.gz",
                                source.file_name().unwrap_or_default().to_string_lossy()
                            ))
                            .display()
                            .to_string();
                    }
                }
            }
            settings.format = format;
            if format == rc_engine::PackFormat::Rar {
                settings.level = settings.level.min(5);
            }
            if format == rc_engine::PackFormat::Gzip && pack.sources.len() > 1 {
                settings.each_own_archive = true;
                pack.name = pack.base.path.display().to_string();
            }
            if !matches!(
                format,
                rc_engine::PackFormat::Zip
                    | rc_engine::PackFormat::SevenZ
                    | rc_engine::PackFormat::Rar
            ) {
                pack.password = Typed::from(String::new());
                pack.password_confirm = Typed::from(String::new());
                pack.volume_size_mib.clear();
                settings.volume_size = None;
            }
        }
        ArchiveMsg::Level(level) => {
            settings.level = level.min(if settings.format == rc_engine::PackFormat::Rar {
                5
            } else {
                9
            })
        }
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
