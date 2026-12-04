//! Build reproducible training examples from the attributed geographic source snapshot.
use clap::Parser;
use rand::{seq::SliceRandom, Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{BufRead, BufReader, BufWriter, Write},
};
use thikana_core::normalize;
#[derive(Deserialize)]
struct Source {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    data: Vec<serde_json::Value>,
}
#[derive(Serialize)]
struct Example {
    address: String,
    label: usize,
}
#[derive(Clone)]
struct Place {
    name: String,
    bn: String,
    label: usize,
    heldout: bool,
}
fn read(path: &str) -> Vec<serde_json::Value> {
    let source: Vec<Source> = serde_json::from_reader(File::open(path).unwrap()).unwrap();
    source.into_iter().find(|x| x.kind == "table").unwrap().data
}
fn norm(s: &str) -> String {
    let mut n = String::new();
    normalize(s, &mut n).unwrap();
    n
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(14695981039346656037u64, |h, b| {
        (h ^ b as u64).wrapping_mul(1099511628211)
    })
}
fn val<'a>(v: &'a serde_json::Value, k: &str) -> &'a str {
    v[k].as_str().unwrap()
}
fn mutate(s: &str, r: &mut ChaCha8Rng) -> String {
    let mut a: Vec<char> = s.chars().collect();
    if a.len() > 5 {
        let p = r.gen_range(1..a.len() - 1);
        match r.gen_range(0..5) {
            0 => {
                a.remove(p);
            }
            1 => {
                a.insert(p, a[p]);
            }
            2 => {
                a.swap(p, p + 1);
            }
            3 => {
                if a[p].is_ascii_alphabetic() {
                    let keyboard = b"qwertyuiopasdfghjklzxcvbnm";
                    a[p] = keyboard[r.gen_range(0..keyboard.len())] as char;
                } else {
                    let replacements = ['া', 'ি', 'ী', 'ু', 'ে', 'শ', 'স', 'র', 'ব'];
                    a[p] = replacements[r.gen_range(0..replacements.len())];
                }
            }
            _ => {
                a.remove(p);
            }
        }
    }
    a.into_iter().collect()
}
// Publicly used historical English district names. These are geographic aliases,
// not rules used by the classifier. Their examples are learned like all others.
fn aliases(label: usize) -> &'static [&'static str] {
    match label {
        2 => &["Bogra"],
        5 => &["Barisal"],
        7 => &["Comilla"],
        9 => &["Chittagong"],
        21 => &["Jessore"],
        44 => &["Chapainawabganj", "Chapainababganj"],
        37 => &["Moulvibazar", "Maulvibazar"],
        _ => &[],
    }
}
fn random_word(r: &mut ChaCha8Rng) -> String {
    let syllables = [
        "ba", "ma", "li", "nu", "sha", "ke", "ra", "ta", "di", "go", "pur", "ganj", "nag", "am",
        "ul", "thor",
    ];
    (0..r.gen_range(2..6))
        .map(|_| *syllables.choose(r).unwrap())
        .collect()
}
#[derive(Parser)]
struct Args {
    /// Number of synthetic training examples to generate.
    #[arg(long, default_value_t = 3_000_000)]
    samples: usize,
    /// Training output; parent directories must already exist.
    #[arg(long, default_value = "data/geo-train.jsonl")]
    output: String,
    /// Seed for deterministic example generation.
    #[arg(long, default_value_t = 20261204)]
    seed: u64,
    /// Do not overwrite the separate development datasets.
    #[arg(long)]
    train_only: bool,
}
fn main() {
    let args = Args::parse();

    let ds: Vec<(String, String, String)> =
        serde_json::from_str(include_str!("../../../../data/districts.json")).unwrap();
    let mut labels = HashMap::new();
    for (i, (_, en, _)) in ds.iter().enumerate() {
        labels.insert(en.to_lowercase(), i);
    }
    labels.insert("chapainababganj".into(), 44);
    let districts = read("data/source/districts.json");
    let upazilas = read("data/source/upazilas.json");
    let unions = read("data/source/unions.json");
    let mut district_map = HashMap::new();
    for d in &districts {
        district_map.insert(
            val(d, "id").to_string(),
            *labels
                .get(&val(d, "name").to_lowercase())
                .expect("district mapping"),
        );
    }
    let mut up_map = HashMap::new();
    let mut places = Vec::new();
    for u in &upazilas {
        let label = district_map[val(u, "district_id")];
        up_map.insert(val(u, "id").to_string(), label);
        let name = val(u, "name").to_string();
        places.push(Place {
            name: name.clone(),
            bn: val(u, "bn_name").to_string(),
            label,
            heldout: hash(&norm(&name)) % 10 < 2,
        });
    }
    for u in &unions {
        if let Some(&label) = up_map.get(val(u, "upazilla_id")) {
            let name = val(u, "name").to_string();
            places.push(Place {
                name: name.clone(),
                bn: val(u, "bn_name").to_string(),
                label,
                heldout: hash(&norm(&name)) % 10 < 2,
            });
        }
    }
    // The second source shares some ancestry with the first. Preserve the old
    // held-out examples and prevent their exact names from entering training.
    let protected: HashSet<String> =
        BufReader::new(File::open("evaluation/geo-v1-unseen.jsonl").unwrap())
            .lines()
            .map(|line| {
                let v: serde_json::Value = serde_json::from_str(&line.unwrap()).unwrap();
                norm(v["address"].as_str().unwrap())
            })
            .collect();
    let extra: serde_json::Value =
        serde_json::from_reader(File::open("data/source/hedaet-places.json").unwrap()).unwrap();
    for item in extra["records"].as_array().unwrap() {
        let Some(label) = ds.iter().position(|d| d.0 == val(item, "code")) else {
            continue;
        };
        let mut names = vec![val(item, "name").to_string(), val(item, "bn").to_string()];
        if let Some(aliases) = item["aliases"].as_array() {
            names.extend(
                aliases
                    .iter()
                    .filter_map(|a| a.as_str().map(str::to_string)),
            );
        }
        if let Some(postal) = item["postal"].as_str() {
            if postal.len() == 4 && postal.bytes().all(|b| b.is_ascii_digit()) {
                names.push(postal.to_string());
            }
        }
        for name in names {
            let key = norm(&name);
            if key.chars().count() < 3 {
                continue;
            }
            let heldout = protected.contains(&key) || hash(&key) % 10 < 2;
            places.push(Place {
                name: name.clone(),
                bn: name,
                label,
                heldout,
            });
        }
    }
    // Mark a spelling ambiguous if it is associated with more than one district.
    let mut owners: HashMap<String, HashSet<usize>> = HashMap::new();
    for p in &places {
        for n in [&p.name, &p.bn] {
            owners.entry(norm(n)).or_default().insert(p.label);
        }
    }
    let mut train = vec![Vec::<Place>::new(); 64];
    let mut test = Vec::new();
    let mut ambiguous = Vec::new();
    let mut ambiguous_test = Vec::new();
    let district_names: HashSet<String> = ds
        .iter()
        .flat_map(|(_, en, bn)| [norm(en), norm(bn)])
        .collect();
    for mut p in places {
        p.heldout |= protected.contains(&norm(&p.name)) || protected.contains(&norm(&p.bn));
        let en_ok = owners[&norm(&p.name)].len() == 1;
        let bn_ok = owners[&norm(&p.bn)].len() == 1;
        for (name, ok) in [(&p.name, en_ok), (&p.bn, bn_ok)] {
            let normalized = norm(name);
            if !ok && !district_names.contains(&normalized) && !protected.contains(&normalized) {
                if hash(&normalized) % 10 < 2 {
                    ambiguous_test.push(name.clone());
                } else {
                    ambiguous.push(name.clone());
                }
            }
        } // Do not train an ambiguous alias as a stand-alone location.
        if en_ok && bn_ok {
            if p.heldout {
                test.push(p)
            } else {
                train[p.label].push(p)
            }
        }
    }
    let train_names: HashSet<String> = train
        .iter()
        .flatten()
        .flat_map(|p| [norm(&p.name), norm(&p.bn)])
        .chain(district_names)
        .collect();
    test.retain(|p| !train_names.contains(&norm(&p.name)) && !train_names.contains(&norm(&p.bn)));
    let usable: usize = train.iter().map(Vec::len).sum();
    eprintln!(
        "usable training locations {usable}; held-out locations {}; ambiguous aliases {}",
        test.len(),
        ambiguous.len()
    );
    assert!(train.iter().all(|x| !x.is_empty()));
    let mut rng = ChaCha8Rng::seed_from_u64(args.seed);
    let mut out = BufWriter::new(File::create(&args.output).unwrap());
    let mut i = 0usize;
    while i < args.samples {
        let unknown = i % 10 < 2;
        let label = (i / 10 * 8 + (i % 10).saturating_sub(2)) % 64;
        let e = if unknown {
            let s = match rng.gen_range(0..9) {
                0 => ambiguous.choose(&mut rng).unwrap().clone(),
                1 => format!(
                    "house {} road {}",
                    rng.gen_range(1..500),
                    rng.gen_range(1..40)
                ),
                2 => [
                    "london uk",
                    "new york usa",
                    "01700000000",
                    "unknown location",
                    "parcel order",
                ]
                .choose(&mut rng)
                .unwrap()
                .to_string(),
                3 => {
                    let first = rng.gen_range(0..64);
                    let second = (first + rng.gen_range(1..64)) % 64;
                    format!("{} {}", ds[first].1, ds[second].1)
                }
                4 => random_word(&mut rng),
                5 => format!(
                    "flat {} floor {}",
                    rng.gen_range(1..100),
                    rng.gen_range(1..30)
                ),
                6 => (0..rng.gen_range(7..12))
                    .map(|_| char::from(b'0' + rng.gen_range(0..10)))
                    .collect(),
                7 => format!("{} {}", random_word(&mut rng), random_word(&mut rng)),
                _ => ["sadar", "kotwali", "road 5", "village", "bangladesh"]
                    .choose(&mut rng)
                    .unwrap()
                    .to_string(),
            };
            Example {
                address: s,
                label: 64,
            }
        } else {
            let p = train[label].choose(&mut rng).unwrap();
            let local = if rng.gen_bool(0.5) { &p.name } else { &p.bn };
            let district = if rng.gen_bool(0.5) {
                if !aliases(label).is_empty() && rng.gen_bool(0.35) {
                    *aliases(label).choose(&mut rng).unwrap()
                } else {
                    ds[label].1.as_str()
                }
            } else {
                ds[label].2.as_str()
            };
            let ty = rng.gen_range(0..100);
            let mut base = if ty < 30 {
                local.clone()
            } else if ty < 45 {
                mutate(local, &mut rng)
            } else if ty < 65 {
                district.to_string()
            } else if ty < 80 {
                mutate(district, &mut rng)
            } else {
                format!("{} {}", local, district)
            };
            if rng.gen_bool(0.30) {
                base.push_str(if rng.gen_bool(0.5) {
                    " bangladesh"
                } else {
                    " বাংলাদেশ"
                });
            }
            let address = if rng.gen_bool(0.35) {
                format!(
                    "house {} road {} {}",
                    rng.gen_range(1..200),
                    rng.gen_range(1..30),
                    base
                )
            } else {
                base
            };
            Example { address, label }
        };
        // Mutations or generic negatives can accidentally produce a held-out string.
        if protected.contains(&norm(&e.address)) {
            continue;
        }
        serde_json::to_writer(&mut out, &e).unwrap();
        out.write_all(b"\n").unwrap();
        i += 1;
    }
    out.flush().unwrap();
    if args.train_only {
        return;
    }
    // These checks are intentionally locality-only, with no district name in the input.
    for (path, heldout) in [
        ("data/geo-seen.jsonl", false),
        ("data/geo-unseen.jsonl", true),
    ] {
        let mut o = BufWriter::new(File::create(path).unwrap());
        if heldout {
            for p in &test {
                for name in [&p.name, &p.bn] {
                    serde_json::to_writer(
                        &mut o,
                        &Example {
                            address: name.clone(),
                            label: p.label,
                        },
                    )
                    .unwrap();
                    o.write_all(b"\n").unwrap();
                }
            }
        } else {
            for group in &train {
                for p in group {
                    for name in [&p.name, &p.bn] {
                        serde_json::to_writer(
                            &mut o,
                            &Example {
                                address: mutate(name, &mut rng),
                                label: p.label,
                            },
                        )
                        .unwrap();
                        o.write_all(b"\n").unwrap();
                    }
                }
            }
        }
    }
    let mut o = BufWriter::new(File::create("data/geo-unknown.jsonl").unwrap());
    for name in &ambiguous_test {
        serde_json::to_writer(
            &mut o,
            &Example {
                address: name.clone(),
                label: 64,
            },
        )
        .unwrap();
        o.write_all(b"\n").unwrap();
    }
}
