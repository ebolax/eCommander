//! Finder icons rasterized on the icon loader's thread, without touching windows or views.

#![allow(
    unsafe_code,
    reason = "AppKit image representation and typed PNG encoding"
)]

use std::path::Path;

use objc2::{AnyThread, rc::autoreleasepool};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString, NSURL};

// Two physical pixels per logical pixel keep the list's 16-point icons sharp on Retina.
const SIDE: u32 = 32;

/// The actual file's icon, including custom folders, aliases and application bundles.
pub fn for_file(path: &Path) -> Option<image::RgbaImage> {
    autoreleasepool(|_| {
        let url = NSURL::from_file_path(path)?;
        let path = url.path()?;
        rasterize(&NSWorkspace::sharedWorkspace().iconForFile(&path))
    })
}

/// A type icon for a nonlocal entry or the synthetic parent folder, without file access.
#[allow(
    deprecated,
    reason = "iconForFileType accepts extensions and UTIs without another framework"
)]
pub fn for_type(extension: &str) -> Option<image::RgbaImage> {
    autoreleasepool(|_| {
        rasterize(&NSWorkspace::sharedWorkspace().iconForFileType(&NSString::from_str(extension)))
    })
}

fn rasterize(icon: &NSImage) -> Option<image::RgbaImage> {
    let mut rect = NSRect::new(NSPoint::ZERO, NSSize::new(SIDE as f64, SIDE as f64));
    // SAFETY: The proposed rectangle is valid for this call; no context or hints are borrowed.
    let cg_image = unsafe { icon.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg_image);
    // PNG encoding handles AppKit's premultiplied alpha and bitmap row ordering. Iced needs
    // straight RGBA, so do not hand its renderer AppKit's raw bitmap bytes.
    // SAFETY: The empty properties dictionary contains no incorrectly typed values.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }?;
    image::load_from_memory_with_format(&png.to_vec(), image::ImageFormat::Png)
        .ok()
        .map(|image| {
            image::imageops::resize(
                &image.into_rgba8(),
                SIDE,
                SIDE,
                image::imageops::FilterType::Lanczos3,
            )
        })
}

#[cfg(test)]
#[path = "file_icons_tests.rs"]
mod tests;
