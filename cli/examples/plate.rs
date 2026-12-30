//! Source and placement stencil for the print calibration example.
use image::{GrayImage, Luma};

fn main() -> image::ImageResult<()> {
    let mut gray = GrayImage::new(200, 200);
    let mut mask = GrayImage::new(200, 200);
    for (x, y, pixel) in gray.enumerate_pixels_mut() {
        let dx = x as f64 - 99.5;
        let dy = y as f64 - 99.5;
        let r = dx.hypot(dy);
        let angle = dy.atan2(dx);
        let phase = 9. * angle - 0.105 * r;
        let shade = if (18.0..86.0).contains(&r) {
            0.5 + 0.5 * (phase + 0.65).cos()
        } else {
            0.55
        };
        *pixel = Luma([(36. + 150. * shade) as u8]);
        let petal = (phase.cos() + 1.) / 2.;
        let inside = (r > 19. && r < 85. && petal > 0.14 + 0.62 * ((r - 53.) / 34.).powi(4))
            || (89.0..96.).contains(&r)
            || (9.0..15.).contains(&r);
        mask[(x, y)] = Luma([if inside { 255 } else { 0 }]);
    }
    gray.save("assets/plate/source.png")?;
    mask.save("assets/plate/mask.png")?;
    Ok(())
}
