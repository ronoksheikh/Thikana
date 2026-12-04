<div align="center">

# Thikana

**ঠিকানা · Find the Bangladesh district in an address.**

A small, multilingual district classifier written in Rust — built for English, বাংলা, romanized Bengali, mixed-language addresses, and common spelling mistakes. Run it locally, behind an HTTP API, or in WebAssembly.

**Written in Rust · 1 million short addresses in 9.52 seconds · 2.61 ms model + index initialization**

<sub>Measured once on a MacBook Air M4 using the experimental Base-v3 model, single-threaded native inference, and four repeated short inputs. Initialization is model loading, not a full application boot. Accuracy is not production-validated.</sub>

[Quick start](#quick-start) · [Models](#models) · [Benchmarks](#benchmarks) · [WebAssembly](#webassembly-and-cloudflare-workers) · [Contributing](#contributing)

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org/)
[![Status: experimental](https://img.shields.io/badge/status-experimental-yellow.svg)](#accuracy-and-limitations)

Created by [Ronok Sheikh](https://github.com/ronoksheikh). Contributions are welcome.

</div>

> **Experimental research release:** Thikana is not reliable enough to automatically assign courier districts. It can be confidently wrong, especially for unseen localities and ambiguous names. Do not use the model's probability as a guarantee of correctness. Review [accuracy and limitations](#accuracy-and-limitations) before using it.

## Why Thikana?

Bangladesh delivery addresses rarely come in one clean format. A district might appear as `Rajshahi`, `রাজশাহী`, or a misspelling alongside road numbers, neighborhoods, and irrelevant text. Thikana explores a small neural-network approach to Bangladesh district detection and address classification without a hosted AI service or external inference engine.

- **64 districts + Unknown:** returns a canonical English name, Bengali name, and stable district ID when its thresholds accept a prediction. A district is not necessarily a city or metropolitan area.
- **Multilingual preprocessing:** Unicode NFC, Bengali digits, mixed English and Bengali, and deterministic character n-grams.
- **Small models:** 329–849 KiB INT8 model files, with FP32 versions available for research.
- **Portable Rust inference:** model weights are loaded once; native and WASM use the same core. No runtime network or database access is needed for inference.
- **Flexible integration:** Rust library, CLI, Axum HTTP API, browser WASM, and a Cloudflare Worker example.
- **Trainable from scratch:** no pretrained model, Python, PyTorch, ONNX Runtime, TensorFlow, or external ML inference runtime.

## Quick start

Download or clone this repository. Rust and Cargo are required.

```bash
git clone https://github.com/ronoksheikh/Thikana.git
cd Thikana
cargo build --release --locked --bin thikana

# Uses the experimental Thikana-Base-v3 by default
./target/release/thikana predict 'boalia rajshai' --top-k 3

# Try a smaller model
./target/release/thikana predict 'sylht' --model models/Thikana-Nano.int8
```

Start the local API:

```bash
./target/release/thikana serve --port 8080
```

```bash
curl -s http://127.0.0.1:8080/v1/detect \
  -H 'Content-Type: application/json' \
  -d '{"address":"boalia rajshai"}'
```

Example response (confidence varies by model):

```json
{
  "district": "Rajshahi",
  "district_bn": "রাজশাহী",
  "district_id": "BD-54",
  "confidence": 1.0,
  "status": "matched",
  "model_version": "0.2.0-experimental"
}
```

Responses also contain the margin, Unknown probability, and requested candidates. A rejected prediction has `"district": null` and `"status": "unknown"`.

## Models

All models were trained from random initialization on generated examples derived from public Bangladesh district, upazila, and union records. Download the model files from [Releases](https://github.com/ronoksheikh/Thikana/releases), or use the copies in [`models/`](models/). INT8 models contain quantized embeddings and FP32 classifier weights; corresponding FP32 models are included.

| Model | Embedding dimensions | INT8 size | Training run | Intended tradeoff |
| --- | ---: | ---: | --- | --- |
| **Thikana-Base** | 48 | 849 KiB | 2 million examples, 20 epochs | Largest model; best known-location score in this evaluation |
| **Thikana-Tiny** | 32 | 589 KiB | 1 million examples, 10 epochs | Smaller original geographic model |
| **Thikana-Nano** | 16 | 329 KiB | 2 million examples, 10 epochs | Smallest and fastest in this benchmark |

These names describe size, not a production quality guarantee. Each model has accuracy limitations and the current INT8 artifacts have not passed the original production release criteria. See [measurements and evaluation](docs/results.md).

## Benchmarks

**Current guarded Base-v3:** 1,000,000 short addresses in **9.515 seconds**, 105,096 addresses/s, warm P95 **17.625 µs**, and model plus evidence-index initialization **2.605 ms** on a MacBook Air M4. This is one local native microbenchmark run, with four repeated inputs; it excludes HTTP and does not measure real-world accuracy.

```bash
./target/release/thikana benchmark --model models/Thikana-Base-v3.int8 --iterations 1000000
```

Measured on the **MacBook Air with Apple M4 and 16 GB RAM**, using a release build and single-threaded native inference. These historical v0.1.0 measurements were taken before the geographic evidence guard was added. Each throughput measurement processed **1,000,000 addresses** in a warm loop, cycling over four short English/Bengali/mixed/unknown examples. Model loading and the separate per-request latency loop are excluded from the one-million-address time. P95 was measured in that separate loop.

| INT8 model | Time for 1 million addresses | Throughput | Warm P95 |
| --- | ---: | ---: | ---: |
| Thikana-Base | **1.857 s** | 538,420 addresses/s | 2.708 µs |
| Thikana-Tiny | **1.691 s** | 591,475 addresses/s | 2.584 µs |
| Thikana-Nano | **1.556 s** | 642,628 addresses/s | 2.416 µs |

These are local microbenchmark measurements on short, repeated inputs, not API, network, disk, sustained service, or Cloudflare Worker throughput. Longer addresses and different hardware can be slower. They do not measure accuracy.

Measure the current, guarded implementation on your machine (results will differ from the historical table):

```bash
./target/release/thikana benchmark --model models/Thikana-Base.int8 --iterations 1000000
./target/release/thikana benchmark --model models/Thikana-Tiny.int8 --iterations 1000000
./target/release/thikana benchmark --model models/Thikana-Nano.int8 --iterations 1000000
```

## Accuracy and limitations

The following is an experimental check on data from the same geographic source as training. Known-location variants can overlap training mutations. Held-out locality names exclude exact training aliases, but geographic relationships and other forms of leakage are not fully isolated. None of these sets is a representative customer-address dataset.

| INT8 model | Known location variants: correct among accepted | Held-out locality names: correct among accepted | Ambiguous aliases: Unknown recall |
| --- | ---: | ---: | ---: |
| Base | 96.54% (5,911 / 6,123); 96.24% coverage | 16.62% (178 / 1,071); 70.65% coverage | 25.00% (99 / 396) |
| Tiny | 95.50% (5,523 / 5,783); 90.90% coverage | 17.85% (158 / 885); 58.38% coverage | 40.15% (159 / 396) |
| Nano | 90.99% (4,927 / 5,415); 85.11% coverage | 16.53% (165 / 998); 65.83% coverage | 39.14% (155 / 396) |

For example, Base confidently misclassified `রাজসাহি` as Rangamati in a development demo. A real customer-address evaluation, independent source verification, reliable unknown detection, and calibration are still needed. A model cannot reliably identify an unseen locality from its name alone without the relevant geographic information. Our [evaluation report](docs/results.md) includes methodology, failed cases, quantization comparisons, and limitations.

## HTTP API

The server binds to `127.0.0.1:8080` by default and loads the model once. To use a different model, pass `--model models/Thikana-Tiny.int8`.

| Endpoint | Description |
| --- | --- |
| `POST /v1/detect` | `{ "address": "..." }` |
| `POST /v1/detect/batch` | `{ "addresses": ["...", "..."] }`, maximum 100 |
| `GET /v1/model/info` | Architecture, class metadata, and threshold information |
| `GET /health` | Liveness |

Requests are limited to 512 KiB; individual addresses are limited to 4,096 UTF-8 bytes. Raw addresses are not logged by default. Set `THIKANA_API_KEY` to require the `x-api-key` header on model endpoints. The API is experimental and not security-audited; add TLS, authentication, rate limiting, and operational safeguards before exposing it.

## Rust library

Add the core crate as a local workspace dependency, or depend on the repository:

```toml
[dependencies]
thikana-core = { git = "https://github.com/ronoksheikh/Thikana.git" }
```

```rust
use thikana_core::{Thikana, Scratch};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = Thikana::from_bytes(include_bytes!("../models/Thikana-Base.int8"))?;
    let mut scratch = Scratch::default();
    let result = model.predict_with_scratch("boalia rajshai", &mut scratch)?;
    println!("{:?}: {}", result.district, result.confidence);
    Ok(())
}
```

Use the correct relative path for your project. The library also provides `predict`, `predict_top_k`, `predict_batch`, and `model_info`. Model parsing validates the version, lengths, and checksum; see the [binary format](docs/model-format.md).

## WebAssembly and Cloudflare Workers

The WASM package shares the Rust inference code and accepts model bytes explicitly. Initialization is performed once; subsequent calls use the loaded model and reusable scratch buffers.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.105 --locked
cargo build --release --locked -p thikana-wasm --target wasm32-unknown-unknown
wasm-bindgen --target web --out-dir examples/cloudflare/pkg \
  target/wasm32-unknown-unknown/release/thikana_wasm.wasm
cp models/Thikana-Base.int8 examples/cloudflare/model.bin
bun examples/browser/serve.ts
```

Open `http://127.0.0.1:8788` for the browser demo. It fetches the WASM and model once from the local demo server; predictions run in the browser. See the [Worker example](examples/cloudflare/README.md) and [measurement report](docs/results.md). Native/WASM decisions matched on 100 demo cases for all three models. The Worker example was tested with Wrangler locally; an actual browser, Cloudflare CPU usage, and x86-64 performance have not yet been measured in this environment. Rust supports many targets, but compatibility everywhere is not guaranteed.

## Training and evaluation

```bash
# Generates three million examples from data/source/ using the fixed generator seed
cargo run --release --locked --bin prepare

# Train from random initialization; keep outputs separate from shipped files
cargo run --release --locked --bin thikana -- train \
  --input data/geo-train.jsonl --output models/local.f32 \
  --epochs 20 --seed 4242 --dimensions 48 --model-version 0.2.0-experimental
cargo run --release --locked --bin thikana -- quantize \
  --input models/local.f32 --output models/local.int8
cargo run --release --locked --bin thikana -- evaluate \
  --model models/local.int8 --input evaluation/geo-v1-unseen.jsonl
cargo test --locked --workspace
```

Training uses streaming JSONL, FP32 embeddings, a mean-pooled character n-gram network, softmax cross-entropy, and sparse embedding updates. The current trainer uses parallel synchronous mini-batches; historical models used example-by-example SGD. Current limitations include no production calibration, no real-customer importer, no geographic import command, incomplete augmentation and split isolation, and no validated real-world accuracy. The older Tiny model was trained with an earlier generator revision and is not exactly reproducible from the current generator. The upstream dataset is attributed and licensed in [`data/source/`](data/source/).

## Contributing

Thikana is open source and built for community contribution. Geographic source verification, better dataset splits, Bengali and romanized spelling variants, evaluation data, calibration, performance tests, platform testing, and documentation are especially welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) and [AGENTS.md](AGENTS.md).

Please never commit real customer addresses, phone numbers, or other personal data. Open an issue or pull request at [github.com/ronoksheikh/Thikana](https://github.com/ronoksheikh/Thikana).

Created by **Ronok Sheikh** · [MIT License](LICENSE)

## Multiple district mentions and evidence checks

The current development inference code can report distinct district mentions in their input order:

```bash
curl -s http://127.0.0.1:8080/v1/detect \
  -H 'Content-Type: application/json' \
  -d '{"address":"dhka rajshahi"}'
```

The response has `"status": "multiple"`, `"district": null`, and a `districts` array whose first two entries are Dhaka and Rajshahi. Each entry includes the normalized `matched_text` and `match_type` (`exact` or `approximate`). These are **possible mentions**, not proof that the input contains two separate delivery addresses. The caller must resolve the destination; the API does not automatically select the first mention for routing.

For single-district decisions, the neural classifier must agree with a bundled offline geographic evidence index. Unsupported, shared, conflicting, foreign-country, disputed-postcode, or low-scoring inputs return `unknown` with a `reason`. This index uses exact names, postal codes, aliases, and bounded approximate district-name matching from the attributed sources; it is a supplemental guard, not a replacement for the neural classifier. It may reject real addresses absent from the sources or sharing a foreign country name; approximate matches and source records can be wrong. It cannot prove that an address exists or eliminate confident errors.

For `unknown` and `multiple`, `confidence` is 0 to indicate no accepted single-district decision; it is not a calibrated probability that the address is invalid. `model_confidence` exposes the raw highest model softmax output for diagnostics and can be high even when the guard rejects it. The score for an accepted prediction is also not a guarantee of correctness.

The built-in evidence index adds code and data to the native/WASM runtime and is not stored inside the model file. The benchmark table above describes the original release before this guard was added; current timings must be measured with the current binary. The new training generator uses three million examples and the additional attributed geographic snapshot; exact prior-release model reproduction requires the prior generator revision.

### Experimental expanded-data model

`models/Thikana-Base-v3.int8` and `models/Thikana-Base-v3.f32` are newly trained candidates using three million generated examples and the expanded geographic snapshot. To try the INT8 model explicitly:

```bash
cargo run --release --locked --bin thikana -- serve --model models/Thikana-Base-v3.int8 --port 8080
```

The new model and guard are experimental. On the 100-case development demo, they made no wrong accepted district assignments but rejected 19 of 80 known cases. A separate postal compilation is now part of the evidence index, so its test results are **not independent accuracy measurements**. Real-world accuracy and coverage are still unknown. See the [V3 report](docs/results.md#expanded-data-and-guarded-v3-experiment).

The model's top-k `candidates`, `model_confidence`, and `unknown_probability` are raw neural outputs and can disagree with the geographic guard. The `districts` array reports detected text mentions, not verified delivery locations. In particular, a `multiple` response never selects the first district as the delivery district.

### Upazila, thana, and postcode evidence

Responses can include two optional arrays:

- `locations` contains exact source-name matches for upazilas and metropolitan thanas, including the English and Bengali names, source location ID, parent district ID, associated source postcode, and an `ambiguous` flag.
- `postcode_candidates` contains recognized four-digit strings, their possible district IDs, and a `disputed` flag.

These are **candidates, not verified address components**. A four-digit house number can look like a postcode; an associated postcode is a value in the source record, not necessarily the customer's postcode. A source name may refer to several places, and data can be stale or conflicting. Fields may be present even when the overall result is `unknown` or `multiple`; do not use them to silently override those statuses. Evidence collection is bounded; `evidence_truncated` indicates that potential details or approximate matches were skipped, and exceeding the approximate-match limit prevents a single accepted decision. Approximate district matches are not presented as exact upazila/thana matches. The detailed records are built from the attributed source snapshot with `build_lexicon`.

### Evaluate verified deliveries privately

If you have a manually verified customer-delivery CSV, use a local file outside version control. The label must be the verified delivery district's stable ID (`BD-01` through `BD-64`), not an old prediction. This command streams the input and prints aggregate counts only; it does not create a copy of the addresses:

```bash
cargo run --release --locked --bin thikana -- evaluate-verified \
  --input /path/to/private/verified.csv \
  --model models/Thikana-Base-v3.int8 \
  --address-column address --district-column verified_district_id
```

The report includes accepted-prediction precision, coverage, wrong assignments, rejected examples, and per-district counts. It does not measure Unknown recall because all rows must have a verified delivery district; evaluate verified Unknown cases separately. Protect the input file and terminal output according to your own data policy. This command does not anonymize or store the input.

### Parallel training

The current trainer supports synchronous mini-batches and uses all available logical CPUs by default. Workers compute gradients from immutable weights; updates are aggregated in input order and applied without concurrent writes. It streams the training JSONL, uses sparse embedding updates, and can select a best checkpoint with an optional validation file and early stopping. `--threads`, `--batch-size`, `--learning-rate`, `--validation`, and `--patience` control the run. A manually verified, independent validation set is needed before production decisions; synthetic and source-overlapping validation cannot demonstrate real-world quality.

```bash
cargo run --release --locked --bin thikana -- train \
  --input data/geo-train.jsonl --output models/experiment.f32 \
  --epochs 20 --dimensions 48 --batch-size 256 --threads 10 \
  --learning-rate 2 --seed 4242 --validation data/validation-v4.jsonl --patience 4
```

`data/validation-v4.jsonl` is not distributed: construct a suitable validation set yourself. The development run described in the report assembled one from existing synthetic evaluation files. The trainer now uses mini-batches rather than the earlier example-by-example SGD, so the commands above do not reproduce the historical V3 weights.

### V4 research candidate

The repository also contains `models/Thikana-Base-v4.int8` and its FP32 checkpoint, trained with ten workers and validation-based checkpoint selection. It improved postcode-only coverage on a source-overlapping development set, but had lower accepted precision on another development set than V3. **It is not promoted as a safer model or production release.** See the [ten-worker experiment](docs/results.md#ten-worker-mini-batch-experiment-and-geographic-details).
