//! Reproduce the single-core uniform-field experiment.
use gbn_stipple::{Density, Settings, optimize};
use std::time::Instant;
#[path = "../src/report.rs"]
mod report;

fn measure<T: num_traits::Float>(sigma: f64) {
    let field = Density::new(200, 200, &[128; 40000]).unwrap();
    let settings = Settings {
        sigma,
        iterations: 10000,
        ..Default::default()
    };
    let start = Instant::now();
    let d = optimize::<T>(&field, settings).unwrap();
    let seconds = start.elapsed().as_secs_f64();
    let mut report = report::diagnostics(&d, settings, seconds, true);
    report["image"] = "200x200 uniform gray 128".into();
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("f32") => measure::<f32>(0.84),
        Some("f64") => measure::<f64>(0.70),
        _ => panic!("Specify f32 or f64"),
    }
}
