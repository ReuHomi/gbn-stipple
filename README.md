# GBN Stipple

**How much shading can you recover from identical black dots?**

GBN Stipple converts photographs and density maps into reusable point sets in pure Rust. Version 0.5 starts from random points, which removes a square lattice that earlier versions left on flat areas. Everything runs locally on the CPU.

[![A white sun sets behind five ridges drawn with 12,000 black dots.](assets/dusk.png)](assets/dusk.svg)

The shadows above contain more dots. Every circle has the same radius. Follow the image link to inspect the [vector drawing](assets/dusk.svg), or compare it with the grayscale image recovered from the dot positions below.

[Quick start](#quick-start) · [User guide](GUIDE.md) · [Research notes](RESEARCH.md) · [Benchmarks](#single-core-benchmarks) · [Attribution](ATTRIBUTION.md)

## 01 · Recover the light

| Input | 12,000 dots | Reconstructed from coordinates |
|:---:|:---:|:---:|
| [![Shaded trefoil](assets/knot-input.png)](assets/knot-input.png) | [![Trefoil drawn with black dots](assets/knot.png)](assets/knot.svg) | [![Light and shadow on the reconstructed trefoil](assets/knot-reconstruction.png)](assets/knot-reconstruction.png) |
| [![Grayscale landscape](assets/dusk-input.png)](assets/dusk-input.png) | [![Dotted landscape](assets/dusk.png)](assets/dusk.svg) | [![Grayscale landscape recovered from the dots](assets/dusk-reconstruction.png)](assets/dusk-reconstruction.png) |

The two scenes use the same settings, including 500 passes and a radius of 0.65 input pixels. The reconstruction uses the distance from each point to its closest neighbor. It recovers relative shading and softens fine edges. The original image plays no part in this step.

[Generate the inputs](cli/examples/inputs.rs) · [Rebuild both studies](GUIDE.md#rebuild-the-gallery) · [Trefoil diagnostics](assets/knot.json) · [Landscape diagnostics](assets/dusk.json)

## Quick start

Install Rust 1.95 or later with Cargo. Open the included point file first, then try a new image.

```sh
git clone https://github.com/ReuHomi/gbn-stipple.git
cd gbn-stipple
cargo build --release --locked
target/release/gbn-stipple-cli render assets/dusk.gbn.json -o print.svg
target/release/gbn-stipple-cli preview assets/knot-input.png --tone match -o proof.png
```

Use a JPEG or PNG in place of the sample image. The first command below optimizes the points. The other three use the saved file alone.

```sh
target/release/gbn-stipple-cli sample assets/knot-input.png -n 4000 -i 500 \
  --tone match -o knot.gbn.json --preview dots.png --report run.json
target/release/gbn-stipple-cli render knot.gbn.json -o knot.svg
target/release/gbn-stipple-cli render knot.gbn.json --width-px 1600 -o large.png
target/release/gbn-stipple-cli reconstruct knot.gbn.json -o recovered.png
```

Existing outputs are overwritten. The [guide](GUIDE.md) covers the original single-command interface, progress, cancellation and optional spectrum analysis.

## 02 · Same points, different ink coverage

| Fixed radius | Matched mean | Matched reconstruction |
|:---:|:---:|:---:|
| [![Landscape with a fixed radius](assets/dusk-fixed.png)](assets/dusk-fixed.png) | [![The same points with a fitted radius](assets/dusk-match.png)](assets/dusk-match.png) | [![Shading recovered using the stored mean](assets/dusk-recovered.png)](assets/dusk-recovered.png) |

Both drawings use the same [4,200 points](assets/dusk.gbn.json). The source has a mean gray of **123.81** on a 0–255 scale. Fitting the radius changes the preview mean from **191.90 to 123.82**. Across an 8 × 8 grid, the mean absolute difference in regional gray levels is **3.65**. See the [measurement](benchmarks/dusk-match.json) and [tone controls](GUIDE.md#tone-controls).

Matching the overall mean cannot guarantee local contrast. Very dark areas can merge. The saved file includes the original mean because coordinates alone encode relative density.

## 03 · How it works

This implementation follows Abdalla G. M. Ahmed’s [*Serial Gaussian-Blue-Noise Stippling*](https://doi.org/10.2312/cgvc.20241226) (2024) and the adaptive gradient in Ahmed, Ren and Wonka’s [*Gaussian Blue Noise*](https://doi.org/10.1145/3550454.3555519) (2022).

1. **Seed the image.** Draw reproducible random points weighted by darkness. Each point contributes a positive kernel. Fixed negative pixel kernels attract the points.
2. **Estimate the local spacing.** For area per point $u=WH/N$ and nearest distance $d_i$, set $a_i=u/d_i^2$. The resulting Gaussian is tall and narrow where the points crowd together.

$$
g_i(x)=a_i\exp\left(-a_i\frac{\lVert x-x_i\rVert^2}{2s^2}\right),
\qquad s=\sigma\sqrt{u}.
$$

3. **Move one point.** Apply the signed gradient with mutual shape $2a_ia_j/(a_i+a_j)$. Update affected nearest neighbors immediately. Rebuild the k-d tree and lists when any point moves more than half its spacing at the last build.
4. **Render.** Write equal-radius circles or recompute shapes from the final coordinates and sum their kernels on a pixel grid.

The [research notes](RESEARCH.md) derive the update, explain the step size and describe when local work scales linearly. The [core library](core/src/lib.rs) contains the numerical code. The [CLI](cli/src/main.rs) handles images, project files, exports and reports.

## 04 · From dots to a printed pattern

[<img src="assets/plate/preview.png" alt="Nine curved petals between two rings of dots" width="430">](assets/plate/plate.svg)

The [mask](assets/plate/mask.png) defines the petals. The [density image](assets/plate/source.png) varies the spacing within them. Each of the **1,100 dots** has a diameter of **1.2 mm**. The closest edges are **0.292 mm** apart, above the requested 0.25 mm. All disks fit inside the mask and the 120 × 120 mm artwork.

```sh
target/release/gbn-stipple-cli render assets/plate/plate.gbn.json \
  --width-mm 136 --margin-mm 8 --diameter-mm 1.2 --min-gap-mm 0.25 \
  --ruler --strict --report check.json -o plate.svg
```

Print at actual size and measure the 100 mm scale bar. Change the output extension to `.csv` and omit `--ruler` to get the same centers in millimeters.

[Print SVG](assets/plate/plate.svg) · [CSV](assets/plate/points.csv) · [Point file](assets/plate/plate.gbn.json) · [Clearance report](assets/plate/check.json) · [Rebuild this pattern](GUIDE.md#print-and-check-a-pattern) · [Batch processing](GUIDE.md#batch-processing) · [Rust density example](core/examples/density.rs)

## Single-core benchmarks

### Version 0.3 checks

Two [uniform test images](benchmarks/tone.csv) with gray levels 63 and 191 produced the same mean of 192.15 at fixed radius. Matched previews measured **62.66** and **191.45**. The [pale pixel test](benchmarks/pale-pixel.csv) measures the effect of a single wide kernel on pixel visits. See the [measurement procedure](GUIDE.md#version-03-checks).

### Random start against strata

Versions through 0.4 jittered a stratified grid. On flat areas the optimizer kept that grid as a square lattice. The [comparison](benchmarks/initialization.csv) measures anisotropy near 1 cycle per spacing, where isotropic sets score about 1. After 2,000 passes on 2,500 points, random starts scored **1.15 and 1.21** and strata scored **8.96 and 11.73**. Random starts need more passes to suppress low frequencies, so the default is now 500 passes. See the [guide](GUIDE.md#starting-positions).

### Uniform field at 10,000 passes

Both release runs used **10,000 points × 10,000 passes** on a 200 × 200 uniform gray field (128), seed 42 and reflected boundaries. Each single-threaded process ran on a 4-CPU Linux VM reporting an Intel Xeon at 2.30 GHz, with Rust 1.100.1. The runs were not pinned. They overlapped and shared the VM with other jobs. Times measure elapsed optimization time, including initialization. Kernel widths differ, so these timings cannot isolate the cost of precision.

| Report | σ | Time | Full rebuilds | Mean neighbors | Low-frequency power |
|---|---:|---:|---:|---:|---:|
| [f32](benchmarks/f32.json) | 0.84 | 168.83 s | 19 | 68.42 | 0.00014050 |
| [f64](benchmarks/f64.json) | 0.70 | 233.06 s | 20 | 102.15 | 0.00007114 |

[![Logarithmic radial power curves for both precision modes with the low frequency band shaded.](assets/spectrum.svg)](assets/spectrum.svg)

The shaded band covers frequencies through 0.25 cycles per nominal spacing. Independent uniform random points have expected power 1. Both point sets strongly suppress variation in this band. For a nonuniform input, the underlying image also contributes to this measurement.

Each curve has one broad peak near 1.05 cycles per spacing. The mean anisotropy from 0.9 to 1.1 is 1.05 for f32 and 1.12 for f64.

### Against the author's program

Both programs ran from identical starting points at matched kernel widths. [All 32 runs](benchmarks/authors.csv) used f64 except one f32 pair. The tone error compares dots and image after a blur of two nominal spacings, relative to the mean density.

| Input | Passes | Program | Time | Tone error | Peak anisotropy |
|---|---:|---|---:|---:|---:|
| Uniform, 10,000 points | 10,000 | GBN Stipple | 186.39 s | 0.0007 | 1.12 |
| Uniform, 10,000 points | 10,000 | Ahmed (2024) | 230.83 s | 0.0029 | 2.05 |
| Landscape, 4,200 points | 500 | GBN Stipple | 40.05 s | 0.0208 | 1.03 |
| Landscape, 4,200 points | 500 | Ahmed (2024) | 6.00 s | 0.0344 | 1.27 |
| Landscape, 4,200 points | 3,400 | Ahmed (2024) | 40.65 s | 0.0162 | 1.23 |

GBN Stipple had the lower tone error in all 14 pairs with equal passes. On images each pass takes about four to eight times longer, so the author's program is more accurate for equal time. See the [differences](RESEARCH.md#differences-from-the-authors-program) and the [procedure](GUIDE.md#compare-with-the-authors-program).

### How many neighbors?

The paper reports about 60 for f32 and 90 for f64. The count depends on kernel width and point spacing. A separate [500-pass sweep](benchmarks/neighborhoods.csv) measured **54.88 for f32 at σ = 0.78** and **86.06 for f64 at σ = 0.67**. At the shared default σ = 0.70 the means were 46.43 and 92.31. The solver uses a precision-dependent Gaussian cutoff and imposes no count limit.

The uniform field permits a separable pixel sum. General grayscale images take more work. The 12,000-point, 500-pass trefoil took 35.86 s and the landscape took 52.84 s on the same shared VM.

[Reproduce the measurements](GUIDE.md#reproduce-the-measurements) · [Read the original papers](docs/README.md) · [Citation metadata](CITATION.cff)

## Verification

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The tests compare the analytical gradient with finite differences, check nearest neighbors against exhaustive search after each move, check that random starts stay isotropic, and verify byte-identical coordinates and SVG output for repeated seeds. The print test compares every SVG circle to its CSV row and independently measures all 604,450 pairs.

## License

Copyright 2026 ReuHomi. Licensed under the [Apache License 2.0](LICENSE). The papers and dependencies keep their own licenses. See [ATTRIBUTION.md](ATTRIBUTION.md).
