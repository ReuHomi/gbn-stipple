//! Plot the radial DFT curves from the two benchmark reports.
use serde_json::Value;
use std::{fmt::Write, fs};

fn main() {
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 900 370" width="900" height="370" font-family="sans-serif" font-size="14" fill="#243345">
<rect width="900" height="370" fill="#fafafa"/>
<text x="34" y="35" font-size="20" font-weight="bold">Radial power after 10,000 passes</text>
<text x="34" y="58">Uniform gray · 10,000 points · logarithmic scale</text>
<rect x="80" y="82" width="130" height="216" fill="#e7f1ee"/>"##,
    );
    let y = |p: f64| 82. + (1. - p.max(1e-10).log10()) * 216. / 11.;
    for e in [-10, -8, -6, -4, -2, 0] {
        let cy = y(10f64.powi(e));
        writeln!(svg,r##"<path d="M80 {cy}H860" stroke="#d2d9df"/><text x="67" y="{}" text-anchor="end">1e{e}</text>"##,cy+5.).unwrap();
    }
    for k in 0..=6 {
        let x = 80 + 130 * k;
        writeln!(
            svg,
            r#"<text x="{x}" y="320" text-anchor="middle">{:.2}</text>"#,
            k as f64 / 4.
        )
        .unwrap();
    }
    for (label, color, x) in [("f64", "#116958", 545), ("f32", "#b34c28", 720)] {
        let json: Value =
            serde_json::from_slice(&fs::read(format!("benchmarks/{label}.json")).unwrap()).unwrap();
        let width = json["spectrum"]["bin_width"].as_f64().unwrap();
        writeln!(svg,r#"<path d="M{x} 43h28" stroke="{color}" stroke-width="3"/><text x="{}" y="48">{label} · σ = {:.2}</text><polyline fill="none" stroke="{color}" stroke-width="2" points=""#,x+36,json["sigma"].as_f64().unwrap()).unwrap();
        for (k, p) in json["spectrum"]["radial_power"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
        {
            write!(
                svg,
                "{:.2},{:.2} ",
                80. + 520. * width * (k + 1) as f64,
                y(p.as_f64().unwrap())
            )
            .unwrap();
        }
        svg.push_str("\"/>\n");
    }
    svg.push_str(r#"<text x="470" y="351" text-anchor="middle">Frequency (cycles per nominal spacing)</text></svg>"#);
    fs::write("assets/spectrum.svg", svg).unwrap();
}
