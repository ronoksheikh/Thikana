# Experimental measurements

Measured locally on the available ARM64 macOS machine with a release build. The model was trained on 65,000 generated examples (seed 42), 10 epochs, default dimensions and buckets, and evaluated on 6,500 generated examples (seed 123). These examples share district names, construction templates and augmentation families with training, so the numbers are smoke checks only, not independent estimates. No real addresses were available.

| Measurement | FP32 | INT8 |
| --- | ---: | ---: |
| Smoke coverage (all examples) | 97.09% | 97.09% |
| Smoke accepted-prediction precision | 100% | 100% |
| Smoke Unknown precision | 52.91% | 52.91% |
| Smoke Unknown recall | 100% | 100% |
| Model file size | 2,110,425 bytes | 603,097 bytes |

The Unknown metric counts every rejected prediction as Unknown. Identical aggregate metrics do not establish per-example parity or independent accuracy. The experimental INT8 model is not approved for release.

A simple timing loop over four short inputs, 10,000 iterations, gave INT8 cold load 192 µs and warm P50 1.875 µs, P95 3.000 µs, P99 4.458 µs. This is a local smoke measurement, not a Criterion benchmark, a comprehensive workload, or a Cloudflare measurement. Memory, component timings, throughput, x86-64, WASM, real-world precision and coverage, true held-out categories, baseline comparisons, and actual deployment CPU costs have not been measured. Targets cannot be claimed.

## Geographic-source experiment (2026-12-04)

The separate `Thikana-Tiny` model was trained from seeded random weights on 1,000,000 synthetic examples over 10 epochs. The generator used the attributed geographic snapshot in `data/source/`, with 3,181 training locations and 758 held-out locations after filtering exact names. Training loss fell from 0.6944 to 0.0213; this is not a generalization metric. Each locality is evaluated in English and Bengali. The known-location spelling set can overlap training mutations; the other sets share the source snapshot and are not independently verified.

| Set | Model | Examples | Coverage | Correct among accepted | Unknown recall |
| --- | --- | ---: | ---: | ---: | ---: |
| Mutations of known locations | FP32 | 6,362 | 90.93% | 95.52% | n/a |
| Mutations of known locations | INT8 | 6,362 | 90.90% | 95.50% | n/a |
| Held-out locality names | FP32 | 1,516 | 58.51% | 17.93% | n/a |
| Held-out locality names | INT8 | 1,516 | 58.38% | 17.85% | n/a |
| Held-out ambiguous aliases | FP32 | 396 | 58.84% | 0% | 41.16% |
| Held-out ambiguous aliases | INT8 | 396 | 59.85% | 0% | 40.15% |

The ambiguous-alias set contains only Unknown labels, so its accepted precision is zero by definition and its unknown precision is not a useful standalone measure. On the held-out locality set, 727 of 885 INT8 accepted predictions were wrong. Among these example categories, the observed INT8 decline in ambiguous-alias Unknown recall is 1.01 percentage points; the INT8 model does not satisfy the requested release gate. No calibrated threshold selection or independent accuracy degradation measurement has been performed. **Both artifacts are rejected for production use.** For example, `চট্রগ্রাম` was incorrectly accepted as Lalmonirhat with 99.48% model probability. Model confidence can therefore be severely misleading.

The evaluations do not measure real-world customer addresses, genuine unseen spelling families, held-out locations from independent sources, overall Unknown precision, or real-world coverage. Geographic locality membership and aliases require authoritative verification. The original pre-renaming artifacts had the following hashes (the distributed files have new headers and hashes):

- FP32 SHA-256: `4d82c773e27b8e22f71654bb00ad55fed4272e25074cf21b84a538ec2740fdd1`
- INT8 SHA-256: `ca9bf2f70587dad0f50df20bcab66377312a51b63ea2b9e257f01e96c021d477`

## V2 training and portability experiment (2026-12-04)

`Thikana-Base` uses 16,384 buckets and 48 dimensions. It was initialized with seed 4242 and trained with SGD for 20 epochs on 2,000,000 generated examples. The generator adds random fabricated words, common historical names, additional Unicode character mutations, positive examples containing “Bangladesh”, and more address-number Unknown examples. Epoch loss went from 0.4670 to 0.0162. V2 is experimental and was not selected for production.

For direct comparison, these are the **same** V1 location evaluation files preserved in `evaluation/geo-v1-*.jsonl`. They share the upstream geographic source with training; the known-spelling set can overlap training variants and the split does not isolate every geographic relationship. The 100-case demo influenced development (historical aliases were added after reviewing its errors), so its score is not an independent estimate.

| Set | Model | Correct / total | Accepted / total | Correct / accepted |
| --- | --- | ---: | ---: | ---: |
| Known location variants | V1 INT8 | 5,523 / 6,362 | 5,783 / 6,362 | 95.50% |
| Known location variants | V2 INT8 | 5,911 / 6,362 | 6,123 / 6,362 | 96.54% |
| Held-out locality names | V1 INT8 | 158 / 1,516 | 885 / 1,516 | 17.85% |
| Held-out locality names | V2 INT8 | 178 / 1,516 | 1,071 / 1,516 | 16.62% |
| Held-out ambiguous aliases (all Unknown) | V1 INT8 | 159 / 396 | 237 / 396 | 0% |
| Held-out ambiguous aliases (all Unknown) | V2 INT8 | 99 / 396 | 297 / 396 | 0% |

On the 100-case demo, V2 produced 97 correct answers compared with V1's 90. However, V2 confidently misclassified `রাজসাহি` as Rangamati, and assigned `12345678` to Sylhet. The 100-case results are saved in `evaluation/demo-100-v2-results.jsonl`.

An exploratory threshold sweep on the three locality sets split examples by address hash. At the provisional 0.85 threshold, accepted precision was 80.63% in the first split and 81.98% in the second; even requiring probability exactly 1.0 produced 95.42% and 95.66%, at 29.55% and 28.91% coverage. These are not representative independent calibration sets; related geographic examples and duplicates may still cross splits. This demonstrates that threshold tuning alone did not reach the requested 98% precision on this mixture. No new calibrated threshold was selected.

FP32/INT8 decision comparisons for V2 showed 6 differences out of 6,362 known examples, 14 out of 1,516 held-out locality examples, and 2 out of 396 ambiguous-name examples. On the last set, Unknown recall fell from 101/396 (25.51%) to 99/396 (25.00%), about 0.51 percentage points, exceeding the requested 0.5 point degradation limit for that category. V2 INT8 is therefore **not accepted as a release**. It is 869,401 bytes; FP32 is 3,163,161 bytes.

Native timing, ARM64 macOS, four short inputs, 100,000 iterations per run: before the top-class scan, P50 was 1.792–1.834 µs and P95 2.833–2.875 µs over three runs; after, P50 was 1.375–1.416 µs and P95 2.459–2.500 µs. These are simple timing loops, not Criterion results. The new V2 INT8 model measured P50 1.667 µs, P95 2.708 µs and P99 3.375 µs on the same short-input loop.

The WASM build matched native decisions on the 100 demo cases; maximum recorded probability difference was 5e-8. A Bun-hosted WASM smoke benchmark, 30,000 warm calls including a 2,000-character adversarial case in one-sixth of inputs, measured P50 4.542 µs, P95 235.709 µs, P99 249.208 µs, and 3.415 ms cold initialization. The Worker example responded to health and detect requests in Wrangler's local runtime. Browser performance, x86-64, actual Cloudflare CPU time, real customer accuracy, and overall memory use have not been measured.

Original pre-renaming model SHA-256: FP32 `d7d8d9037a27ff8447734d0ad0d7df1ceada512b97574dbabc2aeaa66b3077f3`; INT8 `9b8837bfddb95f2a9ca457bf5b852af6e034193777819709a77c6c0f91c8aa07`.

## Distributed model hashes

Rebranding changed the file header and metadata; learned weights were preserved. SHA-256 values:

- Base INT8: `4932e049e7130a24dcc25367881e4b721a2909cd1abe9c0ce2a159018a20b86b`
- Tiny INT8: `a8380119c1197e1d5c569fc7c9ad6916c400c456e0190a8c23705214e8ce5f87`
- Nano INT8: `6cc87dadc3367de222b95ea6436a4f9635f2bea737a7c61143cbee0c8381c300`

The current model sizes and measured one-million-address benchmarks are in the README.
