use std::{fs, io::BufReader, process::Command};
#[test]
fn cli_exports_valid_files_and_repeatable_points() {
    let dir = std::env::temp_dir().join(format!("gbn-stipple-test-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let mut png = png::Encoder::new(fs::File::create(dir.join("in.png")).unwrap(), 16, 16);
    png.set_color(png::ColorType::Grayscale);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .unwrap()
        .write_image_data(&[128; 256])
        .unwrap();
    let run = || {
        let result = Command::new(env!("CARGO_BIN_EXE_gbn-stipple-cli"))
            .current_dir(&dir)
            .args([
                "in.png",
                "-n",
                "64",
                "-i",
                "8",
                "--precision",
                "f32",
                "--seed",
                "91",
                "--preview",
                "dots.png",
                "--reconstruct",
                "tone.png",
            ])
            .output()
            .unwrap();
        assert!(result.status.success(), "{:?}", result.stderr);
        fs::read_to_string(dir.join("stipple.svg")).unwrap()
    };
    let svg = run();
    assert_eq!(svg.matches("<circle ").count(), 64);
    assert_eq!(svg, run());
    for (file, size) in [("dots.png", 64), ("tone.png", 16)] {
        let mut r = png::Decoder::new(BufReader::new(fs::File::open(dir.join(file)).unwrap()))
            .read_info()
            .unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (size, size));
        assert_eq!(info.color_type, png::ColorType::Grayscale);
        assert!(buf.iter().any(|&v| v != 255));
    }
    let report: serde_json::Value =
        serde_json::from_slice(&fs::read(dir.join("diagnostics.json")).unwrap()).unwrap();
    assert_eq!(report["precision"], "f32");
    assert!(report["spectrum"]["radial_power"].is_array());
    fs::remove_dir_all(dir).unwrap();
}
