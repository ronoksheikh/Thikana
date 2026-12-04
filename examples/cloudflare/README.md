# Cloudflare Worker example

This example is experimental and is not a production deployment recommendation; the included model has substantial accuracy limitations. It loads a compiled WebAssembly module and model once per isolate and handles `POST /v1/detect`. No addresses are logged. Authentication and rate limiting are not implemented.

From the repository root, with a Rust WASM target and the matching wasm-bindgen CLI installed:

```sh
cargo build --locked --release -p thikana-wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir examples/cloudflare/pkg target/wasm32-unknown-unknown/release/thikana_wasm.wasm
cp models/Thikana-Base.int8 examples/cloudflare/model.bin
cd examples/cloudflare
bunx wrangler dev
```

For a browser, import `pkg/thikana_wasm.js`, call its default initialization function with the generated `.wasm` URL, then call `initModel(new Uint8Array(modelBytes))` once and `detectCity(address)` for each address. Provide the model bytes explicitly; the inference core does not fetch anything.

Cloudflare documents its `.wasm` and `.bin` module imports in [Bundling](https://developers.cloudflare.com/workers/wrangler/bundling/). The example has not been deployed or measured on Cloudflare.
