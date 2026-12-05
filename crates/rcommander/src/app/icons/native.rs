//! Adapt the platform's owned pixels to the existing bounded icon loader.

use super::{key::IconKey, loader::IconProvider, pixels::Rgba};
use crate::platform::file_icons;

pub struct Provider;

impl IconProvider for Provider {
    fn load(&self, key: &IconKey) -> Option<Rgba> {
        let image = match key {
            IconKey::Folder => file_icons::for_type("public.folder"),
            IconKey::Ext(extension) => file_icons::for_type(extension),
            IconKey::File(path) => file_icons::for_file(path),
        }?;
        Some(Rgba {
            width: image.width(),
            height: image.height(),
            pixels: image.into_raw(),
        })
    }
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
