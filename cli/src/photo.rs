use crate::{Result, output::at};
use image::{DynamicImage, GrayImage, ImageDecoder, ImageReader, Limits, imageops::FilterType};
use std::path::Path;

pub struct Photo {
    pub gray: GrayImage,
    pub original: [u32; 2],
    pub mean: f64,
    pub mask: Option<gbn_stipple::Mask>,
}

fn linear(v: u8) -> f64 {
    let x = v as f64 / 255.;
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

fn encoded(v: f64) -> u8 {
    let y = if v <= 0.0031308 {
        12.92 * v
    } else {
        1.055 * v.powf(1. / 2.4) - 0.055
    };
    (y * 255.).round() as u8
}

fn grayscale(image: DynamicImage, background: u8) -> GrayImage {
    match image {
        DynamicImage::ImageLuma8(gray) => gray,
        // Keep the previous high-byte convention for grayscale PNGs.
        DynamicImage::ImageLuma16(gray) => {
            GrayImage::from_fn(gray.width(), gray.height(), |x, y| {
                image::Luma([(gray[(x, y)][0] >> 8) as u8])
            })
        }
        other => {
            let lut: [f64; 256] = std::array::from_fn(|i| linear(i as u8));
            let bg = linear(background);
            let rgba = other.into_rgba8();
            GrayImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                let [r, g, b, alpha] = rgba[(x, y)].0;
                let l =
                    0.2126 * lut[r as usize] + 0.7152 * lut[g as usize] + 0.0722 * lut[b as usize];
                image::Luma([encoded(bg + (l - bg) * (alpha as f64 / 255.))])
            })
        }
    }
}

pub fn load(path: &Path, background: u8, max_side: u32) -> Result<Photo> {
    let mut reader = at(path, ImageReader::open(path))?.with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = at(path, reader.into_decoder())?;
    let (w, h) = decoder.dimensions();
    if !(1..=67_108_864).contains(&(w as u64 * h as u64)) {
        return Err("Use an image of at most 64 megapixels".into());
    }
    let orientation = decoder.orientation()?;
    let mut decoded = at(path, DynamicImage::from_decoder(decoder))?;
    decoded.apply_orientation(orientation);
    let mut gray = grayscale(decoded, background);
    let original = [gray.width(), gray.height()];
    let mean = crate::mean_gray(&gray);
    let longest = gray.width().max(gray.height());
    if max_side > 0 && longest > max_side {
        let scaled = |v: u32| ((v as f64 * max_side as f64 / longest as f64).round() as u32).max(1);
        gray = image::imageops::resize(
            &gray,
            scaled(gray.width()),
            scaled(gray.height()),
            FilterType::Triangle,
        );
    }
    Ok(Photo {
        gray,
        original,
        mean,
        mask: None,
    })
}

impl Photo {
    pub fn apply_mask(&mut self, path: &Path) -> Result<()> {
        let source = load(path, 0, 0)?;
        if source.original != self.original {
            return Err("Mask and source must have equal oriented dimensions".into());
        }
        let (w, h) = self.gray.dimensions();
        let scaled = image::imageops::resize(&source.gray, w, h, FilterType::Nearest);
        let allowed: Vec<bool> = scaled.iter().map(|&v| v >= 128).collect();
        for (pixel, &inside) in self.gray.iter_mut().zip(&allowed) {
            if !inside {
                *pixel = 255;
            }
        }
        self.mean = crate::mean_gray(&self.gray);
        self.mask = Some(gbn_stipple::Mask::new(w as usize, h as usize, &allowed)?);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transparent_pixels_and_neutral_grays() {
        let rgba = image::RgbaImage::from_raw(
            4,
            1,
            vec![255, 0, 0, 0, 0, 0, 0, 128, 90, 90, 90, 255, 255, 0, 0, 255],
        )
        .unwrap();
        let pixels = grayscale(rgba.clone().into(), 255);
        assert_eq!(pixels.as_raw(), &[255, 187, 90, 127]);
        assert_eq!(grayscale(rgba.into(), 0)[(0, 0)][0], 0);
    }
}
