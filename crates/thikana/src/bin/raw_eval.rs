//! Research-only neural top-class accuracy before geographic evidence gating.
use serde::Deserialize;
use std::{
    env,
    fs::File,
    io::{BufRead, BufReader},
};
use thikana_core::{Scratch, Thikana, CLASSES};
#[derive(Deserialize)]
struct Example {
    address: String,
    label: usize,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 3 {
        return Err("usage: raw_eval MODEL SET.jsonl".into());
    }
    let model = Thikana::from_bytes(&std::fs::read(&args[1])?)?;
    let mut scratch = Scratch::default();
    let (mut total, mut correct, mut unknown_true, mut unknown_found, mut unknown_pred) =
        (0usize, 0usize, 0usize, 0usize, 0usize);
    for line in BufReader::new(File::open(&args[2])?).lines() {
        let ex: Example = serde_json::from_str(&line?)?;
        if ex.label >= CLASSES {
            return Err("invalid label".into());
        }
        model.probabilities(&ex.address, &mut scratch)?;
        let top = (0..CLASSES)
            .max_by(|&a, &b| {
                scratch.probabilities[a]
                    .total_cmp(&scratch.probabilities[b])
                    .then(b.cmp(&a))
            })
            .unwrap();
        total += 1;
        if top == ex.label {
            correct += 1
        }
        if ex.label == 64 {
            unknown_true += 1;
            if top == 64 {
                unknown_found += 1
            }
        }
        if top == 64 {
            unknown_pred += 1
        }
    }
    if total == 0 {
        return Err("empty dataset".into());
    }
    println!("examples={total} raw_correct={correct} raw_top1_accuracy={:.4} unknown_true={unknown_true} unknown_predicted={unknown_pred} unknown_found={unknown_found}",correct as f64/total as f64);
    Ok(())
}
