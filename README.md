# GBN Stipple

**How much shading can you recover from identical black dots?**

[![A white sun sets behind five ridges drawn with 12,000 black dots.](assets/dusk.png)](assets/dusk.svg)

The shadows above contain more dots. Every circle has the same radius. Follow the image link to inspect the [vector drawing](assets/dusk.svg), or compare it with the grayscale image recovered from the dot positions below.

[Quick start](#quick-start) · [User guide](GUIDE.md) · [Research notes](RESEARCH.md) · [Benchmarks](#single-core-benchmarks) · [Attribution](ATTRIBUTION.md)

## 01 · Recover the light

| Input | 12,000 dots | Reconstructed from coordinates |
|:---:|:---:|:---:|
| [![Shaded trefoil](assets/knot-input.png)](assets/knot-input.png) | [![Trefoil drawn with black dots](assets/knot.png)](assets/knot.svg) | [![Light and shadow on the reconstructed trefoil](assets/knot-reconstruction.png)](assets/knot-reconstruction.png) |
| [![Grayscale landscape](assets/dusk-input.png)](assets/dusk-input.png) | [![Dotted landscape](assets/dusk.png)](assets/dusk.svg) | [![Grayscale landscape recovered from the dots](assets/dusk-reconstruction.png)](assets/dusk-reconstruction.png) |

The two scenes use the same settings, including 60 passes and a radius of 0.65 input pixels. The reconstruction uses the distance from each point to its closest neighbor. It recovers relative shading and softens fine edges. The original image plays no part in this step.

[Generate the inputs](cli/examples/inputs.rs) · [Rebuild both studies](GUIDE.md#rebuild-the-gallery) · [Trefoil diagnostics](assets/knot.json) · [Landscape diagnostics](assets/dusk.json)

## Quick start

GBN Stipple is a pure Rust library and command-line program for headless CPU rendering. Install Rust 1.95 or later with Cargo. Run these commands from a terminal.

```sh
git clone https://github.com/ReuHomi/gbn-stipple.git
cd gbn-stipple
cargo build --release --locked
target/release/gbn-stipple-cli assets/knot-input.png \
  --points 4000 --iterations 25 --sigma 0.70 --seed 42 \
  --precision f64 --boundary reflect --output print.svg \
  --preview dots.png --reconstruct tone.png --report run.json
```

Substitute a grayscale PNG without alpha. Open `print.svg` for the vector result, `dots.png` for a magnified preview and `tone.png` for the reconstruction. Existing outputs are overwritten. See the [guide](GUIDE.md#options) for precision, scale and boundary controls.

## 02 · How it works

This implementation follows Abdalla G. M. Ahmed’s [*Serial Gaussian-Blue-Noise Stippling*](https://doi.org/10.2312/cgvc.20241226) (2024) and the adaptive gradient in Ahmed, Ren and Wonka’s [*Gaussian Blue Noise*](https://doi.org/10.1145/3550454.3555519) (2022).

1. **Seed the image.** Draw a reproducible stratified distribution weighted by darkness. Each point contributes a positive kernel. Fixed negative pixel kernels attract the points.
2. **Estimate the local spacing.** For area per point $u=WH/N$ and nearest distance $d_i$, set $a_i=u/d_i^2$. The resulting Gaussian is tall and narrow where the points crowd together.

$$
g_i(x)=a_i\exp\left(-a_i\frac{\lVert x-x_i\rVert^2}{2s^2}\right),
\qquad s=\sigma\sqrt{u}.
$$

3. **Move one point.** Apply the signed gradient with mutual shape $2a_ia_j/(a_i+a_j)$. Update affected nearest neighbors immediately. Rebuild the k-d tree and lists when any point moves more than half its spacing at the last build.
4. **Render.** Write equal-radius circles or recompute shapes from the final coordinates and sum their kernels on a pixel grid.

The [research notes](RESEARCH.md) derive the update, explain the step size and describe when local work scales linearly. The [core library](core/src/lib.rs) contains the numerical code. The [CLI](cli/src/main.rs) handles PNGs and reports.

## Single-core benchmarks

Both release runs used **10,000 points × 10,000 passes** on a 200 × 200 uniform gray field (128), seed 42 and reflected boundaries. Each process was pinned to a single logical CPU on a Linux VM reporting an Intel Xeon Platinum 8573C, with Rust 1.101.0. The runs overlapped on separate logical CPUs and shared the VM with build jobs. Times measure elapsed optimization time, including initialization. Kernel widths differ, so these timings cannot isolate the cost of precision.

| Report | σ | Time | Full rebuilds | Mean neighbors | Low-frequency power |
|---|---:|---:|---:|---:|---:|
| [f32](benchmarks/f32.json) | 0.84 | 351.56 s | 5 | 68.71 | 0.00006394 |
| [f64](benchmarks/f64.json) | 0.70 | 539.74 s | 7 | 100.98 | 0.00001832 |

[![Logarithmic radial power curves for both precision modes with the low frequency band shaded.](assets/spectrum.svg)](assets/spectrum.svg)

The shaded band covers frequencies through 0.25 cycles per nominal spacing. Independent uniform random points have expected power 1. Both point sets strongly suppress variation in this band. For a nonuniform input, the underlying image also contributes to this measurement.

The peaks near 1.00 and 1.41 cycles per spacing show residual regularity. Low-frequency suppression alone does not establish isotropy or a match to the published spectrum.

### How many neighbors?

The paper reports about 60 for f32 and 90 for f64. The count depends on kernel width and point spacing. A separate [500-pass sweep](benchmarks/neighborhoods.csv) measured **58.26 for f32 at σ = 0.78** and **89.49 for f64 at σ = 0.67**. At the shared default σ = 0.70 the means were 47.91 and 95.12. The solver uses a precision-dependent Gaussian cutoff and imposes no count limit.

The uniform field permits a separable pixel sum. General grayscale images take more work. The 12,000-point, 60-pass trefoil took 28.12 s and the landscape took 49.67 s on the same shared VM.

[Reproduce the measurements](GUIDE.md#reproduce-the-measurements) · [Read the original papers](docs/README.md) · [Citation metadata](CITATION.cff)

## Verification

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```

The tests compare the analytical gradient with finite differences, check nearest neighbors against exhaustive search after each move, and verify byte-identical coordinates and SVG output for repeated seeds.
