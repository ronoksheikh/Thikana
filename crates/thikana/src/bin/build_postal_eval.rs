//! Build evaluation examples from a separate postal-code compilation.
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufWriter, Write},
};
#[derive(Deserialize)]
struct Row {
    postcode: String,
    en: Address,
    bn: Address,
}
#[derive(Deserialize)]
struct Address {
    district: String,
    thana: String,
    postcode: serde_json::Value,
}
#[derive(Serialize)]
struct Example {
    address: String,
    label: usize,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let districts: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../../../../data/districts.json"))?;
    let data: Vec<Row> = serde_json::from_reader(File::open("data/source/postal-external.json")?)?;
    let mut en = BufWriter::new(File::create("evaluation/postal-external-en.jsonl")?);
    let mut bn = BufWriter::new(File::create("evaluation/postal-external-bn.jsonl")?);
    let mut zip = BufWriter::new(File::create("evaluation/postal-external-postcode.jsonl")?);
    for r in data {
        let name = match r.en.district.as_str() {
            "Barisal" => "Barishal",
            "Chittagong" => "Chattogram",
            "Chapai Nawabganj" => "Nawabganj",
            "Netrokona" => "Netrakona",
            other => other,
        };
        let label = districts
            .iter()
            .position(|d| d.1.eq_ignore_ascii_case(name))
            .ok_or(format!("unmapped district {name}"))?;
        let bn_postcode = r.bn.postcode.as_str().unwrap_or(&r.postcode);
        for (out, address) in [
            (&mut en, format!("{} {}", r.en.thana, r.postcode)),
            (&mut bn, format!("{} {}", r.bn.thana, bn_postcode)),
            (&mut zip, r.postcode.clone()),
        ] {
            serde_json::to_writer(&mut *out, &Example { address, label })?;
            out.write_all(b"\n")?;
        }
    }
    Ok(())
}
