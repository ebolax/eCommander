use super::*;
use image::{ImageEncoder, Rgba, RgbaImage, codecs::png::PngEncoder};
use objc2_foundation::NSData;

#[test]
fn appkit_rasterization_preserves_color_alpha_and_row_orientation() {
    autoreleasepool(|_| {
        // An asymmetric fixture catches upside-down rows and premultiplied-alpha mistakes
        // without relying on IconServices, which is restricted in the command sandbox.
        let mut source = RgbaImage::new(SIDE, SIDE);
        source.put_pixel(8, 4, Rgba([255, 0, 0, 128]));
        source.put_pixel(8, 27, Rgba([0, 0, 255, 255]));
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(source.as_raw(), SIDE, SIDE, image::ExtendedColorType::Rgba8)
            .expect("fixture PNG");
        let icon = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(&png))
            .expect("AppKit fixture image");
        let result = rasterize(&icon).expect("RGBA raster");
        assert_eq!(result.dimensions(), (SIDE, SIDE));
        assert_eq!(result.get_pixel(8, 4).0, [255, 0, 0, 128]);
        assert_eq!(result.get_pixel(8, 27).0, [0, 0, 255, 255]);
        assert_eq!(result.get_pixel(0, 0).0, [0, 0, 0, 0]);
    });
}
