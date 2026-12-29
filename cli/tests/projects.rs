use image::{ImageEncoder, codecs::jpeg::JpegEncoder};
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Case(PathBuf);
impl Case {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("gbn-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn command(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_gbn-stipple-cli"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
    fn run(&self, args: &[&str]) -> Output {
        let out = self.command(args);
        assert!(
            out.status.success(),
            "{args:?} {}",
            String::from_utf8_lossy(&out.stderr)
        );
        out
    }
    fn json(&self, name: &str) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.0.join(name)).unwrap()).unwrap()
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn both_precisions_round_trip_without_source() {
    for precision in ["f32", "f64"] {
        let c = Case::new(precision);
        let path = c.0.join("alpha.png");
        image::RgbaImage::from_fn(32, 24, |x, y| {
            image::Rgba([210, 36, 18, if x + y > 14 { 255 } else { 0 }])
        })
        .save(&path)
        .unwrap();
        let result = c.run(&[
            "alpha.png",
            "-o",
            "a.svg",
            "--project",
            "p.gbn.json",
            "--preview",
            "a.png",
            "--reconstruct",
            "ar.png",
            "-n",
            "64",
            "-i",
            "4",
            "--precision",
            precision,
            "--tone",
            "match",
            "--no-spectrum",
            "--progress",
        ]);
        assert!(String::from_utf8_lossy(&result.stderr).contains("100%"));
        assert!(c.json("diagnostics.json").get("spectrum").is_none());
        assert_eq!(c.json("p.gbn.json")["precision"], precision);
        fs::remove_file(path).unwrap();
        c.run(&["render", "p.gbn.json", "-o", "b.svg"]);
        c.run(&["render", "p.gbn.json", "-o", "b.png"]);
        c.run(&["reconstruct", "p.gbn.json", "-o", "br.png"]);
        for suffix in [".svg", ".png", "r.png"] {
            assert_eq!(
                fs::read(c.0.join(format!("a{suffix}"))).unwrap(),
                fs::read(c.0.join(format!("b{suffix}"))).unwrap()
            );
        }
        c.run(&["analyze", "p.gbn.json", "--spectrum", "-o", "analysis.json"]);
        assert!(c.json("analysis.json")["spectrum"]["low_frequency_power"].is_number());
        c.run(&[
            "render",
            "p.gbn.json",
            "--width-px",
            "160",
            "-o",
            "scaled.png",
        ]);
        assert_eq!(
            image::image_dimensions(c.0.join("scaled.png")).unwrap(),
            (160, 120)
        );
    }
}

#[test]
fn jpeg_orientation_and_preview() {
    let c = Case::new("jpeg");
    let mut jpg = JpegEncoder::new(fs::File::create(c.0.join("photo.jpg")).unwrap());
    // Little-endian TIFF with one Orientation SHORT, value 6 (clockwise).
    jpg.set_exif_metadata(vec![
        73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
    ])
    .unwrap();
    jpg.write_image(&[100; 48 * 24 * 3], 48, 24, image::ExtendedColorType::Rgb8)
        .unwrap();
    c.run(&[
        "sample",
        "photo.jpg",
        "-o",
        "p.json",
        "-n",
        "32",
        "-i",
        "2",
        "--report",
        "report.json",
    ]);
    let p = c.json("p.json");
    assert_eq!(p["original"], serde_json::json!([24, 48]));
    assert_eq!(p["points"].as_array().unwrap().len(), 32);
    assert!(c.json("report.json").get("spectrum").is_none());
    c.run(&[
        "preview",
        "photo.jpg",
        "--max-side",
        "30",
        "--scale",
        "2",
        "-n",
        "20",
        "-i",
        "1",
    ]);
    assert_eq!(
        image::image_dimensions(c.0.join("preview.png")).unwrap(),
        (30, 60)
    );
}

#[test]
fn rgb_fixed_radius_and_invalid_projects() {
    let c = Case::new("rgb");
    image::RgbImage::from_pixel(32, 32, image::Rgb([155, 155, 155]))
        .save(c.0.join("x.png"))
        .unwrap();
    c.run(&[
        "sample",
        "x.png",
        "--tone",
        "match",
        "--radius",
        "1.5",
        "-i",
        "3",
        "-o",
        "p.json",
        "--report",
        "r.json",
        "--spectrum",
    ]);
    let p = c.json("p.json");
    assert_eq!(p["radius"], 1.5);
    let report = c.json("r.json");
    assert!((report["estimated_gray"].as_f64().unwrap() - 155.).abs() < 8.);
    assert!(report["spectrum"].is_object());
    assert!(
        !c.command(&["sample", "x.png", "-o", "./x.png"])
            .status
            .success()
    );
    for invalid in [
        serde_json::json!({"version":999}),
        serde_json::json!({"points":[[0,0],[33,0]]}),
        serde_json::json!({"height":0}),
    ] {
        let mut bad = p.clone();
        for (key, value) in invalid.as_object().unwrap() {
            bad[key] = value.clone();
        }
        fs::write(c.0.join("bad.json"), bad.to_string()).unwrap();
        assert!(
            !c.command(&["render", "bad.json", "-o", "bad.png"])
                .status
                .success()
        );
        assert!(!c.0.join("bad.png").exists());
    }
}
