//! Inspect threshold tradeoffs on deterministic calibration and holdout partitions.
use serde::Deserialize;
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader},
};
use thikana_core::{Scratch, Thikana};
#[derive(Deserialize)]
struct Example {
    address: String,
    label: usize,
}
#[derive(Clone, Copy)]
struct Row {
    p: f32,
    margin: f32,
    top: usize,
    label: usize,
    validation: bool,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() < 3 {
        return Err("usage: calibrate MODEL SET.jsonl ...".into());
    }
    let model = Thikana::from_bytes(&std::fs::read(&args[1])?)?;
    let mut scratch = Scratch::default();
    let mut rows = Vec::new();
    for path in &args[2..] {
        for line in BufReader::new(File::open(path)?).lines() {
            let e: Example = serde_json::from_str(&line?)?;
            if e.label >= 65 {
                return Err("invalid label".into());
            }
            model.probabilities(&e.address, &mut scratch)?;
            let mut ids: Vec<usize> = (0..65).collect();
            ids.sort_unstable_by(|&a, &b| {
                scratch.probabilities[b]
                    .total_cmp(&scratch.probabilities[a])
                    .then(a.cmp(&b))
            });
            let p = scratch.probabilities[ids[0]];
            let margin = p - scratch.probabilities[ids[1]];
            let hash = e.address.bytes().fold(14695981039346656037u64, |h, b| {
                (h ^ b as u64).wrapping_mul(1099511628211)
            });
            rows.push(Row {
                p,
                margin,
                top: ids[0],
                label: e.label,
                validation: hash % 2 == 0,
            });
        }
    }
    for threshold in [
        0.85f32, 0.95, 0.99, 0.999, 0.9999, 0.99999, 0.999999, 0.9999999, 1.0,
    ] {
        print!("threshold={threshold}");
        for validation in [true, false] {
            let split: Vec<_> = rows.iter().filter(|r| r.validation == validation).collect();
            let accepted: Vec<_> = split
                .iter()
                .filter(|r| r.top < 64 && r.p >= threshold && r.margin >= 0.15)
                .collect();
            let correct = accepted.iter().filter(|r| r.top == r.label).count();
            print!(
                " {}={}/{} total={} precision={:.4} coverage={:.4}",
                if validation { "validation" } else { "holdout" },
                correct,
                accepted.len(),
                split.len(),
                correct as f64 / accepted.len().max(1) as f64,
                accepted.len() as f64 / split.len().max(1) as f64
            );
        }
        println!();
    }
    Ok(())
}
