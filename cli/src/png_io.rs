use crate::{Result, output::save};
use png::{BitDepth, ColorType};
use std::path::Path;

pub fn write(path: &Path, w: usize, h: usize, data: &[u8]) -> Result<()> {
    save(path, |out| {
        let mut encoder = png::Encoder::new(out, w.try_into()?, h.try_into()?);
        encoder.set_color(ColorType::Grayscale);
        encoder.set_depth(BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(data)?;
        writer.finish()?;
        Ok(())
    })
}
