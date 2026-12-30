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

#[test]
fn saved_mask_and_strict_export_without_source() {
    let c = Case::new("masked");
    image::GrayImage::new(40, 24)
        .save(c.0.join("source.png"))
        .unwrap();
    image::GrayImage::from_fn(40, 24, |x, _| image::Luma([if x < 20 { 255 } else { 0 }]))
        .save(c.0.join("mask.png"))
        .unwrap();
    c.run(&[
        "sample",
        "source.png",
        "--mask",
        "mask.png",
        "--mask-inset",
        "1",
        "--max-side",
        "20",
        "-n",
        "16",
        "-i",
        "5",
        "-o",
        "p.json",
    ]);
    let p = c.json("p.json");
    assert_eq!(p["version"], 3);
    assert_eq!(p["init"], "random");
    assert_eq!(p["mask"]["bytes"].as_array().unwrap().len(), 30);
    for path in ["source.png", "mask.png"] {
        fs::remove_file(c.0.join(path)).unwrap();
    }
    c.run(&[
        "render",
        "p.json",
        "--width-mm",
        "120",
        "--margin-mm",
        "10",
        "--diameter-mm",
        "1",
        "--report",
        "check.json",
        "-o",
        "dots.csv",
    ]);
    assert_eq!(c.json("check.json")["outside_mask"], 0);
    let csv = fs::read_to_string(c.0.join("dots.csv")).unwrap();
    assert_eq!(csv.lines().count(), 17);
    for line in csv.lines().skip(1) {
        let x = line.split(',').nth(1).unwrap().parse::<f64>().unwrap();
        assert!((15.0..=55.0).contains(&x));
    }
    c.run(&[
        "analyze",
        "p.json",
        "--width-mm",
        "120",
        "--margin-mm",
        "10",
        "--diameter-mm",
        "1",
        "-o",
        "a.json",
    ]);
    assert_eq!(c.json("a.json")["radius"], 0.1);
    assert_eq!(c.json("a.json")["layout"], c.json("check.json"));
    let rejected = c.command(&[
        "render",
        "p.json",
        "--strict",
        "--min-distance-px",
        "50",
        "--report",
        "bad.json",
        "-o",
        "dots.csv",
    ]);
    assert!(!rejected.status.success());
    assert_eq!(c.json("bad.json")["violating_pairs"], 120);
    assert_eq!(fs::read_to_string(c.0.join("dots.csv")).unwrap(), csv);
    let mut unlabeled = p.clone();
    unlabeled.as_object_mut().unwrap().remove("init");
    fs::write(c.0.join("unlabeled.json"), unlabeled.to_string()).unwrap();
    assert!(
        !c.command(&["render", "unlabeled.json", "-o", "bad.svg"])
            .status
            .success()
    );
    let mut invalid = p;
    invalid["points"][0][0] = 12.into();
    fs::write(c.0.join("invalid.json"), invalid.to_string()).unwrap();
    assert!(
        !c.command(&["render", "invalid.json", "-o", "bad.svg"])
            .status
            .success()
    );
    assert!(!c.0.join("bad.svg").exists());
}

#[test]
fn batch_is_ordered_skips_mask_and_continues_after_decode_error() {
    let c = Case::new("batch");
    let input = c.0.join("in");
    fs::create_dir(&input).unwrap();
    for name in ["z.jpeg", "a.png"] {
        image::GrayImage::new(30, 20)
            .save(input.join(name))
            .unwrap();
    }
    image::GrayImage::from_pixel(30, 20, image::Luma([255]))
        .save(input.join("mask.png"))
        .unwrap();
    c.run(&[
        "sample",
        "in/a.png",
        "-n",
        "10",
        "-i",
        "1",
        "-o",
        "in/c.gbn.json",
    ]);
    let args = [
        "batch",
        "in",
        "-o",
        "out",
        "--mask",
        "in/mask.png",
        "--mask-inset",
        "1",
        "-n",
        "15",
        "-i",
        "2",
        "--width-mm",
        "150",
        "--ruler",
    ];
    c.run(&args);
    let manifest = c.json("out/manifest.json");
    assert_eq!(manifest["failures"], 0);
    let items = manifest["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    for (i, name) in ["a.png", "c.gbn.json", "z.jpeg"].into_iter().enumerate() {
        assert_eq!(items[i]["input"], name);
        let dir = c.0.join("out").join(name);
        assert_eq!(items[i]["layout"]["points"], if i == 1 { 10 } else { 15 });
        assert!(dir.join("dots.svg").is_file() && dir.join("points.csv").is_file());
        assert_eq!(dir.join("drawing.gbn.json").is_file(), i != 1);
    }
    assert!(!c.command(&args).status.success());
    assert_eq!(c.json("out/manifest.json"), manifest);
    fs::write(input.join("b.jpg"), b"invalid").unwrap();
    let mut retry = args;
    retry[3] = "retry";
    assert!(!c.command(&retry).status.success());
    let manifest = c.json("retry/manifest.json");
    assert_eq!(manifest["failures"], 1);
    assert_eq!(manifest["items"][1]["ok"], false);
    assert_eq!(manifest["items"][3]["ok"], true);
}

#[test]
fn legacy_drawing_still_renders_and_exports_pixels() {
    let c = Case::new("legacy");
    fs::write(c.0.join("v1.json"), include_bytes!("legacy/v1.gbn.json")).unwrap();
    c.run(&["render", "v1.json", "-o", "legacy.png"]);
    assert_eq!(
        fs::read(c.0.join("legacy.png")).unwrap(),
        include_bytes!("legacy/v1.png").as_slice()
    );
    c.run(&["render", "v1.json", "-o", "legacy.csv"]);
    let csv = fs::read_to_string(c.0.join("legacy.csv")).unwrap();
    assert_eq!(csv.lines().count(), 4201);
    assert!(csv.starts_with("id,x_px,y_px,diameter_px\n"));
}

#[test]
fn print_example_matches_svg_and_exhaustive_csv_measurements() {
    let c = Case::new("plate");
    fs::write(
        c.0.join("plate.gbn.json"),
        include_bytes!("../../assets/plate/plate.gbn.json"),
    )
    .unwrap();
    let args = [
        "render",
        "plate.gbn.json",
        "--width-mm",
        "136",
        "--margin-mm",
        "8",
        "--diameter-mm",
        "1.2",
        "--min-gap-mm",
        "0.25",
        "--strict",
        "-o",
        "plate.svg",
        "--ruler",
        "--report",
        "check.json",
    ];
    c.run(&args);
    let mut csv_args = args[..12].to_vec();
    csv_args.push("points.csv");
    c.run(&csv_args);
    let csv = fs::read_to_string(c.0.join("points.csv")).unwrap();
    let svg = fs::read_to_string(c.0.join("plate.svg")).unwrap();
    assert_eq!(csv, include_str!("../../assets/plate/points.csv"));
    assert_eq!(svg, include_str!("../../assets/plate/plate.svg"));
    let check = c.json("check.json");
    let saved: serde_json::Value =
        serde_json::from_str(include_str!("../../assets/plate/check.json")).unwrap();
    assert_eq!(check, saved);
    assert_eq!(check["passes"], true);
    let mut circles = svg.lines().filter(|s| s.starts_with("<circle "));
    let mut points: Vec<(f64, f64)> = Vec::new();
    let mut min = f64::INFINITY;
    for row in csv.lines().skip(1) {
        let parts: Vec<_> = row.split(',').collect();
        let [id, x, y, diameter] = parts[..] else {
            panic!("Malformed CSV")
        };
        assert_eq!(id, points.len().to_string());
        assert_eq!(diameter, "1.2");
        assert_eq!(
            circles.next().unwrap(),
            format!(r#"<circle cx="{x}" cy="{y}" r="0.6"/>"#)
        );
        let (x, y) = (x.parse::<f64>().unwrap(), y.parse::<f64>().unwrap());
        assert!((8.6..=127.4).contains(&x) && (8.6..=127.4).contains(&y));
        for &(u, v) in &points {
            min = min.min((x - u).hypot(y - v));
        }
        points.push((x, y));
    }
    assert!(circles.next().is_none());
    assert_eq!(points.len(), 1100);
    assert!(min - 1.2 >= 0.25);
    assert!((check["minimum_edge_gap"].as_f64().unwrap() - (min - 1.2)).abs() < 1e-12);
}

#[test]
fn failed_exports_keep_existing_files_and_name_the_path() {
    let c = Case::new("atomic");
    fs::write(c.0.join("p.json"), include_bytes!("legacy/v1.gbn.json")).unwrap();
    fs::write(c.0.join("keep.svg"), "original").unwrap();
    let rejected = c.command(&["render", "p.json", "--radius", "0", "-o", "keep.svg"]);
    assert!(!rejected.status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("keep.svg")).unwrap(),
        "original"
    );

    let mut permissions = fs::metadata(c.0.join("keep.svg")).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(c.0.join("keep.svg"), permissions.clone()).unwrap();
    let rejected = c.command(&["render", "p.json", "-o", "keep.svg"]);
    assert!(!rejected.status.success());
    assert_eq!(
        fs::read_to_string(c.0.join("keep.svg")).unwrap(),
        "original"
    );

    for args in [
        ["render", "absent.json", "-o", "x.svg"],
        ["sample", "absent.json", "-o", "x.json"],
        ["render", "p.json", "-o", "absent.json/x.svg"],
    ] {
        let failed = c.command(&args);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("absent.json"));
    }
    // Neither failures nor successful replacements leave temporary files.
    c.run(&["render", "p.json", "-o", "new.svg"]);
    c.run(&["render", "p.json", "-o", "new.svg"]);
    assert_eq!(fs::read_dir(&c.0).unwrap().count(), 3);
}

#[cfg(unix)]
#[test]
fn replacement_preserves_links_and_permissions() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let c = Case::new("links");
    fs::write(c.0.join("p.json"), include_bytes!("legacy/v1.gbn.json")).unwrap();
    let target = c.0.join("target.svg");
    fs::write(&target, "original").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).unwrap();
    symlink("target.svg", c.0.join("link.svg")).unwrap();
    c.run(&["render", "p.json", "-o", "link.svg"]);
    assert!(c.0.join("link.svg").is_symlink());
    assert!(fs::read_to_string(&target).unwrap().ends_with("</svg>\n"));
    assert_eq!(
        fs::metadata(&target).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[test]
fn closed_stdout_does_not_lose_the_drawing() {
    let c = Case::new("pipe");
    fs::write(c.0.join("p.json"), include_bytes!("legacy/v1.gbn.json")).unwrap();
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = Command::new(env!("CARGO_BIN_EXE_gbn-stipple-cli"))
        .current_dir(&c.0)
        .args(["render", "p.json", "-o", "dots.csv"])
        .stdout(writer)
        .status()
        .unwrap();
    assert!(status.success());
    let csv = fs::read_to_string(c.0.join("dots.csv")).unwrap();
    assert_eq!(csv.lines().count(), 4201);
}

#[test]
fn drafts_use_the_stratified_start_unless_overridden() {
    let c = Case::new("init");
    image::GrayImage::from_pixel(24, 24, image::Luma([90]))
        .save(c.0.join("x.png"))
        .unwrap();
    let base = [
        "sample", "x.png", "-n", "40", "-i", "2", "-o", "p.json", "--report", "r.json",
    ];
    for (extra, expected) in [
        (&[][..], "random"),
        (&["--draft"], "stratified"),
        (&["--draft", "--init", "random"], "random"),
        (&["--init", "stratified"], "stratified"),
    ] {
        c.run(&[&base[..], extra].concat());
        assert_eq!(c.json("p.json")["init"], expected);
        assert_eq!(c.json("r.json")["init"], expected);
    }
}
