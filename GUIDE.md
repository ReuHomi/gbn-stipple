# User guide

[Gallery](README.md) · [Research notes](RESEARCH.md) · [Source documents](docs/README.md)

## First run

Install stable Rust 1.95 or later. Use the repository root as the working directory. The default executable runs on a CPU without a window system.

```sh
cargo build --release --locked
mkdir -p out
target/release/gbn-stipple-cli assets/knot-input.png \
  --points 4000 --iterations 25 --seed 42 \
  --output out/print.svg --preview out/preview.png \
  --reconstruct out/tone.png --report out/run.json
```

The original command above still writes SVG and a diagnostics report. Add `--project out/knot.gbn.json` to keep the coordinates, or `--no-spectrum` to skip the direct Fourier transform. The SVG contains one circle per point. The preview uses the same radius. Reconstruction estimates gray from local point spacing.

## Open a photo

Supply a JPEG or PNG. The decoder reads orientation metadata before resizing. RGB is treated as sRGB, converted to linear light and weighted by 0.2126, 0.7152 and 0.0722. Alpha is composited on a gray background in linear light. The resulting luminance is encoded back to an 8-bit sRGB gray value. Embedded ICC profiles are not applied. Single-channel PNGs keep their gray codes, with the high byte used for 16-bit input. A fully white image has zero mass and returns an error.

The input limit is 64 megapixels. The decoder also has a 512 MiB allocation budget. Prepare a smaller image if the input exceeds the limits. Choose the working grid before optimizing. All lengths in a project refer to this grid.

| Workflow | Longest working side | Points | Passes | Spectrum |
|---|---:|---:|---:|---|
| Direct image command | Native | 10,000 | 100 | On by default |
| `sample` | Up to 640 px | 10,000 | 100 | Opt in |
| `preview` | Up to 320 px | 2,500 | 12 | Off |

Override these defaults with `--max-side`, `--points` and `--iterations`. Use `--max-side 0` for full resolution. The `--draft` switch selects preview size and iteration defaults on the other workflows. A draft has its own coordinates. Save a point file to keep a specific drawing. The optimizer reports progress to a terminal. Use `--progress` to capture it from stderr. Ctrl+C requests cancellation during optimization. A second interrupt exits immediately.

## Reuse a drawing

Run from the repository root after the first build. The alias `--out` also works for subcommands.

```sh
mkdir -p out
tool=target/release/gbn-stipple-cli
$tool preview assets/dusk-input.png --tone match -o out/draft.png
$tool sample assets/dusk-input.png -n 4200 -i 20 --tone match -o out/dusk.gbn.json --preview out/dots.png --report out/sample.json
$tool render out/dusk.gbn.json -o out/dots.svg
$tool render out/dusk.gbn.json --width-px 1920 -o out/wide.png
$tool render out/dusk.gbn.json --tone fixed -o out/fixed.png
$tool reconstruct out/dusk.gbn.json -o out/recovered.png
$tool analyze out/dusk.gbn.json --spectrum -o out/analysis.json
```

The version 1 JSON format stores ordered coordinate pairs using working pixels from the top left, the working and oriented original dimensions, precision, algorithm version, seed, sigma, boundary, iteration count, background, source mean, tone mode, radius and preview scale. Coordinates and the mean can reveal the image. No source path, original pixels or EXIF data are stored. Keep a copy of the original if you plan to re-optimize. A saved drawing supports rendering, reconstruction and analysis. Continuing an interrupted optimization would also require the density map and solver state.

`render` chooses SVG or PNG by extension. PNG accepts either `--scale` or `--width-px`. The height follows the aspect ratio. The saved radius is the default. Pass an explicit radius to change ink coverage without moving any points. `reconstruct` outputs an 8-bit grayscale PNG at working resolution.

## Tone controls

- **Fixed** uses the requested count and a common radius. The default is 0.28 nominal spacings. Fixed reconstruction normalizes the kernel peak to black.
- **Match with a fixed count** uses `--tone match --points 4200`. The program estimates a radius from the desired black area and refines it using rendered coverage. The result keeps all point positions.
- **Match with a fixed radius** uses `--tone match --radius 1.5` when sampling. Omit `--points`. The solver estimates a count, then tries up to four complete placements and keeps the closest mean. Automatic counts are limited to 200,000. A fixed radius and a fixed count leave no free variable to fit.
- **Matched reconstruction** uses a separate gain search against the saved source mean. Use `reconstruct --tone fixed` to inspect the relative shading alone.

The program warns when the measured mean misses the target by more than eight gray levels. The solver tries to preserve global brightness. Uniform radii can merge dense shadows or leave very sparse regions too bright. Inspect the rendered preview at the final resolution. Physical ink and paper require their own calibration.

## Diagnostics

`sample --report out/run.json` records the input and working dimensions, target gray, chosen radius, number of attempts, pixel visits and separate timings for decoding, optimization, calibration, analysis and output. Optimization time sums all attempts. Rebuilds and visits describe the chosen placement. With `--preview`, the report includes the measured preview mean and the mean absolute error of corresponding regional means on an 8 × 8 grid. The regional reference is the working image. The overall target comes from the input before resizing.

For a radial spectrum add `--spectrum` to `sample` or `analyze`. The latter accepts a saved file. Use a uniform field to measure sampling quality. Image content contributes to low frequencies on real photos.

## Options

| Option | Default | Effect |
|---|---|---|
| `-n, --points` | 10000 | Number of circles, from 2 to 10 million. Available memory may limit large runs. |
| `-i, --iterations` | 100 | Serial passes over the points. Use 0 to inspect initialization. |
| `--sigma` | 0.70 | Kernel width relative to nominal sample spacing, from 0.05 to 4. Larger values visit more neighbors. |
| `--precision` | f64 | Use f32 for single precision. The spectrum always accumulates in f64. |
| `--boundary` | reflect | Reflect an overshoot or select clamp to stop at the boundary. |
| `--seed` | 42 | Unsigned 64-bit seed. Repeat with the same executable, options and input to reproduce coordinates. |
| `--radius` | 0.28 × spacing | Radius in working pixels. Change this to adjust the ink coverage without moving points. |
| `--scale` | 4 | Positive integer preview magnification. The preview limit is 268,435,456 pixels. |
| `-o, --output` | stipple.svg | Vector drawing with one circle per sample. |
| `--preview` | omitted | Optional grayscale PNG of the circles. |
| `--reconstruct` | omitted | Optional grayscale PNG at working resolution. |
| `--report` | diagnostics.json | Optimization time, parameters, rebuilds, neighbor count and radial power. |

Create output directories before running. Existing files at the output paths are replaced. Use separate paths for every file. For a quick proof, start with a small grayscale image and 20–60 passes. Increase the point count to retain finer features. Reduce the disk radius if the shadows merge.

## Rebuild the gallery

These commands replace the examples, including hardware-dependent timings in the JSON files.

```sh
cargo run --release --locked --example inputs
cargo build --release --locked
for name in knot dusk
do
  target/release/gbn-stipple-cli "assets/${name}-input.png" \
    -n 12000 -i 60 --radius 0.65 --precision f64 --sigma 0.7 \
    --boundary reflect --seed 42 --scale 4 \
    -o "assets/${name}.svg" --preview "assets/${name}.png" \
    --reconstruct "assets/${name}-reconstruction.png" --report "assets/${name}.json"
done
```

## Version 0.3 checks

```sh
cargo build --release --locked -p gbn-stipple --examples
target/release/examples/tone
taskset -c 0 target/release/examples/pale_pixel
```

Both checks use a 192 × 192 field, 1,024 points, six f64 passes, σ = 0.70, seed 42 and reflected boundaries. The [flat-field check](benchmarks/tone.csv) compares a radius of 1.68 with automatically fitted radii. The [pixel scan check](benchmarks/pale-pixel.csv) alternates a single center pixel between 129 and 254 on a background of 128. Discarding warm-up round 0, the median times on the shared VM were 0.447 and 0.427 s. The small timing difference can fluctuate. The deterministic candidate counts were 21,690,673 and 26,640,720. Both runs required one full rebuild.

## Reproduce the measurements

On Linux, choose a CPU listed by `taskset -pc $$`. Each process below uses one logical CPU. The benchmark generates a constant 200 × 200 field in memory. It uses a width of 0.84 for f32 and 0.70 for f64 to study the neighborhood sizes reported in §3.2 of Ahmed (2024). To compare precision at identical widths, run the CLI twice with the same `--sigma`.

```sh
cargo build --release --locked --example benchmark
taskset -c 0 target/release/examples/benchmark f64 > benchmarks/f64.json
taskset -c 0 target/release/examples/benchmark f32 > benchmarks/f32.json
cargo run --release --locked --example spectrum
```

The timer starts immediately before optimization and ends when the distribution returns. It includes initialization and list builds. Encoding, file I/O and spectral analysis happen outside the timed region. The neighbor count averages the force-list lengths actually visited across all moves. The report also includes per-bin mode counts for the [radial spectrum](RESEARCH.md#reconstruction-and-spectral-checks).

## Check a change

```sh
cargo fmt --all -- --check
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Tests cover the signed gradient, local nearest updates, the rebuild threshold, coordinate reproducibility, both domain rules, tone, spectral suppression, invalid inputs and CLI output decoding.

## Compare neighborhood sizes

```sh
cargo run --release --locked --example neighborhoods > benchmarks/neighborhoods.csv
```

This shorter check holds the gray input, seed, point count and 500 passes constant. The two precision modes use different cutoffs. At equal width the longer f64 cutoff includes more points. The [recorded sweep](benchmarks/neighborhoods.csv) shows which widths approach the typical 60 and 90 neighbors mentioned in the 2024 paper. The solver never truncates a list to a requested count.
