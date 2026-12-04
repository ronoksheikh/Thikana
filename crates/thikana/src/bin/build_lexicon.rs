//! Build an attributed, compact geographic evidence index from the snapshot.
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fs,
};
use thikana_core::normalize;
#[derive(Deserialize)]
struct Source {
    records: Vec<Place>,
}
#[derive(Deserialize)]
struct Place {
    id: String,
    kind: String,
    code: String,
    name: String,
    bn: String,
    postal: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
}
fn table(path: &str) -> Result<Vec<serde_json::Value>, Box<dyn std::error::Error>> {
    let data: Vec<serde_json::Value> = serde_json::from_slice(&fs::read(path)?)?;
    Ok(data
        .into_iter()
        .find(|v| v["type"] == "table")
        .and_then(|v| v["data"].as_array().cloned())
        .ok_or("missing table")?)
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let ds: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../../../../data/districts.json"))?;
    let src: Source = serde_json::from_slice(&fs::read("data/source/hedaet-places.json")?)?;
    let mut entries: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    let mut detail_rows: BTreeSet<String> = BTreeSet::new();
    let mut insert =
        |raw: &str, class: usize, district: bool| -> Result<(), Box<dyn std::error::Error>> {
            let mut key = String::new();
            normalize(raw, &mut key)?;
            if key.chars().count() < 3 || key.split_whitespace().count() > 4 {
                return Ok(());
            }
            let entry = entries.entry(key).or_default();
            entry.0 |= 1u64 << class;
            if district {
                entry.1 |= 1u64 << class;
            }
            Ok(())
        };
    for p in src.records {
        if let Some(class) = ds.iter().position(|d| d.0 == p.code) {
            let district = p.kind == "district";
            if p.kind == "upazila" || p.kind == "thana" {
                for raw in std::iter::once(&p.name)
                    .chain(std::iter::once(&p.bn))
                    .chain(p.aliases.iter())
                {
                    let mut key = String::new();
                    normalize(raw, &mut key)?;
                    if key.chars().count() >= 3 && key.split_whitespace().count() <= 4 {
                        let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
                        detail_rows.insert(format!(
                            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
                            key,
                            p.kind,
                            clean(&p.id),
                            clean(&p.code),
                            clean(&p.name),
                            clean(&p.bn),
                            clean(p.postal.as_deref().filter(|s| !s.is_empty()).unwrap_or("-"))
                        ));
                    }
                }
            }
            insert(&p.name, class, district)?;
            insert(&p.bn, class, district)?;
            for alias in &p.aliases {
                insert(alias, class, district)?
            }
            if let Some(postal) = p.postal {
                if postal.len() == 4 && postal.bytes().all(|c| c.is_ascii_digit()) {
                    insert(&postal, class, false)?
                }
            }
        }
    }
    // Merge the original source too. A name that appears under different
    // parents is retained with all owners, so it cannot silently resolve to one.
    let mut district_map = HashMap::new();
    for d in table("data/source/districts.json")? {
        let name = d["name"].as_str().ok_or("district name")?;
        let class = if name == "Chapainababganj" {
            Some(44)
        } else {
            ds.iter().position(|x| x.1.eq_ignore_ascii_case(name))
        };
        if let Some(class) = class {
            district_map.insert(d["id"].as_str().ok_or("district id")?.to_string(), class);
        }
    }
    let mut upazila_map = HashMap::new();
    for up in table("data/source/upazilas.json")? {
        let district = up["district_id"].as_str().ok_or("parent district")?;
        if let Some(&class) = district_map.get(district) {
            upazila_map.insert(up["id"].as_str().ok_or("upazila id")?.to_string(), class);
            for key in ["name", "bn_name"] {
                if let Some(name) = up[key].as_str() {
                    insert(name, class, false)?;
                }
            }
        }
    }
    for area in table("data/source/unions.json")? {
        if let Some(&class) = area["upazilla_id"]
            .as_str()
            .and_then(|id| upazila_map.get(id))
        {
            for key in ["name", "bn_name"] {
                if let Some(name) = area[key].as_str() {
                    insert(name, class, false)?;
                }
            }
        }
    }
    for (i, (_, en, bn)) in ds.iter().enumerate() {
        insert(en, i, true)?;
        insert(bn, i, true)?;
    }
    drop(insert);
    // A separate postal compilation can disagree with administrative data.
    // Preserve both owners and flag the disputed code; do not choose a winner.
    let postal: Vec<serde_json::Value> =
        serde_json::from_slice(&fs::read("data/source/postal-external.json")?)?;
    let mut disputed: HashSet<String> = HashSet::new();
    for row in postal {
        let Some(code) = row["postcode"].as_str() else {
            continue;
        };
        if code.len() != 4 || !code.bytes().all(|x| x.is_ascii_digit()) {
            continue;
        }
        let Some(raw) = row["en"]["district"].as_str() else {
            continue;
        };
        let name = match raw {
            "Barisal" => "Barishal",
            "Chittagong" => "Chattogram",
            "Chapai Nawabganj" => "Nawabganj",
            "Netrokona" => "Netrakona",
            other => other,
        };
        let Some(class) = ds.iter().position(|d| d.1.eq_ignore_ascii_case(name)) else {
            continue;
        };
        let bit = 1u64 << class;
        let entry = entries.entry(code.to_string()).or_default();
        if entry.0 != 0 && entry.0 & bit == 0 {
            disputed.insert(code.to_string());
        }
        entry.0 |= bit;
    }
    let mut out = String::new();
    for (key, (mask, district_mask)) in &entries {
        out.push_str(&format!(
            "{key}\t{mask:016x}\t{district_mask:016x}\t{}\n",
            u8::from(disputed.contains(key))
        ));
    }
    fs::write("data/location-lexicon.tsv", out)?;
    fs::write(
        "data/location-details.tsv",
        format!(
            "{}\n",
            detail_rows.into_iter().collect::<Vec<_>>().join("\n")
        ),
    )?;
    let mut foreign = BTreeSet::new();
    for path in [
        "data/source/countries-en.json",
        "data/source/countries-bn.json",
    ] {
        let countries: BTreeMap<String, String> = serde_json::from_slice(&fs::read(path)?)?;
        for (code, name) in countries {
            if code == "BD" {
                continue;
            }
            let mut key = String::new();
            normalize(&name, &mut key)?;
            if key.chars().count() >= 3 && key.split_whitespace().count() <= 4 {
                foreign.insert(key);
            }
        }
    }
    fs::write(
        "data/foreign-countries.tsv",
        format!("{}\n", foreign.into_iter().collect::<Vec<_>>().join("\n")),
    )?;
    eprintln!(
        "wrote {} geographic evidence entries; {} disputed postal codes",
        entries.len(),
        disputed.len()
    );
    Ok(())
}
