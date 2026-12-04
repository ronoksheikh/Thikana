//! Synthetic out-of-distribution smoke inputs; not verified real addresses.
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::Serialize;
use std::{
    fs::File,
    io::{BufWriter, Write},
};
#[derive(Serialize)]
struct Example {
    address: String,
    label: usize,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = ChaCha8Rng::seed_from_u64(99817);
    let mut out = BufWriter::new(File::create("evaluation/synthetic-unknown.jsonl")?);
    let foreign = [
        "tokyo japan",
        "paris france",
        "berlin germany",
        "sydney australia",
        "toronto canada",
        "rome italy",
        "oslo norway",
        "madrid spain",
        "seoul south korea",
        "singapore",
    ];
    let notes = [
        "leave the parcel at reception",
        "please call after lunch",
        "payment pending delivery",
        "customer unavailable today",
        "deliver during office hours",
        "contact recipient tomorrow",
        "fragile handle with care",
        "order requires confirmation",
        "leave beside the door",
        "do not ring the bell",
    ];
    for i in 0..1000 {
        let address = match i % 5 {
            0 => format!("{:012}", rng.gen_range(0u64..1_000_000_000_000)),
            1 => format!(
                "flat {} floor {} building {}",
                rng.gen_range(1..500),
                rng.gen_range(1..80),
                rng.gen_range(1..300)
            ),
            2 => format!(
                "zzqx{:06} zzwy{:06}",
                rng.gen_range(0..1_000_000),
                rng.gen_range(0..1_000_000)
            ),
            3 => format!(
                "{} {}",
                foreign[(i / 5) % foreign.len()],
                rng.gen_range(1..999)
            ),
            _ => format!("{} {}", notes[(i / 5) % notes.len()], rng.gen_range(1..999)),
        };
        serde_json::to_writer(&mut out, &Example { address, label: 64 })?;
        out.write_all(b"\n")?;
    }
    Ok(())
}
