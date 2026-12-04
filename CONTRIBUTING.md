# Contributing

Issues and pull requests are welcome. Explain the problem and the evidence behind a change, and run `cargo fmt --check` and `cargo test --locked`. Add focused tests for parsing, preprocessing, training mathematics, and any behavior that changes. Avoid unsafe code unless a measured benefit and correctness tests justify it. Do not commit customer addresses, credentials, generated customer datasets, or other personal information.

Priority work before production use:

- Import and verify licensed geographic source records, hierarchy, aliases, postal codes, and ambiguous names, with provenance and source versions.
- Split source records and augmentation families before generation; create representative, manually verified evaluation sets, including privacy-preserving real addresses.
- Implement the full augmentation specification and avoid retaining district labels after location information is destroyed.
- Add minibatch training, validation metrics, checkpoint resumption, best-checkpoint selection, early stopping, calibration, and reproducible evaluation with baselines.
- Test INT8 parity and accuracy on independent sets and reject regressions; tune thresholds for wrong-assignment risk.
- Add the WASM package and parity tests, Worker example, Criterion/component benchmarks, and x86-64/ARM64 measurements.
- Review security, API authentication, memory limits, and operational deployment.

The current model and measurements are experimental, and synthetic smoke metrics are not evidence of real-world accuracy.
