# Measurements

Measured locally on the available ARM64 macOS machine with a release build. The model was trained on 65,000 generated examples (seed 42), 10 epochs, default dimensions and buckets, and evaluated on 6,500 generated examples (seed 123). These examples share district names, construction templates and augmentation families with training, so the numbers are smoke checks only, not independent estimates. No real addresses were available.

| Measurement | FP32 | INT8 |
| --- | ---: | ---: |
| Smoke coverage (all examples) | 97.09% | 97.09% |
| Smoke accepted-prediction precision | 100% | 100% |
| Smoke Unknown precision | 52.91% | 52.91% |
| Smoke Unknown recall | 100% | 100% |
| Model file size | 2,110,425 bytes | 603,097 bytes |

The Unknown metric counts every rejected prediction as Unknown. Identical aggregate metrics do not establish per-example parity or independent accuracy.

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

The ambiguous-alias set contains only Unknown labels, so its accepted precision is zero by definition and its unknown precision is not a useful standalone measure. On the held-out locality set, 727 of 885 INT8 accepted predictions were wrong. Among these example categories, the observed INT8 decline in ambiguous-alias Unknown recall is 1.01 percentage points; the initial target was below 0.5 percentage points. No calibrated threshold selection or independent accuracy degradation measurement has been performed. For example, `চট্রগ্রাম` was incorrectly accepted as Lalmonirhat with 99.48% model probability. Model confidence can therefore be severely misleading.

The evaluations do not measure real-world customer addresses, genuine unseen spelling families, held-out locations from independent sources, overall Unknown precision, or real-world coverage. Geographic locality membership and aliases require authoritative verification. The original pre-renaming artifacts had the following hashes (the distributed files have new headers and hashes):

- FP32 SHA-256: `4d82c773e27b8e22f71654bb00ad55fed4272e25074cf21b84a538ec2740fdd1`
- INT8 SHA-256: `ca9bf2f70587dad0f50df20bcab66377312a51b63ea2b9e257f01e96c021d477`

## V2 training and portability experiment (2026-12-04)

`Thikana-Base` uses 16,384 buckets and 48 dimensions. It was initialized with seed 4242 and trained with SGD for 20 epochs on 2,000,000 generated examples. The generator adds random fabricated words, common historical names, additional Unicode character mutations, positive examples containing “Bangladesh”, and more address-number Unknown examples. Epoch loss went from 0.4670 to 0.0162. The V2 measurements are shown below.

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

## Expanded data and guarded V3 experiment

`Thikana-Base-v3` was trained from seed 4242 on three million synthetic examples for 20 epochs (60 million SGD example presentations), using 16,384 buckets and 48 embedding dimensions. Training loss decreased from 0.3326 to 0.0080. The training generator excludes exact normalized strings from the earlier held-out locality file; a separate scan found zero exact matches in the three million emitted examples. This does not prove isolation of related aliases, geographic families, or all augmentations.

The current inference core adds a 10,465-entry evidence index built from the geographic sources, country-name checks, and conservative handling of four postal codes on which source datasets disagree. It also reports explicitly recognized district mentions in text order. This additional index contains geographic labels and is used to gate the neural prediction; it is not a purely neural prediction system. The old performance and accuracy tables above measured the earlier inference code without this guard.

On the 100-case development demo, the new guarded model returned 61 correct district assignments, rejected 19 known examples, and rejected all 20 cases labeled Unknown (including multi-district cases that do not select a single district). This demo influenced earlier development and cannot estimate real-world accuracy. The result file is `evaluation/demo-100-v3-results.jsonl`. `রাজসাহি` is rejected due to model/evidence disagreement; `dhka rajshahi` returns two ordered mentions, without selecting a single delivery district.

On 1,347 records from a separate postal compilation, V3 accepted 1,012 English thana-plus-postcode cases (75.13%), 1,096 Bengali cases (81.37%), and 1,230 postal-code-only cases (91.31%). **The postal codes and labels from this same compilation were incorporated into the geographic guard.** Consequently, agreement on these cases is not an independent accuracy or real-world precision estimate. The older Base model with the same new guard accepted 674, 841 and 6 cases respectively. The records are not customer addresses, and geographic sources also overlap.

The synthetic Unknown smoke set contains 1,000 artificially constructed examples; all were rejected in the final run. This set was inspected during development and the country-name guard was added in response to its `rome italy` errors, so this is a development result, not a held-out unknown-detection score. A country-name match can also refer to a real Bangladeshi locality; the guard deliberately rejects rather than deciding the country. No verified real-customer test set or representative open-world evaluation was available.

On these overlapping, label-assisted sets, FP32 and INT8 decisions differed on 3/1,347 English, 1/1,347 Bengali, 2/1,347 postcode, and 0/1,000 synthetic Unknown examples. These comparisons cover only those sets.

A local ARM64 MacBook Air M4 timing run of 100,000 warm calls over four short examples with the guarded V3 INT8 model measured 0.897398 seconds for the throughput loop, P50 13.084 µs, P95 17.708 µs, and P99 28.583 µs in a separate timing loop; cold model and index initialization was 2.212 ms. This is slower than the earlier unguarded model, and is not HTTP, real-world, sustained, or Cloudflare performance. Native/WASM decisions and mention lists matched on 103 development examples, with maximum reported probability difference 3e-8. Real customer accuracy, confidence calibration, current runtime memory, actual Cloudflare CPU, and wider platform performance remain unmeasured.

SHA-256: V3 FP32 `cc191dfdae4ab81d92fb99c1d8165530c9e9bcd484b3fdbf0e84feca98de6f47`; V3 INT8 `a9983ac1d24dd115d0f3984ba77452437c22ee9f264e8af05b3779d4f30b2d03`; location evidence index `878de30b7f6a537ef1a001c42eef72ffd5c486b883da802880d2ccfe21b38011`; country index `73e7f06926b3f4aaf2daac3215eb88db7d8069abc80fe74898598ad7551f8223`.

## Ten-worker mini-batch experiment and geographic details

The trainer now calculates per-example gradients in parallel against immutable weights and applies deterministic, sparse embedding updates once per mini-batch. On a 100,000-example smoke run (48 dimensions, batch size 256, learning rate 2, one epoch, identical seed), one worker processed 150,426 examples/s and ten workers processed 233,277 examples/s on the available M4 MacBook Air. Both runs produced identical model SHA-256 values. These are local timing samples, not guarantees of CPU saturation or speed on other hardware.

The V4 candidate was trained from random weights with 10 workers, 3 million generated examples, 20 epochs, batch size 256, learning rate 2, seed 4242, and 48 dimensions. Selection used a utility score that penalizes wrong assignments five times as heavily as an abstention, on a synthetic development set containing 6,362 known-name variants, 1,516 locality examples and 1,000 synthetic Unknown examples. That data was also used during earlier development and overlaps the geographic evidence index; it is **not an independent evaluation**. Epoch 20 achieved utility 0.2104, with 1,028 correct and 32 wrong accepted assignments among 8,878 examples; the best checkpoint was retained.

With the current guarded inference code, V3 and V4 INT8 results on the 6,362 known-name development examples were respectively 869 correct / 892 accepted (97.42% accepted precision, 14.02% coverage), and 870 correct / 902 accepted (96.45% accepted precision, 14.18% coverage). On 1,516 earlier locality-name examples V3 accepted 180 and V4 accepted 158. The evidence index includes source labels for these names, so these figures do not measure independent real-world accuracy. On the separately compiled postal-code records, whose labels are also present in the evidence index, V4 accepted 1,013/1,347 English thana-plus-code inputs, 1,081/1,347 Bengali inputs, and 1,254/1,347 postcode-only inputs; these are **label-assisted coverage checks**, not independent precision measurements. The 100-case development demo had 60 correct known classifications, 20 known rejections and 20 Unknown cases rejected. The synthetic Unknown set was inspected and used during development.

Without the geographic guard, raw neural top-class accuracy on the known-name development set was 93.46% for V3 versus 86.53% for V4; on the earlier locality-name set both were 13.72%. These names and spelling families are not fully isolated and the sets were used in validation, so they do not establish generalization. The API defaults to V3; neither model has been validated on representative real customer addresses.

On four development sets, V4 FP32 and INT8 had no observed differences in final decisions; raw probability differences reached 0.032574 on the locality-name set. These comparisons cover only those development sets. A 100,000-call short-input timing sample on the M4 measured V4 INT8 warm P50 14.500 µs, P95 17.750 µs and P99 21.875 µs; the throughput loop took 0.919 seconds. These local results are not a representative workload or real-world accuracy test.

The inference library also returns unverified upazila/thana name matches and possible postcode evidence with source, parent district ID, ambiguity, and dispute flags. Four-digit strings may be house numbers and source-associated postcodes are not verified customer postcodes. Runtime evidence processing is bounded and reports `evidence_truncated`; exceeding the approximate-match limit prevents an accepted single-district decision. Native and WASM results must continue to be compared with the same evidence index.

SHA-256: V4 FP32 `e83104e370e07497d4d49a4db75070badec65e259a10a8430da48e5659c05e93`; V4 INT8 `a1814ec62de8dbfa0a2c947f74d4f2173132637f85a4a6cba4b751d7d2ae9a39`; upazila/thana detail index `d287f2e7873f41f74f1ccaa7778a2971f9aeb6c552a58f06d04164e3c7ab63c0`.

A subsequent one-million-call run of the current guarded Base-v3 model, with the upazila/thana detail index, measured 9.515100 seconds in the warm throughput loop (105,096 addresses/s), P50 14.541 µs, P95 17.625 µs, P99 21.917 µs, and 2.605 ms to load the model and evidence indexes. This is one local native run on the MacBook Air M4 over four repeated short examples. Model initialization is not full process or application boot, the percentile measurements use a separate timing loop, and the throughput figure excludes HTTP, network, and disk I/O. It does not demonstrate real-world accuracy.

## Resumed training and shared-name spelling checks

A further run resumed from the FP32 Base-v3 checkpoint, using the same three million generated examples, 10 workers, batch size 256, learning rate 1, and the same development validation file used for V4. Training stopped after eight epochs with patience six; the best checkpoint was from epoch two. The validation utility rose from 0.2251 to 0.2266: accepted decisions went from 1,046 to 1,048, correct accepted decisions from 1,038 to 1,042, and wrong accepted decisions from eight to six. The validation file was used to choose this checkpoint and includes source-overlapping examples; these are development results.

The evidence guard also now retains all source-district owners when matching a misspelled district name. On the 6,362 known-name development examples, the earlier guard with V3 accepted 892 (869 correct, 23 wrong); the revised guard with V3 accepted 866 (858 correct, eight wrong). The revised guard with V5 accepted 866 (859 correct, seven wrong). The revised guard rejects more inputs, and the examples were inspected while developing the change. This comparison does not estimate real-world precision or coverage.

Raw neural top-class results on the same 6,362 examples were 5,946 correct for V3 and 5,944 for V5. On the 1,516 locality-name examples, V3 and V5 had 208 and 211 raw correct respectively. On 1,347 English thana-plus-postcode examples from the postal compilation, the raw model had 1,131 and 1,135 correct respectively. These sets share sources and validation families; the postal data is also used in the evidence index. The guarded result is therefore label-assisted. Neither set represents a verified customer-address sample.

V5 FP32 and INT8 decisions differed on 2/6,362 known-name examples, 1/1,516 locality-name examples, 1/1,347 English postal examples, and 0/1,000 synthetic Unknown examples. The largest raw-probability difference among those comparisons was 0.053779. Further independent testing is needed to characterize quantization effects. The API continues to use V3 by default; V5 is available as a separate checkpoint for comparison.

A one-million-call run after the shared-name spelling change measured Base-v3 at 9.639595 seconds for the warm throughput loop, P50 14.541 µs, P95 17.666 µs, P99 21.958 µs, and 3.497 ms model and index initialization. This was one single-threaded native run on the MacBook Air M4 using four repeated short inputs; the timing excludes HTTP and application startup.

V5 SHA-256: FP32 `e33b5a8a696d6cfce479e4a4b3c9d74ed1a83b925a0bd4a776e8f164424dcb84`; INT8 `f23e5ba52665c21e321a79ffd457a6c4c9d08c4bfefcdbff5f479c6339f54a74`.

A later single-threaded native run of the current guarded inference implementation on the MacBook Air M4 measured one million calls with four repeated short inputs: Base-v3 9.741 seconds (P95 17.583 µs), Base 9.339 seconds (P95 17.708 µs), Tiny 9.195 seconds (P95 17.375 µs), and Nano 9.025 seconds (P95 17.292 µs). Percentiles were collected in a separate loop. The throughput timings exclude model loading, HTTP and network; these local samples do not measure real-world accuracy or Cloudflare Worker performance.

## Additional 100-million-example run

The `Thikana-Base-100m` candidate resumes the Base-v3 FP32 checkpoint, then trains for one pass over 100,000,000 generated examples (seed 20261206) using the same public geographic sources, 10 threads, batch size 256 and learning rate 0.2. This is 100 million additional example presentations, following Base-v3's 60 million; examples are synthetic and may repeat. The dataset generator can reproduce the run using `prepare --samples 100000000 --seed 20261206 --output data/geo-train-100m.jsonl --train-only`. The final training loss was 0.0338 and measured throughput was 239,862 examples/s on the available MacBook Air M4.

The same development validation file used for earlier checkpoint selection scored the FP32 starting checkpoint at utility 0.2251 (1,038 correct, 8 wrong, 1,046 accepted of 8,878) and the 100m checkpoint at 0.2267 (1,043 correct, 6 wrong, 1,049 accepted). These examples share sources and development families and do not estimate performance on verified customer addresses.

| Development set | Base-v3 INT8: correct / accepted (coverage) | Base-100m INT8: correct / accepted (coverage) |
| --- | ---: | ---: |
| Known-name variants, 6,362 examples | 858 / 866 (13.61%) | 860 / 866 (13.61%) |
| Locality-name set, 1,516 examples | 180 / 180 (11.87%) | 181 / 181 (11.94%) |
| English postal set, 1,347 examples | 1,012 / 1,012 (75.13%) | 1,007 / 1,007 (74.76%) |
| Bengali postal set, 1,347 examples | 1,096 / 1,096 (81.37%) | 1,082 / 1,082 (80.33%) |

Neither model accepted a district on the 396 ambiguous-name or 1,000 synthetic Unknown examples. The geographic index contains postal labels, and locality and spelling families are not fully isolated. Raw neural top-1 accuracy on known-name variants increased from 93.46% to 95.19%, while on locality names it changed from 13.72% to 13.46%. These results justify keeping Base-100m as a candidate rather than replacing the default.

INT8 versus FP32 produced two decision differences among 1,516 locality examples (181 versus 183 correct), and one among 1,347 English postal examples (1,007 versus 1,006 correct). There were no decision differences on the known-name, ambiguous-name, synthetic Unknown, or Bengali postal sets. Maximum observed probability differences on these sets reached 0.064785. These are development comparisons, not independent quantization or customer-accuracy guarantees.
