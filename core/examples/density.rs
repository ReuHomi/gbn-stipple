//! Send a scalar field directly to the solver and write its coordinates to stdout.
use gbn_stipple::{Density, Layout, Settings, optimize};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (w, h) = (96, 64);
    let weights: Vec<f64> = (0..w * h)
        .map(|i| {
            let x = (i % w) as f64 / 24. - 2.;
            let y = (i / w) as f64 / 16. - 2.;
            0.05 + (-(x * x + y * y)).exp()
        })
        .collect();
    let field = Density::from_weights(w, h, &weights)?;
    let dots = optimize::<f64>(
        &field,
        Settings {
            points: 800,
            iterations: 500,
            ..Default::default()
        },
    )?;
    let layout = Layout::new(&dots, 0.4, Some(160.), 8., Some(0.6))?;
    layout.csv(std::io::stdout().lock())?;
    Ok(())
}
