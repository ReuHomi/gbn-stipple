//! Compare the two precision modes at the same width, then vary width.
use gbn_stipple::{Density, Settings, optimize};

fn main() {
    let gray = Density::new(200, 200, &[128; 40000]).unwrap();
    println!("precision,sigma,points,iterations,average_neighbors,rebuild_count");
    for sigma in [0.67, 0.70, 0.78] {
        let settings = Settings {
            sigma,
            iterations: 500,
            ..Default::default()
        };
        let f = optimize::<f32>(&gray, settings).unwrap();
        let d = optimize::<f64>(&gray, settings).unwrap();
        println!(
            "f32,{sigma:.2},10000,500,{:.3},{}",
            f.average_neighbors, f.rebuilds
        );
        println!(
            "f64,{sigma:.2},10000,500,{:.3},{}",
            d.average_neighbors, d.rebuilds
        );
    }
}
