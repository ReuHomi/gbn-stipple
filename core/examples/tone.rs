//! Reproduce the two flat-field measurements from the guide.
use gbn_stipple::{Density, Initial, Settings, optimize};
fn mean(values: Vec<u8>) -> f64 {
    values.iter().map(|&v| v as u64).sum::<u64>() as f64 / values.len() as f64
}
fn main() {
    let settings = Settings {
        points: 1024,
        iterations: 6,
        initial: Initial::Stratified,
        ..Default::default()
    };
    println!("target,fixed,fixed_reconstruction,radius,matched,matched_reconstruction");
    for value in [63u8, 191] {
        let map = Density::new(192, 192, &vec![value; 192 * 192]).unwrap();
        let d = optimize::<f64>(&map, settings).unwrap();
        let (r, _) = d.match_radius(value as f64).unwrap();
        println!(
            "{value},{:.4},{:.4},{r:.6},{:.4},{:.4}",
            mean(d.preview(4, 1.68).unwrap()),
            mean(d.reconstruct()),
            mean(d.preview(4, r).unwrap()),
            mean(d.reconstruct_matched(value as f64).unwrap())
        );
    }
}
