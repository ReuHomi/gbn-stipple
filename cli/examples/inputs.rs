//! Draw the original grayscale studies used in the gallery.
use std::{f64::consts::TAU, path::Path};

fn save(name: &str, w: usize, h: usize, gray: &[u8]) {
    let path = format!("assets/{name}-input.png");
    let mut enc = png::Encoder::new(
        std::fs::File::create(Path::new(&path)).unwrap(),
        w as u32,
        h as u32,
    );
    enc.set_color(png::ColorType::Grayscale);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(gray).unwrap();
}

fn knot() {
    const SIZE: usize = 224;
    let mut depth = vec![-1000.; SIZE * SIZE];
    let mut image = vec![255; SIZE * SIZE];
    for i in 0..4000 {
        let t = i as f64 * TAU / 4000.;
        let x = 112. + 29. * (t.sin() + 2. * (2. * t).sin());
        let y = 120. + 29. * (t.cos() - 2. * (2. * t).cos());
        let z = 36. * (3. * t).sin();
        let r = 19.;
        for row in (y - r) as usize..((y + r).ceil() as usize).min(SIZE) {
            for col in (x - r) as usize..((x + r).ceil() as usize).min(SIZE) {
                let dx = (col as f64 + 0.5 - x) / r;
                let dy = (row as f64 + 0.5 - y) / r;
                let dz = (1. - dx * dx - dy * dy).sqrt();
                let k = row * SIZE + col;
                if z + r * dz > depth[k] {
                    depth[k] = z + r * dz;
                    let light = (-0.48 * dx - 0.64 * dy + 0.60 * dz).max(0.);
                    let shine = (-0.268 * dx - 0.358 * dy + 0.894 * dz).max(0.).powi(21);
                    image[k] =
                        (22. + 154. * light + 52. * shine + 30. * (1. - dz).powi(3) + z * 0.33)
                            as u8;
                }
            }
        }
    }
    save("knot", SIZE, SIZE, &image);
}

fn dusk() {
    let (w, h) = (320, 180);
    let mut image = vec![0; w * h];
    for (i, g) in image.iter_mut().enumerate() {
        let x = (i % w) as f64;
        let y = (i / w) as f64;
        let mut gray = 93. + 1.40 * y;
        if (x - 210.).hypot(y - 62.) < 36. {
            gray = 255.;
        }
        for layer in 0..5 {
            let j = layer as f64;
            let ridge = 89.
                + 17. * j
                + 17. * (x * 0.024 + 2.3 * j).sin()
                + 6. * (x * 0.055 + j).cos()
                + 2. * (x * 0.16 + j).sin()
                + 1.1 * (x * 0.41 + 2. * j).cos();
            if y > ridge {
                gray = 149. - j * 33. + (y - ridge) * 0.56;
            }
        }
        *g = gray as u8;
    }
    save("dusk", w, h, &image);
}
fn main() {
    knot();
    dusk();
}
