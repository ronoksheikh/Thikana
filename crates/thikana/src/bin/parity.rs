//! Compare FP32 and INT8 predictions on an identical JSONL evaluation file.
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
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    if args.len() != 4 {
        return Err("usage: parity FP32_MODEL INT8_MODEL DATA.jsonl".into());
    }
    let a = Thikana::from_bytes(&std::fs::read(&args[1])?)?;
    let b = Thikana::from_bytes(&std::fs::read(&args[2])?)?;
    let mut sa = Scratch::default();
    let mut sb = Scratch::default();
    let (mut count, mut disagreement, mut a_correct, mut b_correct) = (0, 0, 0, 0);
    let mut max_delta = 0f32;
    for line in BufReader::new(File::open(&args[3])?).lines() {
        let e: Example = serde_json::from_str(&line?)?;
        if e.label >= 65 {
            return Err("invalid label".into());
        }
        let pa = a.predict_with_scratch(&e.address, &mut sa)?;
        let pb = b.predict_with_scratch(&e.address, &mut sb)?;
        let expected = if e.label == 64 {
            None
        } else {
            Some(a.config.districts[e.label].id.as_str())
        };
        a_correct += usize::from(pa.district_id.as_deref() == expected);
        b_correct += usize::from(pb.district_id.as_deref() == expected);
        disagreement += usize::from(
            pa.status != pb.status
                || pa.district_id != pb.district_id
                || pa
                    .districts
                    .iter()
                    .map(|d| &d.district_id)
                    .ne(pb.districts.iter().map(|d| &d.district_id)),
        );
        for (x, y) in sa.probabilities.iter().zip(&sb.probabilities) {
            max_delta = max_delta.max((x - y).abs());
        }
        count += 1;
    }
    println!("cases={count} decision_disagreements={disagreement} fp32_correct={a_correct} int8_correct={b_correct} max_probability_delta={max_delta:.6}");
    Ok(())
}
