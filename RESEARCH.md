# From kernel shapes to a serial update

[Gallery](README.md) · [Source documents](docs/README.md) · [Reproduction commands](GUIDE.md)

## Units and signs

Use pixel coordinates in the rectangle $[0,W] \times [0,H]$. A pixel at column $c$ and row $r$ has center $(c+1/2,r+1/2)$. Define $u=WH/N$ and $s=\sigma\sqrt{u}$, where the CLI option `--sigma` specifies a width in nominal spacings.

The initial samples are independent draws from the joint CDF of the pixel masses, placed uniformly within each selected cell. This matches the weighted random start in figure 11 of Ahmed, Ren and Wonka (2022). SplitMix64 supplies the random numbers.

The `stratified` option keeps the start used through version 0.4. [pixels.rs](core/src/pixels.rs) divides the row distribution into strips of prescribed mass, then stratifies the horizontal distribution of each strip. SplitMix64 jitters both coordinates within the central 76% of each stratum. The limited jitter leaves a square lattice in the start, and the serial updates sharpen it on flat areas. Jitter across the full stratum also left anisotropy of 4 to 6 in a separate trial, so the default does not use strata.

A random start holds local surpluses. They can push a point across the edge of the drawing into an empty area. No pixel kernel attracts it there, and its step grows with its isolation. The solver therefore rejects a move if the destination cell and its eight neighbors all have zero mass. The papers do not describe this rule. The author's program has a similar option, `-Z`, which is off by default.

For pixel darkness $m_p=255-I_p$ and total darkness $M$, the fixed pixel mass is $w_p=-Nm_p/M$. All samples have mass $+1$, so the signed masses sum to zero. We choose the pixel shape $a_p=WHm_p/M$ to track relative density. White pixels contribute nothing. The paper describes the negative kernels and leaves these discretization choices open.

## Linear weights and masks

For a scalar field, use the supplied nonnegative weight as $m_p$. Dividing all values by the maximum keeps their ratios and bounds the sum. The solver computes a separate kernel for each real value. Grayscale inputs retain the 256-entry lookup table.

A mask removes the mass of cells whose centers cannot fit the requested inset. Random seeding draws from the remaining cells. The stratified option divides their cumulative mass in row order. Within a selected cell, jitter shrinks toward its center until the position fits. If an edge or a corridor leaves almost no room, the solver tries mirrored jitter and then jitter along one axis. A cell that permits only its exact center can still hold coincident samples. Each subsequent move is accepted only if its destination fits. The [disk test](core/src/mask.rs) computes the squared distance to the nearest point of every excluded unit square in the bounding box. This geometry applies to the working grid. Narrow features can disappear when the grid is reduced or the inset increases.

## A single move

Ahmed (2024), algorithm 2 gives $a_i=u/d_i^2$, where $d_i$ is the Euclidean distance to the closest other sample. We floor the squared distance at $u\epsilon$ for the selected scalar type. Hold the shapes fixed while differentiating.

For each other sample or nonzero pixel $j$, set $b_{ij}=2a_ia_j/(a_i+a_j)$. Equations 31 and 32 in Ahmed, Ren and Wonka (2022) give the following gradient, with signed weights for the density map.

$$
\nabla E_i = -\frac{\pi}{N}\sum_{j\ne i} w_j b_{ij}^2
\exp\left(-\frac{b_{ij}\lVert x_i-x_j\rVert^2}{2s^2}\right)(x_i-x_j).
$$

[optimize.rs](core/src/optimize.rs) accumulates $F_i=-(N/\pi)\nabla E_i$ and moves to $x_i+\eta_iF_i$ before applying the boundary rule. Our step size is $0.10/(\sigma^2a_i^2)$, reduced as needed to limit the move to $0.2d_i$. The scalar step absorbs the constant factor. A zero force leaves the point fixed. A finite-difference test differentiates the signed loss in equation 30 while keeping the shapes fixed.

Each move becomes visible immediately. We rescan the moving point, replace any closer neighbor and rescan any point whose previous nearest moved away. This last case implements step 8 of algorithm 3. Removing it can leave stale shapes even when the moving point has a correct new neighbor.

## Differences from the author's program

The [supplementary program](https://abdallagafar.com/) for Ahmed (2024) settles several choices that the paper leaves open. Its width option `g` equals $\sqrt{2}\sigma$, so its default of 1 corresponds to $\sigma=0.707$ here.

| Choice | Author's program | This implementation |
|---|---|---|
| Start | Weighted random | Weighted random |
| Pixel kernel | Fixed width, 0.5 pixels by default | Width follows the pixel density |
| Step at unit shape | $0.0625/\sigma^2$, divided by the highest relative density | $0.10/\sigma^2$ |
| Step scaling | $a_i^{-1/2}$ on the gradient | $a_i^{-2}$ on the gradient |
| Displacement limit | $0.5d_i$ | $0.2d_i$ |
| Move outside the image | Rejected | Reflected or clamped |
| List check | Once per pass | After every move |

The fixed pixel width bounds the pixel search and lets the exponential separate by axis. Density-shaped pixel kernels need a wider search with one exponential per pixel. This probably explains most of the time difference on images. These trials do not isolate the effect of each choice.

## Support and cost

[neighbors.rs](core/src/neighbors.rs) uses a balanced k-d tree. At a rebuild we include each pair within $ks/\sqrt{b_{ij}}$, where $k=\max(6,\sqrt{-2\ln\epsilon})$. This gives 6.00 standard deviations for f32 and 8.49 for f64. Searching from the wider kernel catches pairs across sharp transitions. The force list is an approximation between rebuilds as the shapes and distances change.

A second list handles nearest neighbors. If neither point has crossed its rebuild threshold, the previous nearest of point $i$ is still within $2d_i$ using its original spacing. A new nearest must therefore have started within $3\max(d_i,d_j)$. The code retains these candidates and rebuilds both lists immediately if **any** displacement exceeds half its original nearest distance. The initial construction is excluded from the rebuild count. The tests compare all maintained neighbors against exhaustive search after every move.

Under bounded local occupancy, the sample interaction work per pass is linear in the number of points. Tree construction, range queries, and pixel work have separate costs. Densely clustered points and wide kernels can increase those costs. For a uniform image the pixel sum separates by axis. For general images the solver first bounds a search box by the widest nonzero pixel kernel. It then partitions the box into 12 × 12 tiles. Each tile stores the smallest positive pixel shape. The corresponding kernel has the widest support on that tile. If the distance to the tile bounds already exceeds this support, the tile contributes nothing. An empty tile always drops out. The implementation merges adjacent surviving spans and scans in row order. A test checks exact equality with exhaustive force accumulation for both precision modes. Pixel visits count candidates after pruning, including zero-weight pixels in retained spans. The separable path counts the two axis scans.

## Measuring clearances

[Layout](core/src/layout.rs) transforms working coordinates to page coordinates with one uniform scale and translation. Edge clearance equals center distance minus the common diameter. A fresh k-d tree measures the closest pair. When the minimum violates a threshold, a radius search counts every unordered pair below the larger of the required center distance and the diameter plus the required gap. The overlap count uses the diameter alone. Pair comparisons allow a relative tolerance of 16 machine epsilons for tangency. Counting violations can take quadratic time when the threshold covers the whole drawing. Checking the final disks against the mask and artwork uses their exported radius even when sampling used a different inset.

## Reconstruction and spectral checks

[render.rs](core/src/render.rs) rebuilds shapes from final coordinates and sums $a_i\exp(-a_i\lVert x-x_i\rVert^2/(2s^2))$ at pixel centers. In fixed mode the peak becomes black and zero density becomes white. The original map and optimizer neighbor lists are unnecessary. Peak scaling loses absolute exposure. Two constant gray inputs of equal size produce the same density after normalization.

Matched mode saves an extra scalar, the mean gray level after orientation and compositing. If $C$ is one minus this mean divided by 255, the initial radius for $N$ disks is $\sqrt{CWH/(N\pi)}$. Clipping and overlaps reduce coverage. The solver evaluates the antialiased disk raster and bisects the radius up to 14 times, limiting it to 1.25 nominal spacings. The calibration image targets 144 pixels per point, with an area budget of 65,536 to 1,048,576 pixels before aspect-ratio rounding. The output size can affect final coverage. For a prescribed radius, the count starts at $CWH/(\pi r^2)$ and is refined by the ratio of target to observed coverage. Each attempt changes the count by at most a factor of two.

Matched reconstruction bisects a gain in the range 0 to 64 on the peak-normalized field before clipping to the available gray range. The mean provides an exposure reference. Fine detail still depends on the original sampling resolution.

[spectrum.rs](core/src/spectrum.rs) computes the point DFT in f64 without rasterizing circles. For each nonzero mode $(k,l)$ it measures

$$
P(k,l)=\frac{1}{N}\left|\sum_j e^{2\pi\mathrm{i}(kx_j/W+ly_j/H)}\right|^2.
$$

Only one member of each conjugate pair contributes. Frequencies use cycles per nominal spacing. The first bin is centered at $\sqrt{u}/\max(W,H)$. Bin centers are integer multiples of this width, capped at 160 bins and approximately 1.5 cycles per spacing. Low power averages individual modes in bins centered at or below 0.25, with at least one bin. Independent uniform random points have expected power 1. A small value indicates suppressed long-wavelength variation on a uniform field. On an image, the intended shading itself contributes low-frequency power.

Anisotropy is the variance of the power in each annulus divided by its squared mean. Independent random points and isotropic blue noise score about 1 because the power of one point set follows an exponential distribution at each frequency. A lattice concentrates the power in a few directions and scores much higher.
