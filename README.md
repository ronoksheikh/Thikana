<div align="center">

# Thikana

**ঠিকানা · Find the Bangladesh district in an address.**

A small multilingual address classifier written in Rust. Find district and location clues in English, বাংলা, romanized Bengali, and mixed-language addresses. Run it locally, through an HTTP API, or in WebAssembly.

**Written in Rust · 1 million short addresses in 9.74 seconds · 8.07 ms model + index initialization**

<sub>One local run on a MacBook Air M4 with Base-v3, single-threaded inference, and four repeated short inputs. Initialization measures model loading, not application boot; HTTP and network time are excluded.</sub>

[Quick start](#quick-start) · [Models](#models) · [Benchmarks](#benchmarks) · [Cloudflare](#deploy-to-cloudflare) · [WebAssembly](#webassembly) · [Contributing](#contributing)

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/ronoksheikh/Thikana/tree/main/deploy/cloudflare)

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)

Created by [Ronok Sheikh](https://github.com/ronoksheikh). Contributions are welcome.

</div>

## Why Thikana?

- **64 districts and Unknown:** English and Bengali names with stable district IDs.
- **Multilingual:** Bengali, English, mixed text, and common spelling mistakes.
- **Location clues:** upazila, thana, and postcode candidates, plus ordered district mentions.
- **Small and portable:** trained INT8 models, Rust inference, WebAssembly, and no inference-time network or database.
- **Useful interfaces:** CLI, Rust library, HTTP API, browser, and Cloudflare Workers.

## Benchmarks

Measured on a **MacBook Air M4**, using the current INT8 models and single-threaded native inference:

| Model | Size | 1 million addresses | Addresses / second | Warm P95 |
| --- | ---: | ---: | ---: | ---: |
| [Thikana-Base-v3](models/Thikana-Base-v3.int8) | 849 KiB | **9.741 s** | 102,660 | 17.583 µs |
| [Thikana-Base](models/Thikana-Base.int8) | 849 KiB | **9.339 s** | 107,082 | 17.708 µs |
| [Thikana-Tiny](models/Thikana-Tiny.int8) | 589 KiB | **9.195 s** | 108,753 | 17.375 µs |
| [Thikana-Nano](models/Thikana-Nano.int8) | 329 KiB | **9.025 s** | 110,800 | 17.292 µs |

Each row is one local run cycling through four repeated short English, Bengali, mixed, and unknown inputs. The throughput loop excludes model loading, HTTP, and network time; P95 comes from a separate timing loop. Longer addresses, other machines, and Cloudflare Workers will differ. These timings do not measure accuracy.

```sh
./target/release/thikana benchmark --model models/Thikana-Base-v3.int8 --iterations 1000000
```

## Quick start

```sh
git clone https://github.com/ronoksheikh/Thikana.git
cd Thikana
cargo build --release --locked --bin thikana

./target/release/thikana predict 'boalia rajshai'
./target/release/thikana serve --port 8080
```

```sh
curl -s http://127.0.0.1:8080/v1/detect \
  -H 'Content-Type: application/json' \
  -d '{"address":"Savar Dhaka 1340"}'
```

The response includes the district and any matching upazila, thana, or postcode candidates:

```json
{
  "district": "Dhaka",
  "district_bn": "ঢাকা",
  "district_id": "BD-13",
  "status": "matched",
  "locations": [{
    "kind": "upazila",
    "name": "Savar",
    "name_bn": "সাভার",
    "district_id": "BD-13",
    "associated_postcode": "1340",
    "ambiguous": false
  }],
  "postcode_candidates": [{
    "code": "1340",
    "district_ids": ["BD-13"],
    "disputed": false
  }]
}
```

The actual response also includes confidence, source IDs, matching text, and other diagnostic fields. Location and postcode entries are **candidates**: a four-digit number may be a house number, and a source postcode is not necessarily the customer's postcode.

## More than one district

```sh
curl -s http://127.0.0.1:8080/v1/detect \
  -H 'Content-Type: application/json' \
  -d '{"address":"dhka rajshahi"}'
```

Thikana returns `status: "multiple"` and lists Dhaka followed by Rajshahi in `districts`. It leaves the top-level `district` empty so the caller can decide which destination is intended. The entries are text matches, not proof that the input contains two separate addresses.

Inputs without enough geographic evidence return `status: "unknown"` and a `reason`. `confidence` is zero when no single district is accepted; `model_confidence` is the neural network's raw softmax output and is not a guarantee of correctness. Name matches can be ambiguous, and approximate spelling matches can be wrong. `evidence_truncated` indicates that bounded processing skipped potential evidence.

## Models

| Model | Embedding dimensions | INT8 file | Training |
| --- | ---: | ---: | --- |
| [Base](models/Thikana-Base.int8) | 48 | 849 KiB | 2 million generated examples, 20 epochs |
| [Base-v3](models/Thikana-Base-v3.int8) | 48 | 849 KiB | 3 million generated examples, 20 epochs |
| [Base-v4](models/Thikana-Base-v4.int8) | 48 | 849 KiB | 3 million generated examples, 20 epochs, parallel batches |
| [Base-v5](models/Thikana-Base-v5.int8) | 48 | 849 KiB | Base-v3 continued with parallel batches; best checkpoint at epoch 2 |
| [Base-100m](models/Thikana-Base-100m.int8) | 48 | 849 KiB | Base-v3 continued with 100 million generated examples; candidate |
| [Tiny](models/Thikana-Tiny.int8) | 32 | 589 KiB | 1 million generated examples, 10 epochs |
| [Nano](models/Thikana-Nano.int8) | 16 | 329 KiB | 2 million generated examples, 10 epochs |

Download the linked trained weights directly; training is not required to use them. The CLI uses `models/Thikana-Base-v3.int8` by default. Checksums are in [`models/SHA256SUMS`](models/SHA256SUMS). Each model started from randomly initialized weights. FP32 files are also available in [`models/`](models/), and the earlier model files can be downloaded from [Releases](https://github.com/ronoksheikh/Thikana/releases).

Base-100m improved the known-name development score but had lower coverage on the postal sets, so Base-v3 remains the default. The models are evaluated on generated data derived from public geographic sources. Some evaluation records overlap the evidence index, and no representative customer-address test set has been measured. Results include both **precision and coverage**; see [the evaluation report](docs/results.md) for the data, methods, and mistakes.

## How it works

A character n-gram neural network produces district scores. A separate geographic index checks whether location names and postal clues support the result. Shared names, conflicting postal records, and unsupported inputs can cause an abstention. Explicit district mentions are returned in the order they appear.

Thikana supports 64 districts and an Unknown class. It uses Unicode normalization, Bengali digit conversion, deterministic feature hashing, mean-pooled embeddings, and an INT8 deployment format. Model weights and the index are loaded once; inference needs no network, database, or external ML runtime.

## API

| Endpoint | Request |
| --- | --- |
| `POST /v1/detect` | `{ "address": "..." }` |
| `POST /v1/detect/batch` | `{ "addresses": ["...", "..."] }` — up to 100 |
| `GET /v1/model/info` | Model configuration and class metadata |
| `GET /health` | Liveness |

The server listens on `127.0.0.1:8080` by default, limits requests to 512 KiB and addresses to 4,096 UTF-8 bytes, and does not log raw addresses by default. Set `THIKANA_API_KEY` and send an `x-api-key` header to protect the model endpoints. Use a TLS-terminating proxy and rate limits when exposing an API.

## Rust

```toml
[dependencies]
thikana-core = { git = "https://github.com/ronoksheikh/Thikana.git" }
```

```rust
use thikana_core::{Scratch, Thikana};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("models/Thikana-Base-v3.int8")?;
    let model = Thikana::from_bytes(&bytes)?;
    let mut scratch = Scratch::default();
    let result = model.predict_with_scratch("boalia rajshai", &mut scratch)?;
    println!("{:?}", result.district);
    Ok(())
}
```

The core also provides `predict`, `predict_top_k`, `predict_batch`, and `model_info`. See the [model format](docs/model-format.md) for the binary layout.

## Deploy to Cloudflare

[![Deploy to Cloudflare](https://deploy.workers.cloudflare.com/button)](https://deploy.workers.cloudflare.com/?url=https://github.com/ronoksheikh/Thikana/tree/main/deploy/cloudflare)

The button opens Cloudflare's deployment flow. Sign in, connect your Git account, and configure the Worker in your own account. The [Worker package](deploy/cloudflare/) includes compiled WebAssembly and Base-v3 weights, so it does not need a Rust build or model training.

```sh
curl https://YOUR-WORKER.workers.dev/v1/detect \
  -H 'Content-Type: application/json' \
  -d '{"address":"Savar Dhaka 1340"}'
```

Batch detection, health, model information, and optional API-key authentication are supported. See the [Worker instructions](deploy/cloudflare/README.md) for setup and limits.

## WebAssembly

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
cargo build --release --locked -p thikana-wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir examples/cloudflare/pkg \
  target/wasm32-unknown-unknown/release/thikana_wasm.wasm
cp models/Thikana-Base-v3.int8 examples/cloudflare/model.bin
bun examples/browser/serve.ts
```

Open `http://127.0.0.1:8788` for the browser demo. The page loads the WASM module and model once; predictions run locally. The deployable [Cloudflare Worker package](deploy/cloudflare/) includes prebuilt WASM and model weights.

## Training and evaluation

```sh
# Generate examples from the geographic snapshots
cargo run --release --locked --bin prepare

# Train a model with ten workers
cargo run --release --locked --bin thikana -- train \
  --input data/geo-train.jsonl --output models/local.f32 \
  --epochs 20 --dimensions 48 --batch-size 256 --threads 10 \
  --learning-rate 2 --seed 4242

cargo run --release --locked --bin thikana -- quantize \
  --input models/local.f32 --output models/local.int8
```

For a larger deterministic training set, the geographic generator accepts a sample count, output path, and seed. `--train-only` preserves the existing evaluation files:

```sh
cargo run --release --locked --bin prepare -- \
  --samples 100000000 --seed 20261206 \
  --output data/geo-train-100m.jsonl --train-only
```

This writes approximately 5 GB of generated data. More generated examples reuse the same source geography; they are not a substitute for independently verified addresses.

Training streams JSONL and uses synchronous mini-batches with sparse embedding updates. Add `--validation path/to/file.jsonl` and `--patience 4` to select a checkpoint, or `--resume path/to/model.f32` to continue training an FP32 checkpoint. Set `--dimensions` and `--buckets` to match the checkpoint; the learning-rate schedule restarts for the new run. Keep validation examples separate from training families and geographic sources when measuring generalization.

For a local CSV of manually verified deliveries, `evaluate-verified` reports aggregate counts without writing another copy of the addresses. Labels must be verified district IDs (`BD-01` through `BD-64`), rather than previous model predictions.

```sh
cargo run --release --locked --bin thikana -- evaluate-verified \
  --input /path/to/private/verified.csv \
  --model models/Thikana-Base-v3.int8 \
  --address-column address --district-column verified_district_id
```

Re-run the native benchmark or tests:

```sh
./target/release/thikana benchmark --model models/Thikana-Base-v3.int8 --iterations 1000000
cargo test --locked --workspace
```

The geographic snapshots and their licenses are in [`data/source/`](data/source/). The evidence indexes are bundled with the inference code, not inside each model file.

## Contributing

Names, spellings, postal records, evaluation data, and platform testing all benefit from local knowledge. Read [CONTRIBUTING.md](CONTRIBUTING.md), open an issue, or send a pull request. Please keep customer addresses and other personal data out of the repository.

Created by [Ronok Sheikh](https://github.com/ronoksheikh) · [MIT License](LICENSE)
