//! Compare two nonuniform fields differing only in the center pixel.
use gbn_stipple::{Density, Initial, Settings, optimize};
use std::time::Instant;
fn main() {
    let settings = Settings {
        points: 1024,
        iterations: 6,
        initial: Initial::Stratified,
        ..Default::default()
    };
    println!("round,center,seconds,pixel_visits,average_neighbors,rebuilds");
    for i in 0..6 {
        for value in if i % 2 == 0 { [129, 254] } else { [254, 129] } {
            let mut image = [128; 192 * 192];
            image[96 * 192 + 96] = value;
            let map = Density::new(192, 192, &image).unwrap();
            let start = Instant::now();
            let result = optimize::<f64>(&map, settings).unwrap();
            let seconds = start.elapsed().as_secs_f64();
            println!(
                "{i},{value},{seconds:.6},{},{:.3},{}",
                result.pixel_visits, result.average_neighbors, result.rebuilds
            );
        }
    }
}
