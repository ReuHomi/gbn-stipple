# Reading set

These are the two source documents used to develop the solver. The original PDFs stay in the local workspace. Run the following commands from the repository root to populate a fresh checkout.

```sh
curl -fL https://abdallagafar.com/abdalla/wp-content/uploads/2024/11/Ahmed-Serial-Gaussian-Blue-Noise-Stippling.pdf -o docs/Ahmed-2024-Serial-GBN.pdf
curl -fL https://arxiv.org/pdf/2206.07798 -o docs/Ahmed-2022-GBN.pdf
sha256sum -c docs/SHA256SUMS
```

The checksums identify the copies used for this implementation. If a file is missing or changes, check the source and version before comparing equations. Running the compiled program requires an input image or a saved drawing.

1. Abdalla G. M. Ahmed. [*Serial Gaussian-Blue-Noise Stippling*](https://doi.org/10.2312/cgvc.20241226). EG UK Computer Graphics & Visual Computing, 2024. Read algorithms 2 and 3 together with §3.2.
2. Abdalla G. M. Ahmed, Jing Ren and Peter Wonka. [*Gaussian Blue Noise*](https://doi.org/10.1145/3550454.3555519). ACM Transactions on Graphics 41(6), 2022. The [arXiv preprint](https://arxiv.org/abs/2206.07798) gives the adaptive gradient and mutual shape in §4.10, equations 31 and 32.
