# Attribution

GBN Stipple is an independent Rust implementation. The serial loop and the shaping rule follow Abdalla G. M. Ahmed, [*Serial Gaussian-Blue-Noise Stippling*](https://doi.org/10.2312/cgvc.20241226), EG UK Computer Graphics & Visual Computing, 2024.

The adaptive gradient and mutual shape follow Abdalla G. M. Ahmed, Jing Ren and Peter Wonka, [*Gaussian Blue Noise*](https://doi.org/10.1145/3550454.3555519), ACM Transactions on Graphics 41(6), 2022.

The authors of those papers retain credit for their methods and publications. See the [reading set](docs/README.md) for the original documents and [research notes](RESEARCH.md) for implementation choices.

The [input generator](cli/examples/inputs.rs) draws the trefoil and landscape procedurally. The [print example](cli/examples/plate.rs) generates the nine-petal mask and its density image. All gallery dots and grayscale reconstructions were rendered by this repository. The [spectrum plot](cli/examples/spectrum.rs) uses the committed benchmark reports.

The [Cargo lockfile](Cargo.lock) lists dependency versions. Each dependency retains its own license. The code, documentation and generated images in this repository are available under the [Apache License 2.0](LICENSE).
