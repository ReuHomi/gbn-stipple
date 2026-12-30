//! Compare starting positions on a flat field. Print one CSV row per run.
use gbn_stipple::{Density, Initial, Settings, optimize, spectrum};

fn main() {
    let field = Density::new(100, 100, &[128; 10000]).unwrap();
    println!("initial,seed,iterations,low_frequency_power,peak_power,peak_anisotropy,rebuilds");
    for initial in [Initial::Random, Initial::Stratified] {
        for seed in [42, 7] {
            for iterations in [12, 50, 100, 250, 500, 1000, 2000] {
                let settings = Settings {
                    points: 2500,
                    iterations,
                    seed,
                    initial,
                    ..Default::default()
                };
                let d = optimize::<f64>(&field, settings).unwrap();
                let s = spectrum(&d);
                // Average the annuli from 0.9 to 1.1 cycles per spacing.
                let ring = |v: &[f64]| {
                    let bins: Vec<_> = (0..v.len())
                        .filter(|&k| (0.9..=1.1).contains(&((k + 1) as f64 * s.bin_width)))
                        .collect();
                    bins.iter().map(|&k| v[k]).sum::<f64>() / bins.len() as f64
                };
                println!(
                    "{},{seed},{iterations},{:.2e},{:.2},{:.2},{}",
                    format!("{initial:?}").to_lowercase(),
                    s.low_frequency_power,
                    ring(&s.radial_power),
                    ring(&s.anisotropy),
                    d.rebuilds
                );
            }
        }
    }
}
