mod training;
mod verified;
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::{get, post},
    Json, Router,
};
use clap::{Parser, Subcommand};
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::{
    error::Error,
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};
use thikana_core::{Config, District, Embeddings, Scratch, Thikana, CLASSES};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
#[derive(Parser)]
#[command(version, about = "Thikana experimental district classifier")]
struct Args {
    #[command(subcommand)]
    command: Command,
}
#[derive(Subcommand)]
enum Command {
    Generate {
        #[arg(long, default_value_t = 1000000)]
        samples: usize,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value = "data/train.jsonl")]
        output: PathBuf,
    },
    Train {
        #[arg(long, default_value = "data/train.jsonl")]
        input: PathBuf,
        #[arg(long, default_value = "models/local.f32")]
        output: PathBuf,
        #[arg(long, default_value_t = 20)]
        epochs: usize,
        #[arg(long, default_value_t = 0.1)]
        learning_rate: f32,
        #[arg(long, default_value_t = 42)]
        seed: u64,
        #[arg(long, default_value_t = 16384)]
        buckets: usize,
        #[arg(long, default_value_t = 32)]
        dimensions: usize,
        #[arg(long, default_value = "0.1.0-experimental")]
        model_version: String,
        /// Number of examples in a synchronous minibatch.
        #[arg(long, default_value_t = 256)]
        batch_size: usize,
        /// Worker threads; 0 selects all available logical CPUs.
        #[arg(long, default_value_t = 0)]
        threads: usize,
        /// Optional validation JSONL. Best utility checkpoint is saved.
        #[arg(long)]
        validation: Option<PathBuf>,
        #[arg(long, default_value_t = 3)]
        patience: usize,
        /// Resume from an FP32 model checkpoint.
        #[arg(long)]
        resume: Option<PathBuf>,
    },
    Quantize {
        #[arg(long, default_value = "models/local.f32")]
        input: PathBuf,
        #[arg(long, default_value = "models/local.int8")]
        output: PathBuf,
    },
    Predict {
        address: String,
        #[arg(long, default_value = "models/Thikana-Base-v3.int8")]
        model: PathBuf,
        #[arg(long, default_value_t = 0)]
        top_k: usize,
    },
    Evaluate {
        #[arg(long, default_value = "models/Thikana-Base-v3.int8")]
        model: PathBuf,
        #[arg(long)]
        input: PathBuf,
    },
    /// Evaluate verified delivery districts in a local CSV without writing addresses.
    EvaluateVerified {
        #[arg(long)]
        input: PathBuf,
        #[arg(long, default_value = "models/Thikana-Base-v3.int8")]
        model: PathBuf,
        #[arg(long, default_value = "address")]
        address_column: String,
        #[arg(long, default_value = "verified_district_id")]
        district_column: String,
    },
    Benchmark {
        #[arg(long, default_value = "models/Thikana-Base-v3.int8")]
        model: PathBuf,
        #[arg(long, default_value_t = 10000)]
        iterations: usize,
    },
    Serve {
        #[arg(long, default_value = "models/Thikana-Base-v3.int8")]
        model: PathBuf,
        #[arg(long, default_value_t = 8080)]
        port: u16,
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
        #[arg(long, env = "THIKANA_API_KEY")]
        api_key: Option<String>,
    },
}
#[derive(Serialize, Deserialize)]
struct Example {
    address: String,
    label: usize,
}
fn districts() -> Vec<District> {
    let rows: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../../../data/districts.json")).unwrap();
    rows.into_iter()
        .map(|(id, name, name_bn)| District { id, name, name_bn })
        .collect()
}
fn config(buckets: usize, dimensions: usize) -> Config {
    Config {
        buckets,
        dimensions,
        min_ngram: 2,
        max_ngram: 5,
        temperature: 1.0,
        min_probability: 0.85,
        min_margin: 0.15,
        model_version: "0.1.0-experimental".into(),
        districts: districts(),
    }
}
fn mutate(s: &str, rng: &mut ChaCha8Rng, count: usize) -> String {
    let mut chars: Vec<char> = s.chars().collect();
    for _ in 0..count {
        if chars.len() < 3 {
            break;
        }
        let i = rng.gen_range(0..chars.len());
        match rng.gen_range(0..3) {
            0 => {
                chars.remove(i);
            }
            1 => {
                let c = chars[i];
                chars.insert(i, c);
            }
            _ => {
                if i + 1 < chars.len() {
                    chars.swap(i, i + 1)
                }
            }
        }
    }
    chars.into_iter().collect()
}
fn generate(samples: usize, seed: u64, path: PathBuf) -> Result<()> {
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let ds = districts();
    let mut out = BufWriter::new(File::create(path)?);
    for i in 0..samples {
        let label = i % CLASSES;
        let address = if label == 64 {
            [
                "house 15 road 2",
                "sadar",
                "kotwali",
                "london uk",
                "01700000000",
                "unknown village",
                "road 4",
                "dhaka sylhet",
            ]
            .choose(&mut rng)
            .unwrap()
            .to_string()
        } else {
            let d = &ds[label];
            let name = if rng.gen_bool(0.5) {
                &d.name
            } else {
                &d.name_bn
            };
            let difficulty = rng.gen_range(0..100);
            let location = if difficulty < 25 {
                name.clone()
            } else if difficulty < 60 {
                mutate(name, &mut rng, 1)
            } else if difficulty < 80 {
                mutate(name, &mut rng, 2)
            } else {
                format!("{} {}", d.name, d.name_bn)
            };
            match rng.gen_range(0..4) {
                0 => location,
                1 => format!(
                    "house {} road {} {}",
                    rng.gen_range(1..200),
                    rng.gen_range(1..30),
                    location
                ),
                2 => format!("{} bangladesh", location),
                _ => format!("village {} {}", rng.gen_range(1..50), location),
            }
        };
        serde_json::to_writer(&mut out, &Example { address, label })?;
        out.write_all(b"\n")?;
    }
    out.flush()?;
    eprintln!("generated {samples} examples (district-name-only seed data)");
    Ok(())
}
fn train(
    input: PathBuf,
    output: PathBuf,
    epochs: usize,
    lr: f32,
    seed: u64,
    buckets: usize,
    dim: usize,
    model_version: String,
    batch_size: usize,
    threads: usize,
    validation: Option<PathBuf>,
    patience: usize,
    resume: Option<PathBuf>,
) -> Result<()> {
    let mut cfg = config(buckets, dim);
    cfg.model_version = model_version;
    cfg.validate()?;
    if !lr.is_finite()
        || lr <= 0.0
        || epochs == 0
        || batch_size == 0
        || batch_size > 4096
        || patience == 0
    {
        return Err("invalid training settings".into());
    }
    let mut rng = ChaCha8Rng::seed_from_u64(seed);
    let mut m = if let Some(path) = resume {
        let mut checkpoint = load(path)?;
        if !matches!(checkpoint.embeddings, Embeddings::F32(_)) {
            return Err("resume requires an FP32 checkpoint".into());
        }
        if checkpoint.config.buckets != buckets || checkpoint.config.dimensions != dim {
            return Err("checkpoint architecture does not match --buckets and --dimensions".into());
        }
        checkpoint.config.model_version = cfg.model_version.clone();
        checkpoint
    } else {
        Thikana {
            config: cfg,
            embeddings: Embeddings::F32(
                (0..buckets * dim)
                    .map(|_| rng.gen_range(-0.05..0.05))
                    .collect(),
            ),
            weights: (0..CLASSES * dim)
                .map(|_| rng.gen_range(-1.0..1.0) * (6.0 / (dim + CLASSES) as f32).sqrt())
                .collect(),
            bias: vec![0.0; CLASSES],
        }
    };
    let count_threads = if threads == 0 {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    } else {
        threads
    };
    if count_threads > 128 {
        return Err("threads must be at most 128".into());
    }
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(count_threads)
        .build()?;
    eprintln!("training with {count_threads} workers, batch size {batch_size}");
    let mut best_score = f64::NEG_INFINITY;
    let mut stale = 0usize;
    if let Some(path) = &validation {
        let (score, accepted, correct, wrong, total) = validation_score(&m, path)?;
        eprintln!("initial validation utility {score:.4}, accepted {accepted}/{total}, correct {correct}, wrong assignments {wrong}");
        best_score = score;
        std::fs::write(&output, m.to_bytes()?)?;
    }
    for epoch in 0..epochs {
        let now = Instant::now();
        let mut loss = 0.0;
        let mut count = 0usize;
        let mut next_report = 5_000_000usize;
        let rate = lr / (1.0 + epoch as f32 * 0.05);
        let mut lines = BufReader::new(File::open(&input)?).lines();
        loop {
            let mut batch = Vec::with_capacity(batch_size);
            for _ in 0..batch_size {
                match lines.next() {
                    Some(line) => batch.push(line?),
                    None => break,
                }
            }
            if batch.is_empty() {
                break;
            }
            loss += pool
                .install(|| training::step(&mut m, &batch, rate))
                .map_err(|e| format!("training batch: {e}"))?;
            count += batch.len();
            if count >= next_report {
                eprintln!(
                    "epoch {}: {} examples, {:.0} examples/s",
                    epoch + 1,
                    count,
                    count as f64 / now.elapsed().as_secs_f64()
                );
                next_report = count.saturating_add(5_000_000);
            }
        }
        if count == 0 {
            return Err("empty training data".into());
        }
        eprintln!(
            "epoch {} loss {:.4}, {:.0} examples/s",
            epoch + 1,
            loss / count as f64,
            count as f64 / now.elapsed().as_secs_f64()
        );
        if let Some(path) = &validation {
            let (score, accepted, correct, wrong, total) = validation_score(&m, path)?;
            eprintln!("validation utility {score:.4}, accepted {accepted}/{total}, correct {correct}, wrong assignments {wrong}");
            if score > best_score {
                best_score = score;
                stale = 0;
                std::fs::write(&output, m.to_bytes()?)?;
            } else {
                stale += 1;
                if stale >= patience {
                    eprintln!("early stopping; best checkpoint retained");
                    break;
                }
            }
        } else {
            std::fs::write(&output, m.to_bytes()?)?;
        }
    }
    Ok(())
}
fn validation_score(model: &Thikana, path: &PathBuf) -> Result<(f64, usize, usize, usize, usize)> {
    let mut scratch = Scratch::default();
    let (mut accepted, mut correct, mut wrong, mut total, mut unknown_correct) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for line in BufReader::new(File::open(path)?).lines() {
        let e: Example = serde_json::from_str(&line?)?;
        if e.label >= CLASSES {
            return Err("invalid validation label".into());
        }
        let p = model.predict_with_scratch(&e.address, &mut scratch)?;
        total += 1;
        if p.status == "matched" {
            accepted += 1;
            if e.label < 64 && p.district_id.as_deref() == Some(&model.config.districts[e.label].id)
            {
                correct += 1
            } else {
                wrong += 1
            }
        } else if e.label == 64 {
            unknown_correct += 1
        }
    }
    if total == 0 {
        return Err("empty validation data".into());
    }
    // Penalize incorrect assignments more heavily than abstentions.
    Ok((
        (correct as f64 + unknown_correct as f64 - 5.0 * wrong as f64) / total as f64,
        accepted,
        correct,
        wrong,
        total,
    ))
}
fn load(p: PathBuf) -> Result<Thikana> {
    Ok(Thikana::from_bytes(&std::fs::read(p)?)?)
}
#[derive(Deserialize)]
struct Request {
    address: String,
}
#[derive(Deserialize)]
struct Batch {
    addresses: Vec<String>,
}
#[derive(Clone)]
struct App {
    model: Arc<Thikana>,
    key: Option<String>,
}
fn auth(h: &HeaderMap, app: &App) -> bool {
    app.key
        .as_ref()
        .is_none_or(|key| h.get("x-api-key").and_then(|v| v.to_str().ok()) == Some(key.as_str()))
}
async fn detect(
    State(app): State<App>,
    h: HeaderMap,
    Json(req): Json<Request>,
) -> std::result::Result<Json<thikana_core::Prediction>, StatusCode> {
    if !auth(&h, &app) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    app.model
        .predict(&req.address)
        .map(Json)
        .map_err(|_| StatusCode::BAD_REQUEST)
}
async fn batch(
    State(app): State<App>,
    h: HeaderMap,
    Json(req): Json<Batch>,
) -> std::result::Result<Json<Vec<thikana_core::Prediction>>, StatusCode> {
    if !auth(&h, &app) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    if req.addresses.len() > 100 {
        return Err(StatusCode::PAYLOAD_TOO_LARGE);
    }
    app.model
        .predict_batch(&req.addresses)
        .map(Json)
        .map_err(|_| StatusCode::BAD_REQUEST)
}
async fn info(
    State(app): State<App>,
    h: HeaderMap,
) -> std::result::Result<Json<Config>, StatusCode> {
    if !auth(&h, &app) {
        return Err(StatusCode::UNAUTHORIZED);
    }
    Ok(Json(app.model.config.clone()))
}
#[tokio::main]
async fn main() -> Result<()> {
    match Args::parse().command {
        Command::Generate {
            samples,
            seed,
            output,
        } => generate(samples, seed, output)?,
        Command::Train {
            input,
            output,
            epochs,
            learning_rate,
            seed,
            buckets,
            dimensions,
            model_version,
            batch_size,
            threads,
            validation,
            patience,
            resume,
        } => train(
            input,
            output,
            epochs,
            learning_rate,
            seed,
            buckets,
            dimensions,
            model_version,
            batch_size,
            threads,
            validation,
            patience,
            resume,
        )?,
        Command::Quantize { input, output } => {
            std::fs::write(output, load(input)?.quantize()?.to_bytes()?)?
        }
        Command::Predict {
            address,
            model,
            top_k,
        } => println!(
            "{}",
            serde_json::to_string_pretty(&load(model)?.predict_top_k(&address, top_k)?)?
        ),
        Command::Evaluate { model, input } => {
            let m = load(model)?;
            let mut n = 0usize;
            let mut accepted = 0;
            let mut correct = 0;
            let mut unknown_tp = 0;
            let mut unknown_pred = 0;
            let mut unknown_total = 0;
            for line in BufReader::new(File::open(input)?).lines() {
                let e: Example = serde_json::from_str(&line?)?;
                if e.label >= CLASSES {
                    return Err("invalid label".into());
                }
                let p = m.predict(&e.address)?;
                n += 1;
                if e.label == 64 {
                    unknown_total += 1;
                }
                if p.status != "matched" {
                    unknown_pred += 1;
                    if e.label == 64 {
                        unknown_tp += 1;
                    }
                } else {
                    accepted += 1;
                    if e.label < 64
                        && p.district_id.as_deref() == Some(&m.config.districts[e.label].id)
                    {
                        correct += 1;
                    }
                }
            }
            println!("examples={n} accepted={accepted} correct_accepted={correct} coverage={:.4} accepted_precision={:.4} unknown_precision={:.4} unknown_recall={:.4}",accepted as f64/n.max(1) as f64,correct as f64/accepted.max(1) as f64,unknown_tp as f64/unknown_pred.max(1) as f64,unknown_tp as f64/unknown_total.max(1) as f64);
        }
        Command::EvaluateVerified {
            input,
            model,
            address_column,
            district_column,
        } => {
            let model = load(model)?;
            let report = verified::evaluate(
                &model,
                File::open(input)?,
                &address_column,
                &district_column,
            )?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
        Command::Benchmark { model, iterations } => {
            if iterations == 0 {
                return Err("iterations must be positive".into());
            }
            let start = Instant::now();
            let m = load(model)?;
            let cold = start.elapsed();
            let mut scratch = Scratch::default();
            let inputs = [
                "rajshi bangladesjh",
                "রাজশাহী বাংলাদেশ",
                "house 15 road 2",
                "mirpur dhka",
            ];
            for i in 0..1000 {
                std::hint::black_box(
                    m.predict_with_scratch(inputs[i % inputs.len()], &mut scratch)?,
                );
            }
            // Measure throughput separately so per-call clock reads do not dominate it.
            let throughput_start = Instant::now();
            for i in 0..iterations {
                std::hint::black_box(
                    m.predict_with_scratch(inputs[i % inputs.len()], &mut scratch)?,
                );
            }
            let throughput = throughput_start.elapsed();
            let mut times = Vec::with_capacity(iterations);
            for i in 0..iterations {
                let t = Instant::now();
                std::hint::black_box(
                    m.predict_with_scratch(inputs[i % inputs.len()], &mut scratch)?,
                );
                times.push(t.elapsed().as_nanos());
            }
            times.sort_unstable();
            println!(
                "iterations={iterations} cold_load_us={} throughput_seconds={:.6} addresses_per_second={:.0} p50_ns={} p95_ns={} p99_ns={}",
                cold.as_micros(),
                throughput.as_secs_f64(),
                iterations as f64 / throughput.as_secs_f64(),
                times[iterations / 2],
                times[iterations * 95 / 100],
                times[iterations * 99 / 100]
            );
        }
        Command::Serve {
            model,
            port,
            host,
            api_key,
        } => {
            let app = App {
                model: Arc::new(load(model)?),
                key: api_key,
            };
            let router = Router::new()
                .route("/health", get(|| async { "ok" }))
                .route("/v1/detect", post(detect))
                .route("/v1/detect/batch", post(batch))
                .route("/v1/model/info", get(info))
                .layer(DefaultBodyLimit::max(512 * 1024))
                .with_state(app);
            let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
            eprintln!("listening on {}", listener.local_addr()?);
            axum::serve(listener, router).await?;
        }
    }
    Ok(())
}
