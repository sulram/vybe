//! The icon of a window, from a PNG the program carries.

use winit::window::{Icon, WindowAttributes};

/// `attributes` with the icon of `png` on the title bar and, on Windows,
/// on the task bar and the switcher, which take a larger one of their own.
pub fn with_icon(attributes: WindowAttributes, png: &[u8]) -> WindowAttributes {
    #[cfg(windows)]
    let attributes = {
        use winit::platform::windows::WindowAttributesExtWindows;
        attributes.with_taskbar_icon(icon(png))
    };
    attributes.with_window_icon(icon(png))
}

/// A window's icon from a PNG: what Windows and Linux show on the title bar,
/// the task bar and the switcher. macOS shows the application's icon and
/// leaves this out. None for a file that is no PNG of 8 bits a channel.
pub fn icon(png: &[u8]) -> Option<Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    // Grey, a palette and no alpha all come out as red, green, blue, alpha.
    decoder.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = decoder.read_info().ok()?;
    let mut pixels = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut pixels).ok()?;
    let rgba = match frame.color_type {
        png::ColorType::Rgba => pixels[..frame.buffer_size()].to_vec(),
        png::ColorType::GrayscaleAlpha => pixels[..frame.buffer_size()]
            .chunks(2)
            .flat_map(|ga| [ga[0], ga[0], ga[0], ga[1]])
            .collect(),
        _ => return None,
    };
    Icon::from_rgba(rgba, frame.width, frame.height).ok()
}

#[cfg(test)]
mod tests {
    use super::icon;

    #[test]
    fn a_png_is_an_icon_and_other_bytes_are_none() {
        // One white pixel, of the smallest PNG there is.
        let mut png = Vec::new();
        let mut encoder = png::Encoder::new(&mut png, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&[255, 255, 255]))
            .expect("the picture is written");
        assert!(icon(&png).is_some());
        assert!(icon(b"not a picture").is_none());
    }
}
