# Contributing

Issues and pull requests are welcome. Describe the problem and the evidence behind your change. Before submitting, run:

```sh
cargo fmt --check
cargo test --locked --workspace
```

Add focused tests for behavior changes. Avoid unsafe code unless a measured benefit and correctness tests justify it. Keep customer addresses, credentials, and generated customer datasets out of the repository.

Contributions are especially useful in these areas:

- Verify geographic records, aliases, postcodes, and ambiguous names against licensed sources. Include provenance and source versions.
- Improve address generation and prevent examples from retaining a district label when location information has been lost.
- Build independent evaluation sets with verified labels and source-separated location and augmentation families.
- Improve calibration and measure accepted-prediction precision alongside coverage and wrong assignments.
- Measure INT8 parity, inference latency, memory, and throughput on more platforms and realistic workloads.
- Improve the browser and Worker integrations, API security, and deployment documentation.

See [the evaluation report](docs/results.md) for current results and limitations. Synthetic examples alone do not establish real-world accuracy.
