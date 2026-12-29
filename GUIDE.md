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

The input must be a single-channel grayscale PNG without alpha. The decoder converts other grayscale bit depths to 8 bits. The program treats the stored values as linear. A white pixel has zero mass. A fully white image cannot place samples. The decoded input limit is 64 MiB. Large images can require substantially more working memory.

The SVG contains one circle per point. Open it in a browser or a vector editor to inspect the distribution. The preview uses the same disk radius and an opaque white background. The reconstruction estimates grayscale from the point coordinates independently of that radius.

## Options

| Option | Default | Effect |
|---|---|---|
| `-n, --points` | 10000 | Number of circles, from 2 to 10 million. Available memory may limit large runs. |
| `-i, --iterations` | 100 | Serial passes over the points. Use 0 to inspect initialization. |
| `--sigma` | 0.70 | Kernel width relative to nominal sample spacing, from 0.05 to 4. Larger values visit more neighbors. |
| `--precision` | f64 | Use f32 for single precision. The spectrum always accumulates in f64. |
| `--boundary` | reflect | Reflect an overshoot or select clamp to stop at the boundary. |
| `--seed` | 42 | Unsigned 64-bit seed. Repeat with the same executable, options and input to reproduce coordinates. |
| `--radius` | 0.28 × spacing | Radius in source pixels. Change this to adjust the ink coverage without moving points. |
| `--scale` | 4 | Positive integer preview magnification. The preview limit is 268,435,456 pixels. |
| `-o, --output` | stipple.svg | Vector drawing with one circle per sample. |
| `--preview` | omitted | Optional grayscale PNG of the circles. |
| `--reconstruct` | omitted | Optional grayscale PNG at input resolution. |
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
