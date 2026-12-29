use png::{BitDepth, ColorType};
use std::{error::Error, fs::File, io::BufWriter, path::Path};

pub fn write(path: &Path, w: usize, h: usize, data: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut out = BufWriter::new(File::create(path)?);
    let mut encoder = png::Encoder::new(&mut out, w.try_into()?, h.try_into()?);
    encoder.set_color(ColorType::Grayscale);
    encoder.set_depth(BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()?;
    std::io::Write::flush(&mut out)?;
    Ok(())
}
