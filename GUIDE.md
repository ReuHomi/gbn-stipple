# User guide

[Gallery](README.md) · [Research notes](RESEARCH.md) · [Source documents](docs/README.md)

## First run

Install stable Rust 1.95 or later. Use the repository root as the working directory. The default executable runs on a CPU without a window system.

```sh
cargo build --release --locked
mkdir -p out
target/release/gbn-stipple-cli assets/knot-input.png \
  --points 4000 --iterations 500 --seed 42 \
  --output out/print.svg --preview out/preview.png \
  --reconstruct out/tone.png --report out/run.json
```

The original command above still writes SVG and a diagnostics report. Add `--project out/knot.gbn.json` to keep the coordinates, or `--no-spectrum` to skip the direct Fourier transform. The SVG contains one circle per point. The preview uses the same radius. Reconstruction estimates gray from local point spacing.

## Open a photo

Supply a JPEG or PNG. The decoder reads orientation metadata before resizing. RGB is treated as sRGB, converted to linear light and weighted by 0.2126, 0.7152 and 0.0722. Alpha is composited on a gray background in linear light. The resulting luminance is encoded back to an 8-bit sRGB gray value. Embedded ICC profiles are not applied. Single-channel PNGs keep their gray codes, with the high byte used for 16-bit input. A fully white image has zero mass and returns an error.

The input limit is 64 megapixels. The decoder also has a 512 MiB allocation budget. Prepare a smaller image if the input exceeds the limits. Choose the working grid before optimizing. All lengths in a project refer to this grid.

| Workflow | Longest working side | Points | Passes | Spectrum |
|---|---:|---:|---:|---|
| Direct image command | Native | 10,000 | 500 | On by default |
| `sample` | Up to 640 px | 10,000 | 500 | Opt in |
| `preview` | Up to 320 px | 2,500 | 12 | Off |

Override these defaults with `--max-side`, `--points` and `--iterations`. Use `--max-side 0` for full resolution. The `--draft` switch selects the preview size, iteration count and stratified start on the other workflows. Time grows with the working area and the pass count, so a large photo at native resolution can take hours. Set `--max-side` first. A draft has its own coordinates. Save a point file to keep a specific drawing. The optimizer reports progress to a terminal. Use `--progress` to capture it from stderr. Ctrl+C requests cancellation. The optimizer stops at the next check, and other stages stop before they replace a file. A second interrupt exits immediately.

## Reuse a drawing

Run from the repository root after the first build. The alias `--out` also works for subcommands.

```sh
mkdir -p out
tool=target/release/gbn-stipple-cli
$tool preview assets/dusk-input.png --tone match -o out/draft.png
$tool sample assets/dusk-input.png -n 4200 -i 500 --tone match -o out/dusk.gbn.json --preview out/dots.png --report out/sample.json
$tool render out/dusk.gbn.json -o out/dots.svg
$tool render out/dusk.gbn.json --width-px 1920 -o out/wide.png
$tool render out/dusk.gbn.json --tone fixed -o out/fixed.png
$tool reconstruct out/dusk.gbn.json -o out/recovered.png
$tool analyze out/dusk.gbn.json --spectrum -o out/analysis.json
```

Version 0.5 writes version 3 JSON and also reads version 1 and 2 files from 0.3 and 0.4. Version 3 adds the start in `init`. Versions 2 and 3 optionally store a mask with its inset in working pixels and a byte array. Cell number `y * width + x` uses bit `i % 8` in byte `i / 8`, counting from the least significant bit with `i` equal to that cell number. A set bit permits placement. The mask can reveal the outline of your design. Each project stores ordered coordinate pairs using working pixels from the top left, the working and oriented original dimensions, precision, algorithm version, seed, sigma, boundary, iteration count, background, source mean, tone mode, radius and preview scale. Coordinates and the mean can reveal the image. No source path, original pixels or EXIF data are stored. Keep a copy of the original if you plan to re-optimize. A saved drawing supports rendering, reconstruction and analysis. Continuing an interrupted optimization would also require the density map and solver state.

`render` chooses SVG, CSV or PNG by extension. PNG accepts either `--scale` or `--width-px`. The height follows the aspect ratio. The saved radius is the default. Pass an explicit radius to change ink coverage without moving any points. `reconstruct` outputs an 8-bit grayscale PNG at working resolution.

## Print and check a pattern

Try the [included project](assets/plate/plate.gbn.json) or rebuild it from the generated image and mask. The first two commands below recreate the inputs under `assets/plate`. Subsequent commands write to `out`.

```sh
mkdir -p assets/plate out
cargo run --release --locked --example plate
tool=target/release/gbn-stipple-cli
$tool sample assets/plate/source.png --mask assets/plate/mask.png \
  --mask-inset 1.2 --radius 1 -n 1100 -i 65 --init stratified \
  -o out/plate.gbn.json --preview out/preview.png
$tool render out/plate.gbn.json --width-mm 136 --margin-mm 8 --diameter-mm 1.2 \
  --min-gap-mm 0.25 --ruler --strict --report out/check.json -o out/plate.svg
$tool render out/plate.gbn.json --width-mm 136 --margin-mm 8 --diameter-mm 1.2 \
  --min-gap-mm 0.25 --strict -o out/points.csv
$tool analyze out/plate.gbn.json --width-mm 136 --margin-mm 8 --diameter-mm 1.2 \
  --min-gap-mm 0.25 --ruler --strict -o out/analysis.json
```

**Placement.** Use a white-on-black mask the same size as the oriented input. Transparent pixels are composited over black. The mask is resized by nearest neighbor to the working grid. Gray codes of 128 or more permit placement. Masked tone matching uses the mean of the working image with forbidden cells painted white. The mask constrains initial points and every accepted move. A default inset of zero constrains centers only. To keep whole disks inside, set `--mask-inset` to at least the final radius in working pixels. The inset also applies to the outer image edges. Small permitted regions can disappear.

**Scale.** The page width includes the left and right margins. Subtract twice the margin and divide by the working width to get millimeters per pixel. The drawing keeps its aspect ratio. Here, (136 − 16) / 200 gives 0.6 mm per pixel. A 1.2 mm diameter therefore needs a radius of 1 working pixel. This example reserves 1.2 pixels for extra clearance. Without `--diameter-mm`, the saved or chosen radius scales with the artwork. On `render`, choose only one of `--diameter-mm`, `--radius` and `--tone`.

**Printing.** The artwork measures 120 × 120 mm. The equal 8 mm margins make a 136 mm square. The optional `--ruler` adds a 12 mm footer, for a 136 × 148 mm SVG. The ruler needs at least 100 mm of usable width. Print at 100% with page fitting disabled and measure the distance between the two end ticks. Check your printer's tolerances and ink spread separately.

**Coordinates.** CSV has one row per point in project order, starting at ID 0. The header is `id,x_mm,y_mm,diameter_mm` with `--width-mm` or `id,x_px,y_px,diameter_px` without it. Both formats place the origin at the top left, with x increasing right and y increasing down. Page coordinates include the margins. The footer leaves the coordinates unchanged. The SVG clips circles to the artwork rectangle. CSV retains complete circles. Use the clearance check to detect disks crossing the mask or rectangle.

**Clearance.** Add `--report` to SVG or CSV export, or inspect `layout` in the JSON from `analyze`. Both operations use the final diameter. The example's [report](assets/plate/check.json) gives 1.4924 mm between the nearest centers and 0.2924 mm between their edges.

| Option or field | Meaning |
|---|---|
| `--min-distance-mm`, `--min-distance-px` | Minimum distance between centers. |
| `--min-gap-mm`, `--min-gap-px` | Minimum distance between disk edges. A negative measured gap means overlap. |
| `overlapping_pairs` | Number of distinct pairs whose interiors overlap. Tangency is allowed. |
| `violating_pairs` | Number of distinct pairs that overlap or fail either minimum. Each pair counts once. |
| `outside_artwork`, `outside_mask` | Counts of disks extending beyond the drawing rectangle or saved mask. A disk can contribute to both. |
| `--strict` | Return an error on any violation. A requested report is saved before rejection. Existing drawing output stays untouched. |

Use mm thresholds with `--width-mm` and px thresholds without it. Both minima default to zero. Checks leave point positions unchanged. To correct violations, reduce the diameter, increase the page width at a fixed diameter, or resample with fewer points and adequate inset.

## Batch processing

```sh
mkdir -p out/inputs
cp assets/plate/plate.gbn.json assets/plate/source.png out/inputs/
target/release/gbn-stipple-cli batch out/inputs -o out/plates \
  --mask assets/plate/mask.png --mask-inset 1.2 --radius 1 -n 1100 -i 500 \
  --width-mm 136 --margin-mm 8 --diameter-mm 1.2 --min-gap-mm 0.25 --ruler --strict
```

Use a new or empty destination. The CLI processes regular JPEG, PNG and `*.gbn.json` files in filename order, one at a time, skipping subdirectories, symbolic links and the selected mask. Sampling options and the shared mask apply only to images. Saved projects reuse their points and stored masks. Layout options apply to both.

Each input gets a directory named after the full filename. Images produce `drawing.gbn.json` and `sampling.json`. The layout stage writes `layout.json` and accepted drawings receive `dots.svg` and `points.csv`. A failed input leaves an error in `manifest.json` and processing continues. Any failure gives the batch a nonzero exit status. Without `--strict`, clearance warnings appear in the report and the CLI still writes drawings.

## Linear density arrays

Use [the Rust example](core/examples/density.rs) to sample a scalar field without image decoding.

```sh
mkdir -p out
cargo run --release --locked --example density > out/weights.csv
```

`Density::from_weights(width, height, &values)` takes a row-major array of finite nonnegative f32 or f64 values with positive total mass. Higher weights attract more points. The API skips gamma conversion, inversion and 8-bit quantization. Zero weight removes attraction. Use `Density::with_mask` with a boolean `Mask` to exclude cells from placement. After optimization, `Distribution::points()` exposes the working coordinates. Use `Layout::new` for a common transform across `check`, `csv` and `svg`.

## Tone controls

- **Fixed** uses the requested count and a common radius. The default is 0.28 nominal spacings. Fixed reconstruction normalizes the kernel peak to black.
- **Match with a fixed count** uses `--tone match --points 4200`. The program estimates a radius from the desired black area and refines it using rendered coverage. The result keeps all point positions.
- **Match with a fixed radius** uses `--tone match --radius 1.5` when sampling. Omit `--points`. The solver estimates a count, then tries up to four complete placements and keeps the closest mean. Automatic counts are limited to 200,000. A fixed radius and a fixed count leave no free variable to fit.
- **Matched reconstruction** uses a separate gain search against the saved source mean. Use `reconstruct --tone fixed` to inspect the relative shading alone.

The program warns when the measured mean misses the target by more than eight gray levels. The solver tries to preserve global brightness. Uniform radii can merge dense shadows or leave very sparse regions too bright. Inspect the rendered preview at the final resolution. Physical ink and paper require their own calibration.

## Diagnostics

`sample --report out/run.json` records the input and working dimensions, target gray, chosen radius, number of attempts, pixel visits and separate timings for decoding, optimization, calibration, analysis and output. Optimization time sums all attempts. Rebuilds and visits describe the chosen placement. With `--preview`, the report includes the measured preview mean and the mean absolute error of corresponding regional means on an 8 × 8 grid. The regional reference is the working image. Without a mask, the overall target comes from the input before resizing.

For a radial spectrum add `--spectrum` to `sample` or `analyze`. The latter accepts a saved file. Use a uniform field to measure sampling quality. Image content contributes to low frequencies on real photos.

## Options

| Option | Default | Effect |
|---|---|---|
| `-n, --points` | 10000 | Number of circles, from 2 to 10 million. Available memory may limit large runs. |
| `-i, --iterations` | 500 | Serial passes over the points. Use 0 to inspect initialization. |
| `--init` | random | Starting positions. Drafts default to stratified. See [starting positions](#starting-positions). |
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

Create output directories before running. Existing files at the output paths are replaced only after the new contents are complete. A failed export leaves the earlier file untouched. The CLI writes a temporary `.gbn-*.tmp` file in the output directory, so that directory must be writable. Read-only files are not replaced. Use separate paths for every file. For a quick proof, start with a small grayscale image and `--draft`. Increase the point count to retain finer features. Reduce the disk radius if the shadows merge.

## Starting positions

- **Random** draws independent points weighted by density. The result stays isotropic. Low-frequency noise falls slowly, so use at least 500 passes. The 2022 paper recommends 10,000.
- **Stratified** jitters a grid with equal mass per cell. Coverage is even after a few passes, which suits previews. On flat areas the grid survives as a square lattice, and more passes do not remove it.

Reproduce the [comparison](benchmarks/initialization.csv) with this command. The last columns average the power and the anisotropy from 0.9 to 1.1 cycles per spacing.

```sh
cargo run --release --locked -p gbn-stipple --example initial > benchmarks/initialization.csv
```

Reports with a spectrum include `anisotropy` for each frequency bin. Isotropic sets stay near 1 on a uniform field.

## Rebuild the gallery

These commands replace the examples, including hardware-dependent timings in the JSON files.

```sh
cargo run --release --locked --example inputs
cargo build --release --locked
for name in knot dusk
do
  target/release/gbn-stipple-cli "assets/${name}-input.png" \
    -n 12000 -i 500 --radius 0.65 --precision f64 --sigma 0.7 \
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

Both checks use a 192 × 192 field, 1,024 points, six f64 passes, σ = 0.70, seed 42, stratified starts and reflected boundaries. The [flat-field check](benchmarks/tone.csv) compares a radius of 1.68 with automatically fitted radii. The [pixel scan check](benchmarks/pale-pixel.csv) alternates a single center pixel between 129 and 254 on a background of 128. Discarding warm-up round 0, the median times on the shared VM were 0.447 and 0.427 s. The small timing difference can fluctuate. The deterministic candidate counts were 21,690,673 and 26,640,720. Both runs required one full rebuild.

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

Tests cover the signed gradient, isotropy, points expelled into empty areas, local nearest updates, the rebuild threshold, coordinate reproducibility, both domain rules, tone, spectral suppression, invalid inputs and CLI output decoding.

## Compare with the author's program

The [comparison](benchmarks/authors.csv) uses the code that Ahmed publishes with the 2024 paper. This repository does not include it. The archive used here has the SHA-256 checksum `f8944d4ae76d5aefe332c8cad1ff013b131d2c8a8dbb91ec9b7cc38443c96c07`. Building it requires a C++ compiler and the Cairo development files.

```sh
mkdir -p out/author
curl -fL https://abdallagafar.com/abdalla/wp-content/uploads/2024/11/serial-agbn.code_.zip -o out/author/code.zip
sha256sum out/author/code.zip
unzip out/author/code.zip -d out/author
g++ -O3 -march=native -o out/author/agbn out/author/code/agbn-serial.cpp -lcairo
```

The program reads plain PGM files (P2) and has no seed option. Save a start with zero passes and load it in both programs. ImageMagick is one way to convert the input.

```sh
magick assets/dusk-input.png -compress none out/author/dusk.pgm
tool=target/release/gbn-stipple-cli
$tool sample assets/dusk-input.png -n 4200 -i 0 -o out/author/start.json
cargo run --release --locked --example score -- assets/dusk-input.png --start out/author/start.json > out/author/start.txt
$tool sample assets/dusk-input.png -n 4200 -i 500 -o out/author/ours.json
out/author/agbn -F 0 -g 0.98995 -l out/author/start.txt out/author/dusk.pgm 4200 500 out/author/theirs.txt
cargo run --release --locked --example score -- assets/dusk-input.png out/author/ours.json out/author/theirs.txt
```

The value 0.98995 matches `--sigma 0.70`. For the f32 run, comment out `#define USE_DOUBLE` in `agbn-serial.cpp` and use `-g 1.18794` with `--precision f32 --sigma 0.84`. The rows named `flat` use uniform gray 128 at 100 × 100 and 200 × 200. Up to four single-threaded processes ran at the same time on the 4-CPU VM. The errors at one and two spacings use the matching blur width. Stray points have no ink within three pixels.

## Compare neighborhood sizes

```sh
cargo run --release --locked --example neighborhoods > benchmarks/neighborhoods.csv
```

This shorter check holds the gray input, seed, point count and 500 passes constant. The two precision modes use different cutoffs. At equal width the longer f64 cutoff includes more points. The [recorded sweep](benchmarks/neighborhoods.csv) shows which widths approach the typical 60 and 90 neighbors mentioned in the 2024 paper. The solver never truncates a list to a requested count.
