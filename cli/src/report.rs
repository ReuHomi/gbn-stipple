use gbn_stipple::{Distribution, Settings, cutoff, spectrum};
use num_traits::Float;
use serde_json::{Value, json};

pub fn spectral<T: Float>(d: &Distribution<T>) -> Value {
    let s = spectrum(d);
    json!({"low_frequency_power":s.low_frequency_power,"radial_power":s.radial_power,
            "anisotropy":s.anisotropy,"bin_width":s.bin_width,"low_bins":s.low_bins,"mode_counts":s.modes})
}

pub fn diagnostics<T: Float>(
    d: &Distribution<T>,
    settings: Settings,
    seconds: f64,
    measure: bool,
) -> Value {
    let mut report = json!({
        "width":d.width(), "height":d.height(),
        "points":settings.points,"iterations":settings.iterations,"seed":settings.seed,
        "precision":std::any::type_name::<T>(),"sigma":settings.sigma,
        "cutoff_sigma":cutoff::<T>().to_f64().unwrap(),
        "boundary":format!("{:?}",settings.boundary).to_lowercase(),
        "init":format!("{:?}",settings.initial).to_lowercase(),
        "runtime_seconds":seconds,"rebuild_count":d.rebuilds,"average_neighbors":d.average_neighbors,
        "pixel_visits":d.pixel_visits,
    });
    if measure {
        report["spectrum"] = spectral(d);
    }
    report
}
