//! Print incorrect accepted predictions from a labeled JSONL file.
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
    if args.len() != 3 {
        return Err("usage: inspect_errors MODEL SET.jsonl".into());
    }
    let model = Thikana::from_bytes(&std::fs::read(&args[1])?)?;
    let mut s = Scratch::default();
    for line in BufReader::new(File::open(&args[2])?).lines() {
        let e: Example = serde_json::from_str(&line?)?;
        if e.label >= 65 {
            return Err("invalid label".into());
        }
        let p = model.predict_with_scratch(&e.address, &mut s)?;
        if p.status == "matched"
            && (e.label == 64
                || p.district_id.as_deref() != Some(&model.config.districts[e.label].id))
        {
            println!(
                "{}",
                serde_json::json!({"address":e.address,"expected":if e.label==64 {"Unknown"} else {&model.config.districts[e.label].name},"actual":p.district,"model_confidence":p.model_confidence})
            );
        }
    }
    Ok(())
}
