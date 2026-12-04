# Project instructions

- Use Bun instead of npm for JavaScript tooling.
- Distinguish synthetic and development-set measurements from independently measured real-world accuracy.
- Keep model, training, normalization, and inference behavior reproducible. Test changes with `cargo fmt --all -- --check` and `cargo test --locked --workspace`.
- Do not commit customer addresses or other personal data. Preserve upstream geographic data attribution and licenses.
- Keep native and WebAssembly inference on the shared Rust core. Report measured performance and validation limits honestly.
